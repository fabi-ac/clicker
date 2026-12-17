# fabi.ac Clicker: Design-Spec

Stand: 16.12.2026. Status: vom Maintainer am 16.12.2026 mit fünf Antworten zu den offenen Punkten freigegeben (Abschnitt 15).

Grundlage ist `CLAUDE.md` im Repo-Wurzelverzeichnis (Projektspezifikation). Diese Spec legt fest, was `CLAUDE.md` offen lässt. Bei Widerspruch gilt diese Spec, weil sie die späteren Entscheidungen enthält.

## 1. Ziel und Umfang

fabi.ac wirbt mit „Autoclicker erlaubt, bis 14 CPS“. Dazu entstehen:

1. Ein kleiner Desktop-Autoclicker für Windows 11 (x64) und macOS (arm64 und x86_64).
2. Ein statisches Web-Widget mit Download-Buttons und CPS-Tester, einbettbar per iframe.
3. Ein Release-Workflow über GitHub Actions, dazu ein CI-Workflow für Push und Pull Request.

Nicht im Umfang:

- Einbau des Widgets in die Website fabi.ac (eigener Folgeauftrag).
- Linux.
- Installer für Windows, Auto-Update, Telemetrie, Accounts, Backend.
- Jede Form von Erkennungsumgehung. Der Randomizer streut Intervalle, die App verspricht keine Anti-Cheat-Kompatibilität und tarnt sich nicht.

## 2. Entscheidungen des Maintainers

| Thema | Entscheidung |
|---|---|
| CPS-Grenze | Default 14, Obergrenze 22. Der Slider trägt bei 14 eine Markierung „safe to use auf fabi.ac“, ab mehr als 14 sichtbarer Hinweis auf die fabi.ac-Regel |
| UI-Sprache | Deutsch und Englisch |
| App-Icon | Das Pixel-Maus-Logo von fabi.ac darf als App-Icon dienen |
| Windows-Test | Der Maintainer testet auf seinem Windows-11-Rechner |
| Repo | Neues öffentliches Repo `fabi-ac/clicker` |
| Signierung | Erste Versionen unsigniert. Der Workflow signiert und notarisiert, sobald die Secrets gesetzt sind |
| Widget-Host | GitHub Pages des Clicker-Repos |

## 3. Aufbau des Repos

Struktur wie in `CLAUDE.md`, ergänzt um `ci.yml` und diese Spec:

```text
apps/
  desktop/
    src/                     # React-UI, typisierte IPC-Bridge, Texte DE/EN
    src-tauri/
      capabilities/
      src/
        lib.rs               # Tauri-Setup, Verdrahtung
        commands.rs          # IPC-Kommandos, Validierung
        config.rs            # Werte, Grenzen, Defaults, Laden/Speichern
        engine.rs            # Worker, Zeitraster, Randomizer
        state.rs             # Zustandsautomat, Hotkey-Auswertung
        platform/
          mod.rs             # Traits Platform und Clock, gemeinsame Typen
          mock.rs            # Mock-Plattform und gestellte Uhr (nur Tests)
          windows.rs
          macos.rs
  web-widget/                # Vite + TypeScript ohne Framework
.github/workflows/
  ci.yml
  release.yml
docs/superpowers/specs/
pnpm-workspace.yaml
package.json
CLAUDE.md
README.md
```

Abweichung von `CLAUDE.md`: Der Zustandsautomat liegt in einer eigenen Datei `state.rs`, damit `engine.rs` nur Zeit und Klicks enthält. Das Widget nutzt kein React, weil es aus zwei kleinen Teilen besteht und so ohne Framework-Laufzeit ausgeliefert wird.

## 4. Konfiguration (`config.rs`)

Alle Grenzen und Defaults stehen als Konstanten an einer Stelle. Das Frontend bekommt sie über `get_state` und führt keine eigenen Kopien.

| Feld | Typ | Bereich | Default |
|---|---|---|---|
| `cps` | f64 | 1,0 bis 22,0 in 0,1-Schritten | 14,0 |
| `mode` | `Hold` oder `Toggle` | | `Hold` |
| `click_button` | `Left` oder `Right` | | `Left` |
| `hold_ms` (Tastendauer) | u32 | 1 bis 100, wirksam höchstens 50 % des Intervalls | 25 |
| `randomizer_enabled` | bool | | false |
| `randomizer_strength` | f64 | 0,0 bis 0,25 | 0,10 |
| `hotkey` | `Hotkey` oder leer | Taste oder Maustaste, siehe Abschnitt 7 | leer |
| `focus_check_enabled` | bool | | false |
| `language` | `System`, `De`, `En` | | `System` |

