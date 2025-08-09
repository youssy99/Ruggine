// API.js (versione che NON apre nuove WS)
import ws from "./WebSocketManager";

const API = {
  connect: () => ws.connect(),

  login: async (username, password) => {
    const resp = await ws.request(
      { type: "LoginRequest", username, password },
      { expect: (m) => m?.type === "LoginResponse" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error || "Errore login");
    return { userId: resp.user_id, username: resp.username };
  },

  signup: async (username, password) => {
    const resp = await ws.request(
      { type: "RegisterRequest", username, password },
      { expect: (m) => m?.type === "RegisterResponse" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error || "Errore registrazione");
    return { userId: resp.user_id, username: resp.username };
  },

  logout: async () => {
    const resp = await ws.request(
      { type: "LogoutRequest" },
      { expect: (m) => m?.type === "LogoutResponse" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error || "Errore logout");
    return resp;
  },

  listAllUsersExcept: async (userId) => {
    const resp = await ws.request(
      { type: "RequestAllUsers", user_id: userId }, // il server ignora user_id, ma lo lasciamo
      { expect: (m) => m?.type === "AllUsers" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  listUserGroups: async () => {
    const resp = await ws.request(
      { type: "RequestUserGroups" },
      { expect: (m) => m?.type === "UserGroups" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  getMessages: async (request) => {
    const resp = await ws.request(
      { type: "GetMessages", request },
      { expect: (m) => m?.type === "MessageHistory" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  // Invio messaggio: il tuo server non risponde obbligatoriamente al mittente.
  // Quindi: niente await della risposta; fai UI ottimistica e, se il server fa echo, lo riceverai via push.
  sendMessage: async (incomingMessage) => {
    await ws.send({ type: "Text", message: incomingMessage });
    return { ok: true };
  },

  listAllGroupMembers: async (groupId) => {
    const resp = await ws.request(
      { type: "RequestGroupMembers", group_id: groupId },
      { expect: (m) => m?.type === "GroupMembers" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  leaveGroup: async (groupId) => {
    const resp = await ws.request(
      { type: "LeaveGroup", group_id: groupId },
      { expect: (m) => m?.type === "LeftGroup" || m?.type === "Error" } // metti il vostro tipo reale
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  deleteGroup: async (groupId) => {
    const resp = await ws.request(
      { type: "DeleteGroup", group_id: groupId },
      { expect: (m) => m?.type === "GroupDeleted" || m?.type === "Error" } // tipo reale del vostro ServerResponse
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  createGroup: async (groupName) => {
    const resp = await ws.request(
      { type: "CreateGroup", group_name: groupName },
      { expect: (m) => m?.type === "GroupCreated" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  inviteUser: async (username, groupId) => {
    const resp = await ws.request(
      { type: "Invite", username, group_id: groupId },
      { expect: (m) => m?.type === "InviteSent" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  joinGroup: async (groupId) => {
    const resp = await ws.request(
      { type: "JoinGroup", group_id: groupId },
      { expect: (m) => m?.type === "UserAddedToGroup" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  removeMember: async (groupId, userId) => {
    const resp = await ws.request(
      { type: "RemoveMember", group_id: groupId, user_id: userId },
      { expect: (m) => m?.type === "UserRemovedFromGroup" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  listAllPendingInvites: async () => {
    const resp = await ws.request(
      { type: "RequestPendingInvites" },
      { expect: (m) => m?.type === "PendingInvites" || m?.type === "Error" }
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  rejectInvite: async (groupId) => {
    const resp = await ws.request(
      { type: "RejectInvite", group_id: groupId },
      { expect: (m) => m?.type === "InviteRejected" || m?.type === "Error" } // tipo reale
    );
    if (resp.type === "Error") throw new Error(resp.error);
    return resp;
  },

  // ascolto push (messaggi, inviti, ecc.)
  on: (type, handler) => ws.on(type, handler),

  disconnect: () => ws.close(),
};

export default API;
