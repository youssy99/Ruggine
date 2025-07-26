use crate::database::{crea_gruppo, aggiungi_utente_al_gruppo, get_group_name_by_id, inserisci_invito, invito_pendente, utente_in_gruppo, accetta_invito, remove_user_from_group, get_group_owner, delete_group_by_id, get_group_members, cambia_proprietario_gruppo, leave_group_by_id, group_exists, cancella_invito_pendente, get_username_by_id};
use ruggine_models::{MessageType, ServerResponse, OutgoingMessage, UserGroupInfo};
use std::net::SocketAddr;
use std::sync::Arc;
use sqlx::{SqlitePool, Transaction, Sqlite};
use tokio::sync::RwLock;
use std::collections::HashMap;
use crate::server::{Users, Tx};
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;
use rand::prelude::SliceRandom;
use log::info;

pub async fn handle_create_group(
    group_name: &str,
    user_id: i64,
    pool: SqlitePool,
) -> ServerResponse {
    match crea_gruppo(&pool, group_name, user_id).await {
        Ok(group_id) => {
            info!("Gruppo '{}' creato da user_id {} con ID {}", group_name, user_id, group_id);
            ServerResponse::GroupCreated { group_id }
        }
        Err(e) => ServerResponse::Error {
            code: 500,
            error: format!("Errore nella creazione del gruppo '{}': {}", group_name, e),
        },
    }
}

pub async fn handle_delete_group(
    group_id: i64,
    requester_id: i64,
    pool: SqlitePool,
    users: Users,
) -> Result<(), String> {
    // Inizia transazione per garantire atomicità
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return Err(format!("500|Errore avvio transazione: {}", e)),
    };

    // Verifica esistenza gruppo
    let group_name = match get_group_name_by_id(&mut *tx, group_id).await {
        Ok(Some(name)) => name,
        Ok(None) => {
            let _ = tx.rollback().await;
            return Err("404|Gruppo non trovato".to_string());
        }
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore: {}", e));
        }
    };

    // Controllo proprietario
    let owner_id = match get_group_owner(&mut *tx, group_id).await {
        Ok(id) => id,
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore DB: {}", e));
        }
    };
    if owner_id != requester_id {
        let _ = tx.rollback().await;
        return Err("403|Solo il proprietario del gruppo può cancellare il gruppo".to_string());
    }

    // Ottieni i membri del gruppo prima di cancellarlo
    let group_members = match get_group_members(&mut *tx, group_id).await {
        Ok((_, members)) => members,
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore nel recupero membri: {}", e));
        }
    };

    
    match delete_group_by_id(&mut *tx, group_id).await {
        Ok(()) => {
            // Commit della transazione
            if let Err(e) = tx.commit().await {
                return Err(format!("500|Errore commit transazione: {}", e));
            }

            // Notifica real-time a tutti i membri connessi del gruppo
            let notification_to_members = ServerResponse::GroupDeleted {
                group_id,
                group_name: group_name.clone(),
                message: format!("Il gruppo '{}' è stato cancellato", group_name),
            };

            if let Ok(notification_json) = serde_json::to_string(&notification_to_members) {
                let users_read = users.read().await;
                let mut notified_count = 0;

                for (member_id, _member_name) in group_members {
                    if let Some((_info, tx)) = users_read.get(&member_id) {
                        if let Err(e) = tx.send(WsMessage::Text(notification_json.clone())) {
                            eprintln!("Errore invio notifica cancellazione a {}: {}", member_id, e);
                        } else {
                            notified_count += 1;
                            println!("Notifica cancellazione inviata a {}: {}", member_id, notification_json);
                        }
                    } else {
                        println!("Membro {} non connesso, impossibile inviare notifica cancellazione", member_id);
                    }
                }

                println!("Notifiche di cancellazione inviate a {} membri connessi del gruppo {}", notified_count, group_name);
            } else {
                eprintln!("Errore serializzazione notifica cancellazione");
            }

            Ok(())
        }
        Err(e) => {
            let _ = tx.rollback().await;
            Err(format!("500|Errore: {}", e))
        }
    }
}

