use crate::database;
use crate::server::Users;
use log::info;
use ruggine_models::{
    GetMessagesRequest, IncomingMessage, OutgoingMessage, PersistentMessage, ServerResponse,
};
use sqlx::SqlitePool;
use std::net::SocketAddr;
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;

pub fn validate_incoming_message(msg: &IncomingMessage) -> Result<(), String> {
    if msg.content.trim().is_empty() {
        return Err("400|Il campo 'content' non può essere vuoto".to_string());
    }
    if msg.timestamp.trim().is_empty() {
        return Err("400|Il campo 'timestamp' non può essere vuoto".to_string());
    }
    match (msg.group_id, msg.recipient_id) {
        (Some(_gid), Some(_rid)) => {
            return Err(
                "400|Solo uno tra 'group_id' e 'recipient_id' può essere presente".to_string(),
            );
        }
        (Some(gid), None) => {
            if gid <= 0 {
                return Err("400|'group_id' deve essere un intero positivo".to_string());
            }
        }
        (None, Some(rid)) => {
            if rid <= 0 {
                return Err("400|'recipient_id' deve essere un intero positivo".to_string());
            }
        }
        (None, None) => {
            return Err("400|Deve essere presente uno tra 'group_id' o 'recipient_id'".to_string());
        }
    }
    Ok(())
}

pub fn validate_get_messages_request(req: &GetMessagesRequest) -> Result<(), String> {
    match (req.group_id, req.recipient_id) {
        (Some(_gid), Some(_rid)) => {
            return Err(
                "400|Solo uno tra 'group_id' e 'recipient_id' può essere presente".to_string(),
            );
        }
        (Some(gid), None) => {
            if gid <= 0 {
                return Err("400|'group_id' deve essere un intero positivo".to_string());
            }
        }
        (None, Some(rid)) => {
            if rid <= 0 {
                return Err("400|'recipient_id' deve essere un intero positivo".to_string());
            }
        }
        (None, None) => {
            return Err("400|Deve essere presente uno tra 'group_id' o 'recipient_id'".to_string());
        }
    }
    if let Some(limit) = req.limit {
        if limit <= 0 {
            return Err("400|'limit' deve essere un intero positivo".to_string());
        }
    }
    if let Some(before_id) = req.before_id {
        if before_id <= 0 {
            return Err("400|'before_id' deve essere un intero positivo".to_string());
        }
    }
    if let Some(before) = &req.before {
        if before.trim().is_empty() {
            return Err("400|'before' non può essere una stringa vuota".to_string());
        }
    }
    Ok(())
}

