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

    let (mut write, mut read) = ws_stream.split();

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

    let msg = match scelta.as_str() {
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

    let json = serde_json::to_string(&msg).unwrap();
    write.send(Message::Text(json)).await.expect("Errore invio al server");

    // Ricevi e stampa risposta iniziale dal server (opzionale)
    if let Some(Ok(Message::Text(resp))) = read.next().await {
        println!("📩 Server: {}", resp);
    }

    // 🔹 Chiedi se l’utente vuole creare un gruppo
    println!("Vuoi creare un gruppo? [s/N]");
    print!("> ");
    io::stdout().flush().unwrap();
    let mut crea_gruppo = String::new();
    io::stdin().read_line(&mut crea_gruppo).unwrap();

    if crea_gruppo.trim().eq_ignore_ascii_case("s") {
        print!("Nome del gruppo: ");
        io::stdout().flush().unwrap();
        let mut group_name = String::new();
        io::stdin().read_line(&mut group_name).unwrap();

        let group_msg = ChatMessage {
            from: username.clone(),
            content: MessageType::CreateGroup {
                group_name: group_name.trim().to_string(),
            },
        };

        let group_json = serde_json::to_string(&group_msg).unwrap();
        write.send(Message::Text(group_json)).await.expect("Errore invio CreateGroup");

        // opzionale: ricevi conferma
        if let Some(Ok(Message::Text(resp))) = read.next().await {
            println!("📩 Server (gruppo): {}", resp);
        }
    }

    // 🔄 Task per ricevere messaggi dal server
    tokio::spawn(async move {
        while let Some(message) = read.next().await {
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

    // ✍️ Loop per inviare messaggi
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();

    print!("> ");
    io::stdout().flush().unwrap();

    while let Ok(Some(line)) = lines.next_line().await {
        let line = line.trim();
        if line.eq_ignore_ascii_case("exit") {
            println!("Uscita dal client...");
            break;
        }

        if line.is_empty() {
            print!("> ");
            io::stdout().flush().unwrap();
            continue;
        }

        let chat_msg = ChatMessage {
            from: username.clone(),
            content: MessageType::Text {
                to: "server".to_string(),
                text: line.to_string(),
            },
        };

        let json = serde_json::to_string(&chat_msg).unwrap();
        if let Err(e) = write.send(Message::Text(json)).await {
            eprintln!("Errore invio messaggio: {}", e);
            break;
        }

        print!("> ");
        io::stdout().flush().unwrap();
    }
}
