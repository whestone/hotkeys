//! Auto-Update über GitHub-Releases.
//!
//! Ablauf: neuestes Release abfragen → Version vergleichen → `hotkeys.exe` herunterladen
//! → SHA-256 gegen die von GitHub angegebene Prüfsumme prüfen → laufende .exe umbenennen
//! (unter Windows erlaubt) → neue .exe an ihre Stelle → neu starten.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = "whestone/hotkeys";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const ASSET: &str = "hotkeys.exe";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub page: String,
}

fn curl(args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("curl.exe")
        .args(["-sSL", "--fail", "--max-time", "120", "-H", "User-Agent: hotkeys-updater"])
        .args(args)
        .creation_flags(crate::actions::CREATE_NO_WINDOW)
        .output()
        .context("curl.exe konnte nicht gestartet werden")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(out.stdout)
}

fn parse_version(s: &str) -> Vec<u64> {
    s.trim().trim_start_matches(['v', 'V']).split(['.', '-']).map(|p| p.parse().unwrap_or(0)).take(3).collect()
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    parse_version(remote) > parse_version(local)
}

/// Liefert das neueste Release, falls es neuer als die laufende Version ist.
pub fn check() -> Result<Option<Release>> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let body = curl(&["-H", "Accept: application/vnd.github+json", &url]).map_err(|e| {
        if e.to_string().contains("404") {
            anyhow!("Noch kein Release veröffentlicht")
        } else {
            anyhow!("GitHub nicht erreichbar: {e}")
        }
    })?;
    let v: Value = serde_json::from_slice(&body)?;
    let tag = v["tag_name"].as_str().unwrap_or_default();
    if !is_newer(tag, CURRENT) {
        return Ok(None);
    }
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(ASSET)))
        .ok_or_else(|| anyhow!("Release {tag} enthält keine {ASSET}"))?;
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or_else(|| anyhow!("Release {tag}: keine Prüfsumme vorhanden – Update aus Sicherheitsgründen abgebrochen"))?
        .to_ascii_lowercase();
    Ok(Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: v["body"].as_str().unwrap_or_default().trim().to_string(),
        url: asset["browser_download_url"].as_str().unwrap_or_default().to_string(),
        sha256,
        page: v["html_url"].as_str().unwrap_or_default().to_string(),
    }))
}

fn sha256_file(p: &Path) -> Result<String> {
    let data = std::fs::read(p)?;
    Ok(Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect())
}

fn paths() -> Result<(PathBuf, PathBuf, PathBuf)> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| anyhow!("Programmordner unbekannt"))?.to_path_buf();
    Ok((exe, dir.join("hotkeys.new.exe"), dir.join("hotkeys.old.exe")))
}

/// Lädt das Update, prüft es, tauscht die .exe aus und startet die neue Version.
/// Danach muss sich die laufende App beenden.
pub fn install(r: &Release) -> Result<()> {
    if !r.url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        bail!("Unerwartete Download-Adresse: {}", r.url);
    }
    let (exe, new, old) = paths()?;
    let _ = std::fs::remove_file(&new);
    curl(&["-o", &new.display().to_string(), &r.url]).map_err(|e| anyhow!("Download fehlgeschlagen: {e}"))?;

    let got = sha256_file(&new)?;
    if got != r.sha256 {
        let _ = std::fs::remove_file(&new);
        bail!("Prüfsumme stimmt nicht – Download verworfen");
    }

    // Laufende .exe darf umbenannt, aber nicht überschrieben werden
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| anyhow!("Programmdatei kann nicht ersetzt werden ({e}). Liegt sie in einem geschützten Ordner?"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe); // zurückrollen
        bail!("Neue Version konnte nicht installiert werden: {e}");
    }

    let mut args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--after-update" && a != "--minimized").collect();
    args.push("--after-update".into());
    Command::new(&exe).args(&args).spawn().context("Neue Version konnte nicht gestartet werden")?;
    Ok(())
}

/// Reste eines früheren Updates entfernen.
pub fn cleanup() {
    if let Ok((_, new, old)) = paths() {
        let _ = std::fs::remove_file(old);
        let _ = std::fs::remove_file(new);
    }
}
