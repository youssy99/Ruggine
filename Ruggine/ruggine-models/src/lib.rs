use serde::{Deserialize, Serialize};

pub mod message_models;
pub use message_models::{
    GetMessagesRequest, IncomingMessage, OutgoingMessage, PersistentMessage,
};

/// Tipi di messaggi che possono essere scambiati tra client e server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageType {
    RegisterRequest { username: String, password: String },
    LoginRequest { username: String, password: String },
    Text { message: IncomingMessage },
    CreateGroup { group_name: String },

    Invite { username: String, group_id: i64 },
    JoinGroup { group_id: i64 },

    GetMessages { request: GetMessagesRequest },
    RequestGroupMembers { group_id: i64 },
    RemoveMember { group_id: i64, user_id: i64 },
    DeleteGroup { group_id: i64 },
    LeaveGroup { group_id: i64 },
    RequestUserGroups,
    RequestPendingInvites,
    RejectInvite { group_id: i64 },
    RequestAllUsers,
    LogoutRequest,
    // Aggiungi altri tipi secondo necessità
}

/// Tipi di risposte del server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerResponse {
    RegisterResponse {
        user_id: i64,
        username: String,
    },
    LoginResponse {
        user_id: i64,
        username: String,
    },
    NewMessage {
        message: OutgoingMessage,
    }, //real time agli utenti connessi
    Error {
        code: u16,
        error: String,
    },
    /// Storico messaggi richiesto
    MessageHistory { messages: Vec<OutgoingMessage> },
    GroupCreated { group_id: i64 },
    InviteSent { invited_user_id: i64, invited_username: String, group_name: String }, //a chi ha invitato
    InviteReceived { owner_id: i64, owner_username: String, group_id: i64, group_name: String }, //a chi è stato invitato real time se connesso
    GroupMembers { group_id: i64, members: Vec<(i64, String)> },
    /// Notifica che l'utente si è aggiunto al gruppo solo all'utente stesso
    UserAddedToGroup { group_id: i64, group_name: String, message: String },
    /// Notifica che l'utente è stato rimosso dal gruppo (a chi lo ha eliminato e real time all'utente eliminato)
    UserRemovedFromGroup {
        group_id: i64,
        group_name: String,
        message: String,
    },
    /// Notifica che il gruppo è stato cancellato a chi ha cancellato e real time agli utenti connessi
    GroupDeleted {
        group_id: i64,
        group_name: String,
        message: String,
    },
    /// Notifica che l'utente ha abbandonato il gruppo solo a utente stesso
    GroupLeft { group_id: i64, group_name: String, message: String },
    UserGroups { groups: Vec<UserGroupInfo> },
    PendingInvites { invites: Vec<InviteInfo> },
    InviteRejected { group_id: i64, group_name: String, message: String },
    AllUsers { users: Vec<(i64, String)> }, //tranne l'utente stesso
    LogoutResponse { message: String },
    /// Notifica che il proprietario del gruppo è cambiato ai membri connessi
    GroupOwnerChanged {
        group_info: UserGroupInfo,
        message: String,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserGroupInfo {
    pub group_id: i64,
    pub group_name: String,
    pub owner_id: i64,
    pub owner_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InviteInfo {
    pub owner_id: i64,
    pub owner_username: String,
    pub group_id: i64,
    pub group_name: String,
}
