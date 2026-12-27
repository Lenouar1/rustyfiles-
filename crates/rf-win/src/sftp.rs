//! SFTP browsing is disabled in the offline build. Addresses still parse so the rest of the app
//! can tell a remote path from a local one; every transfer fails without opening a socket.

use std::path::{Path, PathBuf};

use rf_core::Entry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SftpUrl {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    /// Always starts with '/', no trailing '/' except for the root.
    pub path: String,
}

pub fn is_sftp(p: &Path) -> bool {
    p.to_str().is_some_and(|s| s.len() > 7 && s.as_bytes()[..7].eq_ignore_ascii_case(b"sftp://"))
}

impl SftpUrl {
    pub fn parse(s: &str) -> Option<SftpUrl> {
        let s = s.replace('\\', "/");
        let rest = s.get(..7).filter(|p| p.eq_ignore_ascii_case("sftp://")).map(|_| &s[7..])?;
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (user, hostport) = match authority.rfind('@') {
            Some(i) => (authority[..i].split(':').next().filter(|u| !u.is_empty()).map(str::to_string), &authority[i + 1..]),
            None => (None, authority),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, p.parse().ok()?),
            _ => (hostport, 22),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() {
            return None;
        }
        let mut path = path.to_string();
        while path.contains("//") {
            path = path.replace("//", "/");
        }
        while path.len() > 1 && path.ends_with('/') {
            path.pop();
        }
        Some(SftpUrl { host: host.to_string(), port, user, path })
    }

    /// The user signed in as: the address's, or the login's name as OpenSSH takes it.
    pub fn user_name(&self) -> String {
        self.user.clone().or_else(|| std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok()).unwrap_or_default()
    }

    /// What one connection is kept and asked about under: `user@host:port`.
    pub fn target(&self) -> String {
        format!("{}@{}:{}", self.user_name(), self.host, self.port)
    }
}

/// What the user has to answer before a server can be listed. Carried in a listing's error text ([`Question::encode`]), the way an
/// archive's password question is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// The server's key is not in known_hosts: trust it ([`trust`]) or not. `fingerprint` is SHA-256, as `ssh` prints it.
    UnknownKey { target: String, algorithm: String, fingerprint: String },
    /// No key was taken: a password for `target`, `wrong` when the one typed was refused. `keys`: one of the user's keys was
    /// offered and refused (without, the user has none the app could offer: what the question says is not the same).
    Password { target: String, wrong: bool, keys: bool },
}

const MARK: &str = "\u{1}sftp:";

impl Question {
    pub fn encode(&self) -> String {
        match self {
            Question::UnknownKey { target, algorithm, fingerprint } => format!("{MARK}key\n{target}\n{algorithm}\n{fingerprint}"),
            Question::Password { target, wrong, keys } => format!("{MARK}pw{}{}\n{target}", u8::from(*wrong), u8::from(*keys)),
        }
    }

    /// The question a listing's error text carries, if it carries one.
    pub fn decode(error: &str) -> Option<Question> {
        let rest = error.strip_prefix(MARK)?;
        let mut lines = rest.split('\n');
        match lines.next()? {
            "key" => Some(Question::UnknownKey {
                target: lines.next()?.to_string(),
                algorithm: lines.next()?.to_string(),
                fingerprint: lines.next()?.to_string(),
            }),
            kind @ ("pw00" | "pw01" | "pw10" | "pw11") => Some(Question::Password {
                target: lines.next()?.to_string(),
                wrong: kind.as_bytes()[2] == b'1',
                keys: kind.as_bytes()[3] == b'1',
            }),
            _ => None,
        }
    }
}

fn offline() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, "offline build: SFTP is disabled")
}

/// The password the user typed for `target`. Offline: ignored.
pub fn set_password(_target: &str, _password: String) {}

/// The user trusts the key `target` showed. Offline: refused.
pub fn trust(_target: &str, _fingerprint: &str) -> std::io::Result<()> {
    Err(offline())
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\') || (cfg!(windows) && c == ':'))
}

/// Whether a server's name can be a file's name on this PC as it is.
#[cfg(not(windows))]
pub fn local_name_ok(name: &str) -> bool {
    safe_name(name)
}

