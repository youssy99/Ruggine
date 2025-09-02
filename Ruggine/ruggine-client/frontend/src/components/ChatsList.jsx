import { useEffect, useState } from 'react';
import API from '../API/API.js';
import { Container, Table } from "react-bootstrap";
import { Link } from "react-router";
import styles from '../styles/chatsList.module.css';
import { LogOutButton } from './Auth.jsx';

function ChatsList(props) {
    const [chats, setChats] = useState([]);
    const [view, setView] = useState('user'); // di default 'user'
    const [users, setUsers] = useState([]);

    const [boxCreateGroupVisible, setBoxCreateGroupVisible] = useState(false);
    const [groupName, setGroupName] = useState("");
    const [usersToBeInvited, setUsersToBeInvited] = useState([]);

    const [feedbackMessage, setFeedbackMessage] = useState("");
    const [feedbackType, setFeedbackType] = useState("success"); // o "error"

    const [boxPendingInvitesVisible, setBoxPendingInvitesVisible] = useState(false);
    const [pendingInvites, setPendingInvites] = useState([]);

    const [boxGroupMemberVisible, setBoxGroupMemberVisible] = useState(false);
    const [groupMembers, setGroupMembers] = useState([]);
    const [isOwner, setIsOwner] = useState(false);
    const [currentGroupId, setCurrentGroupId] = useState(null);


    const refreshGroups = async () => {
        if (view !== 'group' || !props.userId) return;
        try {
            const response = await API.listUserGroups();
            if (response.type === "UserGroups") {
                const groups = response.groups.map(g => ({
                    id: Number(g.group_id),
                    username: g.group_name,
                    owner_id: Number(g.owner_id),
                }));
                setChats(groups);
            }
        } catch (e) {
            console.error('Errore refresh groups:', e);
        }
    };


    const handleCreateGroup = async () => {
        if (!groupName.trim()) {
            setFeedbackType("error");
            setFeedbackMessage("Group name cannot be empty.");
            return;
        }

        if (usersToBeInvited.length === 0) {
            setFeedbackType("error");
            setFeedbackMessage("Please select at least one user.");
            return;
        }

        try {
            const responseCreateGroup = await API.createGroup(groupName);

            for (const userId of usersToBeInvited) {
                const user = users.find(u => u.id === userId);
                if (user) {
                    await API.inviteUser(user.username, responseCreateGroup.group_id);
                }
            }

            setGroupName('');
            setUsersToBeInvited([]);
            setBoxCreateGroupVisible(false);

            if (view === 'group') {
                const response = await API.listUserGroups();
                if (response.type === "UserGroups") {
                    const groups = response.groups.map((g) => ({
                        id: g.group_id,
                        username: g.group_name, // uso username (anche se fuorviante) perchè cosi non faccio un controllo in piu durante il mapping
                        owner_id: g.owner_id,
                    }));
                    setChats(groups);
                }
            }

            setFeedbackType("success");
            setFeedbackMessage("Group created successfully!");
        } catch (err) {
            console.error("Failed to create group or invite users:", err);
            setFeedbackType("error");
            setFeedbackMessage("Something went wrong.");
        }

        // Hide after 3 seconds
        setTimeout(() => setFeedbackMessage(""), 3000);
    };

    const loadPendingInvites = async () => {
        try {
            const response = await API.listAllPendingInvites();
            if (response.type === "PendingInvites") {
                setPendingInvites(response.invites); // [{group_id, group_name}, ...]
            } else {
                console.error("Risposta inattesa:", response);
                setPendingInvites([]);
            }
        } catch (err) {
            console.error("Errore nel caricamento inviti:", err);
            setPendingInvites([]);
        }
    };

    const loadGroupMembers = async (group) => {
        const response = await API.listAllGroupMembers(group.id);
        setCurrentGroupId(group.id);
        if (parseInt(group.owner_id) === parseInt(props.userId)) { setIsOwner(true); }
        else { setIsOwner(false); }
        setGroupMembers(response.members);
    }

    const handleLeaveGroup = async (groupId) => {
        try {
            const response = await API.leaveGroup(groupId);

            // Rimuove il gruppo lasciato dalla lista delle chat
            setChats(prev => prev.filter(group => Number(group.id) !== Number(groupId)));
        } catch (error) {
            console.error("Cannot leave the group", error);
        }
    };

    const handleDeleteGroup = async (groupId) => {
        try {
            const response = await API.deleteGroup(groupId);
            setChats(prev => prev.filter(group => Number(group.id) !== Number(groupId)));
        } catch (error) {
            console.error("Cannot delete the group", error);
        }
    };

    useEffect(() => {
        // SOLO per caricare la lista utenti quando cambia l'utente loggato
        const loadUsers = async () => {
            if (!props.userId) return;
            const response = await API.listAllUsersExcept(props.userId);
            if (response.type === "AllUsers") {
                const users = response.users.map(([id, username]) => ({ id, username }));
                setUsers(users);
            } else {
                setUsers([]);
            }
        };
        loadUsers();
    }, [props.userId]);


    useEffect(() => {
        const offs = [];

        // Arriva un invito
        offs.push(API.on("InviteReceived", (evt) => {
            setPendingInvites((prev) => {
                const exists = prev.some(i => Number(i.group_id) === Number(evt.group_id));
                return exists ? prev : [{ group_id: evt.group_id, group_name: evt.group_name }, ...prev];
            });
        }));

        // Invito revocato o gruppo eliminato -> togli l'invito "zombie"
        offs.push(API.on("GroupDeleted", (evt) => {
            setChats(prev => prev.filter(g => Number(g.id) !== Number(evt.group_id)));
            setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(evt.group_id)));
            setBoxGroupMemberVisible(false);
        }));

        // Sei stato rimosso da un gruppo
        offs.push(API.on("UserRemovedFromGroup", async (evt) => {
            // se il server specifica chi è stato rimosso
            if (evt.user_id != null) {
                if (Number(evt.user_id) !== Number(props.userId)) return; // non sei tu → non toccare la lista
                setChats(prev => prev.filter(g => Number(g.id) !== Number(evt.group_id)));
                setBoxGroupMemberVisible(false);
                return;
            }
            // fallback: controlla se sei ancora membro
            try {
                const r = await API.listUserGroups();
                const stillMember = r?.type === "UserGroups" &&
                    r.groups?.some(g => Number(g.group_id) === Number(evt.group_id));
                if (!stillMember) {
                    setChats(prev => prev.filter(g => Number(g.id) !== Number(evt.group_id)));
                    setBoxGroupMemberVisible(false);
                }
            } catch { /* ignora */ }
        }));

        // Hai accettato (o sei stato aggiunto) -> aggiungi il gruppo alla lista
        offs.push(API.on("UserAddedToGroup", (evt) => {
            // evt: { group_id, group_name, owner_id? }
            setChats(prev => {
                const exists = prev.some(g => Number(g.id) === Number(evt.group_id));
                if (exists) return prev;
                return [...prev, {
                    id: evt.group_id,
                    username: evt.group_name,
                    owner_id: evt.owner_id
                }];
            });
            // rimuovi anche l’invito corrispondente
            setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(evt.group_id)));
        }));

        // (se il server emette un evento esplicito quando rifiuti)
        offs.push(API.on("InviteRejected", (evt) => {
            setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(evt.group_id)));
        }));

        return () => offs.forEach(off => off());
    }, [props.userId]); // ← niente 'chats'


    useEffect(() => {
        const loadChats = async () => {
            if (!props.userId) return;

            try {
                if (view === 'user') {
                    setChats(users);
                } else {
                    await refreshGroups();
                }
            } catch (err) {
                console.error('Errore chiamata API:', err);
                setChats([]);
            }
        };

        loadChats();
    }, [props.userId, view, users]);

    return (
        <Container className={styles.chatsWrapper}>
            <div className={styles.headerRow}>
                <p className={styles.chatsTitle}>Hello {props.username}</p>
                <LogOutButton handleLogout={props.handleLogout} />
            </div>


            <ChatTable
                loadGroupMembers={loadGroupMembers}
                userId={props.userId} chats={chats}
                view={view}
                setBoxGroupMemberVisible={setBoxGroupMemberVisible}
                handleLeaveGroup={handleLeaveGroup}
                handleDeleteGroup={handleDeleteGroup}
            />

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
            {view === 'group' && <div className={styles.floatingIcons}>
                <i className="bi bi-bell-fill" onClick={() => { loadPendingInvites(); setBoxPendingInvitesVisible(true) }}></i>
                <i className="bi bi-plus-circle-fill" onClick={() => setBoxCreateGroupVisible(true)}></i>
            </div>}
            {boxCreateGroupVisible && (
                <BoxCreateGroup
                    onClose={() => setBoxCreateGroupVisible(false)}
                    users={users}
                    groupName={groupName}
                    setGroupName={setGroupName}
                    usersToBeInvited={usersToBeInvited}
                    setUsersToBeInvited={setUsersToBeInvited}
                    handleCreateGroup={handleCreateGroup}
                    feedbackMessage={feedbackMessage}
                    feedbackType={feedbackType}
                />
            )}

            {boxPendingInvitesVisible && (
                <BoxPendingInvites
                    view={view}
                    setChats={setChats}
                    onClose={() => setBoxPendingInvitesVisible(false)}
                    pendingInvites={pendingInvites}
                    setPendingInvites={setPendingInvites}
                    feedbackMessage={feedbackMessage}
                    feedbackType={feedbackType}
                />
            )}

            {boxGroupMemberVisible && (
                <BoxGroupMembers
                    userId={props.userId}
                    onClose={() => setBoxGroupMemberVisible(false)}
                    groupMembers={groupMembers}
                    setGroupMembers={setGroupMembers}
                    isOwner={isOwner}
                    currentGroupId={currentGroupId}
                />
            )}

        </Container>
    );
}

