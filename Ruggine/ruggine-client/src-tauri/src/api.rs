use anyhow::Result;
use ruggine_client::client_gui::{
    get_messages_via_ws, login_via_ws, logout_via_ws, request_all_user_groups_via_ws,
    request_all_users_via_ws, send_message_via_ws, signup_via_ws, request_all_group_members_via_ws
};
use ruggine_models::{GetMessagesRequest, IncomingMessage, ServerResponse};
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
pub async fn signup(username: String, password: String) -> Result<LoginResult, String> {
    let (id, response) = signup_via_ws(username, password).await?;

    if let ServerResponse::RegisterResponse { username, .. } = response {
        Ok(LoginResult {
            user_id: id,
            username,
        })
    } else {
        Err("Signup fallito: risposta inattesa.".to_string())
    }
}

#[command]
pub async fn logout() -> Result<ServerResponse, String> {
    logout_via_ws().await
}

#[command]
pub async fn list_all_users_except(id: i64) -> Result<ServerResponse, String> {
    request_all_users_via_ws(id).await
}

#[command]
pub async fn get_messages(request: GetMessagesRequest) -> Result<ServerResponse, String> {
    get_messages_via_ws(request).await
}

#[command]
pub async fn send_message(incomingMessage: IncomingMessage) -> Result<ServerResponse, String> {
    send_message_via_ws(incomingMessage).await
}

#[command]
pub async fn list_all_user_groups() -> Result<ServerResponse, String> {
    request_all_user_groups_via_ws().await
}

#[command]
pub async fn list_all_group_members(groupId: i64) -> Result<ServerResponse, String> {
    request_all_group_members_via_ws(groupId).await
}