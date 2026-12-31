//! Pure mail models, provider presets, RFC 2047/MIME decoding, rich HTML-to-block rendering,
//! draft models, RFC 5322 message building, and IMAP/SMTP helpers.
//! No passwords are ever stored in `Account` or `Draft`; they live strictly in Windows Credential Manager.
use serde::{Deserialize, Serialize};

pub const GOOGLE_APP_PASSWORDS_URL: &str = "https://myaccount.google.com/apppasswords";
pub const GOOGLE_TWO_STEP_URL: &str = "https://myaccount.google.com/signinoptions/two-step-verification";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    Gmail,
    Icloud,
    Yahoo,
    Outlook,
    Fastmail,
    Orange,
    Free,
    Gmx,
    Zoho,
    Yandex,
    Proton,
    #[default]
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImapPreset {
    pub host: &'static str,
    pub port: u16,
    pub tls: bool,
    pub app_password_url: Option<&'static str>,
    pub two_fa_url: Option<&'static str>,
    pub note: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmtpPreset {
    pub host: &'static str,
    pub port: u16,
    pub implicit_tls: bool,
}

impl Provider {
    pub fn detect(email: &str) -> Self {
        let domain = email
            .trim()
            .rsplit_once('@')
            .map(|(_, d)| d.trim().to_ascii_lowercase())
            .unwrap_or_default();
        if domain.is_empty() {
            return Self::Custom;
        }
        match domain.as_str() {
            "gmail.com" | "googlemail.com" => Self::Gmail,
            "icloud.com" | "me.com" | "mac.com" => Self::Icloud,
            d if d == "ymail.com" || d == "rocketmail.com" || d.starts_with("yahoo.") => Self::Yahoo,
            d if d == "msn.com" || d.starts_with("outlook.") || d.starts_with("hotmail.") || d.starts_with("live.") => Self::Outlook,
            d if d == "fastmail.com" || d == "fastmail.fm" || d.ends_with(".fastmail.com") => Self::Fastmail,
            "orange.fr" | "wanadoo.fr" => Self::Orange,
            "free.fr" => Self::Free,
            d if d.starts_with("gmx.") => Self::Gmx,
            d if d == "zoho.com" || d == "zohomail.com" || d.starts_with("zoho.") => Self::Zoho,
            d if d.starts_with("yandex.") || d == "ya.ru" => Self::Yandex,
            "proton.me" | "protonmail.com" | "protonmail.ch" | "pm.me" => Self::Proton,
            _ => Self::Custom,
        }
    }

    pub fn preset(self) -> ImapPreset {
        match self {
            Self::Gmail => ImapPreset {
                host: "imap.gmail.com",
                port: 993,
                tls: true,
                app_password_url: Some(GOOGLE_APP_PASSWORDS_URL),
                two_fa_url: Some(GOOGLE_TWO_STEP_URL),
                note: "Requires 2-Step Verification and a 16-letter App Password.",
            },
            Self::Icloud => ImapPreset {
                host: "imap.mail.me.com",
                port: 993,
                tls: true,
                app_password_url: Some("https://account.apple.com/account/manage"),
                two_fa_url: None,
                note: "Use an app-specific password from account.apple.com.",
            },
            Self::Yahoo => ImapPreset {
                host: "imap.mail.yahoo.com",
                port: 993,
                tls: true,
                app_password_url: Some("https://login.yahoo.com/account/security"),
                two_fa_url: None,
                note: "Generate an app password in Yahoo Account Security.",
            },
            Self::Outlook => ImapPreset {
                host: "outlook.office365.com",
                port: 993,
                tls: true,
                app_password_url: None,
                two_fa_url: None,
                note: "Personal Outlook/Hotmail accounts require OAuth2; Microsoft blocks basic IMAP passwords.",
            },
            Self::Fastmail => ImapPreset {
                host: "imap.fastmail.com",
                port: 993,
                tls: true,
                app_password_url: Some("https://app.fastmail.com/settings/security/tokens"),
                two_fa_url: None,
                note: "Create an app password in Fastmail Privacy & Security.",
            },
            Self::Orange => ImapPreset {
                host: "imap.orange.fr",
                port: 993,
                tls: true,
                app_password_url: None,
                two_fa_url: None,
                note: "Use a dedicated mail client password from Orange settings.",
            },
            Self::Free => ImapPreset {
                host: "imap.free.fr",
                port: 993,
                tls: true,
                app_password_url: None,
                two_fa_url: None,
                note: "Enable IMAP in your Free.fr mailbox settings.",
            },
            Self::Gmx => ImapPreset {
                host: "imap.gmx.com",
                port: 993,
                tls: true,
                app_password_url: None,
                two_fa_url: None,
                note: "Enable IMAP access in GMX Mail settings.",
            },
            Self::Zoho => ImapPreset {
                host: "imap.zoho.com",
                port: 993,
                tls: true,
                app_password_url: Some("https://accounts.zoho.com/home#security/apppasswords"),
                two_fa_url: None,
                note: "Enable IMAP in Zoho and use an app-specific password if 2FA is on.",
            },
            Self::Yandex => ImapPreset {
                host: "imap.yandex.com",
                port: 993,
                tls: true,
                app_password_url: Some("https://id.yandex.com/security/app-passwords"),
                two_fa_url: None,
                note: "Enable IMAP in Yandex Mail and create an app password.",
            },
            Self::Proton => ImapPreset {
                host: "127.0.0.1",
                port: 1143,
                tls: false,
                app_password_url: None,
                two_fa_url: None,
                note: "Requires Proton Mail Bridge running locally on 127.0.0.1:1143.",
            },
            Self::Custom => ImapPreset {
                host: "",
                port: 993,
                tls: true,
                app_password_url: None,
                two_fa_url: None,
                note: "Enter your IMAP server host, port, and password.",
            },
        }
    }

    pub fn smtp_preset(self) -> SmtpPreset {
        match self {
            Self::Gmail => SmtpPreset { host: "smtp.gmail.com", port: 465, implicit_tls: true },
            Self::Icloud => SmtpPreset { host: "smtp.mail.me.com", port: 587, implicit_tls: false },
            Self::Yahoo => SmtpPreset { host: "smtp.mail.yahoo.com", port: 465, implicit_tls: true },
            Self::Outlook => SmtpPreset { host: "smtp.office365.com", port: 587, implicit_tls: false },
            Self::Fastmail => SmtpPreset { host: "smtp.fastmail.com", port: 465, implicit_tls: true },
            Self::Orange => SmtpPreset { host: "smtp.orange.fr", port: 465, implicit_tls: true },
            Self::Free => SmtpPreset { host: "smtp.free.fr", port: 465, implicit_tls: true },
            Self::Gmx => SmtpPreset { host: "mail.gmx.com", port: 465, implicit_tls: true },
            Self::Zoho => SmtpPreset { host: "smtp.zoho.com", port: 465, implicit_tls: true },
            Self::Yandex => SmtpPreset { host: "smtp.yandex.com", port: 465, implicit_tls: true },
            Self::Proton => SmtpPreset { host: "127.0.0.1", port: 1025, implicit_tls: false },
            Self::Custom => SmtpPreset { host: "", port: 465, implicit_tls: true },
        }
    }

    pub fn is_google(self) -> bool {
        self == Self::Gmail
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Gmail => "Gmail",
            Self::Icloud => "iCloud",
            Self::Yahoo => "Yahoo",
            Self::Outlook => "Outlook",
            Self::Fastmail => "Fastmail",
            Self::Orange => "Orange",
            Self::Free => "Free",
            Self::Gmx => "GMX",
            Self::Zoho => "Zoho",
            Self::Yandex => "Yandex",
            Self::Proton => "Proton Bridge",
            Self::Custom => "IMAP",
        }
    }

    pub fn webmail_url(self) -> &'static str {
        match self {
            Self::Gmail => "https://mail.google.com",
            Self::Icloud => "https://www.icloud.com/mail",
            Self::Yahoo => "https://mail.yahoo.com",
            Self::Outlook => "https://outlook.live.com",
            Self::Fastmail => "https://app.fastmail.com",
            Self::Orange => "https://mail.orange.fr",
            Self::Free => "https://webmail.free.fr",
            Self::Gmx => "https://www.gmx.com",
            Self::Zoho => "https://mail.zoho.com",
            Self::Yandex => "https://mail.yandex.com",
            Self::Proton => "https://mail.proton.me",
            Self::Custom => "",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub email: String,
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub provider: Provider,
}

impl Account {
    pub fn from_input(email: &str, custom_host: &str, custom_port: &str) -> Result<Self, String> {
        let email = email.trim().to_ascii_lowercase();
        if !email.contains('@') || email.starts_with('@') || email.ends_with('@') || email.contains(' ') {
            return Err("Enter a valid email address.".into());
        }
        let provider = Provider::detect(&email);
        let preset = provider.preset();
        let host = if !custom_host.trim().is_empty() {
            custom_host.trim().to_string()
        } else if !preset.host.is_empty() {
            preset.host.to_string()
        } else {
            let domain = email.rsplit_once('@').map(|(_, d)| d).unwrap_or("");
            format!("imap.{domain}")
        };
        let port = custom_port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .unwrap_or(preset.port);
        let tls = if provider == Provider::Proton && (host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")) {
            false
        } else {
            true
        };
        Ok(Self {
            id: email.clone(),
            email,
            host,
            port,
            tls,
            provider,
        })
    }

    /// Resolves the SMTP server host, port, and whether TLS wraps the socket immediately (port 465) or via STARTTLS (587).
    pub fn smtp_endpoint(&self) -> (String, u16, bool) {
        let p = self.provider.smtp_preset();
        if !p.host.is_empty() {
            return (p.host.to_string(), p.port, p.implicit_tls);
        }
        let host = if let Some(rest) = self.host.strip_prefix("imap.") {
            format!("smtp.{rest}")
        } else {
            self.host.clone()
        };
        (host, p.port, p.implicit_tls)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MailFilter {
    #[default]
    All,
    Unread,
    Drafts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailItem {
    pub id: String,
    pub uid: u32,
    pub account_id: String,
    pub from_name: String,
    pub from_addr: String,
    pub subject: String,
    pub date_raw: String,
    pub timestamp: i64,
    pub unread: bool,
}

impl MailItem {
    pub fn sender_display(&self) -> &str {
        if !self.from_name.trim().is_empty() {
            &self.from_name
        } else if !self.from_addr.trim().is_empty() {
            &self.from_addr
        } else {
            "Unknown sender"
        }
    }

    pub fn initial(&self) -> char {
        self.sender_display()
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .unwrap_or('?')
    }
}

/// Locally saved email draft. Contains no secrets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub id: String,
    pub account_id: String,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub in_reply_to: String,
    pub updated_at: i64,
}

/// Structured block representation of a rendered email body for crisp Gmail-like layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailBlock {
    Heading(String),
    Paragraph(String),
    Bullet(String),
    Quote(String),
    Link { label: String, url: String },
    Divider,
}

/// Parsed full message detail returned when opening an email.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailDetail {
    pub from: String,
    pub reply_to: String,
    pub to: String,
    pub message_id: String,
    pub blocks: Vec<MailBlock>,
    pub plain: String,
}

impl MailDetail {
    pub fn reply_address(&self, fallback: &str) -> String {
        let raw = if !self.reply_to.trim().is_empty() {
            &self.reply_to
        } else if !self.from.trim().is_empty() {
            &self.from
        } else {
            fallback
        };
        let (_, addr) = parse_from(raw);
        if !addr.is_empty() {
            addr
        } else {
            fallback.trim().to_string()
        }
    }
}

/// Deterministic avatar accent color (RGB hex) matching Refract's inbox palette.
pub fn avatar_color(seed: &str) -> u32 {
    const PALETTE: [u32; 8] = [
        0x7C6CE0, // violet
        0x5B8DEF, // cornflower blue
        0x3B7EA1, // slate teal
        0xC96F4B, // terracotta
        0x2CA58D, // emerald
        0xB565A7, // plum
        0xD9822B, // amber
        0x4E6E81, // steel blue
    ];
    let mut hash = 2166136261u32;
    for b in seed.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    PALETTE[(hash as usize) % PALETTE.len()]
}

/// Detects a Google 16-letter App Password from clipboard text or manual input.
/// Accepts `"abcd efgh ijkl mnop"` or `"abcdefghijklmnop"` (ASCII letters only, no URLs/extra words).
pub fn extract_app_password(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return None;
    }
    if !trimmed.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
        return None;
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if clean.len() == 16 {
        let parts: Vec<&str> = trimmed.split(' ').filter(|p| !p.is_empty()).collect();
        if parts.len() == 1 || (parts.len() == 4 && parts.iter().all(|p| p.len() == 4)) {
            return Some(clean);
        }
    }
    None
}

