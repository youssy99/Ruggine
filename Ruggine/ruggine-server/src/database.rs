use sqlx::{SqlitePool, Row};
use sqlx::sqlite::SqliteQueryResult;
use anyhow::{Result, anyhow};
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
    let mut builder = QueryBuilder::new("SELECT m.id, m.sender_id, m.content, m.timestamp, u.username FROM messages m JOIN utenti u ON m.sender_id = u.id WHERE 1=1");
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
    let mut builder = sqlx::QueryBuilder::new("SELECT utente_id FROM utenti_gruppi WHERE gruppo_id = ");
    builder.push_bind(group_id);
    let query = builder.build();
    let rows = query.fetch_all(pool).await?;
    Ok(rows.into_iter().map(|row| row.get_unchecked(0)).collect())//get_unchecked(0) solo prima colonna
}

pub async fn user_exists(pool: &SqlitePool, user_id: i64) -> Result<bool, sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT COUNT(1) FROM utenti WHERE id = ");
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
    let mut builder = sqlx::QueryBuilder::new("SELECT COUNT(1) FROM gruppi WHERE id = ");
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
    //println!("Pool: {:?}", pool);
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
pub async fn crea_gruppo(
    pool: &SqlitePool,
    nome_gruppo: &str,
    creatore_username: &str,
) -> Result<Option<i64>, sqlx::Error> {
    // Verifica esistenza
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM gruppi WHERE nome = ?")
        .bind(nome_gruppo)
        .fetch_one(pool)
        .await?;
    if count > 0 {
        return Ok(None); // esiste già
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

    // Ottieni ID del gruppo appena creato
    let gruppo_id: i64 = sqlx::query_scalar("SELECT id FROM gruppi WHERE nome = ?")
        .bind(nome_gruppo)
        .fetch_one(pool)
        .await?;

    // Associa creatore al gruppo
    sqlx::query("INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?, ?)")
        .bind(creatore_id)
        .bind(gruppo_id)
        .execute(pool)
        .await?;

    Ok(Some(gruppo_id))
}

pub async fn aggiungi_utente_al_gruppo(
    pool: &SqlitePool,
    user_id: &i64,
    group_id: &i64,
) -> Result<bool> {
    // Recupera utente_id
    let utente_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM utenti WHERE id = ?"
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    if utente_id.is_none() {
        return Err(anyhow!("Utente '{}' non trovato", user_id));
    }

    // Recupera gruppo_id
    let gruppo_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM gruppi WHERE id = ?"
    )
    .bind(group_id)
    .fetch_optional(pool)
    .await?;

    if gruppo_id.is_none() {
        return Err(anyhow!("Gruppo '{}' non trovato", group_id));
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
    .await?;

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

pub async fn get_group_members(
    pool: &SqlitePool,
    group_name: &str,
) -> Result<(i64, Vec<(i64, String)>), anyhow::Error> {
    let group_id_opt: Option<i64> = sqlx::query_scalar("SELECT id FROM gruppi WHERE nome = ?")
        .bind(group_name)
        .fetch_optional(pool)
        .await?;

    let group_id = group_id_opt.ok_or_else(|| anyhow::anyhow!("Gruppo '{}' non trovato", group_name))?;

    let rows = sqlx::query(
        r#"
        SELECT utenti.id as user_id, utenti.username
        FROM utenti
        INNER JOIN utenti_gruppi ON utenti.id = utenti_gruppi.utente_id
        WHERE utenti_gruppi.gruppo_id = ?
        "#
    )
    .bind(group_id)
    .fetch_all(pool)
    .await?;

    let members = rows.into_iter()
        .map(|row| {
            let user_id: i64 = row.try_get("user_id")?;
            let username: String = row.try_get("username")?;
            Ok((user_id, username))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

    Ok((group_id, members))
}

pub async fn remove_user_from_group(
    pool: &SqlitePool,
    group_name: &str,
    user_name: &str,
) -> Result<(), anyhow::Error> {
    // Prendi l'id del gruppo
    let group_id: i64 = sqlx::query_scalar("SELECT id FROM gruppi WHERE nome = ?")
        .bind(group_name)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Gruppo '{}' non trovato", group_name))?;

    // Prendi l'id dell'utente
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM utenti WHERE username = ?")
        .bind(user_name)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Utente '{}' non trovato", user_name))?;

    // Rimuovi la relazione utente-gruppo
    let result = sqlx::query("DELETE FROM utenti_gruppi WHERE utente_id = ? AND gruppo_id = ?")
        .bind(user_id)
        .bind(group_id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(anyhow::anyhow!("L'utente '{}' non è membro del gruppo '{}'", user_name, group_name));
    }

    Ok(())
}

pub async fn delete_group_by_name(
    db: &sqlx::SqlitePool,
    group_name: &str,
) -> Result<(), sqlx::Error> {
    // Prendi l'id del gruppo dato il nome
    let group_id_row = sqlx::query("SELECT id FROM gruppi WHERE nome = ?")
        .bind(group_name)
        .fetch_optional(db)
        .await?;

    let group_id = match group_id_row {
        Some(row) => row.try_get::<i64, _>("id")?,
        None => return Err(sqlx::Error::RowNotFound),
    };

    // Cancella tutte le associazioni utenti-gruppi con questo group_id
    sqlx::query("DELETE FROM utenti_gruppi WHERE gruppo_id = ?")
        .bind(group_id)
        .execute(db)
        .await?;

    // Cancella il gruppo
    sqlx::query("DELETE FROM gruppi WHERE id = ?")
        .bind(group_id)
        .execute(db)
        .await?;

    Ok(())
}

pub async fn leave_group_by_name(
    db: &sqlx::SqlitePool,
    username: &str,
    group_name: &str,
) -> Result<(), sqlx::Error> {
    // Prendi l'id del gruppo dato il nome
    let group_id_row = sqlx::query("SELECT id FROM gruppi WHERE nome = ?")
        .bind(group_name)
        .fetch_optional(db)
        .await?;

    let group_id = match group_id_row {
        Some(row) => row.try_get::<i64, _>("id")?,
        None => return Err(sqlx::Error::RowNotFound),
    };

    // Prendi l'id utente dato lo username
    let user_id_row = sqlx::query("SELECT id FROM utenti WHERE username = ?")
        .bind(username)
        .fetch_optional(db)
        .await?;

    let user_id = match user_id_row {
        Some(row) => row.try_get::<i64, _>("id")?,
        None => return Err(sqlx::Error::RowNotFound),
    };

    // Cancella la riga di associazione utente-gruppo
    let result = sqlx::query("DELETE FROM utenti_gruppi WHERE gruppo_id = ? AND utente_id = ?")
        .bind(group_id)
        .bind(user_id)
        .execute(db)
        .await?;

    if result.rows_affected() == 0 {
        // l'utente non era nel gruppo
        return Err(sqlx::Error::RowNotFound);
    }

    Ok(())
}

pub async fn get_user_groups(username: &str, db: &sqlx::SqlitePool) -> Result<Vec<String>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT g.nome
        FROM gruppi g
        INNER JOIN utenti_gruppi ug ON g.id = ug.gruppo_id
        INNER JOIN utenti u ON ug.utente_id = u.id
        WHERE u.username = ?
        "#
    )
    .bind(username)
    .fetch_all(&*db)
    .await?;

    let group_names = rows
        .into_iter()
        .filter_map(|row| row.try_get::<String, _>("nome").ok())
        .collect();

    Ok(group_names)
}
