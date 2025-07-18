use sqlx::{SqlitePool, Row};
use sqlx::sqlite::SqliteQueryResult;
use anyhow::{Result, anyhow};
// Modulo per la gestione del database (SQLite via rusqlite)
// Si occupa di persistenza utenti, messaggi, inviti, ecc.
use sqlx::QueryBuilder;
use ruggine_models::PersistentMessage;
use ruggine_models::GetMessagesRequest;

//i parametri None diventano NULL nel database
pub async fn save_message(pool: &SqlitePool, msg: &PersistentMessage) -> Result<i64, sqlx::Error> {
    let rec = sqlx::query(
        r#"INSERT INTO messages (sender_id, group_id, recipient_id, content, timestamp)
            VALUES (?, ?, ?, ?, ?)"#,
    )
    .bind(msg.sender_id)
    .bind(msg.group_id)
    .bind(msg.recipient_id)
    .bind(&msg.content)
    .bind(&msg.timestamp)
    .execute(pool)
    .await?;
    Ok(rec.last_insert_rowid())
}

pub async fn get_messages(pool: &SqlitePool, request: &GetMessagesRequest) -> Result<Vec<(i64, i64, String, String, String)>, sqlx::Error> {
    let mut builder = QueryBuilder::new("SELECT m.id, m.sender_id, m.content, m.timestamp, u.username FROM messages m JOIN users u ON m.sender_id = u.id WHERE 1=1");
    if let Some(group_id) = request.group_id {
        builder.push(" AND m.group_id = ").push_bind(group_id);
    }
    if let Some(recipient_id) = request.recipient_id {
        builder.push(" AND m.recipient_id = ").push_bind(recipient_id);
    }
    if let (Some(before), Some(before_id)) = (&request.before, request.before_id) {
        builder.push(" AND (m.timestamp < ").push_bind(before)
            .push(" OR (m.timestamp = ").push_bind(before)
            .push(" AND m.id < ").push_bind(before_id).push(")")
            .push(")");
    } else if let Some(before) = &request.before {
        builder.push(" AND m.timestamp < ").push_bind(before);
    } else if let Some(before_id) = request.before_id {
        builder.push(" AND m.id < ").push_bind(before_id);
    }
    builder.push(" ORDER BY m.timestamp DESC, m.id DESC");
    if let Some(limit) = request.limit {
        builder.push(" LIMIT ").push_bind(limit);
    }
    let query = builder.build_query_as::<(i64, i64, String, String, String)>();
    let rows = query.fetch_all(pool).await?;
    Ok(rows)
}

pub async fn get_group_member_ids(pool: &SqlitePool, group_id: i64) -> Result<Vec<i64>, sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT user_id FROM group_members WHERE group_id = ");
    builder.push_bind(group_id);
    let query = builder.build();
    let rows = query.fetch_all(pool).await?;
    Ok(rows.into_iter().map(|row| row.get_unchecked(0)).collect())//get_unchecked(0) solo prima colonna
}

pub async fn user_exists(pool: &SqlitePool, user_id: i64) -> Result<bool, sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT COUNT(1) FROM users WHERE id = ");
    builder.push_bind(user_id);
    let query = builder.build();
    let row = query.fetch_one(pool).await?;
    let count: i64 = row.try_get(0)?;
    Ok(count > 0)
}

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

pub async fn group_exists(pool: &SqlitePool, group_id: i64) -> Result<bool, sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT COUNT(1) FROM groups WHERE id = ");
    builder.push_bind(group_id);
    let query = builder.build();
    let row = query.fetch_one(pool).await?;
    let count: i64 = row.try_get(0)?;
    Ok(count > 0)
}

/// Registra un nuovo utente
pub async fn registra_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<i64, sqlx::Error> {
    let rec = sqlx::query("INSERT INTO utenti (username, password) VALUES (?, ?)")
        .bind(username)
        .bind(password)
        .execute(pool)
        .await?;
    Ok(rec.last_insert_rowid())
}

/// Verifica login
pub async fn login_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<Option<i64>, anyhow::Error> {
    println!("Pool: {:?}", pool);
    let res: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM utenti WHERE username = ? AND password = ?"
    )
    .bind(username)
    .bind(password)
    .fetch_optional(pool)
    .await?;
    Ok(res)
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
