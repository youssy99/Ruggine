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
                        // Mappa con il campo nome per i gruppi
                        const groups = response.groups.map((g) => ({
                            id: g.id,
                            nome: g.nome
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
             <div className={styles.headerRow}>
                <p className={styles.chatsTitle}>Hello {props.username}</p>
                <LogOutButton handleLogout={props.handleLogout} />
            </div>
            
            
            <ChatTable chats={chats} isGroupView={view === 'group'} />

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

function ChatTable({ chats, isGroupView }) {
    return (
        <Table className={styles.table}>
            <thead>
                <tr>
                    <th>{isGroupView ? "Gruppi" : "Contatti"}</th>
                </tr>
            </thead>
            <tbody>
                {chats.map((chat) => (
                    <ChatRow chat={chat} key={chat.id} isGroupView={isGroupView} />
                ))}
            </tbody>
        </Table>
    );
}

function ChatRow({ chat, isGroupView }) {
    const handleDelete = () => console.log("delete group", chat.id);
    const handleLeave = () => console.log("leave group", chat.id);
    const handlePeople = () => console.log("manage people", chat.id);

    if (isGroupView) {
        return (
            <tr>
                <td className={styles.groupRow}>
                    <span className={styles.groupName}>{chat.nome}</span>
                    <div className={styles.actionButtons}>
                        <button
                            className={`${styles.actionBtn} ${styles.deleteBtn}`}
                            onClick={handleDelete}
                        >
                            <i className="bi bi-trash3"></i>
                        </button>
                        <button
                            className={`${styles.actionBtn} ${styles.leaveBtn}`}
                            onClick={handleLeave}
                        >
                            <i className="bi bi-box-arrow-right"></i>
                        </button>
                        <button
                            className={`${styles.actionBtn} ${styles.peopleBtn}`}
                            onClick={handlePeople}
                        >
                            <i className="bi bi-people"></i>
                        </button>
                    </div>
                </td>
            </tr>
        );
    }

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
