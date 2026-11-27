use std::path::{Path, PathBuf};

#[path = "src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    let target = std::env::var("TARGET").unwrap_or_default();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    if target.contains("windows") {
        embed_icon(&target, &out);
    }
    if target.ends_with("windows-gnu") {
        shlwapi_for_gnu_ld(&out);
    }
}

// Die mit Rust (x86_64-pc-windows-gnu) mitgelieferte MinGW-Toolchain enthält keine
// libshlwapi.a, die von egui (über das Crate `webbrowser`) benötigt wird.
// GNU ld kann aber direkt gegen eine DLL linken – daher legen wir shlwapi.dll in
// einen eigenen Suchordner. Mit der MSVC-Toolchain ist das nicht nötig.
fn shlwapi_for_gnu_ld(out: &Path) {
    let dir = out.join("implib");
    std::fs::create_dir_all(&dir).unwrap();
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let src = Path::new(&sysroot).join("System32").join("shlwapi.dll");
    if std::fs::copy(&src, dir.join("shlwapi.dll")).is_ok() {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
}

// ---------------------------------------------------------------------------
// Symbol der .exe (Explorer, Verknüpfungen, Alt+Tab)
//
// Normalerweise erledigt das ein Ressourcen-Compiler (rc.exe / windres). Der fehlt
// in der GNU-Toolchain ohne C-Compiler, deshalb schreiben wir das COFF-Objekt mit
// der Ressource selbst – im selben Aufbau wie cvtres.exe (.rsrc$01 = Verzeichnis,
// .rsrc$02 = Daten). Das versteht GNU ld genauso wie link.exe.
// ---------------------------------------------------------------------------

const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const LANG_NEUTRAL: u32 = 0;

fn embed_icon(target: &str, out: &Path) {
    let (machine, reloc_addr32nb) = if target.starts_with("x86_64") {
        (0x8664u16, 3u16) // IMAGE_REL_AMD64_ADDR32NB
    } else if target.starts_with("i686") || target.starts_with("i586") {
        (0x014c, 7) // IMAGE_REL_I386_DIR32NB
    } else if target.starts_with("aarch64") {
        (0xaa64, 2) // IMAGE_REL_ARM64_ADDR32NB
    } else {
        return;
    };

    // Ressourcen: je Größe ein RT_ICON (ID 1..n) und eine RT_GROUP_ICON (ID 1)
    let images: Vec<Vec<u8>> = ICON_SIZES.iter().map(|&s| dib(s, &icon::render(s))).collect();
    let mut group = Vec::new();
    push16(&mut group, 0); // reserviert
    push16(&mut group, 1); // Typ: Symbol
    push16(&mut group, images.len() as u16);
    for (i, (&s, img)) in ICON_SIZES.iter().zip(&images).enumerate() {
        let b = if s >= 256 { 0 } else { s as u8 };
        group.extend_from_slice(&[b, b, 0, 0]);
        push16(&mut group, 1); // Ebenen
        push16(&mut group, 32); // Bit pro Pixel
        push32(&mut group, img.len() as u32);
        push16(&mut group, (i + 1) as u16);
    }

    let mut resources: Vec<(u32, Vec<(u32, &[u8])>)> = vec![(
        RT_ICON,
        images.iter().enumerate().map(|(i, d)| ((i + 1) as u32, d.as_slice())).collect(),
    )];
    resources.push((RT_GROUP_ICON, vec![(1, group.as_slice())]));

    // .rsrc$02: Rohdaten, jeweils auf 8 Byte ausgerichtet
    let mut data = Vec::new();
    let mut data_offsets = Vec::new();
    for (_, entries) in &resources {
        for (_, bytes) in entries {
            data_offsets.push(data.len() as u32);
            data.extend_from_slice(bytes);
            while data.len() % 8 != 0 {
                data.push(0);
            }
        }
    }

    // .rsrc$01: Verzeichnisbaum Typ → ID → Sprache → Datenbeschreibung.
    // Erst alle Verzeichnisse, dann alle Datenbeschreibungen (Offsets vorab berechnet).
    let dir_size = |n: usize| 16 + 8 * n as u32;
    let n_types = resources.len();
    let n_items: usize = resources.iter().map(|(_, e)| e.len()).sum();
    let mut off = dir_size(n_types);
    let mut type_dir_off = Vec::new();
    for (_, entries) in &resources {
        type_dir_off.push(off);
        off += dir_size(entries.len());
    }
    let lang_dir_start = off;
    let data_entry_start = lang_dir_start + n_items as u32 * dir_size(1);

    let mut dir = Vec::new();
    let mut relocs = Vec::new(); // Offsets in .rsrc$01, die auf .rsrc$02 zeigen
    let header = |v: &mut Vec<u8>, ids: usize| {
        push32(v, 0); // Characteristics
        push32(v, 0); // TimeDateStamp
        push32(v, 0); // Version
        push16(v, 0); // benannte Einträge
        push16(v, ids as u16);
    };
    header(&mut dir, n_types);
    for ((ty, _), &o) in resources.iter().zip(&type_dir_off) {
        push32(&mut dir, *ty);
        push32(&mut dir, 0x8000_0000 | o);
    }
    let mut item = 0u32;
    for (_, entries) in &resources {
        header(&mut dir, entries.len());
        for (id, _) in entries {
            push32(&mut dir, *id);
            push32(&mut dir, 0x8000_0000 | (lang_dir_start + item * dir_size(1)));
            item += 1;
        }
    }
    for i in 0..n_items as u32 {
        header(&mut dir, 1);
        push32(&mut dir, LANG_NEUTRAL);
        push32(&mut dir, data_entry_start + i * 16);
    }
    let mut i = 0;
    for (_, entries) in &resources {
        for (_, bytes) in entries {
            relocs.push(dir.len() as u32);
            push32(&mut dir, data_offsets[i]); // RVA, wird vom Linker verschoben
            push32(&mut dir, bytes.len() as u32);
            push32(&mut dir, 0); // Codepage
            push32(&mut dir, 0);
            i += 1;
        }
    }

    // COFF-Objekt zusammensetzen
    let sections_at = 20 + 2 * 40;
    let dir_at = sections_at as u32;
    let relocs_at = dir_at + dir.len() as u32;
    let data_at = relocs_at + relocs.len() as u32 * 10;
    let symbols_at = data_at + data.len() as u32;

    let mut obj = Vec::new();
    push16(&mut obj, machine);
    push16(&mut obj, 2); // Sektionen
    push32(&mut obj, 0); // Zeitstempel (reproduzierbar)
    push32(&mut obj, symbols_at);
    push32(&mut obj, 2); // Symbole
    push16(&mut obj, 0); // kein Optional Header
    push16(&mut obj, 0);
    let section = |v: &mut Vec<u8>, name: &[u8; 8], size: u32, at: u32, rel_at: u32, n_rel: u16, align: u32| {
        v.extend_from_slice(name);
        push32(v, 0); // VirtualSize
        push32(v, 0); // VirtualAddress
        push32(v, size);
        push32(v, at);
        push32(v, rel_at);
        push32(v, 0); // Zeilennummern
        push16(v, n_rel);
        push16(v, 0);
        push32(v, 0x4000_0040 | align); // lesbar, initialisierte Daten
    };
    section(&mut obj, b".rsrc$01", dir.len() as u32, dir_at, relocs_at, relocs.len() as u16, 0x0030_0000);
    section(&mut obj, b".rsrc$02", data.len() as u32, data_at, 0, 0, 0x0040_0000);
    obj.extend_from_slice(&dir);
    for r in &relocs {
        push32(&mut obj, *r);
        push32(&mut obj, 1); // Symbol 1 = Sektion .rsrc$02
        push16(&mut obj, reloc_addr32nb);
    }
    obj.extend_from_slice(&data);
    for (n, name) in [b".rsrc$01", b".rsrc$02"].iter().enumerate() {
        obj.extend_from_slice(*name);
        push32(&mut obj, 0); // Wert
        push16(&mut obj, (n + 1) as u16); // Sektionsnummer
        push16(&mut obj, 0); // Typ
        obj.extend_from_slice(&[3, 0]); // IMAGE_SYM_CLASS_STATIC, keine Hilfssymbole
    }
    push32(&mut obj, 4); // leere Stringtabelle

    let path = out.join("hotkeys_icon.res.o");
    std::fs::write(&path, &obj).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
}

/// Ein Symbolbild im ICO-Format: BITMAPINFOHEADER, BGRA-Pixel von unten, UND-Maske.
fn dib(size: u32, rgba: &[u8]) -> Vec<u8> {
    let s = size as usize;
    let mask_row = s.div_ceil(32) * 4;
    let mut v = Vec::with_capacity(40 + s * s * 4 + mask_row * s);
    push32(&mut v, 40);
    push32(&mut v, size);
    push32(&mut v, size * 2); // Höhe zählt Farbbild + Maske
    push16(&mut v, 1);
    push16(&mut v, 32);
    push32(&mut v, 0); // BI_RGB
    push32(&mut v, (s * s * 4 + mask_row * s) as u32);
    v.extend_from_slice(&[0; 16]);
    for y in (0..s).rev() {
        for x in 0..s {
            let p = &rgba[(y * s + x) * 4..][..4];
            v.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    v.extend(std::iter::repeat_n(0u8, mask_row * s)); // Transparenz steckt im Alpha
    v
}

fn push16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn push32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