Regeln:

- Validierung in Rust bei jedem `update_config`. Nicht endliche Zahlen (NaN, unendlich) und Werte außerhalb des Bereichs werden abgelehnt, die Konfiguration bleibt unverändert, das Kommando liefert einen Fehlercode.
- `cps` wird auf eine Nachkommastelle gerundet, erst danach wird der Bereich geprüft (22,04 wird 22,0, 22,05 wird abgelehnt).
- Die Regel-Schwelle 14,0 steht als eigene Konstante `RULE_CPS_LIMIT`. Die Position der Markierung auf dem Slider kommt aus dieser Konstante. Liegt `cps` darüber, meldet der Zustand `over_rule_limit: true`, und die UI zeigt den Hinweis. Die Engine klickt trotzdem mit dem eingestellten Wert.
- Ohne Hotkey ist Start nur über den Button in der UI möglich. Dieser Weg verhält sich immer wie Toggle.
- Das Zielfenster wird nicht gespeichert. Nach jedem Neustart ist die App inaktiv und ohne Ziel.

Speicherung: JSON-Datei `settings.json` im App-Config-Ordner, geschrieben über serde, erst in eine temporäre Datei und dann umbenannt. Ist die Datei unlesbar oder ungültig, startet die App mit Defaults und zeigt den Fehler im Status. Die defekte Datei wird beim nächsten Speichern überschrieben. Unbekannte Felder werden ignoriert, fehlende Felder bekommen den Default.

## 5. Engine (`engine.rs`)

### 5.1 Worker

- Genau ein Worker-Thread aus der Standardbibliothek, kein tokio. Er lebt so lange wie die App.
- Steuerung über einen Kanal mit den Nachrichten `Start(Params)`, `Stop`, `UpdateParams(Params)`, `Shutdown`.
- Wartezeiten laufen über `recv_timeout` bis zum nächsten Zeitpunkt. Jede eingehende Nachricht bricht das Warten ab. Kein Busy-Wait, kein Spin.
- Zeit kommt aus dem Trait `Clock` (monoton), Klicks gehen an den Trait `Platform`. Für den Kanal mit gestellter Zeit bekommt die Uhr im Test eine eigene Wartefunktion, damit die Tests nicht von echter Zeit abhängen.
- Weil nur dieser eine Thread klickt, kann es keine überlappenden Klickschleifen geben.

### 5.2 Zeitraster

Mit `T = 1 / cps` und Startzeit `t0`:

- Klick `k` wird gedrückt bei `t0 + k·T + o_k`, mit `k = 0, 1, 2, …`.
- Ohne Randomizer ist `o_k = 0`.
- Mit Randomizer der Stärke `s` ist `o_k` gleichverteilt in `[0, s·T)`.

Die Streuung hängt damit am festen Raster und nicht am vorherigen Klick. Folgen:

- Der Mittelwert driftet nicht, das mittlere Intervall bleibt `T`.
- Der kleinste Abstand zweier Klicks ist `T·(1 − s)`, bei `s = 0,25` also 75 % des Intervalls.
- In keinem Fenster von einer Sekunde fallen mehr als Ziel-CPS + 1 Klicks (aufgerundet bei gebrochenem CPS-Wert).

Tastendauer: Grundwert `hold_ms`, mit Randomizer multipliziert mit einem Faktor aus `[1 − s, 1 + s]`, danach begrenzt auf höchstens `0,5·T` und mindestens 1 ms. Damit ist die Taste immer losgelassen, bevor der nächste Klick beginnt.

Verspätung: Wacht der Worker so spät auf, dass ein oder mehrere Rasterpunkte vorbei sind, werden diese ausgelassen. Es gibt kein Nachholen und damit keine Klickserie. Ein Klick, der ein ganzes Intervall oder mehr überfällig ist, entfällt. Kommt ein Klick weniger verspätet, wird er ausgeführt, und der folgende hält mindestens ein halbes Intervall Abstand zum tatsächlichen Zeitpunkt. Die Zusagen oben gelten für die Soll-Zeitpunkte. Die tatsächlichen Zeitpunkte hängen von der Timer-Genauigkeit des Systems ab.