function ChatTable({ userId, chats, view, loadGroupMembers, setBoxGroupMemberVisible, handleLeaveGroup, handleDeleteGroup }) {
    return (
        <Table className={styles.table}>
            <thead>
                <tr>
                    <th>{view === 'user' ? 'Contacts' : 'Groups'}</th>
                    {view === 'group' && <th>Actions</th>}
                </tr>
            </thead>
            <tbody>
                {chats.map((chat) => (
                    <ChatRow
                        userId={userId}
                        chat={chat}
                        view={view}
                        loadGroupMembers={loadGroupMembers}
                        setBoxGroupMemberVisible={setBoxGroupMemberVisible}
                        handleLeaveGroup={handleLeaveGroup}
                        handleDeleteGroup={handleDeleteGroup}
                        key={chat.id} />
                ))}
            </tbody>
        </Table>
    );
}


function ChatRow({ userId, chat, view, loadGroupMembers, setBoxGroupMemberVisible, handleLeaveGroup, handleDeleteGroup }) {
    const basePath = view === "user" ? "/chats" : "/groups";

    return (
        <tr>
            <td>
                <Link
                    to={`${basePath}/${chat.id}`}
                    state={{ username: chat.username }}
                    className={styles.link}
                >
                    {chat.username}
                </Link>
            </td>
            {view === 'group' && (
                <td className={styles.actionCell}>
                    <i className={`bi bi-people ${styles.iconAction}`} title="View info" onClick={() => { loadGroupMembers(chat); setBoxGroupMemberVisible(true) }}></i>
                    <i className={`bi bi-box-arrow-right ${styles.iconAction}`} title="Leave group" onClick={() => handleLeaveGroup(Number(chat.id))}></i>
                    {parseInt(userId) === parseInt(chat.owner_id) && <i className={`bi bi-trash3-fill ${styles.iconAction}`} title="Delete group" onClick={() => handleDeleteGroup(chat.id)}></i>}
                </td>
            )}
        </tr>
    );
}

