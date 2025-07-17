use ruggine_models::{MessageType, PersistentMessage, IncomingMessage, OutgoingMessage, GetMessagesRequest, ServerResponse};
use std::net::SocketAddr;
use log::info;
use sqlx::SqlitePool;
use crate::database;
use crate::server::{Users, UserInfo, Tx};
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;
use tokio::sync::Mutex;
use std::sync::Arc;
use futures_util::SinkExt;

pub fn validate_incoming_message(msg: &IncomingMessage) -> Result<(), String> {
    if msg.content.trim().is_empty() {
        return Err("Il campo 'content' non può essere vuoto".to_string());
    }
    if msg.timestamp.trim().is_empty() {
        return Err("Il campo 'timestamp' non può essere vuoto".to_string());
    }
    match (msg.group_id, msg.recipient_id) {
        (Some(gid), Some(rid)) => {
            return Err("Solo uno tra 'group_id' e 'recipient_id' può essere presente".to_string());
        }
        (Some(gid), None) => {
            if gid <= 0 {
                return Err("'group_id' deve essere un intero positivo".to_string());
            }
        }
        (None, Some(rid)) => {
            if rid <= 0 {
                return Err("'recipient_id' deve essere un intero positivo".to_string());
            }
        }
        (None, None) => {
            return Err("Deve essere presente uno tra 'group_id' o 'recipient_id'".to_string());
        }
    }
    Ok(())
}

pub fn validate_get_messages_request(req: &GetMessagesRequest) -> Result<(), String> {
    match (req.group_id, req.recipient_id) {
        (Some(gid), Some(rid)) => {
            return Err("Solo uno tra 'group_id' e 'recipient_id' può essere presente".to_string());
        }
        (Some(gid), None) => {
            if gid <= 0 {
                return Err("'group_id' deve essere un intero positivo".to_string());
            }
        }
        (None, Some(rid)) => {
            if rid <= 0 {
                return Err("'recipient_id' deve essere un intero positivo".to_string());
            }
        }
        (None, None) => {
            return Err("Deve essere presente uno tra 'group_id' o 'recipient_id'".to_string());
        }
    }
    if let Some(limit) = req.limit {
        if limit <= 0 {
            return Err("'limit' deve essere un intero positivo".to_string());
        }
    }
    if let Some(before_id) = req.before_id {
        if before_id <= 0 {
            return Err("'before_id' deve essere un intero positivo".to_string());
        }
    }
    if let Some(before) = &req.before {
        if before.trim().is_empty() {
            return Err("'before' non può essere una stringa vuota".to_string());
        }
    }
    Ok(())
}

pub async fn handle_chat_message(message: &IncomingMessage, addr: SocketAddr, db: SqlitePool, users: Users, id_utente: i64) -> Result<(), String> {
    info!("[messages] Gestione messaggio chat da {}: {:?}", addr, message);
    let users_map = users.read().await;
    let sender_info = match users_map.get(&id_utente) {
        Some((info, _tx)) => info,
        None => {
            return Err("Utente non trovato in users map".to_string()); //non dovrebbe capitare
        }
    };
    let persistent = PersistentMessage {
        sender_id: sender_info.id_utente,
        group_id: message.group_id,
        recipient_id: message.recipient_id,
        content: message.content.clone(),
        timestamp: message.timestamp.clone(),
    };
    let message_id = match database::save_message(&db, &persistent).await {
        Ok(id) => id,
        Err(e) => {
            return Err(format!("Errore salvataggio messaggio: {}", e));
        }
    };
    // --- Inoltro messaggio ---
    let outgoing = OutgoingMessage {
        message_id,
        sender_id: sender_info.id_utente,
        sender_name: sender_info.username.clone(),
        content: message.content.clone(),
        timestamp: message.timestamp.clone(),
    };
    let server_response = ServerResponse::NewMessage { message: outgoing };
    let response_json = serde_json::to_string(&server_response).unwrap();
    
    // Messaggio privato
    if let Some(recipient_id) = message.recipient_id {
        if let Some((_info, tx)) = users_map.get(&recipient_id) {
            let _ = tx.send(WsMessage::Text(response_json.clone()));
        } else {
            info!("Destinatario {} non connesso", recipient_id);
        }
    }
    // Messaggio di gruppo (placeholder: qui va recuperata la lista membri del gruppo dal db)
    else if let Some(group_id) = message.group_id {
        // TODO: recupera membri gruppo dal db
        // Qui per ora mando a tutti gli utenti connessi (solo per test)
        for (_uid, (_info, tx)) in users_map.iter() {
            let _ = tx.send(WsMessage::Text(response_json.clone()));
        }
    }
    Ok(())
}

pub async fn handle_get_messages(request: &GetMessagesRequest, db: SqlitePool, users: Users, id_utente: i64) -> Result<Vec<OutgoingMessage>, String> {
    let db_results = match crate::database::get_messages(&db, request).await {
        Ok(res) => res,
        Err(e) => {
            return Err(format!("Errore query get_messages: {}", e));
        }
    };
    let messages: Vec<OutgoingMessage> = db_results.into_iter().map(|(message_id, sender_id, content, timestamp, username)| {
        OutgoingMessage {
            message_id,
            sender_id,
            sender_name: username,
            content,
            timestamp,
        }
    }).collect();
    Ok(messages)
} 