`UpdateParams` während Running beginnt das Raster neu, frühestens ein Intervall nach dem letzten ausgeführten Klick. Dasselbe gilt für einen Start kurz nach einem Stopp. So erzeugen weder das Ziehen am Slider noch schnelles Ein- und Ausschalten zusätzliche Klicks.

Zufall: kleiner eigener Generator (xorshift) mit Startwert aus der Uhr, in Tests mit festem Startwert. Keine zusätzliche Abhängigkeit.

### 5.3 Freigabe der Taste

Der Worker merkt sich, ob er gerade eine Taste synthetisch gedrückt hält. Bei `Stop`, `Shutdown`, einem Fehler der Plattform und beim Beenden des Threads gibt er sie frei, bevor er etwas anderes tut. Schlägt ein Klick fehl, stoppt die Engine und meldet den Fehler an den Zustandsautomaten.

## 6. Zustandsautomat (`state.rs`)

Zustände: `Idle`, `Capturing`, `Running`, `Blocked`.

| Von | Ereignis | Nach | Bemerkung |
|---|---|---|---|
| Idle | `start` oder Hotkey | Running | nur wenn Berechtigungen da sind und der Fokus-Check besteht |
| Idle | `start`, Berechtigung fehlt | Blocked | Grund im Zustand |
| Idle | `start_capture` | Capturing | |
| Capturing | Taste erfasst | Idle | Hotkey gesetzt und gespeichert |
| Capturing | Esc oder `cancel_capture` | Idle | Hotkey unverändert |
| Running | `stop`, Hotkey, Fokusverlust, Fehler | Idle | mit Grund (`stopped_by`) |
| Running | Berechtigung entzogen, Hook ausgefallen | Blocked | Taste freigeben |
| Running | `start_capture` | Capturing | erst stoppen, dann aufnehmen |
| Blocked | `check_permissions` erfolgreich | Idle | kein automatischer Start |
| jeder | Quit | beendet | Stop, Taste freigeben, Hooks und Thread beenden |

Regeln:

- `start` in Running und `stop` in Idle sind erlaubt und ändern nichts.
- In Capturing wird nie geklickt, und Hotkeys lösen nichts aus.
- Nach Fokusverlust gibt es keinen automatischen Neustart.
- Jeder Start trägt eine Laufnummer. Meldet die Engine einen selbst ausgelösten Stopp, gilt die Meldung nur für den Lauf mit dieser Nummer. Eine verspätete Meldung beendet keinen neueren Lauf.
- Fehlende Berechtigung und ausgefallener Hook sind zwei unabhängige Ursachen für Blocked. Der Zustand verlässt Blocked erst, wenn beide behoben sind. Bei Ausfall und Rückkehr des Hooks gilt keine Taste mehr als gedrückt.
- Ändert sich während Running der Modus oder der Hotkey und ist im Hold-Modus der Hotkey nicht gedrückt, stoppt die Engine.
- Der Zustand trägt den letzten Stoppgrund (`User`, `Hotkey`, `FocusLost`, `PermissionLost`, `HookFailed`, `PlatformError`), damit die UI „gestoppt“ von „bereit“ unterscheiden kann.

Der Automat ist reine Logik ohne OS-Aufrufe und wird vollständig mit Unit-Tests abgedeckt.

## 7. Hotkeys und Aufnahme

- Eigene Low-Level-Hooks, weil die Spezifikation Maustasten inklusive XButton1/2 und Hold verlangt. Das Tauri-Shortcut-Plugin kann beides nicht.
- Ein Hotkey ist genau eine Taste oder Maustaste ohne Modifikator-Kombination. Typ: `Key(code)` oder `Mouse(Left | Right | Middle | X1 | X2)`. Der Tastencode ist der native Code der Plattform, dazu ein Anzeigename für die UI.
- Hold: Tastendruck startet, Loslassen stoppt. Toggle: Tastendruck wechselt, Loslassen wird ignoriert.
- Key-Repeat: Ein Druck zählt nur, wenn die Taste vorher losgelassen war. Der Automat führt dafür den Zustand „gedrückt“ je Hotkey.
- Injizierte Events lösen nie einen Hotkey aus (Windows: Injected-Flag in den Hook-Daten. macOS: eigener Wert in einem Benutzerfeld des Events).
- Die linke Maustaste ist als Toggle-Hotkey gesperrt, weil sich die App sonst nicht mehr bedienen lässt. Als Hold-Hotkey ist sie erlaubt. Wechselt der Modus auf Toggle, während die linke Maustaste Hotkey ist, lehnt `update_config` die Änderung mit einem Fehlercode ab.
- Der Hotkey wird beobachtet und nicht verschluckt. Das Spiel sieht den Tastendruck weiterhin.
- Aufnahme: `start_capture` setzt Capturing. Die nächste physische Taste oder Maustaste wird Hotkey. Esc bricht ab und kann deshalb nicht selbst Hotkey werden. Der Klick auf den Aufnahme-Button zählt nicht als Eingabe (die Aufnahme beginnt mit dem Loslassen dieses Klicks).

