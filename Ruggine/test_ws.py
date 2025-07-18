import asyncio
import websockets
import json
from datetime import datetime, timezone

USERS = [
    {"id": 1, "username": "Maurizio", "password": "password1"},
    {"id": 2, "username": "Anna", "password": "password2"},
    {"id": 3, "username": "Giovanni", "password": "password3"},
    {"id": 4, "username": "Paolo", "password": "password4"},
]

async def user_behavior(user, send_message_to=None):
    uri = "ws://127.0.0.1:8080"
    async with websockets.connect(uri) as websocket:
        # Login
        login_msg = {
            "type": "Login",
            "id": user["id"],
            "username": user["username"]
        }
        await websocket.send(json.dumps(login_msg))
        print(f"{user['username']} ha effettuato il login")

        # Se deve inviare un messaggio
        if send_message_to:
            text_msg = {
                "type": "Text",
                "message": {
                    "group_id": None,
                    "recipient_id": 2,
                    "content": f"Ciao {send_message_to['username']}! Sono {user['username']}",
                    "timestamp": datetime.utcnow().replace(second=0, microsecond=0).isoformat() + "Z"
                }
            }
            await websocket.send(json.dumps(text_msg))
            print(f"{user['username']} ha inviato un messaggio a {send_message_to['username']}")

        # Ricevi messaggi (attendi massimo 2 messaggi o 5 secondi)
        try:
            for _ in range(2):
                msg = await asyncio.wait_for(websocket.recv(), timeout=5)
                print(f"{user['username']} ha ricevuto: {msg}")
        except asyncio.TimeoutError:
            print(f"{user['username']}: nessun altro messaggio ricevuto (timeout)")

async def group_member_behavior(user, group_id, ready_event, send_message=False):
    uri = "ws://127.0.0.1:8080"
    async with websockets.connect(uri) as websocket:
        # Login
        login_msg = {
            "type": "Login",
            "id": user["id"],
            "username": user["username"]
        }
        await websocket.send(json.dumps(login_msg))
        print(f"{user['username']} ha effettuato il login (gruppo {group_id})")

        # Segnala che sei pronto
        ready_event[user["id"]] = True
        # Attendi che tutti siano pronti
        while not all(ready_event.values()):
            await asyncio.sleep(0.1)

        # Uno solo invia il messaggio al gruppo
        if send_message:
            group_msg = {
                "type": "Text",
                "message": {
                    "group_id": group_id,
                    "recipient_id": None,
                    "content": f"Ciao gruppo {group_id}! Sono {user['username']}",
                    "timestamp": datetime.utcnow().replace(second=0, microsecond=0).isoformat() + "Z"
                }
            }
            await websocket.send(json.dumps(group_msg))
            print(f"{user['username']} ha inviato un messaggio al gruppo {group_id}")

        # Ricevi messaggi (attendi massimo 2 messaggi o 5 secondi)
        try:
            for _ in range(2):
                msg = await asyncio.wait_for(websocket.recv(), timeout=5)
                print(f"{user['username']} ha ricevuto: {msg}")
        except asyncio.TimeoutError:
            print(f"{user['username']}: nessun altro messaggio ricevuto (timeout)")

async def test_all_messages():
    """Test completo di tutti i tipi di messaggio"""
    uri = "ws://127.0.0.1:8080"
    async with websockets.connect(uri) as websocket:
        print("=== TEST COMPLETO MESSAGGI ===")
        
        # 1. Login
        login_msg = {
            "type": "Login",
            "id": 1,
            "username": "Maurizio"
        }
        await websocket.send(json.dumps(login_msg))
        print("1. Login inviato")
        
        # 2. Invia messaggio privato
        text_msg = {
            "type": "Text",
            "message": {
                "group_id": None,
                "recipient_id": 2,
                "content": "prova",
                "timestamp": datetime.utcnow().replace(second=0, microsecond=0).isoformat() + "Z"
            }
        }
        await websocket.send(json.dumps(text_msg))
        print("2. Messaggio privato inviato")
        
        # 3. Richiesta storico messaggi
        get_messages_msg = {
            "type": "GetMessages",
            "request": {
                "group_id": None,
                "recipient_id": 2,
                "limit": 5,
                "before": None
            }
        }
        await websocket.send(json.dumps(get_messages_msg))
        print("3. Richiesta storico messaggi inviata")
        
        # Ricevi tutte le risposte
        try:
            for i in range(5):  # Aspetta fino a 5 messaggi
                msg = await asyncio.wait_for(websocket.recv(), timeout=3)
                print(f"Risposta {i+1}: {msg}")
        except asyncio.TimeoutError:
            print("Timeout - nessun altro messaggio ricevuto")

async def test_invalid_message():
    uri = "ws://127.0.0.1:8080"
    async with websockets.connect(uri) as websocket:
        print("=== TEST MESSAGGIO NON VALIDO ===")
        # Login
        login_msg = {
            "type": "Login",
            "id": 1,
            "username": "Maurizio"
        }
        await websocket.send(json.dumps(login_msg))
        print("Login inviato")
        # Messaggio non valido: sia group_id che recipient_id
        invalid_msg = {
            "type": "Text",
            "message": {
                "group_id": 4,
                "recipient_id": None,
                "content": "prova",
                "timestamp": datetime.utcnow().replace(second=0, microsecond=0).isoformat() + "Z"
            }
        }
        await websocket.send(json.dumps(invalid_msg))
        print("Messaggio non valido inviato")
        # Attendi la risposta di errore
        try:
            msg = await asyncio.wait_for(websocket.recv(), timeout=3)
            print(f"Risposta ricevuta: {msg}")
            data = json.loads(msg)
            assert data.get("type") == "Error", "Non è stato ricevuto un messaggio di errore"
            print("Test errore: OK")
        except asyncio.TimeoutError:
            print("Timeout: nessuna risposta di errore ricevuta")
        except AssertionError as e:
            print(f"Test errore: FALLITO - {e}")

async def test_group_message():
    print("=== TEST MESSAGGIO DI GRUPPO ===")
    group_id = 2
    ready_event = {1: False, 3: False, 4: False}
    await asyncio.gather(
        group_member_behavior(USERS[0], group_id, ready_event, send_message=True),  # Maurizio invia
        group_member_behavior(USERS[3], group_id, ready_event),                    # Paolo riceve
        group_member_behavior(USERS[2], group_id, ready_event)                     # Giovanni riceve
    )

async def main():
    '''
    # Test semplice con due utenti
    print("=== TEST SEMPLICE ===")
    await asyncio.gather(
        user_behavior(USERS[0], send_message_to=USERS[1]),
        user_behavior(USERS[1])
    )
    
    print("\n" + "="*50 + "\n")

    
    # Test completo
    await test_all_messages()
    print("\n" + "="*50 + "\n")
    '''
    # Test messaggio non valido
    await test_invalid_message()
    print("\n" + "="*50 + "\n")
    
    # Test messaggio di gruppo
    await test_group_message()

if __name__ == "__main__":
    asyncio.run(main())