use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use ruggine_models::{GetMessagesRequest, IncomingMessage, MessageType, ServerResponse};
use sqlx::{Row, SqlitePool};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;

pub async fn login_via_ws(
    username: String,
    password: String,
) -> Result<(i64, ServerResponse), String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;

    let (mut write, mut read) = ws_stream.split();

    let login_msg = MessageType::LoginRequest { username, password };
    let json = serde_json::to_string(&login_msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;

        // Estrai l'ID utente se è una LoginResponse
        if let ServerResponse::LoginResponse { user_id, .. } = parsed {
            Ok((user_id, parsed))
        } else {
            Err("Risposta inattesa dal server, non è un LoginResponse.".to_string())
        }
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn signup_via_ws(
    username: String,
    password: String,
) -> Result<(i64, ServerResponse), String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;

    let (mut write, mut read) = ws_stream.split();

    let register_msg = MessageType::RegisterRequest { username, password };
    let json = serde_json::to_string(&register_msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;

        // Estrai l'ID utente se è una LoginResponse
        if let ServerResponse::RegisterResponse { user_id, .. } = parsed {
            Ok((user_id, parsed))
        } else {
            Err("Risposta inattesa dal server, non è un RegisterResponse.".to_string())
        }
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn logout_via_ws() -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;

    let (mut write, mut read) = ws_stream.split();

    let logout_msg = MessageType::LogoutRequest;
    let json = serde_json::to_string(&logout_msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;

        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_all_users_via_ws(user_id: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RequestAllUsers;
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn get_messages_via_ws(request: GetMessagesRequest) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::GetMessages { request };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn send_message_via_ws(
    incomingMessage: IncomingMessage,
) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::Text {
        message: incomingMessage,
    };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_all_user_groups_via_ws() -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RequestUserGroups;
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_all_group_members_via_ws(groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RequestGroupMembers { group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_leave_group_via_ws(groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::LeaveGroup { group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_delete_group_via_ws(groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::DeleteGroup { group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_create_group_via_ws(groupName: String) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::CreateGroup { group_name: groupName };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_invite_user_via_ws(username: String, groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::Invite { username: username, group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_join_group_via_ws(groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::JoinGroup { group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_remove_member_via_ws(groupId: i64, userId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RemoveMember { group_id: groupId, user_id: userId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_all_pending_invites_via_ws() -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RequestPendingInvites;
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}

pub async fn request_reject_invite_via_ws(groupId: i64) -> Result<ServerResponse, String> {
    let url = Url::parse("ws://127.0.0.1:8080").map_err(|e| e.to_string())?;
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = ws_stream.split();

    let msg = MessageType::RejectInvite { group_id: groupId };
    let json = serde_json::to_string(&msg).unwrap();

    write
        .send(Message::Text(json))
        .await
        .map_err(|e| e.to_string())?;

    if let Some(Ok(Message::Text(resp))) = read.next().await {
        let parsed: ServerResponse = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        Ok(parsed)
    } else {
        Err("Nessuna risposta dal server.".to_string())
    }
}
