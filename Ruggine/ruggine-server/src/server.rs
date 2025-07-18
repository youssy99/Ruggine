// Modulo per la gestione delle connessioni WebSocket e dispatch dei messaggi

use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;
use log::info;
use std::net::SocketAddr;
use std::process;
use futures_util::{StreamExt, SinkExt};  // per split e ciclo di lettura WebSocket
use ruggine_models::MessageType;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, Mutex};
use sqlx::SqlitePool;
use crate::messages::{validate_incoming_message, validate_get_messages_request};

#[derive(Debug, Clone)]
pub struct UserInfo {
    pub id_utente: i64,
    pub username: String,
}
use crate::database::{init_db, registra_utente, login_utente};
pub type Tx = mpsc::UnboundedSender<Message>;
pub type Users = Arc<RwLock<HashMap<i64, (UserInfo, Tx)>>>;

pub async fn run(addr: &str, db: SqlitePool) {
    let users: Users = Arc::new(RwLock::new(HashMap::new()));
    let listener = match TcpListener::bind(&addr).await {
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
    let (code, msg) = match error_msg.split_once('|') {
        Some((c, m)) => {
            let code_num = c.trim().parse::<u16>().unwrap_or(500); //500 non dovrebbe succedere se cose fatte bene
            (code_num, m.trim())
        },
        None => (500, error_msg), //non dovrebbe succedere se cose fatte bene
    };
    let error_json = serde_json::json!({
        "type": "Error",
        "code": code,
        "error": msg
    }).to_string();
    let mut w = write.lock().await;
    let _ = w.send(Message::Text(error_json)).await;
}

async fn handle_connection(stream: tokio::net::TcpStream, addr: SocketAddr, users: Users, db: SqlitePool) {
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
    // Username da associare dopo login
    let id_utente: i64;

    
    let mut username: Option<String> = None;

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

    match &chat_msg.content {
        MessageType::Register { username: u, password: p } => {
            let result = registra_utente(&pool, u, p).await;
            match result {
                Ok(_) => {
                    users.write().await.insert(u.clone(), tx.clone());
                    username = Some(u.clone());
                    info!("Registrazione riuscita per {}", u);
                    let response = ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: u.clone(),
                            text: "Registrazione riuscita".to_string(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                }
                Err(e) => {
                    info!("Errore registrazione {}: {}", u, e);
                    let response = ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: u.clone(),
                            text: "Errore: utente già registrato?".to_string(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                    return;
                }
            }
        }

        MessageType::Login { username: u, password: p } => {
            let result = login_utente(&pool, u, p).await;
            match result {
                Ok(true) => {
                    users.write().await.insert(u.clone(), tx.clone());
                    username = Some(u.clone());
                    info!("Login riuscito per {}", u);
                    let response = ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: u.clone(),
                            text: "Login riuscito".to_string(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                }
                Ok(false) => {
                    info!("Login fallito per {}", u);
                    let response = ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: u.clone(),
                            text: "Credenziali errate".to_string(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                    return;
                }
                Err(e) => {
                    info!("Errore login {}: {}", u, e);
                    let response = ChatMessage {
                        from: "server".to_string(),
                        content: MessageType::Text {
                            to: u.clone(),
                            text: "Errore interno login".to_string(),
                        },
                    };
                    let json = serde_json::to_string(&response).unwrap();
                    let mut w = write.lock().await;
                    let _ = w.send(Message::Text(json)).await;
                    return;
    match &msg_type {
        MessageType::Login { id,username } => {
            users.write().await.insert(*id, (UserInfo { id_utente: *id, username: username.clone() }, tx.clone()));
            id_utente = *id;
            /*
            // Quando inserisci un utente dopo login/registrazione:
            // users.write().await.insert(id_utente, (UserInfo { id_utente, username: username.clone() }, tx.clone()));
            // Quando rimuovi:
            // users.write().await.remove(&id_utente);
            // Quando cerchi:
            // users.read().await.get(&id_utente)
            id_utente = ... (da login/registrazione)
            // Rispondi al client (opzionale)
            if let Some(response) = crate::users::handle_user_message(&msg_type, addr).await {
                let json = serde_json::to_string(&response).unwrap();
                let mut w = write.lock().await;
                if let Err(e) = w.send(Message::Text(json)).await {
                    info!("Errore nell'inviare risposta a {}: {}", addr, e);
                }
            }
            */
        }

        _ => {
            info!("Primo messaggio non è Register/Login da {}", addr);
            let response = ChatMessage {
                from: "server".to_string(),
                content: MessageType::Text {
                    to: "unknown".to_string(),
                    text: "Errore: il primo messaggio deve essere Register o Login".to_string(),
                },
            };
            let json = serde_json::to_string(&response).unwrap();
            let mut w = write.lock().await;
            let _ = w.send(Message::Text(json)).await;
            // Puoi anche inviare un messaggio di errore qui
            send_error(write.clone(), "Primo messaggio non è Register/Login").await;
            return;
        }
    }

    // --- Avvia la task di invio solo dopo autenticazione ---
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

    while let Some(msg) = read.next().await {
        match msg {
            Ok(msg) => {
                info!("Ricevuto da {}: {:?}", addr, msg);
                if let Message::Text(txt) = &msg {
                    let msg_type = match serde_json::from_str::<MessageType>(txt) {
                        Ok(msg) => msg,
                        Err(e) => {
                            send_error(write.clone(), &format!("400|Errore deserializzazione JSON: {}", e)).await;
                            continue;
                        }
                    };
                    match &msg_type {
                        MessageType::Register { .. } | MessageType::Login { .. } => {
                            // Ignora: già autenticato
                        }
                        MessageType::Invite { .. } => {
                            /*
                            if let Some(response) = crate::groups::handle_group_message(&msg_type, addr).await {
                                let json = serde_json::to_string(&response).unwrap();
                                let mut w = write.lock().await;
                                if let Err(e) = w.send(Message::Text(json)).await {
                                    info!("Errore nell'inviare risposta a {}: {}", addr, e);
                                }
                            }
                            */
                        }
                        MessageType::Text { message } => {
                            if let Err(err_msg) = validate_incoming_message(message) {
                                send_error(write.clone(), &err_msg).await;
                                continue;
                            }
                            if let Err(err_msg) = crate::messages::handle_chat_message(message, addr, db.clone(), users.clone(), id_utente).await {
                                send_error(write.clone(), &err_msg).await;
                            }
                        }
                        MessageType::GetMessages { request } => {
                            if let Err(err_msg) = validate_get_messages_request(request) {
                                send_error(write.clone(), &err_msg).await;
                                continue;
                            }
                            match crate::messages::handle_get_messages(request, db.clone(), users.clone(), id_utente).await {
                                Ok(messages) => {
                                    let server_response = ruggine_models::ServerResponse::MessageHistory { messages };
                                    let json = serde_json::to_string(&server_response).unwrap();
                                    let mut w = write.lock().await;
                                    if let Err(e) = w.send(Message::Text(json)).await {
                                        info!("Errore nell'inviare risposta a {}: {}", addr, e);
                                    }
                                }
                                Err(err_msg) => {
                                    send_error(write.clone(), &err_msg).await;
                                }
                            }
                            _ => {}
                        }
                    }
                    Err(e) => {
                        info!("Errore deserializzazione JSON da {}: {}", addr, e);
                            }
                        }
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
    if let Some(u) = username {
        users.write().await.remove(&u);
        info!("Utente {} rimosso dalla mappa utenti attivi", u);
    }
}
