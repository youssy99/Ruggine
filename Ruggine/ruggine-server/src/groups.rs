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
        Ok(Some(group_id)) => {
            info!("Gruppo '{}' creato da {} con ID {}", group_name, username, group_id);
            ServerResponse::GroupCreated { group_id }
        }
        Ok(None) => ServerResponse::Error {
            code: 409,
            error: format!("Il gruppo '{}' esiste già", group_name),
        },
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
        MessageType::Invite { user_id, group_id } => {
            info!("[groups] Invito utente '{}' al gruppo '{}'", user_id, group_id);

            // 1. Recupera ID utente
            let invited_user_id = match sqlx::query_scalar::<_, i64>(
                "SELECT id FROM utenti WHERE id = ?"
            )
            .bind(user_id)
            .fetch_optional(&*pool)
            .await
            {
                Ok(Some(id)) => id,
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Utente '{}' non esiste.", user_id),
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
            let group_name = match sqlx::query_scalar::<_, String>(
                "SELECT nome FROM gruppi WHERE id = ?"
            )
            .bind(group_id)
            .fetch_optional(&*pool)
            .await
            {
                Ok(Some(name)) => {
                    name
                },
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
            return ServerResponse::InviteSent {
                group_name,
                invited_user_id,
            };
        }
        MessageType::JoinGroup { group_name } => {
            //info!("[groups] Utente '{}' richiede join al gruppo '{}'", username, group_name);

            let group_id = match sqlx::query_scalar::<_, i64>(
                "SELECT id FROM gruppi WHERE nome = ?"
            )
            .bind(group_name)
            .fetch_optional(&*pool)
            .await
            {
                Ok(Some(id)) => {
                    id
                },
                Ok(None) => {
                    return ServerResponse::Error {
                        code: 404,
                        error: format!("Gruppo '{}' non esiste.", group_name),
                    };
                }
                Err(e) => {
                    return ServerResponse::Error {
                        code: 500,
                        error: format!("Errore DB (gruppo): {}", e),
                    };
                }
            };

            match aggiungi_utente_al_gruppo(&pool, &user_id, &group_id).await {
                Ok(true) => ServerResponse::NewMessage {
                    message: OutgoingMessage {
                        message_id: 0,
                        sender_id: 0,
                        sender_name: "server".to_string(),
                        content: format!("Sei stato aggiunto al gruppo '{}'", group_name),
                        recipient_id: *user_id,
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