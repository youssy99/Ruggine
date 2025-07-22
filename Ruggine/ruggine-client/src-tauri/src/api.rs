use anyhow::Result;
use ruggine_client::client_gui::{login_via_ws, request_chats_via_ws};
use ruggine_models::{ChatEntry, ServerResponse};
use ruggine_server::database::list_chats_by_user_id;
use sqlx::{Row, SqlitePool};
use tauri::command;

#[derive(serde::Serialize)]
pub struct LoginResult {
    pub user_id: i64,
    pub username: String,
}

#[command]
pub async fn login(username: String, password: String) -> Result<LoginResult, String> {
    let (id, response) = login_via_ws(username, password).await?;

    if let ServerResponse::LoginResponse { username, .. } = response {
        Ok(LoginResult {
            user_id: id,
            username,
        })
    } else {
        Err("Login fallito: risposta inattesa.".to_string())
    }
}

#[command]
pub async fn list_chats(id: i64) -> Result<ServerResponse, String> {
    request_chats_via_ws(id).await
}
