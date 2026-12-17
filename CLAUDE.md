# fabi.ac Clicker

## Ziel
Minimaler, intuitiver Desktop-Autoclicker nach dem Bedienkonzept von SpeedAutoClicker. Eigenständiges Design; Dark Mode, ca. 340 × 420 logische px. Kleine Binärdateien, geringe CPU-Last, keine Telemetrie, keine Accounts, kein Backend-Server.

## Stack & Monorepo
- pnpm Workspaces; Tauri v2; Rust stable; React + TypeScript strict + Vite + TailwindCSS.
- Native OS-APIs statt Browser-Automation, Electron oder separater Hintergrundprozesse.
- Abhängigkeiten minimieren, Lockfiles committen, unterstützte Versionen vor Implementierung prüfen.

```text
apps/
  desktop/
    src/                     # UI, typisierte IPC-Bridge
    src-tauri/
      capabilities/          # minimale Tauri-Berechtigungen
      src/
        lib.rs
        commands.rs          # IPC, Validierung
        controller.rs        # Verdrahtung Hook, Automat, Engine
        engine.rs            # Timer, Klickzustand, Varianz
        config.rs            # Settings, Defaults
        platform/
          mod.rs             # gemeinsame Schnittstelle
          windows.rs
          macos.rs
  web-widget/                # statisch einbettbares Download-/CPS-Modul
tools/
  core-check/                # Typprüfung des Rust-Kerns für das Windows-Target
.github/workflows/
  release.yml
pnpm-workspace.yaml
package.json
CLAUDE.md
README.md
```

## Desktop: Funktionsumfang
- CPS-Slider mit feiner Abstufung; Ziel-CPS und aktueller Status sichtbar. Bereich/Defaults zentral definieren.
- Optionaler Randomizer: begrenzte Varianz von Klickintervall und Tastendauer bei annähernd konstantem mittlerem Ziel-CPS. Keine Anti-Cheat-Kompatibilität versprechen oder Erkennungsumgehung implementieren.
- Hold: Klicks nur solange Aktivierungstaste gehalten wird. Toggle: Tastendruck startet/stoppt; Key-Repeat ignorieren.
- Linke/rechte Maustaste als Klickziel; Hotkey unabhängig davon.
- Keybind-Aufnahme per Klick: nächste physische Tastatur-/Maustaste inkl. XButton1/2 erfassen; Esc bricht ab. Während Aufnahme nicht klicken.
- Optionaler Fokus-Check: Zielfenster wählen; nur bei aktivem Zielfenster klicken. Fokusverlust stoppt die Engine; kein automatischer Neustart.
- Klarer Status (bereit/aktiv/gestoppt/Berechtigung fehlt), Stop-Button und verständliche Fehler.
- Einstellungen lokal speichern; nach Neustart immer inaktiv. Keine Browser-/App-Synchronisation.

## Architektur & Sicherheit
- Rust ist einzige Autorität für Konfiguration, Hotkeys, Fokus und Engine-Zustand. UI rendert Zustand und sendet validierte IPC-Kommandos.
- Plattformadapter für Input, globale Hotkeys, Fokus, Berechtigungen. OS-Code per `cfg(target_os)` isolieren; kein natives API-Wissen im Frontend.
- IPC: `get_state`, `update_config`, `start_capture`, `cancel_capture`, `start`, `stop`, `select_target`, `check_permissions`, `open_permission_settings`; typisierte State-/Capture-/Error-Events. Plattformabhängige Kommandos explizit behandeln.
- Zustandsautomat: Idle / Capturing / Running / Blocked; idempotentes Start/Stop. Eine Engine-Worker-Instanz; keine überlappenden Klickschleifen.
- Monotone Zeitbasis, abbrechbare Wartezeiten, kein Busy-Wait. Werte auf endliche, zulässige Bereiche prüfen. Tastendauer < Intervall; keine überlappenden Klicks.
- Injizierte Events dürfen Hotkeys nicht erneut auslösen. Bei Stop, Fokus-/Berechtigungsverlust, Fehler, Quit oder Hook-Ausfall laufende Klickfolge abbrechen und ggf. synthetisch gedrückte Taste freigeben. Hooks/Threads zuverlässig beenden.
- Keine unnötigen Adminrechte, kein Stealth, keine Treiber. Nutzung nur in erlaubten Umgebungen. Tauri-Capabilities und CSP restriktiv; keine Remote-Skripte im Desktop-WebView.

