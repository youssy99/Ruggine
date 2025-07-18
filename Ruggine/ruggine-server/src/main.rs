
mod users;    // Gestione utenti (registrazione, login, lista utenti)
mod groups;   // Gestione gruppi (creazione, inviti, membri)
mod messages; // Gestione messaggi (invio, ricezione, broadcast)
mod server;   // Gestione connessioni WebSocket e dispatch
mod database;
mod monitoring; // Monitoraggio prestazioni CPU

use std::sync::Arc;
use sqlx::sqlite::SqlitePool;
use monitoring::CpuMonitor;

#[tokio::main]
async fn main() {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();
    
    let addr = "127.0.0.1:8080";
    
    // Calcola il path di ruggine.db e cpu_usage_log.txt risalendo dalla directory dell'eseguibile
    let (db_path, log_file_path) = match std::env::current_exe() {
        Ok(mut exe_path) => {
            // target/release/ruggine-server.exe -> risalgo 3 volte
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
    
    let db = SqlitePool::connect(&format!("sqlite://{}", db_path)).await.expect("Impossibile aprire il database");
    
    let cpu_monitor = CpuMonitor::new(log_file_path);
    tokio::spawn(async move {
        cpu_monitor.start_monitoring().await;
    });
    
    log::info!("Server avviato con monitoraggio CPU attivo");
    server::run(addr, db).await;
}
