use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::{Client, Url};
use stardisplay_core::layout::{Layout, LayoutError};

const REPOSITORY: &str = "https://raw.githubusercontent.com/StarDisplayLayouts/layouts/HEAD/";
const USER_AGENT: &str = "star-display";
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_SIZE: usize = 16 << 20;

#[derive(Debug, thiserror::Error)]
enum DownloadError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error("the layout is too large")]
    TooLarge,
    #[error("the layout is not text")]
    NotText(#[from] std::string::FromUtf8Error),
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

#[derive(Debug, Clone)]
pub struct Layouts {
    own: PathBuf,
    downloaded: PathBuf,
    repository: Url,
}

fn file_name(rom_name: &str) -> Option<String> {
    let forbidden = |c: char| c.is_control() || "/\\:".contains(c);
    let usable = !rom_name.is_empty() && !rom_name.contains(forbidden);
    usable.then(|| format!("{rom_name}.jsml"))
}

pub fn read(path: &Path) -> Result<Layout, String> {
    let failed = |error: &dyn std::fmt::Display| format!("{} cannot be loaded: {error}", path.display());
    let text = fs::read_to_string(path).map_err(|error| failed(&error))?;
    Layout::parse(&text).map_err(|error| failed(&error))
}

pub fn write(path: &Path, layout: &Layout) -> Result<(), String> {
    let mut layout = layout.clone();
    layout.trim();
    let result = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| replace(path, &layout.to_jsml()));
    result.map_err(|error| format!("{} cannot be saved: {error}", path.display()))
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(format!(".{}.part", std::process::id()));
    fs::write(&unfinished, text)?;
    fs::rename(unfinished, path)
}

fn read_if_present(path: &Path) -> Option<Result<Layout, String>> {
    path.exists().then(|| read(path))
}

impl Layouts {
    pub fn new(data: &Path) -> Self {
        Self {
            own: data.join("layouts"),
            downloaded: data.join("downloaded-layouts"),
            repository: Url::parse(REPOSITORY).expect("the address is valid"),
        }
    }

    pub fn own_folder(&self) -> &Path {
        &self.own
    }

    pub fn own_path(&self, rom_name: &str) -> Option<PathBuf> {
        Some(self.own.join(file_name(rom_name)?))
    }

    pub fn load(&self, rom_name: &str) -> Result<Option<Layout>, String> {
        let Some(name) = file_name(rom_name) else { return Ok(None) };
        let own = read_if_present(&self.own.join(&name));
        own.or_else(|| read_if_present(&self.downloaded.join(&name))).transpose()
    }

    pub fn load_downloaded(&self, rom_name: &str) -> Option<Layout> {
        read(&self.downloaded.join(file_name(rom_name)?)).ok()
    }

    pub async fn download(self, rom_name: String) -> Option<Layout> {
        let name = file_name(&rom_name)?;
        let (text, layout) = match self.fetch(&name).await {
            Ok(Some(found)) => found,
            Ok(None) => return None,
            Err(error) => {
                eprintln!("downloading {name}: {error}");
                return None;
            }
        };
        let save = move || self.save(&name, &text).inspect_err(|error| eprintln!("saving {name}: {error}"));
        let _ = tokio::task::spawn_blocking(save).await;
        Some(layout)
    }

