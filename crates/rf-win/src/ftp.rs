//! FTP browsing is disabled in the offline build. Addresses still parse so the rest of the app
//! can tell a remote path from a local one; every transfer fails without opening WinINet.

use std::path::Path;

use rf_core::Entry;

const FTP_PORT: u16 = 21;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtpUrl {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
    /// Always starts with '/', no trailing '/' except for the root.
    pub path: String,
}

pub fn is_ftp(p: &Path) -> bool {
    p.to_str().is_some_and(|s| s.len() > 6 && s.as_bytes()[..6].eq_ignore_ascii_case(b"ftp://"))
}

/// An FTP or SFTP server's location: one that is not on this PC's disks, whose items Windows' own file calls cannot reach.
pub fn is_remote(p: &Path) -> bool {
    is_ftp(p) || crate::sftp::is_sftp(p)
}

impl FtpUrl {
    pub fn parse(s: &str) -> Option<FtpUrl> {
        let s = s.replace('\\', "/");
        let rest = s.get(..6).filter(|p| p.eq_ignore_ascii_case("ftp://")).map(|_| &s[6..])?;
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (cred, hostport) = match authority.rfind('@') {
            Some(i) => (Some(&authority[..i]), &authority[i + 1..]),
            None => (None, authority),
        };
        let (user, pass) = match cred {
            Some(c) => match c.split_once(':') {
                Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
                None => (Some(c.to_string()), None),
            },
            None => (None, None),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => (h, p.parse().ok()?),
            _ => (hostport, FTP_PORT),
        };
        if host.is_empty() {
            return None;
        }
        let mut path = path.replace("//", "/");
        while path.len() > 1 && path.ends_with('/') {
            path.pop();
        }
        Some(FtpUrl { host: host.to_string(), port, user, pass, path })
    }

    fn server(&self) -> String {
        if self.port == FTP_PORT { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }
}

fn offline() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, "offline build: FTP is disabled")
}

/// Signs in with `user` and `password` from now on. Offline: the login is ignored.
pub fn set_login(_url: &str, _user: String, _password: String) {}

/// A server wants a login before its folder can be listed (issues 2149, 4785). Carried in the listing's error text, as an SFTP
/// server's question is; the address stays out of it, for it can hold a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub url: String,
    pub server: String,
    /// The name in the address: only the password is asked for.
    pub user: Option<String>,
    /// The server's answer to a password that was sent, when there was one.
    pub refused: Option<String>,
}

const MARK: &str = "\u{1}ftp:";

impl Question {
    /// The question the error text of the listing of `url` carries, if it carries one.
    pub fn decode(error: &str, url: &str) -> Option<Question> {
        let refused = match error.strip_prefix(MARK)?.split_once('\n')? {
            ("wrong", answer) => Some(answer.to_string()),
            _ => None,
        };
        let u = FtpUrl::parse(url)?;
        Some(Question { url: url.to_string(), server: u.server(), user: u.user, refused })
    }
}

pub fn list(_url: &str) -> std::io::Result<Vec<Entry>> {
    Err(offline())
}

pub fn list_or_ask(url: &str) -> std::io::Result<Vec<Entry>> {
    list(url)
}

/// The address of `name` inside the directory at `dir_url`, with slashes whatever `dir_url` had (`Path::join` adds backslashes).
pub fn child_url(dir_url: &str, name: &str) -> String {
    format!("{}/{name}", dir_url.replace('\\', "/").trim_end_matches('/'))
}

pub fn delete(_url: &str, _is_dir: bool) -> std::io::Result<()> {
    Err(offline())
}

pub fn rename(_url: &str, _new_name: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn make_dir(_dir_url: &str, _name: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn download(_url: &str, _dest: &Path) -> std::io::Result<()> {
    Err(offline())
}

pub fn download_into(_url: &str, _is_dir: bool, _dest_dir: &Path) -> std::io::Result<std::path::PathBuf> {
    Err(offline())
}

pub(crate) fn download_checked(url: &str, is_dir: bool, dest_dir: &Path) -> std::io::Result<crate::sftp::Fetched> {
    download_into(url, is_dir, dest_dir).map(|path| crate::sftp::Fetched { path, left_out: Vec::new() })
}

pub fn upload(_local: &Path, _dir_url: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn upload_tree(_local: &Path, _dir_url: &str) -> std::io::Result<()> {
    Err(offline())
}

pub fn upload_tree_as(_local: &Path, _dir_url: &str, _name: &str) -> std::io::Result<()> {
    Err(offline())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_urls() {
        let u = FtpUrl::parse("ftp://user:pw@example.com:2121/pub/dir/").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.user.as_deref(), u.pass.as_deref(), u.path.as_str()), ("example.com", 2121, Some("user"), Some("pw"), "/pub/dir"));
        let u = FtpUrl::parse(r"ftp://example.com\pub\x").unwrap();
        assert_eq!((u.port, u.path.as_str(), u.user), (21, "/pub/x", None));
        assert_eq!(FtpUrl::parse("ftp://h").unwrap().path, "/");
        assert!(FtpUrl::parse("http://h").is_none());
        assert!(is_ftp(Path::new("FTP://h/x")));
        assert!(!is_ftp(Path::new(r"C:\Öğrenci")));
        assert!(!is_ftp(Path::new(r"C:\aaç")));
    }

    #[test]
    fn a_question_leaves_the_password_out_of_its_text() {
        let q = Question::decode(&format!("{MARK}ask\n"), "ftp://me@h:2121/a").unwrap();
        assert_eq!((q.server.as_str(), q.user.as_deref(), q.refused), ("h:2121", Some("me"), None));
        let q = Question::decode(&format!("{MARK}wrong\n530 No"), "ftp://h/a").unwrap();
        assert_eq!((q.server.as_str(), q.user, q.refused.as_deref()), ("h", None, Some("530 No")));
        assert_eq!(Question::decode("FTP: 530 No", "ftp://h/a"), None);
    }

    #[test]
    fn transfers_are_refused_without_a_connection() {
        assert!(list("ftp://example.com/").is_err());
        assert!(download("ftp://example.com/a", Path::new("a")).is_err());
    }
}
