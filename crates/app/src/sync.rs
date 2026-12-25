use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use reqwest::header::{COOKIE, SET_COOKIE};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};
use serde::Deserialize;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::sleep;

const POLL_SECONDS: &str = "10";
const TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const FIRST_DELAY: Duration = Duration::from_secs(1);
const LONGEST_DELAY: Duration = Duration::from_secs(60);
const MAX_REPLY: usize = 16 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub server: String,
    pub port: String,
    pub password: String,
    pub category: String,
}

impl Default for Address {
    fn default() -> Self {
        let [server, port, category] = ["127.0.0.1", "25565", "Category"].map(str::to_owned);
        Self { server, port, password: String::new(), category }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Outside,
    Joining,
    Inside,
    Disconnected(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum RoomEvent {
    Joined,
    Refused(String),
    Received(Vec<u8>),
}

#[derive(Debug, thiserror::Error)]
enum SyncError {
    #[error("{}", root_cause(.0))]
    Http(#[from] reqwest::Error),
    #[error("the address is not valid")]
    Address,
    #[error("the password is wrong")]
    Password,
    #[error("the server answered with {0}")]
    Status(StatusCode),
    #[error("this is not a Star Display server")]
    NotAServer,
    #[error("the server does not know this player any more")]
    LoggedOut,
    #[error("the server reports: {0}")]
    Reported(String),
}

fn root_cause(error: &reqwest::Error) -> String {
    let mut cause: &dyn std::error::Error = error;
    while let Some(source) = cause.source() {
        cause = source;
    }
    cause.to_string()
}

pub struct Room {
    events: mpsc::UnboundedReceiver<RoomEvent>,
    outbox: watch::Sender<Vec<u8>>,
    status: watch::Sender<Status>,
    task: Option<JoinHandle<()>>,
}

impl Room {
    pub fn join(runtime: &Handle, address: Address, status: watch::Sender<Status>) -> Self {
        status.send_replace(Status::Joining);
        let (event_sender, events) = mpsc::unbounded_channel();
        let (outbox, files) = watch::channel(Vec::new());
        let task = runtime.spawn(stay(address, event_sender, files, status.clone()));
        Self { events, outbox, status, task: Some(task) }
    }

    pub fn send(&self, file: &[u8]) {
        self.outbox.send_replace(file.to_vec());
    }

    pub async fn next(&mut self) -> RoomEvent {
        match self.events.recv().await {
            Some(event) => event,
            None => std::future::pending().await,
        }
    }

    #[cfg(test)]
    pub fn fake() -> (Self, mpsc::UnboundedSender<RoomEvent>, watch::Receiver<Vec<u8>>) {
        let (sender, events) = mpsc::unbounded_channel();
        let (outbox, files) = watch::channel(Vec::new());
        (Self { events, outbox, status: watch::channel(Status::Inside).0, task: None }, sender, files)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
        self.status.send_replace(Status::Outside);
    }
}

async fn stay(
    address: Address,
    events: mpsc::UnboundedSender<RoomEvent>,
    files: watch::Receiver<Vec<u8>>,
    status: watch::Sender<Status>,
) {
    let link = match Link::login(address).await {
        Ok(link) => link,
        Err(error) => {
            let _ = events.send(RoomEvent::Refused(format!("Failed to login: {error}")));
            return;
        }
    };
    status.send_replace(Status::Inside);
    let _ = events.send(RoomEvent::Joined);
    tokio::join!(link.receive(&events, &status), link.send(files));
}

#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    events: Vec<Event>,
    timeout: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Event {
    timestamp: u64,
    data: String,
}

struct Link {
    client: Client,
    server: Url,
    address: Address,
    token: Mutex<String>,
}

fn token(reply: &Response) -> Option<String> {
    let cookies = reply.headers().get_all(SET_COOKIE).iter().filter_map(|cookie| cookie.to_str().ok());
    let mut tokens = cookies.filter_map(|cookie| cookie.split(';').next()?.trim().strip_prefix("Auth="));
    tokens.next_back().map(str::to_owned)
}

impl Link {
    async fn login(address: Address) -> Result<Self, SyncError> {
        let server = Url::parse(&format!("http://{}:{}/", address.server.trim(), address.port.trim()));
        let server = server.ok().filter(|url| url.path() == "/").ok_or(SyncError::Address)?;
        let client =
            Client::builder().redirect(Policy::none()).connect_timeout(CONNECT_TIMEOUT).timeout(TIMEOUT).build()?;
        let link = Self { client, server, address, token: Mutex::default() };
        link.renew().await?;
        Ok(link)
    }

    fn url(&self, path: &str) -> Url {
        self.server.join(path).expect("the path is valid")
    }

    fn set_token(&self, token: String) {
        *self.token.lock().unwrap_or_else(PoisonError::into_inner) = token;
    }

    async fn renew(&self) -> Result<(), SyncError> {
        let reply = self.client.post(self.url("sd/login")).form(&[("password", &self.address.password)]).send().await?;
        match (reply.status(), token(&reply)) {
            (StatusCode::FORBIDDEN, _) => Err(SyncError::Password),
            (status, _) if !status.is_success() => Err(SyncError::Status(status)),
            (_, None) => Err(SyncError::NotAServer),
            (_, Some(token)) => {
                self.set_token(token);
                Ok(())
            }
        }
    }

    async fn request(&self, request: RequestBuilder) -> Result<Response, SyncError> {
        let cookie = format!("Auth={}", self.token.lock().unwrap_or_else(PoisonError::into_inner));
        let reply = request.header(COOKIE, cookie).send().await?;
        let status = reply.status();
        if status.is_redirection() {
            self.renew().await?;
            return Err(SyncError::LoggedOut);
        }
        if !status.is_success() {
            return Err(SyncError::Status(status));
        }
        if let Some(token) = token(&reply) {
            self.set_token(token);
        }
        Ok(reply)
    }

    async fn poll(&self, since: Option<u64>) -> Result<Vec<Event>, SyncError> {
        let mut url = self.url("sd/longpoll");
        url.query_pairs_mut().append_pair("timeout", POLL_SECONDS).append_pair("category", &self.address.category);
        if let Some(since) = since {
            url.query_pairs_mut().append_pair("since_time", &since.to_string());
        }
        let mut reply = self.request(self.client.get(url)).await?;
        let mut data = Vec::new();
        while let Some(chunk) = reply.chunk().await? {
            data.extend_from_slice(&chunk);
            if data.len() > MAX_REPLY {
                return Err(SyncError::NotAServer);
            }
        }
        let reply: Reply = serde_json::from_slice(&data).map_err(|_| SyncError::NotAServer)?;
        match reply {
            Reply { error: Some(error), .. } => Err(SyncError::Reported(error)),
            Reply { timeout: None, events, .. } if events.is_empty() => Err(SyncError::NotAServer),
            Reply { events, .. } => Ok(events),
        }
    }

    async fn receive(&self, sender: &mpsc::UnboundedSender<RoomEvent>, status: &watch::Sender<Status>) {
        let mut since = None;
        let mut latest = 0;
        let mut delay = FIRST_DELAY;
        loop {
            match self.poll(since).await {
                Ok(events) => {
                    delay = FIRST_DELAY;
                    status.send_if_modified(|status| std::mem::replace(status, Status::Inside) != Status::Inside);
                    for event in events {
                        latest = latest.max(event.timestamp);
                        if let Ok(file) = BASE64_STANDARD.decode(&event.data) {
                            let _ = sender.send(RoomEvent::Received(file));
                        }
                    }
                    since = Some(latest);
                }
                Err(error) => {
                    status.send_replace(Status::Disconnected(error.to_string()));
                    sleep(delay).await;
                    delay = (delay * 2).min(LONGEST_DELAY);
                }
            }
        }
    }

    async fn send(&self, mut files: watch::Receiver<Vec<u8>>) {
        while files.changed().await.is_ok() {
            let mut delay = FIRST_DELAY;
            loop {
                let file = BASE64_STANDARD.encode(files.borrow_and_update().as_slice());
                let request = self.client.post(self.url("sd/post")).form(&[(&self.address.category, file)]);
                if self.request(request).await.is_ok() {
                    break;
                }
                sleep(delay).await;
                delay = (delay * 2).min(LONGEST_DELAY);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::time::timeout;

    use super::*;

    struct Server(TcpListener);

    struct Request {
        stream: TcpStream,
        text: String,
    }

    impl Request {
        async fn answer(mut self, status: &str, cookie: Option<&str>, body: &str) {
            let cookie = cookie.map(|token| format!("Set-Cookie: Auth={token}; HttpOnly\r\n")).unwrap_or_default();
            let length = body.len();
            let head = format!("HTTP/1.1 {status}\r\n{cookie}Content-Length: {length}\r\nConnection: close\r\n\r\n");
            self.stream.write_all((head + body).as_bytes()).await.unwrap();
        }
    }

    impl Server {
        async fn start() -> (Self, Address) {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port().to_string();
            let address =
                Address { port, password: "a&b".to_owned(), category: "my stars".to_owned(), ..Address::default() };
            (Self(listener), address)
        }

        async fn next(&self, start: &str) -> Request {
            let (mut stream, _) = timeout(Duration::from_secs(5), self.0.accept()).await.unwrap().unwrap();
            let mut data = Vec::new();
            loop {
                let text = String::from_utf8_lossy(&data);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|line| line.to_lowercase().strip_prefix("content-length: ")?.parse().ok());
                    if body.len() >= length.unwrap_or(0) {
                        break;
                    }
                }
                assert_ne!(stream.read_buf(&mut data).await.unwrap(), 0);
            }
            let text = String::from_utf8(data).unwrap();
            assert!(text.starts_with(start), "expected {start}, got {text}");
            Request { stream, text }
        }
    }

    fn event(timestamp: u64, data: &str) -> String {
        format!(r#"{{"events":[{{"timestamp":{timestamp},"category":"my stars","data":"{data}","id":"x"}}]}}"#)
    }

    const POLL: &str = "GET /sd/longpoll?timeout=10&category=my+stars";

    #[tokio::test]
    async fn the_protocol_of_the_csharp_client_is_spoken() {
        let (server, address) = Server::start().await;
        let (status, watched) = watch::channel(Status::Outside);
        let mut room = Room::join(&Handle::current(), address, status);
        let login = server.next("POST /sd/login ").await;
        assert!(login.text.ends_with("\r\n\r\npassword=a%26b"));
        login.answer("200 OK", Some("one"), "").await;
        assert_eq!(room.next().await, RoomEvent::Joined);

        let poll = server.next(&format!("{POLL} ")).await;
        assert!(poll.text.contains("cookie: Auth=one\r\n"));
        poll.answer("200 OK", Some("two"), r#"{"timeout":"no events before timeout","timestamp":1}"#).await;
        let poll = server.next(&format!("{POLL}&since_time=0 ")).await;
        assert!(poll.text.contains("cookie: Auth=two\r\n"));
        poll.answer("200 OK", None, &event(77, "AQI=")).await;
        assert_eq!(room.next().await, RoomEvent::Received(vec![1, 2]));
        assert_eq!(*watched.borrow(), Status::Inside);

        let _poll = server.next(&format!("{POLL}&since_time=77 ")).await;
        room.send(&[0xfb, 0xff]);
        let post = server.next("POST /sd/post ").await;
        assert!(post.text.contains("cookie: Auth=two\r\n"));
        assert!(post.text.ends_with("\r\n\r\nmy+stars=%2B%2F8%3D"));
        drop(room);
        assert_eq!(*watched.borrow(), Status::Outside);
    }

    #[tokio::test]
    async fn an_expired_login_is_renewed() {
        let (server, address) = Server::start().await;
        let mut room = Room::join(&Handle::current(), address, watch::channel(Status::Outside).0);
        server.next("POST /sd/login ").await.answer("200 OK", Some("one"), "").await;
        room.next().await;
        server.next(POLL).await.answer("307 Temporary Redirect", None, "").await;
        server.next("POST /sd/login ").await.answer("200 OK", Some("new"), "").await;
        let poll = server.next(POLL).await;
        assert!(poll.text.contains("cookie: Auth=new\r\n"));
        poll.answer("200 OK", None, &event(5, "AQ==")).await;
        assert_eq!(room.next().await, RoomEvent::Received(vec![1]));
    }

    #[tokio::test]
    async fn a_lost_connection_is_shown_and_retried() {
        let (server, address) = Server::start().await;
        let (status, mut watched) = watch::channel(Status::Outside);
        let mut room = Room::join(&Handle::current(), address, status);
        server.next("POST /sd/login ").await.answer("200 OK", Some("one"), "").await;
        room.next().await;
        server.next(POLL).await.answer("502 Bad Gateway", None, "").await;
        watched.wait_for(|status| matches!(status, Status::Disconnected(why) if why.contains("502"))).await.unwrap();
        server.next(POLL).await.answer("200 OK", None, &event(5, "AQ==")).await;
        assert_eq!(room.next().await, RoomEvent::Received(vec![1]));
        assert_eq!(*watched.borrow(), Status::Inside);
    }

    #[tokio::test]
    async fn a_failed_login_says_why() {
        for (reply, cookie, why) in [
            ("403 Forbidden", None, "Failed to login: the password is wrong"),
            ("200 OK", None, "Failed to login: this is not a Star Display server"),
            ("404 Not Found", Some("x"), "Failed to login: the server answered with 404 Not Found"),
        ] {
            let (server, address) = Server::start().await;
            let mut room = Room::join(&Handle::current(), address, watch::channel(Status::Outside).0);
            server.next("POST /sd/login ").await.answer(reply, cookie, "").await;
            assert_eq!(room.next().await, RoomEvent::Refused(why.to_owned()));
        }
        let address = Address { server: "a/b".to_owned(), ..Address::default() };
        let mut room = Room::join(&Handle::current(), address, watch::channel(Status::Outside).0);
        assert_eq!(room.next().await, RoomEvent::Refused("Failed to login: the address is not valid".to_owned()));
    }
}
