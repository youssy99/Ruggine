use crate::database::crea_gruppo;
use ruggine_models::{ChatMessage, MessageType};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use rusqlite::Connection;
use log::info;

pub async fn handle_create_group(
    chat_msg: &ChatMessage,
    _addr: SocketAddr,
    db: Arc<Mutex<Connection>>,
) -> Option<ChatMessage> {
    if let MessageType::CreateGroup { group_name } = &chat_msg.content {
        let username = &chat_msg.from;
        let conn = db.lock().await;

        match crea_gruppo(&conn, group_name, username) {
            Ok(_) => {
                info!("Gruppo '{}' creato da {}", group_name, username);

                Some(ChatMessage {
                    from: "server".to_string(),
                    content: MessageType::Text {
                        to: username.clone(),
                        text: format!("Gruppo '{}' creato con successo", group_name),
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


pub async fn handle_group_message(msg: &ChatMessage, addr: SocketAddr) -> Option<ChatMessage> {
    info!("[groups] Gestione richiesta gruppo da {}: {:?}", addr, msg);
    
    // Esempio di risposta per il caso Invite
    match &msg.content {
        MessageType::Invite { user, group } => {
            info!("[groups] Invito utente {} al gruppo {}", user, group);
            // Qui in futuro: logica di invito (verifica esistenza utente/gruppo, invio notifica, ecc.)
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Invite { user: user.clone(), group: group.clone() },
            })
        }
        _ => None, // Nessuna risposta per altri tipi
    }
} 