pub async fn handle_remove_member(
    group_id: i64,
    user_id: i64,
    requester_id: i64,
    pool: SqlitePool,
    users: Users,
) -> Result<ServerResponse, String> {
    // Inizia transazione per garantire atomicità
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return Err(format!("500|Errore avvio transazione: {}", e)),
    };

    // Verifica esistenza gruppo
    let group_name = match get_group_name_by_id(&mut *tx, group_id).await {
        Ok(Some(name)) => name,
        Ok(None) => {
            let _ = tx.rollback().await;
            return Err("404|Gruppo non trovato".to_string());
        }
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore: {}", e));
        }
    };

    // Controllo proprietario
    let owner_id = match get_group_owner(&mut *tx, group_id).await {
        Ok(id) => id,
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore DB: {}", e));
        }
    };
    if owner_id != requester_id {
        let _ = tx.rollback().await;
        return Err("403|Solo il proprietario del gruppo può rimuovere membri".to_string());
    }

    // Impedisco al proprietario di rimuovere se stesso
    if user_id == owner_id {
        let _ = tx.rollback().await;
        return Err("403|Il proprietario non può rimuovere se stesso dal gruppo. Lascia il gruppo se vuoi uscire.".to_string());
    }

    // Prendi lo username dell'utente prima di rimuoverlo
    let username = match get_username_by_id(&mut *tx, user_id).await {
        Ok(Some(name)) => name,
        Ok(None) => {
            let _ = tx.rollback().await;
            return Err("404|Utente con id '{}' non trovato".to_string());
        }
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore DB: {}", e));
        }
    };

    // Usa la funzione esistente remove_user_from_group
    match remove_user_from_group(&mut *tx, group_id, user_id).await {
        Ok(()) => {
            // Commit della transazione
            if let Err(e) = tx.commit().await {
                return Err(format!("500|Errore commit transazione: {}", e));
            }

            let response = ServerResponse::UserRemovedFromGroup {
                group_id,
                group_name: group_name.clone(),
                message: format!("Utente '{}' rimosso dal gruppo '{}'", username, group_name),
            };

            // Notifica real-time all'utente rimosso
            let notification_to_removed_user = ServerResponse::UserRemovedFromGroup {
                group_id,
                group_name: group_name.clone(),
                message: format!("Sei stato rimosso dal gruppo '{}'", group_name),
            };

            if let Ok(notification_json) = serde_json::to_string(&notification_to_removed_user) {
                let users_read = users.read().await;
                if let Some((_info, tx)) = users_read.get(&user_id) {
                    if let Err(e) = tx.send(WsMessage::Text(notification_json.clone())) {
                        eprintln!("Errore invio notifica rimozione a {}: {}", user_id, e);
                    } else {
                        println!("Notifica rimozione inviata a {}: {}", user_id, notification_json);
                    }
                } else {
                    println!("Utente rimosso {} non connesso, impossibile inviare notifica", user_id);
                }
            } else {
                eprintln!("Errore serializzazione notifica rimozione");
            }

            Ok(response)
        }
        Err(e) => {
            let _ = tx.rollback().await;
            if let sqlx::Error::RowNotFound = e {
                Err("409|L'utente non è membro del gruppo".to_string())
            } else {
                Err(format!("500|Errore: {}", e))
            }
        }
    }
}

