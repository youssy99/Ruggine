# Ruggine

Questo documento descrive il progetto di sviluppo dell'applicazione Ruggine.

**Progetto a cura di:**
- Stefan Golic (s343850)
- Fabio Marchese (s349514)
- Chiara Peretti (s349635)
- Youssef Yadini (s340861)

Settembre 2025

## Indice

1. [Introduzione](#1-introduzione)
2. [Funzionamento del progetto](#2-funzionamento-del-progetto)
3. [Architettura e implementazione software](#3-architettura-e-implementazione-software)
   - 3.1 [Architettura generale](#31-architettura-generale)
   - 3.2 [Server Rust](#32-server-rust)
   - 3.3 [Database SQLite](#33-database-sqlite)
   - 3.4 [Client](#34-client)
   - 3.5 [Protocollo di comunicazione](#35-protocollo-di-comunicazione)
   - 3.6 [Gestione errori](#36-gestione-errori)
   - 3.7 [Dipendenze](#37-dipendenze)
4. [Ottimizzazioni](#4-ottimizzazioni)
   - 4.1 [Ottimizzazioni Rust e compilazione](#41-ottimizzazioni-rust-e-compilazione)
   - 4.2 [Ottimizzazioni frontend e bundle](#42-ottimizzazioni-frontend-e-bundle)
   - 4.3 [Ottimizzazioni database e I/O](#43-ottimizzazioni-database-e-io)
   - 4.4 [Ottimizzazioni architetturali](#44-ottimizzazioni-architetturali)
   - 4.5 [Monitoraggio prestazioni](#45-monitoraggio-prestazioni)
   - 4.6 [Dimensioni applicazione](#46-dimensioni-applicazione)
5. [Conclusioni](#5-conclusioni)

## 1. Introduzione

Ruggine è un'applicazione di messaggistica sviluppata in **Rust** che implementa un sistema di chat testuale client/server con funzionalità avanzate di gestione gruppi.
L'applicazione Ruggine è stata progettata per soddisfare i requisiti specifici del progetto di programmazione in Rust, realizzando un sistema di chat di scambio di messaggi testuali con la possibilità di creare gruppi di utenti per la condivisione di messaggi. L'ammissione alla chat è effettuata al primo avvio del programma, inviando al server una richiesta di iscrizione, mentre l'ingresso in un gruppo avviene solo su invito.<br>
L'applicazione implementa un sistema di messaggistica real-time attraverso connessioni WebSocket persistenti, con comunicazione sia in chat private 1-to-1 che in gruppi multi-utente. Il sistema include gestione dei gruppi con inviti real-time, cambio automatico di proprietario, notifiche real-time per rimozioni di membri e cancellazione di gruppi, autenticazione sicura con Argon2 e un'interfaccia utente moderna sviluppata con React e Bootstrap.<br>
Il programma è stato sviluppato per girare sulle 3 piattaforme (Windows, Linux, macOS), con particolare attenzione alle prestazioni del sistema in termini di consumo di tempo di CPU e dimensione dell'applicativo. L'applicazione genera un file di log, riportando ogni 2 minuti i dettagli sul tempo di CPU utilizzato da parte del server.

## 2. Funzionamento

L'applicazione Ruggine offre un'interfaccia utente intuitiva e moderna per la gestione della comunicazione testuale, suddivisa in diverse sezioni che permettono agli utenti di navigare facilmente tra le diverse funzionalità disponibili.

### Home

Avviata l'applicazione, gli utenti accedono alla schermata principale che permette di effettuare il login o la registrazione. 
Non è possibile accedere alle funzionalità dell'applicazione senza essere autenticati.

<img src="immagini/home.png" alt="Schermata Home" width="350" height="200" />

### Autenticazione

L'accesso all'applicazione avviene attraverso un sistema di autenticazione sicuro che richiede la registrazione iniziale o il login per utenti esistenti.

<div style="display: flex; gap: 20px; margin: 20px 0;">
  <div style="flex: 1;">
    <img src="immagini/login.png" alt="Schermata di Login" width="300" height="200" />
    <p><strong>Login:</strong> Gli utenti esistenti possono accedere inserendo username e password. Il sistema valida le credenziali e in caso di esito positivo viene effettuato l'accesso, altrimenti viene mostrato il relativo errore.</p>
  </div>
  <div style="flex: 1;">
    <img src="immagini/signup.png" alt="Schermata di Registrazione" width="300" height="200" />
    <p><strong>Registrazione:</strong> I nuovi utenti possono creare un account inserendo username e password. In caso di esito positivo si viene registrati e viene effettuato l'accesso, altrimenti viene mostrato il relativo errore.</p>
  </div>
</div>

### Gestione chat private

Gli utenti possono comunicare individualmente con altri utenti registrati attraverso un sistema di chat private.

<img src="immagini/chatUtenti.png" alt="Lista Chat Utenti" width="350" height="200" />

<p><strong>Chat Private:</strong> La sezione dedicata alle chat private mostra la lista degli utenti disponibili per la comunicazione diretta. Gli utenti possono selezionare un contatto per iniziare o continuare una conversazione privata. Il tasto per il logout è presente in alto a destra.</p>

### Gestione gruppi

Il sistema di gruppi permette la creazione e gestione di chat multi-utente con funzionalità avanzate di amministrazione.

<img src="immagini/chatGruppi.png" alt="Lista Gruppi" width="350" height="200" />

<p><strong>Gestione Gruppi:</strong> La schermata dei gruppi mostra tutti i gruppi di cui l'utente fa parte, con indicazione del proprietario e opzioni per la gestione (lista utenti con possibilità di rimozione di un utente se si è proprietari, abbandono gruppo, cancellazione gruppo se si è proprietari). Le operazioni di rimozione utente o cancellazione gruppo avvengono in real-time per i membri connessi, causando la scomparsa automatica del gruppo dalla lista per i membri interessati (l'utente rimosso o tutti i membri del gruppo in caso di cancellazione del gruppo). Quando il proprietario abbandona un gruppo, viene scelto casualmente un nuovo proprietario tra i membri rimanenti e tutti i membri vengono notificati in real-time con ricaricamento automatico della schermata. Se il proprietario abbandona ed era l'ultimo membro, il gruppo viene automaticamente cancellato.</p>

<img src="immagini/creazionegruppo.png" alt="Creazione Gruppo" width="350" height="200" />

<p><strong>Creazione Gruppo:</strong> Gli utenti possono creare nuovi gruppi inserendo un nome univoco. Una volta creato, il gruppo appare immediatamente nella lista e l'utente diventa automaticamente il proprietario con i privilegi di amministrazione (eliminazione gruppo e rimozione membri). E' possibile invitare membri solo in fase di creazione.</p>

### Sistema di inviti

Il sistema di inviti permette di accettare o rifiutare inviti ai gruppi attraverso un meccanismo di invito controllato.

<img src="immagini/inviti.png" alt="Gestione Inviti" width="350" height="200" />

<p><strong>Gestione Inviti:</strong> La schermata degli inviti mostra tutti gli inviti ricevuti dall'utente. Ogni invito viene inviato in real-time agli utenti connessi e, se si trovano sulla schermata degli inviti, l'invito appare automaticamente. Gli utenti possono accettare o rifiutare gli inviti con un semplice click.</p>

### Chat e messaggistica

Le schermate di chat offrono un'esperienza di messaggistica completa con funzionalità real-time.

<div style="display: flex; gap: 20px; margin: 20px 0;">
  <div style="flex: 1;">
    <img src="immagini/dentroChatUtente.png" alt="Chat Privata" width="300" height="200" />
    <p><strong>Chat Privata:</strong> L'interfaccia di chat privata permette la comunicazione diretta tra due utenti. Ogni nuovo messaggio viene ricevuto e visualizzato in real-time all'utente destinatario, garantendo una comunicazione immediata.</p>
  </div>
  <div style="flex: 1;">
    <img src="immagini/dentroChatGruppo.png" alt="Chat di Gruppo" width="300" height="200" />
    <p><strong>Chat di Gruppo:</strong> La chat di gruppo permette la comunicazione multi-utente con ricezione real-time per tutti i membri connessi. Se un utente viene rimosso dal gruppo o il gruppo viene cancellato mentre si trova nella chat, appare automaticamente una notifica con l'opzione di tornare alla schermata precedente (lista dei gruppi).</p>
  </div>
</div>

### Gestione membri

I proprietari dei gruppi possono gestire i membri attraverso un'interfaccia dedicata.

<img src="immagini/elencoMembri.png" alt="Elenco Membri" width="350" height="200" />

<p><strong>Elenco Membri:</strong> Qualsiasi membro del gruppo può vedere gli altri membri. Il proprietario inoltre ha la possibilità di rimuovere gli altri membri.</p>

## 3. Architettura e implementazione software

### 3.1 Architettura generale

L'architettura di Ruggine segue un pattern client-server con comunicazione real-time basata su WebSocket. Il sistema è composto da tre componenti principali:

- **Client desktop (Tauri + React)**: Applicazione nativa multi-piattaforma che fornisce l'interfaccia utente
- **Server Rust**: Backend che gestisce la logica di business, autenticazione e comunicazione real-time
- **Database SQLite**: Persistenza dei dati con supporto per transazioni ACID

### Struttura del progetto

Il progetto Ruggine è organizzato in una struttura modulare che separa chiaramente le responsabilità:

```
Ruggine/
├── ruggine-client/                    ← Applicazione desktop (Tauri + React)
│   ├── frontend/                      ← Frontend React
│   │   ├── src/
│   │   │   ├── components/            ← Componenti UI (Auth, Chat, ChatsList, Home)
│   │   │   ├── API/                   ← Gestione comunicazione server
│   │   │   │   ├── API.js            ← Interfaccia high-level
│   │   │   │   └── WebSocketManager.js ← Gestione WebSocket
│   │   │   ├── styles/               ← CSS modules
│   │   │   ├── App.js                ← Router principale
│   │   │   └── index.js              ← Entry point React
│   │   ├── public/                   ← Asset statici
│   │   └── package.json              ← Dipendenze frontend
│   └── src-tauri/                    ← Backend Tauri (Rust)
│       ├── src/
│       │   └── main.rs               ← Entry point Tauri
│       ├── Cargo.toml                ← Dipendenze Tauri
│       └── tauri.conf.json           ← Configurazione Tauri
├── ruggine-server/                   ← Server WebSocket (Rust)
│   ├── src/
│   │   ├── main.rs                   ← Entry point server
│   │   ├── server.rs                 ← Loop connessioni e routing
│   │   ├── database.rs               ← Layer accesso dati
│   │   ├── auth.rs                   ← Autenticazione e hash password
│   │   ├── groups.rs                 ← Logica business gruppi
│   │   ├── messages.rs               ← Gestione messaggi
│   │   └── monitoring.rs             ← Monitoraggio CPU
│   ├── Cargo.toml                    ← Dipendenze server
│   └── ruggine.db                    ← Database SQLite
├── ruggine-models/                   ← Modelli dati condivisi (Rust)
│   ├── src/
│   │   ├── lib.rs                    ← MessageType e ServerResponse
│   │   └── message_models.rs         ← Strutture messaggi
│   └── Cargo.toml                    ← Dipendenze modelli
├── doc/                             ← Documentazione
└── Cargo.toml                       ← Workspace root
```

#### Flusso di comunicazione

Il flusso di comunicazione avviene attraverso connessioni WebSocket persistenti che permettono la messaggistica real-time bidirezionale. Il client si connette al server all'avvio dell'applicazione e mantiene la connessione attiva per tutta la sessione, con meccanismi automatici di riconnessione in caso di interruzioni.

#### Pattern architetturali

**Event-Driven architecture**: Il sistema utilizza un'architettura basata su eventi per gestire le notifiche real-time. Ogni azione significativa (invio messaggio, invito gruppo, rimozione dal gruppo, cancellazione dal gruppo, cambio proprietario del gruppo) genera eventi che vengono propagati real-time a tutti gli utenti interessati.

**Separation of concerns**: La logica di business è separata in moduli distinti:
- **Presentation Layer**: React components per l'interfaccia utente
- **Business Logic Layer**: Server Rust con gestione gruppi, messaggi e autenticazione
- **Data Access Layer**: Database SQLite con SQLx

**Asynchronous processing**: Il server utilizza il framework asincrono Tokio per gestire migliaia di connessioni concorrenti senza bloccare l'esecuzione.

#### Sicurezza e Affidabilità

**Memory safety**: L'utilizzo di Rust garantisce la sicurezza della memoria, wvitando automaticamente problemi come dangling pointers e double free.

**Concurrency safety**: Il sistema di ownership di Rust previene race conditions e data races nelle operazioni concorrenti.

**Authentication & authorization**: Sistema di autenticazione sicuro con hash Argon2.

**Error handling**: Gestione robusta degli errori con propagazione controllata e logging dettagliato.

### 3.2 Server Rust

Il server è implementato in Rust utilizzando il framework asincrono Tokio per la gestione concorrente delle connessioni. Il file principale `server.rs` implementa un loop generale in attesa di connessioni TCP che vengono successivamente aggiornate a connessioni WebSocket.

#### Gestione notifiche real-time

Il server utilizza una **mappa thread-safe** (`Arc<Mutex<HashMap<i64, (UserInfo, Tx)>>>`) per tracciare tutte le connessioni WebSocket attive associando ognuna di esse all'utente relativo e permettendo l'invio di risposte real-time. Inoltre è accompagnata per ogni connessione attiva da due variabili `id_utente: i64` e `username: Option<String>` che mantengono l'informazione sulla sessione del relativo utente.

#### Loop di accettazione connessioni

 Si ottengono Il server implementa loop asincroni con il primo che **accetta connessioni TCP** sulla porta 8080 **spawnando un task asincrono** per gestire la singola connessione, che viene aggiornata a **WebSocket** utilizzando tokio-tungstenite. Si ottengono in tal modo le due estremità del canale webSocket, affiancato da un ulteriore canale mpsc per ogni connessione. Questi due canali vengono usati in modo combinato in loop diversi. Il loop principale rimane in ascolto delle richieste del client tramite l'estremità di ricezione del WebSocket e da qui: manda la risposta al client che ha fatto la richiesta tramite l'estremità di trasmissione del WebSocket mentre le eventuali risposte real-time ai membri connessi le manda tramite l'estremità di trasmissione del canale mpsc. Queste ultime vengono ricevute in un loop a parte dall'estremità di ricezione del canale mpsc e mandate tramite l'estremità di trasmissione del webSocket al relativo client. Notare che questo meccanismo è possibile grazie al fatto che dopo l'autenticazione si salva nella **mappa thread-safe** (`Arc<Mutex<HashMap<i64, (UserInfo, Tx)>>>`) l'estremità di trasmissione del mpsc per ogni membro connesso.

#### Gestione concorrenza

**Tokio Runtime**: Il server utilizza un runtime asincrono multi-threaded che permette di gestire migliaia di connessioni simultanee.

**Task Spawning**: Ogni connessione WebSocket viene gestita da un task asincrono indipendente, permettendo elaborazione parallela.

**Shared State**: La mappa delle connessioni è protetta da `Arc<Mutex<>>` per accesso thread-safe da parte di tutti i task.

#### Moduli del server

- **`main.rs`**: Entry point del server, inizializzazione del database e avvio del server
- **`server.rs`**: Loop principale di accettazione connessioni, gestione WebSocket e routing messaggi
- **`database.rs`**: Layer di accesso ai dati con funzioni per utenti, gruppi, messaggi e inviti
- **`auth.rs`**: Gestione autenticazione con hash Argon2 delle password
- **`groups.rs`**: Logica di business per gestione gruppi, inviti e notifiche
- **`messages.rs`**: Gestione messaggi privati e di gruppo con persistenza
- **`monitoring.rs`**: Monitoraggio CPU del server con logging ogni 2 minuti tramite loop asincrono che utilizza `tokio::time::interval` per timer non bloccante, `sysinfo` per metriche di sistema e gestione errori robusta per garantire continuità del monitoraggio

#### Gestione messaggi

**Message Routing**: Il server implementa un sistema di routing basato sul tipo di messaggio ricevuto, delegando l'elaborazione ai moduli specializzati.

**Error Propagation**: Tutti gli errori vengono catturati e propagati al client con codici di stato HTTP appropriati.

**Transaction Management**: Le operazioni critiche utilizzano transazioni database per garantire consistenza dei dati.

### 3.3 Database SQLite

Il database utilizza SQLite con le seguenti tabelle principali:

#### Tabelle del database

**`utenti`**
- `id` (INTEGER PRIMARY KEY AUTOINCREMENT)
- `username` (TEXT UNIQUE NOT NULL)
- `password` (TEXT NOT NULL)

**`gruppi`**
- `id` (INTEGER PRIMARY KEY AUTOINCREMENT)
- `nome` (TEXT NOT NULL)
- `proprietario_id` (INTEGER NOT NULL, FOREIGN KEY)

**`utenti_gruppi`**
- `utente_id` (INTEGER, FOREIGN KEY)
- `gruppo_id` (INTEGER, FOREIGN KEY)

**`inviti`**
- `id` (INTEGER PRIMARY KEY AUTOINCREMENT)
- `gruppo_id` (INTEGER, FOREIGN KEY)
- `utente_id` (INTEGER, FOREIGN KEY)

**`messaggi`**
- `id` (INTEGER PRIMARY KEY AUTOINCREMENT)
- `sender_id` (INTEGER NOT NULL, FOREIGN KEY)
- `group_id` (INTEGER, FOREIGN KEY)
- `recipient_id` (INTEGER, FOREIGN KEY)
- `content` (TEXT NOT NULL)
- `timestamp` (TEXT NOT NULL)

### 3.4 Client

Il client è implementato come applicazione Tauri con frontend React, suddiviso in componenti modulari per la gestione dell'interfaccia utente.

#### Architettura Tauri

**Tauri 2.7**: Framework moderno per applicazioni desktop native che combina:
- **Frontend Web**: React per l'interfaccia utente
- **Backend Rust**: Tauri core per l'integrazione sistema operativo
- **WebView**: Rendering nativo dell'interfaccia web
- **Security**: Sandboxing e controlli di sicurezza integrati

**Multi-piattaforma**: L'applicazione compila nativamente per Windows, Linux e macOS mantenendo le stesse funzionalità.

#### WebSocketManager.js

Il `WebSocketManager` è il cuore della comunicazione client-server. Implementa:

- **Connessione persistente**: Mantiene la connessione WebSocket attiva con riconnessione automatica
- **Sistema RPC**: Gestisce richieste-risposte con timeout e gestione errori
- **Event listeners**: Sistema di ascolto per notifiche real-time
- **Heartbeat**: Mantiene la connessione viva con ping ogni 25 secondi

#### API.js

Il modulo API fornisce un'interfaccia high-level per tutte le operazioni client-server, incapsulando la complessità del WebSocketManager.

Ogni operazione server è incapsulata in un metodo che gestisce automaticamente:
- Serializzazione dei parametri
- Invio della richiesta
- Attesa della risposta
- Gestione degli errori
- Deserializzazione della risposta

#### Gestione risposte server

Il metodo `_handleMessage` gestisce le risposte del server in due modi:

1. **RPC Responses**: Risolve le Promise pendenti per richieste specifiche
   - Ogni richiesta client genera una Promise che attende una risposta specifica
   - Timeout automatico (10 secondi) per evitare Promise pendenti indefinite, che vengono rifiutate
   - Coda di richieste pendenti (`Set<pendingEntry>`) per gestire multiple richieste simultanee
   - Il sistema utilizza funzioni `expect()` per identificare la risposta corretta

2. **Event Broadcasting**: Esegue le callback in corrispondenza degli eventi real-time per gli ascoltatori registrati
   - Sistema di listener basato su tipo di messaggio (`Map<type, Set<fn>>`)
   - Ogni componente può registrare listener per eventi specifici
   - Quando arriva un messaggio, viene eseguito su tutti i listener registrati per quel tipo
   - Se un listener genera un errore, non impedisce l'esecuzione degli altri listener

#### Routing e componenti

**Routes principali:**
- `/` - Home
- `/login` - Autenticazione
- `/signup` - Registrazione
- `/chats` - Lista chat private
- `/chats/:recipientId` - Chat privata specifica
- `/groups` - Lista gruppi
- `/groups/:groupId` - Chat di gruppo specifica

**Componenti principali:**
- `App.js` - Router principale e gestione stato globale
- `Auth.jsx` - Form di login/registrazione
- `ChatsList.jsx` - Gestione chat e gruppi
- `Chat.jsx` - Interfaccia messaggistica
- `Home.jsx` - Schermata iniziale

#### Styling e UX

**Bootstrap 5**: Framework CSS per styling responsive e moderno.

**Bootstrap Icons**: Set completo di icone per migliorare l'esperienza utente.

**Responsive Design**: L'interfaccia si adatta a diverse dimensioni di finestra mantenendo usabilità.

### 3.5 Protocollo di comunicazione

#### MessageType (Client → Server)

**Funzionalità:**
- `RegisterRequest` - registrazione nuovo utente
- `LoginRequest` - autenticazione utente
- `LogoutRequest` - logout
- `Text` - invio messaggio
- `CreateGroup` - creazione gruppo
- `Invite` - invio invito
- `JoinGroup` - accettazione invito
- `GetMessages` - richiesta storico messaggi
- `RequestGroupMembers` - lista membri gruppo
- `RemoveMember` - rimozione membro
- `DeleteGroup` - cancellazione gruppo
- `LeaveGroup` - abbandono gruppo
- `RequestUserGroups` - lista gruppi utente
- `RequestPendingInvites` - lista inviti pendenti
- `RejectInvite` - rifiuto invito
- `RequestAllUsers` - lista utenti

```rust
#[serde(tag = "type")]
pub enum MessageType {
    RegisterRequest { username: String, password: String },
    LoginRequest { username: String, password: String },
    LogoutRequest,
    Text { message: IncomingMessage },
    CreateGroup { group_name: String },
    Invite { username: String, group_id: i64 },
    JoinGroup { group_id: i64 },
    GetMessages { request: GetMessagesRequest },
    RequestGroupMembers { group_id: i64 },
    RemoveMember { group_id: i64, user_id: i64 },
    DeleteGroup { group_id: i64 },
    LeaveGroup { group_id: i64 },
    RequestUserGroups,
    RequestPendingInvites,
    RejectInvite { group_id: i64 },
    RequestAllUsers,
}
```

#### ServerResponse (Server → Client)

**Funzionalità:**
- `RegisterResponse` - conferma registrazione
- `LoginResponse` - conferma login
- `LogoutResponse` - conferma logout
- `NewMessage` - messaggio real-time
- `MessageHistory` - storico messaggi
- `GroupCreated` - conferma creazione gruppo
- `InviteSent` - conferma invito inviato
- `InviteReceived` - invito ricevuto real-time
- `GroupMembers` - lista membri di un gruppo
- `UserAddedToGroup` - conferma aggiunta a un gruppo
- `UserRemovedFromGroup` - conferma rimozione da un gruppo (anche real-time a chi è stato rimosso)
- `GroupDeleted` - conferma gruppo cancellato (anche real-time a tutti i membri connessi)
- `GroupLeft` - conferma abbandono gruppo
- `UserGroups` - lista gruppi di un utente
- `PendingInvites` - lista inviti pendenti
- `InviteRejected` - conferma rifiuto invito
- `AllUsers` - lista di tutti gli utenti
- `GroupOwnerChanged` - cambio proprietario a tutti i membri connessi
- `Error` - errore

```rust
#[serde(tag = "type")]
pub enum ServerResponse {
    RegisterResponse { user_id: i64, username: String },
    LoginResponse { user_id: i64, username: String },
    LogoutResponse { message: String },
    NewMessage { message: OutgoingMessage },
    MessageHistory { messages: Vec<OutgoingMessage> },
    GroupCreated { group_id: i64 },
    InviteSent { invited_user_id: i64, invited_username: String, group_name: String },
    InviteReceived { owner_id: i64, owner_username: String, group_id: i64, group_name: String },
    GroupMembers { group_id: i64, members: Vec<(i64, String)> },
    UserAddedToGroup { group_id: i64, group_name: String, message: String },
    UserRemovedFromGroup { group_id: i64, group_name: String, message: String },
    GroupDeleted { group_id: i64, group_name: String, message: String },
    GroupLeft { group_id: i64, group_name: String, message: String },
    UserGroups { groups: Vec<UserGroupInfo> },
    PendingInvites { invites: Vec<InviteInfo> },
    InviteRejected { group_id: i64, group_name: String, message: String },
    AllUsers { users: Vec<(i64, String)> },
    GroupOwnerChanged { group_info: UserGroupInfo, message: String },
    Error { code: u16, error: String },
}
```

### 3.6 Gestione errori

Tutti gli errori seguono il formato standard:
```json
{
  "type": "Error",
  "code": 401,
  "error": "Messaggio di errore descrittivo"
}
```

#### Errori per MessageType

**RegisterRequest**: 400 (username/password vuoti), 409 (utente già registrato), 500 (errori interni)

**LoginRequest**: 400 (username/password vuoti), 401 (credenziali errate), 409 (utente già connesso), 500 (errori interni)

**Text**: 400 (validazione messaggio), 404 (gruppo/utente non trovato), 500 (errori interni)

**CreateGroup**: 400 (nome vuoto), 500 (errori interni)

**Invite**: 400 (username vuoto), 404 (utente/gruppo non esiste), 409 (già membro/invito già pendente), 500 (errori interni)

**JoinGroup**: 403 (invito non valido), 404 (gruppo non esiste), 409 (già membro), 500 (errori interni)

**GetMessages**: 400 (validazione parametri), 404 (gruppo/utente non trovato), 500 (errori interni)

**RequestGroupMembers**: 404 (gruppo non trovato), 500 (errori interni)

**RemoveMember**: 403 (solo proprietario/proprietrio non può rimuovere se stesso), 404 (utente/gruppo non trovato), 409 (non membro), 500 (errori interni)

**DeleteGroup**: 403 (solo proprietario), 404 (gruppo non trovato), 500 (errori interni)

**LeaveGroup**: 404 (gruppo non trovato), 409 (non membro), 500 (errori interni)

**RequestUserGroups**: 500 (errori interni)

**RequestPendingInvites**: 500 (errori interni)

**RejectInvite**: 404 (gruppo non trovato/nessun invito pendente), 409 (già membro), 500 (errori interni)

**RequestAllUsers**: 500 (errori interni)

### 3.7 Dipendenze

#### Backend (Rust)
- **tokio**: Framework asincrono per gestione concorrente
- **tokio-tungstenite**: WebSocket per comunicazione real-time
- **sqlx**: ORM per accesso database SQLite
- **serde_json**: Serializzazione/deserializzazione JSON
- **chrono**: Gestione timestamp e date
- **argon2**: Hash sicuro delle password
- **sysinfo**: Monitoraggio prestazioni CPU
- **anyhow**: Gestione errori semplificata

#### Frontend (JavaScript/React)
- **React 19**: Framework UI per interfaccia utente
- **React Router 7**: Routing client-side
- **Bootstrap 5**: Framework CSS per styling
- **Bootstrap Icons**: Icone per interfaccia

#### Desktop (Tauri)
- **Tauri 2.7**: Framework per applicazioni desktop native
- **tauri-build**: Build tools per Tauri
- **tauri-plugin-log**: Plugin per logging

#### Modelli condivisi (ruggine-models)
- **serde**: Serializzazione/deserializzazione per modelli dati condivisi tra client e server

## 4. Ottimizzazioni

Il progetto Ruggine è stato sviluppato con particolare attenzione alle prestazioni, seguendo le specifiche richieste di ottimizzazione del consumo di CPU e della dimensione dell'applicativo. Tutte le scelte architetturali e implementative sono state orientate verso l'efficienza e la leggerezza del sistema.

### 4.1 Ottimizzazioni Rust e compilazione

**Compilazione release**: il progetto utilizza il profilo `release` di Rust che applica automaticamente ottimizzazioni per massimizzare le prestazioni, come la rimozione automatica del codice non utilizzato, l'inlining, cioè l'espansione inline delle funzioni per ridurre overhead delle chiamate e ottimizzazioni a livello di linking per ridurre dimensioni.

**Zero-cost abstractions**: Rust permette di utilizzare astrazioni ad alto livello senza overhead runtime: **enum con tag** (`MessageType` e `ServerResponse` sono compilati come union C-like), **pattern matching** (compilato in jump tables efficienti), **ownership system** (zero overhead per memory management).

**Async/await ottimizzato**: l'utilizzo di Tokio fornisce: **cooperative multitasking** (i thread si "arrendono" volontariamente durante operazioni I/O, permettendo di gestire altre connessioni senza context switching forzato), **future ottimizzate** (minimizzano le allocazioni di memoria rispetto ai thread tradizionali), **work-stealing scheduler** (distribuzione ottimale del lavoro tra thread).

### 4.2 Ottimizzazioni frontend e bundle

**React production build**: il frontend utilizza `react-scripts build` che applica: **minificazione** (JavaScript e CSS compressi per ridurre dimensioni), **tree shaking** (rimozione del codice non utilizzato), **code splitting** (caricamento lazy dei componenti), **asset optimization** (compressione di immagini e font).

**Dependencies minimization**: scelta accurata delle dipendenze: **Bootstrap 5** (framework CSS leggero e modulare), **React Router 7** (routing minimale senza overhead), **Bootstrap Icons** (icone leggere invece di immagini).

**Tauri optimization**: configurazione ottimizzata per applicazioni desktop: **WebView nativo** (utilizzo del WebView del sistema operativo), **Rust backend minimale** (solo le funzionalità essenziali di Tauri), **asset embedding** (risorse integrate in un unico eseguibile).

### 4.3 Ottimizzazioni database e I/O

**SQLite con SQLx**: offre il miglior rapporto prestazioni/dimensioni: **single file** (database in un unico file), **compressione** (dati compressi automaticamente), **indexing** (indici ottimizzati per query frequenti), **zero-configuration** (nessun setup server richiesto), **ACID compliance** (transazioni atomiche senza overhead), **connection pooling** (pool di connessioni riutilizzabili per ridurre la latenza), **prepared statements** (query precompilate una sola volta).

**Async I/O**: tutte le operazioni database sono asincrone: **non-blocking** (non blocca il thread principale durante I/O), **concurrent access** (multiple operazioni simultanee), **batch operations** (operazioni multiple in singole transazioni)

**Memory-mapped I/O**: SQLite utilizza memory mapping per: **accesso diretto** (lettura dati senza copia in memoria), **cache del sistema operativo** (sfrutta la cache del SO), **lazy loading** (caricamento dati solo quando necessario).

### 4.4 Ottimizzazioni architetturali

**WebSocket persistent**: connessioni persistenti invece di HTTP: **real-time** (comunicazione immediata senza delay), **efficiente** (un solo socket per tutte le comunicazioni), **leggerezza** (molto più leggero di librerie come Axon, gRPC o altre soluzioni client-server).

**Event-driven architecture**: sistema basato su eventi per: **decoupling** (componenti indipendenti e riutilizzabili), **scalabilità** (facile aggiunta di nuove funzionalità), **performance** (eliminazione di polling e busy waiting).

**Shared state minimization**: stato condiviso ridotto al minimo: **Arc<RwLock<HashMap>>** (solo per connessioni attive), **local state** (ogni componente gestisce il proprio stato), **immutable data** (strutture dati immutabili quando possibile).

### 4.5 Monitoraggio prestazioni

**CPU monitoring**: sistema integrato di monitoraggio con: **intervallo ottimizzato** (log ogni 2 minuti per bilanciare precisione e overhead), **metriche multiple** (CPU processo, CPU sistema, memoria utilizzata), **log persistente** (tracciamento storico delle prestazioni), **low overhead** (monitoraggio asincrono senza impatto sulle prestazioni).

**Memory management**: gestione memoria ottimizzata: **Rust ownership** (prevenzione automatica di memory leaks), **garbage collection** (nessun GC overhead come in altri linguaggi), **stack allocation** (variabili locali allocate sullo stack quando possibile).

**Error handling**: gestione errori efficiente: **zero-cost errors** (`Result<T, E>` senza overhead runtime), **early returns** (uscita anticipata per evitare elaborazioni inutili), **explicit errors** (gli errori non sono nascosti ma sono del tipo dichiarato).

### 4.6 Dimensioni applicazione

**Risultati misurati**:
- **Server CPU usage**: tipicamente 0.01-0.21% in idle, picchi fino al 100% e oltre durante operazioni intensive
- **Memoria server**: 10-20 GB
- **Dimensioni eseguibili**:
  - **Server (ruggine-server.exe)**: 4-5 MB
  - **Client (app.exe)**: 9-10 MB
- **Bundle size**: Ottimizzato per distribuzione desktop efficiente

## 5. Conclusioni

Il progetto Ruggine rappresenta un esempio concreto di applicazione di messaggistica real-time sviluppata in Rust, dimostrando le potenzialità del linguaggio nel contesto di sistemi distribuiti ad alte prestazioni. L'architettura client-server basata su WebSocket persistenti, combinata con un database SQLite ottimizzato e un frontend React moderno, ha permesso di realizzare un sistema robusto e scalabile.<br>
Le scelte tecnologiche adottate, in particolare l'utilizzo di Tokio per la gestione asincrona delle connessioni, SQLx per l'accesso ai dati e Tauri per l'applicazione desktop, hanno garantito ottime prestazioni mantenendo al contempo un codice manutenibile e sicuro. Il sistema di monitoraggio integrato ha permesso di verificare l'efficienza del server, che mantiene un utilizzo CPU molto basso (0.01-0.21% in idle) anche con connessioni multiple attive.<br>
L'implementazione di pattern architetturali come l'Event-driven architecture e la gestione esplicita degli errori tipizzata in Rust hanno contribuito alla creazione di un sistema affidabile e prevedibile. Le ottimizzazioni applicate, dalla compilazione release con zero-cost abstractions all'utilizzo di connessioni persistenti WebSocket, hanno permesso di ottenere dimensioni eseguibili compatte (4-5 MB per il server, 9-10 MB per il client) mantenendo funzionalità complete.<br>
Il progetto dimostra come Rust possa essere utilizzato efficacemente per sviluppare applicazioni di rete complesse, sfruttando le sue caratteristiche di memory safety, concurrency safety e performance elevate. L'integrazione con tecnologie web moderne attraverso Tauri apre nuove possibilità per lo sviluppo di applicazioni desktop native multi-piattaforma, combinando la potenza di Rust con la flessibilità di React.<br>
Ruggine rappresenta quindi un caso di studio valido per l'adozione di Rust in progetti di messaggistica real-time, evidenziando i vantaggi del linguaggio in termini di sicurezza, performance e manutenibilità del codice.