## Windows 11
- Native Rust-Bindings (`windows`/`windows-sys`); Klicks via `SendInput`, globale Keyboard-/Mouse-Low-Level-Hooks via `SetWindowsHookEx` inkl. Message Loop.
- Injizierte Events anhand der Hook-Metadaten ignorieren; Fokus via Foreground-Window-API. API-Fehler und UIPI-Beschränkungen behandeln, nicht umgehen.
- Release: portable x64 `.exe` (direkte App-Binärdatei, kein Installer). WebView2-Runtime als Voraussetzung dokumentieren. Keine unnötige Rechteerhöhung.

## macOS
- CoreGraphics `CGEvent` / `CGEventTap` für Klicks und globale Eingaben; eigene Events markieren/filtern. Fokus via native Frontmost-App-/Fenster-APIs.
- `AXIsProcessTrusted` vor Start prüfen; bei Bedarf Input-Monitoring-Berechtigung separat behandeln. UI-Hinweis + Button zu Systemeinstellungen > Datenschutz & Sicherheit > Bedienungshilfen. Berechtigungen bei Rückkehr erneut prüfen.
- Bei fehlenden Rechten oder deaktiviertem Event Tap sicher stoppen.
- Release: Universal `.dmg` (arm64 + x86_64). Signing/Notarisierung für öffentliche Distribution vorbereiten; fehlende Credentials transparent dokumentieren.

## Web-Widget (`apps/web-widget`)
- Statisches, responsives, Dark-Mode-kompatibles Modul für fabi.ac; Einbettung per iframe; kein Zugriff auf lokale App.
- OS-Erkennung per Browser-Informationen (Best Effort); passenden Download hervorheben, beide Optionen immer anzeigen.
- GitHub REST API `GET /repos/{owner}/{repo}/releases/latest`; Assets nach stabilen Dateinamen wählen, Version anzeigen. Repo konfigurierbar; keine Secrets im Browser. Loading-/Error-/Rate-Limit-Fallback mit Link zur Release-Seite.
- Live-CPS-Tester: Klickfläche, 5-s-Test ab erstem Klick, Live-CPS, Endergebnis, Reset; monotone Browser-Zeit (`performance.now()`). Nur echte Interaktionen zählen, keine systemweiten Hooks.

## CI/CD
- GitHub Actions auf Tags `v*`; validiere SemVer und Übereinstimmung mit App-Version.
- Native Windows- und macOS-Runner; pnpm/Rust installieren, Lockfiles nutzen, Lint/Tests/Build ausführen.
- Windows: `fabi-clicker-windows-x64.exe`; macOS: `fabi-clicker-macos-universal.dmg` (`universal-apple-darwin`). Architektur und Artefakte prüfen.
- Separate Build-Jobs; Publish-Job erst nach beiden erfolgreichen Builds. GitHub Release mit beiden Assets + SHA-256-Prüfsummen; minimale Token-Rechte, keine Secrets loggen. Signing via CI-Secrets vorbereiten.

