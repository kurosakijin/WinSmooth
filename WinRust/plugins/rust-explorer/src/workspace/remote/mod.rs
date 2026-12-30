mod ftp;
#[cfg(test)] mod tests;
mod window;


use std::{
    fs::{self, File}, io::{Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs}, path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use ssh2::{CheckResult, HashType, KnownHostFileKind, OpenFlags, OpenType, Session, Sftp};
use zeroize::Zeroizing;
use windows_sys::Win32::Foundation::HWND;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) fn address(owner: HWND, text: &str) -> bool {
    if !text.split_once("://").is_some_and(|(scheme,_)| matches!(scheme.to_ascii_lowercase().as_str(), "ftp" | "sftp")) { return false; }
    if Server::parse(text).is_err() {
        crate::warn(owner, "Use sftp://user@host/folder or ftp://host/folder. Enter passwords only at sign-in.");
        return true;
    }
    open(owner, text);
    true
}

pub(crate) fn open(owner: HWND, text: &str) {
    let local = crate::cur_dir();
    let local = if local.is_dir() { local } else {
        std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads")
    };
    unsafe { window::show(owner, text, local); }
}

struct Server { ssh: bool, host: String, port: u16, user: String, path: String }

impl Server {
    fn parse(text: &str) -> Result<Self> {
        let (scheme, tail) = text.trim().split_once("://").ok_or("Enter sftp://host or ftp://host")?;
        let ssh = match scheme.to_ascii_lowercase().as_str() {
            "sftp" => true, "ftp" => false, _ => return Err("Only FTP and SFTP are supported".into()),
        };
        let (auth, path) = tail.split_once('/').unwrap_or((tail,""));
        let (user, addr) = auth.split_once('@').unwrap_or(("",auth));
        if user.encode_utf16().count() > 512 || text.chars().any(char::is_control) || user.contains([':', '\\', '%']) || path.contains('\\') {
            return Err("Use a username only. Enter passwords in the sign-in window.".into());
        }
        let (host, port) = if let Some(v) = addr.strip_prefix('[') {
            let (host, suffix) = v.split_once(']').ok_or("Invalid IPv6 address")?;
            host.parse::<std::net::Ipv6Addr>()?;
            (host, if suffix.is_empty() { None } else { Some(suffix.strip_prefix(':').ok_or("Invalid port")?) })
        } else {
            let (host, port) = addr.split_once(':').map_or((addr,None), |(h,p)| (h, Some(p)));
            if host.is_empty() || !host.chars().all(|c| c.is_alphanumeric() || ".-_".contains(c)) {
                return Err("Enter a server name or address".into());
            }
            (host, port)
        };
        let port = port.map(str::parse).transpose()?.unwrap_or(if ssh { 22 } else { 21 });
        if port == 0 { return Err("Invalid port".into()); }
        let mut dir = String::from("/");
        for part in path.split('/').filter(|s| !s.is_empty()) {
            if !valid(part) { return Err("Invalid directory name".into()); }
            dir = join(&dir, part);
        }
        if ssh && !tail.contains('/') { dir = ".".into(); }
        Ok(Self { ssh, host: host.into(), port, user: user.into(), path: dir })
    }
}

struct Login { user: String, pass: Zeroizing<String> }

struct Entry { name: String, dir: bool, size: Option<u64> }
impl Entry {
    fn new(name: &str, dir: bool, size: Option<u64>) -> Option<Self> {
        valid(name).then(|| Self { name: name.into(), dir, size })
    }
}

fn valid(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !name.is_empty() && !name.ends_with(['.',' ']) && !name.contains(['/', '\\', ':','*','?','"','<','>','|'])
        && !name.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        && !matches!(stem.as_str(), "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$")
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4 && stem.ends_with(['0','1','2','3','4','5','6','7','8','9','¹','²','³']))
}
fn join(dir: &str, name: &str) -> String { format!("{}/{name}", dir.trim_end_matches('/')) }
fn unique() -> u128 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() }

fn socket(addr: SocketAddr) -> Result<TcpStream> {
    let s = TcpStream::connect_timeout(&addr, Duration::from_secs(8))?;
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    s.set_nodelay(true)?;
    Ok(s)
}

