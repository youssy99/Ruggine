mod client;
use ruggine_models::{ChatMessage, MessageType};

#[tokio::main]
async fn main() {
    env_logger::init(); // Per i log
    client::start_client().await;
}
