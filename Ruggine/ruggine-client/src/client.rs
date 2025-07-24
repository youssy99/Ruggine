use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;

use std::io::{self, Write};
use tokio::io::{AsyncBufReadExt, BufReader};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};

use ruggine_models::{IncomingMessage, MessageType, ServerResponse};
use std::sync::atomic::{AtomicBool, Ordering};
use once_cell::sync::Lazy;

static LOGGED_IN: Lazy<AtomicBool> = Lazy::new(|| AtomicBool::new(false));

#[tokio::main]
async fn main() {
    start_client().await;
}

pub async fn start_client() {
    let url = Url::parse("ws://127.0.0.1:8080").expect("URL non valido");
    let (ws_stream, _) = connect_async(url)
        .await
        .expect("Errore nella connessione al server WebSocket");

    println!("✅ Connesso al server");

    let (write, read_raw) = ws_stream.split();
    let write = Arc::new(Mutex::new(write));

    let (tx, mut rx) = mpsc::unbounded_channel::<ServerResponse>();

    // Task lettura
    {
        let tx = tx.clone();
        tokio::spawn(read_messages_task(read_raw, tx, write.clone()));
    }

    let (username, password) = loop {
        println!("Vuoi [r]egistrarti o fare [l]ogin?");
        print!("> ");
        io::stdout().flush().unwrap();

        let mut scelta = String::new();
        io::stdin().read_line(&mut scelta).unwrap();
        let scelta = scelta.trim().to_lowercase();

        print!("Username: ");
        io::stdout().flush().unwrap();
        let mut username = String::new();
        io::stdin().read_line(&mut username).unwrap();
        let username = username.trim().to_string();

        print!("Password: ");
        io::stdout().flush().unwrap();
        let mut password = String::new();
        io::stdin().read_line(&mut password).unwrap();
        let password = password.trim().to_string();

        let auth_msg = match scelta.as_str() {
            "r" => MessageType::RegisterRequest {
                username: username.clone(),
                password: password.clone(),
            },
            _ => MessageType::LoginRequest {
                username: username.clone(),
                password: password.clone(),
            },
        };

        let auth_json = serde_json::to_string(&auth_msg).unwrap();

        {
            let mut write_lock = write.lock().await;
            if let Err(e) = write_lock.send(Message::Text(auth_json)).await {
                eprintln!("❌ Errore invio al server: {}. Connessione chiusa.", e);
                println!("Termino il programma.");
                std::process::exit(1);
            }
        }

        if let Some(resp) = rx.recv().await {
            match resp {
                ServerResponse::RegisterResponse { user_id, username } => {
                    println!("Registrazione completata con successo! ID utente: {}, Username: {}", user_id, username);
                    LOGGED_IN.store(true, Ordering::SeqCst);
                    break (username.clone(), password);
                }
                ServerResponse::LoginResponse { user_id, username } => {
                    println!("Login completato con successo! ID utente: {}, Username: {}", user_id, username);
                    LOGGED_IN.store(true, Ordering::SeqCst);
                    break (username.clone(), password);
                }
                ServerResponse::Error { code: _, error } => {
                    println!("❌ Errore: {}. Riprova.", error);
                    continue;
                }
                _ => {
                    println!("✅ Operazione completata.");
                    LOGGED_IN.store(true, Ordering::SeqCst);
                    break (username, password);
                }
            }
        } else {
            println!("❌ Nessuna risposta dal server, riprova.");
        }
    };

    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();

    loop {
        println!("\nMenu:");
        println!("1. Crea un gruppo e invita utenti");
        println!("2. Manda un messaggio a un gruppo");
        println!("3. Manda un messaggio a un utente");
        println!("4. Visualizza tutti i tuoi gruppi");
        println!("5. Rimuovi un utente da un gruppo");
        println!("6. Cancella un gruppo");
        println!("7. Lascia un gruppo");
        println!("8. Esci");
        println!("9. Visualizza i tuoi inviti pendenti");
        println!("10. Unisciti a un gruppo (tramite invito)");
        println!("11. Rifiuta un invito (tramite ID gruppo)");
        println!("12. Visualizza tutti gli utenti (escluso te stesso)");
        println!("13. Visualizza messaggi privati con un utente");
        println!("14. Logout");
        print!("Scegli un'opzione: ");
        io::stdout().flush().unwrap();

        let scelta = match lines.next_line().await {
            Ok(Some(line)) => line.trim().to_string(),
            _ => {
                println!("Errore lettura input, riprova.");
                continue;
            }
        };

        match scelta.as_str() {
            "1" => {
                print!("Nome del gruppo da creare: ");
                io::stdout().flush().unwrap();

                let group_name = match lines.next_line().await {
                    Ok(Some(name)) if !name.trim().is_empty() => name.trim().to_string(),
                    _ => {
                        println!("Nome gruppo non valido, riprova.");
                        continue;
                    }
                };

                let group_msg = MessageType::CreateGroup {
                    group_name: group_name.clone(),
                };

                let group_json = serde_json::to_string(&group_msg).unwrap();

                {
                    let mut write_lock = write.lock().await;
                    if let Err(e) = write_lock.send(Message::Text(group_json)).await {
                        eprintln!("Errore invio CreateGroup: {}", e);
                        continue;
                    }
                }

                println!("In attesa di conferma creazione gruppo...");

                let group_id = loop {
                    if let Some(msg) = rx.recv().await {
                        match msg {
                            ServerResponse::GroupCreated { group_id } => {
                                println!("Gruppo creato con successo! ID: {}", group_id);
                                break group_id;
                            }
                            ServerResponse::Error { error, .. } => {
                                println!("Errore dal server: {}", error);
                                break 0;
                            }
                            _ => {}
                        }
                    } else {
                        println!("Errore: nessuna risposta dal server.");
                        break 0;
                    }
                };

                if group_id == 0 {
                    continue;
                }

                println!("Inserisci gli username degli utenti da invitare uno alla volta. Scrivi 'stop' per terminare.");

                loop {
                    print!("Username utente da invitare: ");
                    io::stdout().flush().unwrap();

                    match lines.next_line().await {
                        Ok(Some(input)) => {
                            let trimmed = input.trim();
                            if trimmed.eq_ignore_ascii_case("stop") {
                                break;
                            }

                            let invite_msg = MessageType::Invite {
                                group_id,
                                username: trimmed.to_string(),
                            };

                            let invite_json = serde_json::to_string(&invite_msg).unwrap();
                            let mut write_lock = write.lock().await;
                            if let Err(e) = write_lock.send(Message::Text(invite_json)).await {
                                eprintln!("Errore invio invito: {}", e);
                            } else {
                                println!("Invito inviato a '{}' per il gruppo ID {}", trimmed, group_id);
                            }
                        }
                        _ => println!("Errore durante la lettura, riprova."),
                    }
                }
            }
            "2" => {
                print!("ID del gruppo: ");
                io::stdout().flush().unwrap();

                let group_id = match lines.next_line().await {
                    Ok(Some(id_str)) => id_str.trim().parse::<i64>().ok(),
                    _ => None,
                };

                print!("Messaggio: ");
                io::stdout().flush().unwrap();

                let testo = match lines.next_line().await {
                    Ok(Some(m)) if !m.trim().is_empty() => m.trim().to_string(),
                    _ => {
                        println!("Messaggio non valido, riprova.");
                        continue;
                    }
                };

                let msg = MessageType::Text {
                    message: IncomingMessage {
                        group_id,
                        recipient_id: None,
                        content: testo,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                    },
                };

                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio messaggio: {}", e);
                }
            }
            "3" => {
                print!("ID destinatario: ");
                io::stdout().flush().unwrap();

                let recipient_id = match lines.next_line().await {
                    Ok(Some(id_str)) => id_str.trim().parse::<i64>().ok(),
                    _ => None,
                };

                print!("Messaggio: ");
                io::stdout().flush().unwrap();

                let testo = match lines.next_line().await {
                    Ok(Some(m)) if !m.trim().is_empty() => m.trim().to_string(),
                    _ => {
                        println!("Messaggio non valido, riprova.");
                        continue;
                    }
                };

                let msg = MessageType::Text {
                    message: IncomingMessage {
                        group_id: None,
                        recipient_id,
                        content: testo,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                    },
                };

                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio messaggio: {}", e);
                }
            }
            "4" => {
                let msg = MessageType::RequestUserGroups;

                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio richiesta gruppi utente: {}", e);
                } else {
                    println!("📨 Richiesta dei tuoi gruppi inviata, attendi risposta...");
                }
            }
            "5" => {
            print!("ID del gruppo: ");
            io::stdout().flush().unwrap();

            let group_id = match lines.next_line().await {
                Ok(Some(id_str)) => match id_str.trim().parse::<i64>() {
                    Ok(id) => id,
                    Err(_) => {
                        println!("ID gruppo non valido, riprova.");
                        continue;
                    }
                },
                _ => {
                    println!("ID gruppo non valido, riprova.");
                    continue;
                }
            };

            print!("ID utente da rimuovere: ");
            io::stdout().flush().unwrap();

            let user_id = match lines.next_line().await {
                Ok(Some(id_str)) => match id_str.trim().parse::<i64>() {
                    Ok(id) => id,
                    Err(_) => {
                        println!("ID utente non valido, riprova.");
                        continue;
                    }
                },
                _ => {
                    println!("ID utente non valido, riprova.");
                    continue;
                }
            };

            let remove_msg = MessageType::RemoveMember {
                group_id,
                user_id,
            };

            let json = serde_json::to_string(&remove_msg).unwrap();
            let mut write_lock = write.lock().await;
            if let Err(e) = write_lock.send(Message::Text(json)).await {
                eprintln!("Errore invio RemoveMember: {}", e);
            } else {
                println!("Richiesta di rimozione utente con ID {} dal gruppo ID {} inviata.", user_id, group_id);
            }
        }
        "6" => {
            print!("ID del gruppo da cancellare: ");
            io::stdout().flush().unwrap();

            let group_id = match lines.next_line().await {
                Ok(Some(id_str)) => match id_str.trim().parse::<i64>() {
                    Ok(id) => id,
                    Err(_) => {
                        println!("ID gruppo non valido.");
                        continue;
                    }
                },
                _ => {
                    println!("ID gruppo non valido.");
                    continue;
                }
            };

            let msg = MessageType::DeleteGroup { group_id };

            let json = serde_json::to_string(&msg).unwrap();
            let mut write_lock = write.lock().await;

            if let Err(e) = write_lock.send(Message::Text(json)).await {
                eprintln!("Errore invio DeleteGroup: {}", e);
            }
        }
        "7" => {
            print!("ID del gruppo da lasciare: ");
            io::stdout().flush().unwrap();

            let group_id = match lines.next_line().await {
                Ok(Some(id_str)) => match id_str.trim().parse::<i64>() {
                    Ok(id) => id,
                    Err(_) => {
                        println!("ID gruppo non valido, riprova.");
                        continue;
                    }
                },
                _ => {
                    println!("ID gruppo non valido, riprova.");
                    continue;
                }
            };

            let leave_msg = MessageType::LeaveGroup {
                group_id,
            };

            let json = serde_json::to_string(&leave_msg).unwrap();
            let mut write_lock = write.lock().await;
            if let Err(e) = write_lock.send(Message::Text(json)).await {
                eprintln!("Errore invio richiesta lascia gruppo: {}", e);
            } else {
                println!("Richiesta per lasciare il gruppo inviata...");
            }
        }
            "9" => {
                let msg = MessageType::RequestPendingInvites;
                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio richiesta inviti pendenti: {}", e);
                } else {
                    println!("Richiesta inviti pendenti inviata, attendi risposta...");
                }
            }
            "10" => {
                print!("Inserisci l'ID del gruppo a cui vuoi unirti: ");
                io::stdout().flush().unwrap();
                let group_id = match lines.next_line().await {
                    Ok(Some(id_str)) => id_str.trim().parse::<i64>().ok(),
                    _ => None,
                };
                if let Some(group_id) = group_id {
                    let join_msg = MessageType::JoinGroup { group_id };
                    let json = serde_json::to_string(&join_msg).unwrap();
                    let mut write_lock = write.lock().await;
                    if let Err(e) = write_lock.send(Message::Text(json)).await {
                        eprintln!("Errore invio richiesta JoinGroup: {}", e);
                    } else {
                        println!("Richiesta di unirsi al gruppo {} inviata.", group_id);
                    }
                } else {
                    println!("ID gruppo non valido.");
                }
            }
            "11" => {
                print!("Inserisci l'ID del gruppo per cui vuoi rifiutare l'invito: ");
                io::stdout().flush().unwrap();
                let group_id = match lines.next_line().await {
                    Ok(Some(id_str)) => id_str.trim().parse::<i64>().ok(),
                    _ => None,
                };
                if let Some(group_id) = group_id {
                    let reject_msg = MessageType::RejectInvite { group_id };
                    let json = serde_json::to_string(&reject_msg).unwrap();
                    let mut write_lock = write.lock().await;
                    if let Err(e) = write_lock.send(Message::Text(json)).await {
                        eprintln!("Errore invio richiesta rifiuto invito: {}", e);
                    } else {
                        println!("Richiesta di rifiuto invito per il gruppo {} inviata.", group_id);
                    }
                } else {
                    println!("ID gruppo non valido.");
                }
            }
            "12" => {
                let msg = MessageType::RequestAllUsers;
                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio richiesta utenti: {}", e);
                } else {
                    println!("Richiesta utenti inviata, attendi risposta...");
                }
            }
            "13" => {
                print!("ID dell'altro utente: ");
                io::stdout().flush().unwrap();
                let recipient_id = match lines.next_line().await {
                    Ok(Some(id_str)) => id_str.trim().parse::<i64>().ok(),
                    _ => None,
                };
                if recipient_id.is_none() {
                    println!("ID non valido.");
                    continue;
                }
                let req = ruggine_models::GetMessagesRequest {
                    group_id: None,
                    recipient_id,
                    limit: Some(50),
                    before: None,
                    before_id: None,
                    after: None,
                    after_id: None,
                };
                let msg = MessageType::GetMessages { request: req };
                let json = serde_json::to_string(&msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore invio richiesta messaggi privati: {}", e);
                } else {
                    println!("Richiesta messaggi privati inviata, attendi risposta...");
                }
                // Attendi risposta e stampa la cronologia
                loop {
                    if let Some(resp) = rx.recv().await {
                        match resp {
                            ServerResponse::MessageHistory { messages } => {
                                println!("\n📜 Cronologia messaggi:");
                                if messages.is_empty() {
                                    println!("  (nessun messaggio)");
                                } else {
                                    for m in messages.iter().rev() {
                                        println!("[{}] {}: {}", m.timestamp, m.sender_name, m.content);
                                    }
                                }
                                break;
                            }
                            ServerResponse::Error { error, .. } => {
                                println!("Errore dal server: {}", error);
                                break;
                            }
                            _ => {}
                        }
                    } else {
                        println!("Errore: nessuna risposta dal server.");
                        break;
                    }
                }
            }
            "8" => {
                println!("Uscita dal client.");
                break;
            }
            "14" => {
                let logout_msg = MessageType::LogoutRequest;
                let json = serde_json::to_string(&logout_msg).unwrap();
                let mut write_lock = write.lock().await;
                if let Err(e) = write_lock.send(Message::Text(json)).await {
                    eprintln!("Errore nell'invio logout: {}", e);
                }
            }
            _ => println!("Opzione non valida."),
        }
    }
}

