import { useEffect, useState, useRef } from "react";
import { useLocation } from "react-router";
import { Link } from "react-router";
import { useParams } from "react-router";
import { useMatch } from "react-router";
import API from "../API/API.js";
import styles from "../styles/chat.module.css";


// riconosce un messaggio push del server “verosimile”
function coerceIncomingMessage(evt) {
    const m = evt?.message ?? evt; // <- supporta sia {type, message:{...}} sia payload piatto
    if (!m || m.content == null) return null;

    return {
        message_id: m.message_id ?? m.id ?? `srv-${Date.now()}`,
        sender_id: m.sender_id,
        sender_name: m.sender_name ?? "Sconosciuto",
        content: m.content,
        recipient_id: m.recipient_id,     // nei gruppi = groupId, nei DM = userId destinatario
        group_id: m.group_id ?? null, // potrebbe mancare nei gruppi: ok
        // per i gruppi, se group_id non esiste, usa recipient_id come “target gruppo”
        target_group_id: m.group_id ?? m.recipient_id ?? null,
        timestamp: m.timestamp ?? new Date().toISOString(),
    };
}


function sameChannel(msg, { isGroup, chatId, currentUserId }) {
    const id = Number(chatId);

    if (isGroup) {
        const gid = Number(msg.group_id ?? msg.recipient_id); // <- QUI la chiave
        return gid === id;
    }

    // DM invariato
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

    const [isKicked, setIsKicked] = useState(false);
    const [kickReason, setKickReason] = useState(""); // es. "Sei stato rimosso dal gruppo" / "Il gruppo è stato eliminato"


    const isGroup = useMatch("/groups/:groupId") !== null;
    const isUser = useMatch("/chats/:recipientId") !== null;
    const { groupId, recipientId } = useParams();
    const chatId = isGroup ? groupId : recipientId;

    useEffect(() => {
        const loadMessages = async () => {
            try {
                const response = await API.getMessages({
                    group_id: isGroup ? parseInt(chatId) : null,
                    recipient_id: isGroup ? null : parseInt(chatId),
                    before: null,
                    before_id: null,
                    limit: 50,
                });
                if (response.type === "MessageHistory") {
                    const sorted = response.messages.sort((a, b) => new Date(a.timestamp) - new Date(b.timestamp));
                    setMessages(sorted);
                }
            } catch (err) {
                const msg = String(err?.message || "").toLowerCase();
                if (isGroup && (msg.includes("not a member") || msg.includes("forbidden") || msg.includes("deleted"))) {
                    setIsKicked(true);
                    setKickReason(msg.includes("deleted") ? "Questo gruppo è stato eliminato." : "Non fai più parte del gruppo.");
                } else {
                    console.error("Errore getMessages:", err);
                }
            }
        };
        loadMessages();
    }, [isGroup, chatId]);


    useEffect(() => {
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
                        Math.abs(new Date(m.timestamp) - new Date(coerced.timestamp)) < 5000
                    );
                    if (idx !== -1) {
                        const copy = [...prev];
                        copy[idx] = coerced;
                        return copy;
                    }
                }
                if (prev.some(m => String(m.message_id) === String(coerced.message_id))) return prev;
                return [...prev, coerced];
            });
        });

        const offErr = API.on("Error", (e) => console.warn("WS Error:", e));

        return () => {
            off();
            offErr();
        };
    }, [isGroup, chatId, props.userId]);

    useEffect(() => {
        const offRemoved = API.on("UserRemovedFromGroup", async (evt) => {
            if (!isGroup) return;
            if (Number(evt.group_id) !== Number(chatId)) return;

            // se c'è user_id e NON sei tu -> ignora
            if (evt.user_id != null && Number(evt.user_id) !== Number(props.userId)) return;

            // fallback robusto: verifica se sei ancora membro
            try {
                const r = await API.listUserGroups();
                const stillMember = r?.type === "UserGroups" &&
                    r.groups?.some(g => Number(g.group_id) === Number(chatId));
                if (!stillMember) {
                    setIsKicked(true);
                    setKickReason("Sei stato rimosso dal gruppo.");
                }
            } catch {
                setIsKicked(true);
                setKickReason("Non fai più parte del gruppo.");
            }
        });

        const offDeleted = API.on("GroupDeleted", (evt) => {
            if (isGroup && Number(evt.group_id) === Number(chatId)) {
                setIsKicked(true);
                setKickReason("Questo gruppo è stato eliminato.");
            }
        });

        return () => { offRemoved(); offDeleted(); };
    }, [isGroup, chatId, props.userId]);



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

        // guardia locale
        if (isGroup && isKicked) {
            // opzionale: feedback visivo (toast) oltre all’overlay
            return;
        }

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
            const msg = String(err?.message || "").toLowerCase();
            // se il server dice che non sei membro o il gruppo non esiste più, segna kicked e mostra motivo
            if (isGroup && (msg.includes("not a member") || msg.includes("forbidden") || msg.includes("deleted"))) {
                setIsKicked(true);
                setKickReason(msg.includes("deleted") ? "Questo gruppo è stato eliminato." : "Non fai più parte del gruppo.");
            }
        }
    };


    return (
        <div className={`${styles.container} ${styles.containerRelative}`}>
            {/* HEADER FISSO */}
            <div className={styles.header}>
                <Link to={isGroup ? "/groups" : "/chats"}>
                    <i className={`bi bi-arrow-left-circle ${styles.backIcon}`}></i>
                </Link>
                <h2 className={styles.headerTitle}>{recipientUsername}</h2>
            </div>

            {/* OVERLAY quando rimosso */}
            {isGroup && isKicked && (
                <div className={styles.overlay}>
                    <div className={styles.overlayCard}>
                        <p className={styles.overlayTitle}>You have been kicked</p>
                        <div style={{ marginTop: 8 }}>
                            <Link to="/groups" className={styles.backLink}>
                                Go back
                            </Link>
                        </div>
                    </div>
                </div>
            )}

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
                    disabled={isGroup && isKicked}
                />
                <i className={`bi bi-send ${styles.sendIcon}`}
                    onClick={!isKicked ? handleSubmit : undefined} // <- non cliccabile se kicked
                    aria-disabled={isGroup && isKicked}></i>
            </div>
        </div>
    );
}

export default Chat;
