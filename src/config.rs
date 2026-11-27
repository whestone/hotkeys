//! Konfiguration (config.toml neben der .exe) – lesen, schreiben, Hilfsfunktionen.
//!
//! Ein Eintrag ("Automation") besteht aus
//!   Auslöser (Tastenkürzel, PC-Start, Programm startet/endet, Uhrzeit)
//!   + optionalen Bedingungen ("nur wenn …")
//!   + einer ersten Aktion und beliebig vielen weiteren Schritten (jeweils optional mit "nur wenn …").
//! Die erste Aktion steht flach im Eintrag – dadurch bleiben ältere config.toml-Dateien lesbar.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const EXAMPLE_CONFIG: &str = include_str!("../config.example.toml");

// ---------- Aktionen ----------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    #[default]
    Run,
    Open,
    RunCommand,
    TypeText,
    SendKeys,
    Media,
    LockScreen,
    Wait,
    DiscordOpen,
    DiscordVoice,
    DiscordLeave,
    DiscordMute,
    DiscordDeafen,
}

impl ActionKind {
    /// Aktionen gruppiert für das Auswahlmenü
    pub const GROUPS: [(&'static str, &'static [ActionKind]); 5] = [
        ("Programme & Dateien", &[ActionKind::Run, ActionKind::Open, ActionKind::RunCommand]),
        ("Eingabe", &[ActionKind::TypeText, ActionKind::SendKeys]),
        ("System", &[ActionKind::Media, ActionKind::LockScreen]),
        ("Ablauf", &[ActionKind::Wait]),
        (
            "Discord",
            &[
                ActionKind::DiscordOpen,
                ActionKind::DiscordVoice,
                ActionKind::DiscordLeave,
                ActionKind::DiscordMute,
                ActionKind::DiscordDeafen,
            ],
        ),
    ];

    pub fn label(self) -> &'static str {
        match self {
            ActionKind::Run => "Programm starten",
            ActionKind::Open => "Datei / Ordner / URL öffnen",
            ActionKind::RunCommand => "Befehl ausführen",
            ActionKind::TypeText => "Text einfügen",
            ActionKind::SendKeys => "Tastenkombination senden",
            ActionKind::Media => "Medien & Lautstärke",
            ActionKind::LockScreen => "Bildschirm sperren",
            ActionKind::Wait => "Warten",
            ActionKind::DiscordOpen => "Discord: Channel anzeigen",
            ActionKind::DiscordVoice => "Discord: Voice-Channel joinen",
            ActionKind::DiscordLeave => "Discord: Voice verlassen",
            ActionKind::DiscordMute => "Discord: Mikrofon stumm umschalten",
            ActionKind::DiscordDeafen => "Discord: Ton aus umschalten",
        }
    }

    pub fn needs_discord_rpc(self) -> bool {
        matches!(
            self,
            ActionKind::DiscordVoice | ActionKind::DiscordLeave | ActionKind::DiscordMute | ActionKind::DiscordDeafen
        )
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum MediaKey {
    #[default]
    PlayPause,
    Next,
    Previous,
    Stop,
    VolumeUp,
    VolumeDown,
    Mute,
}

impl MediaKey {
    pub const ALL: [MediaKey; 7] = [
        MediaKey::PlayPause,
        MediaKey::Next,
        MediaKey::Previous,
        MediaKey::Stop,
        MediaKey::VolumeUp,
        MediaKey::VolumeDown,
        MediaKey::Mute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MediaKey::PlayPause => "Play / Pause",
            MediaKey::Next => "Nächster Titel",
            MediaKey::Previous => "Vorheriger Titel",
            MediaKey::Stop => "Stopp",
            MediaKey::VolumeUp => "Lauter",
            MediaKey::VolumeDown => "Leiser",
            MediaKey::Mute => "Ton aus / an",
        }
    }

    pub fn is_default(&self) -> bool {
        *self == MediaKey::PlayPause
    }
}

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn is_zero(f: &f32) -> bool {
    *f == 0.0
}

