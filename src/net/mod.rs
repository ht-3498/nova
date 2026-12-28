use std::collections::HashSet;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug, Clone, Copy)]
pub struct PageSummary {
    pub tab_index: usize,
    pub status: u16,
    pub card_count: u8,
}

#[derive(Debug, Clone)]
pub struct AdBlocker {
    blocked_hosts: HashSet<&'static str>,
}

impl Default for AdBlocker {
    fn default() -> Self {
        let mut blocked_hosts = HashSet::new();
        blocked_hosts.insert("doubleclick.net");
        blocked_hosts.insert("googlesyndication.com");
        blocked_hosts.insert("googletagmanager.com");
        blocked_hosts.insert("google-analytics.com");
        Self { blocked_hosts }
    }
}

impl AdBlocker {
    pub fn is_blocked_url(&self, url: &str) -> bool {
        self.blocked_hosts.iter().any(|host| url.contains(host))
    }
}

pub enum NetCommand {
    Navigate { tab_index: usize, url: String },
}

pub enum NetEvent {
    Loaded(PageSummary),
    Error { tab_index: usize, _message: &'static str },
}

pub struct NetClient {
    cmd_tx: Sender<NetCommand>,
    pub event_rx: Receiver<NetEvent>,
}

impl NetClient {
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<NetCommand>();
        let (event_tx, event_rx) = mpsc::channel::<NetEvent>();
        let blocker = AdBlocker::default();

        thread::spawn(move || {
            while let Ok(NetCommand::Navigate { tab_index, url }) = cmd_rx.recv() {
                if blocker.is_blocked_url(&url) {
                    let _ = event_tx.send(NetEvent::Error {
                        tab_index,
                        _message: "blocked",
                    });
                    continue;
                }

                match fetch_page(tab_index, &url) {
                    Ok(summary) => {
                        let _ = event_tx.send(NetEvent::Loaded(summary));
                    }
                    Err(message) => {
                        let _ = event_tx.send(NetEvent::Error { tab_index, _message: message });
                    }
                }
            }
        });

        Self { cmd_tx, event_rx }
    }

    pub fn navigate(&self, tab_index: usize, url: impl Into<String>) {
        let _ = self.cmd_tx.send(NetCommand::Navigate {
            tab_index,
            url: url.into(),
        });
    }
}

fn fetch_page(tab_index: usize, url: &str) -> Result<PageSummary, &'static str> {
    let mut resp = ureq::get(url)
        .header("User-Agent", "NovaBrowser/0.2")
        .call()
        .map_err(|_| "request_failed")?;

    let status = resp.status().as_u16();
    let mut buf = Vec::with_capacity(16 * 1024);
    resp.body_mut()
        .as_reader()
        .take(64 * 1024)
        .read_to_end(&mut buf)
        .map_err(|_| "read_failed")?;

    let html = String::from_utf8_lossy(&buf);
    let link_hits = html.matches("<a ").count().min(23) as u8;
    let card_count = link_hits.saturating_add(1).clamp(1, 24);

    Ok(PageSummary {
        tab_index,
        status,
        card_count,
    })
}
