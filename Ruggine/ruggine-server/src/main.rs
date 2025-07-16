use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::Message;
use log::info;
use std::net::SocketAddr;
use std::process;
use futures_util::{StreamExt, SinkExt}; // per split e ciclo di lettura WebSocket

mod users;    // Gestione utenti (registrazione, login, lista utenti)
mod groups;   // Gestione gruppi (creazione, inviti, membri)
mod messages; // Gestione messaggi (invio, ricezione, broadcast)
mod server;   // Gestione connessioni WebSocket e dispatch
mod database; // Gestione database (SQLite)

#[tokio::main]
async fn main() {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();
    let addr = "127.0.0.1:8080";
    server::run(addr).await;
}
