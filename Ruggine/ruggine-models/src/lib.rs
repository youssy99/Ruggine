use serde::{Serialize, Deserialize};

/// Tipi di messaggi che possono essere scambiati tra client e server
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageType {
    Register { username: String, password: String },
    Login { username: String, password: String },
    Text { to: String, text: String },
    CreateGroup { group_name: String },
    Invite { user: String, group: String },
    JoinGroup {group_name: String},
    // Aggiungi altri tipi secondo necessità
}

/// Struttura base di un messaggio di chat
#[derive(Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    pub from: String,
    pub content: MessageType,
}

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        let result = add(2, 2);
        assert_eq!(result, 4);
    }
}
