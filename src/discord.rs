//! Steuerung des lokalen Discord-Clients über dessen RPC-Schnittstelle (Named Pipe).
//!
//! Ablauf: Handshake → (einmalig) AUTHORIZE-Popup in Discord → Code gegen Token tauschen
//! → AUTHENTICATE → SELECT_VOICE_CHANNEL. Das Token wird zwischengespeichert und erneuert.

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub use crate::config::DiscordConfig;

#[derive(Serialize, Deserialize)]
struct Token {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
    /// Scopes, mit denen das Token erstellt wurde (ältere Tokens: leer → neu autorisieren)
    #[serde(default)]
    scopes: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn token_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("discord_token.json")))
        .unwrap_or_else(|| PathBuf::from("discord_token.json"))
}

fn load_token() -> Option<Token> {
    let t: Token = serde_json::from_str(&std::fs::read_to_string(token_path()).ok()?).ok()?;
    (t.scopes == SCOPES.join(" ")).then_some(t)
}

fn save_token(t: &Token) {
    if let Ok(s) = serde_json::to_string_pretty(t) {
        let _ = std::fs::write(token_path(), s);
    }
}

fn exchange(cfg: &DiscordConfig, params: &[(&str, &str)]) -> Result<Token> {
    let mut form = vec![
        ("client_id", cfg.client_id.as_str()),
        ("client_secret", cfg.client_secret.as_str()),
    ];
    form.extend_from_slice(params);
    let body = form
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join("&");

    // curl.exe ist seit Windows 10 enthalten. Der Body geht über stdin, damit das
    // client_secret nicht in der Prozessliste auftaucht.
    let mut child = Command::new("curl.exe")
        .args([
            "-sS",
            "-X", "POST",
            "-H", "Content-Type: application/x-www-form-urlencoded",
            "--data-binary", "@-",
            "https://discord.com/api/oauth2/token",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::actions::CREATE_NO_WINDOW)
        .spawn()
        .context("curl.exe konnte nicht gestartet werden")?;
    child.stdin.take().unwrap().write_all(body.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("Token-Anfrage fehlgeschlagen: {}", String::from_utf8_lossy(&out.stderr));
    }
    let resp: TokenResponse = serde_json::from_slice(&out.stdout).map_err(|_| {
        anyhow!("Token-Anfrage abgelehnt: {}", String::from_utf8_lossy(&out.stdout))
    })?;
    let t = Token {
        access_token: resp.access_token,
        refresh_token: resp.refresh_token,
        expires_at: now() + resp.expires_in.saturating_sub(60),
        scopes: SCOPES.join(" "),
    };
    save_token(&t);
    Ok(t)
}

struct Ipc {
    pipe: File,
    nonce: u64,
}

impl Ipc {
    fn connect(client_id: &str) -> Result<Self> {
        let pipe = (0..10)
            .find_map(|i| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(format!(r"\\.\pipe\discord-ipc-{i}"))
                    .ok()
            })
            .ok_or_else(|| anyhow!("Discord läuft nicht (keine RPC-Pipe gefunden)"))?;
        let mut ipc = Ipc { pipe, nonce: 0 };
        ipc.send(0, &json!({ "v": 1, "client_id": client_id }))?;
        let (op, ready) = ipc.recv()?;
        if op != 1 || ready["evt"] != "READY" {
            bail!("Handshake fehlgeschlagen: {ready}");
        }
        Ok(ipc)
    }

    fn send(&mut self, op: u32, payload: &Value) -> Result<()> {
        let body = serde_json::to_vec(payload)?;
        let mut buf = Vec::with_capacity(8 + body.len());
        buf.extend_from_slice(&op.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);
        self.pipe.write_all(&buf)?;
        Ok(())
    }

    fn recv(&mut self) -> Result<(u32, Value)> {
        let mut hdr = [0u8; 8];
        self.pipe.read_exact(&mut hdr)?;
        let op = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
        let len = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
        let mut body = vec![0u8; len];
        self.pipe.read_exact(&mut body)?;
        if op == 2 {
            bail!("Discord hat die Verbindung geschlossen: {}", String::from_utf8_lossy(&body));
        }
        Ok((op, serde_json::from_slice(&body)?))
    }

    /// Sendet einen Befehl und wartet auf die passende Antwort (gleiche Nonce).
    fn command(&mut self, cmd: &str, args: Value) -> Result<Value> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        self.send(1, &json!({ "cmd": cmd, "args": args, "nonce": nonce }))?;
        loop {
            let (_, msg) = self.recv()?;
            if msg["nonce"] != nonce.as_str() {
                continue; // Events ohne Bezug überspringen
            }
            if msg["evt"] == "ERROR" {
                bail!("{cmd}: {}", msg["data"]["message"].as_str().unwrap_or("unbekannter Fehler"));
            }
            return Ok(msg["data"].clone());
        }
    }

    fn authorize(&mut self, cfg: &DiscordConfig) -> Result<Token> {
        println!("  Bitte im Discord-Popup auf \"Autorisieren\" klicken …");
        let data = self.command("AUTHORIZE", json!({ "client_id": cfg.client_id, "scopes": SCOPES }))?;
        let code = data["code"].as_str().context("Kein Autorisierungscode erhalten")?;
        exchange(
            cfg,
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", cfg.redirect_uri.as_str()),
            ],
        )
    }

    fn authenticate(&mut self, cfg: &DiscordConfig) -> Result<Value> {
        let mut token = match load_token() {
            Some(t) if t.expires_at > now() => Some(t),
            Some(t) => exchange(cfg, &[("grant_type", "refresh_token"), ("refresh_token", &t.refresh_token)]).ok(),
            None => None,
        };
        for attempt in 0..2 {
            let t = match token.take() {
                Some(t) => t,
                None => self.authorize(cfg)?,
            };
            match self.command("AUTHENTICATE", json!({ "access_token": t.access_token })) {
                Ok(data) => return Ok(data),
                Err(e) if attempt == 0 => eprintln!("  Gespeichertes Token ungültig ({e}), autorisiere neu …"),
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
}

fn connect_checked(cfg: &DiscordConfig) -> Result<Ipc> {
    if cfg.client_id.trim().is_empty() || cfg.client_secret.trim().is_empty() {
        bail!("Client-ID/Client-Secret fehlen – im Tab \"Discord\" eintragen");
    }
    Ipc::connect(cfg.client_id.trim())
}

/// Verbindet und authentifiziert; liefert den Discord-Benutzernamen.
pub fn test_connection(cfg: &DiscordConfig) -> Result<String> {
    let mut ipc = connect_checked(cfg)?;
    let data = ipc.authenticate(cfg)?;
    Ok(data["user"]["global_name"]
        .as_str()
        .or(data["user"]["username"].as_str())
        .unwrap_or("?")
        .to_string())
}

#[derive(Clone, Debug)]
pub struct Named {
    pub id: String,
    pub name: String,
    /// Channel-Typ laut Discord (0 = Text, 2 = Voice, 4 = Kategorie, 13 = Stage, 5 = Ankündigung, 15 = Forum)
    pub kind: i64,
}

/// Alle Server, in denen du Mitglied bist.
pub fn list_guilds(cfg: &DiscordConfig) -> Result<Vec<Named>> {
    let mut ipc = connect_checked(cfg)?;
    ipc.authenticate(cfg)?;
    let data = ipc.command("GET_GUILDS", json!({}))?;
    let mut v: Vec<Named> = data["guilds"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|g| Named {
                    id: g["id"].as_str().unwrap_or_default().to_string(),
                    name: g["name"].as_str().unwrap_or_default().to_string(),
                    kind: 0,
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|g| g.name.to_lowercase());
    Ok(v)
}

/// Channels eines Servers (ohne Kategorien).
pub fn list_channels(cfg: &DiscordConfig, guild_id: &str) -> Result<Vec<Named>> {
    let mut ipc = connect_checked(cfg)?;
    ipc.authenticate(cfg)?;
    let data = ipc.command("GET_CHANNELS", json!({ "guild_id": guild_id }))?;
    Ok(data["channels"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| Named {
                    id: c["id"].as_str().unwrap_or_default().to_string(),
                    name: c["name"].as_str().unwrap_or_default().to_string(),
                    kind: c["type"].as_i64().unwrap_or(0),
                })
                .filter(|c| c.kind != 4)
                .collect()
        })
        .unwrap_or_default())
}

/// Schaltet "mute" (Mikrofon) oder "deaf" (Ton aus) um.
pub fn toggle_voice_setting(cfg: &DiscordConfig, field: &str) -> Result<()> {
    let mut ipc = connect_checked(cfg)?;
    ipc.authenticate(cfg)?;
    let current = ipc.command("GET_VOICE_SETTINGS", json!({}))?;
    let on = current[field].as_bool().unwrap_or(false);
    ipc.command("SET_VOICE_SETTINGS", json!({ field: !on }))?;
    Ok(())
}

/// Joint den Voice-Channel (Some) bzw. verlässt den aktuellen (None).
pub fn select_voice_channel(cfg: &DiscordConfig, channel_id: Option<&str>) -> Result<()> {
    let mut ipc = connect_checked(cfg)?;
    ipc.authenticate(cfg)?;
    ipc.command(
        "SELECT_VOICE_CHANNEL",
        json!({ "channel_id": channel_id, "force": true }),
    )?;
    Ok(())
}
