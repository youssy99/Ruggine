import { useEffect, useState } from 'react';
import API from '../API/API.js'
import { Container, Table } from "react-bootstrap";
import { Link } from "react-router";
import styles from '../styles/chatsList.module.css';

function ChatsList({ userId, username }) {
    const [chats, setChats] = useState([]);

    useEffect(() => {
        const loadChats = async () => {
            if (!userId) return;

            try {
                const response = await API.listAllUsersExcept(userId);
                if (response.type === "AllUsers") {
                    const users = response.users.map(([id, username]) => ({
                        id,
                        username
                    }));
                    setChats(users);
                } else {
                    console.error("Risposta inattesa:", response);
                    setChats([]);
                }
            } catch (err) {
                console.error('Errore chiamata API:', err);
                setChats([]);
            }
        };

        loadChats();
    }, [userId]);

    return (
        <Container className={styles.chatsWrapper}>
            <p className={styles.chatsTitle}>Hi {username}</p>
            <ChatTable chats={chats} />
        </Container>
    );
}

function ChatTable({ chats }) {
    return (
        <Table className={styles.table}>
            <thead>
                <tr>
                    <th>Contatti</th>
                </tr>
            </thead>
            <tbody>
                {chats.map((chat) => (
                    <ChatRow chat={chat} key={chat.id} />
                ))}
            </tbody>
        </Table>
    );
}

function ChatRow({ chat }) {
    return (
        <tr>
            <td>
                <Link to={`/chats/${chat.id}`} className={styles.link}>
                    {chat.username}
                </Link>
            </td>
        </tr>
    );
}

export default ChatsList;