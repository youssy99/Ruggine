import { Link } from "react-router";
import { Container } from "react-bootstrap";
import style from "../styles/home.module.css";

function Home() {
    return (
        <Container className={style.centered_container}>
            <div className={`${style.centered} ${style.bg_black}`}>
                <div className={`${style.centered} `}>
                    Welcome to Ruggine!<br />
                    <Link to="/login" className={style.button}>Log in</Link>
                    <Link to="/signup" className={style.button}> Sign up</Link>
                </div>
            </div>
        </Container>
    );
}

export default Home;