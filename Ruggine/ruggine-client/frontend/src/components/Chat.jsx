import { useEffect, useState } from "react";
import { Link } from "react-router";
import { Button } from "react-bootstrap";
import { useParams } from "react-router";
import API from "../API/API.js";

function Chat(props) {

    const { recipientId } = useParams();
    const [messages, setMessages] = useState([]);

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
                console.log(messages);
            }
        }
        loadMessages();
    }, [recipientId]);


    return (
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
                <input type="text"></input><i class="bi bi-send"></i>
            </div>
        </div>
    );
}

export default Chat;