function BoxCreateGroup({
    onClose,
    users,
    groupName,
    setGroupName,
    usersToBeInvited,
    setUsersToBeInvited,
    handleCreateGroup,
    feedbackMessage,
    feedbackType
}) {
    const toggleUserSelection = (userId) => {
        setUsersToBeInvited(prev =>
            prev.includes(userId)
                ? prev.filter(id => id !== userId)
                : [...prev, userId]
        );
    };

    return (
        <div className={styles.modalOverlay}>
            <div className={styles.modalContent}>
                <h2>Create Group</h2>

                {feedbackMessage && (
                    <div className={`${styles.feedback} ${styles[feedbackType]}`}>
                        {feedbackMessage}
                    </div>
                )}

                <input
                    type="text"
                    placeholder="Group name..."
                    className={styles.input}
                    value={groupName}
                    onChange={(e) => setGroupName(e.target.value)}
                />

                <div className={styles.checkboxList}>
                    {users.map((u) => (
                        <label key={u.id} className={styles.checkboxItem}>
                            <input
                                type="checkbox"
                                value={u.id}
                                checked={usersToBeInvited.includes(u.id)}
                                onChange={() => toggleUserSelection(u.id)}
                            />
                            {u.username}
                        </label>
                    ))}
                </div>

                <div className={styles.modalActions}>
                    <button className={styles.modalBtn} onClick={onClose}>Cancel</button>
                    <button className={styles.modalBtnPrimary} onClick={handleCreateGroup}>Create</button>
                </div>
            </div>
        </div>
    );
}

