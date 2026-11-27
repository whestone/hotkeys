//! Hintergrund-Überwachung für Auslöser ohne Tastenkürzel:
//! Programm startet / wird beendet und Uhrzeit.

use crate::config::{parse_hhmm, Binding, TriggerKind};
use crate::system;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Startet den Überwachungs-Thread. `rules` enthält die aktiven, gespeicherten Einträge
/// (wird von der Oberfläche beim Speichern ersetzt), `fire` führt einen Eintrag aus.
pub fn spawn(rules: Arc<Mutex<Vec<Binding>>>, fire: impl Fn(Binding) + Send + 'static) {
    std::thread::spawn(move || {
        let mut prev: Option<HashSet<String>> = None;
        // zuletzt ausgelöste Minute je Uhrzeit-Eintrag ("Datum HH:MM")
        let mut fired_at: HashMap<String, String> = HashMap::new();
        let mut tick: u64 = 0;
        loop {
            let rules_now: Vec<Binding> = rules.lock().unwrap().clone();

            // Programme: alle 2 Sekunden vergleichen
            let watch_procs = rules_now
                .iter()
                .any(|b| matches!(b.trigger, TriggerKind::ProcessStart | TriggerKind::ProcessExit));
            if watch_procs && tick % 2 == 0 {
                let cur = system::running_exes();
                if let Some(old) = &prev {
                    for b in &rules_now {
                        let exe = system::normalize_exe(&b.trigger_program);
                        let hit = match b.trigger {
                            TriggerKind::ProcessStart => cur.contains(&exe) && !old.contains(&exe),
                            TriggerKind::ProcessExit => !cur.contains(&exe) && old.contains(&exe),
                            _ => false,
                        };
                        if hit {
                            fire(b.clone());
                        }
                    }
                }
                prev = Some(cur);
            } else if !watch_procs {
                prev = None;
            }

            // Uhrzeit: einmal pro passender Minute
            let now = system::now();
            for b in rules_now.iter().filter(|b| b.trigger == TriggerKind::Time) {
                let Some(at) = parse_hhmm(&b.time) else { continue };
                let day_ok = b.days.is_empty() || b.days.contains(&now.weekday);
                if at == now.minutes && day_ok {
                    let key = format!("{}|{}|{}", b.name, b.time, b.keys);
                    let stamp = format!("{} {}", now.date, b.time);
                    if fired_at.get(&key) != Some(&stamp) {
                        fired_at.insert(key, stamp);
                        fire(b.clone());
                    }
                }
            }

            tick += 1;
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}
