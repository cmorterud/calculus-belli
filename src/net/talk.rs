//! Chat and pings between the players of an online match, handed between the interface and the
//! connection, which on the desktop are on different threads. They are no part of the match: no
//! turn, checksum or replay holds them.
#![allow(clippy::disallowed_types)]

use std::sync::{Arc, Mutex};

use super::protocol::{ClientMessage, MarkKind};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Said {
    Text(String),
    /// A ping, at a place in world units.
    Mark { kind: MarkKind, at: [f64; 2] },
}

/// Something a player said, this one included: the relay sends everyone their own back.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Heard {
    pub slot: u8,
    /// Said to the speaker's team alone.
    pub team: bool,
    pub said: Said,
}

#[derive(Debug, Default)]
struct Waiting {
    heard: Vec<Heard>,
    /// To this player's team (true) or everyone.
    to_send: Vec<(bool, Said)>,
}

/// A handle on what is waiting to be shown and to be sent.
#[derive(Clone, Debug, Default)]
pub struct Talk(Arc<Mutex<Waiting>>);

impl Talk {
    /// Sends a line or a ping, to this player's team or to everyone.
    pub fn say(&self, team: bool, said: Said) {
        if let Ok(mut waiting) = self.0.lock() {
            waiting.to_send.push((team, said));
        }
    }

    /// What has come in since last asked, in order.
    pub fn take_heard(&self) -> Vec<Heard> {
        self.0.lock().map(|mut waiting| std::mem::take(&mut waiting.heard)).unwrap_or_default()
    }

    /// What is waiting to go out, for a connection on another thread to `say`.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn take_to_send(&self) -> Vec<(bool, Said)> {
        self.0.lock().map(|mut waiting| std::mem::take(&mut waiting.to_send)).unwrap_or_default()
    }

    /// Leaves what came in on another thread's connection.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn put_heard(&self, mut heard: Vec<Heard>) {
        self.0.lock().expect("nothing panics holding it").heard.append(&mut heard);
    }

    /// The connection's side: leaves what came in, and takes what is to go out.
    pub(crate) fn exchange(&self, heard: &mut Vec<Heard>) -> Vec<ClientMessage> {
        self.0.lock().map(|mut waiting| {
            waiting.heard.append(heard);
            let to_send = std::mem::take(&mut waiting.to_send);
            to_send.into_iter().map(|(team, said)| match said {
                Said::Text(text) => ClientMessage::Chat { team, text },
                Said::Mark { kind, at } => ClientMessage::Mark { team, kind, at: at.map(|value| value.round() as i32) },
            }).collect()
        }).unwrap_or_default()
    }
}
