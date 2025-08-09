// WebSocketManager.js
class WebSocketManager {
  constructor() {
    this.url = "ws://127.0.0.1:8080";
    this.socket = null;
    this.isConnecting = false;

    this.listenersByType = new Map(); // Map<type, Set<fn>>
    this.pending = new Set();         // Set<{expect, resolve, reject, timeoutId}>
    this.heartbeat = null;

    this.backoff = 500;
    this.maxBackoff = 8000;
  }

  on(type, handler) {
    if (!this.listenersByType.has(type)) this.listenersByType.set(type, new Set());
    this.listenersByType.get(type).add(handler);
    return () => this.listenersByType.get(type)?.delete(handler);
  }

  async connect() {
    if (this.socket && this.socket.readyState === WebSocket.OPEN) return;
    if (this.isConnecting) return;
    this.isConnecting = true;

    await new Promise((resolve) => {
      const ws = new WebSocket(this.url);
      this.socket = ws;

      ws.onopen = () => {
        this.isConnecting = false;
        this.backoff = 500;
        this.startHeartbeat();
        resolve();
      };

      ws.onmessage = (ev) => this._handleMessage(ev.data);
      ws.onerror = (e) => console.error("WS error:", e);
      ws.onclose = () => {
        this.stopHeartbeat();
        // rigetta tutte le RPC pendenti
        for (const p of this.pending) {
          clearTimeout(p.timeoutId);
          p.reject(new Error("WebSocket closed"));
        }
        this.pending.clear();
        this._reconnect();
      };
    });
  }

  _reconnect() {
    if (this.isConnecting) return;
    const wait = this.backoff;
    this.backoff = Math.min(this.backoff * 2, this.maxBackoff);
    setTimeout(() => this.connect().catch(() => {}), wait);
  }

  startHeartbeat() {
    this.stopHeartbeat();
    this.heartbeat = setInterval(() => {
      if (this.socket?.readyState === WebSocket.OPEN) {
        this.socket.send(JSON.stringify({ type: "Ping" })); // lato server viene ignorato, va bene
      }
    }, 25000);
  }
  stopHeartbeat() {
    if (this.heartbeat) clearInterval(this.heartbeat);
    this.heartbeat = null;
  }

  async ensureOpen() {
    if (!this.socket || this.socket.readyState !== WebSocket.OPEN) {
      await this.connect();
    }
  }

  async send(obj) {
    await this.ensureOpen();
    this.socket.send(JSON.stringify(obj));
  }

  // RPC senza correlationId: risolve quando arriva un messaggio che soddisfa `expect(msg)`
  request(obj, { expect, timeoutMs = 10000 } = {}) {
    if (typeof expect !== "function") {
      throw new Error("request requires an expect(msg) predicate");
    }
    return new Promise(async (resolve, reject) => {
      await this.ensureOpen();
      const timeoutId = setTimeout(() => {
        for (const p of this.pending) {
          if (p.resolve === resolve) this.pending.delete(p);
        }
        reject(new Error(`WS request timeout for type=${obj?.type || "?"}`));
      }, timeoutMs);

      const pendingEntry = { expect, resolve, reject, timeoutId };
      this.pending.add(pendingEntry);

      try {
        this.socket.send(JSON.stringify(obj));
      } catch (e) {
        clearTimeout(timeoutId);
        this.pending.delete(pendingEntry);
        reject(e);
      }
    });
  }

  _handleMessage(raw) {
    let data;
    try { data = JSON.parse(raw); } catch { return; }
    const { type } = data || {};

    // 1) prova a soddisfare eventuali RPC in attesa
    let matched = false;
    for (const p of Array.from(this.pending)) {
      if (p.expect(data)) {
        matched = true;
        clearTimeout(p.timeoutId);
        this.pending.delete(p);
        p.resolve(data);
        // non break: in teoria un messaggio potrebbe soddisfare più matcher,
        // ma in pratica diamo per scontato 1:1; se vuoi, metti break;
        break;
      }
    }

    // 2) sempre dispatch agli ascoltatori per tipo (anche se ha risolto una RPC)
    if (type && this.listenersByType.has(type)) {
      for (const fn of this.listenersByType.get(type)) {
        try { fn(data); } catch (e) { console.error(e); }
      }
    }
  }

  close() {
    this.stopHeartbeat();
    this.socket?.close();
    this.socket = null;
    this.isConnecting = false;
  }
}

const ws = new WebSocketManager();
export default ws;
