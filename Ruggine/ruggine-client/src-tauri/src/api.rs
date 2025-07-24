use anyhow::Result;
use ruggine_client::client_gui::{
    get_messages_via_ws, login_via_ws, logout_via_ws, request_all_user_groups_via_ws,
    request_all_users_via_ws, send_message_via_ws, signup_via_ws, request_all_group_members_via_ws,
    request_leave_group_via_ws, request_delete_group_via_ws, request_create_group_via_ws,
    request_invite_user_via_ws, request_join_group_via_ws, request_remove_member_via_ws,
    request_all_pending_invites_via_ws, request_reject_invite_via_ws,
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

#[command]
pub async fn leave_group(groupId: i64) -> Result<ServerResponse, String> {
    request_leave_group_via_ws(groupId).await
}

#[command]
pub async fn delete_group(groupId: i64) -> Result<ServerResponse, String> {
    request_delete_group_via_ws(groupId).await
}

#[command]
pub async fn create_group(groupName: String) -> Result<ServerResponse, String> {
    request_create_group_via_ws(groupName).await
}

#[command]
pub async fn invite_user(username: String, groupId: i64) -> Result<ServerResponse, String> {
    request_invite_user_via_ws(username, groupId).await
}

#[command]
pub async fn join_group(groupId: i64) -> Result<ServerResponse, String> {
    request_join_group_via_ws(groupId).await
}

#[command]
pub async fn remove_member(groupId: i64, userId: i64) -> Result<ServerResponse, String> {
    request_remove_member_via_ws(groupId, userId).await
}

#[command]
pub async fn list_all_pending_invites() -> Result<ServerResponse, String> {
    request_all_pending_invites_via_ws().await
}

#[command]
pub async fn reject_invite(groupId: i64) -> Result<ServerResponse, String> {
    request_reject_invite_via_ws(groupId).await
}