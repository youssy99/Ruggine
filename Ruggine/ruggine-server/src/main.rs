
mod groups;     // Gestione gruppi (creazione, inviti, membri)
mod messages;   // Gestione messaggi (invio, ricezione, broadcast)
mod server;     // Gestione connessioni WebSocket e dispatch
mod monitoring; // Monitoraggio prestazioni CPU
mod auth;      // Gestione utenti (registrazione, login, autenticazione)
mod database;   // Gestione DB e funzioni persistenti

use std::sync::Arc;
use sqlx::sqlite::SqlitePool;
use monitoring::CpuMonitor;
use database::init_db;

#[tokio::main]
async fn main() {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();
    
    let addr = "127.0.0.1:8080";
    
    // Calcola il path di ruggine.db e cpu_usage_log.txt risalendo dalla directory dell'eseguibile
    let (db_path, log_file_path) = match std::env::current_exe() {
        Ok(mut exe_path) => {
            exe_path.pop();
            exe_path.pop();
            exe_path.pop(); 
            exe_path.push("ruggine-server");
            let mut db_path = exe_path.clone();
            db_path.push("ruggine.db");
            let mut log_file_path = exe_path;
            log_file_path.push("cpu_usage_log.txt");
            (db_path.to_string_lossy().to_string(), log_file_path.to_string_lossy().to_string())
        },
        Err(_) => (
            "ruggine.db".to_string(),
            "cpu_usage_log.txt".to_string()
        ),
    };

    // Crea il pool e inizializza il database
    let db = SqlitePool::connect(&format!("sqlite://{}", db_path))
        .await
        .expect("Impossibile aprire il database");

    // Inizializza le tabelle
    if let Err(e) = init_db(&db).await {
        panic!("Errore durante l'inizializzazione del database: {}", e);
    }
    // Crea la tabella inviti (se non esiste)
    if let Err(e) = database::create_inviti_table(&db).await {
        panic!("Errore creazione tabella inviti: {}", e);
    }

    let cpu_monitor = CpuMonitor::new(log_file_path);
    tokio::spawn(async move {
        cpu_monitor.start_monitoring().await;
    });
    
    log::info!("Server avviato con monitoraggio CPU attivo");
    server::run(addr, db).await;
}