/// Counts valid alpha characters in a partially typed Google App Password (0..=16).
pub fn app_password_progress(raw: &str) -> usize {
    raw.chars().filter(|c| c.is_ascii_alphabetic()).count().min(16)
}

/// Prefixes a subject with `"Re: "` if not already a reply subject.
pub fn reply_subject(subject: &str) -> String {
    let s = subject.trim();
    if s.is_empty() {
        return "Re:".into();
    }
    if s.len() >= 3 && s[..3].eq_ignore_ascii_case("re:") {
        s.to_string()
    } else {
        format!("Re: {s}")
    }
}

/// Truncates at CR, LF, or NUL characters to prevent SMTP/RFC 5322 header injection.
pub fn clean_header_value(s: &str) -> String {
    s.chars()
        .take_while(|c| !matches!(c, '\r' | '\n' | '\0'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Parses comma/semicolon-separated recipient email addresses cleanly.
pub fn parse_recipients(raw: &str) -> Vec<String> {
    raw.split([',', ';'])
        .filter_map(|part| {
            let clean = clean_header_value(part);
            let (_, addr) = parse_from(&clean);
            let candidate = if !addr.is_empty() { addr } else { clean };
            let c = candidate.trim().to_string();
            (c.contains('@') && !c.contains(' ') && !c.starts_with('@') && !c.ends_with('@')).then_some(c)
        })
        .collect()
}

/// Builds a dot-stuffed RFC 5322 plain-text UTF-8 email message ready for SMTP `DATA`.
pub fn build_rfc5322_message(from: &str, to: &str, subject: &str, body: &str, in_reply_to: &str) -> String {
    let from = clean_header_value(from);
    let to = clean_header_value(to);
    let subject = clean_header_value(subject);
    let reply_id = clean_header_value(in_reply_to);

    let mut msg = String::new();
    msg.push_str(&format!("From: <{from}>\r\n"));
    msg.push_str(&format!("To: {to}\r\n"));
    msg.push_str(&format!("Subject: {subject}\r\n"));
    if !reply_id.is_empty() {
        msg.push_str(&format!("In-Reply-To: {reply_id}\r\n"));
        msg.push_str(&format!("References: {reply_id}\r\n"));
    }
    msg.push_str("MIME-Version: 1.0\r\n");
    msg.push_str("Content-Type: text/plain; charset=UTF-8\r\n");
    msg.push_str("Content-Transfer-Encoding: 8bit\r\n");
    msg.push_str("\r\n");

    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    for line in normalized.split('\n') {
        if line.starts_with('.') {
            msg.push('.');
        }
        msg.push_str(line);
        msg.push_str("\r\n");
    }
    msg
}

/// Date group heading for an inbox item relative to local unix timestamp `now`.
pub fn group_label(ts: i64, now: i64) -> &'static str {
    if ts <= 0 {
        return "Earlier";
    }
    let day_msg = ts.div_euclid(86_400);
    let day_now = now.div_euclid(86_400);
    let diff = day_now - day_msg;
    if diff <= 0 {
        "Today"
    } else if diff == 1 {
        "Yesterday"
    } else if diff < 7 {
        "This week"
    } else {
        "Earlier"
    }
}

/// Formats a message timestamp: `HH:MM` for Today, `Yesterday`, weekday name for This week, else `DD Mon`.
pub fn format_time(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let d_msg = crate::date::Date::of(ts);
    let d_now = crate::date::Date::of(now);
    let diff = d_now.days() - d_msg.days();
    if diff <= 0 {
        let secs = ts.rem_euclid(86_400);
        format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
    } else if diff == 1 {
        "Yesterday".into()
    } else if diff < 7 {
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        NAMES[d_msg.weekday() as usize].into()
    } else {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        format!("{} {}", d_msg.d, MONTHS[(d_msg.m.saturating_sub(1) as usize).min(11)])
    }
}

/// Splits a raw `From:` header value into `(display_name, email_address)`.
pub fn parse_from(raw: &str) -> (String, String) {
    let decoded = decode_mime_words(raw.trim());
    let s = decoded.trim();
    if let Some(lt) = s.rfind('<') {
        if let Some(gt) = s[lt..].find('>') {
            let addr = s[lt + 1..lt + gt].trim().to_string();
            let name = s[..lt].trim().trim_matches('"').trim_matches('\'').trim().to_string();
            return (name, addr);
        }
    }
    if s.contains('@') {
        (String::new(), s.trim_matches('"').to_string())
    } else {
        (s.trim_matches('"').to_string(), String::new())
    }
}

/// Decodes RFC 2047 encoded words (`=?UTF-8?B?...?=` and `=?UTF-8?Q?...?=`).
pub fn decode_mime_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("=?") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 2..];
        let Some(q1) = after_start.find('?') else {
            out.push_str("=?");
            rest = after_start;
            continue;
        };
        let charset = &after_start[..q1];
        let after_q1 = &after_start[q1 + 1..];
        let Some(q2) = after_q1.find('?') else {
            out.push_str(&rest[start..start + 2 + q1 + 1]);
            rest = after_q1;
            continue;
        };
        let enc = &after_q1[..q2];
        let after_q2 = &after_q1[q2 + 1..];
        let Some(end) = after_q2.find("?=") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let payload = &after_q2[..end];
        let bytes = if enc.eq_ignore_ascii_case("B") {
            decode_base64(payload)
        } else if enc.eq_ignore_ascii_case("Q") {
            decode_q_word(payload)
        } else {
            payload.as_bytes().to_vec()
        };
        out.push_str(&decode_charset(&bytes, charset));
        rest = &after_q2[end + 2..];
        if rest.starts_with(" =?") || rest.starts_with("\t=?") {
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn decode_charset(bytes: &[u8], charset: &str) -> String {
    let cs = charset.trim().trim_matches('"').to_ascii_lowercase();
    if cs == "iso-8859-1" || cs == "latin1" || cs == "latin-1" || cs == "windows-1252" || cs == "cp1252" {
        return bytes.iter().map(|&b| win1252_char(b)).collect();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| win1252_char(b)).collect(),
    }
}

fn win1252_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x89 => '\u{2030}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '-',
        0x97 => '-',
        0x99 => '\u{2122}',
        0xA0 => ' ',
        other => other as char,
    }
}