pub async fn read_messages_task(
    mut read_raw: futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    >,
    tx: mpsc::UnboundedSender<ServerResponse>,
    write: Arc<Mutex<
        futures_util::stream::SplitSink<
            tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
            Message,
        >,
    >>,
){
    let stdin = std::io::stdin();
    let mut input_buffer = String::new();

    while let Some(message) = read_raw.next().await {
        match message {
            Ok(Message::Text(txt)) => {
                match serde_json::from_str::<ServerResponse>(&txt) {
                    Ok(resp) => match resp {
                        // Risposte che sbloccano una richiesta in attesa: invia nel canale
                        ServerResponse::GroupCreated { .. }
                        | ServerResponse::MessageHistory { .. }
                        | ServerResponse::RegisterResponse { .. }
                        | ServerResponse::LoginResponse { .. } => {
                            let _ = tx.send(resp);
                        }
                        // Errori: se non autenticato, invia su tx, altrimenti stampa subito
                        ServerResponse::Error { code, ref error } => {
                            if !LOGGED_IN.load(Ordering::SeqCst) {
                                let _ = tx.send(resp);
                            } else {
                                println!("\n❌ Errore dal server (code {}): {}", code, error);
                            }
                        }
                        // Notifiche e messaggi che vanno stampati subito
                        ServerResponse::NewMessage { ref message } => {
                            println!("\n📩 Nuovo messaggio da {}: {}", message.sender_name, message.content);
                        }
                        ServerResponse::InviteSent { ref group_name, ref invited_user_id, ref invited_username } => {
                            println!(
                                "\n📨 Invito al gruppo '{}' inviato all'utente ID {} (username: '{}').",
                                group_name, invited_user_id, invited_username
                            );
                        }
                        ServerResponse::InviteReceived { ref owner_id, ref owner_username, ref group_id, ref group_name } => {
                            println!(
                                "\n📬 Invito ricevuto per il gruppo '{}' (ID: {}) da {} (ID: {})",
                                group_name, group_id, owner_username, owner_id
                            );
                            println!("Accetta dal menu principale.");
                        }
                        ServerResponse::GroupMembers { group_id, members } => {
                            println!("\n👥 Membri del gruppo ID {}:", group_id);
                            if members.is_empty() {
                                println!("  (nessun membro)");
                            } else {
                                for (id, username) in members {
                                    println!("  - [{}] {}", id, username);
                                }
                            }
                        }
                        ServerResponse::UserAddedToGroup { group_id, group_name, message } => {
                            println!("\n✅ {} (Gruppo ID: {}, Nome: '{}')", message, group_id, group_name);
                        }
                        ServerResponse::UserRemovedFromGroup { group_id, group_name, message } => {
                            println!("\n❌ {} (Gruppo ID: {}, Nome: '{}')", message, group_id, group_name);
                        }
                        ServerResponse::GroupDeleted { group_id, group_name, message } => {
                            println!("\n🗑️ {} (Gruppo ID: {}, Nome: '{}')", message, group_id, group_name);
                        }
                        ServerResponse::GroupLeft { group_id, group_name, message } => {
                            println!("\n🚪 {} (Gruppo ID: {}, Nome: '{}')", message, group_id, group_name);
                        }
                        ServerResponse::UserGroups { groups } => {
                            println!("\n📚 I tuoi gruppi:");
                            if groups.is_empty() {
                                println!("  (nessun gruppo)");
                            } else {
                                for g in groups {
                                    println!("  - [{}] {} (proprietario: [{}] {})", g.group_id, g.group_name, g.owner_id, g.owner_name);
                                }
                            }
                        }
                        ServerResponse::PendingInvites { invites } => {
                            println!("\n📬 Inviti pendenti ricevuti:");
                            if invites.is_empty() {
                                println!("  (nessun invito)");
                            } else {
                                for inv in invites {
                                    println!("  - Da {} (ID: {}) per gruppo '{}' (ID: {})", inv.owner_username, inv.owner_id, inv.group_name, inv.group_id);
                                }
                            }
                        }
                        ServerResponse::InviteRejected { group_id, group_name, message } => {
                            println!("\n❎ {} (Gruppo ID: {}, Nome: '{}')", message, group_id, group_name);
                        }
                        ServerResponse::AllUsers { users } => {
                            println!("\n👤 Lista utenti:");
                            if users.is_empty() {
                                println!("  (nessun altro utente)");
                            } else {
                                for (id, username) in users {
                                    println!("  - [{}] {}", id, username);
                                }
                            }
                        }
                        ServerResponse::LogoutResponse { message } => {
                            println!("\n🔒 Disconnesso: {}", message);
                        }
                        ServerResponse::GroupOwnerChanged { group_info, message } => {
                            println!(
                                "\n👑 {} (Gruppo ID: {}, Nome: '{}', Nuovo proprietario: [{}] {})",
                                message, group_info.group_id, group_info.group_name, group_info.owner_id, group_info.owner_name
                            );
                        }
                        _ => {
                            println!("📬 Messaggio generico: {:?}", resp);
                        }
                    },
                    Err(e) => {
                        println!("Messaggio non riconosciuto o errore di parsing: {}\n{}", txt, e);
                    }
                }
            }
            Ok(Message::Close(_)) => {
                println!("❌ Connessione chiusa dal server");
                break;
            }
            Err(_e) => {
                //eprintln!("❗ Errore nella ricezione del messaggio: {}", e);
                break;
            }
            _ => {}
        }
    }
}