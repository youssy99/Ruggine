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
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;
use serde_json;

use crate::messages::{validate_incoming_message, validate_get_messages_request, handle_chat_message, handle_get_messages};
use crate::database::{registra_utente, login_utente, get_group_members, remove_user_from_group, delete_group_by_name, leave_group_by_name, get_user_groups};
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
        MessageType::RegisterRequest { username: u, password: p } => {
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

                    let response = ServerResponse::RegisterResponse {
                        sender_name: "server".to_string(),
                        content: "Registrazione riuscita".to_string(),
                        user_id: id_utente,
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
        MessageType::LoginRequest { id: _, username: u, password: p } => {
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

                let response = ServerResponse::LoginResponse {
                    sender_name: "server".to_string(),
                    content: "Login riuscito".to_string(),
                    user_id: id_utente,
                };
                let json = serde_json::to_string(&response).unwrap();
                let mut w = write.lock().await;
                let _ = w.send(Message::Text(json)).await;
            }
            Ok(None) => {
                send_error(write.clone(), "401|Credenziali errate").await;
            }
            Err(e) => {
                info!("Errore login {}: {}", u, e);
                send_error(write.clone(), "500|Errore interno login").await;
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
                                    match response {
                                        ServerResponse::GroupCreated { group_id } => {
                                            match serde_json::to_string(&response) {
                                                Ok(json) => {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                                Err(e) => {
                                                    send_error(write.clone(), &format!("500|Errore serializzazione risposta: {}", e)).await;
                                                }
                                            }
                                        }
                                        ServerResponse::Error { code, error } => {
                                            send_error(write.clone(), &format!("{}|{}", code, error)).await;
                                        }
                                        _ => {
                                            send_error(write.clone(), "500|Risposta inattesa dal server").await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            // Gestione altri tipi di messaggi
                            MessageType::Invite { .. } | MessageType::JoinGroup { .. } => {
                                if let Some(ref user) = username {
                                    let response = handle_group_message(&msg_type, &id_utente, db.clone()).await;
                                    println!("Risposta: {:?}", response);

                                    // Se è un invito e la risposta include l'id utente invitato, notifichiamolo
                                    if let MessageType::Invite { user_id: invited_user_id, .. } = &msg_type {
                                        if let ServerResponse::InviteSent { group_name, .. } = &response {
                                            let invite_notification = ServerResponse::InviteReceived {
                                                owner_id: id_utente,
                                                group_name: group_name.clone(),
                                            };

                                            if let Ok(response_json) = serde_json::to_string(&invite_notification) {
                                                let users_read = users.read().await;
                                                if let Some((_info, tx)) = users_read.get(invited_user_id) {
                                                    if let Err(e) = tx.send(WsMessage::Text(response_json.clone())) {
                                                        eprintln!("Errore invio notifica invito a {}: {}", invited_user_id, e);
                                                    } else {
                                                        println!("Notifica invito inviata a {}: {}", invited_user_id, response_json);
                                                    }
                                                } else {
                                                    println!("Utente invitato {} non connesso, impossibile inviare notifica", invited_user_id);
                                                }
                                            } else {
                                                eprintln!("Errore serializzazione notifica invito");
                                            }
                                        } else {
                                            println!("La risposta non è un InviteSent, nessuna notifica inviata.");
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
                            MessageType::RequestUserGroups { username } => {
                                let groups = get_user_groups(&username, &db).await;
                                match groups {
                                    Ok(group_names) => {
                                        let response = ServerResponse::UserGroups { groups: group_names };
                                        if let Ok(json) = serde_json::to_string(&response) {
                                            let mut w = write.lock().await;
                                            let _ = w.send(Message::Text(json)).await;
                                        }
                                    }
                                    Err(e) => {
                                        send_error(write.clone(), &format!("500|Errore DB: {}", e)).await;
                                    }
                                }
                            }
                            MessageType::RequestGroupMembers { group_name } => {
                                if let Some(ref _username_val) = username {
                                    match get_group_members(&db, &group_name).await {
                                        Ok((group_id, members)) => {
                                            let response = ServerResponse::GroupMembers {
                                                group_id,
                                                members,
                                            };
                                            if let Ok(json) = serde_json::to_string(&response) {
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("404|{}", e)).await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            MessageType::RemoveMember { group_name, user_name } => {
                                if let Some(ref _username_val) = username {
                                    match remove_user_from_group(&db, &group_name, &user_name).await {
                                        Ok(()) => {
                                            let server_msg = OutgoingMessage {
                                                message_id: 0,
                                                sender_id: 0,
                                                sender_name: "server".to_string(),
                                                content: format!("Utente '{}' rimosso dal gruppo '{}'", user_name, group_name),
                                                recipient_id: id_utente, // Inoltro al mittente
                                                timestamp: chrono::Utc::now().timestamp().to_string(),
                                            };
                                            let response = ServerResponse::NewMessage { message: server_msg };
                                            if let Ok(json) = serde_json::to_string(&response) {
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            MessageType::DeleteGroup { group_name } => {
                                if let Some(ref username) = username {
                                    match delete_group_by_name(&db, &group_name).await {
                                        Ok(()) => {
                                            // Crea un OutgoingMessage di conferma
                                            let outgoing_msg = OutgoingMessage {
                                                message_id: 0,             // 0 o un id fittizio, visto che non è un messaggio normale
                                                sender_id: 0,              // 0 per identificare il server
                                                sender_name: "server".into(),
                                                content: format!("Gruppo '{}' cancellato con successo", group_name),
                                                recipient_id: 0,           // 0 o un id generico (oppure potresti mettere l'id dell'utente)
                                                timestamp: chrono::Utc::now().to_rfc3339(),
                                            };

                                            let response = ServerResponse::NewMessage { message: outgoing_msg };

                                            if let Ok(json) = serde_json::to_string(&response) {
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            MessageType::LeaveGroup { group_name, username } => {
                                match leave_group_by_name(&db, &username, &group_name).await {
                                    Ok(()) => {
                                        // Costruisci un OutgoingMessage di notifica (sender_id = 0, server)
                                        let msg = OutgoingMessage {
                                            message_id: 0,        // o genera un id se serve
                                            sender_id: 0,
                                            sender_name: "server".to_string(),
                                            content: format!("Hai lasciato il gruppo '{}'", group_name),
                                            recipient_id: 0,      // o id dell'utente che ha lasciato
                                            timestamp: chrono::Utc::now().to_rfc3339(),
                                        };
                                        let response = ServerResponse::NewMessage { message: msg };

                                        if let Ok(json) = serde_json::to_string(&response) {
                                            let mut w = write.lock().await;
                                            let _ = w.send(Message::Text(json)).await;
                                        }
                                    }
                                    Err(e) => {
                                        send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                    }
                                }
                            }
                            MessageType::LoginRequest { id: _, username: u, password: p } => {
                                match login_utente(&db, &u, &p).await {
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

                                        let response = ServerResponse::LoginResponse {
                                            sender_name: "server".to_string(),
                                            content: "Login riuscito".to_string(),
                                            user_id: id_utente,
                                        };
                                        let json = serde_json::to_string(&response).unwrap();
                                        let mut w = write.lock().await;
                                        let _ = w.send(Message::Text(json)).await;
                                    }
                                    Ok(None) => {
                                        send_error(write.clone(), "401|Credenziali errate").await;
                                    }
                                    Err(e) => {
                                        info!("Errore login {}: {}", u, e);
                                        send_error(write.clone(), "500|Errore interno login").await;
                                    }
                                }
                            }
                            MessageType::RegisterRequest { username: u, password: p } => {
                                match registra_utente(&db, &u, &p).await {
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

                                        let response = ServerResponse::RegisterResponse {
                                            sender_name: "server".to_string(),
                                            content: "Registrazione riuscita".to_string(),
                                            user_id: id_utente,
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
                            _ => {
                                send_error(write.clone(), "400|Tipo messaggio non gestito").await;
                            }
                        }
                    }
                    Err(e) => {
                        send_error(write.clone(), &format!("400|Errore parsing messaggio JSON: {}", e)).await;
                    }
                }
            }
            Ok(Message::Binary(_)) => {
                send_error(write.clone(), "400|Messaggi binari non supportati").await;
            }
            Ok(Message::Close(_)) => {
                info!("Connessione chiusa dal client {}", addr);
                break;
            }
            Err(e) => {
                info!("Errore lettura messaggio da {}: {}", addr, e);
                break;
            }
            _ => {}
        }
    }

    // Rimuovi utente dalla lista quando si disconnette
    if id_utente != 0 {
        users.write().await.remove(&id_utente);
        info!("Utente {} disconnesso", id_utente);
    }
}