/// Eine Aktion mit allen möglichen Parametern (nur die zur Art passenden werden genutzt).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ActionData {
    #[serde(default)]
    pub action: ActionKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub program: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cwd: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guild_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub channel_id: String,
    /// Anzeigenamen (aus der Discord-Auswahl), nur zur Anzeige
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guild_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub channel_name: String,
    /// Run: läuft das Programm schon, Fenster nach vorne holen statt neu starten
    #[serde(default, skip_serializing_if = "is_false")]
    pub focus_existing: bool,
    /// RunCommand
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// TypeText
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// SendKeys
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub send_keys: String,
    /// Media
    #[serde(default, skip_serializing_if = "MediaKey::is_default")]
    pub media: MediaKey,
    /// Wait (Sekunden)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seconds: f32,
}

impl Default for ActionData {
    fn default() -> Self {
        ActionData {
            action: ActionKind::Run,
            program: String::new(),
            args: Vec::new(),
            cwd: String::new(),
            target: String::new(),
            guild_id: String::new(),
            channel_id: String::new(),
            guild_name: String::new(),
            channel_name: String::new(),
            focus_existing: false,
            command: String::new(),
            hidden: false,
            text: String::new(),
            send_keys: String::new(),
            media: MediaKey::PlayPause,
            seconds: 0.0,
        }
    }
}

// ---------- Auslöser ----------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    #[default]
    Hotkey,
    Startup,
    ProcessStart,
    ProcessExit,
    Time,
}

impl TriggerKind {
    pub const ALL: [TriggerKind; 5] =
        [TriggerKind::Hotkey, TriggerKind::Startup, TriggerKind::ProcessStart, TriggerKind::ProcessExit, TriggerKind::Time];

    pub fn label(self) -> &'static str {
        match self {
            TriggerKind::Hotkey => "Tastenkürzel",
            TriggerKind::Startup => "Beim PC-Start",
            TriggerKind::ProcessStart => "Wenn ein Programm startet",
            TriggerKind::ProcessExit => "Wenn ein Programm beendet wird",
            TriggerKind::Time => "Zu einer Uhrzeit",
        }
    }

    pub fn is_default(&self) -> bool {
        *self == TriggerKind::Hotkey
    }
}

// ---------- Bedingungen ----------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum CondKind {
    #[default]
    ProcessRunning,
    ProcessNotRunning,
    ForegroundApp,
    TimeBetween,
}

impl CondKind {
    pub const ALL: [CondKind; 4] =
        [CondKind::ProcessRunning, CondKind::ProcessNotRunning, CondKind::ForegroundApp, CondKind::TimeBetween];

    pub fn label(self) -> &'static str {
        match self {
            CondKind::ProcessRunning => "Programm läuft",
            CondKind::ProcessNotRunning => "Programm läuft nicht",
            CondKind::ForegroundApp => "Programm ist im Vordergrund",
            CondKind::TimeBetween => "Uhrzeit / Wochentag",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Condition {
    #[serde(default)]
    pub kind: CondKind,
    /// Programmname, z.B. "discord.exe"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub program: String,
    /// "HH:MM"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// Wochentage 0 = Mo … 6 = So; leer = jeden Tag
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<u8>,
}

/// Weiterer Schritt einer Automation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Step {
    #[serde(flatten)]
    pub act: ActionData,
    /// optional: Schritt nur ausführen, wenn …
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
}

// ---------- Eintrag ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Binding {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "TriggerKind::is_default")]
    pub trigger: TriggerKind,
    /// Tastenkürzel (Auslöser Hotkey)
    #[serde(default)]
    pub keys: String,
    /// Programm für ProcessStart/ProcessExit
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trigger_program: String,
    /// Uhrzeit "HH:MM" für Time
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
    /// Wochentage für Time (leer = täglich)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<u8>,
    /// erste Aktion (flach, kompatibel zu älteren Versionen)
    #[serde(flatten)]
    pub act: ActionData,
    #[serde(default, rename = "condition", skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    #[serde(default, rename = "step", skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
}

impl Default for Binding {
    fn default() -> Self {
        Binding {
            name: "Neuer Eintrag".into(),
            enabled: true,
            trigger: TriggerKind::Hotkey,
            keys: String::new(),
            trigger_program: String::new(),
            time: String::new(),
            days: Vec::new(),
            act: ActionData::default(),
            conditions: Vec::new(),
            steps: Vec::new(),
        }
    }
}

impl Binding {
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            self.act.action.label()
        } else {
            &self.name
        }
    }

    /// Alle Aktionen der Kette (erste + Schritte)
    pub fn all_actions(&self) -> impl Iterator<Item = &ActionData> {
        std::iter::once(&self.act).chain(self.steps.iter().map(|s| &s.act))
    }
}

