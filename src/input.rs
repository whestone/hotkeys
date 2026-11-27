//! Tastatur-Simulation (SendInput), Medientasten und Fenster-Fokus.

use anyhow::{anyhow, bail, Result};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const VK_SHIFT_: u16 = 0x10;
const VK_CONTROL_: u16 = 0x11;
const VK_MENU_: u16 = 0x12;
const VK_LWIN_: u16 = 0x5B;
const VK_RWIN_: u16 = 0x5C;

/// Wartet, bis der Nutzer die Tasten des auslösenden Shortcuts losgelassen hat –
/// sonst würden z.B. Strg+Alt mit dem simulierten Text kombiniert.
pub fn wait_for_modifiers_released() {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        let down = [VK_SHIFT_, VK_CONTROL_, VK_MENU_, VK_LWIN_, VK_RWIN_]
            .iter()
            .any(|&vk| unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0);
        if !down {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    std::thread::sleep(Duration::from_millis(30));
}

fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn is_extended(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 // PageUp, PageDown, End, Home, Pfeiltasten
            | 0x2D | 0x2E // Insert, Delete
            | 0x5B | 0x5C | 0x5D // Win, Menü
            | 0x6F // Numpad /
            | 0x90 // NumLock
            | 0xA3 | 0xA5 // rechte Strg/Alt
            | 0xAD..=0xB7 // Lautstärke/Medien
    )
}

fn send(inputs: &[INPUT]) -> Result<()> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        bail!("Eingabe wurde blockiert (z.B. von einem Programm mit Administratorrechten)");
    }
    Ok(())
}