Fall „Hold-Hotkey gleich Klickziel“ (zum Beispiel linke Maustaste halten, linke Klicks erzeugen): Die synthetischen Events sind markiert und ändern den Zustand „gedrückt“ nicht. Ob Spiele das synthetische Loslassen bei physisch gehaltener Taste sauber verarbeiten, wird auf echten Geräten geprüft.

## 8. Fokus-Check

- `select_target` startet die Auswahl: Das nächste Fenster, das in den Vordergrund kommt und nicht der Clicker ist, wird Ziel. Esc bricht ab. Die Auswahl endet ohne Ergebnis nach 30 Sekunden.
- Windows bindet an das Fenster (HWND plus Prozess-ID, damit ein wiederverwendetes Handle nicht falsch erkannt wird). macOS bindet an die App (PID plus Bundle-ID), weil eine fenstergenaue Abfrage zusätzliche Rechte bräuchte.
- Die UI zeigt den Namen des Ziels (Fenstertitel oder App-Name).
- Ist der Fokus-Check an und kein Ziel gewählt, startet die Engine nicht, und die UI sagt warum.
- Während Running prüft der Worker vor jedem Klick, ob das Ziel im Vordergrund ist. Wenn nicht: Stopp mit Grund `FocusLost`.

## 9. Plattform-Schnittstelle (`platform/mod.rs`)

```rust
pub trait Clock: Send + Sync {
    fn now(&self) -> Duration;
}

pub trait Platform: Send + Sync {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn foreground(&self) -> Result<Option<Target>, PlatformError>;
    fn permissions(&self) -> Permissions;
    fn open_permission_settings(&self, kind: PermissionKind) -> Result<(), PlatformError>;
    fn start_input_hook(&self, sink: InputSink) -> Result<Box<dyn InputHook>, PlatformError>;
    fn keymap(&self) -> Keymap;
    fn is_pressed(&self, trigger: Trigger) -> Option<bool>;
    fn precise_timing(&self, on: bool);
}
```

`InputSink` ist eine Funktion, die `HookEvent::Input` (physische Eingaben, schon ohne injizierte Events) und `HookEvent::Lost` bekommt. `start_input_hook` liefert ein `Box<dyn InputHook>`, das Hook und Threads beim Drop beendet. `keymap` liefert den Code von Esc und die Tastennamen (US-Belegung), `is_pressed` den Tastenstand laut System (für den Abgleich nach einem verpassten Loslassen, für die linke und rechte Maustaste ohne Auskunft), `precise_timing` schaltet unter Windows die höhere Timer-Auflösung. Die Hook-Prozeduren des Systems schicken nur in einen Kanal, ein eigener Thread (`Dispatcher`) reicht die Meldungen weiter.

Hinter dem Trait verbindet `controller.rs` Hook, Automat und Engine und fragt alle 250 ms Berechtigungen, Hook, Vordergrundfenster und Tastenstand ab. Die Oberfläche spricht nur mit dem `Controller`. Engine und Automat kennen nur die Traits.

Stand 17.12.2026: Umgesetzt ist der Windows-Adapter. Der macOS-Adapter ist auf Entscheidung des Maintainers zurückgestellt, sein Code liegt im Plan `docs/superpowers/plans/2026-12-17-fabi-clicker-adapters.md` (Task 3).

### 9.1 Windows 11