// ---------- Discord / Einstellungen ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DiscordConfig {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default = "default_redirect")]
    pub redirect_uri: String,
}

fn default_redirect() -> String {
    "http://localhost".into()
}

impl Default for DiscordConfig {
    fn default() -> Self {
        DiscordConfig { client_id: String::new(), client_secret: String::new(), redirect_uri: default_redirect() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    /// beim Start automatisch nach Updates suchen
    #[serde(default = "yes")]
    pub auto_update_check: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { auto_update_check: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Config {
    #[serde(default, rename = "hotkey")]
    pub hotkeys: Vec<Binding>,
    #[serde(default)]
    pub discord: DiscordConfig,
    #[serde(default)]
    pub settings: Settings,
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Erstes Argument, das kein Schalter ist, oder config.toml neben der .exe.
pub fn default_path() -> PathBuf {
    std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| exe_dir().join("config.toml"))
}

pub fn load(path: &Path) -> Result<Config> {
    if !path.exists() {
        std::fs::write(path, EXAMPLE_CONFIG).with_context(|| format!("Konnte {} nicht anlegen", path.display()))?;
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("Konnte {} nicht lesen", path.display()))?;
    toml::from_str(&text).with_context(|| format!("Fehler in {}", path.display()))
}

pub fn save(path: &Path, cfg: &Config) -> Result<()> {
    let body = toml::to_string_pretty(cfg)?;
    let text = format!("# Hotkeys – wird von der App verwaltet, kann aber auch von Hand bearbeitet werden.\n\n{body}");
    std::fs::write(path, text).with_context(|| format!("Konnte {} nicht speichern", path.display()))
}

/// Zerlegt eine Argumentzeile, "Anführungszeichen" halten Leerzeichen zusammen.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

pub fn join_args(args: &[String]) -> String {
    args.iter()
        .map(|a| if a.is_empty() || a.contains(char::is_whitespace) { format!("\"{a}\"") } else { a.clone() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "HH:MM" → Minuten seit Mitternacht
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speichern_und_laden_ergibt_dasselbe() {
        let mut b = Binding { name: "Test".into(), trigger: TriggerKind::Time, time: "08:00".into(), days: vec![0, 4], ..Default::default() };
        b.act.action = ActionKind::TypeText;
        b.act.text = "hallo\nwelt".into();
        b.conditions.push(Condition { kind: CondKind::TimeBetween, from: "07:00".into(), to: "09:00".into(), ..Default::default() });
        b.steps.push(Step { act: ActionData { action: ActionKind::Wait, seconds: 1.5, ..Default::default() }, only_if: None });
        b.steps.push(Step {
            act: ActionData { action: ActionKind::DiscordVoice, guild_name: "Gilde".into(), channel_id: "123".into(), ..Default::default() },
            only_if: Some(Condition { kind: CondKind::ProcessRunning, program: "discord.exe".into(), ..Default::default() }),
        });
        let cfg = Config { hotkeys: vec![b, Binding::default()], ..Default::default() };
        let text = toml::to_string_pretty(&cfg).expect("serialisieren");
        let back: Config = toml::from_str(&text).expect(&text);
        assert_eq!(back, cfg, "\n{text}");
    }

    #[test]
    fn alte_konfiguration_bleibt_lesbar() {
        let old = "[[hotkey]]\nname = \"Editor\"\nkeys = \"ctrl+alt+n\"\naction = \"run\"\nprogram = \"notepad.exe\"\n";
        let c: Config = toml::from_str(old).unwrap();
        assert_eq!(c.hotkeys[0].act.program, "notepad.exe");
        assert_eq!(c.hotkeys[0].trigger, TriggerKind::Hotkey);
    }
}

pub const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

pub fn describe_days(days: &[u8]) -> String {
    let mut d: Vec<u8> = days.iter().copied().filter(|&d| d < 7).collect();
    d.sort_unstable();
    d.dedup();
    match d.as_slice() {
        [] | [0, 1, 2, 3, 4, 5, 6] => "täglich".into(),
        [0, 1, 2, 3, 4] => "Mo–Fr".into(),
        [5, 6] => "Sa, So".into(),
        _ => d.iter().map(|&i| WEEKDAYS[i as usize]).collect::<Vec<_>>().join(", "),
    }
}
