use crate::database::{crea_gruppo, aggiungi_utente_al_gruppo};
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
        Ok(true) => {
            info!("Gruppo '{}' creato da {}", group_name, username);
            ServerResponse::NewMessage {
                message: OutgoingMessage {
                    message_id: 0, // qui metti id reale se vuoi
                    sender_id: 0,  // id server o 0
                    sender_name: "server".to_string(),
                    content: format!("Gruppo '{}' creato con successo", group_name),
                    timestamp: chrono::Utc::now().to_rfc3339(),
                }
            }
        }
        Ok(false) => ServerResponse::Error {
            code: 409,
            error: format!("Il gruppo '{}' esiste già", group_name),
        },
        Err(e) => ServerResponse::Error {
            code: 500,
            error: format!("Errore nella creazione del gruppo '{}': {}", group_name, e),
        }
    }
}

pub async fn handle_group_message(
    msg: &MessageType,
    username: &str,
    pool: Arc<SqlitePool>,
) -> ServerResponse {
    match msg {
        MessageType::Invite { user, group } => {
            info!("[groups] Invito utente '{}' al gruppo '{}'", user, group);

            // 1. Recupera ID utente
            let invited_user_id = match sqlx::query_scalar::<_, i64>(
                "SELECT id FROM utenti WHERE username = ?"
            )
            .bind(user)
            .fetch_optional(&*pool)
            .await
            {
                Ok(Some(id)) => id,
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Utente '{}' non esiste.", user),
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
            let group_exists = match sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM gruppi WHERE nome = ?"
            )
            .bind(group)
            .fetch_one(&*pool)
            .await
            {
                Ok(count) => count > 0,
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            if !group_exists {
                return ServerResponse::Error {
                    code: 404,
                    error: format!("Gruppo '{}' non esiste.", group),
                };
            }

            // 3. Aggiunta al gruppo
            match aggiungi_utente_al_gruppo(&pool, group, user).await {
                Ok(true) => {
                    ServerResponse::InviteSent {
                        invited_user_id,
                        group_name: group.clone(),
                    }
                }
                Ok(false) => ServerResponse::Error {
                    code: 409,
                    error: format!("Utente '{}' è già membro del gruppo '{}'", user, group),
                },
                Err(e) => ServerResponse::Error {
                    code: 500,
                    error: format!("Errore durante aggiunta a gruppo: {}", e),
                }
            }
        }

        MessageType::JoinGroup { group_name } => {
            info!("[groups] Utente '{}' richiede join al gruppo '{}'", username, group_name);

            let group_exists = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM gruppi WHERE nome = ?"
            )
            .bind(group_name)
            .fetch_one(&*pool)
            .await
            .unwrap_or(0) > 0;

            if !group_exists {
                return ServerResponse::Error {
                    code: 404,
                    error: format!("Il gruppo '{}' non esiste.", group_name),
                };
            }

            match aggiungi_utente_al_gruppo(&pool, group_name, username).await {
                Ok(true) => ServerResponse::NewMessage {
    message: OutgoingMessage {
        message_id: 0,
        sender_id: 0,
        sender_name: "server".to_string(),
        content: format!("Sei stato aggiunto al gruppo '{}'", group_name),
        timestamp: chrono::Utc::now().to_rfc3339(),
    }
},
                Ok(false) => ServerResponse::Error {
                    code: 409,
                    error: format!("Sei già membro del gruppo '{}'", group_name),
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