import wsManager from "./WebSocketManager";

const API = {
  connect: async () => {
    await wsManager.connect();
  },

  login: async (username, password) => {
    const response = await wsManager.login(username, password);
    if (response.type === "LoginResponse") {
      return {
        userId: response.user_id,
        username: response.username,
      };
    } else {
      throw new Error(response.error || "Errore login");
    }
  },

  signup: async (username, password) => {
    console.log("ASADASD");
    const response = await wsManager.signup(username, password);
    if (response.type === "RegisterResponse") {
      return {
        userId: response.user_id,
        username: response.username,
      };
    } else {
      throw new Error(response.error || "Errore Registrazione");
    }
  },

  logout: async () => {
    const response = await wsManager.logout();
    return response;
  },

  listAllUsersExcept: async (userId) => {
    const response = await wsManager.listAllUsersExcept(userId);
    return response;
  },

  listUserGroups: async () => {
    const response = await wsManager.listUserGroups();
    return response;
  },

  getMessages: async (request) => {
    const response = await wsManager.getMessages(request);
    return response;
  },

  sendMessage: async (incomingMessage) => {
    const response = await wsManager.sendMsg(incomingMessage);
    return response;
  },

  listAllUserGroups: async () => {
    const response = await wsManager.listAllUserGroups();
    return response;
  },

  listAllGroupMembers: async (groupId) => {
    const response = await wsManager.listAllGroupMembers(groupId);
    return response;
  },

  leaveGroup: async (groupId) => {
    const response = await wsManager.leaveGroup(groupId);
    return response;
  },

  deleteGroup: async (groupId) => {
    const response = await wsManager.deleteGroup(groupId);
    return response;
  },

  createGroup: async(groupName) => {
    const response = await wsManager.createGroup(groupName);
    return response;
  },

  inviteUser: async(username, groupId) => {
    const response = await wsManager.inviteUser(username, groupId);
    return response;
  },

  joinGroup: async(groupId) => {
    const response = await wsManager.joinGroup(groupId);
    return response;
  },

  removeMember: async(groupId, userId) => {
    const response = await wsManager.removeMember(groupId, userId);
    return response;
  },

  listAllPendingInvites: async() => {
    const response = await wsManager.listAllPendingInvites();
    return response;
  },

  rejectInvite: async(groupId) => {
    const response = await wsManager.rejectInvite(groupId);
    return response;
  },

  disconnect: () => {
    wsManager.close();
  },
};

export default API;
