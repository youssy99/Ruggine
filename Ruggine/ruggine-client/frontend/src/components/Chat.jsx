import { useEffect, useState, useRef } from "react";
import { useLocation } from "react-router";
import { Link } from "react-router";
import { useParams } from "react-router";
import { useMatch } from "react-router";
import API from "../API/API.js";
import styles from "../styles/chat.module.css";


// riconosce un messaggio push del server “verosimile”
function coerceIncomingMessage(evt) {
    const m = evt?.message;
    if (!m || !m.content) return null;
    // usa group_id se presente, altrimenti recipient_id
    const targetGroupId = m.group_id ?? m.recipient_id ?? null;
    return {
        message_id: m.message_id,
        sender_id: m.sender_id,
        sender_name: m.sender_name,
        content: m.content,
        recipient_id: m.recipient_id,
        group_id: m.group_id ?? null,
        target_group_id: targetGroupId,
        timestamp: m.timestamp,
    };
}

function sameChannel(msg, { isGroup, chatId, currentUserId }) {
    const id = Number(chatId);
    if (isGroup) {
        // per i gruppi confronta con il “target” (group_id o recipient_id)
        return Number(msg.target_group_id) === id;
    }
    return (
        (Number(msg.sender_id) === id && Number(msg.recipient_id) === Number(currentUserId)) ||
        (Number(msg.sender_id) === Number(currentUserId) && Number(msg.recipient_id) === id)
    );
}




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
    }, [isGroup, chatId]);

    useEffect(() => {
        // ascolta diversi possibili tipi di evento; logga se ne appare uno nuovo
        const handlers = [];
        const off = API.on("NewMessage", (evt) => {
            const coerced = coerceIncomingMessage(evt);
            if (!coerced) return;
            if (!sameChannel(coerced, { isGroup, chatId, currentUserId: props.userId })) return;
            setMessages((prev) => {
                const isMine = Number(coerced.sender_id) === Number(props.userId);
                if (isMine) {
                    const idx = prev.findIndex(m =>
                        String(m.message_id).startsWith("tmp-") &&
                        Number(m.sender_id) === Number(props.userId) &&
                        m.content === coerced.content &&
                        // stessa conversazione già garantita da sameChannel
                        Math.abs(new Date(m.timestamp) - new Date(coerced.timestamp)) < 5000
                    );
                    if (idx !== -1) {
                        const copy = [...prev];
                        copy[idx] = coerced; // rimpiazza il tmp con l'ID reale
                        return copy;
                    }
                }
                // dedup semplice su message_id
                if (prev.some(m => String(m.message_id) === String(coerced.message_id))) return prev;
                return [...prev, coerced];
            });
        });
        handlers.push(off);

        // debug: vedi tipi in arrivo mentre sviluppi
        const offUnknown = API.on("Error", (e) => console.warn("WS Error:", e));
        handlers.push(offUnknown);

        return () => handlers.forEach(off => off());
    }, [isGroup, chatId]);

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
            const tempId = `tmp-${Date.now()}`;
            const newMessage = {
                ...incomingMessage,
                sender_id: props.userId,
                sender_name: "Tu",
                message_id: tempId,
            };

            setMessages((prev) => [...prev, newMessage]);
            await API.sendMessage(incomingMessage);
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
