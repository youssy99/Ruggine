/*use ruggine_models::{ChatMessage, MessageType};
use std::net::SocketAddr;
use log::info;

pub async fn handle_user_message(msg: &ChatMessage, addr: SocketAddr) -> Option<ChatMessage> {
    info!("[users] Gestione richiesta utente da {}: {:?}", addr, msg);
    
    // Esempio di risposta per il caso Register
    match &msg.content {
        MessageType::Register { username,password } => {
            info!("[users] Registrazione utente: {}", username);
            // Qui in futuro: logica di registrazione (controllo duplicati, salvataggio, ecc.)
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Register { username: username.clone(), password: password.clone() }, // Password non inviata per sicurezza
            })
        }
        MessageType::Login { username, password } => {
            info!("[users] Login utente: {}", username);
            // Qui in futuro: logica di login (verifica esistenza, autenticazione, ecc.)
            Some(ChatMessage {
                from: "server".to_string(),
                content: MessageType::Login { username: username.clone(), password: password.clone() },
            })
        }
        _ => None, // Nessuna risposta per altri tipi
    }
} */