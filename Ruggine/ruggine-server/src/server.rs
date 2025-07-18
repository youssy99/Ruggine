use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;
use log::info;
use std::net::SocketAddr;
use std::process;
use futures_util::{StreamExt, SinkExt};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, Mutex};
use sqlx::SqlitePool;
use serde_json;

use crate::messages::{validate_incoming_message, validate_get_messages_request, handle_chat_message, handle_get_messages};
use crate::database::{init_db,registra_utente, login_utente};
use ruggine_models::{
    MessageType, ServerResponse, IncomingMessage, OutgoingMessage, PersistentMessage, GetMessagesRequest,
};
use crate::groups::{handle_create_group, handle_group_message};

#[derive(Debug, Clone)]
pub struct UserInfo {
    pub id_utente: i64,
    pub username: String,
}

pub type Tx = mpsc::UnboundedSender<Message>;
pub type Users = Arc<RwLock<HashMap<i64, (UserInfo, Tx)>>>;

pub async fn run(addr: &str, db: SqlitePool) {
    let db = Arc::new(db);
    let users: Users = Arc::new(RwLock::new(HashMap::new()));
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            log::error!("Impossibile avviare il server su {}: {}", addr, e);
            process::exit(1);
        }
    };
    info!("Server listening on {}", addr);

    loop {
        match listener.accept().await {
            Ok((stream, socket_addr)) => {
                let users = users.clone();
                let db = db.clone();
                tokio::spawn(handle_connection(stream, socket_addr, users, db));
            }
            Err(e) => {
                log::error!("Errore nell'accettare una connessione: {}", e);
            }
        }
    }
}

async fn send_error(write: Arc<Mutex<impl SinkExt<Message> + Unpin>>, error_msg: &str) {
    // formato "code|message"
    let (code, msg) = match error_msg.split_once('|') {
        Some((c, m)) => {
            let code_num = c.trim().parse::<u16>().unwrap_or(500);
            (code_num, m.trim())
        }
        None => (500, error_msg),
    };
    let error_json = serde_json::json!({
        "type": "Error",
        "code": code,
        "error": msg
    })
    .to_string();
    let mut w = write.lock().await;
    let _ = w.send(Message::Text(error_json)).await;
}