pub async fn handle_group_message(
    msg: &MessageType,
    user_id: &i64,
    pool: SqlitePool,
) -> ServerResponse {
    match msg {
        MessageType::Invite { username, group_id } => {
            if username.trim().is_empty() {
                return ServerResponse::Error {
                    code: 400,
                    error: "Il nome utente da invitare non può essere vuoto".to_string(),
                };
            }
            info!("[groups] Invito utente '{}' al gruppo '{}'", username, group_id);

            // Inizia transazione per garantire atomicità
            let mut tx = match pool.begin().await {
                Ok(tx) => tx,
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore avvio transazione: {}", e),
                    };
                }
            };

            // 1. Recupera ID utente dato lo username
            let invited_user_id = match sqlx::query_scalar::<_, i64>(
                "SELECT id FROM utenti WHERE username = ?"
            )
            .bind(username)
            .fetch_optional(&mut *tx)
            .await
            {
                Ok(Some(id)) => id,
                Ok(None) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Utente '{}' non esiste.", username),
                    };
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (utente): {}", e),
                    };
                }
            };

            // 2. Verifica esistenza gruppo
            let group_name = match get_group_name_by_id(&mut *tx, *group_id).await {
                Ok(Some(name)) => name,
                Ok(None) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Gruppo '{}' non esiste.", group_id),
                    };
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            // 3. Controlla se l'utente è già nel gruppo
            if utente_in_gruppo(&mut *tx, invited_user_id, *group_id).await.unwrap_or(false) {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 409,
                    error: format!("L'utente '{}' è già membro del gruppo.", username),
                };
            }

            // 4. Controlla se esiste già un invito pending
            if invito_pendente(&mut *tx, invited_user_id, *group_id).await.unwrap_or(false) {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 409,
                    error: format!("L'utente '{}' ha già un invito pendente per questo gruppo.", username),
                };
            }

            //non controllo invito gia accettato perché cosi se l'utente ha abbandonato il gruppo/è stato rimosso, non si hanno problemi

            // 5. Salva l'invito nel db
            if let Err(e) = inserisci_invito(&mut *tx, *user_id, invited_user_id, *group_id).await {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 500,
                    error: format!("Errore salvataggio invito: {}", e),
                };
            }

            // Commit della transazione
            if let Err(e) = tx.commit().await {
                return ServerResponse::Error {
                    code: 500,
                    error: format!("Errore commit transazione: {}", e),
                };
            }

            return ServerResponse::InviteSent {
                group_name,
                invited_user_id,
                invited_username: username.clone(),
            };
        }
        MessageType::JoinGroup { group_id } => {
            // Inizia transazione per garantire atomicità
            let mut tx = match pool.begin().await {
                Ok(tx) => tx,
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore avvio transazione: {}", e),
                    };
                }
            };

            // Verifica esistenza gruppo
            let group_name = match get_group_name_by_id(&mut *tx, *group_id).await {
                Ok(Some(name)) => name,
                Ok(None) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Gruppo '{}' non esiste.", group_id),
                    };
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            // 1. Controlla se l'utente è già nel gruppo
            if utente_in_gruppo(&mut *tx, *user_id, *group_id).await.unwrap_or(false) {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 409,
                    error: format!("Sei già membro del gruppo '{}'", group_name),
                };
            }

            // 2. Controlla che esista un invito pending per questo utente e gruppo e accetta l'invito
            if !accetta_invito(&mut *tx, *user_id, *group_id).await.unwrap_or(false) {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 403,
                    error: "Non hai un invito valido per questo gruppo".to_string(),
                };
            }

            // 3. Aggiungi l'utente al gruppo
            if let Err(e) = aggiungi_utente_al_gruppo(&mut *tx, *user_id, *group_id).await {
                let _ = tx.rollback().await;
                return ServerResponse::Error {
                    code: 500,
                    error: format!("Errore nell'aggiunta al gruppo '{}': {}", group_name, e),
                };
            }

            // Commit della transazione
            if let Err(e) = tx.commit().await {
                return ServerResponse::Error {
                    code: 500,
                    error: format!("Errore commit transazione: {}", e),
                };
            }

            ServerResponse::UserAddedToGroup {
                group_id: *group_id,
                group_name: group_name.clone(),
                message: format!("Sei stato aggiunto al gruppo '{}'", group_name),
            }
        }
        _ => ServerResponse::Error {
            code: 400,
            error: "Tipo messaggio non gestito".to_string(),
        }
    }
}

