import { useActionState } from "react";
import { useLocation } from "react-router";
import { Button, Form, Row, Col, Alert } from "react-bootstrap";
import { Link } from "react-router";
import style from "../styles/login.module.css";
import styles from '../styles/chatsList.module.css';  

// Componente che si occupa del login. L’utente inserisce username e password e il form viene processato usando una funzione asincrona.
// Se il login fallisce, viene mostrato un messaggio di errore. Durante il login, il bottone viene disabilitato e si mostra un messaggio di attesa.
function LoginForm(props) {
    // useActionState accetta una funzione asincrona e uno stato iniziale. Restituisce:
    // - state: stato risultante (con eventuale errore o successo)
    // - formAction: funzione da passare a <Form action={...}> per gestire il submit
    // - isPending: booleano che indica se la richiesta è in corso
    const [state, formAction, isPending] = useActionState(loginFunction, { username: '', password: '' });
    const location = useLocation();


    // Funzione chiamata quando il form viene inviato
    async function loginFunction(prevState, formData) {
        const credentials = {
            username: formData.get('username'),   // recupero i dati inseriti nei campi
            password: formData.get('password'),
        };

        try {
            if (location.pathname === '/login') {
                await props.handleLogin(credentials); // funzione passata dal componente padre, gestisce il login vero e proprio
                return { success: true };             // login riuscito
            } else {
                const confirm = formData.get('confirm');
                if (credentials.password !== confirm) {
                    props.setMessage?.({msg: 'Passwords must match', type: 'danger' });
                    return { error: 'Passwords must match' };
                }
                await props.handleSignUp(credentials);
                return { success: true };
            }
        } catch (error) {
            // Questo catch non dovrebbe mai essere eseguito perché handleLogin e handleSignUp
            // gestiscono già gli errori e impostano il message
            console.error("Unexpected error in loginFunction:", error);
            return { error: 'An unexpected error occurred' };
        }
    }

    return (
        <>
            {/* Se la richiesta è in corso (login in attesa), mostro un messaggio all’utente */}
            {isPending && <Alert variant="warning">Please, wait for the server's response...</Alert>}

            {props.message && props.message.msg && (
                <div 
                    className="mb-3 p-3 rounded"
                    style={{
                        backgroundColor: props.message.type === 'danger' ? '#dc3545' : '#17a2b8',
                        color: 'white',
                        border: 'none',
                        fontSize: '16px',
                        fontWeight: 'bold',
                        textAlign: 'center',
                        position: 'relative',
                        boxShadow: '0 2px 4px rgba(0,0,0,0.2)'
                    }}
                >
                    {props.message.msg}
                    <button 
                        type="button" 
                        onClick={() => props.setMessage?.('')}
                        style={{
                            position: 'absolute',
                            top: '8px',
                            right: '12px',
                            background: 'none',
                            border: 'none',
                            color: 'white',
                            fontSize: '20px',
                            cursor: 'pointer',
                            fontWeight: 'bold'
                        }}
                    >
                        ×
                    </button>
                </div>
            )}

            <Row className="justify-content-center">
                <Col md={6}>
                    <div className={style.loginWrapper}>
                        {location.pathname === '/login' ? <h2 className={style.loginTitle}>Login</h2> : <h2 className={style.loginTitle}>Sign up</h2>}

                        {/* Il form React Bootstrap usa la funzione asincrona come action */}
                        <Form action={formAction}>
                            <Form.Group controlId='username' className='mb-4'>
                                <Form.Label>Username: </Form.Label>
                                <Form.Control name='username' required autoComplete="username" className={style.field} />
                            </Form.Group>

                            <Form.Group controlId='password' className='mb-4'>
                                <Form.Label>Password: </Form.Label>
                                <Form.Control type='password' name='password' required autoComplete="current-password" className={style.field} />
                            </Form.Group>

                            {location.pathname === '/signup' && <Form.Group controlId='confirm' className='mb-4'>
                                <Form.Label>Confirm: </Form.Label>
                                <Form.Control type='password' name='confirm' required autoComplete="current-password" className={style.field} />
                            </Form.Group>}

                            {/* Se c’è un errore di login, mostro il messaggio in rosso */}
                            {/*{state.error && <p className="text-danger">{state.error}</p>}*/}

                            {/* Sezione dei bottoni */}
                            <div className={style.buttonRow}>
                                <Button type='submit' disabled={isPending} className={style.button}>{location.pathname === '/login' ? "Login" : "Sign up"}</Button>
                                <Link to="/" className={`${style.button} btn`} aria-disabled={isPending.toString()}>Go back</Link>
                            </div>
                        </Form>
                    </div>
                </Col>
            </Row>
        </>
    );
}

function LogOutButton(props) {
    return (
        <Button
            className={styles.logoutButton}
            onClick={props.handleLogout}
            type="button"
        >
            Logout
        </Button>
    );
}

export { LoginForm, LogOutButton };