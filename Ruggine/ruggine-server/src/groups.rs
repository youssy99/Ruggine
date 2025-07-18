use crate::database::crea_gruppo;
use ruggine_models::{ChatMessage, MessageType};
use std::net::SocketAddr;
use std::sync::Arc;
use sqlx::SqlitePool;
use log::info;

pub async fn handle_create_group(
    chat_msg: &ChatMessage,
    _addr: SocketAddr,
    pool: Arc<SqlitePool>,
) -> Option<ChatMessage> {
    if let MessageType::CreateGroup { group_name } = &chat_msg.content {
        let username = &chat_msg.from;

        match crea_gruppo(&pool, group_name, username).await {
            Ok(true) => {
                info!("Gruppo '{}' creato da {}", group_name, username);
                Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: username.clone(),
                        text: format!("Gruppo '{}' creato con successo", group_name),
                    },
                })
            }
            Ok(false) => {
                Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: username.clone(),
                        text: format!("Il gruppo '{}' esiste già", group_name),
                    },
                })
            }
            Err(e) => {
                Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: username.clone(),
                        text: format!("Errore nella creazione del gruppo '{}': {}", group_name, e),
                    },
                })
            }
        }
    } else {
        None
    }
}

pub async fn handle_group_message(
    msg: &ChatMessage,
    addr: SocketAddr,
    pool: Arc<SqlitePool>,
) -> Option<ChatMessage> {
    info!("[groups] Gestione richiesta gruppo da {}: {:?}", addr, msg);

    match &msg.content {
        MessageType::Invite { user, group } => {
            info!("[groups] Invito utente {} al gruppo {}", user, group);

            // Controllo esistenza utente
            let user_exists = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM utenti WHERE username = ?"
            )
            .bind(user)
            .fetch_one(&*pool)
            .await
            .unwrap_or(0) > 0;

            if !user_exists {
                return Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: msg.from.clone(),
                        text: format!("Errore: utente '{}' non esiste.", user),
                    },
                });
            }

            // Controllo esistenza gruppo
            let group_exists = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM gruppi WHERE nome = ?"
            )
            .bind(group)
            .fetch_one(&*pool)
            .await
            .unwrap_or(0) > 0;

            if !group_exists {
                return Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: msg.from.clone(),
                        text: format!("Errore: gruppo '{}' non esiste.", group),
                    },
                });
            }

            // Se tutto ok, conferma invito (poi in futuro inserisci logica invito vera)
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Invite {
                    user: user.clone(),
                    group: group.clone(),
                },
            })
        }

        MessageType::JoinGroup { group_name } => {
            info!("[groups] Utente {} richiede join al gruppo {}", msg.from, group_name);

            // Controllo esistenza gruppo
            let group_exists = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM gruppi WHERE nome = ?"
            )
            .bind(group_name)
            .fetch_one(&*pool)
            .await
            .unwrap_or(0) > 0;

            if !group_exists {
                return Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: msg.from.clone(),
                        text: format!("Errore: il gruppo '{}' non esiste.", group_name),
                    },
                });
            }

            // Provo ad aggiungere utente al gruppo
            match crate::database::aggiungi_utente_al_gruppo(&pool, group_name, &msg.from).await {
                Ok(true) => {
                    info!("Utente '{}' unito al gruppo '{}'", msg.from, group_name);
                    Some(ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: msg.from.clone(),
                            text: format!("Sei stato aggiunto al gruppo '{}'", group_name),
                        },
                    })
                }
                Ok(false) => {
                    Some(ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: msg.from.clone(),
                            text: format!("Sei già membro del gruppo '{}'", group_name),
                        },
                    })
                }
                Err(e) => {
                    Some(ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: msg.from.clone(),
                            text: format!("Errore nell'aggiunta al gruppo '{}': {}", group_name, e),
                        },
                    })
                }
            }
        }

        _ => None,
    }
}