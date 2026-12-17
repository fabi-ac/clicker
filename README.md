# fabi.ac Clicker

Kleiner Desktop-Autoclicker für Windows 11 und macOS, passend zur fabi.ac-Regel „Autoclicker sind bis 14 CPS ausdrücklich erlaubt“. Dazu gehört ein Web-Widget mit Download und CPS-Tester.

Nutzung nur dort, wo Autoclicker erlaubt sind. Die App tarnt sich nicht und verspricht keine Kompatibilität mit Anti-Cheat-Systemen.

## Stand

Im Aufbau. Fertig sind der getestete Kern (Konfiguration, Engine, Zustandsautomat), der Windows-Adapter, die Verdrahtung (`controller.rs`), die IPC-Kommandos und die Bedienoberfläche in Deutsch und Englisch. Damit ist die App unter Windows dem Code nach bedienbar. Das Web-Widget ist fertig, aber noch nirgends veröffentlicht. Der Release-Workflow ist geschrieben, aber noch nie gelaufen, weil es das GitHub-Repo noch nicht gibt. Der macOS-Adapter ist zurückgestellt: Auf macOS startet die App und zeigt „Nicht unterstützt“.

Auf Windows 11 ist bisher nichts gelaufen. Der Windows-Adapter ist nur typgeprüft, Hooks, Klicks, Hotkey-Aufnahme, Fokus-Check und Timer-Genauigkeit gelten bis zum Test dort als ungeprüft. Die Handproben dafür stehen in `docs/superpowers/plans/` (Teil 2, Task 6 und Teil 3, Task 6).

## Voraussetzungen

- Node 22 oder neuer, pnpm 10
- Rust stable (rustup), auf macOS die Xcode Command Line Tools
- Windows: WebView2-Runtime (bei Windows 11 vorinstalliert)

## Entwicklung

```bash
pnpm install
pnpm --filter @fabi-clicker/desktop tauri dev   # Desktop-App
pnpm --filter @fabi-clicker/web-widget dev      # Widget im Browser
```

Die Oberfläche der Desktop-App lässt sich auch ohne Tauri im Browser ansehen: `pnpm --filter @fabi-clicker/desktop dev`, dann `http://localhost:1420/?mock=idle&lang=de`. Eine Mock-Bridge ersetzt dabei Rust. Zustände für `mock`: `idle`, `running`, `blocked-permission`, `blocked-hook`, `capturing`, `over-limit`, `stopped-focus`, `selecting`, `settings-error`.

Die TypeScript-Typen der Bridge werden gegen `apps/desktop/src/bridge.sample.json` geprüft. Rust erzeugt die Datei. Nach einer Änderung am Zustand oder an den Events:

```bash
UPDATE_BRIDGE_SAMPLE=1 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml bridge_sample
```

## Prüfungen

```bash
pnpm check        # alles
pnpm check:ts     # Typecheck, Lint, Tests, Build beider Frontends
pnpm check:rust   # cargo fmt --check, clippy, cargo test
```

`pnpm check:rust` setzt voraus, dass `apps/desktop/dist` existiert (entsteht durch `pnpm build`).

## Plattformcode prüfen

Auf einem Mac lässt sich der Windows-Code nicht ausführen, aber typprüfen:

```bash
rustup target add x86_64-pc-windows-msvc
pnpm rust:check:windows
```

Auf dem Zielsystem selbst gibt es eine Handprobe für den Adapter:

```bash
cd apps/desktop/src-tauri
cargo run --example smoke -- info        # Berechtigungen und Vordergrundfenster, ändert nichts
cargo run --example smoke -- listen 10   # zeigt 10 Sekunden lang Tasten und Maustasten
cargo run --example smoke -- click 20    # nach 3 Sekunden 20 Linksklicks an der Mausposition
```

`click` klickt wirklich. Am Ende meldet es, wie viele der eigenen Klicks im Hook angekommen sind (erwartet 0).

## Bekannte Grenzen unter Windows