- Crate `windows-sys`, Klicks über `SendInput`.
- `WH_KEYBOARD_LL` und `WH_MOUSE_LL` über `SetWindowsHookEx` in einem eigenen Thread mit Message Loop. Beenden über `PostThreadMessage(WM_QUIT)` und `UnhookWindowsHookEx`.
- Injizierte Events über `LLKHF_INJECTED` und `LLMHF_INJECTED` erkennen.
- Fokus über `GetForegroundWindow` und `GetWindowThreadProcessId`.
- UIPI: `SendInput` erreicht keine Fenster mit höherer Integritätsstufe (zum Beispiel als Administrator gestartete Programme). Die App meldet das als Fehler und fordert keine Adminrechte an.
- Höhere Timer-Auflösung über `timeBeginPeriod(1)`, nur während Running. Unter Windows 11 nicht garantiert, wenn das Fenster verdeckt oder minimiert ist. Ob die Klickrate darunter leidet, zeigt die Messung auf einem Windows-Rechner.
- Einen vom System entfernten Hook kann die App unter Windows nicht erkennen. Die Hook-Prozeduren sind deshalb so kurz wie möglich.
- Ein blockierter Klick lässt sich nicht sicher auf UIPI zurückführen. Die Meldung nennt das als mögliche Ursache.
- Kein Berechtigungsdialog. `permissions()` meldet alles als erteilt.

### 9.2 macOS

- Klicks über `CGEvent`, Eingaben über `CGEventTap` (nur lesend) auf einem eigenen Thread mit Run Loop.
- Eigene Events tragen einen festen Wert im Benutzerfeld der Event-Quelle und werden im Tap verworfen.
- Fokus über die vorderste App (`NSWorkspace`), verglichen wird PID und Bundle-ID.
- Zwei Berechtigungen, getrennt geprüft und getrennt angezeigt: Bedienungshilfen (für das Erzeugen von Klicks, `AXIsProcessTrusted`) und Eingabeüberwachung (für den Tap). Die Eingabeüberwachung prüft `CGPreflightListenEventAccess`.
- Die UI zeigt je fehlender Berechtigung einen Hinweis und einen Button, der die passende Seite der Systemeinstellungen öffnet. Rust öffnet sie selbst über die URL der Systemeinstellungen, ohne Shell-Plugin.
- Kehrt das Fenster in den Vordergrund zurück, prüft die App die Berechtigungen neu.
- Deaktiviert das System den Tap (Timeout oder Nutzereingabe), stoppt die Engine und der Zustand wird Blocked. Die nächste Abfrage startet den Tap neu, die Engine bleibt gestoppt.
- Hinweis für die README: Bei unsignierten Builds verlangt macOS die Freigaben nach jedem Update neu, weil sich die Code-Identität ändert.

## 10. IPC

Kommandos (alle liefern `Result<_, IpcError>`):

| Kommando | Zweck |
|---|---|
| `get_state` | vollständiger Zustand inklusive Konfiguration, Grenzen, Berechtigungen, Plattform |
| `update_config` | Teil-Update, validiert, speichert, liefert den neuen Zustand |
| `start_capture`, `cancel_capture` | Keybind-Aufnahme |
| `start`, `stop` | Engine, idempotent |
| `select_target` | Zielfenster wählen, zweiter Aufruf bricht ab |
| `check_permissions` | Berechtigungen neu prüfen |
| `open_permission_settings` | Systemeinstellungen öffnen. Unter Windows liefert es `NotSupported` |

Events vom Backend:

- `state`: der vollständige Zustand nach jeder Änderung. Die UI rendert nur diesen Zustand.
- `capture`: Ergebnis der Aufnahme (`Captured`, `Cancelled`, `Rejected` mit Grund).
- `error`: Fehler mit Code und Kontext.

Fehler sind ein Enum mit festen Codes (`InvalidValue`, `HotkeyNotAllowed`, `PermissionMissing`, `NoTarget`, `NotSupported`, `PlatformError`, `SettingsUnreadable`). Die Texte dazu stehen im Frontend in beiden Sprachen. Die TypeScript-Typen der Bridge werden von Hand gepflegt und über einen Test gegen ein vom Rust-Test geschriebenes JSON-Beispiel abgeglichen.