enum Remote { Ftp(ftp::Ftp), Ssh(Sftp) }
impl Remote {
    fn connect(server: &Server, login: Login, confirm: impl FnOnce(String) -> bool) -> Result<(Self,String)> {
        let tcp = (server.host.as_str(), server.port).to_socket_addrs()?.take(6)
            .find_map(|addr| socket(addr).ok()).ok_or("Could not connect to this server")?;
        if !server.ssh {
            return Ok((Self::Ftp(ftp::Ftp::login(tcp, &login.user, &login.pass)?),server.path.clone()));
        }
        let mut session = Session::new()?;
        session.set_timeout(20_000);
        session.set_tcp_stream(tcp);
        session.handshake()?;
        let mut keys = session.known_hosts()?;
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let file = PathBuf::from(home).join(".ssh/known_hosts");
            if file.try_exists()? { keys.read_file(&file, KnownHostFileKind::OpenSSH)?; }
        }
        let (key, _) = session.host_key().ok_or("Missing SSH host key")?;
        match keys.check_port(&server.host, server.port, key) {
            CheckResult::Match => {}
            CheckResult::NotFound => {
                let bytes = session.host_key_hash(HashType::Sha256).ok_or("No host key fingerprint")?;
                let fingerprint = bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":");
                if !confirm(fingerprint) { return Err("Unknown host key declined".into()); }
            }
            _ => return Err("SSH host key mismatch. Connection refused.".into()),
        }
        if login.pass.is_empty() { session.userauth_agent(&login.user)?; }
        else { session.userauth_password(&login.user, &login.pass)?; }
        let files = session.sftp()?;
        let path = files.realpath(Path::new(&server.path))?.to_str().ok_or("Non UTF-8 path")?.replace('\\', "/");
        if !path.starts_with('/') { return Err("Invalid SFTP root".into()); }
        Ok((Self::Ssh(files), path))
    }

    fn list(&mut self, path: &str) -> Result<Vec<Entry>> {
        let mut items = match self {
            Self::Ftp(ftp) => ftp.list(path)?,
            Self::Ssh(client) => {
                let mut handle = client.opendir(Path::new(path))?;
                let mut items = Vec::new();
                loop {
                    let (name, attr) = match handle.readdir() {
                        Ok(v) => v,
                        Err(e) if e.code() == ssh2::ErrorCode::Session(-16) => break,
                        Err(e) => return Err(e.into()),
                    };
                    if !attr.is_dir() && !attr.is_file() { continue; }
                    if let Some(row) = name.to_str().and_then(|s| Entry::new(s,attr.is_dir(),attr.size)) {
                        if items.len() == 100_000 { return Err("Directory listing too large".into()); }
                        items.push(row);
                    }
                }
                items
            }
        };
        items.sort_by_cached_key(|item| (!item.dir, item.name.to_lowercase()));
        Ok(items)
    }

    fn download(&mut self, dir: &str, entry: &Entry, local: &Path, progress: &Progress) -> Result<()> {
        if entry.dir || !valid(&entry.name) { return Err("Select a valid file".into()); }
        let dest = local.join(&entry.name);
        if dest.try_exists()? { return Err("A local file with this name already exists".into()); }
        let tmp = local.join(format!(".winsmooth-{:032x}.part", unique()));
        let mut file = File::create_new(&tmp)?;
        let path = join(dir, &entry.name);
        let result = match self {
            Self::Ssh(client) => client.open(Path::new(&path)).map_err(Into::into).and_then(|mut f| progress.copy(&mut f,&mut file,entry.size)),
            Self::Ftp(ftp) => ftp.get(&path, |s| progress.copy(s,&mut file,entry.size)),
        }.and_then(|_| Ok(file.sync_all()?));
        drop(file);
        let result = result.and_then(|_| {
            use std::os::windows::ffi::OsStrExt;
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
            if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(wide(&tmp).as_ptr(),wide(&dest).as_ptr()) } == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        });
        if result.is_err() { let _ = fs::remove_file(tmp); }
        result
    }

    fn upload(&mut self, dir: &str, local: &Path, progress: &Progress) -> Result<()> {
        let name = local.file_name().and_then(|s| s.to_str()).filter(|s| valid(s)).ok_or("Invalid file name")?;
        let path = join(dir,name);
        let mut file = File::open(local)?;
        let size = Some(file.metadata()?.len());
        match self {
            Self::Ssh(sftp) => {
                let p = Path::new(&path);
                let mut dest = sftp.open_mode(p, OpenFlags::WRITE | OpenFlags::EXCLUSIVE, 0o600, OpenType::File)?;
                let copied = progress.copy(&mut file,&mut dest,size);
                let finished = copied.and(dest.close().map_err(Into::into));
                if finished.is_err() { let _ = sftp.unlink(p); }
                finished
            }
            Self::Ftp(ftp) => {
                if ftp.list(dir)?.iter().any(|e| e.name.eq_ignore_ascii_case(name)) { return Err("Remote name already exists".into()); }
                ftp.put(dir, &path, |s| progress.copy(&mut file,s,size))
            }
        }
    }
}

#[derive(Default)]
struct Progress { cancel: AtomicBool, bytes: AtomicU64 }
impl Progress {
    fn copy(&self, reader: &mut impl Read, writer: &mut impl Write, expected: Option<u64>) -> Result<()> {
        let mut buf = vec![0;128*1024];
        let mut bytes = 0;
        loop {
            if self.cancel.load(Relaxed) { return Err("Transfer cancelled".into()); }
            let count = reader.read(&mut buf)?;
            if count == 0 { break; }
            bytes += count as u64;
            if expected.is_some_and(|n| bytes > n) { return Err("Source size changed".into()); }
            writer.write_all(&buf[..count])?;
            self.bytes.store(bytes,Relaxed);
        }
        if expected.is_some_and(|n| bytes != n) { return Err("Incomplete transfer".into()); }
        Ok(())
    }
}
