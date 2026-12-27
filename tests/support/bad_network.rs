//! A bad network between a game and the relay: a TCP proxy that holds everything up by an uneven
//! delay, and can go silent, passing nothing on while every connection stays open, as when a
//! phone loses its signal.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub struct BadNetwork {
    /// The address to give the game in place of the relay's.
    pub url: String,
    silent: Arc<AtomicBool>,
}

impl BadNetwork {
    /// Before the relay at `server`, each way taking `delay` to twice that.
    pub fn before(server: &str, delay: Duration) -> Self {
        let relay = server.trim_start_matches("http://").trim_end_matches('/').to_string();
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let url = format!("http://{}", listener.local_addr().unwrap());
        let silent = Arc::new(AtomicBool::new(false));
        let gone_silent = Arc::clone(&silent);
        std::thread::spawn(move || {
            for game in listener.incoming().flatten() {
                // A connection opened while silent gets no answer, ever; one that was open when
                // silence fell never speaks again either.
                let dead = Arc::new(AtomicBool::new(gone_silent.load(Ordering::Relaxed)));
                let Ok(relay) = TcpStream::connect(&relay) else { continue };
                for (from, to) in [(game.try_clone().unwrap(), relay.try_clone().unwrap()), (relay, game)] {
                    pass_on(from, to, delay, Arc::clone(&gone_silent), Arc::clone(&dead));
                }
            }
        });
        Self { url, silent }
    }

    /// Passes nothing on any more on the connections there are, nor on new ones until it speaks.
    pub fn go_silent(&self) {
        self.silent.store(true, Ordering::Relaxed);
    }

    /// Lets new connections through again.
    pub fn speak(&self) {
        self.silent.store(false, Ordering::Relaxed);
    }
}

fn pass_on(mut from: TcpStream, mut to: TcpStream, delay: Duration, silent: Arc<AtomicBool>, dead: Arc<AtomicBool>) {
    // A different, repeatable unevenness for each direction of each connection.
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut random = NEXT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let (queue, waiting) = mpsc::channel::<(Instant, Vec<u8>)>();
    std::thread::spawn(move || {
        while let Ok((due, bytes)) = waiting.recv() {
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            if silent.load(Ordering::Relaxed) {
                dead.store(true, Ordering::Relaxed);
            }
            if !dead.load(Ordering::Relaxed) && to.write_all(&bytes).is_err() {
                return;
            }
        }
        if !dead.load(Ordering::Relaxed) {
            let _ = to.shutdown(std::net::Shutdown::Write);
        }
    });
    std::thread::spawn(move || {
        let mut buffer = [0; 16 * 1024];
        while let Ok(read @ 1..) = from.read(&mut buffer) {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let held = delay + delay.mul_f64((random % 1000) as f64 / 1000.0);
            if queue.send((Instant::now() + held, buffer[..read].to_vec())).is_err() {
                return;
            }
        }
    });
}
