import { useEffect, useState } from 'react';
import API from '../API/API.js'
import { Container, Table } from "react-bootstrap";
import { Link } from "react-router";
function Chats({ userId, username }) {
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
        <Container>
            <p>Hi {username}</p>
            <ChatTable chats={chats} />
        </Container>
    );
}

function ChatTable({ chats }) {
    return (
        <Table>
            <thead>
                <tr>
                    <th>Chats</th>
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
            <td><Link>{chat.username}</Link></td>
        </tr>
    );
}

export default Chats;