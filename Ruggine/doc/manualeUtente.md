# Manuale Utente - Ruggine

Questo manuale descrive come installare e utilizzare l'applicazione di messaggistica Ruggine.

## Indice

1. [Prerequisiti](#1-prerequisiti)
2. [Installazione](#2-installazione)
3. [Compilazione](#3-compilazione)
4. [Esecuzione](#4-esecuzione)
5. [Installatori](#5-installatori)
6. [Utilizzo](#6-utilizzo)
7. [Utenti predefiniti](#7-utenti-predefiniti)

## 1. Prerequisiti

Prima di installare Ruggine, assicurati di avere installati:

### 1.1 Rust e Cargo
- **Rust**
- **Cargo** (gestore di pacchetti di Rust)

**Installazione:** https://rustup.rs

### 1.2 Node.js e npm
- **Node.js**
- **npm** (gestore di pacchetti JavaScript)

**Download:** https://nodejs.org/

### 1.3 Tauri CLI
- **Tauri CLI** per la compilazione dell'applicazione desktop

**Installazione:**
```bash
cargo install tauri-cli
```

### 1.4 Dipendenze di sistema

**Nota:** Assicurati di avere installate le dipendenze di sistema per Tauri. Vedi la [documentazione ufficiale](https://tauri.app/v1/guides/getting-started/prerequisites) per i dettagli specifici del tuo sistema operativo.

## 2. Installazione

### 2.1 Clonazione del repository
```bash
git clone https://github.com/PdS2425-C2/G10.git
cd Ruggine
```

### 2.2 Struttura del progetto
```
Ruggine/
├── ruggine-server/          # Server Rust
├── ruggine-client/          # Client Tauri + React
│   ├── frontend/            # Frontend React
│   └── src-tauri/           # Backend Tauri
├── ruggine-models/          # Modelli condivisi
└── doc/                     # Documentazione
```

## 3. Compilazione

### 3.1 Compilazione del server
```bash
cargo build --release --bin ruggine-server
```

**Output:** `target/release/ruggine-server.exe` (Windows) o `ruggine-server` (Linux/macOS)

### 3.2 Compilazione del client
```bash
cargo tauri build
```

**Output:** 
- **Eseguibile singolo:** `target/release/app.exe` (Windows) o `app` (Linux/macOS)
- **Installatori:**
  - **Windows:** 
    - MSI: `target/release/bundle/msi/Ruggine_0.1.0_x64_en-US.msi`
    - NSIS: `target/release/bundle/nsis/Ruggine_0.1.0_x64-setup.exe`
  - **Linux:** `target/release/bundle/appimage/Ruggine_0.1.0_amd64.AppImage`
  - **macOS:** `target/release/bundle/osx/Ruggine.app`

## 4. Esecuzione

### 4.1 Avvio del server
```bash
# Opzione 1: Esecuzione diretta
cargo run --release --bin ruggine-server

# Opzione 2: Esecuzione dell'eseguibile
# Windows
./target/release/ruggine-server.exe

# Linux/macOS
./target/release/ruggine-server
```

**Il server si avvia sulla porta 8080**

### 4.2 Avvio del client

#### **Eseguibile singolo (senza installazione)**
```bash
# Windows
./target/release/app.exe

# Linux/macOS
./target/release/app
```

#### **Installatori**
```bash
# Windows
# MSI Installer
./target/release/bundle/msi/Ruggine_0.1.0_x64_en-US.msi

# NSIS Installer  
./target/release/bundle/nsis/Ruggine_0.1.0_x64-setup.exe

# Linux - AppImage
chmod +x ./target/release/bundle/appimage/Ruggine_0.1.0_amd64.AppImage
./target/release/bundle/appimage/Ruggine_0.1.0_amd64.AppImage

# macOS - App Bundle
open ./target/release/bundle/osx/Ruggine.app
```

## 5. Installatori

### 5.1 Windows

**MSI Installer:** `target/release/bundle/msi/Ruggine_0.1.0_x64_en-US.msi`
- **Tipo:** MSI installer
- **Architettura:** x64

**NSIS Installer:** `target/release/bundle/nsis/Ruggine_0.1.0_x64-setup.exe`
- **Tipo:** NSIS installer
- **Architettura:** x64

### 5.2 Linux
**AppImage:** `target/release/bundle/appimage/Ruggine_0.1.0_amd64.AppImage`
- **Tipo:** AppImage
- **Architettura:** amd64

### 5.3 macOS
**App Bundle:** `target/release/bundle/osx/Ruggine.app`
- **Tipo:** macOS Application Bundle
- **Architettura:** x86_64 (Intel) / aarch64 (Apple Silicon)

## 6. Utilizzo

1. **Avvia il server** (vedi sezione 4.1)
2. **Avvia il client** (vedi sezione 4.2)
3. **Registra un nuovo account** o **effettua il login**

## 7. Utenti predefiniti

Il database contiene già alcuni utenti predefiniti:

| Username | Password |
|----------|----------|
| stefan   | stefan   |
| fabio    | fabio    |
| chiara   | chiara   |
| youssef  | youssef   |

**Nota:** Questi utenti sono disponibili per test e dimostrazioni. Per uso in produzione, si consiglia di creare nuovi account con password sicure.

---

**Per supporto tecnico o segnalazione bug, consulta la documentazione del progetto o contatta il team di sviluppo.**