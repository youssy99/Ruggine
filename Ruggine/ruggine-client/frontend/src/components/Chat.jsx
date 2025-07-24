import { useEffect, useState } from "react";
import { Link } from "react-router";
import { useParams } from "react-router";
import API from "../API/API.js";

function Chat(props) {

    const { recipientId } = useParams();
    const [messages, setMessages] = useState([]);
    const [text, setText] = useState("");

    useEffect(() => {
        const loadMessages = async () => {
            console.log(props.userId);
            console.log(recipientId);
            const response = await API.getMessages({
                group_id: null,
                recipient_id: parseInt(recipientId),        // ID dell'altro utente
                before: null,
                before_id: null,
                limit: 50
            });
            if (response.type === "MessageHistory") {
                const messages = response.messages;
                setMessages(messages);
            }
        }
        loadMessages();
    }, [recipientId]);

    const handleChangeText = (e) => {
        setText(e.target.value);
    }

    const handleSubmit = async () => {
        if (text.trim() === "") return;

        const incomingMessage = {
            recipient_id: parseInt(recipientId),
            group_id: null,
            content: text,
            timestamp: new Date().toISOString(),
        };

        try {
            const response = await API.sendMessage(incomingMessage);
            // Aggiungi il messaggio subito nella UI
            const newMessage = {
                ...incomingMessage,
                sender_id: props.userId,
                sender_name: "Tu",
                message_id: Date.now(), // generato client-side come ID temporaneo
            };

            setMessages((prev) => [...prev, newMessage]);
            setText(""); // pulisci il campo input
            //console.log("Messaggio inviato con successo:", response);
            setText("");
        } catch (err) {
            console.error("Errore invio messaggio:", err);
        }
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
            <div>
                <Link to="/chats"><i class="bi bi-arrow-left-circle"></i></Link>
                <h2>Chat con utente {recipientId}</h2>
                <ul>
                    {messages.map((msg) => {
                        const isMine = parseInt(msg.sender_id) === parseInt(props.userId); // confronto corretto
                        return (
                            <li
                                key={msg.message_id}
                                style={{ textAlign: isMine ? "right" : "left" }}
                            >
                                <strong>{isMine ? "Tu" : msg.sender_name}:</strong> {msg.content}
                                <br />
                                <em>{msg.timestamp}</em>
                            </li>
                        );
                    })}
                </ul>
            </div>
            <div>
                <input type="text" id="inputMsg" onChange={handleChangeText} onKeyDown={(e) => {    // onKeyDown serve per far si che quando si preme il tasto "Enter" il messaggio viene inviato
                    if (e.key === "Enter") {
                        handleSubmit();
                    }
                }}
                    value={text}></input><i class="bi bi-send" onClick={handleSubmit}></i>
            </div>
        </div>
    );
}

export default Chat;