fn decode_q_word(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'_' => {
                out.push(b' ');
                i += 1;
            }
            b'=' if i + 2 < bytes.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

pub fn decode_quoted_printable(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            if i + 2 < bytes.len() && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n' {
                i += 3;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
                continue;
            }
            if i + 2 < bytes.len() {
                if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn decode_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Parses an RFC 2822 / RFC 5322 `Date:` header into a unix timestamp (UTC seconds).
pub fn parse_rfc2822_date(raw: &str) -> i64 {
    let s = raw.split_once(',').map_or(raw.trim(), |(_, r)| r.trim());
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 4 {
        return 0;
    }
    let day: i64 = parts[0].parse().unwrap_or(0);
    let month: i64 = match parts[1].to_ascii_lowercase().get(..3).unwrap_or("") {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return 0,
    };
    let year_raw: i64 = parts[2].parse().unwrap_or(0);
    let year = if year_raw < 100 { 2000 + year_raw } else { year_raw };
    let hms: Vec<&str> = parts[3].split(':').collect();
    let hour: i64 = hms.first().and_then(|v| v.parse().ok()).unwrap_or(0);
    let min: i64 = hms.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    let sec: i64 = hms.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);

    let tz_offset_secs: i64 = parts.get(4).map_or(0, |tz| {
        if tz.len() == 5 && (tz.starts_with('+') || tz.starts_with('-')) {
            let sign = if tz.starts_with('-') { -1 } else { 1 };
            let hh: i64 = tz[1..3].parse().unwrap_or(0);
            let mm: i64 = tz[3..5].parse().unwrap_or(0);
            sign * (hh * 3600 + mm * 60)
        } else {
            0
        }
    });

    if !(1..=31).contains(&day) || !(1970..=2100).contains(&year) {
        return 0;
    }
    let days = days_from_civil(year, month, day);
    days * 86_400 + hour * 3600 + min * 60 + sec - tz_offset_secs
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unfolds RFC 5322 header blocks into `(lowercase_name, value)` pairs.
pub fn parse_headers(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            break;
        }
        if (line.starts_with(' ') || line.starts_with('\t')) && !out.is_empty() {
            let last = out.last_mut().unwrap();
            last.1.push(' ');
            last.1.push_str(line.trim());
        } else if let Some((k, v)) = line.split_once(':') {
            out.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    out
}

/// Extracts structured Gmail-style blocks and plain-text fallback from a raw RFC 5322 message.
pub fn extract_body_detail(raw: &str) -> MailDetail {
    let (hdr_raw, _) = raw
        .split_once("\r\n\r\n")
        .or_else(|| raw.split_once("\n\n"))
        .unwrap_or(("", raw));
    let headers = parse_headers(hdr_raw);
    let find = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).unwrap_or("");
    let (blocks, plain) = extract_body_blocks(raw);
    MailDetail {
        from: decode_mime_words(find("from")),
        reply_to: decode_mime_words(find("reply-to")),
        to: decode_mime_words(find("to")),
        message_id: find("message-id").trim().to_string(),
        blocks,
        plain,
    }
}

/// Extracts structured `MailBlock`s and a plain-text string from raw MIME content.
pub fn extract_body_blocks(raw: &str) -> (Vec<MailBlock>, String) {
    let mut html_parts = Vec::new();
    let mut plain_parts = Vec::new();
    collect_mime_bodies(raw, &mut html_parts, &mut plain_parts);

    let plain = plain_parts
        .iter()
        .find(|s| !s.trim().is_empty())
        .map(|s| normalize_plain_text(s))
        .unwrap_or_default();

    // Prefer rich HTML parsed into structured blocks when present (preserves headings, bullets, links, clean paragraphs).
    if let Some(html) = html_parts.iter().find(|s| !s.trim().is_empty()) {
        let blocks = html_to_blocks(html);
        if !blocks.is_empty() {
            let fallback = if plain.is_empty() { blocks_to_plain(&blocks) } else { plain };
            return (blocks, fallback);
        }
    }

    if !plain.is_empty() {
        let blocks = plain_to_blocks(&plain);
        return (blocks, plain);
    }

    (Vec::new(), String::new())
}

/// Backwards-compatible plain-text extractor.
pub fn extract_body_text(raw: &str) -> String {
    let (blocks, plain) = extract_body_blocks(raw);
    if !plain.is_empty() {
        plain
    } else {
        blocks_to_plain(&blocks)
    }
}

fn collect_mime_bodies(raw: &str, html_out: &mut Vec<String>, plain_out: &mut Vec<String>) {
    let (hdr_raw, body) = raw
        .split_once("\r\n\r\n")
        .or_else(|| raw.split_once("\n\n"))
        .unwrap_or(("", raw));
    let headers = parse_headers(hdr_raw);
    let find = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).unwrap_or("");
    let ctype_raw = find("content-type");
    let ctype = ctype_raw.to_ascii_lowercase();
    let disp = find("content-disposition").to_ascii_lowercase();
    let enc = find("content-transfer-encoding").to_ascii_lowercase();

    if disp.contains("attachment") && !ctype.contains("multipart/") {
        return;
    }

    if ctype.contains("multipart/") {
        if let Some(boundary) = find_param(ctype_raw, "boundary") {
            let delim = format!("--{boundary}");
            for part in body.split(&delim).skip(1) {
                let p = part.trim_start_matches(['\r', '\n']);
                if p.starts_with("--") {
                    break;
                }
                collect_mime_bodies(p, html_out, plain_out);
            }
            return;
        }
    }

    let charset = find_param(ctype_raw, "charset").unwrap_or_else(|| "utf-8".into());
    let decoded_bytes = if enc.contains("base64") {
        decode_base64(body)
    } else if enc.contains("quoted-printable") {
        decode_quoted_printable(body)
    } else {
        body.as_bytes().to_vec()
    };
    let text = decode_charset(&decoded_bytes, &charset);

    if ctype.contains("text/html") {
        html_out.push(text);
    } else if ctype.contains("text/plain") || ctype.is_empty() {
        plain_out.push(text);
    }
}

