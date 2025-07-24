import { useEffect, useState } from 'react';
import API from '../API/API.js';
import { Container, Table } from "react-bootstrap";
import { Link } from "react-router";
import styles from '../styles/chatsList.module.css';
import { LogOutButton } from './Auth.jsx';

function ChatsList(props) {
    const [chats, setChats] = useState([]);
    const [view, setView] = useState('user'); // di default 'user'

    useEffect(() => {
        const loadChats = async () => {
            if (!props.userId) return;

            try {
                if (view === 'user') {
                    const response = await API.listAllUsersExcept(props.userId);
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
                } else {
                    // Carica i gruppi associati all'utente loggato
                    const response = await API.listUserGroups();
                    if (response.type === "UserGroups") {
                        // response.groups è un array di gruppi, esempio: [{id, name, ...}, ...]
                        const groups = response.groups.map((g) => ({
                            id: g.id,
                            username: g.name  // usa "username" per mantenere la struttura, anche se è il nome del gruppo
                        }));
                        setChats(groups);
                    } else {
                        console.error("Risposta inattesa:", response);
                        setChats([]);
                    }
                }
            } catch (err) {
                console.error('Errore chiamata API:', err);
                setChats([]);
            }
        };

        loadChats();
    }, [props.userId, view]);

    return (
        <Container className={styles.chatsWrapper}>
            <p className={styles.chatsTitle}>Hello {props.username}</p>
            <LogOutButton handleLogout={props.handleLogout}></LogOutButton>
            <ChatTable chats={chats} />

            {/* Barra selezione User / Group */}
            <div className={styles.switchBar}>
                <div
                    className={`${styles.switchOption} ${view === 'user' ? styles.active : ''}`}
                    onClick={() => setView('user')}
                >
                    User
                </div>
                <div className={styles.verticalDivider}></div>
                <div
                    className={`${styles.switchOption} ${view === 'group' ? styles.active : ''}`}
                    onClick={() => setView('group')}
                >
                    Group
                </div>
            </div>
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
                <Link to={`/chats/${chat.id}`} state={{ username: chat.username }} className={styles.link}>
                    {chat.username}
                </Link>
            </td>
        </tr>
    );
}

export default ChatsList;