- Solange der Mauszeiger über dem Fenster des Clickers steht, klickt die Engine nicht. Ein Lauf, der per Start-Button beginnt, klickt deshalb erst, wenn der Zeiger das Fenster verlassen hat. Mit aktivem Fokus-Check stoppt er dann sofort mit „Fokus verloren“, falls das Zielfenster noch nicht vorn ist. Für den Fokus-Check ist der Hotkey der vorgesehene Weg.
- Während der Hotkey-Aufnahme zählt ein Mausklick auf das Fenster des Clickers nicht als Hotkey. Eine Maustaste nimmt man auf, indem man sie außerhalb des Fensters drückt.

- Windows entfernt einen Eingabe-Hook, der zu langsam antwortet, ohne Meldung. Die App kann das nicht erkennen. Der Hotkey reagiert dann nicht mehr, der Stop-Button funktioniert weiter.
- Klicks erreichen keine Fenster, die als Administrator laufen. Windows meldet das der App meist nicht, der Status bleibt dann „aktiv“, obwohl nichts ankommt. Die App fordert keine Adminrechte an.
- Hotkeys aus anderen Programmen (zum Beispiel AutoHotkey, Tasten-Umbelegung von Maustreibern, Bildschirmtastatur) lösen nicht aus, weil die App erzeugte Eingaben grundsätzlich ignoriert.
- Geht im Hold-Modus das Loslassen des Hotkeys verloren, stoppt die App nach spätestens einer halben Sekunde von selbst. Bei der linken oder rechten Maustaste als Hotkey geht das nicht: Dann einmal neu drücken und loslassen.
- Die höhere Timer-Genauigkeit ist unter Windows 11 nicht garantiert, solange das Fenster der App verdeckt ist. Ob die Klickrate darunter leidet, ist noch nicht gemessen.

## Widget einbetten

Das Widget ist eine statische Seite. Sie zeigt die aktuelle Version mit beiden Downloads und einen CPS-Test über 5 Sekunden. Veröffentlicht wird sie später über GitHub Pages des Repos, bis dahin ist die Adresse ein Platzhalter:

```html
<iframe
  src="https://<owner>.github.io/<repo>/?lang=de"
  title="fabi.ac Clicker"
  loading="lazy"
  style="width: 100%; max-width: 720px; height: 860px; border: 0"
></iframe>
```

- `lang`: `de` oder `en`. Ohne Angabe entscheidet die Browsersprache.
- Das Repo mit den Releases steht zur Bauzeit fest: Umgebungsvariable `VITE_REPO` (`owner/name`), Default `fabi-ac/clicker`. Über die Adresse lässt es sich bewusst nicht ändern, sonst könnte jeder einen Link bauen, der fremde Dateien unter der Wortmarke anbietet. Download-Links aus der API-Antwort gelten nur, wenn sie in dieses Repo zeigen.
- Setzt die einbettende Seite ein `sandbox`-Attribut, braucht es mindestens `allow-scripts allow-popups`, weil die Links in einem neuen Tab öffnen.
- Höhe: Bei 280 bis 360 px Breite braucht der Inhalt etwa 840 px, bei 720 px Breite etwa 700 px.
- Hat die einbettende Seite eine CSP, muss `frame-src` die Adresse des Widgets erlauben. Skripte aus dem Widget braucht sie nicht.
- Das Widget fragt nur `api.github.com` ab (ohne Token, ohne Cookies) und hält das Ergebnis zehn Minuten in `sessionStorage`.

Vorschau ohne Netz: `pnpm --filter @fabi-clicker/web-widget dev`, dann `?mock=ok&os=windows&lang=de` anhängen. Werte für `mock`: `ok`, `no-asset`, `rate-limit`, `no-release`, `error`, `loading`. Werte für `os`: `windows`, `macos`, `unknown`. Ohne `mock` fragt die Seite die GitHub-API ab. Die Parameter `mock` und `os` wirken nur im Dev-Server, im Build sind sie entfernt.

Nicht geprüft sind bisher Safari, Firefox, Touch-Geräte, Screenreader, der Abruf eines echten Releases und der Betrieb auf GitHub Pages.

