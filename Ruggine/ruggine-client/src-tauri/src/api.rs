use anyhow::Result;
use ruggine_client::client_gui::{login_via_ws, request_all_users_via_ws};
use ruggine_models::{ServerResponse};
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
pub async fn list_all_users_except(id: i64) -> Result<ServerResponse, String> {
    ruggine_client::client_gui::request_all_users_via_ws(id).await
}