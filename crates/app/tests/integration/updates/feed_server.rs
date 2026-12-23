use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use omegaterm_engine::agents::rule_updates::SignedFile;
use omegaterm_engine::contract::shells::Platform;
use url::Url;

const FEED_PATH: &str = "/latest.json";
const PACKAGE_PATH: &str = "/package";
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(5);

#[derive(Default)]
struct Published {
    files: Mutex<HashMap<String, Vec<u8>>>,
    feed_requests: AtomicUsize,
    finished_answers: AtomicUsize,
    is_holding_back: AtomicBool,
}

pub struct FeedServer {
    address: SocketAddr,
    published: Arc<Published>,
}

impl FeedServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let published = Arc::new(Published::default());
        let answering = Arc::clone(&published);
        thread::spawn(move || answering.serve(&listener));
        Self { address, published }
    }

    pub fn feed(&self) -> Url {
        self.address_of(FEED_PATH)
    }

    pub fn publish(&self, version: &str, package: &SignedFile) {
        let entry = serde_json::json!({
            "url": self.address_of(PACKAGE_PATH),
            "signature": package.signature,
            "format": format_for_this_system(),
        });
        let feed = serde_json::json!({
            "version": version,
            "platforms": { "macos-aarch64": entry, "windows-x86_64": entry },
        });
        let mut files = self.published.files.lock().unwrap();
        files.insert(FEED_PATH.into(), feed.to_string().into_bytes());
        files.insert(PACKAGE_PATH.into(), package.contents.clone());
    }

    pub fn hold_back_answers(&self) {
        self.published.is_holding_back.store(true, Ordering::SeqCst);
    }

    pub fn let_answers_go(&self) {
        self.published
            .is_holding_back
            .store(false, Ordering::SeqCst);
    }

    pub fn finished_answers(&self) -> usize {
        self.published.finished_answers.load(Ordering::SeqCst)
    }

    pub fn feed_requests(&self) -> usize {
        self.published.feed_requests.load(Ordering::SeqCst)
    }

    fn address_of(&self, path: &str) -> Url {
        Url::parse(&format!("http://{}{path}", self.address)).unwrap()
    }
}

impl Published {
    fn serve(self: Arc<Self>, listener: &TcpListener) {
        for connection in listener.incoming().flatten() {
            let answering = Arc::clone(&self);
            thread::spawn(move || answering.answer(connection));
        }
    }

    fn answer(&self, mut connection: TcpStream) {
        let path = requested_path(&connection);
        if path == FEED_PATH {
            self.feed_requests.fetch_add(1, Ordering::SeqCst);
        }
        let contents = self.files.lock().unwrap().get(&path).cloned();
        let Some(contents) = contents else {
            let _ = connection.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            self.finished_answers.fetch_add(1, Ordering::SeqCst);
            return;
        };
        let length = contents.len();
        let head =
            format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
        let (first_half, second_half) = contents.split_at(length / 2);
        let _ = connection.set_nodelay(true);
        let _ = connection.write_all(&[head.as_bytes(), first_half].concat());
        while self.is_holding_back.load(Ordering::SeqCst) {
            thread::sleep(TIME_BETWEEN_LOOKS);
        }
        let _ = connection.write_all(second_half);
        self.finished_answers.fetch_add(1, Ordering::SeqCst);
    }
}

const fn format_for_this_system() -> &'static str {
    match Platform::current() {
        Platform::Mac => "app",
        Platform::Windows => "nsis",
    }
}

fn requested_path(connection: &TcpStream) -> String {
    let mut lines = BufReader::new(connection).lines().map_while(Result::ok);
    let request = lines.next().unwrap_or_default();
    lines.take_while(|line| !line.is_empty()).for_each(drop);
    request
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned()
}
