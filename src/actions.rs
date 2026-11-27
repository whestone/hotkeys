//! Ausführen der Aktionen, Bedingungen prüfen und kleine Windows-Helfer.

use crate::config::{describe_days, parse_hhmm, ActionData, ActionKind, Binding, CondKind, Condition, DiscordConfig, MediaKey, TriggerKind};
use crate::{discord, input, system};
use anyhow::{bail, Result};
use std::os::windows::process::CommandExt;
use std::process::Command;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------- Beschreibungen ----------

pub fn describe(a: &ActionData) -> String {
    match a.action {
        ActionKind::Run if a.focus_existing => format!("wechsle zu / starte {}", or_dash(&a.program)),
        ActionKind::Run => format!("starte {}", or_dash(&a.program)),
        ActionKind::Open => format!("öffne {}", or_dash(&a.target)),
        ActionKind::RunCommand => format!("führe aus: {}", or_dash(first_line(&a.command))),
        ActionKind::TypeText => format!("tippt „{}“", shorten(first_line(&a.text), 40)),
        ActionKind::SendKeys => format!("sendet {}", or_dash(&a.send_keys)),
        ActionKind::Media => a.media.label().to_string(),
        ActionKind::LockScreen => "sperrt den Bildschirm".into(),
        ActionKind::Wait => format!("wartet {} s", fmt_secs(a.seconds)),
        ActionKind::DiscordOpen => format!("zeige {}", discord_target(a)),
        ActionKind::DiscordVoice => format!("joine {}", discord_target(a)),
        ActionKind::DiscordLeave => "Voice verlassen".into(),
        ActionKind::DiscordMute => "Mikrofon stumm an/aus".into(),
        ActionKind::DiscordDeafen => "Ton aus an/aus".into(),
    }
}

/// "Server › Channel" wenn Namen bekannt, sonst die Channel-ID
pub fn discord_target(a: &ActionData) -> String {
    match (a.guild_name.trim(), a.channel_name.trim()) {
        ("", "") => format!("Channel {}", or_dash(&a.channel_id)),
        ("", c) => c.to_string(),
        (g, "") => format!("{g} › {}", or_dash(&a.channel_id)),
        (g, c) => format!("{g} › {c}"),
    }
}

pub fn describe_trigger(b: &Binding) -> String {
    match b.trigger {
        TriggerKind::Hotkey => if b.keys.trim().is_empty() { "kein Tastenkürzel".into() } else { b.keys.clone() },
        TriggerKind::Startup => "beim PC-Start".into(),
        TriggerKind::ProcessStart => format!("wenn {} startet", or_dash(&b.trigger_program)),
        TriggerKind::ProcessExit => format!("wenn {} beendet wird", or_dash(&b.trigger_program)),
        TriggerKind::Time => format!("um {} · {}", or_dash(&b.time), describe_days(&b.days)),
    }
}

pub fn describe_condition(c: &Condition) -> String {
    match c.kind {
        CondKind::ProcessRunning => format!("{} läuft", or_dash(&c.program)),
        CondKind::ProcessNotRunning => format!("{} läuft nicht", or_dash(&c.program)),
        CondKind::ForegroundApp => format!("{} ist im Vordergrund", or_dash(&c.program)),
        CondKind::TimeBetween => format!("{}–{} · {}", or_dash(&c.from), or_dash(&c.to), describe_days(&c.days)),
    }
}

fn fmt_secs(s: f32) -> String {
    if s.fract() == 0.0 {
        format!("{}", s as i64)
    } else {
        format!("{s:.1}")
    }
}

fn or_dash(s: &str) -> &str {
    if s.trim().is_empty() {
        "–"
    } else {
        s.trim()
    }
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("").trim()
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max).collect::<String>())
    } else {
        s.to_string()
    }
}

// ---------- Prüfen ----------

/// Prüft, ob alle nötigen Felder einer Aktion ausgefüllt sind.
pub fn validate(a: &ActionData) -> Result<()> {
    let need = |v: &str, what: &str| -> Result<()> {
        if v.trim().is_empty() {
            bail!("{what} fehlt");
        }
        Ok(())
    };
    let is_id = |v: &str, what: &str| -> Result<()> {
        need(v, what)?;
        if !v.trim().chars().all(|c| c.is_ascii_digit()) {
            bail!("{what} darf nur Ziffern enthalten");
        }
        Ok(())
    };
    match a.action {
        ActionKind::Run => need(&a.program, "Programm"),
        ActionKind::Open => need(&a.target, "Ziel"),
        ActionKind::DiscordOpen => {
            is_id(&a.guild_id, "Server")?;
            is_id(&a.channel_id, "Channel")
        }
        ActionKind::DiscordVoice => is_id(&a.channel_id, "Voice-Channel"),
        ActionKind::RunCommand => need(&a.command, "Befehl"),
        ActionKind::TypeText => {
            if a.text.is_empty() {
                bail!("Text fehlt");
            }
            Ok(())
        }
        ActionKind::SendKeys => {
            need(&a.send_keys, "Zu sendende Tastenkombination")?;
            input::parse_combo(&a.send_keys).map(|_| ())
        }
        ActionKind::Wait => {
            if !(a.seconds > 0.0 && a.seconds <= 3600.0) {
                bail!("Wartezeit muss zwischen 0 und 3600 Sekunden liegen");
            }
            Ok(())
        }
        ActionKind::Media
        | ActionKind::LockScreen
        | ActionKind::DiscordLeave
        | ActionKind::DiscordMute
        | ActionKind::DiscordDeafen => Ok(()),
    }
}