Stand 17.12.2026: Der Zustand trägt zusätzlich das Feld `platform` (`windows`, `macos`, `other`). `start`, `stop`, `start_capture`, `cancel_capture` und `select_target` liefern immer den Zustand nach der Eingabe. Fehler daraus (zum Beispiel `NoTarget`) kommen als Event `error`, das Ergebnis der Aufnahme als Event `capture`. Das JSON-Beispiel für den Abgleich der Typen ist `apps/desktop/src/bridge.sample.json`. Der Zustand trägt außerdem `revision`: Die Zahl steigt mit jeder sichtbaren Änderung, die Oberfläche verwirft ältere Stände, weil Antworten und Events sich überholen können. Steht der Mauszeiger über dem eigenen Fenster, klickt die Engine nicht, und ein Mausklick dort wird während der Aufnahme nicht zum Hotkey.

Sicherheit: nur die oben genannten Kommandos in den Capabilities, keine Plugins für Shell, Dateisystem oder HTTP. CSP ohne Remote-Quellen (`default-src 'self'`), keine Remote-Skripte, keine externen Schriften.

## 11. Desktop-UI

- Fenster 340 × 420 logische Pixel, feste Größe, nicht maximierbar, dunkel.
- Aufbau von oben nach unten: Wortmarke und Status, CPS-Anzeige mit Slider (dazu Plus und Minus für 0,1-Schritte), auf dem Slider eine Markierung bei 14 mit der Beschriftung „safe to use auf fabi.ac“ (englisch „safe to use on fabi.ac“), Hinweis ab mehr als 14 CPS, Modus (Hold oder Toggle), Klickziel (links oder rechts), Hotkey mit Aufnahme-Button, Randomizer mit Stärke, Fokus-Check mit „Ziel wählen“ und Zielname, unten ein großer Start/Stop-Button.
- Status als Text und Farbe: bereit, aktiv, gestoppt (mit Grund), Berechtigung fehlt.
- Bei fehlender Berechtigung ersetzt ein Hinweis mit Button zu den Systemeinstellungen den Start-Button.
- Texte in Deutsch und Englisch. `language = System` wählt Deutsch bei deutscher Systemsprache, sonst Englisch. Ein Test prüft, dass beide Sprachdateien dieselben Schlüssel haben.
- Die Tastendauer hat kein Bedienelement. Sie bleibt beim Default und ist über die Einstellungsdatei änderbar.
- Bedienbar per Tastatur, sichtbarer Fokus, Status zusätzlich als Text und nicht nur als Farbe.
- Animationen sind auf den Statuswechsel beschränkt und entfallen bei „Bewegung reduzieren“.

Gestaltung: angelehnt an die Farben und die Wortmarke von fabi.ac. Die konkreten Werte stehen in Abschnitt 11.1.

### 11.1 Gestaltungswerte

Erhoben am 16.12.2026 aus `public/site.css` und `src/build.js` des Website-Repos (Ordner `fabi.ac` neben diesem Repo). Die Website kennt nur ein dunkles Schema.

| Zweck | Wert |
|---|---|
| Hintergrund | `#101013` |
| Fläche (Panel) | `#1b1b20` |
| Rahmen | `#35353d` |
| Text | `#fafafd` |
| Sekundärtext | `#bcbcc7` |
| Akzent (rot) | `#ff4557` |
| Roter Button | Fläche `#d62940`, Rand `#ed3a4e` |
| Neutraler Button | Fläche `#28282f`, Rand 2 px `#43434c` |
| Status aktiv | `#55dfaa` |
| Status Fehler | `#ff7180` |
| Status Hinweis (auch Hinweis über 14 CPS) | `#e6c286` |
| Fokus-Ring | 3 px `#ffc454` |
| Eckenradius | 0 (alles eckig) |

- Schatten sind harte, versetzte Kanten ohne Weichzeichner. Neutraler Button: `inset 0 2px #ffffff10, inset 0 -4px #19191e, 0 3px #09090c`. Gedrückt verschiebt sich der Button um 2 px nach unten.
- Schriften der Website, alle lokal als woff2 und unter OFL: Commissioner (Fließtext), Source Code Pro (Zahlen, kleine Beschriftungen), Silkscreen (Buttons, Großbuchstaben), Monocraft (nur Wortmarke, Subset für die Zeichen `f a b i . c`).
- Die App übernimmt Commissioner für Text, Source Code Pro für die CPS-Zahl, Silkscreen für Buttons und Monocraft für die Wortmarke. Die Schriftdateien liegen im App-Bundle, die Lizenztexte daneben. Die Display-Schrift Archivo entfällt, weil das Fenster keine großen Überschriften hat.
- Wortmarke: „fabi.ac“ klein geschrieben in Monocraft, Schriftgröße 18 px (ganzzahlige Pixel bei 18, 27 und 36 px), davor das Pixel-Maus-Logo `mark.png` (64 × 64) mit `image-rendering: pixelated`. Das Logo stammt laut README der Website vom Server-Owner. Es dient auch als App-Icon (Freigabe Maintainer, 16.12.2026).
- Die Farben stehen als CSS-Variablen in einer Datei und werden über das Tailwind-Theme benutzt. Das Widget nutzt dieselben Werte.
- Wortlaut der Regel im Hinweis, übernommen aus `data/rules.json` der Website: „Autoclicker sind bis 14 CPS ausdrücklich erlaubt.“ und „Autoclickers are explicitly allowed up to 14 CPS.“ Die Regel ist laut Maintainer auf dem Server fest verankert und kommuniziert.

