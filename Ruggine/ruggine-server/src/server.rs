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

// Struttura globale utenti -> sender
// Da inizializzare in main/run e passare alle connessioni
pub type Tx = mpsc::UnboundedSender<Message>;
pub type Users = Arc<RwLock<HashMap<String, Tx>>>;

pub async fn run(addr: &str) {
    // Inizializza la mappa globale utenti->sender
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
                // Il server continua a funzionare
            }
        }
    }
}

// Modifica la firma per accettare la mappa utenti
async fn handle_connection(stream: tokio::net::TcpStream, addr: SocketAddr, users: Users) {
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
    // Crea un canale per invio messaggi a questo client
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    // Username da associare dopo login
    let mut username: Option<String> = None;

    // --- Aspetta il primo messaggio: deve essere Register o Login ---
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
        MessageType::Register { username: u, .. } | MessageType::Login { username: u, .. } => {
            users.write().await.insert(u.clone(), tx.clone());
            username = Some(u.clone());
            // Rispondi al client (opzionale)
            if let Some(response) = crate::users::handle_user_message(&chat_msg, addr).await {
                let json = serde_json::to_string(&response).unwrap();
                let mut w = write.lock().await;
                if let Err(e) = w.send(Message::Text(json)).await {
                    info!("Errore nell'inviare risposta a {}: {}", addr, e);
                }
            }
        }
        _ => {
            info!("Primo messaggio non è Register/Login da {}", addr);
            // Puoi anche inviare un messaggio di errore qui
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

    // --- Ora ricevi i messaggi "normali" ---
    while let Some(msg) = read.next().await {
        match msg {
            Ok(msg) => {
                info!("Ricevuto da {}: {:?}", addr, msg);
                if let Message::Text(txt) = &msg {
                    match serde_json::from_str::<ChatMessage>(txt) {
                        Ok(chat_msg) => {
                            info!("Messaggio deserializzato da {}: {:?}", addr, chat_msg);
                            match &chat_msg.content {
                                MessageType::Register { .. } | MessageType::Login { .. } => {
                                    // Ignora: già autenticato
                                }
                                MessageType::Invite { .. } => {
                                    if let Some(response) = crate::groups::handle_group_message(&chat_msg, addr).await {
                                        let json = serde_json::to_string(&response).unwrap();
                                        let mut w = write.lock().await;
                                        if let Err(e) = w.send(Message::Text(json)).await {
                                            info!("Errore nell'inviare risposta a {}: {}", addr, e);
                                        }
                                    }
                                }
                                MessageType::Text { .. } => {
                                    if let Some(response) = crate::messages::handle_chat_message(&chat_msg, addr).await {
                                        let json = serde_json::to_string(&response).unwrap();
                                        let mut w = write.lock().await;
                                        if let Err(e) = w.send(Message::Text(json)).await {
                                            info!("Errore nell'inviare risposta a {}: {}", addr, e);
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            info!("Errore deserializzazione JSON da {}: {}", addr, e);
                        }
                    }
                }
            }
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