#[cfg(windows)]
pub fn local_name_ok(name: &str) -> bool {
    safe_name(name)
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        && !rf_core::rename::is_device_name(name)
}

pub fn list(_url: &str) -> std::io::Result<Vec<Entry>> {
    Err(offline())
}

pub fn delete(_url: &str, _is_dir: bool) -> std::io::Result<()> {
    Err(offline())
}

pub fn rename(_url: &str, _new_name: &str) -> std::io::Result<()> {
    Err(offline())
}

/// Whether `a` and `b` are on the same server, as the same user: a move between them can be done on the server.
pub fn same_server(a: &str, b: &str) -> bool {
    matches!((SftpUrl::parse(a), SftpUrl::parse(b)), (Some(a), Some(b)) if a.target() == b.target())
}

pub fn move_into(_urls: &[String], _dir_url: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn make_dir(_dir_url: &str, _name: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn new_file(_dir_url: &str, _name: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn download(url: &str, dest: &Path) -> std::io::Result<()> {
    download_into(url, false, dest.parent().unwrap_or(dest)).map(|_| ())
}

pub fn download_into(url: &str, is_dir: bool, dest_dir: &Path) -> std::io::Result<PathBuf> {
    download_checked(url, is_dir, dest_dir, &|| false).map(|f| f.path)
}

/// What [`download_checked`] made, and the server paths inside it that did not come down (#1716).
pub struct Fetched {
    pub path: PathBuf,
    pub left_out: Vec<String>,
}

pub fn download_checked(_url: &str, _is_dir: bool, _dest_dir: &Path, _stop: &dyn Fn() -> bool) -> std::io::Result<Fetched> {
    Err(offline())
}

pub fn upload(_local: &Path, _dir_url: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn upload_tree(local: &Path, dir_url: &str) -> std::io::Result<()> {
    upload_tree_as(local, dir_url, &local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

pub fn upload_tree_as(_local: &Path, _dir_url: &str, _name: &str) -> std::io::Result<()> {
    Err(offline())
}

/// A link can take FTP or SFTP outside the selected folder or back into it (#6853). Send the rest
/// of the tree, then report the incomplete upload so a move keeps the originals.
#[derive(Default)]
pub(crate) struct SkippedLinks {
    first: Option<PathBuf>,
    count: usize,
}

impl SkippedLinks {
    pub(crate) fn include(&mut self, entry: &std::fs::DirEntry) -> std::io::Result<bool> {
        if !entry.file_type()?.is_symlink() {
            return Ok(true);
        }
        self.first.get_or_insert_with(|| entry.path());
        self.count += 1;
        Ok(false)
    }

    pub(crate) fn finish(self) -> std::io::Result<()> {
        let Some(first) = self.first else { return Ok(()) };
        let message = if self.count == 1 {
            crate::tr::tr("Yükleme tamamlanamadı. Bir bağlantı atlandı ({path})").to_string()
        } else {
            crate::tr::tr("Yükleme tamamlanamadı. {count} bağlantı atlandı, ilki {path}").replace("{count}", &self.count.to_string())
        };
        Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, message.replace("{path}", &first.to_string_lossy())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_urls() {
        let u = SftpUrl::parse("sftp://me@example.com:2222/home/me/").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.user.as_deref(), u.path.as_str()), ("example.com", 2222, Some("me"), "/home/me"));
        assert!(is_sftp(Path::new("SFTP://h/x")));
        assert!(!is_sftp(Path::new(r"C:\Öğrenci")));
        assert!(same_server("sftp://me@h/a", "sftp://me@h/b"));
    }

    #[test]
    #[cfg(windows)]
    fn a_name_windows_would_read_otherwise_is_not_downloaded_as_it_is() {
        for ok in ["readme.txt", ".profile", "console.log", "COM10", "nul-ish.txt", "a b"] {
            assert!(local_name_ok(ok), "{ok}");
        }
        for bad in ["COM¹", "lpt³.txt", "CONIN$", "conout$.log", "CON", "con.txt", "NUL", "aux.tar.gz", "COM1", "lpt9.log", "a.", "a ", "a?b", "a*", "x|y", "..."] {
            assert!(!local_name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn transfers_are_refused_without_a_connection() {
        assert!(list("sftp://example.com/").is_err());
        assert!(trust("me@example.com:22", "SHA256:x").is_err());
    }
}
