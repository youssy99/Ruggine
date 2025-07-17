use serde::{Serialize, Deserialize};

pub mod message_models;
pub use message_models::{PersistentMessage, IncomingMessage, OutgoingMessage, GetMessagesRequest};

/// Tipi di messaggi che possono essere scambiati tra client e server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageType {
    Register { username: String },
    Login { id: i64, username: String },
    /// Messaggio di testo: il client invia IncomingMessage, il server lo trasforma in PersistentMessage
    Text { message: IncomingMessage },
    Invite { user: String, group: String },
    /// Richiesta di recupero messaggi
    GetMessages { request: GetMessagesRequest },
    // Aggiungi altri tipi secondo necessità
}

/// Tipi di risposte del server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerResponse {
    /// Nuovo messaggio ricevuto (inoltro)
    NewMessage { message: OutgoingMessage },
    /// Storico messaggi richiesto
    MessageHistory { messages: Vec<OutgoingMessage> },
}