pub fn validate_condition(c: &Condition) -> Result<()> {
    match c.kind {
        CondKind::ProcessRunning | CondKind::ProcessNotRunning | CondKind::ForegroundApp => {
            if c.program.trim().is_empty() {
                bail!("Bedingung: Programm fehlt");
            }
        }
        CondKind::TimeBetween => {
            if !c.from.trim().is_empty() && parse_hhmm(&c.from).is_none() {
                bail!("Bedingung: Uhrzeit „von“ im Format HH:MM angeben");
            }
            if !c.to.trim().is_empty() && parse_hhmm(&c.to).is_none() {
                bail!("Bedingung: Uhrzeit „bis“ im Format HH:MM angeben");
            }
        }
    }
    Ok(())
}

/// Prüft Auslöser, Bedingungen und alle Aktionen eines Eintrags.
pub fn validate_binding(b: &Binding) -> Result<()> {
    match b.trigger {
        TriggerKind::Hotkey => {
            if b.keys.trim().is_empty() {
                bail!("kein Tastenkürzel festgelegt");
            }
        }
        TriggerKind::ProcessStart | TriggerKind::ProcessExit => {
            if b.trigger_program.trim().is_empty() {
                bail!("Programm für den Auslöser fehlt");
            }
        }
        TriggerKind::Time => {
            if parse_hhmm(&b.time).is_none() {
                bail!("Uhrzeit im Format HH:MM angeben");
            }
        }
        TriggerKind::Startup => {}
    }
    for c in &b.conditions {
        validate_condition(c)?;
    }
    for (i, a) in b.all_actions().enumerate() {
        validate(a).map_err(|e| anyhow::anyhow!("Aktion {}: {e}", i + 1))?;
    }
    for s in &b.steps {
        if let Some(c) = &s.only_if {
            validate_condition(c)?;
        }
    }
    Ok(())
}

/// Ist die Bedingung jetzt erfüllt?
pub fn check(c: &Condition) -> bool {
    let exe = system::normalize_exe(&c.program);
    match c.kind {
        CondKind::ProcessRunning => system::running_exes().contains(&exe),
        CondKind::ProcessNotRunning => !system::running_exes().contains(&exe),
        CondKind::ForegroundApp => system::foreground_exe().as_deref() == Some(exe.as_str()),
        CondKind::TimeBetween => {
            let now = system::now();
            if !c.days.is_empty() && !c.days.contains(&now.weekday) {
                return false;
            }
            let from = parse_hhmm(&c.from).unwrap_or(0);
            let to = parse_hhmm(&c.to).unwrap_or(24 * 60);
            if from <= to {
                (from..to).contains(&now.minutes)
            } else {
                // über Mitternacht, z.B. 22:00–06:00
                now.minutes >= from || now.minutes < to
            }
        }
    }
}

pub fn conditions_met(b: &Binding) -> bool {
    b.conditions.iter().all(check)
}

// ---------- Ausführen ----------

