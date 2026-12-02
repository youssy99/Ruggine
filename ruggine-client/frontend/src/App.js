import { LoginForm } from "./components/Auth";
import ChatsList from "./components/ChatsList"
import Chat from "./components/Chat.jsx";
import Home from "./components/Home.jsx";
import { Routes, Route } from "react-router";
import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import API from "./API/API.js"
import 'bootstrap-icons/font/bootstrap-icons.css';
import './App.css';

function App() {
  const [loggedIn, setLoggedIn] = useState(false);  // stato per tenere traccia del fatto che ci sia o meno un utente loggato
  const [user, setUser] = useState({}); // stato per tenere traccia le informazioni sullo user
  const [message, setMessage] = useState(''); // stato per tenere traccia dello stato appunto del messaggio dopo il login

  const navigate = useNavigate();

  useEffect(() => {
    const init = async () => {
      try {
        await API.connect();
      } catch (err) {
        console.error("Errore connessione iniziale WS:", err);
      }
    };
    init();
  }, []);

  const handleLogin = async (credentials) => {
    try {
      const user = await API.login(credentials.username, credentials.password);
      setLoggedIn(true);
      setUser(user);
      setMessage({ msg: 'Welcome ' + user.username + '!', type: 'success' });
      navigate("/chats");
    } catch (error) {
      setMessage({ msg: error.message, type: 'danger' });
    }
  };

  const handleSignUp = async (credentials) => {
    try {
      const user = await API.signup(credentials.username, credentials.password);
      setLoggedIn(true);
      setUser(user);
      setMessage({ msg: 'Welcome ' + user.username + '!', type: 'success' });
      navigate("/chats");
    } catch (error) {
      setMessage({ msg: error.message, type: 'danger' });
    }
  }

  const handleLogout = async () => {
    API.disconnect();
    setLoggedIn(false);
    setUser({});
    setMessage('');
    navigate("/");
  };


  return (
    <Routes>
      <Route path="/" element={<Home />} />
      <Route path="/login" element={<LoginForm handleLogin={handleLogin} setMessage={setMessage} message={message} />} />
      <Route path="/signup" element={<LoginForm handleSignUp={handleSignUp} setMessage={setMessage} message={message} />} />
      <Route path="/chats" element={<ChatsList userId={user.userId} username={user.username} handleLogout={handleLogout}/>} />
      <Route path="/chats/:recipientId" element={<Chat userId={user.userId} />} />
      <Route path="/groups" element={<ChatsList userId={user.userId} username={user.username} handleLogout={handleLogout}/>} />
      <Route path="/groups/:groupId" element={<Chat userId={user.userId}/>} />
    </Routes>
  );
}

export default App;