## Coding-Standards & Definition of Done
- Kleine Module, klare Typen, keine unnötigen Abstraktionen, kein `any`, kein `unwrap()` in produktiven Fehlerpfaden. Keine Secrets oder absoluten lokalen Pfade committen.
- Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`. TS: Typecheck, Lint, Tests, Build. Root-Skripte für gemeinsame Checks bereitstellen.
- Engine-Unit-Tests mit Mock-Plattform und kontrollierbarer Zeit: Hold/Toggle, Repeat, Stop, Varianz-Grenzen, Fokusverlust, Cleanup, synthetische Events. UI-/Widget-Tests für Zustände, Downloads und CPS-Berechnung.
- Native Hooks, Berechtigungen, Fokus und Release-Artefakte zusätzlich auf realen Zielsystemen testen; nicht ausgeführte Tests offen nennen.
- README: Setup, Dev/Build, OS-Voraussetzungen, Widget-Einbettung, Release-Prozess. Keine Feature-Platzhalter als fertig deklarieren.

## Start-Prompt für Claude Code

> Lies `CLAUDE.md` vollständig und nutze sie als verbindliche Projektspezifikation. Prüfe zuerst vorhandene Dateien, Toolchain und Git-Status. Bewahre bestehenden Code. Erstelle einen kurzen Plan und implementiere in kleinen, überprüfbaren Etappen:
>
> 1. pnpm-Monorepo, Desktop- und Widget-Gerüst, Tauri v2, gemeinsame Skripte und README. Beide Frontends müssen bauen.
> 2. Rust-Konfiguration, Zustandsautomat, Engine und Mock-Adapter samt Unit-Tests; zunächst keine nativen Klicks.
> 3. Windows-Adapter, danach macOS-Adapter inklusive Permissions, Hotkeys, Fokus und Cleanup. Plattformcode nur auf geeigneten Systemen verifizieren.
> 4. Kompakte Desktop-UI, IPC, Keybind-Aufnahme und lokale Settings integrieren.
> 5. Web-Widget mit Release-API, OS-Erkennung und CPS-Tester implementieren.
> 6. Release-Workflow, Paketierung, Tests und Dokumentation abschließen.
>
> Führe nach jeder Etappe verfügbare Checks aus, behebe Fehler und nenne kurz Änderungen, Testergebnisse und Blocker. Nutze aktuelle offizielle Dokumentation bei API-Unklarheiten. Keine erfundenen Testresultate, keine unnötigen Dependencies, keine destruktiven Git-Befehle, keine Veröffentlichung ohne Freigabe. Triff reversible Detailentscheidungen selbst; frage nur bei echten Blockern oder irreversiblen Aktionen. Beginne jetzt mit Etappe 1 und gehe bei erfolgreichen Checks selbstständig weiter.

## Entscheidungen und Festlegungen (Stand 16.12.2026)

Dieser Abschnitt ergänzt die Spezifikation oben. Bei Widerspruch gilt dieser Abschnitt. Die ausführliche Fassung steht in `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md`.

### Entscheidungen des Maintainers
- CPS-Grenze: Default 14, Obergrenze 22. Der Slider trägt bei 14 CPS eine Markierung „safe to use auf fabi.ac“. Ab mehr als 14 CPS zeigt die App einen sichtbaren Hinweis auf die fabi.ac-Regel („Autoclicker erlaubt, bis 14 CPS“).
- Repo: öffentliches Repo `fabi-ac/clicker`.
- Signierung: erste Versionen unsigniert. Der Workflow signiert und notarisiert, sobald die Secrets gesetzt sind.
- Widget-Host: GitHub Pages des Clicker-Repos. Der Einbau in die Website fabi.ac ist ein eigener Folgeauftrag.

### Technische Festlegungen
- Werte zentral in `config.rs`: CPS 1,0 bis 22,0 in 0,1-Schritten, Default 14,0. Modus Default Hold, Klickziel links. Tastendauer Default 25 ms, höchstens 50 % des Intervalls. Randomizer Default aus, Stärke 0 bis 25 %.
- Randomizer: Die Streuung hängt am festen Zeitraster (Klick k bei `k·T + Versatz`), nicht am vorherigen Klick. Der Mittelwert driftet dadurch nicht, und in keinem Sekundenfenster fallen mehr als Ziel-CPS + 1 Klicks.
- Engine: ein eigener Worker-Thread (std, kein tokio), gesteuert über einen Kanal, Warten per `recv_timeout` auf monotoner Uhr. `Clock` und `Platform` sind Traits für Tests mit Mock-Plattform und gestellter Zeit.
- Hotkeys: eigene Low-Level-Hooks (Windows `SetWindowsHookEx`, macOS `CGEventTap`), kein Tauri-Shortcut-Plugin. Linke Maustaste ist als Toggle-Hotkey gesperrt, als Hold-Hotkey erlaubt.
- Fokus-Check: „Ziel wählen“ bindet an das nächste Fenster im Vordergrund, das nicht der Clicker ist. Windows bindet ans Fenster (HWND plus Prozess), macOS an die App (PID/Bundle-ID).
- Einstellungen: JSON im App-Config-Ordner über serde, ohne Store-Plugin. Unlesbare Datei: Defaults, Fehler im Status sichtbar.
- Keine Tauri-Plugins für Shell/FS. Systemeinstellungen öffnet Rust selbst.
- UI: 340 × 420, feste Größe, dunkel, angelehnt an fabi.ac. Texte Deutsch und Englisch, Vorauswahl nach Systemsprache. App-Icon ist das Pixel-Maus-Logo von fabi.ac.
- CI: zusätzlich zu `release.yml` ein `ci.yml` für Push/PR mit Lint, Tests und Build auf Windows- und macOS-Runnern. `release.yml` veröffentlicht außerdem das Widget auf GitHub Pages.

### Freigaben
Eigene Freigabe des Maintainers nötig für: GitHub-Repo anlegen, ersten Push, ersten Release-Tag, Aktivieren von GitHub Pages.

### Offene Punkte
- Windows 11 testet der Maintainer auf seinem Rechner (Hooks, SendInput, SmartScreen). Auf dem Entwicklungs-Mac läuft Windows-Code nicht, Beleg ist bis zu diesem Test nur der CI-Runner.
- Vorschläge ohne ausdrückliche Bestätigung: Randomizer-Stärke Default 10 %, Tastendauer 1 bis 100 ms.
- Stand 17.12.2026: Der Clicker entsteht zuerst nur für Windows (Entscheidung des Maintainers). Der macOS-Adapter ist zurückgestellt, `platform::native()` meldet auf macOS „nicht unterstützt“.
- Der Windows-Adapter ist nur typgeprüft (`pnpm rust:check:windows`). Seine Tests und die Handprobe `smoke` sind auf Windows noch nicht gelaufen.
- Etappe 4 (IPC, Oberfläche) ist umgesetzt. Die Handproben H1 bis H11 unter Windows (Plan Teil 3, Task 6) sind nicht gelaufen und gelten als ungeprüft.
- Auf macOS 27 ist die Innenfläche des Fensters 392 statt 420 px hoch, weil die Titelleiste mitzählt. Der Zustand „Berechtigung fehlt“ wird dadurch abgeschnitten. Zu lösen mit der macOS-Etappe. Unter Windows ist die Höhe noch zu messen.
- Festlegung aus dem Review von Etappe 4: Über dem eigenen Fenster klickt die Engine nicht, und ein Mausklick dort wird nicht als Hotkey aufgenommen (`Platform::pointer_over_own_window`). Die Windows-Abfrage dazu ist nur typgeprüft.
- `commands.rs` und `lib.rs` hängen an Tauri und sind für das Windows-Target nicht typgeprüft (`tools/core-check` bindet sie nicht ein). Beleg kommt erst vom Windows-Build.
- Etappe 5 (Web-Widget) ist umgesetzt. Geprüft in Headless-Chrome mit Mock-Zuständen. Nicht geprüft: Safari, Firefox, Touch, Screenreader, der Abruf eines echten Releases, GitHub Pages. Der Hinweistext im CPS-Test nennt nur die Maus, ein primärer Touch- oder Stift-Kontakt zählt technisch ebenfalls.
- Etappe 6: `release.yml` ist geschrieben und nur auf YAML-Syntax geprüft. Kein Workflow ist je gelaufen (kein GitHub-Repo). Der macOS-Build und Pages hängen an den Repo-Variablen `BUILD_MACOS` und `DEPLOY_PAGES`, beide standardmäßig aus. Signierschritte sind ungeprüft.
- Die Tastendauer (`hold_ms`) hat kein Bedienelement, sie ist nur über `settings.json` änderbar.
