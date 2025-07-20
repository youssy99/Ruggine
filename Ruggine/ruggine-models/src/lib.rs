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
    Invite { username: String, group_id: i64 },
    JoinGroup { group_id: i64 },
    /// Richiesta di recupero messaggi
    GetMessages { request: GetMessagesRequest },
    RequestGroupMembers {
        group_id: i64,
    },
    RemoveMember {
        group_id: i64,
        user_name: String,
    },
    DeleteGroup {
        group_id: i64,
    },
    LeaveGroup {
        group_id: i64,
    },
    RequestUserGroups { username: String },
    // Aggiungi altri tipi secondo necessità
}

/// Tipi di risposte del server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerResponse {
    RegisterResponse { sender_name: String, content: String, user_id: i64 },
    LoginResponse { sender_name: String, content: String, user_id: i64 },
    /// Nuovo messaggio ricevuto (inoltro)
    RegisterResponse { sender_name: String, content: String, user_id: i64 },
    LoginResponse { sender_name: String, content: String, user_id: i64 },
    NewMessage { message: OutgoingMessage },
    Error { code: u16, error: String },
    /// Storico messaggi richiesto
    MessageHistory { messages: Vec<OutgoingMessage> },
    GroupCreated { group_id: i64 },
    InviteSent { invited_user_id: i64, group_name: String },
    InviteReceived { owner_id: i64, owner_username: String, group_name: String },
    GroupMembers { group_id: i64, members: Vec<(i64, String)> },
    /// Notifica che l'utente è stato aggiunto al gruppo
    UserAddedToGroup { group_id: i64, group_name: String, message: String },
    /// Notifica che l'utente è stato rimosso dal gruppo (a chi lo ha eliminato e real time all'utente eliminato)
    UserRemovedFromGroup { group_id: i64, group_name: String, message: String },
    /// Notifica che il gruppo è stato cancellato (a tutti i membri del gruppo)
    GroupDeleted { group_id: i64, group_name: String, message: String },
    /// Notifica che l'utente ha abbandonato il gruppo solo a utente stesso
    GroupLeft { group_id: i64, group_name: String, message: String },
    UserGroups { groups: Vec<String> },
}