## 12. Web-Widget (`apps/web-widget`)

- Vite und TypeScript ohne Framework, eine statische Seite, gedacht für die Einbettung per iframe. Kein Zugriff auf die lokale App.
- Konfiguration: `lang` als Query-Parameter (`de` oder `en`, Default nach Browsersprache). Das Repo steht seit dem Review vom 17.12.2026 zur Bauzeit fest (`VITE_REPO`, Default `fabi-ac/clicker`, geprüft gegen das Muster `owner/name`) und ist kein Query-Parameter mehr: Ein frei wählbares Repo in der Adresse hätte Links ermöglicht, die fremde Dateien unter der Wortmarke anbieten. Download-Links aus der API gelten nur, wenn sie in dieses Repo zeigen.
- Downloads: `GET https://api.github.com/repos/{owner}/{repo}/releases/latest` ohne Token. Assets werden über die festen Namen `fabi-clicker-windows-x64.exe` und `fabi-clicker-macos-universal.dmg` gewählt. Angezeigt werden Version und beide Downloads, der zum erkannten Betriebssystem passende ist hervorgehoben.
- OS-Erkennung nach bestem Wissen über `navigator.userAgentData` mit Rückfall auf `navigator.userAgent`. Unbekanntes System (auch Mobilgeräte): keiner ist hervorgehoben, dazu der Hinweis, dass der Clicker ein Desktop-Programm ist.
- Zustände: Laden, Erfolg, Fehler, Rate-Limit (Status 403 oder 429 mit aufgebrauchtem Kontingent), Release ohne passendes Asset. In jedem Fehlerfall bleibt ein Link auf die Release-Seite des Repos.
- Das Ergebnis wird für zehn Minuten in `sessionStorage` gehalten, damit ein Neuladen das Kontingent nicht aufbraucht.
- CPS-Tester: Klickfläche, Start mit dem ersten Klick, Dauer 5 Sekunden, Live-CPS, Endergebnis, Reset. Zeit über `performance.now()`. Gezählt werden nur Events mit `isTrusted`, per `pointerdown` der primären Taste. Tastatur zählt nicht.
- Berechnung als reine Funktionen (Live-CPS und Endergebnis aus Zeitstempeln), getrennt vom DOM und mit Unit-Tests.
- Die einbettende Seite braucht keine Skripte aus dem Widget. Das Widget setzt keine Cookies und lädt außer der GitHub-API nichts nach.

## 13. CI und Release

`ci.yml` (Push und Pull Request):

