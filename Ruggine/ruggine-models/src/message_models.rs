use serde::{Serialize, Deserialize};


//per client e server
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IncomingMessage {
    pub group_id: Option<i64>,
    pub recipient_id: Option<i64>,
    pub content: String,
    pub timestamp: String, // ISO 8601
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OutgoingMessage {
    pub message_id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub content: String,
    pub recipient_id: i64,
    pub timestamp: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GetMessagesRequest {
    pub group_id: Option<i64>,     // se gruppo
    pub recipient_id: Option<i64>, // se utente diretto
    pub limit: Option<i64>,        //ultimi tot
    pub before: Option<String>,    // ISO 8601
    pub before_id: Option<i64>,    // id messaggio per disambiguare timestamp uguali
} 

//solo per server
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PersistentMessage {
    pub sender_id: i64,
    pub group_id: Option<i64>,
    pub recipient_id: Option<i64>,
    pub content: String,
    pub timestamp: String, // ISO 8601
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "chat_type")]
pub enum ChatEntry {
    Group {
        group_id: i64,
        group_name: String,
    },
    Direct {
        user_id: i64,
        username: String,
    },
}