## Release

Ein Release entsteht durch einen Tag `vX.Y.Z` (`.github/workflows/release.yml`). Der Workflow ist bisher nie gelaufen, die Schritte unten sind deshalb ungeprüft.

1. Version an drei Stellen gleich setzen: `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src-tauri/Cargo.toml` (danach `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`, damit `Cargo.lock` folgt) und `apps/desktop/package.json`.
2. Vorab prüfen: `node tools/release/check-version.mjs v0.2.0` und `pnpm check`.
3. Committen, Tag setzen und pushen: `git tag v0.2.0 && git push origin main v0.2.0`.

Der Workflow prüft Tag und Versionen, baut unter Windows die portable Datei `fabi-clicker-windows-x64.exe`, prüft deren Architektur und legt erst danach das GitHub Release mit der Datei und `SHA256SUMS.txt` an. Ein Tag mit Zusatz wie `v0.2.0-rc.1` wird als Vorabversion veröffentlicht. Das Widget zeigt nur das neueste reguläre Release.

Schalter (Repo-Variablen unter Settings > Secrets and variables > Actions):

- `BUILD_MACOS=true` baut zusätzlich `fabi-clicker-macos-universal.dmg`. Solange der macOS-Adapter fehlt, bleibt der Schalter aus. Das Widget zeigt bei macOS dann „Diese Datei fehlt im Release.“
- `DEPLOY_PAGES=true` veröffentlicht nach dem Release das Widget auf GitHub Pages. Dazu muss Pages im Repo mit der Quelle „GitHub Actions“ aktiviert sein. Vermutlich muss außerdem die Umgebung `github-pages` Tags zulassen (Settings > Environments > github-pages > Deployment branches and tags, Regel `v*`), weil der Lauf von einem Tag kommt. Das zeigt erst der erste Lauf.

Schlägt ein Lauf fehl, nachdem das Release schon angelegt ist (etwa am Pages-Job), dann nur „Re-run failed jobs“ wählen. Ein vollständiger Neustart bricht ab, weil es das Release schon gibt. Schlägt ein Build fehl, entsteht kein Release: Fehler beheben, Tag löschen und neu setzen.

Signierung (Secrets, alle optional):

- Windows: `WINDOWS_CERTIFICATE` (PFX, Base64) und `WINDOWS_CERTIFICATE_PASSWORD`.
- macOS: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`.

Ohne Secrets baut der Workflow unsigniert und schreibt das in die Zusammenfassung des Laufs. Folgen: Windows zeigt beim ersten Start die SmartScreen-Warnung („Weitere Informationen“, dann „Trotzdem ausführen“). macOS blockiert den ersten Start, bis die App unter Systemeinstellungen > Datenschutz & Sicherheit freigegeben ist. Unter Windows braucht die App die WebView2-Runtime, die bei Windows 11 vorinstalliert ist.

Prüfsumme einer heruntergeladenen Datei vergleichen: `Get-FileHash fabi-clicker-windows-x64.exe -Algorithm SHA256` (PowerShell) gegen die Zeile in `SHA256SUMS.txt`.

### Testbuild für Windows ohne Release

Jeder Push auf `main` baut in `ci.yml` unter Windows und legt die unsignierte `fabi-clicker.exe` sieben Tage lang als Artefakt `fabi-clicker-windows-testbuild` am Lauf ab (Actions > Lauf > Artifacts). Pull Requests bauen ebenfalls, legen aber kein Artefakt ab. Damit lassen sich die Handproben aus `docs/superpowers/plans/` fahren, ohne Rust unter Windows zu installieren.

## Aufbau

- `apps/desktop`: Tauri-App, UI in `src`, Rust in `src-tauri`
- `apps/web-widget`: statisches Widget für die Einbettung per iframe
- `tools/core-check`: bindet die Tauri-freien Rust-Module ein, nur für die Typprüfung gegen Windows
- `docs/superpowers/specs`: Design-Spec