- Jobs auf `windows-latest` und `macos-latest`: pnpm und Rust installieren, Lockfiles nutzen (`--frozen-lockfile`, `--locked`), `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, Typecheck, Lint, Tests und Build beider Frontends, dazu ein Build der Desktop-App.
- Grund: Windows-Code lässt sich auf dem Entwicklungs-Mac nicht ausführen. Der Runner ist der erste Beleg, dass er baut und die Unit-Tests besteht.

`release.yml` (Tags `v*`):

1. Prüfen: Tag ist SemVer und stimmt mit der App-Version überein (`tauri.conf.json`, `Cargo.toml`, `package.json` der Desktop-App).
2. Build Windows: portable x64-Binärdatei ohne Installer, umbenannt in `fabi-clicker-windows-x64.exe`. Prüfung der Architektur.
3. Build macOS: Target `universal-apple-darwin`, Bundle `dmg`, umbenannt in `fabi-clicker-macos-universal.dmg`. Prüfung, dass die Binärdatei beide Architekturen enthält.
4. Signierung und Notarisierung laufen nur, wenn die Secrets gesetzt sind. Ohne Secrets baut der Workflow unsigniert und schreibt das sichtbar in die Zusammenfassung des Laufs.
5. Publish erst nach beiden erfolgreichen Builds: GitHub Release mit beiden Assets und einer Datei `SHA256SUMS.txt`.
6. Widget bauen und auf GitHub Pages veröffentlichen.

Rechte: `contents: read` als Standard, `contents: write` nur im Publish-Job, `pages: write` und `id-token: write` nur im Pages-Job. Actions von Dritten sind auf einen Commit-Hash festgelegt. Secrets erscheinen nicht in Logs.

Folgen der unsignierten Auslieferung (README): Windows zeigt die SmartScreen-Warnung, macOS blockiert den ersten Start über Gatekeeper, bis der Nutzer die App in den Systemeinstellungen freigibt. Unter Windows ist die WebView2-Runtime Voraussetzung (bei Windows 11 vorinstalliert).

## 14. Tests und Abnahme

Automatisch:

- Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
- Engine und Automat mit Mock-Plattform und gestellter Zeit: Hold und Toggle, Key-Repeat, Stop in jeder Phase eines Klicks, Grenzen des Randomizers (kleinster Abstand, Mittelwert, höchstens Ziel-CPS + 1 Klicks je Sekunde), Tastendauer höchstens 50 % des Intervalls, Fokusverlust, Freigabe der Taste bei jedem Austritt aus Running, injizierte Events, Auslassen verpasster Rasterpunkte, Validierung der Konfiguration, Laden defekter Settings.
- TypeScript: Typecheck, Lint, Tests und Build für `apps/desktop` und `apps/web-widget` über Root-Skripte.
- Widget: OS-Erkennung, Auswahl der Assets, alle Fehlerzustände inklusive Rate-Limit, CPS-Berechnung.

Von Hand:

- macOS auf dem Entwicklungs-Mac: Berechtigungs-Ablauf, Hotkey mit Tastatur und Maustaste, Klicks, Fokus-Stopp, gemessene CPS gegen den CPS-Tester im Widget.
- Widget im Browser: OS-Erkennung, Release-Abruf, 5-Sekunden-Test, Einbettung per iframe.
- Windows 11: Der Maintainer testet auf seinem Windows-11-Rechner mit dem Artefakt aus CI: Hotkey mit Tastatur und Maustaste inklusive XButton1/2, Klicks, Fokus-Stopp, SmartScreen, Verhalten in Minecraft, gemessene CPS gegen den CPS-Tester. Bis dieser Test gelaufen ist, gelten diese Punkte als ungeprüft und stehen so in der README.

## 15. Freigaben und offene Punkte

Eigene Freigabe des Maintainers nötig für: GitHub-Repo anlegen (öffentlich), ersten Push, ersten Release-Tag, Aktivieren von GitHub Pages.

Geklärt am 16.12.2026 (Maintainer):

1. Windows 11 testet der Maintainer auf seinem Rechner.
2. UI-Sprache ist Deutsch und Englisch.
3. Obergrenze 22 CPS, Markierung bei 14 CPS „safe to use auf fabi.ac“.
4. Das Maus-Logo darf als App-Icon dienen.
5. Die 14-CPS-Regel ist auf dem Server fest verankert und kommuniziert.

Weiter Vorschläge ohne ausdrückliche Bestätigung: Default der Randomizer-Stärke (10 %), Grenzen der Tastendauer (1 bis 100 ms), Sprachwahl nach Systemsprache mit Umschalter in der App.

## 16. Etappen der Umsetzung

Der Umsetzungsplan folgt den sechs Etappen aus `CLAUDE.md`:

1. Monorepo, Gerüste für Desktop und Widget, Root-Skripte, README, `ci.yml`. Beide Frontends bauen.
2. `config.rs`, `state.rs`, `engine.rs`, Mock-Plattform, Unit-Tests. Noch keine nativen Klicks.
3. Windows-Adapter, danach macOS-Adapter mit Berechtigungen, Hotkeys, Fokus und Aufräumen.
4. Desktop-UI, IPC, Keybind-Aufnahme, Settings.
5. Web-Widget mit Release-Abruf, OS-Erkennung und CPS-Tester.
6. `release.yml`, Paketierung, Tests, Dokumentation.