pub async fn handle_leave_group(
    group_id: i64,
    user_id: i64,
    pool: SqlitePool,
    users: Users,
) -> Result<ServerResponse, String> {
    // Inizia transazione per garantire atomicità
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return Err(format!("500|Errore avvio transazione: {}", e)),
    };

    let group_name = match get_group_name_by_id(&mut *tx, group_id).await {
        Ok(Some(name)) => name,
        Ok(None) => {
            let _ = tx.rollback().await;
            return Err("404|Gruppo non trovato".to_string());
        }
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore: {}", e));
        }
    };

    let owner_id = match get_group_owner(&mut *tx, group_id).await {
        Ok(id) => id,
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore DB: {}", e));
        }
    };

    if owner_id == user_id {
        // Il proprietario sta lasciando il gruppo
        let members = match get_group_members(&mut *tx, group_id).await {
            Ok((_gid, m)) => m,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(format!("500|Errore membri: {}", e));
            }
        };

        // Rimuovi il proprietario dalla lista membri
        let mut remaining: Vec<(i64, String)> = members.into_iter().filter(|(uid,_)| *uid != user_id).collect();
        
        if remaining.is_empty() {
            // Era l'unico membro: cancella il gruppo
            match delete_group_by_id(&mut *tx, group_id).await {
                Ok(()) => {
                    // Commit della transazione
                    if let Err(e) = tx.commit().await {
                        return Err(format!("500|Errore commit transazione: {}", e));
                    }

                    let response = ServerResponse::GroupDeleted {
                        group_id,
                        group_name: group_name.clone(),
                        message: format!("Il gruppo '{}' è stato cancellato perché non ha più membri.", group_name),
                    };
                    return Ok(response);
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    return Err(format!("500|Errore cancellazione gruppo: {}", e));
                }
            }
        } else {
            // Scegli nuovo proprietario casuale
            let (new_owner_id, new_owner_name) = remaining.choose(&mut rand::thread_rng()).unwrap().clone();
            
            // Aggiorna il proprietario nel DB 
            match cambia_proprietario_gruppo(&mut *tx, group_id, new_owner_id).await {
                Ok(()) => {
                    // Rimuovi il proprietario uscente dal gruppo usando la funzione esistente
                    match leave_group_by_id(&mut *tx, user_id, group_id).await {
                        Ok(()) => {
                            // Commit della transazione
                            if let Err(e) = tx.commit().await {
                                return Err(format!("500|Errore commit transazione: {}", e));
                            }

                            // Prepara UserGroupInfo
                            let group_info = UserGroupInfo {
                                group_id,
                                group_name: group_name.clone(),
                                owner_id: new_owner_id,
                                owner_name: new_owner_name.clone(),
                            };
                            let notify = ServerResponse::GroupOwnerChanged {
                                group_info: group_info.clone(),
                                message: format!("Sei il nuovo proprietario del gruppo '{}'!", group_name),
                            };
                            let notify_others = ServerResponse::GroupOwnerChanged {
                                group_info: group_info.clone(),
                                message: format!("{} è il nuovo proprietario del gruppo '{}'!", new_owner_name, group_name),
                            };

                            // Notifica real-time a tutti i membri connessi (incluso nuovo owner)
                            let users_map = users.read().await;
                            for (uid, (_info, tx)) in users_map.iter() {
                                if *uid == new_owner_id {
                                    let _ = tx.send(WsMessage::Text(serde_json::to_string(&notify).unwrap()));
                                } else if remaining.iter().any(|(mid,_)| *mid == *uid) {
                                    let _ = tx.send(WsMessage::Text(serde_json::to_string(&notify_others).unwrap()));
                                }
                            }

                            return Ok(ServerResponse::GroupLeft {
                                group_id,
                                group_name: group_name.clone(),
                                message: format!("Hai lasciato il gruppo '{}'. {} è il nuovo proprietario.", group_name, new_owner_name),
                            });
                        }
                        Err(e) => {
                            let _ = tx.rollback().await;
                            return Err(format!("500|Errore uscita gruppo: {}", e));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    return Err(format!("500|Errore cambio proprietario: {}", e));
                }
            }
        }
    } else {
        // Utente normale che lascia il gruppo
        match leave_group_by_id(&mut *tx, user_id, group_id).await {
            Ok(()) => {
                // Commit della transazione
                if let Err(e) = tx.commit().await {
                    return Err(format!("500|Errore commit transazione: {}", e));
                }

                return Ok(ServerResponse::GroupLeft {
                    group_id,
                    group_name: group_name.clone(),
                    message: format!("Hai lasciato il gruppo '{}'", group_name),
                });
            }
            Err(e) => {
                let _ = tx.rollback().await;
                if let sqlx::Error::RowNotFound = e {
                    return Err("409|Non sei membro del gruppo".to_string());
                } else {
                    return Err(format!("500|Errore: {}", e));
                }
            }
        }
    }
}

pub async fn handle_reject_invite(
    group_id: i64,
    user_id: i64,
    pool: SqlitePool,
) -> Result<ServerResponse, String> {
    // Inizia transazione per garantire atomicità
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return Err(format!("500|Errore avvio transazione: {}", e)),
    };

    // Verifica che il gruppo esista
    match group_exists(&mut *tx, group_id).await {
        Ok(true) => {}
        Ok(false) => {
            let _ = tx.rollback().await;
            return Err("404|Gruppo non trovato".to_string());
        }
        Err(e) => {
            let _ = tx.rollback().await;
            return Err(format!("500|Errore verifica gruppo: {}", e));
        }
    }
    
    // Verifica che l'utente non sia già membro del gruppo
    if utente_in_gruppo(&mut *tx, user_id, group_id).await.unwrap_or(false) {
        let _ = tx.rollback().await;
        return Err("409|Sei già membro del gruppo, non puoi rifiutare l'invito".to_string());
    }
    
    // Verifica che ci sia un invito pendente
    if !invito_pendente(&mut *tx, user_id, group_id).await.unwrap_or(false) {
        let _ = tx.rollback().await;
        return Err("404|Nessun invito pendente per questo gruppo".to_string());
    }
    
    // Cancella l'invito pendente 
    match cancella_invito_pendente(&mut *tx, user_id, group_id).await {
        Ok(true) => {
            // Commit della transazione
            if let Err(e) = tx.commit().await {
                return Err(format!("500|Errore commit transazione: {}", e));
            }

            let group_name = match get_group_name_by_id(&pool, group_id).await {
                Ok(Some(name)) => name,
                _ => "".to_string(),
            };

            let response = ServerResponse::InviteRejected {
                group_id,
                group_name: group_name.clone(),
                message: format!("Hai rifiutato l'invito al gruppo '{}'", group_name),
            };

            Ok(response)
        }
        Ok(false) => {
            let _ = tx.rollback().await;
            Err("404|Nessun invito pendente per questo gruppo".to_string())
        }
        Err(e) => {
            let _ = tx.rollback().await;
            Err(format!("500|Errore DB: {}", e))
        }
    }
}