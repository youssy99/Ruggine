use sqlx::{SqlitePool, Row};
use sqlx::sqlite::SqliteQueryResult;
use anyhow::{Result, anyhow};
use sqlx::{QueryBuilder};
use ruggine_models::{PersistentMessage, GetMessagesRequest, ChatEntry, ServerResponse};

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

   

    // gruppi
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS gruppi (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nome TEXT NOT NULL,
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
pub async fn registra_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<i64, String> {
    // 1. Controllo esistenza username
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM utenti WHERE username = ?")
        .bind(username)
        .fetch_optional(pool)
        .await
        .map_err(|e| format!("500|Errore DB: {}", e))?;

    if exists.is_some() {
        return Err("409|Errore: utente già registrato".to_string());
    }

    // 2. Inserimento
    let rec = sqlx::query("INSERT INTO utenti (username, password) VALUES (?, ?)")
        .bind(username)
        .bind(password)
        .execute(pool)
        .await
        .map_err(|e| format!("500|Errore interno registrazione: {}", e))?;

    Ok(rec.last_insert_rowid())
}

/// Verifica login
pub async fn login_utente(pool: &SqlitePool, username: &str, password: &str) -> Result<Option<i64>, anyhow::Error> {
    //println!("Pool: {:?}", pool);
    println!("Tentativo login → username: {}, password: {}", username, password);
    let res: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM utenti WHERE username = ? AND password = ?"
    )
    .bind(username)
    .bind(password)
    .fetch_optional(pool)
    .await?;

    println!("Risultato query login: {:?}", res);
    Ok(res)
}

/// Crea gruppo e associa il creatore
pub async fn crea_gruppo(
    pool: &SqlitePool,
    nome_gruppo: &str,
    creatore_username: &str,
) -> Result<i64, sqlx::Error> {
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
    let gruppo_id: i64 = sqlx::query_scalar("SELECT id FROM gruppi WHERE nome = ? AND creatore_id = ? ORDER BY id DESC LIMIT 1")
        .bind(nome_gruppo)
        .bind(creatore_id)
        .fetch_one(pool)
        .await?;

    // Associa creatore al gruppo
    sqlx::query("INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?, ?)")
        .bind(creatore_id)
        .bind(gruppo_id)
        .execute(pool)
        .await?;

    Ok(gruppo_id)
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

    let utente_id = utente_id.unwrap();

    // Controlla se la relazione esiste già
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM utenti_gruppi WHERE utente_id = ? AND gruppo_id = ?"
    )
    .bind(utente_id)
    .bind(group_id)
    .fetch_optional(pool)
    .await?;

    if exists.is_some() {
        // L'utente è già nel gruppo
        return Ok(false);
    }

    // Inserisci relazione
    sqlx::query(
        "INSERT INTO utenti_gruppi (utente_id, gruppo_id) VALUES (?, ?)"
    )
    .bind(utente_id)
    .bind(group_id)
    .execute(pool)
    .await?;

    Ok(true)
}

pub async fn get_group_members(
    pool: &SqlitePool,
    group_id: i64,
) -> Result<(i64, Vec<(i64, String)>), anyhow::Error> {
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
    group_id: i64,
    user_name: &str,
) -> Result<i64, anyhow::Error> {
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
        return Err(anyhow::anyhow!("L'utente '{}' non è membro del gruppo '{}'", user_name, group_id));
    }

    Ok(user_id)
}

pub async fn delete_group_by_id(
    db: &sqlx::SqlitePool,
    group_id: i64,
) -> Result<(), sqlx::Error> {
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

pub async fn leave_group_by_id(
    db: &sqlx::SqlitePool,
    user_id: i64,
    group_id: i64,
) -> Result<(), sqlx::Error> {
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

pub async fn get_group_name_by_id(
    pool: &SqlitePool,
    group_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT nome FROM gruppi WHERE id = ?")
        .bind(group_id)
        .fetch_optional(pool)
        .await
}


pub async fn get_user_groups(username: &str, db: &sqlx::SqlitePool) -> Result<Vec<(i64, String)>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT g.id, g.nome
        FROM gruppi g
        INNER JOIN utenti_gruppi ug ON g.id = ug.gruppo_id
        INNER JOIN utenti u ON ug.utente_id = u.id
        WHERE u.username = ?
        "#
    )
    .bind(username)
    .fetch_all(&*db)
    .await?;

    let groups = rows
        .into_iter()
        .filter_map(|row| {
            let id = row.try_get::<i64, _>("id").ok()?;
            let nome = row.try_get::<String, _>("nome").ok()?;
            Some((id, nome))
        })
        .collect();

    Ok(groups)
}

// --- INVITI ---

// Crea la tabella inviti (da eseguire in fase di setup DB)
pub async fn create_inviti_table(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS inviti (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            id_utente_invitante INTEGER NOT NULL,
            id_utente_invitato INTEGER NOT NULL,
            id_gruppo INTEGER NOT NULL,
            accettato BOOLEAN NOT NULL DEFAULT 0,
            FOREIGN KEY (id_utente_invitante) REFERENCES utenti(id),
            FOREIGN KEY (id_utente_invitato) REFERENCES utenti(id),
            FOREIGN KEY (id_gruppo) REFERENCES gruppi(id) ON DELETE CASCADE
        )
        "#
    )
    .execute(pool)
    .await?;
    Ok(())
}

