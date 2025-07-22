import { useEffect, useState } from 'react';
import API from '../API/API.js'
import { Container, Table } from "react-bootstrap";
import { Link } from "react-router";
function Chats({ userId, username }) {
    const [chats, setChats] = useState([]);

    useEffect(() => {
        const loadChats = async () => {
            console.log(userId);
            if (!userId) return;

            try {
                const response = await API.listAllChats(userId);
                console.log('Chats response:', response);

                if (response.type === 'Error') {
                    console.error('Errore:', response.error);
                    setChats([]);
                } else if (response.type === 'ListChats' && Array.isArray(response.chats)) {
                    setChats(response.chats);
                } else {
                    console.warn('Risposta inattesa:', response);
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
            <td>{chat.username}</td>
        </tr>
    );
}

export default Chats;