//! Windows Credential Manager storage and native IMAP-over-Schannel-TLS client.
//! Passwords stay in Windows Vault on this PC only; they are never written to disk by Smooth.
use schannel::schannel_cred::{Direction, SchannelCred};
use schannel::tls_stream::{Builder as TlsBuilder, TlsStream};
use smooth_core::mail::{
    build_rfc5322_message, clean_header_value, decode_mime_words, encode_base64, extract_body_detail, imap_quote,
    parse_from, parse_headers, parse_recipients, parse_rfc2822_date, Account, MailBlock, MailDetail, MailItem, Provider,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use windows::core::PWSTR;
use windows::Win32::Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};

const TIMEOUT: Duration = Duration::from_secs(12);
const VAULT_PREFIX: &str = "Smooth:mail:";

fn target_wide(account_id: &str) -> Vec<u16> {
    format!("{VAULT_PREFIX}{account_id}").encode_utf16().chain(std::iter::once(0)).collect()
}

/// Saves a mailbox password in Windows Credential Manager (local machine only).
pub fn vault_save(account_id: &str, email: &str, password: &str) -> Result<(), String> {
    let mut target = target_wide(account_id);
    let mut user: Vec<u16> = email.encode_utf16().chain(std::iter::once(0)).collect();
    let mut blob = password.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0) }.map_err(|e| format!("Could not save password to Windows vault: {e}"))
}

/// Reads a mailbox password from Windows Credential Manager.
pub fn vault_load(account_id: &str) -> Option<String> {
    let target = target_wide(account_id);
    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(windows::core::PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut ptr).ok()?;
        let cred = &*ptr;
        let bytes = std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize).to_vec();
        CredFree(ptr as _);
        String::from_utf8(bytes).ok()
    }
}

/// Removes a mailbox password from Windows Credential Manager.
pub fn vault_delete(account_id: &str) {
    let target = target_wide(account_id);
    unsafe {
        let _ = CredDeleteW(windows::core::PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None);
    }
}

enum Stream {
    Tls(TlsStream<TcpStream>),
    Plain(TcpStream),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tls(s) => s.read(buf),
            Stream::Plain(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tls(s) => s.write(buf),
            Stream::Plain(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Stream::Tls(s) => s.flush(),
            Stream::Plain(s) => s.flush(),
        }
    }
}

struct Imap {
    reader: BufReader<Stream>,
    tag: u32,
}

impl Imap {
    fn connect(acct: &Account) -> Result<Self, String> {
        let is_loopback = acct.host == "127.0.0.1" || acct.host.eq_ignore_ascii_case("localhost");
        if !acct.tls && !is_loopback {
            return Err("Unencrypted IMAP is only allowed for localhost (Proton Bridge).".into());
        }
        let addr = format!("{}:{}", acct.host, acct.port)
            .to_socket_addrs()
            .map_err(|_| format!("Could not resolve {}", acct.host))?
            .next()
            .ok_or_else(|| format!("Could not resolve {}", acct.host))?;
        let tcp = TcpStream::connect_timeout(&addr, TIMEOUT)
            .map_err(|e| format!("Could not reach {}:{}: {e}", acct.host, acct.port))?;
        let _ = tcp.set_read_timeout(Some(TIMEOUT));
        let _ = tcp.set_write_timeout(Some(TIMEOUT));

        let stream = if acct.tls {
            let cred = SchannelCred::builder()
                .acquire(Direction::Outbound)
                .map_err(|e| format!("TLS setup failed: {e}"))?;
            let tls = TlsBuilder::new()
                .domain(&acct.host)
                .connect(cred, tcp)
                .map_err(|e| format!("TLS handshake failed with {}: {e}", acct.host))?;
            Stream::Tls(tls)
        } else {
            Stream::Plain(tcp)
        };

        let mut imap = Self { reader: BufReader::new(stream), tag: 0 };
        let greeting = imap.read_line()?;
        if !greeting.starts_with("* OK") && !greeting.starts_with("* PREAUTH") {
            return Err("Unexpected IMAP server greeting.".into());
        }
        Ok(imap)
    }

