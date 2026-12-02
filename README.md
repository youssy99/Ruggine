# Ruggine

**Ruggine** is a cross-platform, real-time client/server messaging application built with **Rust**, **WebSockets**, **SQLite**, **Tauri**, and **React**. It supports 1-to-1 private chats and multi-user group chats with an invite-only membership model, real-time notifications, and low resource overhead.

---

## Features

- **Secure Authentication**: User registration and login with password hashing via **Argon2**.
- **Real-Time Messaging**: Persistent WebSocket connections (`tokio-tungstenite`) for instant delivery in both private 1-to-1 conversations and group chats.
- **Invite-Only Group Management**:
  - Create groups with unique names and invite users upon creation.
  - Real-time group invitations with accept/decline actions.
  - Group owner privileges to remove members or delete the group, with live UI updates for connected users.
  - Automatic ownership transfer to a random remaining member when the owner leaves (or automatic group deletion if the owner was the last member).
- **Cross-Platform Desktop Client**: Native desktop application packaged with **Tauri 2** and **React 19 + Bootstrap 5** for **Windows**, **Linux**, and **macOS**.
- **Lightweight & Monitored Backend**: Asynchronous Rust server powered by **Tokio** and **SQLx (SQLite)**, with built-in CPU usage logging (`cpu_usage_log.txt`) every 2 minutes via `sysinfo`.

---

## Screenshots

| Home | Login & Sign Up |
| :---: | :---: |
| ![Home](Ruggine/doc/immagini/home.png) | ![Login](Ruggine/doc/immagini/login.png) |

| Private Chats | Group Chats |
| :---: | :---: |
| ![Private Chats](Ruggine/doc/immagini/dentroChatUtente.png) | ![Group Chats](Ruggine/doc/immagini/dentroChatGruppo.png) |

| Group Creation | Invitations |
| :---: | :---: |
| ![Group Creation](Ruggine/doc/immagini/creazionegruppo.png) | ![Invitations](Ruggine/doc/immagini/inviti.png) |

---

## Architecture & Project Structure

Ruggine follows a modular client-server architecture organized as a Cargo workspace inside `Ruggine/`:

```text
Ruggine/
├── Cargo.toml                  # Cargo workspace configuration
├── ruggine-server/             # Rust WebSocket & SQLite backend
│   ├── src/
│   │   ├── main.rs             # Server entry point (127.0.0.1:8080) & CPU monitor
│   │   ├── server.rs           # WebSocket connection handling & routing
│   │   ├── auth.rs             # Registration & Argon2 authentication
│   │   ├── messages.rs         # Private & group message handling
│   │   ├── groups.rs           # Group creation, invites, & ownership logic
│   │   ├── database.rs         # SQLite queries via SQLx
│   │   └── monitoring.rs       # Periodic CPU usage logger
│   └── ruggine.db              # SQLite database
├── ruggine-models/             # Shared serialization models (Serde)
├── ruggine-client/             # Desktop client
│   ├── src-tauri/              # Tauri 2 Rust shell
│   └── frontend/               # React 19 + Bootstrap 5 UI
└── doc/                        # Italian user & developer manuals, slides, and screenshots
```

---

## Tech Stack

- **Backend**: Rust, Tokio, `tokio-tungstenite`, SQLx (SQLite), Argon2, Serde, `sysinfo`
- **Desktop Shell**: Tauri 2
- **Frontend**: React 19, React Router 7, Bootstrap 5, React Bootstrap, Bootstrap Icons

---

## Getting Started

### Prerequisites

- **Rust & Cargo**: [rustup.rs](https://rustup.rs)
- **Node.js & npm**: [nodejs.org](https://nodejs.org/)
- **Tauri CLI**:
  ```bash
  cargo install tauri-cli
  ```
- **System Dependencies**: Follow the [Tauri prerequisites guide](https://tauri.app/start/prerequisites/) for your OS.

### 1. Clone the Repository

```bash
git clone https://github.com/youssy99/Ruggine.git
cd Ruggine/Ruggine
```

### 2. Build & Run the Server

The server listens on `127.0.0.1:8080` and connects to `ruggine-server/ruggine.db`.

```bash
# Build in release mode
cargo build --release --bin ruggine-server

# Run the server
cargo run --release --bin ruggine-server
```

### 3. Build & Run the Desktop Client

First, install the frontend dependencies:

```bash
cd ruggine-client/frontend
npm install
```

Then run in development mode or build the production desktop bundle from `ruggine-client/src-tauri` (or the workspace):

```bash
# Development mode
cargo tauri dev

# Production build & installers (.msi/.exe on Windows, .AppImage on Linux, .app on macOS)
cargo tauri build
```

---

## Default Test Accounts

The included SQLite database comes pre-populated with demo accounts for testing:

| Username | Password |
| :--- | :--- |
| `stefan` | `stefan` |
| `fabio` | `fabio` |
| `chiara` | `chiara` |
| `youssef` | `youssef` |

> **Note**: These accounts are intended for testing and demos only. Create new accounts with strong passwords for any real deployment.

---

## Authors

- **Stefan Golic**
- **Fabio Marchese**
- **Chiara Peretti**
- **Youssef Yadini**
