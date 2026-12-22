//! The live side: one WebSocket per phone. The server only talks, the phones only listen;
//! every change still goes through normal HTTP requests.

use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::{self, error::RecvError};

use crate::{api::App, models::Device};

const PING_EVERY: Duration = Duration::from_secs(10);
const GONE_AFTER: Duration = Duration::from_secs(25);

pub struct Live {
    events: broadcast::Sender<String>,
    /// Name → device and how many sockets it has open.
    devices: Mutex<BTreeMap<String, (Device, usize)>>,
}

impl Default for Live {
    fn default() -> Self {
        Self { events: broadcast::channel(256).0, devices: Mutex::default() }
    }
}

impl Live {
    pub fn send(&self, event: Value) {
        // An error only means nobody is listening.
        let _ = self.events.send(event.to_string());
    }

    pub fn devices(&self) -> Vec<Device> {
        self.devices.lock().expect("devices lock").values().map(|entry| entry.0.clone()).collect()
    }

    fn connected(&self, name: &str, role: &str) {
        let mut devices = self.devices.lock().expect("devices lock");
        let entry = devices.entry(name.into()).or_insert_with(|| {
            (Device { name: name.into(), role: role.into(), online: true, last_seen: Utc::now() }, 0)
        });
        entry.0 = Device { name: name.into(), role: role.into(), online: true, last_seen: Utc::now() };
        entry.1 += 1;
        drop(devices);
        self.send(json!({ "type": "devices.updated", "devices": self.devices() }));
    }

    fn disconnected(&self, name: &str, last_seen: chrono::DateTime<Utc>) {
        if let Some((device, sockets)) = self.devices.lock().expect("devices lock").get_mut(name) {
            *sockets = sockets.saturating_sub(1);
            device.online = *sockets > 0;
            device.last_seen = last_seen;
        }
        self.send(json!({ "type": "devices.updated", "devices": self.devices() }));
    }
}

#[derive(Deserialize)]
pub struct Who {
    name: Option<String>,
    role: Option<String>,
}

/// `GET /ws?name=Omar&role=waiter`
pub async fn connect(State(app): State<App>, Query(who): Query<Who>, upgrade: WebSocketUpgrade) -> Response {
    let short = |text: Option<String>, default: &str| {
        text.filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| default.into())
            .chars()
            .take(40)
            .collect::<String>()
    };
    let (name, role) = (short(who.name, "Unnamed phone"), short(who.role, "unknown"));
    upgrade.on_upgrade(async move |socket| {
        app.live.connected(&name, &role);
        let last_seen = talk(&app, socket).await;
        app.live.disconnected(&name, last_seen);
    })
}

async fn talk(app: &App, mut socket: WebSocket) -> chrono::DateTime<Utc> {
    let mut events = app.live.events.subscribe();
    let mut ping = tokio::time::interval(PING_EVERY);
    let mut heard = (Instant::now(), Utc::now());
    let hello = json!({ "type": "hello", "version": env!("CARGO_PKG_VERSION") });
    if socket.send(Message::text(hello.to_string())).await.is_err() {
        return heard.1;
    }
    loop {
        let sent = tokio::select! {
            event = events.recv() => match event {
                Ok(text) => socket.send(Message::text(text)).await,
                // This phone was too slow and missed events: tell it to load everything again.
                Err(RecvError::Lagged(_)) => socket.send(Message::text(json!({ "type": "refresh" }).to_string())).await,
                Err(RecvError::Closed) => break,
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => { heard = (Instant::now(), Utc::now()); Ok(()) }
            },
            _ = ping.tick() => {
                if heard.0.elapsed() > GONE_AFTER { break; }
                socket.send(Message::Ping(Default::default())).await
            }
        };
        if sent.is_err() {
            break;
        }
    }
    heard.1
}