    fn read_line(&mut self) -> Result<String, String> {
        let mut buf = Vec::new();
        let n = self.reader.read_until(b'\n', &mut buf).map_err(|e| format!("Connection error: {e}"))?;
        if n == 0 {
            return Err("Connection closed by server.".into());
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn read_exact_bytes(&mut self, len: usize) -> Result<Vec<u8>, String> {
        let cap = len.min(2 << 20);
        let mut buf = vec![0u8; cap];
        self.reader.read_exact(&mut buf).map_err(|e| format!("Connection error: {e}"))?;
        if len > cap {
            let mut left = len - cap;
            let mut sink = [0u8; 4096];
            while left > 0 {
                let take = left.min(sink.len());
                self.reader.read_exact(&mut sink[..take]).map_err(|e| format!("Connection error: {e}"))?;
                left -= take;
            }
        }
        Ok(buf)
    }

    fn send_cmd(&mut self, cmd: &str) -> Result<(String, Vec<(String, Vec<u8>)>), String> {
        self.tag += 1;
        let tag = format!("A{:04}", self.tag);
        let line = format!("{tag} {cmd}\r\n");
        let w = self.reader.get_mut();
        w.write_all(line.as_bytes()).map_err(|e| format!("Write failed: {e}"))?;
        w.flush().map_err(|e| format!("Flush failed: {e}"))?;

        let mut records: Vec<(String, Vec<u8>)> = Vec::new();
        loop {
            let resp = self.read_line()?;
            if let Some(rest) = resp.strip_prefix(&tag) {
                let status = rest.trim();
                if status.starts_with("OK") {
                    return Ok((status.to_string(), records));
                }
                return Err(status.to_string());
            }
            let literal = parse_literal_len(&resp);
            let data = if let Some(n) = literal {
                let bytes = self.read_exact_bytes(n)?;
                // Consume trailing line after the literal (closing `)` or extra flags).
                let _ = self.read_line();
                bytes
            } else {
                vec![]
            };
            records.push((resp, data));
        }
    }

    fn login(&mut self, acct: &Account, password: &str) -> Result<(), String> {
        let cmd = format!("LOGIN {} {}", imap_quote(&acct.email), imap_quote(password));
        self.send_cmd(&cmd).map(|_| ()).map_err(|e| friendly_login_error(acct.provider, &e))
    }

    fn logout(&mut self) {
        let _ = self.send_cmd("LOGOUT");
    }
}

fn parse_literal_len(line: &str) -> Option<usize> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let body = trimmed.strip_suffix('}')?;
    let idx = body.rfind('{')?;
    body[idx + 1..].parse::<usize>().ok()
}

fn friendly_login_error(provider: Provider, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if provider == Provider::Outlook && (lower.contains("auth") || lower.contains("login failed") || lower.contains("basic")) {
        return "Microsoft blocks basic IMAP passwords on Outlook/Hotmail. OAuth2 is required.".into();
    }
    if provider == Provider::Gmail && (lower.contains("application-specific") || lower.contains("invalid credentials") || lower.contains("web login")) {
        return "Google rejected the password. Make sure 2-Step Verification is on and use a 16-letter App Password.".into();
    }
    if lower.contains("invalid credentials") || lower.contains("authentication failed") || lower.contains("login failed") {
        return "Sign-in failed. Check your email address and app password.".into();
    }
    format!("Sign-in failed: {raw}")
}

fn parse_uid_between(line: &str) -> Option<u32> {
    let upper = line.to_ascii_uppercase();
    let idx = upper.find("UID ")?;
    let rest = &upper[idx + 4..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn is_unread(line: &str) -> bool {
    let upper = line.to_ascii_uppercase();
    if let Some(fidx) = upper.find("FLAGS (") {
        if let Some(end) = upper[fidx..].find(')') {
            let flags = &upper[fidx + 7..fidx + end];
            return !flags.contains(r"\SEEN");
        }
    }
    true
}

/// Tests IMAP connectivity and credentials for a mailbox.
pub fn test_login(acct: &Account, password: &str) -> Result<(), String> {
    let mut imap = Imap::connect(acct)?;
    imap.login(acct, password)?;
    let _ = imap.send_cmd("SELECT INBOX");
    imap.logout();
    Ok(())
}

/// Fetches the latest `limit` messages from `INBOX`.
pub fn fetch_inbox(acct: &Account, password: &str, limit: usize) -> Result<Vec<MailItem>, String> {
    let mut imap = Imap::connect(acct)?;
    imap.login(acct, password)?;
    imap.send_cmd("SELECT INBOX")?;
    let (_, search_lines) = imap.send_cmd("UID SEARCH ALL")?;
    let mut uids: Vec<u32> = Vec::new();
    for (line, _) in search_lines {
        if let Some(rest) = line.strip_prefix("* SEARCH") {
            for tok in rest.split_whitespace() {
                if let Ok(u) = tok.parse::<u32>() {
                    uids.push(u);
                }
            }
        }
    }
    if uids.is_empty() {
        imap.logout();
        return Ok(vec![]);
    }
    uids.sort_unstable();
    let take_from = uids.len().saturating_sub(limit);
    let range = uids[take_from..].iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let fetch_cmd = format!("UID FETCH {range} (UID FLAGS BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])");
    let (_, records) = imap.send_cmd(&fetch_cmd)?;
    imap.logout();

    let mut items = Vec::new();
    for (line, data) in records {
        if data.is_empty() {
            continue;
        }
        let Some(uid) = parse_uid_between(&line) else { continue };
        let hdr_text = String::from_utf8_lossy(&data);
        let headers = parse_headers(&hdr_text);
        let get = |k: &str| headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
        let (from_name, from_addr) = parse_from(get("from"));
        let subject = decode_mime_words(get("subject"));
        let date_raw = get("date").to_string();
        let timestamp = parse_rfc2822_date(&date_raw);
        let unread = is_unread(&line);
        items.push(MailItem {
            id: format!("{}:{}", acct.id, uid),
            uid,
            account_id: acct.id.clone(),
            from_name,
            from_addr,
            subject: if subject.trim().is_empty() { "(No subject)".into() } else { subject },
            date_raw,
            timestamp,
            unread,
        });
    }
    items.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| b.uid.cmp(&a.uid)));
    Ok(items)
}

/// Fetches structured body blocks and metadata of a message by UID (uses `BODY.PEEK[]` so it won't mark as read).
pub fn fetch_body(acct: &Account, password: &str, uid: u32) -> Result<MailDetail, String> {
    let mut imap = Imap::connect(acct)?;
    imap.login(acct, password)?;
    imap.send_cmd("SELECT INBOX")?;
    let (_, records) = imap.send_cmd(&format!("UID FETCH {uid} BODY.PEEK[]"))?;
    imap.logout();
    let raw = records
        .into_iter()
        .find(|(_, d)| !d.is_empty())
        .map(|(_, d)| String::from_utf8_lossy(&d).into_owned())
        .unwrap_or_default();
    let mut detail = extract_body_detail(&raw);
    if detail.blocks.is_empty() && detail.plain.trim().is_empty() {
        detail.blocks.push(MailBlock::Paragraph("(Empty message)".into()));
        detail.plain = "(Empty message)".into();
    }
    Ok(detail)
}

fn is_loopback_host(host: &str) -> bool {
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "::1"
}

fn tls_wrap(host: &str, tcp: TcpStream) -> Result<TlsStream<TcpStream>, String> {
    let cred = SchannelCred::builder()
        .acquire(Direction::Outbound)
        .map_err(|e| format!("TLS setup failed: {e}"))?;
    TlsBuilder::new()
        .domain(host)
        .connect(cred, tcp)
        .map_err(|e| format!("TLS handshake failed with {host}: {e}"))
}

fn read_smtp_response(reader: &mut BufReader<Stream>) -> Result<(u16, String), String> {
    let mut code = 0u16;
    loop {
        let mut buf = Vec::new();
        let n = reader.read_until(b'\n', &mut buf).map_err(|e| format!("SMTP read failed: {e}"))?;
        if n == 0 {
            return Err("SMTP server closed connection.".into());
        }
        let line = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
        if line.len() >= 3 {
            if let Ok(c) = line[..3].parse::<u16>() {
                code = c;
            }
        }
        let more = line.as_bytes().get(3) == Some(&b'-');
        if !more {
            return Ok((code, line));
        }
    }
}

fn smtp_cmd(reader: &mut BufReader<Stream>, cmd: &str, expect: u16) -> Result<String, String> {
    let wire = format!("{cmd}\r\n");
    let w = reader.get_mut();
    w.write_all(wire.as_bytes()).map_err(|e| format!("SMTP write failed: {e}"))?;
    w.flush().map_err(|e| format!("SMTP flush failed: {e}"))?;
    let (code, line) = read_smtp_response(reader)?;
    if code == expect {
        Ok(line)
    } else {
        Err(format!("SMTP error ({code}): {line}"))
    }
}

/// Sends a plain-text UTF-8 email over SMTP with implicit TLS (465), STARTTLS (587),
/// or plain loopback (Proton Mail Bridge on 127.0.0.1:1025).
pub fn send_mail(
    acct: &Account,
    password: &str,
    to: &str,
    subject: &str,
    body: &str,
    in_reply_to: &str,
) -> Result<(), String> {
    let recipients = parse_recipients(to);
    if recipients.is_empty() {
        return Err("Enter at least one valid recipient email address.".into());
    }
    let from = clean_header_value(&acct.email);
    let (host, port, implicit_tls) = acct.smtp_endpoint();
    let loopback = is_loopback_host(&host);

    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|_| format!("Could not resolve {host}"))?
        .next()
        .ok_or_else(|| format!("Could not resolve {host}"))?;
    let tcp = TcpStream::connect_timeout(&addr, TIMEOUT)
        .map_err(|e| format!("Could not reach {host}:{port}: {e}"))?;
    let _ = tcp.set_read_timeout(Some(TIMEOUT));
    let _ = tcp.set_write_timeout(Some(TIMEOUT));

