// Modulo per la gestione del database (SQLite via rusqlite)
// Si occupa di persistenza utenti, messaggi, inviti, ecc.

use sqlx::SqlitePool;
use sqlx::QueryBuilder;
use sqlx::Row;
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

pub async fn group_exists(pool: &SqlitePool, group_id: i64) -> Result<bool, sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT COUNT(1) FROM groups WHERE id = ");
    builder.push_bind(group_id);
    let query = builder.build();
    let row = query.fetch_one(pool).await?;
    let count: i64 = row.try_get(0)?;
    Ok(count > 0)
}
