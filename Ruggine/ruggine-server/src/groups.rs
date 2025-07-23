use crate::database::{crea_gruppo, aggiungi_utente_al_gruppo, get_group_name_by_id, inserisci_invito, invito_pendente, utente_in_gruppo, accetta_invito};
use ruggine_models::{MessageType, ServerResponse, OutgoingMessage};
use std::net::SocketAddr;
use std::sync::Arc;
use sqlx::SqlitePool;
use log::info;

pub async fn handle_create_group(
    group_name: &str,
    username: &str,
    pool: Arc<SqlitePool>,
) -> ServerResponse {
    match crea_gruppo(&pool, group_name, username).await {
        Ok(group_id) => {
            info!("Gruppo '{}' creato da {} con ID {}", group_name, username, group_id);
            ServerResponse::GroupCreated { group_id }
        }
        Err(e) => ServerResponse::Error {
            code: 500,
            error: format!("Errore nella creazione del gruppo '{}': {}", group_name, e),
        },
    }
}

pub async fn handle_group_message(
    msg: &MessageType,
    user_id: &i64,
    pool: Arc<SqlitePool>,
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

            // 1. Recupera ID utente dato lo username
            let invited_user_id = match sqlx::query_scalar::<_, i64>(
                "SELECT id FROM utenti WHERE username = ?"
            )
            .bind(username)
            .fetch_optional(&*pool)
            .await
            {
                Ok(Some(id)) => id,
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Utente '{}' non esiste.", username),
                    };
                }
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (utente): {}", e),
                    };
                }
            };

            // 2. Verifica esistenza gruppo
            let group_name = match get_group_name_by_id(&pool, *group_id).await {
                Ok(Some(name)) => name,
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Gruppo '{}' non esiste.", group_id),
                    };
                }
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            // 3. Controlla se l'utente è già nel gruppo
            if utente_in_gruppo(&pool, invited_user_id, *group_id).await.unwrap_or(false) {
                return ServerResponse::Error {
                    code: 409,
                    error: format!("L'utente '{}' è già membro del gruppo.", username),
                };
            }

            // 4. Controlla se esiste già un invito pending
            if invito_pendente(&pool, invited_user_id, *group_id).await.unwrap_or(false) {
                return ServerResponse::Error {
                    code: 409,
                    error: format!("L'utente '{}' ha già un invito pendente per questo gruppo.", username),
                };
            }

            //non controllo invito gia accettato perché cosi se l'utente ha abbandonato il gruppo/è stato rimosso, non si hanno problemi

            // 5. Salva l'invito nel db
            if let Err(e) = inserisci_invito(&pool, *user_id, invited_user_id, *group_id).await {
                return ServerResponse::Error {
                    code: 500,
                    error: format!("Errore salvataggio invito: {}", e),
                };
            }

            return ServerResponse::InviteSent {
                group_name,
                invited_user_id,
                invited_username: username.clone(),
            };
        }
        MessageType::JoinGroup { group_id } => {
            // Verifica esistenza gruppo
            let group_name = match get_group_name_by_id(&pool, *group_id).await {
                Ok(Some(name)) => name,
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Gruppo '{}' non esiste.", group_id),
                    };
                }
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            // 1. Controlla se l'utente è già nel gruppo
            if utente_in_gruppo(&pool, *user_id, *group_id).await.unwrap_or(false) {
                return ServerResponse::Error {
                    code: 409,
                    error: format!("Sei già membro del gruppo '{}'", group_name),
                };
            }

            // 2. Controlla che esista un invito pending per questo utente e gruppo
            if !accetta_invito(&pool, *user_id, *group_id).await.unwrap_or(false) {
                return ServerResponse::Error {
                    code: 403,
                    error: "Non hai un invito valido per questo gruppo".to_string(),
                };
            }

            match aggiungi_utente_al_gruppo(&pool, &user_id, group_id).await {
                Ok(()) => ServerResponse::UserAddedToGroup {
                    group_id: *group_id,
                    group_name: group_name.clone(),
                    message: format!("Sei stato aggiunto al gruppo '{}'", group_name),
                },
                Err(e) => ServerResponse::Error {
                    code: 500,
                    error: format!("Errore nell'aggiunta al gruppo '{}': {}", group_name, e),
                }
            }
        }

        _ => ServerResponse::Error {
            code: 400,
            error: "Messaggio di gruppo non riconosciuto".to_string(),
        }
    }
}