    let stream = if implicit_tls {
        Stream::Tls(tls_wrap(&host, tcp)?)
    } else {
        Stream::Plain(tcp)
    };
    let mut reader = BufReader::new(stream);
    let (greet_code, greet_line) = read_smtp_response(&mut reader)?;
    if greet_code != 220 {
        return Err(format!("Unexpected SMTP greeting ({greet_code}): {greet_line}"));
    }

    smtp_cmd(&mut reader, "EHLO smooth.local", 250)?;

    // Upgrade plaintext connection with STARTTLS unless talking to localhost (Proton Bridge).
    if !implicit_tls && !loopback {
        smtp_cmd(&mut reader, "STARTTLS", 220)?;
        let inner = reader.into_inner();
        let plain_tcp = match inner {
            Stream::Plain(t) => t,
            Stream::Tls(_) => unreachable!(),
        };
        let tls = tls_wrap(&host, plain_tcp)?;
        reader = BufReader::new(Stream::Tls(tls));
        smtp_cmd(&mut reader, "EHLO smooth.local", 250)?;
    }

    smtp_cmd(&mut reader, "AUTH LOGIN", 334)?;
    smtp_cmd(&mut reader, &encode_base64(from.as_bytes()), 334)?;
    smtp_cmd(&mut reader, &encode_base64(password.as_bytes()), 235)
        .map_err(|_| "SMTP sign-in failed. Check your app password.".to_string())?;

