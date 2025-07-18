use sqlx::{SqlitePool, Row};
use sqlx::sqlite::SqliteQueryResult;
use anyhow::{Result, anyhow};

/// Inizializza il database e crea le tabelle se non esistono
pub async fn init_db(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // utenti
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS utenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL,
            password TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;

    // messaggi_pendenti
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS messaggi_pendenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            destinatario TEXT NOT NULL,
            messaggio TEXT NOT NULL,
            timestamp INTEGER DEFAULT (strftime('%s','now'))
        )",
    )
    .execute(pool)
    .await?;

    // gruppi
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS gruppi (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nome TEXT UNIQUE NOT NULL,
            creatore_id INTEGER NOT NULL,
            FOREIGN KEY(creatore_id) REFERENCES utenti(id)
        )",
    )
    .execute(pool)
    .await?;

    // utenti_gruppi
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS utenti_gruppi (
            utente_id INTEGER NOT NULL,
            gruppo_id INTEGER NOT NULL,
            FOREIGN KEY(utente_id) REFERENCES utenti(id),
            FOREIGN KEY(gruppo_id) REFERENCES gruppi(id),
            PRIMARY KEY(utente_id, gruppo_id)
        )",
    )
    .execute(pool)
    .await?;

    Ok(())
}

/// Registra un nuovo utente
pub async fn registra_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO utenti (username, password) VALUES (?, ?)")
        .bind(username)
        .bind(password)
        .execute(pool)
        .await?;
    Ok(())
}

/// Verifica login
pub async fn login_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<bool, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM utenti WHERE username = ? AND password = ?",
    )
    .bind(username)
    .bind(password)
    .fetch_one(pool)
    .await?;
    Ok(count == 1)
}

/// Crea gruppo e associa il creatore, se non esiste già
pub async fn crea_gruppo(pool: &SqlitePool, nome_gruppo: &str, creatore_username: &str) -> Result<bool, sqlx::Error> {
    // Verifica esistenza
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM gruppi WHERE nome = ?")
        .bind(nome_gruppo)
        .fetch_one(pool)
        .await?;
    if count > 0 {
        return Ok(false); // esiste già
    }

    // Ottieni ID del creatore
    let creatore_id: i64 = sqlx::query_scalar("SELECT id FROM utenti WHERE username = ?")
        .bind(creatore_username)
        .fetch_one(pool)
        .await?;

    // Inserisci gruppo
    sqlx::query("INSERT INTO gruppi (nome, creatore_id) VALUES (?, ?)")
        .bind(nome_gruppo)
        .bind(creatore_id)
        .execute(pool)
        .await?;

    // Ottieni ID del gruppo
    let gruppo_id: i64 = sqlx::query_scalar("SELECT id FROM gruppi WHERE nome = ?")
        .bind(nome_gruppo)
        .fetch_one(pool)
        .await?;

    // Associa utente-gruppo
    sqlx::query("INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?, ?)")
        .bind(creatore_id)
        .bind(gruppo_id)
        .execute(pool)
        .await?;

    Ok(true)
}

pub async fn aggiungi_utente_al_gruppo(
    pool: &SqlitePool,
    username: &str,
    group_name: &str,
) -> Result<bool> {
    // Recupera utente_id
    let utente_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM utenti WHERE username = ?"
    )
    .bind(username)
    .fetch_optional(pool)
    .await?
    .flatten();

    if utente_id.is_none() {
        return Err(anyhow!("Utente '{}' non trovato", username));
    }

    // Recupera gruppo_id
    let gruppo_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM gruppi WHERE nome = ?"
    )
    .bind(group_name)
    .fetch_optional(pool)
    .await?
    .flatten();

    if gruppo_id.is_none() {
        return Err(anyhow!("Gruppo '{}' non trovato", group_name));
    }

    let utente_id = utente_id.unwrap();
    let gruppo_id = gruppo_id.unwrap();

    // Controlla se la relazione esiste già
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM utenti_gruppi WHERE utente_id = ? AND gruppo_id = ?"
    )
    .bind(utente_id)
    .bind(gruppo_id)
    .fetch_optional(pool)
    .await?
    .flatten();

    if exists.is_some() {
        // L’utente è già nel gruppo
        return Ok(false);
    }

    // Inserisci relazione
    sqlx::query(
        "INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?, ?)"
    )
    .bind(utente_id)
    .bind(gruppo_id)
    .execute(pool)
    .await?;

    Ok(true)
}
