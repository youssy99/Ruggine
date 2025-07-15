// Modulo per la gestione del database (SQLite via rusqlite)
// Si occupa di persistenza utenti, messaggi, inviti, ecc.

use rusqlite::{Connection, Result};

/// Inizializza il database e crea le tabelle base se non esistono
pub fn init_db(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    // Tabella utenti (esempio base)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS utenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL
        )",
        [],
    )?;
    // Tabella messaggi pendenti (per utenti offline)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS messaggi_pendenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            destinatario TEXT NOT NULL,
            messaggio TEXT NOT NULL,
            timestamp INTEGER DEFAULT (strftime('%s','now'))
        )",
        [],
    )?;
    // In futuro: tabelle gruppi, inviti, ecc.
    Ok(conn)
}