pub fn execute(a: &ActionData, dc: &DiscordConfig) -> Result<()> {
    validate(a)?;
    match a.action {
        ActionKind::Run => {
            if a.focus_existing && input::focus_program(&a.program) {
                return Ok(());
            }
            let mut cmd = Command::new(a.program.trim());
            cmd.args(&a.args);
            if !a.cwd.trim().is_empty() {
                cmd.current_dir(a.cwd.trim());
            }
            match cmd.spawn() {
                Ok(_) => Ok(()),
                // Fallback über die Shell, z.B. für .lnk-Dateien oder App-Aliase
                Err(_) => shell_open(a.program.trim(), &crate::config::join_args(&a.args), &a.cwd),
            }
        }
        ActionKind::Open => shell_open(a.target.trim(), "", ""),
        ActionKind::DiscordOpen => {
            shell_open(&format!("discord://-/channels/{}/{}", a.guild_id.trim(), a.channel_id.trim()), "", "")
        }
        ActionKind::DiscordVoice => discord::select_voice_channel(dc, Some(a.channel_id.trim())),
        ActionKind::DiscordLeave => discord::select_voice_channel(dc, None),
        ActionKind::DiscordMute => discord::toggle_voice_setting(dc, "mute"),
        ActionKind::DiscordDeafen => discord::toggle_voice_setting(dc, "deaf"),
        ActionKind::RunCommand => {
            // Mehrzeilige Befehle werden mit && verkettet
            let line = a.command.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" && ");
            let mut cmd = Command::new("cmd.exe");
            if !a.cwd.trim().is_empty() {
                cmd.current_dir(a.cwd.trim());
            }
            if a.hidden {
                cmd.raw_arg(format!("/S /C \"{line}\""));
                cmd.creation_flags(CREATE_NO_WINDOW);
            } else {
                // eigenes Konsolenfenster, das am Ende auf eine Taste wartet
                cmd.raw_arg(format!("/S /C \"({line}) & pause\""));
                cmd.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
            }
            cmd.spawn()?;
            Ok(())
        }
        ActionKind::TypeText => input::type_text(&a.text),
        ActionKind::SendKeys => input::send_combo(&a.send_keys),
        ActionKind::Media => input::press_vk(match a.media {
            MediaKey::PlayPause => 0xB3,
            MediaKey::Next => 0xB0,
            MediaKey::Previous => 0xB1,
            MediaKey::Stop => 0xB2,
            MediaKey::VolumeUp => 0xAF,
            MediaKey::VolumeDown => 0xAE,
            MediaKey::Mute => 0xAD,
        }),
        ActionKind::LockScreen => input::lock_screen(),
        ActionKind::Wait => {
            std::thread::sleep(std::time::Duration::from_secs_f32(a.seconds.clamp(0.0, 3600.0)));
            Ok(())
        }
    }
}

/// Führt die ganze Kette aus. `log(text, ist_fehler)` meldet jeden Schritt.
/// Ein fehlgeschlagener Schritt bricht die Kette nicht ab.
pub fn run_chain(b: &Binding, dc: &DiscordConfig, log: &dyn Fn(String, bool)) {
    let total = 1 + b.steps.len();
    let steps = std::iter::once((&b.act, None)).chain(b.steps.iter().map(|s| (&s.act, s.only_if.as_ref())));
    for (i, (a, only_if)) in steps.enumerate() {
        let prefix = if total > 1 { format!("{} [{}/{}]", b.title(), i + 1, total) } else { b.title().to_string() };
        if let Some(c) = only_if {
            if !check(c) {
                log(format!("↷ {prefix}: übersprungen ({} trifft nicht zu)", describe_condition(c)), false);
                continue;
            }
        }
        match execute(a, dc) {
            Ok(()) => {
                if a.action != ActionKind::Wait {
                    log(format!("▶ {prefix} – {}", describe(a)), false)
                }
            }
            Err(e) => log(format!("✕ {prefix} – {}: {e:#}", describe(a)), true),
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Öffnet Dateien, Ordner, Verknüpfungen und URLs (inkl. discord://) wie ein Doppelklick.
pub fn shell_open(target: &str, params: &str, dir: &str) -> Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide("open");
    let file = wide(target);
    let par = wide(params);
    let d = wide(dir.trim());
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            if params.is_empty() { std::ptr::null() } else { par.as_ptr() },
            if dir.trim().is_empty() { std::ptr::null() } else { d.as_ptr() },
            SW_SHOWNORMAL,
        )
    };
    let code = res as isize;
    if code <= 32 {
        let why = match code {
            2 => "Datei nicht gefunden",
            3 => "Pfad nicht gefunden",
            5 => "Zugriff verweigert",
            31 => "keine Anwendung für diesen Typ registriert",
            _ => "unbekannter Fehler",
        };
        bail!("\"{target}\" konnte nicht geöffnet werden: {why} (Code {code})");
    }
    Ok(())
}

// ---------- Autostart (HKCU\...\Run) ----------

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Hotkeys";

fn reg(args: &[&str]) -> bool {
    Command::new("reg.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn autostart_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", RUN_VALUE])
}

pub fn set_autostart(on: bool) -> Result<()> {
    let ok = if on {
        let exe = std::env::current_exe()?;
        let data = format!("\"{}\" --minimized", exe.display());
        reg(&["add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &data, "/f"])
    } else {
        reg(&["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])
    };
    if !ok {
        bail!("Autostart konnte nicht geändert werden");
    }
    Ok(())
}

// ---------- Sonstiges ----------

pub fn local_time() -> String {
    let n = system::now();
    format!("{:02}:{:02}:{:02}", n.minutes / 60, n.minutes % 60, n.second)
}

/// true, wenn bereits eine Instanz läuft. Nach einem Update wartet die neue Instanz
/// bis zu 10 Sekunden, bis die alte beendet ist.
pub fn already_running(wait_for_previous: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = wide("Local\\HotkeysApp.SingleInstance");
    let tries = if wait_for_previous { 50 } else { 1 };
    for _ in 0..tries {
        unsafe {
            // Handle bleibt absichtlich offen, bis der Prozess endet.
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return false;
            }
            CloseHandle(h);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    true
}

pub fn message_box(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    let t = wide(text);
    let c = wide("Hotkeys");
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}
