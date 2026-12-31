//! One WebSocket to the relay, as text messages in and out that never block. On the desktop
//! a thread of its own runs a `tungstenite` socket; in the browser it is the page's WebSocket.
//! Both look the same from outside.
#![allow(clippy::disallowed_types)]

/// What came in on the socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incoming {
    Text(String),
    /// The socket closed, and why.
    Closed(String),
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::Socket;
#[cfg(target_arch = "wasm32")]
pub use web::{Inlet, Socket};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Incoming;
    use std::io::ErrorKind;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::time::Duration;
    use tungstenite::stream::MaybeTlsStream;
    use tungstenite::{Message, WebSocket};

    pub struct Socket {
        outgoing: Sender<String>,
        incoming: Receiver<Incoming>,
    }

    impl Socket {
        /// Starts opening the socket, on its own thread: on a network that has dropped out, that
        /// can take as long as `PATIENCE`, which must not hold up the game. Messages sent
        /// before it opens go once it does, and failing to open is a close.
        pub fn connect(url: &str) -> Result<Self, String> {
            let (outgoing, to_send) = mpsc::channel();
            let (received, incoming) = mpsc::channel();
            let url = url.to_string();
            let run = move || match open(&url) {
                Ok(socket) => pump(socket, &to_send, &received),
                Err(error) => {
                    let _ = received.send(Incoming::Closed(format!("cannot reach {}: {error}", url.split('?').next().unwrap_or_default())));
                }
            };
            std::thread::Builder::new().name("online".into()).spawn(run).map_err(|error| error.to_string())?;
            Ok(Self { outgoing, incoming })
        }

        pub fn send(&self, text: String) {
            // A closed socket says so through `poll`.
            let _ = self.outgoing.send(text);
        }

        /// Everything that has come in since the last poll.
        pub fn poll(&self) -> Vec<Incoming> {
            self.incoming.try_iter().collect()
        }
    }

    /// How long the relay has to answer while the socket opens, and to take in what is sent.
    const PATIENCE: Duration = Duration::from_secs(10);

    fn open(url: &str) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, String> {
        let address: tungstenite::http::Uri = url.parse().map_err(|_| "not an address".to_string())?;
        let host = address.host().ok_or("not an address")?.trim_matches(['[', ']']);
        let port = address.port_u16().unwrap_or(if address.scheme_str() == Some("wss") { 443 } else { 80 });
        let mut why = "no such host".to_string();
        let mut connected = None;
        for address in (host, port).to_socket_addrs().map_err(|error| error.to_string())? {
            match TcpStream::connect_timeout(&address, PATIENCE) {
                Ok(stream) => {
                    connected = Some(stream);
                    break;
                }
                Err(error) => why = error.to_string(),
            }
        }
        let stream = connected.ok_or(why)?;
        let text = |error: std::io::Error| error.to_string();
        stream.set_read_timeout(Some(PATIENCE)).map_err(text)?;
        stream.set_write_timeout(Some(PATIENCE)).map_err(text)?;
        stream.set_nodelay(true).map_err(text)?;
        let (socket, _) = tungstenite::client_tls(url, stream).map_err(|error| match error {
            tungstenite::HandshakeError::Failure(error) => error.to_string(),
            tungstenite::HandshakeError::Interrupted(_) => "no answer".to_string(),
        })?;
        // Short reads, so that the thread can also send while nothing comes in.
        let tcp: &TcpStream = match socket.get_ref() {
            MaybeTlsStream::Plain(stream) => stream,
            MaybeTlsStream::Rustls(stream) => stream.get_ref(),
            _ => return Err("unexpected kind of connection".into()),
        };
        tcp.set_read_timeout(Some(Duration::from_millis(5))).map_err(text)?;
        Ok(socket)
    }

    fn pump(mut socket: WebSocket<MaybeTlsStream<TcpStream>>, to_send: &Receiver<String>, received: &Sender<Incoming>) {
        let why = loop {
            match to_send.try_recv() {
                Ok(text) => {
                    if let Err(error) = socket.send(Message::text(text)) {
                        break error.to_string();
                    }
                    continue;
                }
                // The game has let go of the socket: say goodbye.
                Err(TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return;
                }
                Err(TryRecvError::Empty) => {}
            }
            match socket.read() {
                Ok(Message::Text(text)) => {
                    if received.send(Incoming::Text(text.to_string())).is_err() {
                        return;
                    }
                }
                Ok(Message::Close(frame)) => break frame.map_or_else(|| "the relay closed the connection".to_string(), |frame| frame.reason.to_string()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    // Nothing came in; send anything still queued.
                    if let Err(error) = socket.flush() {
                        if !matches!(&error, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)) {
                            break error.to_string();
                        }
                    }
                }
                Err(error) => break error.to_string(),
            }
        };
        let _ = received.send(Incoming::Closed(why));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// A build with no encryption for rustls panics on the first secure connection, which leaves
    /// the socket open and silent for good.
    #[test]
    fn a_secure_connection_is_tried_and_its_failure_told() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        // Takes the hello, a TLS handshake record, and hangs up.
        let server = std::thread::spawn(move || {
            let mut first = [0];
            std::io::Read::read_exact(&mut listener.accept().unwrap().0, &mut first).map(|()| first[0])
        });
        let socket = Socket::connect(&format!("wss://{address}/")).unwrap();
        let started = Instant::now();
        let why = loop {
            if let Some(Incoming::Closed(why)) = socket.poll().pop() {
                break why;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "the socket never said that it closed");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(why.starts_with("cannot reach wss://"), "{why}");
        const HANDSHAKE: u8 = 22;
        assert_eq!(server.join().unwrap().unwrap(), HANDSHAKE);
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Incoming;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{CloseEvent, Event, MessageEvent, WebSocket};

    pub struct Socket {
        line: Line,
        state: Rc<RefCell<State>>,
    }

    enum Line {
        /// A socket of this thread's own, with its handlers.
        Own(WebSocket, #[allow(dead_code)] [Closure<dyn FnMut(Event)>; 4]),
        /// Another thread's, reached by messages: what is sent goes here, or nothing to close it.
        Elsewhere(Box<dyn Fn(Option<String>)>),
    }

    #[derive(Default)]
    struct State {
        open: bool,
        /// What was sent before the socket opened, to go when it does.
        waiting: Vec<String>,
        incoming: VecDeque<Incoming>,
        /// Takes what comes in as it comes, in place of `incoming`.
        forward: Option<Rc<dyn Fn(Incoming)>>,
    }

    /// Takes in what came for a socket, for its `poll` or for whoever it is forwarded to.
    fn take_in(state: &RefCell<State>, incoming: Incoming) {
        let forward = state.borrow().forward.clone();
        match forward {
            Some(forward) => forward(incoming),
            None => state.borrow_mut().incoming.push_back(incoming),
        }
    }

    /// Where the messages for a socket on another thread are put as they come (`Socket::elsewhere`).
    #[derive(Clone)]
    pub struct Inlet(Rc<RefCell<State>>);

    impl Inlet {
        pub fn put(&self, incoming: Incoming) {
            take_in(&self.0, incoming);
        }
    }

    impl Socket {
        /// Starts opening the socket. Messages sent before it opens go once it does.
        pub fn connect(url: &str) -> Result<Self, String> {
            let socket = WebSocket::new(url).map_err(|_| format!("cannot open a connection to {url}"))?;
            let state = Rc::new(RefCell::new(State::default()));
            let on_open = {
                let (state, socket) = (Rc::clone(&state), socket.clone());
                Closure::<dyn FnMut(Event)>::new(move |_: Event| {
                    let mut state = state.borrow_mut();
                    state.open = true;
                    for text in state.waiting.drain(..) {
                        let _ = socket.send_with_str(&text);
                    }
                })
            };
            let on_message = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                    if let Some(text) = event.dyn_ref::<MessageEvent>().and_then(|event| event.data().as_string()) {
                        take_in(&state, Incoming::Text(text));
                    }
                })
            };
            let on_close = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                    let reason = event.dyn_ref::<CloseEvent>().map(CloseEvent::reason).filter(|reason| !reason.is_empty()).unwrap_or_else(|| "the connection closed".to_string());
                    state.borrow_mut().open = false;
                    take_in(&state, Incoming::Closed(reason));
                })
            };
            let on_error = {
                let state = Rc::clone(&state);
                Closure::<dyn FnMut(Event)>::new(move |_: Event| take_in(&state, Incoming::Closed("the connection failed".to_string())))
            };
            socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
            socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
            socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
            socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            Ok(Self { line: Line::Own(socket, [on_open, on_message, on_close, on_error]), state })
        }

        /// A socket that another thread has open: `send` takes what is sent on it, or nothing once
        /// it is let go of, and what comes in on it is put in the inlet.
        pub fn elsewhere(send: impl Fn(Option<String>) + 'static) -> (Self, Inlet) {
            let state = Rc::new(RefCell::new(State { open: true, ..State::default() }));
            (Self { line: Line::Elsewhere(Box::new(send)), state: Rc::clone(&state) }, Inlet(state))
        }

        /// Hands on what has come in and not been read, and from now on everything as it comes,
        /// even while the tab is hidden and nothing polls.
        pub fn forward(&self, to: impl Fn(Incoming) + 'static) {
            let to: Rc<dyn Fn(Incoming)> = Rc::new(to);
            let before = {
                let mut state = self.state.borrow_mut();
                state.forward = Some(Rc::clone(&to));
                std::mem::take(&mut state.incoming)
            };
            before.into_iter().for_each(|incoming| to(incoming));
        }

        /// Stops handing on, and has `poll` read these first.
        pub fn stop_forwarding(&self, unread: impl IntoIterator<Item = Incoming>) {
            let mut state = self.state.borrow_mut();
            state.forward = None;
            state.incoming = unread.into_iter().collect();
        }

        pub fn send(&self, text: String) {
            let mut state = self.state.borrow_mut();
            if state.open {
                match &self.line {
                    Line::Own(socket, _) => {
                        let _ = socket.send_with_str(&text);
                    }
                    Line::Elsewhere(send) => send(Some(text)),
                }
            } else {
                state.waiting.push(text);
            }
        }

        pub fn poll(&self) -> Vec<Incoming> {
            self.state.borrow_mut().incoming.drain(..).collect()
        }
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            // The handlers go with this, and the page must not call them when the close comes.
            match &self.line {
                Line::Own(socket, _) => {
                    socket.set_onopen(None);
                    socket.set_onmessage(None);
                    socket.set_onclose(None);
                    socket.set_onerror(None);
                    let _ = socket.close();
                }
                Line::Elsewhere(send) => send(None),
            }
        }
    }
}
