class WebSocketManager {
    constructor() {
        this.socket = null;
        this.pendingResolvers = [];
    }

    connect() {
        return new Promise((resolve, reject) => {
            this.socket = new WebSocket("ws://127.0.0.1:8080");

            this.socket.onopen = () => {
                console.log("✅ WebSocket connesso");
                resolve();
            };

            this.socket.onerror = (err) => {
                console.error("Errore WebSocket:", err);
                reject(err);
            };

            this.socket.onmessage = (event) => {
                const data = JSON.parse(event.data);
                const resolver = this.pendingResolvers.shift();
                if (resolver) resolver(data);
            };
        });
    }

    async sendMessage(message) {
        if (!this.socket || this.socket.readyState !== WebSocket.OPEN) {
            await this.connect(); // connetti automaticamente se non connesso
        }

        return new Promise((resolve, reject) => {
            this.pendingResolvers.push(resolve);
            this.socket.send(JSON.stringify(message));
        });
    }


    async login(username, password) {
        const message = {
            type: "LoginRequest",
            username,
            password,
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async signup(username, password){
        const message = {
            type: "RegisterRequest",
            username,
            password
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async logout(){
        const message = {
            type: "LogoutRequest",
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async listAllUsersExcept(userId) {
        const message = {
            type: "RequestAllUsers",
            user_id: userId,
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async listUserGroups() {
        const message = {
            type: "RequestUserGroups",
        };
        const response = await this.sendMessage(message);
    return response;
}


    async getMessages(request) {
        const message = {
            type: "GetMessages",
            request
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async sendMsg(incomingMessage){
        const message = {
            type: "Text",
            message: incomingMessage,
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async listAllUserGroups(){
        const message = {
            type: "RequestUserGroups",
        };
        const response = await this.sendMessage(message);
        return response;
    }

    async listAllGroupMembers(groupId){
        const message = {
            type: "RequestGroupMembers",
            group_id: groupId,
        };
        const response = await this.sendMessage(message);
        return response;
    }

    close() {
        if (this.socket) {
            this.socket.close();
            this.socket = null;
        }
    }
}

const wsManager = new WebSocketManager();
export default wsManager;
