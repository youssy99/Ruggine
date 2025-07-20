use serde::{Serialize, Deserialize};

pub mod message_models;
pub use message_models::{PersistentMessage, IncomingMessage, OutgoingMessage, GetMessagesRequest};

/// Tipi di messaggi che possono essere scambiati tra client e server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageType {
    RegisterRequest { username: String, password: String },
    LoginRequest { id: i64, username: String, password: String },
    Text { message: IncomingMessage },
    CreateGroup { group_name: String},
    /// Messaggio di testo: il client invia IncomingMessage, il server lo trasforma in PersistentMessage
    Invite { user_id: i64, group_id: i64 },
    JoinGroup {group_name: String},
    /// Richiesta di recupero messaggi
    GetMessages { request: GetMessagesRequest },
    RequestUserGroups { username: String },
    RequestGroupMembers { group_name: String},
    RemoveMember { group_name: String, user_name: String},
    DeleteGroup { group_name: String},
    LeaveGroup { group_name: String, username: String },
    // Aggiungi altri tipi secondo necessità
}

/// Tipi di risposte del server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerResponse {
    /// Nuovo messaggio ricevuto (inoltro)
    RegisterResponse { sender_name: String, content: String, user_id: i64 },
    LoginResponse { sender_name: String, content: String, user_id: i64 },
    NewMessage { message: OutgoingMessage },
    Error { code: u16, error: String },
    /// Storico messaggi richiesto
    MessageHistory { messages: Vec<OutgoingMessage> },
    GroupCreated { group_id: i64 },
    InviteSent { invited_user_id: i64, group_name: String },
    InviteReceived { owner_id: i64, group_name: String },
    GroupMembers { group_id: i64, members: Vec<(i64, String)> },
    UserGroups { groups: Vec<String> },
}

