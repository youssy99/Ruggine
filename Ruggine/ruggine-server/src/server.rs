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
use crate::database::{registra_utente, login_utente, get_group_members, remove_user_from_group, delete_group_by_id, leave_group_by_id, get_group_name_by_id,get_user_groups};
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
                    return;
                }
                Err(e) => {
                    info!("Errore login {}: {}", u, e);
                    send_error(write.clone(), "500|Errore interno login").await;
                    return;
                }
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
                                    if let MessageType::Invite { username: invited_username, .. } = &msg_type {
                                        if let ServerResponse::InviteSent { group_name, invited_user_id } = &response {
                                            // Ottieni lo username dell'owner dalla mappa degli utenti connessi
                                            let users_read = users.read().await;
                                            let owner_username = match users_read.get(&id_utente) {
                                                Some((user_info, _)) => user_info.username.clone(),
                                                None => {
                                                    eprintln!("Errore: owner {} non trovato nella mappa utenti connessi", id_utente); //impossibile
                                                    continue;
                                                }
                                            };
                                            
                                            let invite_notification = ServerResponse::InviteReceived {
                                                owner_id: id_utente,
                                                owner_username: owner_username.clone(),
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
                            MessageType::RequestGroupMembers { group_id } => {
                                if let Some(ref _username_val) = username {
                                    // Verifica esistenza del gruppo
                                    let group_exists = match crate::database::group_exists(&db, group_id).await {
                                        Ok(exists) => exists,
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore verifica gruppo: {}", e)).await;
                                            continue;
                                        }
                                    };
                                    
                                    if !group_exists {
                                        send_error(write.clone(), "404|Gruppo non trovato").await;
                                        continue;
                                    }
                                    
                                    match get_group_members(&db, group_id).await {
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
                                            send_error(write.clone(), &format!("500|Errore nel recupero membri: {}", e)).await;
                                        }
                                    }
                                } else {
                                    send_error(write.clone(), "401|Utente non autenticato").await;
                                }
                            }
                            MessageType::RemoveMember { group_id, user_name } => {
                                if let Some(ref _username_val) = username {
                                    // Ottieni il nome del gruppo per il messaggio
                                    let group_name = match get_group_name_by_id(&db, group_id).await {
                                        Ok(Some(name)) => name,
                                        Ok(None) => {
                                            send_error(write.clone(), "404|Gruppo non trovato").await;
                                            continue;
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                            continue;
                                        }
                                    };
                                    
                                    match remove_user_from_group(&db, group_id, &user_name).await {
                                        Ok(removed_user_id) => {
                                            let response = ServerResponse::UserRemovedFromGroup {
                                                group_id,
                                                group_name: group_name.clone(),
                                                message: format!("Utente '{}' rimosso dal gruppo '{}'", user_name, group_name),
                                            };
                                            
                                            // Risposta al mittente (chi ha fatto la rimozione)
                                            if let Ok(json) = serde_json::to_string(&response) {
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                            
                                            // Notifica real-time all'utente rimosso
                                            let notification_to_removed_user = ServerResponse::UserRemovedFromGroup {
                                                group_id,
                                                group_name: group_name.clone(),
                                                message: format!("Sei stato rimosso dal gruppo '{}'", group_name),
                                            };
                                            
                                            if let Ok(notification_json) = serde_json::to_string(&notification_to_removed_user) {
                                                let users_read = users.read().await;
                                                if let Some((_info, tx)) = users_read.get(&removed_user_id) {
                                                    if let Err(e) = tx.send(WsMessage::Text(notification_json.clone())) {
                                                        eprintln!("Errore invio notifica rimozione a {}: {}", removed_user_id, e);
                                                    } else {
                                                        println!("Notifica rimozione inviata a {}: {}", removed_user_id, notification_json);
                                                    }
                                                } else {
                                                    println!("Utente rimosso {} non connesso, impossibile inviare notifica", removed_user_id);
                                                }
                                            } else {
                                                eprintln!("Errore serializzazione notifica rimozione");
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
                            MessageType::DeleteGroup { group_id } => {
                                if let Some(ref username) = username {
                                    // Ottieni il nome del gruppo per il messaggio
                                    let group_name = match get_group_name_by_id(&db, group_id).await {
                                        Ok(Some(name)) => name,
                                        Ok(None) => {
                                            send_error(write.clone(), "404|Gruppo non trovato").await;
                                            continue;
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                            continue;
                                        }
                                    };
                                    
                                    // Ottieni i membri del gruppo prima di cancellarlo
                                    let group_members = match get_group_members(&db, group_id).await {
                                        Ok((_, members)) => members,
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore nel recupero membri: {}", e)).await;
                                            continue;
                                        }
                                    };
                                    
                                    match delete_group_by_id(&db, group_id).await {
                                        Ok(()) => {
                                            let response = ServerResponse::GroupDeleted {
                                                group_id,
                                                group_name: group_name.clone(),
                                                message: format!("Gruppo '{}' cancellato con successo", group_name),
                                            };

                                            // Risposta al mittente (chi ha cancellato il gruppo)
                                            if let Ok(json) = serde_json::to_string(&response) {
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                            
                                            // Notifica real-time a tutti i membri connessi del gruppo
                                            let notification_to_members = ServerResponse::GroupDeleted {
                                                group_id,
                                                group_name: group_name.clone(),
                                                message: format!("Il gruppo '{}' è stato cancellato", group_name),
                                            };
                                            
                                            if let Ok(notification_json) = serde_json::to_string(&notification_to_members) {
                                                let users_read = users.read().await;
                                                let mut notified_count = 0;
                                                
                                                for (member_id, _member_name) in group_members {
                                                    if let Some((_info, tx)) = users_read.get(&member_id) {
                                                        if let Err(e) = tx.send(WsMessage::Text(notification_json.clone())) {
                                                            eprintln!("Errore invio notifica cancellazione a {}: {}", member_id, e);
                                                        } else {
                                                            notified_count += 1;
                                                            println!("Notifica cancellazione inviata a {}: {}", member_id, notification_json);
                                                        }
                                                    } else {
                                                        println!("Membro {} non connesso, impossibile inviare notifica cancellazione", member_id);
                                                    }
                                                }
                                                
                                                println!("Notifiche di cancellazione inviate a {} membri connessi del gruppo {}", notified_count, group_name);
                                            } else {
                                                eprintln!("Errore serializzazione notifica cancellazione");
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
                            MessageType::LeaveGroup { group_id } => {
                                if let Some(ref _username_val) = username {
                                    // Ottieni il nome del gruppo per il messaggio
                                    let group_name = match get_group_name_by_id(&db, group_id).await {
                                        Ok(Some(name)) => name,
                                        Ok(None) => {
                                            send_error(write.clone(), "404|Gruppo non trovato").await;
                                            continue;
                                        }
                                        Err(e) => {
                                            send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                            continue;
                                        }
                                    };
                                    
                                    match leave_group_by_id(&db, id_utente, group_id).await {
                                        Ok(()) => {
                                            let response = ServerResponse::GroupLeft {
                                                group_id,
                                                group_name: group_name.clone(),
                                                message: format!("Hai abbandonato il gruppo '{}'", group_name),
                                            };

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