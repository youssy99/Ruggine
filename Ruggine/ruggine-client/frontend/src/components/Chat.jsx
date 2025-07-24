import { useEffect, useState, useRef } from "react";
import { useLocation } from "react-router";
import { Link } from "react-router";
import { useParams } from "react-router";
import { useMatch } from "react-router";
import API from "../API/API.js";
import styles from "../styles/chat.module.css";

function Chat(props) {
    const location = useLocation();
    const [messages, setMessages] = useState([]);
    const [text, setText] = useState("");
    const messagesEndRef = useRef(null);  // 1. ref per lo scroll
    const recipientUsername = location.state?.username || "Sconosciuto";

    const isGroup = useMatch("/groups/:groupId") !== null;
    const isUser = useMatch("/chats/:recipientId") !== null;
    const { groupId, recipientId } = useParams();
    const chatId = isGroup ? groupId : recipientId;

    useEffect(() => {
        const loadMessages = async () => {
            const response = await API.getMessages({
                group_id: isGroup ? parseInt(chatId) : null,
                recipient_id: isGroup ? null : parseInt(chatId),
                before: null,
                before_id: null,
                limit: 50,
            });
            if (response.type === "MessageHistory") {
                const sortedMessages = response.messages.sort(
                    (a, b) => new Date(a.timestamp) - new Date(b.timestamp)
                );
                setMessages(sortedMessages);
            }
        };
        loadMessages();
    }, [location.key]);   // ogni apertura della stessa route ritriggera

    // 2. Effettua lo scroll verso il basso ogni volta che cambia messages
    useEffect(() => {
        if (messagesEndRef.current) {
            messagesEndRef.current.scrollIntoView({ behavior: "smooth" });
        }
    }, [messages]);

    const formatTimestamp = (ts) => {
        const d = new Date(ts);
        const pad = (n) => String(n).padStart(2, "0");
        return `${pad(d.getDate())}-${pad(d.getMonth() + 1)}-${d.getFullYear()}, ${pad(
            d.getHours()
        )}:${pad(d.getMinutes())}`;
    };

    const handleChangeText = (e) => setText(e.target.value);

    const handleSubmit = async () => {
        if (text.trim() === "") return;

        const incomingMessage = {
            group_id: isGroup ? parseInt(chatId) : null,
            recipient_id: isGroup ? null : parseInt(chatId),
            content: text,
            timestamp: new Date().toISOString(),
        };

        try {
            await API.sendMessage(incomingMessage);

            const newMessage = {
                ...incomingMessage,
                sender_id: props.userId,
                sender_name: "Tu",
                message_id: Date.now(),
            };

            setMessages((prev) => [...prev, newMessage]);
            setText("");
        } catch (err) {
            console.error("Errore invio messaggio:", err);
        }
    };

    return (
        <div className={styles.container}>
            {/* HEADER FISSO */}
            <div className={styles.header}>
                <Link to={isGroup ? "/groups" : "/chats"}>
                    <i className={`bi bi-arrow-left-circle ${styles.backIcon}`}></i>
                </Link>
                <h2 className={styles.headerTitle}>{recipientUsername}</h2>
            </div>

            {/* LISTA MESSAGGI */}
            <ul className={styles.messageList}>
                {messages.map((msg) => {
                    const isMine = parseInt(msg.sender_id) === parseInt(props.userId);
                    return (
                        <li
                            key={msg.message_id}
                            className={`${styles.messageItem} ${isMine ? styles.messageMine : styles.messageOther
                                }`}
                        >
                            <strong>{isMine ? "Tu" : msg.sender_name}:</strong> {msg.content}
                            <span className={styles.timestamp}>
                                {formatTimestamp(msg.timestamp)}
                            </span>
                        </li>
                    );
                })}
                <div ref={messagesEndRef} />
            </ul>

            {/* INPUT BAR */}
            <div className={styles.inputBar}>
                <input
                    type="text"
                    id="inputMsg"
                    value={text}
                    onChange={handleChangeText}
                    onKeyDown={(e) => e.key === "Enter" && handleSubmit()}
                    placeholder="Scrivi un messaggio..."
                    className={styles.inputField}
                />
                <i className={`bi bi-send ${styles.sendIcon}`} onClick={handleSubmit}></i>
            </div>
        </div>
    );
}

export default Chat;