async fn handle_connection(
    stream: tokio::net::TcpStream,
    addr: SocketAddr,
    users: Users,
    db: Arc<SqlitePool>,
) {
    let ws_stream = match accept_async(stream).await {
        Ok(ws) => ws,
        Err(e) => {
            info!("WebSocket handshake failed: {}", e);
            return;
        }
    };
    info!("New WebSocket connection: {}", addr);

    let (write, mut read) = ws_stream.split();
    let write = Arc::new(Mutex::new(write));
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let mut id_utente: i64 = 0;
    let mut username: Option<String> = None;

    // Primo messaggio: REGISTER o LOGIN obbligatorio
    let first_msg = match read.next().await {
        Some(Ok(Message::Text(txt))) => txt,
        _ => {
            info!("Connessione chiusa o primo messaggio non valido da {}", addr);
            return;
        }
    };

    let msg_type = match serde_json::from_str::<MessageType>(&first_msg) {
        Ok(msg) => msg,
        Err(e) => {
            info!("Errore deserializzazione primo messaggio da {}: {}", addr, e);
            send_error(write.clone(), &format!("400|Errore deserializzazione JSON: {}", e)).await;
            return;
        }
    };
    println!("Ricevuto primo messaggio: {:?}", msg_type);
    match &msg_type {
        MessageType::Register { username: u, password: p } => {
            match registra_utente(&db, u, p).await {
                Ok(id) => {
                    id_utente = id;
                    users.write().await.insert(
                        id_utente,
                        (
                            UserInfo {
                                id_utente,
                                username: u.clone(),
                            },
                            tx.clone(),
                        ),
                    );
                    username = Some(u.clone());
                    info!("Registrazione riuscita per {}", u);
                    let response = ServerResponse::NewMessage {
                        message: OutgoingMessage {
                            message_id: 0,
                            sender_id: 0,
                            sender_name: "server".to_string(),
                            content: format!("Registrazione riuscita"),
                            timestamp: chrono::Utc::now().to_rfc3339(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                }
                Err(e) => {
                    info!("Errore registrazione {}: {}", u, e);
                    send_error(write.clone(), "409|Errore: utente già registrato").await;
                    return;
                }
            }
        }
        MessageType::Login { id: _, username: u, password: p } => {
            match login_utente(&db, u, p).await {
                Ok(Some(id)) => {
                    id_utente = id;
                    users.write().await.insert(
                        id_utente,
                        (
                            UserInfo {
                                id_utente,
                                username: u.clone(),
                            },
                            tx.clone(),
                        ),
                    );
                    username = Some(u.clone());
                    let response = ServerResponse::NewMessage {
                        message: OutgoingMessage {
                            message_id: 0,
                            sender_id: 0,
                            sender_name: "server".to_string(),
                            content: format!("Login riuscito"),
                            timestamp: chrono::Utc::now().to_rfc3339(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                }
                Ok(None) => {
                    send_error(write.clone(), "401|Credenziali errate").await;
                    return;
                }
                Err(e) => {
                    info!("Errore login {}: {}", u, e);
                    send_error(write.clone(), "500|Errore interno login").await;
                    return;
                }
            }
        }
        _ => {
            send_error(
                write.clone(),
                "400|Richiesta non valida, serve Login o Register come primo messaggio",
            )
            .await;
            return;
        }
    }

    // Spawn task per inviare messaggi al client
    let write_clone = write.clone();
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let mut w = write_clone.lock().await;
            if let Err(e) = w.send(msg).await {
                info!("Errore invio su WebSocket: {}", e);
                break;
            }
        }
    });

    // Loop principale di lettura messaggi client
    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(txt)) => {
                // Parsing e dispatch dei messaggi
                match serde_json::from_str::<MessageType>(&txt) {
                    Ok(msg_type) => {
                        println!("Ricevuto messaggio: {:?}", msg_type);
                        match msg_type {
                            MessageType::Text { message } => {
                                if let Err(err_msg) = validate_incoming_message(&message) {
                                    send_error(write.clone(), &err_msg).await;
                                    continue;
                                }
                                if let Err(err_msg) =
                                    handle_chat_message(&message, addr, db.clone(), users.clone(), id_utente).await
                                {
                                    send_error(write.clone(), &err_msg).await;
                                }
                            }
                            MessageType::GetMessages { request } => {
                                if let Err(err_msg) = validate_get_messages_request(&request) {
                                    send_error(write.clone(), &err_msg).await;
                                    continue;
                                }
                                match handle_get_messages(&request, db.clone(), users.clone(), id_utente).await {
                                    Ok(messages) => {
                                        let server_response = ServerResponse::MessageHistory { messages };
                                        let json = serde_json::to_string(&server_response).unwrap();
                                        let mut w = write.lock().await;
                                        let _ = w.send(Message::Text(json)).await;
                                    }
                                    Err(err_msg) => {
                                        send_error(write.clone(), &err_msg).await;
                                    }
                                }
                            }
                            MessageType::CreateGroup { group_name } => {
                                if let Some(ref user) = username {
                                    let response = handle_create_group(&group_name, user.as_str(), db.clone()).await;
                                    match serde_json::to_string(&response) {
                                        Ok(json) => {
                                            let mut w = write.lock().await;
                                            let _ = w.send(Message::Text(json)).await;
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore serializzazione risposta: {}", e)).await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            // Gestione altri tipi di messaggi
                            MessageType::Invite { .. } | MessageType::JoinGroup { .. } => {
    if let Some(ref user) = username {
        let response = handle_group_message(&msg_type, user.as_str(), db.clone()).await;
        println!("Risposta: {:?}", response);

        // Se è un invito e la risposta include l'id utente invitato, notifichiamolo
        if let MessageType::Invite { user: invited_user_id, .. } = &msg_type {
    if let ServerResponse::InviteSent { group_name, .. } = &response {
        let users_map = users.read().await;
        println!("Invito inviato a: {}", invited_user_id);
        /*
        if let Some((_info, tx)) = users_map.get(invited_user_id) {
            let notif = ServerResponse::InviteNotification {
                group_name: group_name.clone(),
            };
            if let Ok(json) = serde_json::to_string(&notif) {
                let _ = tx.send(Message::Text(json));
            }
        }
        */
    }
}

        // Risposta al mittente
        match serde_json::to_string(&response) {
            Ok(json) => {
                let mut w = write.lock().await;
                let _ = w.send(Message::Text(json)).await;
            }
            Err(e) => {
                send_error(write.clone(), &format!("500|Errore serializzazione risposta: {}", e)).await;
            }
        }
    } else {
        send_error(write.clone(), "401|Utente non autenticato").await;
    }
}
                            _ => {
                                // Altri messaggi come Invite, CreateGroup, JoinGroup
                                // Qui potresti aggiungere i gestori necessari
                            }
                        }
                    }
                    Err(e) => {
                        send_error(write.clone(), &format!("400|Errore deserializzazione JSON: {}", e)).await;
                    }
                }
            }
            Ok(_) => {}
            Err(e) => {
                info!("Errore ricezione da {}: {}", addr, e);
                break;
            }
        }
    }

    info!("Connessione chiusa: {}", addr);
    if let Some(_) = username {
        users.write().await.remove(&id_utente);
        info!("Utente {} rimosso dalla mappa utenti attivi", id_utente);
    }
}