    async fn fetch(&self, name: &str) -> Result<Option<(String, Layout)>, DownloadError> {
        let mut url = self.repository.clone();
        url.path_segments_mut().expect("the address has a path").pop_if_empty().push(name);
        let client = Client::builder().user_agent(USER_AGENT).timeout(TIMEOUT).build()?;
        let mut response = client.get(url).send().await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        response = response.error_for_status()?;
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            data.extend_from_slice(&chunk);
            if data.len() > MAX_SIZE {
                return Err(DownloadError::TooLarge);
            }
        }
        let text = String::from_utf8(data)?;
        let layout = Layout::parse(&text)?;
        Ok(Some((text, layout)))
    }

    fn save(&self, name: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.downloaded)?;
        replace(&self.downloaded.join(name), text)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let count = COUNT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("stardisplay-test-{}-{count}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn jsml(stars_shown: u8) -> String {
        Layout { stars_shown, ..Layout::default() }.to_jsml()
    }

    fn serve(status: &'static str, body: String) -> (Url, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/layouts/", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let length = body.len();
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}").unwrap();
            String::from_utf8(request).unwrap()
        });
        (Url::parse(&url).unwrap(), server)
    }

    #[test]
    fn a_rom_name_cannot_leave_the_folder() {
        for name in ["", "../secret", "/etc/passwd", "..\\secret", "C:secret", "a/b", "a\0b"] {
            assert_eq!(file_name(name), None, "{name:?}");
        }
        for name in ["..", "SM64 King Bob-omb", "MARIO'S TURN!"] {
            let path = Path::new("/data").join(file_name(name).unwrap());
            assert_eq!(path.parent(), Some(Path::new("/data")), "{name:?}");
        }
    }

    #[test]
    fn the_users_own_layout_comes_first() {
        let folder = Folder::new();
        let layouts = Layouts::new(&folder.0);
        assert_eq!(layouts.load("ASA"), Ok(None));
        layouts.save("ASA.jsml", &jsml(5)).unwrap();
        assert_eq!(layouts.load("ASA").unwrap().unwrap().stars_shown, 5);
        fs::create_dir_all(&layouts.own).unwrap();
        fs::write(layouts.own.join("ASA.jsml"), jsml(6)).unwrap();
        assert_eq!(layouts.load("ASA").unwrap().unwrap().stars_shown, 6);
        fs::write(layouts.own.join("ASA.jsml"), "{").unwrap();
        assert!(layouts.load("ASA").is_err());
        assert_eq!(layouts.load_downloaded("ASA").unwrap().stars_shown, 5);
    }

    #[test]
    fn saved_layouts_have_no_blank_lines_at_the_end() {
        let folder = Folder::new();
        let path = folder.0.join("new folder/a.jsml");
        let mut layout = Layout::default();
        layout.prepare_for_edit();
        write(&path, &layout).unwrap();
        assert_eq!(read(&path), Ok(Layout::default()));
        assert!(write(Path::new("/dev/null/a.jsml"), &layout).is_err());
    }

    #[tokio::test]
    async fn a_download_is_kept_and_tells_nothing_about_the_user() {
        let folder = Folder::new();
        let mut layouts = Layouts::new(&folder.0);
        let (url, server) = serve("200 OK", jsml(5));
        layouts.repository = url;
        let layout = layouts.clone().download("Build#3313 V0.3 100%?".to_owned()).await.unwrap();
        assert_eq!(layout.stars_shown, 5);
        assert_eq!(layouts.load("Build#3313 V0.3 100%?"), Ok(Some(layout)));
        assert_eq!(fs::read_dir(&layouts.downloaded).unwrap().count(), 1);
        assert!(!layouts.own.exists());

        let request = server.join().unwrap().to_ascii_lowercase();
        let mut lines: Vec<_> = request.lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(lines.remove(0), "get /layouts/build%233313%20v0.3%20100%25%3f.jsml http/1.1");
        lines.retain(|line| !line.starts_with("host: 127.0.0.1"));
        lines.sort();
        assert_eq!(lines, ["accept: */*", "user-agent: star-display"]);
    }

    #[tokio::test]
    async fn a_bad_answer_is_not_kept() {
        for (status, body) in [("404 Not Found", jsml(5)), ("500 Oops", jsml(5)), ("200 OK", "<html>".to_owned())] {
            let folder = Folder::new();
            let mut layouts = Layouts::new(&folder.0);
            (layouts.repository, _) = serve(status, body);
            assert_eq!(layouts.clone().download("ASA".to_owned()).await, None, "{status}");
            assert!(!layouts.downloaded.exists());
        }
    }
}
