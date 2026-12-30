use super::{Entry, Result, socket};
use std::{io::{BufReader, BufRead, Read, Write}, net::{SocketAddr, TcpStream}};

pub(super) struct Ftp(BufReader<TcpStream>);

fn line(reader: &mut impl BufRead) -> Result<String> {
    let mut s = String::new();
    reader.take(16_384).read_line(&mut s)?;
    if !s.ends_with('\n') { return Err("Incomplete FTP reply".into()); }
    s.pop();
    if s.ends_with('\r') { s.pop(); }
    Ok(s)
}

impl Ftp {
    pub(super) fn login(stream: TcpStream, user: &str, pass: &str) -> Result<Self> {
        let mut ftp = Self(BufReader::new(stream));
        ftp.reply(&[220])?;
        if ftp.command("USER", user, &[230,331])?.0 == 331 {
            ftp.command("PASS", pass, &[230])?;
        }
        ftp.command("TYPE", "I", &[200])?;
        Ok(ftp)
    }

    fn reply(&mut self, allowed: &[u16]) -> Result<(u16, String)> {
        let mut s = line(&mut self.0)?;
        let code = s.get(..3).ok_or("Invalid FTP reply")?.parse::<u16>()?;
        if s.as_bytes().get(3) == Some(&b'-') {
            let end = format!("{code} ");
            for _ in 0..256 {
                s = line(&mut self.0)?;
                if s.starts_with(&end) { break; }
            }
            if !s.starts_with(&end) { return Err("Invalid FTP multiline reply".into()); }
        }
        if !allowed.contains(&code) {
            return Err(format!("FTP {code} · {}", match code {
                530 => "Sign-in failed", 550 => "Unavailable path or permission denied",
                425 | 426 => "Data connection failed", _ => "Server refused the request",
            }).into());
        }
        Ok((code, s))
    }

    fn command(&mut self, verb: &str, value: &str, allowed: &[u16]) -> Result<(u16,String)> {
        if value.contains(['\r','\n','\0']) { return Err("Invalid FTP parameter".into()); }
        let stream = self.0.get_mut();
        stream.write_all(verb.as_bytes())?;
        if !value.is_empty() {
            stream.write_all(b" ")?;
            stream.write_all(value.as_bytes())?;
        }
        stream.write_all(b"\r\n")?;
        self.reply(allowed)
    }

    fn passive(&mut self) -> Result<TcpStream> {
        let (code, s) = self.command("EPSV", "", &[229,500,501,502,504,522])?;
        let peer = self.0.get_ref().peer_addr()?;
        let response = if code == 229 { s } else { self.command("PASV", "", &[227])?.1 };
        let port = passive_port(code == 229, &response).ok_or("Invalid passive port")?;
        socket(SocketAddr::new(peer.ip(), port))
    }

    fn listing(&mut self, path: &str, machine: bool) -> Result<Option<Vec<Entry>>> {
        let mut data = BufReader::new(self.passive()?);
        let (code, _) = self.command(if machine { "MLSD" } else { "LIST" }, path, &[125,150,500,501,502,504])?;
        if code >= 500 { return Ok(None); }
        let mut rows = Vec::new();
        let mut bytes = 0;
        while !data.fill_buf()?.is_empty() {
            let s = line(&mut data)?;
            bytes += s.len() + 1;
            if bytes > 16 * 1024 * 1024 { return Err("Directory listing too large".into()); }
            if let Some(e) = parse(&s, machine) { rows.push(e); }
        }
        self.reply(&[226,250])?;
        Ok(Some(rows))
    }

    pub(super) fn list(&mut self, path: &str) -> Result<Vec<Entry>> {
        if let Some(rows) = self.listing(path, true)? { return Ok(rows); }
        self.listing(path, false)?.ok_or_else(|| "Server does not support directory listing".into())
    }

    pub(super) fn get(&mut self, path: &str, write: impl FnOnce(&mut TcpStream) -> Result<()>) -> Result<()> {
        let mut stream = self.passive()?;
        self.command("RETR", path, &[125,150])?;
        write(&mut stream)?;
        drop(stream);
        self.reply(&[226,250])?;
        Ok(())
    }

    pub(super) fn put(&mut self, dir: &str, path: &str, send: impl FnOnce(&mut TcpStream) -> Result<()>) -> Result<()> {
        let tmp = super::join(dir, &format!(".winsmooth-{:032x}.part", super::unique()));
        let mut stream = self.passive()?;
        self.command("STOR", &tmp, &[125,150])?;
        let sent = send(&mut stream);
        drop(stream);
        let finished = self.reply(&[226,250]);
        let result = sent.and(finished).and_then(|_| {
            if self.list(dir)?.iter().any(|row| super::join(dir, &row.name).eq_ignore_ascii_case(path)) {
                return Err("Destination already exists".into());
            }
            self.command("RNFR", &tmp, &[350])?;
            self.command("RNTO", path, &[250])?;
            Ok(())
        });
        if result.is_err() { let _ = self.command("DELE", &tmp, &[250]); }
        result
    }
}

fn passive_port(epsv: bool, text: &str) -> Option<u16> {
    let part = text.split_once('(')?.1.split_once(')')?.0;
    let port = if epsv {
        let sep = part.chars().next()?;
        part.strip_prefix(&sep.to_string().repeat(3))?.strip_suffix(sep)?.parse().ok()?
    } else {
        let [_,_,_,_,a,b]: [u8;6] = part.split(',').map(|v| v.trim().parse()).collect::<std::result::Result<Vec<_>,_>>().ok()?.try_into().ok()?;
        u16::from_be_bytes([a,b])
    };
    (port >= 1024).then_some(port)
}

fn parse(s: &str, machine: bool) -> Option<Entry> {
    if machine {
        let (facts, name) = s.split_once(' ')?;
        let mut dir = None;
        let mut size = None;
        for f in facts.to_ascii_lowercase().split(';') {
            match f.split_once('=') {
                Some(("type","file")) => dir = Some(false),
                Some(("type","dir")) => dir = Some(true),
                Some(("size",v)) => size = v.parse().ok(),
                _ => {}
            }
        }
        return Entry::new(name, dir?, size);
    }
    let unix = s.starts_with(['d','-']);
    if !unix && !s.starts_with(|c: char| c.is_ascii_digit()) { return None; }
    let mut rest = s;
    let mut size = None;
    let mut dir = s.starts_with('d');
    for i in 0..if unix { 8 } else { 3 } {
        let (word, tail) = rest.split_once(char::is_whitespace)?;
        if unix && i == 4 { size = word.parse().ok(); }
        if !unix && i == 2 { dir = word == "<DIR>"; size = word.parse().ok(); }
        rest = tail.trim_start();
    }
    Entry::new(rest, dir, size)
}

#[test]
fn replies_and_names() {
    assert_eq!(passive_port(true, "229 (|||51234|)"), Some(51234));
    assert_eq!(passive_port(false, "227 (1,2,3,4,200,2)"), Some(51202));
    assert_eq!(passive_port(true, "229 (|||22|)"), None);
    assert_eq!(parse("type=file;size=5; a b.txt", true).unwrap().size, Some(5));
    assert!(parse("type=cdir; .", true).is_none());
    assert_eq!(parse("-rw-r--r-- 1 u g 70 Jan 3 12:30 a b", false).unwrap().name, "a b");
    assert!(parse("03-14-24  01:10PM  <DIR>  a b", false).unwrap().dir);
}