function BoxPendingInvites({
    view,
    setChats,
    pendingInvites,
    setPendingInvites,
    feedbackMessage,
    feedbackType,
    onClose
}) {
    const handleAccept = async (groupId) => {
        try {
            await API.joinGroup(groupId);

            // Rimuovi l’invito dalla lista locale
            setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(groupId)));

            // Aggiornamento ottimistico della lista gruppi se stai guardando "group"
            if (view === 'group') {
                const inv = pendingInvites.find(i => Number(i.group_id) === Number(groupId));
                if (inv) {
                    setChats(prev => {
                        const exists = prev.some(g => Number(g.id) === Number(groupId));
                        return exists ? prev : [...prev, { id: groupId, username: inv.group_name }];
                    });
                }
            }

            onClose();
        } catch (err) {
            console.error("Errore nell'accettare l'invito:", err);
            // se è un gruppo inesistente o invito non valido, rimuovi l’invito “zombie”
            const msg = String(err?.message || "");
            if (msg.includes("not exist") || msg.includes("invalid") || msg.includes("deleted")) {
                setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(groupId)));
            }
            onClose();
        }
    };


    const handleReject = async (groupId) => {
        try {
            await API.rejectInvite(groupId);
            setPendingInvites(prev => prev.filter(i => i.group_id !== groupId));
            onClose();
        } catch (err) {
            console.error("Errore nel rifiutare l'invito:", err);
            const msg = String(err?.message || "");
            if (msg.includes("not exist") || msg.includes("invalid") || msg.includes("deleted")) {
                setPendingInvites(prev => prev.filter(i => Number(i.group_id) !== Number(groupId)));
            }
            onClose();
        }
    };

    return (
        <div className={styles.modalOverlay}>
            <div className={styles.modalContent}>
                <h2>Pending Invites</h2>

                {feedbackMessage && (
                    <div className={`${styles.feedback} ${styles[feedbackType]}`}>
                        {feedbackMessage}
                    </div>
                )}

                {pendingInvites.length === 0 ? (
                    <p>No pending invites.</p>
                ) : (
                    pendingInvites.map((invite) => (
                        <div key={invite.group_id} className={styles.inviteItem}>
                            <span>{invite.group_name}</span>
                            <div className={styles.inviteActions}>
                                <button
                                    className={styles.acceptBtn}
                                    onClick={() => handleAccept(invite.group_id)}
                                >
                                    Accept
                                </button>
                                <button
                                    className={styles.rejectBtn}
                                    onClick={() => handleReject(invite.group_id)}
                                >
                                    Reject
                                </button>
                            </div>
                        </div>
                    ))
                )}
                <div className={styles.modalActions}>
                    <button className={styles.modalBtn} onClick={onClose}>Close</button>
                </div>
            </div>
        </div>
    );
}

function BoxGroupMembers({ userId, onClose, groupMembers, setGroupMembers, isOwner, currentGroupId }) {

    const kickUser = async (id_to_be_kicked) => {
        try {
            const response = await API.removeMember(currentGroupId, id_to_be_kicked);
            setGroupMembers(prev => prev.filter(([id]) => id !== id_to_be_kicked));
            onClose();
        } catch (error) {
            console.error("Impossible to remove the user");
        }
    }

    return (
        <div className={styles.modalOverlay}>
            <div className={styles.modalContent}>
                <h2>Group Members</h2>
                <table className={styles.membersTable}>
                    <thead>
                        <tr>
                            <th>Username</th>
                            {isOwner && <th>Action</th>}
                        </tr>
                    </thead>
                    <tbody>
                        {groupMembers.map(([id, username]) => (
                            <tr key={id}>
                                <td>{username}</td>
                                {isOwner && id !== userId && (
                                    <td>
                                        <i
                                            className={`bi bi-person-dash ${styles.iconAction}`}
                                            title="Remove user"
                                            onClick={() => kickUser(id)}
                                        ></i>
                                    </td>
                                )}
                            </tr>
                        ))}
                    </tbody>
                </table>

                <div className={styles.modalActions}>
                    <button className={styles.modalBtn} onClick={onClose}>Close</button>
                </div>
            </div>
        </div>
    );
}




export default ChatsList;