//! Systemabfragen: laufende Programme, Vordergrund-Programm, lokale Zeit, PC-Start.

use std::collections::HashSet;

/// "Discord" / "C:\…\Discord.exe" → "discord.exe"
pub fn normalize_exe(s: &str) -> String {
    let name = s.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    if name.is_empty() || name.ends_with(".exe") {
        name
    } else {
        format!("{name}.exe")
    }
}

/// Namen aller laufenden Prozesse (klein geschrieben, z.B. "discord.exe").
pub fn running_exes() -> HashSet<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let mut set = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return set;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                set.insert(String::from_utf16_lossy(&e.szExeFile[..len]).to_ascii_lowercase());
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    set
}

/// Programm des aktiven Fensters, z.B. "chrome.exe".
pub fn foreground_exe() -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let h = unsafe { GetForegroundWindow() };
    if h.is_null() {
        return None;
    }
    crate::input::process_exe(h)
}

pub struct Now {
    /// 0 = Montag … 6 = Sonntag
    pub weekday: u8,
    /// Minuten seit Mitternacht
    pub minutes: u32,
    pub second: u32,
    /// "JJJJ-MM-TT"
    pub date: String,
}

pub fn now() -> Now {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    Now {
        weekday: ((t.wDayOfWeek + 6) % 7) as u8, // Windows: 0 = Sonntag
        minutes: t.wHour as u32 * 60 + t.wMinute as u32,
        second: t.wSecond as u32,
        date: format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
    }
}

/// true beim ersten Start von Hotkeys seit dem Hochfahren des PCs.
/// Merkt sich dazu den Startzeitpunkt von Windows in einer kleinen Datei.
pub fn first_start_since_boot() -> bool {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    let uptime = unsafe { GetTickCount64() } / 1000;
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let boot = unix.saturating_sub(uptime);
    let marker = crate::config::exe_dir().join("last_boot.txt");
    let last: Option<u64> = std::fs::read_to_string(&marker).ok().and_then(|s| s.trim().parse().ok());
    // kleine Abweichungen (Zeitsync) tolerieren
    let same_boot = last.is_some_and(|l| l.abs_diff(boot) < 120);
    if !same_boot {
        let _ = std::fs::write(&marker, boot.to_string());
    }
    !same_boot
}