// Inserisce un nuovo invito
pub async fn inserisci_invito(
    pool: &SqlitePool,
    id_utente_invitante: i64,
    id_utente_invitato: i64,
    id_gruppo: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO inviti (id_utente_invitante, id_utente_invitato, id_gruppo, accettato) VALUES (?, ?, ?, 0)"
    )
    .bind(id_utente_invitante)
    .bind(id_utente_invitato)
    .bind(id_gruppo)
    .execute(pool)
    .await?;
    Ok(())
}

// Controlla se esiste già un invito pending per quell'utente e gruppo
pub async fn invito_pendente(
    pool: &SqlitePool,
    id_utente_invitato: i64,
    id_gruppo: i64,
) -> Result<bool, sqlx::Error> {
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM inviti WHERE id_utente_invitato = ? AND id_gruppo = ? AND accettato = 0"
    )
    .bind(id_utente_invitato)
    .bind(id_gruppo)
    .fetch_optional(pool)
    .await?;
    Ok(exists.is_some())
}

// Accetta un invito (setta accettato=true)
pub async fn accetta_invito(
    pool: &SqlitePool,
    id_utente_invitato: i64,
    id_gruppo: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE inviti SET accettato = 1 WHERE id_utente_invitato = ? AND id_gruppo = ? AND accettato = 0"
    )
    .bind(id_utente_invitato)
    .bind(id_gruppo)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

// Verifica se l'utente è già membro del gruppo
pub async fn utente_in_gruppo(
    pool: &SqlitePool,
    id_utente: i64,
    id_gruppo: i64,
) -> Result<bool, sqlx::Error> {
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM utenti_gruppi WHERE utente_id = ? AND gruppo_id = ?"
    )
    .bind(id_utente)
    .bind(id_gruppo)
    .fetch_optional(pool)
    .await?;
    Ok(exists.is_some())
}

pub async fn get_pending_invites(pool: &SqlitePool, id_utente_invitato: i64) -> Result<Vec<(i64, String, i64, String)>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT i.id_utente_invitante, u.username as owner_username, i.id_gruppo, g.nome as group_name
        FROM inviti i
        INNER JOIN utenti u ON i.id_utente_invitante = u.id
        INNER JOIN gruppi g ON i.id_gruppo = g.id
        WHERE i.id_utente_invitato = ? AND i.accettato = 0
        "#
    )
    .bind(id_utente_invitato)
    .fetch_all(pool)
    .await?;

    let invites = rows
        .into_iter()
        .filter_map(|row| {
            let owner_id = row.try_get::<i64, _>("id_utente_invitante").ok()?;
            let owner_username = row.try_get::<String, _>("owner_username").ok()?;
            let group_id = row.try_get::<i64, _>("id_gruppo").ok()?;
            let group_name = row.try_get::<String, _>("group_name").ok()?;
            Some((owner_id, owner_username, group_id, group_name))
        })
        .collect();
    Ok(invites)
}

pub async fn cancella_invito_pendente(pool: &SqlitePool, id_utente_invitato: i64, id_gruppo: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM inviti WHERE id_utente_invitato = ? AND id_gruppo = ? AND accettato = 0"
    )
    .bind(id_utente_invitato)
    .bind(id_gruppo)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn get_all_users(pool: &SqlitePool, exclude_id: i64) -> Result<Vec<(i64, String)>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, username FROM utenti WHERE id != ?")
        .bind(exclude_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().filter_map(|row| {
        let id = row.try_get::<i64, _>("id").ok()?;
        let username = row.try_get::<String, _>("username").ok()?;
        Some((id, username))
    }).collect())
}

pub async fn list_chats_by_user_id(user_id: i64, pool: &SqlitePool) -> Result<ServerResponse> {
    let mut chats = Vec::new();

    // Gruppi in cui è membro
    let group_rows = sqlx::query(
        r#"
        SELECT g.id, g.nome
        FROM gruppi g
        JOIN utenti_gruppi ug ON g.id = ug.gruppo_id
        WHERE ug.utente_id = ?
        "#
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    for row in group_rows {
        let group_id: i64 = row.get("id");
        let group_name: String = row.get("nome");
        chats.push(ChatEntry::Group { group_id, group_name });
    }

    // Chat dirette
    let direct_rows = sqlx::query(
        r#"
        SELECT DISTINCT u.id, u.username
        FROM utenti u
        WHERE u.id != ?
          AND (
            u.id IN (SELECT recipient_id FROM messages WHERE sender_id = ? AND recipient_id IS NOT NULL)
            OR
            u.id IN (SELECT sender_id FROM messages WHERE recipient_id = ?)
          )
        "#
    )
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    for row in direct_rows {
        let user_id: i64 = row.get("id");
        let username: String = row.get("username");
        chats.push(ChatEntry::Direct { user_id, username });
    }

    Ok(ServerResponse::ListChats { chats })
}