use ruggine_models::{ChatMessage, MessageType};
use std::net::SocketAddr;
use log::info;

pub async fn handle_chat_message(msg: &ChatMessage, addr: SocketAddr) -> Option<ChatMessage> {
    info!("[messages] Gestione messaggio chat da {}: {:?}", addr, msg);
    
    // Esempio di risposta
    match &msg.content {
        MessageType::Text { to, text } => {
            info!("[messages] Messaggio da {} a {}: {}", msg.from, to, text);
            // Qui in futuro: logica di invio messaggio (verifica destinatario, broadcast, ecc.)
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Text { to: to.clone(), text: format!("Ricevuto: {}", text) },
            })
        }
        _ => None, // Nessuna risposta per altri tipi
    }
} 