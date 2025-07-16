use rusqlite::{Connection, Result};

/// Inizializza il database e crea le tabelle base se non esistono
pub fn init_db(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;

    // Tabella utenti
    conn.execute(
        "CREATE TABLE IF NOT EXISTS utenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL,
            password TEXT NOT NULL
        )",
        [],
    )?;

    // Tabella messaggi pendenti
    conn.execute(
        "CREATE TABLE IF NOT EXISTS messaggi_pendenti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            destinatario TEXT NOT NULL,
            messaggio TEXT NOT NULL,
            timestamp INTEGER DEFAULT (strftime('%s','now'))
        )",
        [],
    )?;

    // Tabella gruppi
    conn.execute(
        "CREATE TABLE IF NOT EXISTS gruppi (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nome TEXT UNIQUE NOT NULL,
            creatore_id INTEGER NOT NULL,
            FOREIGN KEY(creatore_id) REFERENCES utenti(id)
        )",
        [],
    )?;

    // Associazione utenti-gruppi (molti a molti)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS utenti_gruppi (
            utente_id INTEGER NOT NULL,
            gruppo_id INTEGER NOT NULL,
            FOREIGN KEY(utente_id) REFERENCES utenti(id),
            FOREIGN KEY(gruppo_id) REFERENCES gruppi(id),
            PRIMARY KEY(utente_id, gruppo_id)
        )",
        [],
    )?;

    Ok(conn)
}

/// Registra un nuovo utente nel database
pub fn registra_utente(conn: &Connection, username: &str, password: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO utenti (username, password) VALUES (?1, ?2)",
        &[username, password],
    )?;
    Ok(())
}

/// Verifica login
pub fn login_utente(conn: &Connection, username: &str, password: &str) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT COUNT(*) FROM utenti WHERE username = ?1 AND password = ?2")?;
    let count: i64 = stmt.query_row([username, password], |row| row.get(0))?;
    Ok(count == 1)
}

/// Crea un nuovo gruppo (solo se non esiste) e lo assegna al creatore
pub fn crea_gruppo(conn: &Connection, nome_gruppo: &str, creatore_username: &str) -> Result<bool> {
    // Verifica se esiste già
    let mut stmt = conn.prepare("SELECT COUNT(*) FROM gruppi WHERE nome = ?1")?;
    let count: i64 = stmt.query_row([nome_gruppo], |row| row.get(0))?;
    if count > 0 {
        return Ok(false); // già esiste
    }

    // Prendi ID creatore
    let mut stmt = conn.prepare("SELECT id FROM utenti WHERE username = ?1")?;
    let creatore_id: i64 = stmt.query_row([creatore_username], |row| row.get(0))?;

    // Inserisci nuovo gruppo
    conn.execute(
        "INSERT INTO gruppi (nome, creatore_id) VALUES (?1, ?2)",
        &[nome_gruppo, &creatore_id.to_string()],
    )?;

    // Ottieni ID del nuovo gruppo
    let gruppo_id: i64 = conn.query_row(
        "SELECT id FROM gruppi WHERE nome = ?1",
        [nome_gruppo],
        |row| row.get(0),
    )?;

    // Associa creatore al gruppo
    conn.execute(
        "INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?1, ?2)",
        &[&creatore_id.to_string(), &gruppo_id.to_string()],
    )?;

    Ok(true)
}
