import asyncio
import websockets
import json

async def test():
    uri = "ws://127.0.0.1:8080"
    async with websockets.connect(uri) as websocket:
        msg = {
            "from": "pippo",
            "content": {
                "type": "Register",
                "username": "pippo"
            }
        }
        await websocket.send(json.dumps(msg))
        print("Messaggio inviato!")
        # Puoi anche attendere una risposta, se il server la implementa

asyncio.run(test())