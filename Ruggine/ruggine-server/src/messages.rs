use ruggine_models::{ChatMessage, MessageType};
use std::net::SocketAddr;
use std::sync::Arc;
use sqlx::SqlitePool;
use log::info;

pub async fn handle_chat_message(
    msg: &ChatMessage,
    addr: SocketAddr,
    pool: Arc<SqlitePool>,
) -> Option<ChatMessage> {
    info!("[messages] Gestione messaggio chat da {}: {:?}", addr, msg);
    
    match &msg.content {
        MessageType::Text { to, text } => {
            info!("[messages] Messaggio da {} a {}: {}", msg.from, to, text);

            // Esempio: potresti salvare il messaggio nel DB
            // let _ = sqlx::query!("INSERT INTO messaggi (mittente, destinatario, testo) VALUES (?, ?, ?)", msg.from, to, text)
            //     .execute(&*pool)
            //     .await;

            // Risposta di conferma
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Text { 
                    to: to.clone(), 
                    text: format!("Ricevuto: {}", text),
                },
            })
        }
        _ => None, // Nessuna risposta per altri tipi
    }
}
