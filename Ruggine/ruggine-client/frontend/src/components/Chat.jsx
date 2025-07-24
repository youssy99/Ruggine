import { useEffect, useState } from "react";
import { Link } from "react-router";
import { useParams } from "react-router";
import API from "../API/API.js";

function Chat(props) {
  const { recipientId } = useParams();
  const [messages, setMessages] = useState([]);

  useEffect(() => {
    const loadMessages = async () => {
      const response = await API.getMessages({
        group_id: null,
        recipient_id: parseInt(recipientId),
        before: null,
        before_id: null,
        limit: 50,
      });
      if (response.type === "MessageHistory") {
        // Ordina i messaggi per timestamp crescente
        const sortedMessages = response.messages.sort(
          (a, b) => new Date(a.timestamp) - new Date(b.timestamp)
        );
        setMessages(sortedMessages);
      }
    };
    loadMessages();
  }, [recipientId]);

  const formatTimestamp = (ts) => {
    const d = new Date(ts);
    const pad = (n) => String(n).padStart(2, "0");
    return `${pad(d.getDate())}-${pad(d.getMonth() + 1)}-${d.getFullYear()}, ${pad(
      d.getHours()
    )}:${pad(d.getMinutes())}`;
  };

  return (
    <div
      style={{
        backgroundColor: "#0D1B1E",
        color: "#fff",
        minHeight: "100vh",
        padding: "10px",
        paddingBottom: "70px", // spazio sotto per non far coprire messaggi dalla barra
        boxSizing: "border-box",
      }}
    >
      {/* Intestazione */}
      <div>
        <Link to="/chats">
          <i
            className="bi bi-arrow-left-circle"
            style={{ color: "#A6E3A1", fontSize: "1.5rem" }}
          ></i>
        </Link>
        <h2 style={{ color: "#A6E3A1", marginTop: "10px" }}>
          Chat con utente {recipientId}
        </h2>

        {/* Lista messaggi */}
        <div>
          {messages.map((msg) => {
            const isMine = parseInt(msg.sender_id) === parseInt(props.userId);
            return (
              <div
                key={msg.message_id}
                style={{
                  textAlign: isMine ? "right" : "left",
                  margin: "10px 0",
                }}
              >
                <div
                  style={{
                    display: "inline-block",
                    backgroundColor: isMine ? "#1B4D3E" : "#2C6E49",
                    padding: "10px",
                    borderRadius: "10px",
                    maxWidth: "60%",
                    textAlign: "left",
                    color: "#fff",
                  }}
                >
                  <strong>{isMine ? "Tu" : msg.sender_name}:</strong> {msg.content}
                  <br />
                  <em style={{ fontSize: "0.75em", color: "#A6E3A1" }}>
                    {formatTimestamp(msg.timestamp)}
                  </em>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Barra invio messaggi leggermente più in su e larghezza 5/8 */}
      <div
        style={{
          position: "fixed",
          bottom: "10px", // un po’ più in alto dal fondo
          left: "50%", // centro orizzontale
          transform: "translateX(-50%)", // per centrare davvero
          width: "62.5%", // 5/8 della larghezza
          backgroundColor: "#EDEDED",
          borderRadius: "10px",
          padding: "8px 12px",
          display: "flex",
          alignItems: "center",
          gap: "8px",
          boxShadow: "0 -2px 5px rgba(0,0,0,0.1)",
          zIndex: 1000,
        }}
      >
        <input
          type="text"
          placeholder="Scrivi un messaggio..."
          style={{
            flex: 1,
            backgroundColor: "transparent",
            color: "#111",
            border: "none",
            outline: "none",
            fontSize: "1rem",
          }}
        />
        <i
          className="bi bi-send"
          style={{
            cursor: "pointer",
            color: "#2C6E49",
            fontSize: "1.2rem",
          }}
        />
      </div>
    </div>
  );
}

export default Chat;
