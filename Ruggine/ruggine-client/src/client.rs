use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;

use std::io::{self, Write};
use tokio::io::{AsyncBufReadExt, BufReader};
use ruggine_models::{ChatMessage, MessageType};

pub async fn start_client() {
    let url = Url::parse("ws://127.0.0.1:8080").expect("URL non valido");
    let (ws_stream, _) = connect_async(url)
        .await
        .expect("Errore nella connessione al server WebSocket");

    println!("✅ Connesso al server");

    let (mut write, mut read_raw) = ws_stream.split();

    // Login / Registrazione
    println!("Vuoi [r]egistrarti o fare [l]ogin?");
    print!("> ");
    io::stdout().flush().unwrap();

    let mut scelta = String::new();
    io::stdin().read_line(&mut scelta).unwrap();
    let scelta = scelta.trim().to_lowercase();

    let (username, password) = {
        let mut username = String::new();
        let mut password = String::new();

        print!("Username: ");
        io::stdout().flush().unwrap();
        io::stdin().read_line(&mut username).unwrap();

        print!("Password: ");
        io::stdout().flush().unwrap();
        io::stdin().read_line(&mut password).unwrap();

        (username.trim().to_string(), password.trim().to_string())
    };

    let auth_msg = match scelta.as_str() {
        "r" => ChatMessage {
            from: username.clone(),
            content: MessageType::Register {
                username: username.clone(),
                password: password.clone(),
            },
        },
        _ => ChatMessage {
            from: username.clone(),
            content: MessageType::Login {
                username: username.clone(),
                password: password.clone(),
            },
        },
    };

    let auth_json = serde_json::to_string(&auth_msg).unwrap();
    write
        .send(Message::Text(auth_json))
        .await
        .expect("Errore invio al server");

    // Ricezione risposta iniziale (prima di spawn)
    let prima_risposta = read_raw.next().await;

    // Ora possiamo spostare read_raw nel task secondario
    let mut read = Some(read_raw);

    if let Some(Ok(Message::Text(resp))) = prima_risposta {
        println!("📩 Server: {}", resp);

        #[derive(serde::Deserialize)]
        struct InvitiResponse {
            inviti: Vec<String>,
        }

        if let Ok(inviti_resp) = serde_json::from_str::<InvitiResponse>(&resp) {
            if !inviti_resp.inviti.is_empty() {
                println!("\nHai inviti pendenti da questi gruppi:");

                for gruppo in inviti_resp.inviti {
                    loop {
                        print!("Vuoi unirti al gruppo '{}'? [s/N]: ", gruppo);
                        io::stdout().flush().unwrap();

                        let mut scelta_invito = String::new();
                        io::stdin().read_line(&mut scelta_invito).unwrap();
                        let scelta_invito = scelta_invito.trim().to_lowercase();

                        if scelta_invito == "s" {
                            let join_msg = ChatMessage {
                                from: username.clone(),
                                content: MessageType::JoinGroup {
                                    group_name: gruppo.clone(),
                                },
                            };

                            let join_json = serde_json::to_string(&join_msg).unwrap();
                            write
                                .send(Message::Text(join_json))
                                .await
                                .expect("Errore invio JoinGroup");
                            println!("Richiesta di unione inviata al gruppo '{}'", gruppo);
                            break;
                        } else if scelta_invito == "n" || scelta_invito.is_empty() {
                            println!("Rifiutato invito per il gruppo '{}'", gruppo);
                            break;
                        } else {
                            println!("Risposta non valida, scrivi 's' o 'n'.");
                        }
                    }
                }
            } else {
                println!("Nessun invito pendente.");
            }
        }
    }

    // Task ricezione messaggi dal server
    let mut read_stream = read.take().unwrap();
    tokio::spawn(async move {
        while let Some(message) = read_stream.next().await {
            match message {
                Ok(Message::Text(txt)) => {
                    println!("\n📩 Messaggio dal server: {}", txt);
                    print!("> ");
                    io::stdout().flush().unwrap();
                }
                Ok(Message::Close(_)) => {
                    println!("❌ Connessione chiusa dal server");
                    break;
                }
                Err(e) => {
                    eprintln!("Errore ricezione messaggio: {}", e);
                    break;
                }
                _ => {}
            }
        }
    });

    // Menu principale
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();

    loop {
        println!("\nMenu:");
        println!("1. Crea un gruppo");
        println!("2. Manda un messaggio a un gruppo");
        println!("3. Manda un messaggio a un utente");
        println!("4. Esci");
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

                let group_msg = ChatMessage {
                    from: username.clone(),
                    content: MessageType::CreateGroup {
                        group_name: group_name.clone(),
                    },
                };

                let group_json = serde_json::to_string(&group_msg).unwrap();
                if let Err(e) = write.send(Message::Text(group_json)).await {
                    eprintln!("Errore invio CreateGroup: {}", e);
                    continue;
                }

                // Aspetta conferma dal server
                // Nota: qui non possiamo più leggere read (è nel task), quindi rimuovi questa parte se necessario
            }
            "2" => {
                print!("Nome del gruppo: ");
                io::stdout().flush().unwrap();

                let group_name = match lines.next_line().await {
                    Ok(Some(name)) if !name.trim().is_empty() => name.trim().to_string(),
                    _ => {
                        println!("Nome gruppo non valido, riprova.");
                        continue;
                    }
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

                let chat_msg = ChatMessage {
                    from: username.clone(),
                    content: MessageType::Text {
                        to: group_name,
                        text: testo,
                    },
                };

                let json = serde_json::to_string(&chat_msg).unwrap();
                if let Err(e) = write.send(Message::Text(json)).await {
                    eprintln!("Errore invio messaggio a gruppo: {}", e);
                    continue;
                }
            }
            "3" => {
                print!("Username destinatario: ");
                io::stdout().flush().unwrap();

                let to_user = match lines.next_line().await {
                    Ok(Some(u)) if !u.trim().is_empty() => u.trim().to_string(),
                    _ => {
                        println!("Username destinatario non valido, riprova.");
                        continue;
                    }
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

                let chat_msg = ChatMessage {
                    from: username.clone(),
                    content: MessageType::Text {
                        to: to_user,
                        text: testo,
                    },
                };

                let json = serde_json::to_string(&chat_msg).unwrap();
                if let Err(e) = write.send(Message::Text(json)).await {
                    eprintln!("Errore invio messaggio a utente: {}", e);
                    continue;
                }
            }
            "4" => {
                println!("Uscita dal client...");
                break;
            }
            _ => {
                println!("Opzione non valida, riprova.");
            }
        }
    }
}