    smtp_cmd(&mut reader, &format!("MAIL FROM:<{from}>"), 250)?;
    for rcpt in &recipients {
        smtp_cmd(&mut reader, &format!("RCPT TO:<{rcpt}>"), 250)?;
    }
    smtp_cmd(&mut reader, "DATA", 354)?;

    let message = build_rfc5322_message(&from, &recipients.join(", "), subject, body, in_reply_to);
    let w = reader.get_mut();
    w.write_all(message.as_bytes()).map_err(|e| format!("SMTP write failed: {e}"))?;
    w.write_all(b".\r\n").map_err(|e| format!("SMTP end-of-data failed: {e}"))?;
    w.flush().map_err(|e| format!("SMTP flush failed: {e}"))?;
    let (data_code, data_line) = read_smtp_response(&mut reader)?;
    if data_code != 250 {
        return Err(format!("Server rejected message ({data_code}): {data_line}"));
    }
    let _ = smtp_cmd(&mut reader, "QUIT", 221);
    Ok(())
}

/// Marks a message read or unread on the server.
pub fn set_seen(acct: &Account, password: &str, uid: u32, seen: bool) -> Result<(), String> {
    let mut imap = Imap::connect(acct)?;
    imap.login(acct, password)?;
    imap.send_cmd("SELECT INBOX")?;
    let op = if seen { "+FLAGS.SILENT" } else { "-FLAGS.SILENT" };
    imap.send_cmd(&format!(r"UID STORE {uid} {op} (\Seen)"))?;
    imap.logout();
    Ok(())
}

/// Deletes a message by UID (`\Deleted` + `EXPUNGE`).
pub fn delete_message(acct: &Account, password: &str, uid: u32) -> Result<(), String> {
    let mut imap = Imap::connect(acct)?;
    imap.login(acct, password)?;
    imap.send_cmd("SELECT INBOX")?;
    imap.send_cmd(&format!(r"UID STORE {uid} +FLAGS.SILENT (\Deleted)"))?;
    imap.send_cmd("EXPUNGE")?;
    imap.logout();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_imap_literals_and_flags() {
        assert_eq!(parse_literal_len("* 12 FETCH (UID 445 FLAGS (\\Seen) BODY[HEADER.FIELDS (FROM SUBJECT DATE)] {128}\r\n"), Some(128));
        assert_eq!(parse_uid_between("* 12 FETCH (UID 445 FLAGS (\\Seen))\r\n"), Some(445));
        assert!(!is_unread("* 12 FETCH (UID 445 FLAGS (\\Seen))\r\n"));
        assert!(is_unread("* 12 FETCH (UID 445 FLAGS ())\r\n"));
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(!is_loopback_host("smtp.gmail.com"));
    }
}
