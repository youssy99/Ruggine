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

  listAllUsersExcept: async (userId) => {
    const response = await wsManager.listAllUsersExcept(userId);
    console.log(response);
    return response;
  },

  getMessages: async (request) => {
    const response = await wsManager.getMessages(request);
    return response;
  },

  disconnect: () => {
    wsManager.close();
  },
};

export default API;