pub async fn handle_chat_message(
    message: &IncomingMessage,
    addr: SocketAddr,
    db: SqlitePool,
    users: Users,
    id_utente: i64,
) -> Result<(), String> {
    info!(
        "[messages] Gestione messaggio chat da {}: {:?}",
        addr, message
    );
    let users_map = users.read().await;
    let sender_info = match users_map.get(&id_utente) {
        Some((info, _tx)) => info,
        None => {
            return Err("500|Utente non trovato in users map".to_string());
        }
    };
    // Controllo: non puoi mandare un messaggio a te stesso
    if let Some(recipient_id) = message.recipient_id {
        if recipient_id == sender_info.id_utente {
            return Err("400|Non puoi mandare un messaggio a te stesso".to_string());
        }
    }

    // Inizia transazione per garantire atomicità
    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(e) => return Err(format!("500|Errore avvio transazione: {}", e)),
    };

    // Validazione esistenza destinatario/gruppo
    if let Some(group_id) = message.group_id {
        let exists = crate::database::group_exists(&mut *tx, group_id)
            .await
            .map_err(|e| format!("500|Errore verifica gruppo: {}", e))?;
        if !exists {
            let _ = tx.rollback().await;
            return Err("404|Gruppo non trovato".to_string());
        }
    }
    if let Some(recipient_id) = message.recipient_id {
        let exists = crate::database::user_exists(&mut *tx, recipient_id)
            .await
            .map_err(|e| format!("500|Errore verifica utente: {}", e))?;
        if !exists {
            let _ = tx.rollback().await;
            return Err("404|Utente non trovato".to_string());
        }
    }

    let persistent = PersistentMessage {
        sender_id: sender_info.id_utente,
        group_id: message.group_id,
        recipient_id: message.recipient_id,
        content: message.content.clone(),
        timestamp: message.timestamp.clone(),
    };

    let message_id = match database::save_message(&mut *tx, &persistent).await {
        Ok(id) => {
            info!("[messages] Messaggio salvato con ID: {}", id);
            id
        }
        Err(e) => {
            let _ = tx.rollback().await;
            info!("[messages] Errore salvataggio messaggio: {}", e);
            return Err(format!("500|Errore salvataggio messaggio: {}", e));
        }
    };

    // Commit
    if let Err(e) = tx.commit().await {
        return Err(format!("500|Errore commit transazione: {}", e));
    }

    // scegli un "target" unico per DM o gruppo
    let target_id = message.group_id.or(message.recipient_id).unwrap(); // è safe: validato prima

    // --- Inoltro messaggio ---
    let outgoing = OutgoingMessage {
        message_id,
        sender_id: sender_info.id_utente,
        sender_name: sender_info.username.clone(),
        content: message.content.clone(),
        recipient_id: target_id, // 0 se non è un messaggio privato
        timestamp: message.timestamp.clone(),
    };
    let server_response = ServerResponse::NewMessage { message: outgoing };
    let response_json = serde_json::to_string(&server_response).unwrap();

    // Messaggio privato
    if let Some(recipient_id) = message.recipient_id {
        // Invia al destinatario
        if let Some((_info, tx)) = users_map.get(&recipient_id) {
            let _ = tx.send(WsMessage::Text(response_json.clone()));
            println!("Messaggio inoltrato a {}: {}", recipient_id, response_json);
        } else {
            info!("Destinatario {} non connesso", recipient_id);
        }
        // Invia anche al mittente
        if let Some((_info, tx)) = users_map.get(&sender_info.id_utente) {
            let _ = tx.send(WsMessage::Text(response_json.clone()));
            println!(
                "Messaggio inoltrato anche al mittente {}: {}",
                sender_info.id_utente, response_json
            );
        }
    }
    // Messaggio di gruppo
    else if let Some(group_id) = message.group_id {
        let member_ids = match crate::database::get_group_member_ids(&db, group_id).await {
            Ok(ids) => ids,
            Err(e) => {
                info!("Errore nel recupero membri gruppo {}: {}", group_id, e);
                return Err(format!("500|Errore nel recupero membri gruppo: {}", e));
            }
        };
        for member_id in member_ids {
            if let Some((_info, tx)) = users_map.get(&member_id) {
                let _ = tx.send(WsMessage::Text(response_json.clone()));
            }
        }
    }
    Ok(())
}

pub async fn handle_get_messages(
    request: &GetMessagesRequest,
    db: SqlitePool,
    id_utente: i64,
) -> Result<Vec<OutgoingMessage>, String> {
    // Validazione esistenza destinatario/gruppo
    if let Some(group_id) = request.group_id {
        let exists = crate::database::group_exists(&db, group_id)
            .await
            .map_err(|e| format!("500|Errore verifica gruppo: {}", e))?;
        if !exists {
            return Err("404|Gruppo non trovato".to_string());
        }
    }
    if let Some(recipient_id) = request.recipient_id {
        let exists = crate::database::user_exists(&db, recipient_id)
            .await
            .map_err(|e| format!("500|Errore verifica utente: {}", e))?;
        if !exists {
            return Err("404|Utente non trovato".to_string());
        }
    }
    let db_results = match crate::database::get_messages(&db, id_utente, request).await {
        Ok(res) => res,
        Err(e) => {
            return Err(format!("500|Errore query get_messages: {}", e));
        }
    };

    let target_id = request.group_id.or(request.recipient_id).unwrap();

    let messages: Vec<OutgoingMessage> = db_results
        .into_iter()
        .map(|(message_id, sender_id, content, timestamp, username)| {
            OutgoingMessage {
                message_id,
                sender_id,
                sender_name: username,
                content,
                recipient_id: target_id, // 0 se non è un messaggio privato
                timestamp,
            }
        })
        .collect();
    Ok(messages)
}
