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

  listAllChats: async (userId) => {
    const response = await wsManager.listAllChats(userId);
    return response;
  },

  disconnect: () => {
    wsManager.close();
  },
};

export default API;