fn find_param(header: &str, name: &str) -> Option<String> {
    for part in header.split(';') {
        let p = part.trim();
        if let Some((k, v)) = p.split_once('=') {
            if k.trim().eq_ignore_ascii_case(name) {
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn strip_invisible(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(*c, '\u{200B}'..='\u{200F}' | '\u{034F}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}'))
        .map(|c| if c == '\u{00A0}' || c == '\t' { ' ' } else { c })
        .collect()
}

fn collapse_ws(s: &str) -> String {
    let cleaned = strip_invisible(s);
    let mut out = String::with_capacity(cleaned.len());
    let mut prev_space = false;
    for ch in cleaned.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn normalize_plain_text(s: &str) -> String {
    let cleaned = strip_invisible(&s.replace("\r\n", "\n").replace('\r', "\n"));
    let mut out = Vec::new();
    let mut blank = 0usize;
    for line in cleaned.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            blank += 1;
            if blank == 1 && !out.is_empty() {
                out.push(String::new());
            }
        } else {
            blank = 0;
            out.push(t.to_string());
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

/// Decodes named and numeric HTML entities (`&amp;`, `&rsquo;`, `&#39;`, `&#x27;`, etc.).
pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';').filter(|&i| i > 0 && i <= 12) else {
            out.push('&');
            rest = after;
            continue;
        };
        let ent = &after[..semi];
        if let Some(decoded) = resolve_entity(ent) {
            out.push_str(&decoded);
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn resolve_entity(ent: &str) -> Option<String> {
    if let Some(num) = ent.strip_prefix('#') {
        let code = if let Some(hex) = num.strip_prefix(['x', 'X']) {
            u32::from_str_radix(hex, 16).ok()?
        } else {
            num.parse::<u32>().ok()?
        };
        return char::from_u32(code).map(|c| c.to_string());
    }
    let s = match ent {
        "nbsp" | "ensp" | "emsp" | "thinsp" => " ",
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "rsquo" | "lsquo" => "'",
        "rdquo" | "ldquo" => "\"",
        "ndash" | "mdash" | "minus" => "-",
        "hellip" => "...",
        "copy" => "\u{00A9}",
        "reg" => "\u{00AE}",
        "trade" => "\u{2122}",
        "middot" => "\u{00B7}",
        "bull" => "\u{2022}",
        "rarr" => "->",
        "larr" => "<-",
        "times" => "x",
        "divide" => "/",
        "plusmn" => "+/-",
        "euro" => "\u{20AC}",
        "pound" => "\u{00A3}",
        "yen" => "\u{00A5}",
        "cent" => "\u{00A2}",
        "deg" => "\u{00B0}",
        "zwnj" | "zwj" | "shy" | "lrm" | "rlm" => "",
        _ => return None,
    };
    Some(s.to_string())
}

fn extract_attr(tag_inner: &str, name: &str) -> Option<String> {
    let lower = tag_inner.to_ascii_lowercase();
    let needle = format!("{name}=");
    let mut search_from = 0;
    while let Some(idx) = lower[search_from..].find(&needle) {
        let pos = search_from + idx;
        let boundary_ok = pos == 0 || tag_inner.as_bytes()[pos - 1].is_ascii_whitespace();
        if boundary_ok {
            let after = tag_inner[pos + needle.len()..].trim_start();
            let val = if let Some(rest) = after.strip_prefix('"') {
                rest.split_once('"').map(|(v, _)| v)
            } else if let Some(rest) = after.strip_prefix('\'') {
                rest.split_once('\'').map(|(v, _)| v)
            } else {
                Some(after.split_whitespace().next().unwrap_or(""))
            };
            return val.map(|v| decode_html_entities(v.trim())).filter(|v| !v.is_empty());
        }
        search_from = pos + needle.len();
    }
    None
}

fn is_safe_link(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://") || u.starts_with("mailto:")
}

/// Converts email HTML into structured, readable `MailBlock`s matching Gmail's clean presentation.
pub fn html_to_blocks(html: &str) -> Vec<MailBlock> {
    let mut blocks: Vec<MailBlock> = Vec::new();
    let mut buf = String::new();
    let mut block_kind: BlockKind = BlockKind::Paragraph;
    let mut skip_depth: usize = 0;
    let mut skip_tag: &'static str = "";
    let mut quote_depth: usize = 0;
    let mut active_href: Option<String> = None;
    let mut active_link_text = String::new();
    let mut saw_non_link_text_in_block = false;
    let mut pending_link: Option<(String, String)> = None;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum BlockKind {
        Paragraph,
        Heading,
        Bullet,
        Quote,
    }

    let flush = |blocks: &mut Vec<MailBlock>,
                 buf: &mut String,
                 kind: BlockKind,
                 pending_link: &mut Option<(String, String)>,
                 saw_non_link: &mut bool| {
        let txt = collapse_ws(&decode_html_entities(buf));
        buf.clear();
        let solo_link = pending_link.take();
        let was_non_link = *saw_non_link;
        *saw_non_link = false;

        if txt.is_empty() {
            return;
        }
        // Emit standalone link/CTA button when the block contains just that link.
        if !was_non_link {
            if let Some((label, url)) = solo_link {
                let lbl = collapse_ws(&decode_html_entities(&label));
                if !lbl.is_empty() && is_safe_link(&url) {
                    if blocks.last() != Some(&MailBlock::Link { label: lbl.clone(), url: url.clone() }) {
                        blocks.push(MailBlock::Link { label: lbl, url });
                    }
                    return;
                }
            }
        }
        let item = match kind {
            BlockKind::Heading => MailBlock::Heading(txt),
            BlockKind::Bullet => MailBlock::Bullet(txt),
            BlockKind::Quote => MailBlock::Quote(txt),
            BlockKind::Paragraph => MailBlock::Paragraph(txt),
        };
        // Avoid accidental duplicate adjacent lines common in nested email tables.
        if blocks.last() != Some(&item) {
            blocks.push(item);
        }
    };

    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Strip HTML comments (including Outlook MSO conditionals).
        if html[i..].starts_with("<!--") {
            if let Some(end) = html[i + 4..].find("-->") {
                i += 4 + end + 3;
                continue;
            }
            break;
        }
        if bytes[i] == b'<' {
            let Some(gt_rel) = html[i + 1..].find('>') else {
                break;
            };
            let raw_tag = html[i + 1..i + 1 + gt_rel].trim();
            i += 1 + gt_rel + 1;

            let is_close = raw_tag.starts_with('/');
            let inner = raw_tag.trim_start_matches('/').trim_end_matches('/').trim();
            let name = inner
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            if skip_depth > 0 {
                if !is_close && name == skip_tag {
                    skip_depth += 1;
                } else if is_close && name == skip_tag {
                    skip_depth -= 1;
                }
                continue;
            }

            if !is_close {
                match name.as_str() {
                    "head" => {
                        skip_depth = 1;
                        skip_tag = "head";
                    }
                    "style" => {
                        skip_depth = 1;
                        skip_tag = "style";
                    }
                    "script" => {
                        skip_depth = 1;
                        skip_tag = "script";
                    }
                    "noscript" => {
                        skip_depth = 1;
                        skip_tag = "noscript";
                    }
                    "svg" => {
                        skip_depth = 1;
                        skip_tag = "svg";
                    }
                    "title" => {
                        skip_depth = 1;
                        skip_tag = "title";
                    }
                    "h1" | "h2" | "h3" | "h4" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        block_kind = BlockKind::Heading;
                    }
                    "li" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        block_kind = BlockKind::Bullet;
                    }
                    "blockquote" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        quote_depth += 1;
                        block_kind = BlockKind::Quote;
                    }
                    "hr" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        if blocks.last() != Some(&MailBlock::Divider) && !blocks.is_empty() {
                            blocks.push(MailBlock::Divider);
                        }
                    }
                    "br" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        block_kind = if quote_depth > 0 { BlockKind::Quote } else { BlockKind::Paragraph };
                    }
                    "p" | "div" | "tr" | "section" | "article" | "header" | "footer" | "table" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        block_kind = if quote_depth > 0 { BlockKind::Quote } else { BlockKind::Paragraph };
                    }
                    "td" | "th" => {
                        if !buf.is_empty() && !buf.ends_with(' ') {
                            buf.push(' ');
                        }
                    }
                    "a" => {
                        if let Some(href) = extract_attr(inner, "href") {
                            if is_safe_link(&href) {
                                active_href = Some(href);
                                active_link_text.clear();
                            }
                        }
                    }
                    "img" => {
                        // Only keep meaningful non-pixel alt text if block is otherwise empty.
                        if let Some(alt) = extract_attr(inner, "alt") {
                            let alt_c = collapse_ws(&alt);
                            let lower = alt_c.to_ascii_lowercase();
                            if !alt_c.is_empty()
                                && alt_c.len() <= 40
                                && !matches!(lower.as_str(), "spacer" | "pixel" | "logo" | "icon" | "image" | "banner")
                                && active_href.is_some()
                            {
                                active_link_text.push_str(&alt_c);
                                buf.push_str(&alt_c);
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                match name.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "li" | "p" | "div" | "tr" | "section" | "article" | "header" | "footer" | "table" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        block_kind = if quote_depth > 0 { BlockKind::Quote } else { BlockKind::Paragraph };
                    }
                    "blockquote" => {
                        flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        quote_depth = quote_depth.saturating_sub(1);
                        block_kind = if quote_depth > 0 { BlockKind::Quote } else { BlockKind::Paragraph };
                    }
                    "td" | "th" => {
                        // Flush standalone link inside a button cell so CTAs stay clickable.
                        if pending_link.is_some() && !saw_non_link_text_in_block {
                            flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
                        } else if !buf.is_empty() && !buf.ends_with(' ') {
                            buf.push(' ');
                        }
                    }
                    "a" => {
                        if let Some(url) = active_href.take() {
                            let label = collapse_ws(&decode_html_entities(&active_link_text));
                            active_link_text.clear();
                            if !label.is_empty() && pending_link.is_none() && !saw_non_link_text_in_block {
                                pending_link = Some((label, url));
                            } else if !label.is_empty() {
                                saw_non_link_text_in_block = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else {
            let next_lt = html[i..].find('<').unwrap_or(html.len() - i);
            if skip_depth == 0 {
                let chunk = &html[i..i + next_lt];
                buf.push_str(chunk);
                if active_href.is_some() {
                    active_link_text.push_str(chunk);
                } else if chunk.chars().any(|c| !c.is_whitespace()) {
                    let dec = decode_html_entities(chunk);
                    if !collapse_ws(&dec).is_empty() {
                        saw_non_link_text_in_block = true;
                    }
                }
            }
            i += next_lt;
        }
    }

    flush(&mut blocks, &mut buf, block_kind, &mut pending_link, &mut saw_non_link_text_in_block);
    blocks
}

fn plain_to_blocks(plain: &str) -> Vec<MailBlock> {
    let mut blocks = Vec::new();
    let mut para = Vec::new();
    let mut quote = Vec::new();

    let flush_para = |blocks: &mut Vec<MailBlock>, para: &mut Vec<String>| {
        if !para.is_empty() {
            let text = para.join(" ").trim().to_string();
            para.clear();
            if !text.is_empty() {
                blocks.push(MailBlock::Paragraph(text));
            }
        }
    };
    let flush_quote = |blocks: &mut Vec<MailBlock>, quote: &mut Vec<String>| {
        if !quote.is_empty() {
            let text = quote.join(" ").trim().to_string();
            quote.clear();
            if !text.is_empty() {
                blocks.push(MailBlock::Quote(text));
            }
        }
    };

    for raw_line in plain.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush_para(&mut blocks, &mut para);
            flush_quote(&mut blocks, &mut quote);
            continue;
        }
        if line.len() >= 3 && line.chars().all(|c| c == '-' || c == '_' || c == '=') {
            flush_para(&mut blocks, &mut para);
            flush_quote(&mut blocks, &mut quote);
            if blocks.last() != Some(&MailBlock::Divider) && !blocks.is_empty() {
                blocks.push(MailBlock::Divider);
            }
            continue;
        }
        if let Some(q) = line.strip_prefix('>') {
            flush_para(&mut blocks, &mut para);
            let qt = q.trim();
            if !qt.is_empty() {
                quote.push(qt.to_string());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).or_else(|| line.strip_prefix("• ")) {
            flush_para(&mut blocks, &mut para);
            flush_quote(&mut blocks, &mut quote);
            let bt = rest.trim();
            if !bt.is_empty() {
                blocks.push(MailBlock::Bullet(bt.to_string()));
            }
            continue;
        }
        if (line.starts_with("https://") || line.starts_with("http://")) && !line.contains(' ') {
            flush_para(&mut blocks, &mut para);
            flush_quote(&mut blocks, &mut quote);
            blocks.push(MailBlock::Link { label: short_url_label(line), url: line.to_string() });
            continue;
        }
        flush_quote(&mut blocks, &mut quote);
        para.push(line.to_string());
    }
    flush_para(&mut blocks, &mut para);
    flush_quote(&mut blocks, &mut quote);
    blocks
}

fn short_url_label(url: &str) -> String {
    let stripped = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = stripped.split('/').next().unwrap_or(stripped);
    if stripped.len() > 40 {
        format!("Open {host}")
    } else {
        stripped.trim_end_matches('/').to_string()
    }
}

fn blocks_to_plain(blocks: &[MailBlock]) -> String {
    let mut out = Vec::new();
    for b in blocks {
        match b {
            MailBlock::Heading(t) | MailBlock::Paragraph(t) => out.push(t.clone()),
            MailBlock::Bullet(t) => out.push(format!("- {t}")),
            MailBlock::Quote(t) => out.push(format!("> {t}")),
            MailBlock::Link { label, url } => out.push(format!("{label}: {url}")),
            MailBlock::Divider => out.push("---".into()),
        }
    }
    out.join("\n\n")
}

/// Escapes a string safely as an IMAP quoted string (strips CR/LF to prevent command injection).
pub fn imap_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        if matches!(ch, '\r' | '\n' | '\0') {
            continue;
        }
        if matches!(ch, '\\' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_major_providers_and_presets() {
        assert_eq!(Provider::detect("alice@gmail.com"), Provider::Gmail);
        assert_eq!(Provider::detect("bob@googlemail.com"), Provider::Gmail);
        assert_eq!(Provider::detect("c@icloud.com"), Provider::Icloud);
        assert_eq!(Provider::detect("d@yahoo.co.uk"), Provider::Yahoo);
        assert_eq!(Provider::detect("e@outlook.com"), Provider::Outlook);
        assert_eq!(Provider::detect("f@orange.fr"), Provider::Orange);
        assert_eq!(Provider::detect("g@free.fr"), Provider::Free);
        assert_eq!(Provider::detect("h@fastmail.com"), Provider::Fastmail);
        assert_eq!(Provider::detect("i@proton.me"), Provider::Proton);
        assert_eq!(Provider::detect("j@myserver.org"), Provider::Custom);
        let custom = Account::from_input("j@myserver.org", "", "").unwrap();
        assert_eq!(custom.host, "imap.myserver.org");
        assert_eq!(custom.smtp_endpoint(), ("smtp.myserver.org".into(), 465, true));
        assert_eq!(Account::from_input("i@proton.me", "", "").unwrap().tls, false);
        assert_eq!(Provider::Gmail.smtp_preset(), SmtpPreset { host: "smtp.gmail.com", port: 465, implicit_tls: true });
    }

    #[test]
    fn extracts_only_valid_google_app_passwords() {
        assert_eq!(extract_app_password("abcd efgh ijkl mnop").as_deref(), Some("abcdefghijklmnop"));
        assert_eq!(extract_app_password("ABCD EFGh IJKL mnop").as_deref(), Some("abcdefghijklmnop"));
        assert_eq!(extract_app_password("abcdefghijklmnop").as_deref(), Some("abcdefghijklmnop"));
        assert_eq!(extract_app_password("not a password"), None);
        assert_eq!(extract_app_password("abcd efgh ijkl mno1"), None);
        assert_eq!(extract_app_password("https://example.com"), None);
    }

    #[test]
    fn decodes_mime_words_and_from_headers() {
        assert_eq!(decode_mime_words("=?UTF-8?B?SGVsbG8gd29ybGQ=?="), "Hello world");
        assert_eq!(decode_mime_words("=?UTF-8?Q?Caf=C3=A9_Time?="), "Café Time");
        assert_eq!(
            parse_from("\"Northlight Print\" <hi@northlight.test>"),
            ("Northlight Print".into(), "hi@northlight.test".into())
        );
        assert_eq!(parse_from("maya@example.com"), ("".into(), "maya@example.com".into()));
    }

    #[test]
    fn parses_dates_and_groups() {
        let ts = parse_rfc2822_date("Wed, 23 Dec 2026 10:32:00 +0000");
        assert!(ts > 0);
        assert_eq!(group_label(ts, ts + 60), "Today");
        assert_eq!(group_label(ts, ts + 86_400), "Yesterday");
        assert_eq!(group_label(ts, ts + 3 * 86_400), "This week");
        assert_eq!(group_label(ts, ts + 10 * 86_400), "Earlier");
    }

    #[test]
    fn extracts_nested_multipart_and_rich_html_blocks() {
        let raw = concat!(
            "From: \"GitHub\" <noreply@github.com>\r\n",
            "Message-ID: <abc@github.com>\r\n",
            "Content-Type: multipart/mixed; boundary=\"outer\"\r\n\r\n",
            "--outer\r\n",
            "Content-Type: multipart/alternative; boundary=\"inner\"\r\n\r\n",
            "--inner\r\n",
            "Content-Type: text/plain; charset=utf-8\r\n\r\n",
            "Plain fallback\r\n",
            "--inner\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "Content-Transfer-Encoding: quoted-printable\r\n\r\n",
            "<html><head><title>Hidden</title><style>body{color:red}</style></head>",
            "<body><!-- MSO comment --><h1>You&#x27;re invited &amp; ready</h1>",
            "<p>Check out these items&hellip;\u{200B}</p>",
            "<ul><li>First item &ndash; done</li><li>Second item</li></ul>",
            "<blockquote>Earlier note</blockquote>",
            "<hr>",
            "<table><tr><td><a href=3D\"https://github.com/test\">View pull request</a></td></tr></table>",
            "</body></html>\r\n",
            "--inner--\r\n--outer--\r\n"
        );
        let detail = extract_body_detail(raw);
        assert_eq!(detail.message_id, "<abc@github.com>");
        assert_eq!(detail.reply_address("x@y.z"), "noreply@github.com");
        assert_eq!(
            detail.blocks,
            vec![
                MailBlock::Heading("You're invited & ready".into()),
                MailBlock::Paragraph("Check out these items...".into()),
                MailBlock::Bullet("First item - done".into()),
                MailBlock::Bullet("Second item".into()),
                MailBlock::Quote("Earlier note".into()),
                MailBlock::Divider,
                MailBlock::Link {
                    label: "View pull request".into(),
                    url: "https://github.com/test".into(),
                },
            ]
        );
    }

    #[test]
    fn decodes_numeric_and_named_html_entities() {
        assert_eq!(
            decode_html_entities("It&#39;s &#x27;fine&#x27; &mdash; &ldquo;hi&rdquo; &copy; 2026 &nbsp;&hellip;"),
            "It's 'fine' - \"hi\" \u{00A9} 2026  ..."
        );
    }

    #[test]
    fn builds_safe_rfc5322_message_and_reply_subject() {
        assert_eq!(reply_subject("Hello"), "Re: Hello");
        assert_eq!(reply_subject("re: Hello"), "re: Hello");
        assert_eq!(reply_subject(""), "Re:");

        let built = build_rfc5322_message(
            "me@gmail.com\r\nBcc: evil@bad.test",
            "you@example.com",
            "Hi\nInjected: yes",
            "Line 1\n.dotline\nLine 3",
            "<msg1@example.com>",
        );
        assert!(!built.contains("\r\nBcc:"));
        assert!(!built.contains("\r\nInjected:"));
        assert!(built.contains("From: <me@gmail.com>\r\n"));
        assert!(built.contains("In-Reply-To: <msg1@example.com>\r\n"));
        assert!(built.contains("..dotline\r\n"));
    }

    #[test]
    fn escapes_imap_quoted_strings() {
        assert_eq!(imap_quote("a\"b\\c\r\nd"), "\"a\\\"b\\\\cd\"");
    }

    #[test]
    fn encodes_base64_round_trip() {
        assert_eq!(encode_base64(b"hello@gmail.com"), "aGVsbG9AZ21haWwuY29t");
        assert_eq!(decode_base64(&encode_base64(b"Smooth Mail!")), b"Smooth Mail!");
    }
}