fn tap(vk: u16, out: &mut Vec<INPUT>) {
    let ext = if is_extended(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
    out.push(key_input(vk, 0, ext));
    out.push(key_input(vk, 0, ext | KEYEVENTF_KEYUP));
}

/// Drückt eine einzelne virtuelle Taste (z.B. Medientasten).
pub fn press_vk(vk: u16) -> Result<()> {
    let mut v = Vec::new();
    tap(vk, &mut v);
    send(&v)
}

/// Tippt beliebigen Unicode-Text an der aktuellen Cursorposition.
pub fn type_text(text: &str) -> Result<()> {
    wait_for_modifiers_released();
    let mut v = Vec::new();
    let text = text.replace("\r\n", "\n");
    for ch in text.chars() {
        match ch {
            '\n' => tap(0x0D, &mut v),
            '\t' => tap(0x09, &mut v),
            _ => {
                let mut buf = [0u16; 2];
                for unit in ch.encode_utf16(&mut buf) {
                    v.push(key_input(0, *unit, KEYEVENTF_UNICODE));
                    v.push(key_input(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
    }
    send(&v)
}

/// Name → virtueller Tastencode (gleiche Schreibweise wie bei den Shortcuts).
fn vk_from_name(name: &str) -> Option<u16> {
    let n = name.trim().to_ascii_lowercase();
    let n = n.strip_prefix("key").filter(|s| s.len() == 1).unwrap_or(&n).to_string();
    let n = n.strip_prefix("digit").filter(|s| s.len() == 1).map(str::to_string).unwrap_or(n);
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_lowercase() {
            return Some(c.to_ascii_uppercase() as u16);
        }
        if c.is_ascii_digit() {
            return Some(c as u16);
        }
    }
    if let Some(num) = n.strip_prefix('f').and_then(|s| s.parse::<u16>().ok()) {
        if (1..=24).contains(&num) {
            return Some(0x70 + num - 1);
        }
    }
    if let Some(num) = n.strip_prefix("numpad").and_then(|s| s.parse::<u16>().ok()) {
        if num <= 9 {
            return Some(0x60 + num);
        }
    }
    Some(match n.as_str() {
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "space" => 0x20,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "up" | "arrowup" => 0x26,
        "down" | "arrowdown" => 0x28,
        "left" | "arrowleft" => 0x25,
        "right" | "arrowright" => 0x27,
        "printscreen" | "print" => 0x2C,
        "pause" => 0x13,
        "capslock" => 0x14,
        "minus" => 0xBD,
        "equal" | "plus" => 0xBB,
        "comma" => 0xBC,
        "period" => 0xBE,
        "semicolon" => 0xBA,
        "slash" => 0xBF,
        "backslash" => 0xDC,
        "backquote" => 0xC0,
        "bracketleft" => 0xDB,
        "bracketright" => 0xDD,
        "quote" => 0xDE,
        "numpadadd" => 0x6B,
        "numpadsubtract" => 0x6D,
        "numpadmultiply" => 0x6A,
        "numpaddivide" => 0x6F,
        "numpaddecimal" => 0x6E,
        _ => return None,
    })
}

/// "ctrl+shift+m" → (Modifikatoren, Taste)
pub fn parse_combo(combo: &str) -> Result<(Vec<u16>, u16)> {
    let mut mods = Vec::new();
    let mut key = None;
    for part in combo.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "strg" => mods.push(VK_CONTROL_),
            "alt" | "option" => mods.push(VK_MENU_),
            "shift" => mods.push(VK_SHIFT_),
            "super" | "win" | "meta" | "cmd" => mods.push(VK_LWIN_),
            _ => {
                if key.is_some() {
                    bail!("mehr als eine normale Taste in \"{combo}\"");
                }
                key = Some(vk_from_name(part).ok_or_else(|| anyhow!("unbekannte Taste \"{part}\""))?);
            }
        }
    }
    let key = key.ok_or_else(|| anyhow!("keine Taste angegeben"))?;
    Ok((mods, key))
}

/// Sendet eine Tastenkombination an das aktive Fenster.
pub fn send_combo(combo: &str) -> Result<()> {
    let (mods, key) = parse_combo(combo)?;
    wait_for_modifiers_released();
    let mut v = Vec::new();
    for &m in &mods {
        v.push(key_input(m, 0, if is_extended(m) { KEYEVENTF_EXTENDEDKEY } else { 0 }));
    }
    tap(key, &mut v);
    for &m in mods.iter().rev() {
        v.push(key_input(m, 0, KEYEVENTF_KEYUP | if is_extended(m) { KEYEVENTF_EXTENDEDKEY } else { 0 }));
    }
    send(&v)
}

/// Reicht ein Tastenkürzel an das aktive Programm weiter (wenn keine Bedingung zutraf).
/// Zusatztasten, die der Nutzer noch hält, werden nicht erneut gedrückt.
pub fn passthrough(combo: &str) -> Result<()> {
    let (mods, key) = parse_combo(combo)?;
    let held = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
    let missing: Vec<u16> = mods.into_iter().filter(|&m| !held(m)).collect();
    let mut v = Vec::new();
    for &m in &missing {
        v.push(key_input(m, 0, 0));
    }
    tap(key, &mut v);
    for &m in missing.iter().rev() {
        v.push(key_input(m, 0, KEYEVENTF_KEYUP));
    }
    send(&v)
}

// ---------- Fenster eines laufenden Programms finden ----------

struct Search {
    exe: String,
    found: HWND,
    /// sichtbares Hauptfenster ohne Titel – nur falls nichts Besseres gefunden wird
    fallback: HWND,
}

pub fn process_exe(hwnd: HWND) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(|s| s.to_ascii_lowercase())
    }
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let s = &mut *(lparam as *mut Search);
    // nur sichtbare Hauptfenster (keine Tool-/Unterfenster)
    if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
        return 1;
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW != 0 {
        return 1;
    }
    if process_exe(hwnd).as_deref() != Some(s.exe.as_str()) {
        return 1;
    }
    if GetWindowTextLengthW(hwnd) > 0 {
        s.found = hwnd;
        return 0;
    }
    if s.fallback.is_null() {
        s.fallback = hwnd;
    }
    1
}

/// Holt das Fenster des Programms nach vorne; ist es schon vorne, wird es minimiert.
/// Gibt `false` zurück, wenn kein Fenster gefunden wurde.
pub fn focus_program(program: &str) -> bool {
    let exe = program.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    if !exe.ends_with(".exe") {
        return false;
    }
    let mut s = Search { exe, found: std::ptr::null_mut(), fallback: std::ptr::null_mut() };
    unsafe { EnumWindows(Some(enum_proc), &mut s as *mut Search as LPARAM) };
    let hwnd = if s.found.is_null() { s.fallback } else { s.found };
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if GetForegroundWindow() == hwnd {
            ShowWindow(hwnd, SW_MINIMIZE);
            return true;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        // Windows erlaubt Fokuswechsel nur eingeschränkt – kurz an den Vordergrund-Thread koppeln
        use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        if attached {
            AttachThreadInput(me, fg_thread, 0);
        }
    }
    true
}

pub fn lock_screen() -> Result<()> {
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    if unsafe { LockWorkStation() } == 0 {
        bail!("Bildschirm konnte nicht gesperrt werden");
    }
    Ok(())
}
