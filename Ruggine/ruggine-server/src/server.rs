use futures_util::{SinkExt, StreamExt};
use log::info;
use serde_json;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::process;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;

use crate::database::{
    delete_group_by_id, get_group_members, get_group_name_by_id, get_user_groups,
    leave_group_by_id, login_utente, registra_utente,
    remove_user_from_group,
};
use crate::groups::{handle_create_group, handle_group_message};
use crate::messages::{
    handle_chat_message, handle_get_messages, validate_get_messages_request,
    validate_incoming_message,
};
use ruggine_models::{
    GetMessagesRequest, IncomingMessage, MessageType, OutgoingMessage, PersistentMessage,
    ServerResponse,
};
use rand::seq::SliceRandom;
use rand::thread_rng;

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

                        // Se l'utente non è autenticato, accetta solo LoginRequest e RegisterRequest
                        if username.is_none() {
                            match &msg_type {
                                MessageType::RegisterRequest {
                                    username: u,
                                    password: p,
                                } => {
                                    if u.trim().is_empty() {
                                        send_error(
                                            write.clone(),
                                            "400|Lo username non può essere vuoto",
                                        )
                                        .await;
                                        continue;
                                    }
                                    if p.trim().is_empty() {
                                        send_error(
                                            write.clone(),
                                            "400|La password non può essere vuota",
                                        )
                                        .await;
                                        continue;
                                    }
                                    match registra_utente(&db, u, p).await {
                                        Ok(id) => {
                                            // Controllo: utente già connesso?
                                            let users_read = users.read().await;
                                            if users_read
                                                .values()
                                                .any(|(info, _)| info.username == *u)
                                            {
                                                send_error(
                                                    write.clone(),
                                                    "409|Utente già connesso da un'altra sessione",
                                                )
                                                .await;
                                                continue;
                                            }
                                            drop(users_read);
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
                                                user_id: id_utente,
                                                username: u.clone(),
                                            };
                                            let json = serde_json::to_string(&response).unwrap();
                                            let mut w = write.lock().await;
                                            let _ = w.send(Message::Text(json)).await;
                                        }
                                        Err(err_msg) => {
                                            send_error(write.clone(), &err_msg).await;
                                        }
                                    }
                                }
                                MessageType::LoginRequest {
                                    username: u,
                                    password: p,
                                } => {
                                    if u.trim().is_empty() {
                                        send_error(
                                            write.clone(),
                                            "400|Lo username non può essere vuoto",
                                        )
                                        .await;
                                        continue;
                                    }
                                    if p.trim().is_empty() {
                                        send_error(
                                            write.clone(),
                                            "400|La password non può essere vuota",
                                        )
                                        .await;
                                        continue;
                                    }
                                    match login_utente(&db, u, p).await {
                                        Ok(Some(id)) => {
                                            // Controllo: utente già connesso?
                                            let users_read = users.read().await;
                                            if users_read
                                                .values()
                                                .any(|(info, _)| info.username == *u)
                                            {
                                                send_error(
                                                    write.clone(),
                                                    "409|Utente già connesso da un'altra sessione",
                                                )
                                                .await;
                                                continue;
                                            }
                                            drop(users_read);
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
                                                user_id: id_utente,
                                                username: u.clone(),
                                            };
                                            let json = serde_json::to_string(&response).unwrap();
                                            let mut w = write.lock().await;
                                            let _ = w.send(Message::Text(json)).await;
                                        }
                                        Ok(None) => {
                                            send_error(write.clone(), "401|Credenziali errate")
                                                .await;
                                        }
                                        Err(e) => {
                                            info!("Errore login {}: {}", u, e);
                                            send_error(write.clone(), "500|Errore interno login")
                                                .await;
                                        }
                                    }
                                }
                                _ => {
                                    send_error(
                                        write.clone(),
                                        "401|Utente non autenticato. Effettua login o registrazione prima di continuare.",
                                    ).await;
                                }
                            }
                        } else {
                            // Utente autenticato, gestisce tutti i tipi di messaggi
                            match msg_type {
                                MessageType::LoginRequest { .. }
                                | MessageType::RegisterRequest { .. } => {
                                    send_error(write.clone(), "409|Sei già autenticato.").await;
                                }
                                MessageType::Text { message } => {
                                    if let Some(ref user) = username {
                                        if let Err(err_msg) = validate_incoming_message(&message) {
                                            send_error(write.clone(), &err_msg).await;
                                            continue;
                                        }
                                        if let Err(err_msg) = handle_chat_message(
                                            &message,
                                            addr,
                                            db.clone(),
                                            users.clone(),
                                            id_utente,
                                        )
                                        .await
                                        {
                                            send_error(write.clone(), &err_msg).await;
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::GetMessages { request } => {
                                    if let Some(ref user) = username {
                                        if let Err(err_msg) =
                                            validate_get_messages_request(&request)
                                        {
                                            send_error(write.clone(), &err_msg).await;
                                            continue;
                                        }
                                        match handle_get_messages(
                                            &request,
                                            db.clone(),
                                            users.clone(),
                                            id_utente,
                                        )
                                        .await
                                        {
                                            Ok(messages) => {
                                                let server_response =
                                                    ServerResponse::MessageHistory { messages };
                                                let json = serde_json::to_string(&server_response)
                                                    .unwrap();
                                                let mut w = write.lock().await;
                                                let _ = w.send(Message::Text(json)).await;
                                            }
                                            Err(err_msg) => {
                                                send_error(write.clone(), &err_msg).await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::CreateGroup { group_name } => {
                                    if group_name.trim().is_empty() {
                                        send_error(
                                            write.clone(),
                                            "400|Il nome del gruppo non può essere vuoto",
                                        )
                                        .await;
                                        continue;
                                    }
                                    if let Some(ref user) = username {
                                        let response = handle_create_group(
                                            &group_name,
                                            user.as_str(),
                                            db.clone(),
                                        )
                                        .await;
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
                                                send_error(
                                                    write.clone(),
                                                    &format!("{}|{}", code, error),
                                                )
                                                .await;
                                            }
                                            _ => {
                                                send_error(
                                                    write.clone(),
                                                    "500|Risposta inattesa dal server",
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                // Gestione altri tipi di messaggi
                                MessageType::Invite { .. } | MessageType::JoinGroup { .. } => {
                                    if let Some(ref user) = username {
                                        let response =
                                            handle_group_message(&msg_type, &id_utente, db.clone())
                                                .await;
                                        println!("Risposta: {:?}", response);

                                        if let MessageType::Invite {
                                            username: invited_username,
                                            group_id,
                                            ..
                                        } = &msg_type
                                        {
                                            if let ServerResponse::InviteSent {
                                                group_name,
                                                invited_user_id,
                                                invited_username,
                                            } = &response
                                            {
                                                // Ottieni lo username dell'owner dalla mappa degli utenti connessi
                                                let users_read = users.read().await;
                                                let owner_username =
                                                    match users_read.get(&id_utente) {
                                                        Some((user_info, _)) => {
                                                            user_info.username.clone()
                                                        }
                                                        None => {
                                                            eprintln!("Errore: owner {} non trovato nella mappa utenti connessi", id_utente); //impossibile
                                                            continue;
                                                        }
                                                    };

                                                let invite_notification =
                                                    ServerResponse::InviteReceived {
                                                        owner_id: id_utente,
                                                        owner_username: owner_username.clone(),
                                                        group_id: *group_id,
                                                        group_name: group_name.clone(),
                                                    };

                                                if let Ok(response_json) =
                                                    serde_json::to_string(&invite_notification)
                                                {
                                                    let users_read = users.read().await;
                                                    if let Some((_info, tx)) =
                                                        users_read.get(invited_user_id)
                                                    {
                                                        if let Err(e) = tx.send(WsMessage::Text(
                                                            response_json.clone(),
                                                        )) {
                                                            eprintln!("Errore invio notifica invito a {}: {}", invited_user_id, e);
                                                        } else {
                                                            println!("Notifica invito inviata a {} ({}): {}", invited_user_id, invited_username, response_json);
                                                        }
                                                    } else {
                                                        println!("Utente invitato {} ({}) non connesso, impossibile inviare notifica", invited_user_id, invited_username);
                                                    }
                                                } else {
                                                    eprintln!(
                                                        "Errore serializzazione notifica invito"
                                                    );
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
                                                send_error(
                                                    write.clone(),
                                                    &format!(
                                                        "500|Errore serializzazione risposta: {}",
                                                        e
                                                    ),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::RequestGroupMembers { group_id } => {
                                    if let Some(ref _username_val) = username {
                                        // Verifica esistenza del gruppo
                                        let group_exists = match crate::database::group_exists(
                                            &db, group_id,
                                        )
                                        .await
                                        {
                                            Ok(exists) => exists,
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore verifica gruppo: {}", e),
                                                )
                                                .await;
                                                continue;
                                            }
                                        };

                                        if !group_exists {
                                            send_error(write.clone(), "404|Gruppo non trovato")
                                                .await;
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
                                                send_error(
                                                    write.clone(),
                                                    &format!(
                                                        "500|Errore nel recupero membri: {}",
                                                        e
                                                    ),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::RemoveMember { group_id, user_id } => {
                                    if let Some(ref _username_val) = username {
                                        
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
                                        // Controllo proprietario
                                        let owner_id = match crate::database::get_group_owner(&db, group_id).await {
                                            Ok(id) => id,
                                            Err(e) => {
                                                send_error(write.clone(), &format!("500|Errore DB: {}", e)).await;
                                                continue;
                                            }
                                        };
                                        if owner_id != id_utente {
                                            send_error(write.clone(), "403|Solo il proprietario del gruppo può rimuovere utenti").await;
                                            continue;
                                        }
                                        // Impedisco al proprietario di rimuovere se stesso
                                        if user_id == owner_id {
                                            send_error(write.clone(), "403|Il proprietario non può rimuovere se stesso dal gruppo. Lascia il gruppo se vuoi uscire.").await;
                                            continue;
                                        }
                                        
                                        match remove_user_from_group(&db, group_id, user_id).await {
                                            Ok(user_name) => {
                                                let response =
                                                    ServerResponse::UserRemovedFromGroup {
                                                        group_id,
                                                        group_name: group_name.clone(),
                                                        message: format!(
                                                            "Utente '{}' rimosso dal gruppo '{}'",
                                                            user_name, group_name
                                                        ),
                                                    };
                                                // Risposta al mittente (chi ha fatto la rimozione)
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                                // Notifica real-time all'utente rimosso
                                                let notification_to_removed_user =
                                                    ServerResponse::UserRemovedFromGroup {
                                                        group_id,
                                                        group_name: group_name.clone(),
                                                        message: format!(
                                                            "Sei stato rimosso dal gruppo '{}'",
                                                            group_name
                                                        ),
                                                    };
                                                if let Ok(notification_json) = serde_json::to_string(
                                                    &notification_to_removed_user,
                                                ) {
                                                    let users_read = users.read().await;
                                                    if let Some((_info, tx)) =
                                                        users_read.get(&user_id)
                                                    {
                                                        if let Err(e) = tx.send(WsMessage::Text(
                                                            notification_json.clone(),
                                                        )) {
                                                            eprintln!("Errore invio notifica rimozione a {}: {}", user_id, e);
                                                        } else {
                                                            println!("Notifica rimozione inviata a {}: {}", user_id, notification_json);
                                                        }
                                                    } else {
                                                        println!("Utente rimosso {} non connesso, impossibile inviare notifica", user_id);
                                                    }
                                                } else {
                                                    eprintln!(
                                                        "Errore serializzazione notifica rimozione"
                                                    );
                                                }
                                            }
                                            Err(e) => {
                                                let msg = e.to_string();
                                                if msg.contains("non trovato") {
                                                    send_error(
                                                        write.clone(),
                                                        &format!("404|{}", msg),
                                                    )
                                                    .await;
                                                } else if msg.contains("non è membro del gruppo") {
                                                    send_error(
                                                        write.clone(),
                                                        &format!("409|{}", msg),
                                                    )
                                                    .await;
                                                } else {
                                                    send_error(
                                                        write.clone(),
                                                        &format!("500|Errore: {}", msg),
                                                    )
                                                    .await;
                                                }
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::DeleteGroup { group_id } => {
                                    if let Some(ref username) = username {
                                        // Ottieni il nome del gruppo per il messaggio
                                        let group_name = match get_group_name_by_id(&db, group_id)
                                            .await
                                        {
                                            Ok(Some(name)) => name,
                                            Ok(None) => {
                                                send_error(write.clone(), "404|Gruppo non trovato")
                                                    .await;
                                                continue;
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore: {}", e),
                                                )
                                                .await;
                                                continue;
                                            }
                                        };
                                        // Controllo proprietario
                                        let owner_id = match crate::database::get_group_owner(&db, group_id).await {
                                            Ok(id) => id,
                                            Err(e) => {
                                                send_error(write.clone(), &format!("500|Errore DB: {}", e)).await;
                                                continue;
                                            }
                                        };
                                        if owner_id != id_utente {
                                            send_error(write.clone(), "403|Solo il proprietario del gruppo può cancellare il gruppo").await;
                                            continue;
                                        }
                                        
                                        // Ottieni i membri del gruppo prima di cancellarlo
                                        let group_members =
                                            match get_group_members(&db, group_id).await {
                                                Ok((_, members)) => members,
                                                Err(e) => {
                                                    send_error(
                                                        write.clone(),
                                                        &format!(
                                                            "500|Errore nel recupero membri: {}",
                                                            e
                                                        ),
                                                    )
                                                    .await;
                                                    continue;
                                                }
                                            };

                                        match delete_group_by_id(&db, group_id).await {
                                            Ok(()) => {
                                                let response = ServerResponse::GroupDeleted {
                                                    group_id,
                                                    group_name: group_name.clone(),
                                                    message: format!(
                                                        "Gruppo '{}' cancellato con successo",
                                                        group_name
                                                    ),
                                                };

                                                // Risposta al mittente (chi ha cancellato il gruppo)
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }

                                                // Notifica real-time a tutti i membri connessi del gruppo
                                                let notification_to_members =
                                                    ServerResponse::GroupDeleted {
                                                        group_id,
                                                        group_name: group_name.clone(),
                                                        message: format!(
                                                            "Il gruppo '{}' è stato cancellato",
                                                            group_name
                                                        ),
                                                    };

                                                if let Ok(notification_json) =
                                                    serde_json::to_string(&notification_to_members)
                                                {
                                                    let users_read = users.read().await;
                                                    let mut notified_count = 0;

                                                    for (member_id, _member_name) in group_members {
                                                        if let Some((_info, tx)) =
                                                            users_read.get(&member_id)
                                                        {
                                                            if let Err(e) =
                                                                tx.send(WsMessage::Text(
                                                                    notification_json.clone(),
                                                                ))
                                                            {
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
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore: {}", e),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::LeaveGroup { group_id } => {
                                    if let Some(ref _username_val) = username {
                                        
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
                                        // Controlla se l'utente è il proprietario
                                        let owner_id = match crate::database::get_group_owner(&db, group_id).await {
                                            Ok(id) => id,
                                            Err(e) => {
                                                send_error(write.clone(), &format!("500|Errore DB: {}", e)).await;
                                                continue;
                                            }
                                        };
                                        if owner_id == id_utente {
                                            // Il proprietario sta lasciando il gruppo
                                            let members = match crate::database::get_group_members(&db, group_id).await {
                                                Ok((_gid, m)) => m,
                                                Err(e) => {
                                                    send_error(write.clone(), &format!("500|Errore membri: {}", e)).await;
                                                    continue;
                                                }
                                            };
                                            // Rimuovi il proprietario dalla lista membri
                                            let mut remaining: Vec<(i64, String)> = members.into_iter().filter(|(uid,_)| *uid != id_utente).collect();
                                            if remaining.is_empty() {
                                                // Era l'unico membro: cancella il gruppo
                                                match crate::database::delete_group_by_id(&db, group_id).await {
                                                    Ok(()) => {
                                                        let response = ServerResponse::GroupDeleted {
                                                            group_id,
                                                            group_name: group_name.clone(),
                                                            message: format!("Il gruppo '{}' è stato cancellato perché non ha più membri.", group_name),
                                                        };
                                                        if let Ok(json) = serde_json::to_string(&response) {
                                                            let mut w = write.lock().await;
                                                            let _ = w.send(Message::Text(json)).await;
                                                        }
                                                    }
                                                    Err(e) => {
                                                        send_error(write.clone(), &format!("500|Errore cancellazione gruppo: {}", e)).await;
                                                    }
                                                }
                                                continue;
                                            } else {
                                                // Scegli nuovo proprietario casuale
                                                let (new_owner_id, new_owner_name) = remaining.choose(&mut rand::thread_rng()).unwrap().clone();
                                                // Aggiorna il proprietario nel DB
                                                if let Err(e) = crate::database::cambia_proprietario_gruppo(&db, group_id, new_owner_id).await {
                                                    send_error(write.clone(), &format!("500|Errore cambio proprietario: {}", e)).await;
                                                    continue;
                                                }
                                                // Rimuovi il proprietario uscente dal gruppo
                                                if let Err(e) = crate::database::leave_group_by_id(&db, id_utente, group_id).await {
                                                    send_error(write.clone(), &format!("500|Errore uscita gruppo: {}", e)).await;
                                                    continue;
                                                }
                                                // Prepara UserGroupInfo
                                                let group_info = ruggine_models::UserGroupInfo {
                                                    group_id,
                                                    group_name: group_name.clone(),
                                                    owner_id: new_owner_id,
                                                    owner_name: new_owner_name.clone(),
                                                };
                                                let notify = ServerResponse::GroupOwnerChanged {
                                                    group_info: group_info.clone(),
                                                    message: format!("Sei il nuovo proprietario del gruppo '{}'!", group_name),
                                                };
                                                let notify_others = ServerResponse::GroupOwnerChanged {
                                                    group_info: group_info.clone(),
                                                    message: format!("{} è il nuovo proprietario del gruppo '{}'!", new_owner_name, group_name),
                                                };
                                                // Notifica real-time a tutti i membri connessi (incluso nuovo owner)
                                                let users_map = users.read().await;
                                                for (uid, (_info, tx)) in users_map.iter() {
                                                    if *uid == new_owner_id {
                                                        let _ = tx.send(WsMessage::Text(serde_json::to_string(&notify).unwrap()));
                                                    } else if remaining.iter().any(|(mid,_)| *mid == *uid) {
                                                        let _ = tx.send(WsMessage::Text(serde_json::to_string(&notify_others).unwrap()));
                                                    }
                                                }
                                                // Risposta al mittente (proprietario uscente)
                                                let response = ServerResponse::GroupLeft {
                                                    group_id,
                                                    group_name: group_name.clone(),
                                                    message: format!("Hai abbandonato il gruppo '{}' e il nuovo proprietario è {}.", group_name, new_owner_name),
                                                };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                                continue;
                                            }
                                        }
                                        // Caso normale: non era il proprietario
                                        match leave_group_by_id(&db, id_utente, group_id).await {
                                            Ok(()) => {
                                                let response = ServerResponse::GroupLeft {
                                                    group_id,
                                                    group_name: group_name.clone(),
                                                    message: format!(
                                                        "Hai abbandonato il gruppo '{}'",
                                                        group_name
                                                    ),
                                                };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                            }
                                            Err(e) => {
                                                if let sqlx::Error::RowNotFound = e {
                                                    send_error(write.clone(), "409|Non sei membro del gruppo").await;
                                                } else {
                                                    send_error(write.clone(), &format!("500|Errore: {}", e)).await;
                                                }
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato").await;
                                    }
                                }
                                MessageType::RequestUserGroups => {
                                    if let Some(ref username) = username {
                                        let groups = get_user_groups(username, &db).await;
                                        match groups {
                                            Ok(group_list) => {
                                                let response = ServerResponse::UserGroups {
                                                    groups: group_list,
                                                };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore DB: {}", e),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::RequestPendingInvites => {
                                    if let Some(ref _username_val) = username {
                                        match crate::database::get_pending_invites(&db, id_utente)
                                            .await
                                        {
                                            Ok(invites) => {
                                                let invites_vec = invites.into_iter().map(|(owner_id, owner_username, group_id, group_name)| {
                                                    ruggine_models::InviteInfo {
                                                        owner_id,
                                                        owner_username,
                                                        group_id,
                                                        group_name,
                                                    }
                                                }).collect();
                                                let response = ServerResponse::PendingInvites {
                                                    invites: invites_vec,
                                                };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore DB: {}", e),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::RejectInvite { group_id } => {
                                    if let Some(ref _username_val) = username {
                                        // 1. Controlla esistenza gruppo
                                        match crate::database::group_exists(&db, group_id).await {
                                            Ok(true) => {}
                                            Ok(false) => {
                                                send_error(write.clone(), "404|Gruppo non trovato")
                                                    .await;
                                                continue;
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore verifica gruppo: {}", e),
                                                )
                                                .await;
                                                continue;
                                            }
                                        }
                                        // 2. Controlla che l'utente non sia già membro
                                        if crate::database::utente_in_gruppo(
                                            &db, id_utente, group_id,
                                        )
                                        .await
                                        .unwrap_or(false)
                                        {
                                            //Se c'è un errore, assumo che non sia nel gruppo
                                            send_error(write.clone(), "409|Sei già membro del gruppo, non puoi rifiutare l'invito").await;
                                            continue;
                                        }
                                        // 3. Controlla che esista un invito pendente
                                        if !crate::database::invito_pendente(
                                            &db, id_utente, group_id,
                                        )
                                        .await
                                        .unwrap_or(false)
                                        {
                                            //Se c'è un errore, assumo che non ci sia invito pendente
                                            send_error(
                                                write.clone(),
                                                "404|Nessun invito pendente per questo gruppo",
                                            )
                                            .await;
                                            continue;
                                        }
                                        // 4. Cancella l'invito
                                        match crate::database::cancella_invito_pendente(
                                            &db, id_utente, group_id,
                                        )
                                        .await
                                        {
                                            Ok(true) => {
                                                // Recupera il nome del gruppo per la risposta
                                                let group_name =
                                                    match crate::database::get_group_name_by_id(
                                                        &db, group_id,
                                                    )
                                                    .await
                                                    {
                                                        Ok(Some(name)) => name,
                                                        _ => "".to_string(),
                                                    };
                                                let response = ServerResponse::InviteRejected {
                                                    group_id,
                                                    group_name,
                                                    message: "Invito rifiutato con successo"
                                                        .to_string(),
                                                };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                            }
                                            Ok(false) => {
                                                send_error(
                                                    write.clone(),
                                                    "500|Errore nella cancellazione dell'invito",
                                                )
                                                .await;
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore DB: {}", e),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::RequestAllUsers => {
                                    if let Some(ref _username_val) = username {
                                        match crate::database::get_all_users(&db, id_utente).await {
                                            Ok(users) => {
                                                let response = ServerResponse::AllUsers { users };
                                                if let Ok(json) = serde_json::to_string(&response) {
                                                    let mut w = write.lock().await;
                                                    let _ = w.send(Message::Text(json)).await;
                                                }
                                            }
                                            Err(e) => {
                                                send_error(
                                                    write.clone(),
                                                    &format!("500|Errore DB: {}", e),
                                                )
                                                .await;
                                            }
                                        }
                                    } else {
                                        send_error(write.clone(), "401|Utente non autenticato")
                                            .await;
                                    }
                                }
                                MessageType::LogoutRequest => {
                                    if let Some(ref _username_val) = username {
                                        {
                                            let mut users_guard = users.write().await;
                                            users_guard.remove(&id_utente);
                                        }
                                        info!("Logout eseguito per l'utente {}", id_utente);
                                        let response = ServerResponse::LogoutResponse {
                                            message: "Logout eseguito con successo.".into(),
                                        };
                                        let json = serde_json::to_string(&response).unwrap();
                                        let mut w = write.lock().await;
                                        let _ = w.send(Message::Text(json)).await;
                                        break; // Chiude la connessione WebSocket
                                    } else {
                                        send_error(
                                            write.clone(),
                                            "401|Utente non autenticato, impossibile eseguire logout",
                                        ).await;
                                        continue;
                                    }
                                }

                                _ => {
                                    send_error(write.clone(), "400|Tipo messaggio non gestito")
                                        .await;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        send_error(
                            write.clone(),
                            &format!("400|Errore parsing messaggio JSON: {}", e),
                        )
                        .await; //non serve, non accade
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
