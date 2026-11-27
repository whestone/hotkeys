# Hotkeys

Windows-App mit grafischer Oberfläche für Automationen: **Wenn** etwas passiert (Tastenkürzel, PC-Start, Programm startet/endet, Uhrzeit) → **nur wenn** Bedingungen zutreffen → **dann** eine oder mehrere Aktionen nacheinander (Programme, Befehle, Texte, Tasten, Medien, Discord …).

## Installieren

Neueste `hotkeys.exe` unter [Releases](https://github.com/whestone/hotkeys/releases/latest) herunterladen und in einen eigenen Ordner legen (z. B. `C:\Tools\Hotkeys`). Die Einstellungen landen in `config.toml` daneben. Updates installiert die App danach selbst (Tab **Einstellungen**).

Windows SmartScreen kann beim ersten Start warnen, weil die Datei nicht signiert ist → „Weitere Informationen“ → „Trotzdem ausführen“.

## Bedienung

- **+ Neu** legt einen Eintrag an; alternativ ein Programm/eine Datei aus dem Explorer aufs Fenster ziehen.
- **Wenn** – Auslöser wählen:
  - *Tastenkürzel* (tippen oder **⏺ Aufnehmen**)
  - *Beim PC-Start* – einmal pro Hochfahren; dafür „Mit Windows starten“ einschalten
  - *Wenn ein Programm startet / beendet wird* – Name wie `discord.exe`, auch aus „Laufende ▾“ wählbar
  - *Zu einer Uhrzeit* – `HH:MM`, optional nur an bestimmten Wochentagen
- **Nur wenn** – optionale Bedingungen (alle müssen zutreffen): Programm läuft / läuft nicht / ist im Vordergrund, Uhrzeit-Fenster und Wochentage.
  Gleiche Tastenkürzel dürfen mehrfach vergeben werden, z. B. mit unterschiedlichen „Programm im Vordergrund“-Bedingungen. Trifft keine zu, geht der Tastendruck normal an das aktive Programm.
- **Dann** – Aktionen nacheinander; jede weitere Aktion kann ein eigenes „Nur wenn …“ haben. **+ Warten** fügt eine Pause ein.
- Liste: Ziehen zum Sortieren, Schalter zum Ein-/Ausschalten (wirkt sofort), Doppelklick = jetzt ausführen.
- **Speichern** (Strg+S) übernimmt Änderungen aus dem Editor. Statuspunkt: grün aktiv · rot Problem (Tooltip) · gelb ungespeichert · grau aus.

## Aktionen

| Aktion | Felder / Hinweise |
|---|---|
| Programm starten | Programm, Argumente, Arbeitsordner. „Schon offen?“: Fenster nach vorne holen statt neu starten, nochmal = minimieren (nur mit .exe-Pfad) |
| Datei / Ordner / URL öffnen | Ziel |
| Befehl ausführen | cmd-Befehl (mehrere Zeilen = nacheinander), unsichtbar oder mit Konsolenfenster |
| Text einfügen | wird an der Cursorposition getippt (Umlaute/Emoji ok, Zeilenumbruch = Enter) |
| Tastenkombination senden | z. B. `ctrl+shift+m` ans aktive Fenster |
| Medien & Lautstärke | Play/Pause, Nächster, Vorheriger, Stopp, Lauter, Leiser, Ton aus |
| Bildschirm sperren | – |
| Warten | Sekunden |
| Discord: Channel anzeigen | Server + Channel |
| Discord: Voice-Channel joinen / verlassen | Voice-Channel (Discord-App nötig) |
| Discord: Mikrofon stumm / Ton aus umschalten | – (Discord-App nötig) |

„Text einfügen“ und „Tastenkombination senden“ warten, bis du die Tasten des Tastenkürzels losgelassen hast. „Jetzt testen“ wartet bei diesen 3 Sekunden, damit du das Zielfenster anklicken kannst. Programme mit Administratorrechten nehmen keine simulierten Eingaben an.

## Discord einrichten (einmalig)

Ohne Einrichtung funktioniert nur „Channel anzeigen“ mit IDs (Discord → Einstellungen → Erweitert → Entwicklermodus, dann Rechtsklick → *ID kopieren*). Mit eigener Discord-App kommen Voice joinen/verlassen, Stumm/Ton aus und die **Auswahl von Server und Channel per Name** dazu:

1. <https://discord.com/developers/applications> → **New Application**
2. **OAuth2**: Client-ID kopieren, bei Client-Secret **Reset Secret** → Wert kopieren
3. **OAuth2 → Redirects → Add Redirect**: `http://localhost`. (Nicht ins Feld *Interactions Endpoint URL*, und den *URL-Generator* nicht verwenden.)
4. Im Tab **Discord** eintragen, speichern, **Verbindung testen** → in Discord **Autorisieren**

Das Token liegt in `discord_token.json` neben der `.exe`. Discord erlaubt die Schnittstelle nur dem Besitzer der App und eingetragenen *App Testers*.

## Entwicklung

```powershell
cargo build --release
.\target\release\hotkeys.exe
```

**Neue Version veröffentlichen:** Version in `Cargo.toml` erhöhen, committen, dann

```powershell
git tag v0.2.1; git push origin main --tags
```

Der Workflow `.github/workflows/release.yml` baut die `hotkeys.exe` und veröffentlicht sie als Release. Die App vergleicht ihre Version mit dem neuesten Release, lädt die `.exe`, prüft sie per SHA-256 gegen die von GitHub angegebene Prüfsumme, tauscht sich aus und startet neu.

Lokaler Build mit der GNU-Toolchain (`x86_64-pc-windows-gnu`) ohne C-Compiler:
- `eframe` 0.31 und einige transitive Crates sind in `Cargo.lock` gepinnt (neuere brauchen `dlltool` + Assembler). **Kein `cargo update` ausführen.**
- `build.rs` stellt `shlwapi.dll` für den Linker bereit (der mitgelieferten MinGW-Version fehlt `libshlwapi.a`). Mit MSVC (z. B. auf GitHub Actions) ist das nicht nötig.
