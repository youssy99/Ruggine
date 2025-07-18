// Modulo per la gestione delle connessioni WebSocket e dispatch dei messaggi

use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;
use log::info;
use std::net::SocketAddr;
use std::process;
use futures_util::{StreamExt, SinkExt};
use ruggine_models::{ChatMessage, MessageType};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, Mutex};
use crate::database::{init_db, registra_utente, login_utente};
use sqlx::SqlitePool;

pub type Tx = mpsc::UnboundedSender<Message>;
pub type Users = Arc<RwLock<HashMap<String, Tx>>>;

pub async fn run(addr: &str) {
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
                tokio::spawn(handle_connection(stream, socket_addr, users));
            }
            Err(e) => {
                log::error!("Errore nell'accettare una connessione: {}", e);
            }
        }
    }
}

async fn handle_connection(stream: tokio::net::TcpStream, addr: SocketAddr, users: Users) {
    let pool = Arc::new(SqlitePool::connect("sqlite:database.db").await.unwrap());
    init_db(&pool).await.expect("Errore nell'inizializzazione del database");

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
    let mut username: Option<String> = None;

    let first_msg = match read.next().await {
        Some(Ok(Message::Text(txt))) => txt,
        _ => {
            info!("Connessione chiusa o primo messaggio non valido da {}", addr);
            return;
        }
    };

    let chat_msg = match serde_json::from_str::<ChatMessage>(&first_msg) {
        Ok(msg) => msg,
        Err(e) => {
            info!("Errore deserializzazione primo messaggio da {}: {}", addr, e);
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
                }
            }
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
            return;
        }
    }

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
            Ok(Message::Text(txt)) => {
                match serde_json::from_str::<ChatMessage>(&txt) {
                    Ok(chat_msg) => {
                        info!("Messaggio deserializzato da {}: {:?}", addr, chat_msg);
                        match &chat_msg.content {
                            MessageType::Invite { .. } => {
                                if let Some(response) = crate::groups::handle_group_message(
                                    &chat_msg,
                                    addr,
                                    pool.clone(),
                                ).await {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let mut w = write.lock().await;
                                    let _ = w.send(Message::Text(json)).await;
                                }
                            }
                            MessageType::CreateGroup { .. } => {
                                if let Some(response) = crate::groups::handle_create_group(
                                    &chat_msg,
                                    addr,
                                    pool.clone(),
                                ).await {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let mut w = write.lock().await;
                                    let _ = w.send(Message::Text(json)).await;
                                }
                            }
                            MessageType::JoinGroup { group_name } => {
                                if let Some(response) = crate::groups::handle_group_message(
                                    &chat_msg,
                                    addr,
                                    pool.clone(),
                                ).await {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let mut w = write.lock().await;
                                    let _ = w.send(Message::Text(json)).await;
                                }
                            }
                            MessageType::Text { .. } => {
                                if let Some(response) = crate::messages::handle_chat_message(
                                    &chat_msg,
                                    addr,
                                    pool.clone(),
                                ).await {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let mut w = write.lock().await;
                                    let _ = w.send(Message::Text(json)).await;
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