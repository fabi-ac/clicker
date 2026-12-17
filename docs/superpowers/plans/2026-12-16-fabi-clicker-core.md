# fabi.ac Clicker, Teil 1: Gerüst und Kern (Etappe 1 und 2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ein pnpm-Monorepo mit baubarem Desktop- und Widget-Gerüst, dazu der vollständig getestete Rust-Kern (Konfiguration, Engine, Zustandsautomat) ohne native Klicks.

**Architecture:** Der Kern besteht aus reiner Logik: `config.rs` prüft und speichert Werte, `engine.rs` enthält einen synchronen Schrittautomaten (`EngineCore`) plus eine dünne Thread-Hülle, `state.rs` den Zustandsautomaten, der Eingaben in Effekte übersetzt. Zeit kommt als `Duration` von außen, Klicks gehen an den Trait `Platform`. Dadurch laufen alle Tests ohne echte Zeit und ohne OS-Aufrufe.

**Tech Stack:** pnpm 10 Workspaces, Node 22, Tauri 2.13, Rust stable 1.100, React 19, TypeScript 6.0, Vite 8, Tailwind 4, Vitest 5, ESLint 10.

**Spec:** `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md` (dazu `CLAUDE.md` im Repo-Wurzelverzeichnis)

Dieser Plan deckt Etappe 1 und 2 aus Abschnitt 16 der Spec ab. Etappe 3 bis 6 (native Adapter, UI und IPC, Widget, Release) bekommen eigene Pläne, weil ihre Schnittstellen auf dem hier gebauten Kern aufsetzen.

## Global Constraints

- Arbeitsverzeichnis ist das Repo-Wurzelverzeichnis. Vor jedem `cargo`-Befehl: `export PATH="$HOME/.cargo/bin:$PATH"` (rustup hat den Shell-PATH nicht geändert).
- `cargo`-Befehle brauchen den Ordner `apps/desktop/dist` (Tauri liest ihn beim Kompilieren). In einem frischen Checkout zuerst `pnpm install && pnpm --filter @fabi-clicker/desktop build`.
- Kein Push, kein Anlegen eines GitHub-Repos, kein Tag, kein Aktivieren von GitHub Pages. Dafür braucht es jeweils eine eigene Freigabe des Maintainers.
- TypeScript bleibt auf `~6.0.3`: `typescript-eslint` 8.76 verlangt `typescript <6.1.0`.
- Tauri-Crate `2` (stabil 2.13.1), nicht die 3.0-Alpha.
- Werte aus der Spec, Abschnitt 4: CPS 1,0 bis 22,0 in 0,1-Schritten, Default 14,0. Regel-Schwelle `RULE_CPS_LIMIT` 14,0. Tastendauer 1 bis 100 ms, Default 25, wirksam höchstens 50 % des Intervalls. Randomizer Default aus, Stärke 0,0 bis 0,25, Default 0,10. Modus Default Hold, Klickziel Default links.
- Kein `unwrap()` und kein `expect()` in produktivem Code (in Tests erlaubt). Kein `any` in TypeScript.
- Keine zusätzlichen Abhängigkeiten über die in Task 1 genannten hinaus. Kein tokio, kein Tauri-Plugin.
- Keine absoluten lokalen Pfade und keine Secrets in committeten Dateien.
- Texte in neuen Markdown-Dateien ohne Em-Dash (U+2014).
- Commits enden mit der Zeile `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

Abweichungen von der Spec, die dieser Plan bewusst festlegt:

- `Clock::now()` liefert `Duration` (monoton seit einem beliebigen Startpunkt) statt `Instant`, damit Tests Zeitpunkte frei setzen können. Die Spec erlaubt geänderte Signaturen (Abschnitt 9).
- Der Versatz des Randomizers liegt in `[0, s·T)` statt in `[−s·T/2, +s·T/2]`. Das ist dieselbe Verteilung, um `s·T/2` verschoben: mittleres Intervall `T`, kleinster Abstand `T·(1 − s)`. So liegt kein Klick vor der Startzeit.
- Die Engine wartet nicht über eine gestellte Wartefunktion, sondern ist in einen synchronen Kern (`EngineCore`) und eine Thread-Hülle geteilt. Die Hülle nutzt `recv_timeout` wie in der Spec.
- `Platform` enthält in diesem Plan noch keine Hook-Methode. Sie kommt mit den nativen Adaptern.

## Review Focus

1. Ruhezustand des Rechners während Running: Die Uhr springt um Minuten. Erwartet: genau ein nächster Klick, keine Klickserie, keine lange Schleife. Test in Task 5 (`long_pause_does_not_burst`).
2. Von Hand veränderte `settings.json` mit gültigem JSON, aber unzulässigen Werten (zum Beispiel `cps: 500`): Erwartet: Defaults und Fehler `SettingsUnreadable`. Test in Task 2 (`load_rejects_out_of_range_values`).
3. Hotkey ist physisch gedrückt, während sich der Modus von Hold auf Toggle ändert: Erwartet: Loslassen stoppt nicht mehr, der nächste Druck stoppt. Test in Task 6 (`mode_change_while_hotkey_held`).
4. `mouse_up` schlägt beim Stoppen fehl (Fenster mit höherer Integritätsstufe, entzogene Berechtigung): Erwartet: Engine ist trotzdem Idle, kein Panic. Test in Task 5 (`stop_survives_failing_release`).
5. Settings aus einer älteren oder neueren Version (fehlende und unbekannte Felder) und ein noch nicht vorhandener Config-Ordner: Erwartet: fehlende Felder bekommen Defaults, unbekannte werden ignoriert, Speichern legt den Ordner an. Tests in Task 2 (`load_fills_missing_and_ignores_unknown`, `save_creates_parent_dir_and_roundtrips`).

---

## Dateien dieses Plans

| Datei | Aufgabe |
|---|---|
| `package.json`, `pnpm-workspace.yaml`, `.gitignore`, `eslint.config.js`, `tsconfig.base.json` | Monorepo, Root-Skripte, Lint |
| `apps/web-widget/*` | Gerüst des Widgets, Funktion `parseRepo` |
| `apps/desktop/*` (ohne `src-tauri`) | Gerüst der UI, Farben, Funktion `pickLanguage` |
| `apps/desktop/src-tauri/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `icons/` | Tauri-Gerüst |
| `apps/desktop/src-tauri/src/main.rs`, `lib.rs` | Einstieg |
| `apps/desktop/src-tauri/src/error.rs` | `ErrorCode` |
| `apps/desktop/src-tauri/src/platform/mod.rs`, `mock.rs` | Typen, Traits `Platform` und `Clock`, Mock |
| `apps/desktop/src-tauri/src/config.rs` | Werte, Validierung, Laden und Speichern |
| `apps/desktop/src-tauri/src/engine.rs` | Zeitraster, `EngineCore`, Thread-Hülle |
| `apps/desktop/src-tauri/src/state.rs` | Zustandsautomat |
| `.github/workflows/ci.yml` | Lint, Tests, Build auf Windows und macOS |
| `README.md` | Setup, Dev, Stand |

---

### Task 1: Monorepo, Gerüste, Root-Skripte, CI

**Files:**
- Create: `package.json`, `pnpm-workspace.yaml`, `.gitignore`, `eslint.config.js`, `tsconfig.base.json`, `README.md`
- Create: `apps/web-widget/package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, `src/main.ts`, `src/repo.ts`, `src/repo.test.ts`, `src/style.css`
- Create: `apps/desktop/package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, `src/main.tsx`, `src/App.tsx`, `src/language.ts`, `src/language.test.ts`, `src/style.css`, `src/vite-env.d.ts`
- Create: `apps/desktop/src-tauri/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`, `icons/*`
- Create: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: nichts.
- Produces: Root-Skripte `pnpm check:ts`, `pnpm check:rust`, `pnpm check`. Rust-Crate `fabi-clicker` mit Bibliothek `fabi_clicker_lib` und `pub fn run()`. TypeScript: `parseRepo(value: string | null): string` in `apps/web-widget/src/repo.ts`, `pickLanguage(setting: LanguageSetting, systemLocale: string): Language` in `apps/desktop/src/language.ts`.

- [ ] **Step 1: Root-Dateien anlegen**

`package.json`:

```json
{
  "name": "fabi-clicker",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "packageManager": "pnpm@10.34.5",
  "engines": { "node": ">=22" },
  "scripts": {
    "typecheck": "pnpm -r typecheck",
    "lint": "eslint .",
    "test": "pnpm -r test",
    "build": "pnpm -r build",
    "rust:fmt": "cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml --check",
    "rust:clippy": "cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --locked --all-targets -- -D warnings",
    "rust:test": "cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked",
    "check:ts": "pnpm typecheck && pnpm lint && pnpm test && pnpm build",
    "check:rust": "pnpm rust:fmt && pnpm rust:clippy && pnpm rust:test",
    "check": "pnpm check:ts && pnpm check:rust"
  },
  "devDependencies": {
    "@eslint/js": "^10.0.1",
    "eslint": "^10.17.0",
    "globals": "^17.15.0",
    "typescript": "~6.0.3",
    "typescript-eslint": "^8.76.0"
  }
}
```

`pnpm-workspace.yaml`:

```yaml
packages:
  - "apps/*"
```

`.gitignore`:

```gitignore
node_modules/
dist/
target/
apps/desktop/src-tauri/gen/schemas/
.superpowers/
.DS_Store
*.log
```

`tsconfig.base.json`:

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "noFallthroughCasesInSwitch": true,
    "isolatedModules": true,
    "skipLibCheck": true,
    "noEmit": true
  }
}
```

`eslint.config.js`:

```js
import js from "@eslint/js";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["**/dist/**", "**/target/**", "**/gen/**", "**/node_modules/**"] },
  js.configs.recommended,
  ...tseslint.configs.strict,
  {
    languageOptions: { globals: { ...globals.browser } },
    rules: { "@typescript-eslint/no-explicit-any": "error" },
  },
  {
    files: ["**/*.config.{js,ts}", "eslint.config.js"],
    languageOptions: { globals: { ...globals.node } },
  },
);
```

- [ ] **Step 2: Widget-Gerüst anlegen**

`apps/web-widget/package.json`:

```json
{
  "name": "@fabi-clicker/web-widget",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "typecheck": "tsc --noEmit",
    "test": "vitest run",
    "build": "vite build"
  },
  "devDependencies": {
    "typescript": "~6.0.3",
    "vite": "^8.4.4",
    "vitest": "^5.1.2"
  }
}
```

`apps/web-widget/tsconfig.json`:

```json
{
  "extends": "../../tsconfig.base.json",
  "include": ["src", "vite.config.ts"]
}
```

`apps/web-widget/vite.config.ts`:

```ts
import { defineConfig } from "vite";

export default defineConfig({
  base: "./",
  build: { target: "es2022" },
});
```

`apps/web-widget/index.html`:

```html
<!doctype html>
<html lang="de">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="color-scheme" content="dark" />
    <title>fabi.ac Clicker</title>
    <link rel="stylesheet" href="/src/style.css" />
  </head>
  <body>
    <main id="app"></main>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

`apps/web-widget/src/style.css`:

```css
:root {
  color-scheme: dark;
  --base: #101013;
  --panel: #1b1b20;
  --line: #35353d;
  --text: #fafafd;
  --light: #bcbcc7;
  --red: #ff4557;
}

body {
  margin: 0;
  background: var(--base);
  color: var(--text);
  font: 16px/1.5 system-ui, sans-serif;
}

main {
  padding: 16px;
}
```

`apps/web-widget/src/main.ts`:

```ts
import { parseRepo } from "./repo";

const app = document.querySelector<HTMLElement>("#app");
if (app) {
  const repo = parseRepo(new URLSearchParams(location.search).get("repo"));
  const heading = document.createElement("h1");
  heading.textContent = "fabi.ac Clicker";
  const note = document.createElement("p");
  note.textContent = repo;
  app.append(heading, note);
}
```

- [ ] **Step 3: Failing Test für `parseRepo` schreiben**

`apps/web-widget/src/repo.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { DEFAULT_REPO, parseRepo } from "./repo";

describe("parseRepo", () => {
  it("uses the default without a value", () => {
    expect(parseRepo(null)).toBe(DEFAULT_REPO);
    expect(parseRepo("")).toBe(DEFAULT_REPO);
  });

  it("accepts owner/name", () => {
    expect(parseRepo("fabi-ac/clicker")).toBe("fabi-ac/clicker");
    expect(parseRepo("some.org/my_repo-2")).toBe("some.org/my_repo-2");
  });

  it("falls back to the default for anything else", () => {
    for (const bad of ["clicker", "a/b/c", "a/", "/b", "a b/c", "a/b?x=1", "../x", "a/b#c", "https://evil.example/a/b"]) {
      expect(parseRepo(bad)).toBe(DEFAULT_REPO);
    }
  });
});
```

- [ ] **Step 4: Abhängigkeiten installieren und Test fehlschlagen sehen**

Run: `pnpm install && pnpm --filter @fabi-clicker/web-widget test`
Expected: FAIL, Vitest meldet, dass `./repo` nicht gefunden wird.

- [ ] **Step 5: `parseRepo` schreiben**

`apps/web-widget/src/repo.ts`:

```ts
export const DEFAULT_REPO = "fabi-ac/clicker";

const REPO_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]*\/[A-Za-z0-9][A-Za-z0-9._-]*$/;

export function parseRepo(value: string | null): string {
  if (value !== null && REPO_PATTERN.test(value)) {
    return value;
  }
  return DEFAULT_REPO;
}
```

Run: `pnpm --filter @fabi-clicker/web-widget test`
Expected: PASS, 3 Tests.

- [ ] **Step 6: Desktop-Frontend anlegen**

`apps/desktop/package.json`:

```json
{
  "name": "@fabi-clicker/desktop",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "typecheck": "tsc --noEmit",
    "test": "vitest run",
    "build": "vite build",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.13.0",
    "react": "^19.3.1",
    "react-dom": "^19.3.1"
  },
  "devDependencies": {
    "@tailwindcss/vite": "^4.3.5",
    "@tauri-apps/cli": "^2.13.1",
    "@types/react": "^19.3.4",
    "@types/react-dom": "^19.3.0",
    "@vitejs/plugin-react": "^6.3.1",
    "tailwindcss": "^4.3.5",
    "typescript": "~6.0.3",
    "vite": "^8.4.4",
    "vitest": "^5.1.2"
  }
}
```

`apps/desktop/tsconfig.json`:

```json
{
  "extends": "../../tsconfig.base.json",
  "compilerOptions": { "jsx": "react-jsx" },
  "include": ["src", "vite.config.ts"]
}
```

`apps/desktop/vite.config.ts`:

```ts
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022" },
});
```

`apps/desktop/index.html`:

```html
<!doctype html>
<html lang="de">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="color-scheme" content="dark" />
    <title>fabi.ac Clicker</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

`apps/desktop/src/vite-env.d.ts`:

```ts
/// <reference types="vite/client" />
```

`apps/desktop/src/style.css` (Farben aus Abschnitt 11.1 der Spec):

```css
@import "tailwindcss";

@theme {
  --color-base: #101013;
  --color-panel: #1b1b20;
  --color-line: #35353d;
  --color-text: #fafafd;
  --color-light: #bcbcc7;
  --color-red: #ff4557;
  --color-red-button: #d62940;
  --color-red-edge: #ed3a4e;
  --color-button: #28282f;
  --color-button-edge: #43434c;
  --color-active: #55dfaa;
  --color-error: #ff7180;
  --color-hint: #e6c286;
  --color-focus: #ffc454;
  --radius-none: 0;
}

:root {
  color-scheme: dark;
}

body {
  margin: 0;
  background: var(--color-base);
  color: var(--color-text);
  font: 14px/1.4 system-ui, sans-serif;
  user-select: none;
}
```

`apps/desktop/src/main.tsx`:

```tsx
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./style.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
```

`apps/desktop/src/App.tsx`:

```tsx
import { pickLanguage } from "./language";

export function App() {
  const language = pickLanguage("System", navigator.language);
  return (
    <main className="flex h-screen flex-col items-center justify-center gap-2 bg-base text-text">
      <h1 className="text-lg">fabi.ac Clicker</h1>
      <p className="text-light">{language === "De" ? "Gerüst, noch ohne Funktion." : "Scaffold, no features yet."}</p>
    </main>
  );
}
```

- [ ] **Step 7: Failing Test für `pickLanguage` schreiben**

`apps/desktop/src/language.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { pickLanguage } from "./language";

describe("pickLanguage", () => {
  it("follows an explicit setting", () => {
    expect(pickLanguage("De", "en-US")).toBe("De");
    expect(pickLanguage("En", "de-DE")).toBe("En");
  });

  it("uses German for German system locales", () => {
    for (const locale of ["de", "de-DE", "de-AT", "DE-ch"]) {
      expect(pickLanguage("System", locale)).toBe("De");
    }
  });

  it("uses English for everything else", () => {
    for (const locale of ["en-US", "fr-FR", "", "den", "nl-DE"]) {
      expect(pickLanguage("System", locale)).toBe("En");
    }
  });
});
```

Run: `pnpm install && pnpm --filter @fabi-clicker/desktop test`
Expected: FAIL, Vitest meldet, dass `./language` nicht gefunden wird.

- [ ] **Step 8: `pickLanguage` schreiben**

`apps/desktop/src/language.ts`:

```ts
export type Language = "De" | "En";
export type LanguageSetting = "System" | Language;

export function pickLanguage(setting: LanguageSetting, systemLocale: string): Language {
  if (setting !== "System") {
    return setting;
  }
  const primary = systemLocale.toLowerCase().split("-")[0];
  return primary === "de" ? "De" : "En";
}
```

Run: `pnpm --filter @fabi-clicker/desktop test`
Expected: PASS, 3 Tests.

- [ ] **Step 9: Tauri-Gerüst anlegen**

`apps/desktop/src-tauri/Cargo.toml`:

```toml
[package]
name = "fabi-clicker"
version = "0.1.0"
description = "fabi.ac Clicker"
edition = "2021"
publish = false

[lib]
name = "fabi_clicker_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = true
```

Kein `panic = "abort"`: Bei einem Panic im Worker muss der `Drop` der Engine die synthetisch gedrückte Taste noch freigeben können.

`apps/desktop/src-tauri/build.rs`:

```rust
fn main() {
    tauri_build::build()
}
```

`apps/desktop/src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "fabi.ac Clicker",
  "version": "0.1.0",
  "identifier": "ac.fabi.clicker",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "fabi.ac Clicker",
        "width": 340,
        "height": 420,
        "resizable": false,
        "maximizable": false,
        "fullscreen": false
      }
    ],
    "security": {
      "csp": "default-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["app", "dmg"],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  }
}
```

`apps/desktop/src-tauri/capabilities/default.json`:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Minimal permissions for the main window",
  "windows": ["main"],
  "permissions": ["core:event:allow-listen", "core:event:allow-unlisten"]
}
```

`apps/desktop/src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fabi_clicker_lib::run();
}
```

`apps/desktop/src-tauri/src/lib.rs`:

```rust
pub fn run() {
    let result = tauri::Builder::default().run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("fabi.ac Clicker konnte nicht starten: {error}");
        std::process::exit(1);
    }
}
```

- [ ] **Step 10: App-Icon aus dem Pixel-Maus-Logo erzeugen**

Das Logo ist 64 × 64 Pixel. Es wird ohne Glättung auf 1024 × 1024 vergrößert, daraus erzeugt die Tauri-CLI alle Icon-Größen. Die Quelle liegt im Website-Repo, die vergrößerte Datei wird committet (Freigabe als App-Icon: Spec, Abschnitt 15).

```bash
ffmpeg -loglevel error -y -i "../fabi.ac/public/assets/mark.png" \
  -vf "scale=1024:1024:flags=neighbor" apps/desktop/app-icon.png
sips -g pixelWidth -g pixelHeight apps/desktop/app-icon.png
pnpm --filter @fabi-clicker/desktop tauri icon app-icon.png
ls apps/desktop/src-tauri/icons
```

Expected: `pixelWidth: 1024`, `pixelHeight: 1024`. Die Liste enthält mindestens `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`, `icon.ico`.

Danach `apps/desktop/app-icon.png` und ein Icon (`apps/desktop/src-tauri/icons/128x128.png`) mit dem Read-Tool ansehen: Die Maus muss scharfkantig und vollständig sichtbar sein. Die von der CLI zusätzlich erzeugten Ordner `icons/android` und `icons/ios` löschen (`rm -rf apps/desktop/src-tauri/icons/android apps/desktop/src-tauri/icons/ios`), sie werden nicht gebraucht.

- [ ] **Step 11: Beide Frontends und die Rust-Seite prüfen**

Run: `pnpm check:ts`
Expected: Typecheck ohne Fehler, ESLint ohne Befund, 6 Tests grün (3 je Paket), `apps/web-widget/dist/index.html` und `apps/desktop/dist/index.html` existieren.

Run: `export PATH="$HOME/.cargo/bin:$PATH" && cargo generate-lockfile --manifest-path apps/desktop/src-tauri/Cargo.toml && pnpm check:rust`
Expected: `cargo fmt` ohne Ausgabe, Clippy ohne Warnung, `test result: ok. 0 passed`. Falls `cargo fmt --check` Unterschiede meldet: `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml` ausführen und erneut prüfen.

Run: `pnpm --filter @fabi-clicker/desktop tauri build --no-bundle`
Expected: Build endet ohne Fehler, die Binärdatei `apps/desktop/src-tauri/target/release/fabi-clicker` existiert. Größe mit `ls -lh` notieren.

- [ ] **Step 12: App einmal starten und ansehen**

Run: `apps/desktop/src-tauri/target/release/fabi-clicker & APP_PID=$!; sleep 3; screencapture -x "$TMPDIR/fabi-clicker-scaffold.png"; kill $APP_PID`
Expected: Auf dem Bildschirmfoto ist ein dunkles Fenster mit dem Text „fabi.ac Clicker“ zu sehen. Das Bild mit dem Read-Tool ansehen. Scheitert `screencapture` an fehlender Bildschirmaufnahme-Berechtigung, im Abschlussbericht als „nicht angesehen“ vermerken und weitermachen.

- [ ] **Step 13: CI-Workflow anlegen**

Die Actions werden auf Commit-Hashes festgelegt (Spec, Abschnitt 13). Hashes ermitteln:

```bash
gh api repos/actions/checkout/commits/v7.0.1 --jq .sha
gh api repos/pnpm/action-setup/commits/v6.1.1 --jq .sha
gh api repos/actions/setup-node/commits/v7.2.0 --jq .sha
gh api repos/dtolnay/rust-toolchain/commits/stable --jq .sha
```

Expected: vier Zeilen mit je 40 Hex-Zeichen. In der folgenden Datei jeden der vier Platzhalter in spitzen Klammern durch den zugehörigen Hash ersetzen. Die Datei darf danach keine spitze Klammer mehr enthalten.

`.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true

jobs:
  check:
    strategy:
      fail-fast: false
      matrix:
        os: [macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@<sha-checkout> # v7.0.1
      - uses: pnpm/action-setup@<sha-pnpm> # v6.1.1
      - uses: actions/setup-node@<sha-setup-node> # v7.2.0
        with:
          node-version: 22
          cache: pnpm
      - uses: dtolnay/rust-toolchain@<sha-rust-toolchain> # stable
        with:
          toolchain: stable
          components: clippy, rustfmt
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
      - run: pnpm --filter @fabi-clicker/desktop tauri build --no-bundle
```

Run: `grep -c "[<>]" .github/workflows/ci.yml; grep -E "uses: .+@[0-9a-f]{40} " .github/workflows/ci.yml | wc -l`
Expected: `0` und `4`.

Der Workflow läuft erst nach dem ersten Push. Bis dahin ist er ungeprüft, das steht so im Abschlussbericht.

- [ ] **Step 14: README schreiben**

`README.md`:

````markdown
# fabi.ac Clicker

Kleiner Desktop-Autoclicker für Windows 11 und macOS, passend zur fabi.ac-Regel „Autoclicker sind bis 14 CPS ausdrücklich erlaubt“. Dazu gehört ein Web-Widget mit Download und CPS-Tester.

Nutzung nur dort, wo Autoclicker erlaubt sind. Die App tarnt sich nicht und verspricht keine Kompatibilität mit Anti-Cheat-Systemen.

## Stand

Im Aufbau. Fertig sind das Projektgerüst und der getestete Kern (Konfiguration, Engine, Zustandsautomat). Die App klickt noch nicht: Die nativen Adapter für Windows und macOS, die Bedienoberfläche, das Widget und der Release-Workflow fehlen.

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

## Prüfungen

```bash
pnpm check        # alles
pnpm check:ts     # Typecheck, Lint, Tests, Build beider Frontends
pnpm check:rust   # cargo fmt --check, clippy, cargo test
```

`pnpm check:rust` setzt voraus, dass `apps/desktop/dist` existiert (entsteht durch `pnpm build`).

## Aufbau

- `apps/desktop`: Tauri-App, UI in `src`, Rust in `src-tauri`
- `apps/web-widget`: statisches Widget für die Einbettung per iframe
- `docs/superpowers/specs`: Design-Spec
````

- [ ] **Step 15: Commit**

```bash
git add package.json pnpm-workspace.yaml pnpm-lock.yaml .gitignore eslint.config.js tsconfig.base.json README.md apps .github
git status -sb
git commit -m "feat: scaffold monorepo with desktop and widget skeletons

pnpm workspace, Tauri 2 desktop shell, static widget skeleton,
root check scripts and a CI workflow for macOS and Windows.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

Vor dem Commit in `git status -sb` prüfen: kein `node_modules`, kein `dist`, kein `target`. `apps/desktop/src-tauri/Cargo.lock` und `pnpm-lock.yaml` sind dabei.

**Test command for this task:** `pnpm check`

---

### Task 2: Fehlercodes, Plattform-Typen und Konfiguration

**Files:**
- Create: `apps/desktop/src-tauri/src/error.rs`
- Create: `apps/desktop/src-tauri/src/platform/mod.rs`
- Create: `apps/desktop/src-tauri/src/config.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Crate aus Task 1.
- Produces:
  - `error::ErrorCode` mit den Varianten `InvalidValue`, `HotkeyNotAllowed`, `PermissionMissing`, `NoTarget`, `NotSupported`, `PlatformError`, `SettingsUnreadable`.
  - `platform::{ClickButton, MouseButton, Trigger, InputEvent, TargetId, Target, Permissions, PermissionKind, PlatformError, Clock, SystemClock, Platform}`.
  - `config::{Mode, Language, Hotkey, Config, ConfigPatch, Limits, LIMITS, RULE_CPS_LIMIT, HOLD_MAX_FRACTION, hotkey_allowed, load, save}` sowie `Config::validate`, `Config::with_patch`, `Config::over_rule_limit`.

- [ ] **Step 1: `error.rs` und `platform/mod.rs` anlegen**

Diese beiden Dateien enthalten nur Typen und Traits ohne eigene Logik, deshalb gibt es für sie keinen eigenen Test. Sie werden durch die Tests in Task 2 bis 6 benutzt.

`apps/desktop/src-tauri/src/error.rs`:

```rust
use serde::Serialize;

/// Feste Fehlercodes für IPC. Die Texte dazu stehen im Frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ErrorCode {
    InvalidValue,
    HotkeyNotAllowed,
    PermissionMissing,
    NoTarget,
    NotSupported,
    PlatformError,
    SettingsUnreadable,
}
```

`apps/desktop/src-tauri/src/platform/mod.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[cfg(test)]
pub mod mock;

/// Maustaste, die die Engine klickt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClickButton {
    Left,
    Right,
}

/// Physische Maustaste, die als Hotkey dienen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

/// Eine physische Taste oder Maustaste. `Key` trägt den nativen Tastencode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    Key(u32),
    Mouse(MouseButton),
}

/// Physische Eingabe aus dem Hook, injizierte Events sind schon entfernt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Down(Trigger),
    Up(Trigger),
}

/// Windows: `handle` ist das HWND, `app` leer. macOS: `handle` 0, `app` die Bundle-ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetId {
    pub handle: u64,
    pub pid: u32,
    pub app: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub id: TargetId,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Permissions {
    pub accessibility: bool,
    pub input_monitoring: bool,
}

impl Permissions {
    pub const GRANTED: Permissions = Permissions {
        accessibility: true,
        input_monitoring: true,
    };

    pub fn all(&self) -> bool {
        self.accessibility && self.input_monitoring
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionKind {
    Accessibility,
    InputMonitoring,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformError(pub String);

/// Monotone Zeit seit einem beliebigen, festen Startpunkt.
pub trait Clock: Send + Sync {
    fn now(&self) -> Duration;
}

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

pub trait Platform: Send + Sync {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError>;
    fn foreground(&self) -> Result<Option<Target>, PlatformError>;
    fn permissions(&self) -> Permissions;
    fn open_permission_settings(&self, kind: PermissionKind) -> Result<(), PlatformError>;
}
```

Die Zeile `#[cfg(test)] pub mod mock;` verweist auf eine Datei, die erst Task 3 anlegt. Bis dahin eine leere Datei `apps/desktop/src-tauri/src/platform/mock.rs` anlegen (Inhalt: keine Zeile), damit die Tests kompilieren.

- [ ] **Step 2: Failing Tests für `config.rs` schreiben**

`apps/desktop/src-tauri/src/lib.rs` ersetzen durch:

```rust
pub mod config;
pub mod error;
pub mod platform;

pub fn run() {
    let result = tauri::Builder::default().run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("fabi.ac Clicker konnte nicht starten: {error}");
        std::process::exit(1);
    }
}
```

`apps/desktop/src-tauri/src/config.rs` anlegen, zunächst nur mit dem Testmodul:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::MouseButton;
    use std::path::PathBuf;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fabi-clicker-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("nested").join("settings.json")
    }

    #[test]
    fn defaults_match_spec() {
        let c = Config::default();
        assert_eq!(c.cps, 14.0);
        assert_eq!(c.mode, Mode::Hold);
        assert_eq!(c.click_button, ClickButton::Left);
        assert_eq!(c.hold_ms, 25);
        assert!(!c.randomizer_enabled);
        assert_eq!(c.randomizer_strength, 0.10);
        assert_eq!(c.hotkey, None);
        assert!(!c.focus_check_enabled);
        assert_eq!(c.language, Language::System);
        assert_eq!(c.validate(), Ok(()));
        assert!(!c.over_rule_limit());
    }

    #[test]
    fn limits_match_spec() {
        assert_eq!(LIMITS.cps_min, 1.0);
        assert_eq!(LIMITS.cps_max, 22.0);
        assert_eq!(LIMITS.cps_step, 0.1);
        assert_eq!(LIMITS.rule_cps_limit, 14.0);
        assert_eq!(LIMITS.hold_ms_min, 1);
        assert_eq!(LIMITS.hold_ms_max, 100);
        assert_eq!(LIMITS.randomizer_max, 0.25);
    }

    #[test]
    fn patch_accepts_range_edges_and_rounds_cps() {
        let c = Config::default();
        let lo = c.with_patch(&ConfigPatch { cps: Some(1.0), ..Default::default() });
        assert_eq!(lo.map(|c| c.cps), Ok(1.0));
        let hi = c.with_patch(&ConfigPatch { cps: Some(22.0), ..Default::default() });
        assert_eq!(hi.map(|c| c.cps), Ok(22.0));
        let rounded = c.with_patch(&ConfigPatch { cps: Some(13.44), ..Default::default() });
        assert_eq!(rounded.map(|c| c.cps), Ok(13.4));
    }

    #[test]
    fn patch_rejects_invalid_numbers_and_keeps_config() {
        let c = Config::default();
        for bad in [0.9, 22.1, 0.0, -3.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let r = c.with_patch(&ConfigPatch { cps: Some(bad), ..Default::default() });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "cps {bad}");
        }
        for bad in [-0.01, 0.26, f64::NAN, f64::INFINITY] {
            let r = c.with_patch(&ConfigPatch { randomizer_strength: Some(bad), ..Default::default() });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "strength {bad}");
        }
        for bad in [0, 101, u32::MAX] {
            let r = c.with_patch(&ConfigPatch { hold_ms: Some(bad), ..Default::default() });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "hold_ms {bad}");
        }
        assert_eq!(c, Config::default());
    }

    #[test]
    fn over_rule_limit_starts_above_fourteen() {
        let c = Config::default();
        let at = c.with_patch(&ConfigPatch { cps: Some(14.0), ..Default::default() }).unwrap();
        assert!(!at.over_rule_limit());
        let above = c.with_patch(&ConfigPatch { cps: Some(14.1), ..Default::default() }).unwrap();
        assert!(above.over_rule_limit());
    }

    #[test]
    fn left_mouse_is_no_toggle_hotkey() {
        let left = Trigger::Mouse(MouseButton::Left);
        assert!(hotkey_allowed(Mode::Hold, left));
        assert!(!hotkey_allowed(Mode::Toggle, left));
        assert!(hotkey_allowed(Mode::Toggle, Trigger::Mouse(MouseButton::X1)));
        assert!(hotkey_allowed(Mode::Toggle, Trigger::Key(70)));

        let c = Config {
            hotkey: Some(Hotkey { trigger: left, label: "Maus links".into() }),
            ..Config::default()
        };
        assert_eq!(c.validate(), Ok(()));
        let r = c.with_patch(&ConfigPatch { mode: Some(Mode::Toggle), ..Default::default() });
        assert_eq!(r, Err(ErrorCode::HotkeyNotAllowed));
    }

    #[test]
    fn clear_hotkey_removes_it() {
        let c = Config {
            hotkey: Some(Hotkey { trigger: Trigger::Key(70), label: "F".into() }),
            ..Config::default()
        };
        let cleared = c.with_patch(&ConfigPatch { clear_hotkey: true, ..Default::default() }).unwrap();
        assert_eq!(cleared.hotkey, None);
    }

    #[test]
    fn patch_json_rejects_unknown_fields() {
        let ok: Result<ConfigPatch, _> = serde_json::from_str(r#"{"cps": 12.5}"#);
        assert_eq!(ok.unwrap().cps, Some(12.5));
        let bad: Result<ConfigPatch, _> = serde_json::from_str(r#"{"cps": 12.5, "admin": true}"#);
        assert!(bad.is_err());
    }

    #[test]
    fn save_creates_parent_dir_and_roundtrips() {
        let path = temp_file("roundtrip");
        let c = Config {
            cps: 9.5,
            mode: Mode::Toggle,
            hotkey: Some(Hotkey { trigger: Trigger::Mouse(MouseButton::X2), label: "Maus 5".into() }),
            ..Config::default()
        };
        save(&path, &c).unwrap();
        assert_eq!(load(&path), (c, None));
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn load_without_file_gives_defaults_without_error() {
        let path = temp_file("missing");
        assert_eq!(load(&path), (Config::default(), None));
    }

    #[test]
    fn load_of_broken_file_gives_defaults_with_error() {
        let path = temp_file("broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load(&path), (Config::default(), Some(ErrorCode::SettingsUnreadable)));
    }

    #[test]
    fn load_rejects_out_of_range_values() {
        let path = temp_file("range");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"cps": 500.0}"#).unwrap();
        assert_eq!(load(&path), (Config::default(), Some(ErrorCode::SettingsUnreadable)));
        std::fs::write(&path, r#"{"mode": "Toggle", "hotkey": {"trigger": {"Mouse": "Left"}, "label": "x"}}"#).unwrap();
        assert_eq!(load(&path), (Config::default(), Some(ErrorCode::SettingsUnreadable)));
    }

    #[test]
    fn load_fills_missing_and_ignores_unknown() {
        let path = temp_file("partial");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"cps": 8.0, "future_field": [1, 2, 3]}"#).unwrap();
        let (c, err) = load(&path);
        assert_eq!(err, None);
        assert_eq!(c.cps, 8.0);
        assert_eq!(c.hold_ms, 25);
        assert_eq!(c.mode, Mode::Hold);
    }
}
```

- [ ] **Step 3: Tests fehlschlagen sehen**

Run: `export PATH="$HOME/.cargo/bin:$PATH" && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked config::`
Expected: FAIL beim Kompilieren, unter anderem `cannot find type Config in this scope`.

- [ ] **Step 4: `config.rs` implementieren**

Über dem Testmodul in `apps/desktop/src-tauri/src/config.rs` einfügen:

```rust
use crate::error::ErrorCode;
use crate::platform::{ClickButton, MouseButton, Trigger};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CPS_MIN: f64 = 1.0;
pub const CPS_MAX: f64 = 22.0;
pub const CPS_STEP: f64 = 0.1;
pub const CPS_DEFAULT: f64 = 14.0;
/// fabi.ac-Regel: Autoclicker sind bis 14 CPS ausdrücklich erlaubt.
pub const RULE_CPS_LIMIT: f64 = 14.0;
pub const HOLD_MS_MIN: u32 = 1;
pub const HOLD_MS_MAX: u32 = 100;
pub const HOLD_MS_DEFAULT: u32 = 25;
/// Die Taste bleibt höchstens diesen Anteil des Intervalls gedrückt.
pub const HOLD_MAX_FRACTION: f64 = 0.5;
pub const RANDOMIZER_MAX: f64 = 0.25;
pub const RANDOMIZER_DEFAULT: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    System,
    De,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub trigger: Trigger,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub cps: f64,
    pub mode: Mode,
    pub click_button: ClickButton,
    pub hold_ms: u32,
    pub randomizer_enabled: bool,
    pub randomizer_strength: f64,
    pub hotkey: Option<Hotkey>,
    pub focus_check_enabled: bool,
    pub language: Language,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cps: CPS_DEFAULT,
            mode: Mode::Hold,
            click_button: ClickButton::Left,
            hold_ms: HOLD_MS_DEFAULT,
            randomizer_enabled: false,
            randomizer_strength: RANDOMIZER_DEFAULT,
            hotkey: None,
            focus_check_enabled: false,
            language: Language::System,
        }
    }
}

/// Teil-Update aus der UI. Der Hotkey wird nur über die Aufnahme gesetzt.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigPatch {
    pub cps: Option<f64>,
    pub mode: Option<Mode>,
    pub click_button: Option<ClickButton>,
    pub hold_ms: Option<u32>,
    pub randomizer_enabled: Option<bool>,
    pub randomizer_strength: Option<f64>,
    pub clear_hotkey: bool,
    pub focus_check_enabled: Option<bool>,
    pub language: Option<Language>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Limits {
    pub cps_min: f64,
    pub cps_max: f64,
    pub cps_step: f64,
    pub rule_cps_limit: f64,
    pub hold_ms_min: u32,
    pub hold_ms_max: u32,
    pub randomizer_max: f64,
}

pub const LIMITS: Limits = Limits {
    cps_min: CPS_MIN,
    cps_max: CPS_MAX,
    cps_step: CPS_STEP,
    rule_cps_limit: RULE_CPS_LIMIT,
    hold_ms_min: HOLD_MS_MIN,
    hold_ms_max: HOLD_MS_MAX,
    randomizer_max: RANDOMIZER_MAX,
};

/// Die linke Maustaste ist als Toggle-Hotkey gesperrt, sonst wäre die App nicht mehr bedienbar.
pub fn hotkey_allowed(mode: Mode, trigger: Trigger) -> bool {
    !(mode == Mode::Toggle && trigger == Trigger::Mouse(MouseButton::Left))
}

fn round_cps(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

impl Config {
    pub fn validate(&self) -> Result<(), ErrorCode> {
        if !self.cps.is_finite() || self.cps < CPS_MIN || self.cps > CPS_MAX {
            return Err(ErrorCode::InvalidValue);
        }
        if self.hold_ms < HOLD_MS_MIN || self.hold_ms > HOLD_MS_MAX {
            return Err(ErrorCode::InvalidValue);
        }
        if !self.randomizer_strength.is_finite()
            || self.randomizer_strength < 0.0
            || self.randomizer_strength > RANDOMIZER_MAX
        {
            return Err(ErrorCode::InvalidValue);
        }
        if let Some(hotkey) = &self.hotkey {
            if !hotkey_allowed(self.mode, hotkey.trigger) {
                return Err(ErrorCode::HotkeyNotAllowed);
            }
        }
        Ok(())
    }

    /// Liefert die geänderte Konfiguration oder einen Fehler. `self` bleibt unverändert.
    pub fn with_patch(&self, patch: &ConfigPatch) -> Result<Config, ErrorCode> {
        let mut next = self.clone();
        if let Some(cps) = patch.cps {
            next.cps = cps;
        }
        if let Some(mode) = patch.mode {
            next.mode = mode;
        }
        if let Some(button) = patch.click_button {
            next.click_button = button;
        }
        if let Some(hold_ms) = patch.hold_ms {
            next.hold_ms = hold_ms;
        }
        if let Some(enabled) = patch.randomizer_enabled {
            next.randomizer_enabled = enabled;
        }
        if let Some(strength) = patch.randomizer_strength {
            next.randomizer_strength = strength;
        }
        if patch.clear_hotkey {
            next.hotkey = None;
        }
        if let Some(enabled) = patch.focus_check_enabled {
            next.focus_check_enabled = enabled;
        }
        if let Some(language) = patch.language {
            next.language = language;
        }
        next.validate()?;
        next.cps = round_cps(next.cps);
        Ok(next)
    }

    pub fn over_rule_limit(&self) -> bool {
        self.cps > RULE_CPS_LIMIT
    }
}

/// Lädt die Einstellungen. Fehlt die Datei, gelten die Defaults ohne Fehler.
/// Ist sie unlesbar oder enthält sie unzulässige Werte, gelten die Defaults mit Fehler.
pub fn load(path: &Path) -> (Config, Option<ErrorCode>) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Config::default(), None)
        }
        Err(_) => return (Config::default(), Some(ErrorCode::SettingsUnreadable)),
    };
    match serde_json::from_str::<Config>(&text) {
        Ok(config) if config.validate().is_ok() => (config, None),
        _ => (Config::default(), Some(ErrorCode::SettingsUnreadable)),
    }
}

/// Schreibt erst in eine temporäre Datei und benennt sie dann um.
pub fn save(path: &Path, config: &Config) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(config).map_err(std::io::Error::other)?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}
```

- [ ] **Step 5: Tests bestehen sehen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked config::`
Expected: PASS, 13 Tests.

Run: `pnpm check:rust`
Expected: `cargo fmt` ohne Ausgabe, Clippy ohne Warnung, alle Tests grün. Meldet `cargo fmt --check` Unterschiede, `cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml` ausführen und wiederholen.

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src-tauri/src
git commit -m "feat(core): add config with validation, load and save

Central limits and defaults, patch validation, settings file with
defaults on unreadable or out-of-range content.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

**Test command for this task:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked config::`

---

### Task 3: Mock-Plattform

**Files:**
- Modify: `apps/desktop/src-tauri/src/platform/mock.rs` (in Task 2 leer angelegt)

**Interfaces:**
- Consumes: `platform::{Platform, ClickButton, Target, TargetId, Permissions, PermissionKind, PlatformError}` aus Task 2.
- Produces (nur unter `cfg(test)`): `platform::mock::{MockPlatform, Call}` mit `MockPlatform::new() -> Arc<MockPlatform>`, `calls() -> Vec<Call>`, `downs() -> usize`, `ups() -> usize`, `set_foreground(Option<Target>)`, `set_fail_down(bool)`, `set_fail_up(bool)`, `set_fail_foreground(bool)`, sowie die Hilfsfunktion `target(handle: u64, name: &str) -> Target`.

- [ ] **Step 1: Failing Test schreiben**

`apps/desktop/src-tauri/src/platform/mock.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_calls_in_order() {
        let p = MockPlatform::new();
        p.mouse_down(ClickButton::Left).unwrap();
        p.mouse_up(ClickButton::Left).unwrap();
        p.mouse_down(ClickButton::Right).unwrap();
        assert_eq!(
            p.calls(),
            vec![
                Call::Down(ClickButton::Left),
                Call::Up(ClickButton::Left),
                Call::Down(ClickButton::Right)
            ]
        );
        assert_eq!(p.downs(), 2);
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn failures_are_switchable_and_not_recorded() {
        let p = MockPlatform::new();
        p.set_fail_down(true);
        assert!(p.mouse_down(ClickButton::Left).is_err());
        p.set_fail_up(true);
        assert!(p.mouse_up(ClickButton::Left).is_err());
        assert!(p.calls().is_empty());
        p.set_fail_foreground(true);
        assert!(p.foreground().is_err());
    }

    #[test]
    fn foreground_is_settable() {
        let p = MockPlatform::new();
        assert_eq!(p.foreground(), Ok(None));
        p.set_foreground(Some(target(7, "Minecraft")));
        assert_eq!(p.foreground().unwrap().unwrap().name, "Minecraft");
        assert_eq!(target(7, "a").id, target(7, "b").id);
        assert_ne!(target(7, "a").id, target(8, "a").id);
    }
}
```

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked mock::`
Expected: FAIL beim Kompilieren, `cannot find ... MockPlatform`.

- [ ] **Step 2: Mock implementieren**

Über dem Testmodul einfügen:

```rust
use super::{
    ClickButton, PermissionKind, Permissions, Platform, PlatformError, Target, TargetId,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    Down(ClickButton),
    Up(ClickButton),
}

pub struct MockPlatform {
    calls: Mutex<Vec<Call>>,
    foreground: Mutex<Option<Target>>,
    fail_down: AtomicBool,
    fail_up: AtomicBool,
    fail_foreground: AtomicBool,
}

pub fn target(handle: u64, name: &str) -> Target {
    Target {
        id: TargetId {
            handle,
            pid: 100,
            app: String::new(),
        },
        name: name.to_string(),
    }
}

impl MockPlatform {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            foreground: Mutex::new(None),
            fail_down: AtomicBool::new(false),
            fail_up: AtomicBool::new(false),
            fail_foreground: AtomicBool::new(false),
        })
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn downs(&self) -> usize {
        self.calls().iter().filter(|c| matches!(c, Call::Down(_))).count()
    }

    pub fn ups(&self) -> usize {
        self.calls().iter().filter(|c| matches!(c, Call::Up(_))).count()
    }

    pub fn set_foreground(&self, target: Option<Target>) {
        *self.foreground.lock().unwrap() = target;
    }

    pub fn set_fail_down(&self, fail: bool) {
        self.fail_down.store(fail, Ordering::SeqCst);
    }

    pub fn set_fail_up(&self, fail: bool) {
        self.fail_up.store(fail, Ordering::SeqCst);
    }

    pub fn set_fail_foreground(&self, fail: bool) {
        self.fail_foreground.store(fail, Ordering::SeqCst);
    }
}

impl Platform for MockPlatform {
    fn mouse_down(&self, button: ClickButton) -> Result<(), PlatformError> {
        if self.fail_down.load(Ordering::SeqCst) {
            return Err(PlatformError("down".into()));
        }
        self.calls.lock().unwrap().push(Call::Down(button));
        Ok(())
    }

    fn mouse_up(&self, button: ClickButton) -> Result<(), PlatformError> {
        if self.fail_up.load(Ordering::SeqCst) {
            return Err(PlatformError("up".into()));
        }
        self.calls.lock().unwrap().push(Call::Up(button));
        Ok(())
    }

    fn foreground(&self) -> Result<Option<Target>, PlatformError> {
        if self.fail_foreground.load(Ordering::SeqCst) {
            return Err(PlatformError("foreground".into()));
        }
        Ok(self.foreground.lock().unwrap().clone())
    }

    fn permissions(&self) -> Permissions {
        Permissions::GRANTED
    }

    fn open_permission_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Ok(())
    }
}
```

- [ ] **Step 3: Tests bestehen sehen und committen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked mock::`
Expected: PASS, 3 Tests.

Run: `pnpm check:rust`
Expected: ohne Befund, alle Tests grün.

```bash
git add apps/desktop/src-tauri/src/platform/mock.rs
git commit -m "test(core): add mock platform

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

**Test command for this task:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked mock::`

---

### Task 4: Zeitraster und Randomizer (reine Funktionen)

**Files:**
- Create: `apps/desktop/src-tauri/src/engine.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs` (Zeile `pub mod engine;` ergänzen)

**Interfaces:**
- Consumes: `config::HOLD_MAX_FRACTION`.
- Produces: `engine::Rng` mit `Rng::new(seed: u64) -> Rng` und `next_f64(&mut self) -> f64` (Wert in `[0, 1)`), `engine::press_offset(k: u64, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration` (Abstand des Klicks `k` zur Startzeit), `engine::hold_duration(hold_ms: u32, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration`.

- [ ] **Step 1: Failing Tests schreiben**

In `apps/desktop/src-tauri/src/lib.rs` nach `pub mod config;` die Zeile `pub mod engine;` einfügen.

`apps/desktop/src-tauri/src/engine.rs`:

```rust
#[cfg(test)]
mod schedule_tests {
    use super::*;

    fn press_times(cps: f64, strength: Option<f64>, count: u64, seed: u64) -> Vec<f64> {
        let mut rng = Rng::new(seed);
        (0..count)
            .map(|k| press_offset(k, cps, strength, &mut rng).as_secs_f64())
            .collect()
    }

    #[test]
    fn rng_stays_in_unit_interval_and_varies() {
        let mut rng = Rng::new(1);
        let values: Vec<f64> = (0..10_000).map(|_| rng.next_f64()).collect();
        assert!(values.iter().all(|v| (0.0..1.0).contains(v)));
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        assert!((mean - 0.5).abs() < 0.02, "mean {mean}");
        let mut zero = Rng::new(0);
        assert_ne!(zero.next_f64(), zero.next_f64());
    }

    #[test]
    fn grid_without_randomizer_is_exact() {
        let times = press_times(14.0, None, 29, 1);
        for (k, t) in times.iter().enumerate() {
            assert!((t - k as f64 / 14.0).abs() < 1e-9, "k {k}");
        }
    }

    #[test]
    fn randomizer_keeps_minimum_gap() {
        for cps in [1.0, 14.0, 22.0] {
            let t = 1.0 / cps;
            let times = press_times(cps, Some(0.25), 5_000, 7);
            for pair in times.windows(2) {
                let gap = pair[1] - pair[0];
                assert!(gap >= 0.75 * t - 1e-9, "cps {cps} gap {gap}");
                assert!(gap <= 1.25 * t + 1e-9, "cps {cps} gap {gap}");
            }
        }
    }

    #[test]
    fn randomizer_does_not_drift() {
        let cps = 14.0;
        let n = 20_000u64;
        let times = press_times(cps, Some(0.25), n, 99);
        let mean_interval = (times[times.len() - 1] - times[0]) / (n - 1) as f64;
        assert!((mean_interval - 1.0 / cps).abs() < 1e-5, "mean {mean_interval}");
    }

    #[test]
    fn no_second_window_exceeds_target_plus_one() {
        for (cps, limit) in [(14.0, 15usize), (22.0, 23), (13.5, 15), (1.0, 2)] {
            let times = press_times(cps, Some(0.25), 6_000, 3);
            let mut start = 0;
            for end in 0..times.len() {
                while times[end] - times[start] >= 1.0 {
                    start += 1;
                }
                assert!(end - start + 1 <= limit, "cps {cps}: {} clicks", end - start + 1);
            }
        }
    }

    #[test]
    fn hold_is_capped_at_half_interval() {
        let mut rng = Rng::new(5);
        assert_eq!(hold_duration(25, 14.0, None, &mut rng), Duration::from_millis(25));
        let capped = hold_duration(100, 22.0, None, &mut rng).as_secs_f64();
        assert!((capped - 0.5 / 22.0).abs() < 1e-9);
        for _ in 0..2_000 {
            let h = hold_duration(100, 22.0, Some(0.25), &mut rng).as_secs_f64();
            assert!(h <= 0.5 / 22.0 + 1e-9);
            assert!(h >= 0.001);
        }
    }

    #[test]
    fn hold_varies_within_strength() {
        let mut rng = Rng::new(11);
        let holds: Vec<f64> = (0..2_000)
            .map(|_| hold_duration(20, 5.0, Some(0.25), &mut rng).as_secs_f64())
            .collect();
        assert!(holds.iter().all(|h| *h >= 0.015 - 1e-9 && *h <= 0.025 + 1e-9));
        let min = holds.iter().cloned().fold(f64::MAX, f64::min);
        let max = holds.iter().cloned().fold(f64::MIN, f64::max);
        assert!(max - min > 0.005, "spread {}", max - min);
    }
}
```

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked schedule_tests`
Expected: FAIL beim Kompilieren, `cannot find ... Rng`.

- [ ] **Step 2: Funktionen implementieren**

Über dem Testmodul in `engine.rs` einfügen:

```rust
use crate::config::HOLD_MAX_FRACTION;
use std::time::Duration;

/// Kleiner xorshift-Generator. Reicht für die Streuung, ist kein Kryptozufall.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    /// Gleichverteilt in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Abstand des Klicks `k` zur Startzeit: `k·T` plus Versatz in `[0, s·T)`.
/// Der Versatz hängt am festen Raster, nicht am vorherigen Klick. Dadurch
/// bleibt das mittlere Intervall `T` und der kleinste Abstand `T·(1 − s)`.
pub fn press_offset(k: u64, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration {
    let t = 1.0 / cps;
    let jitter = match strength {
        Some(s) => s * t * rng.next_f64(),
        None => 0.0,
    };
    Duration::from_secs_f64(k as f64 * t + jitter)
}

/// Tastendauer: Grundwert, mit Randomizer um `±s` gestreut, höchstens die
/// Hälfte des Intervalls und mindestens 1 ms.
pub fn hold_duration(hold_ms: u32, cps: f64, strength: Option<f64>, rng: &mut Rng) -> Duration {
    let t = 1.0 / cps;
    let base = f64::from(hold_ms) / 1000.0;
    let factor = match strength {
        Some(s) => 1.0 - s + 2.0 * s * rng.next_f64(),
        None => 1.0,
    };
    Duration::from_secs_f64((base * factor).min(t * HOLD_MAX_FRACTION).max(0.001))
}
```

- [ ] **Step 3: Tests bestehen sehen und committen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked schedule_tests`
Expected: PASS, 7 Tests.

Run: `pnpm check:rust`
Expected: ohne Befund, alle Tests grün.

```bash
git add apps/desktop/src-tauri/src/engine.rs apps/desktop/src-tauri/src/lib.rs
git commit -m "feat(core): add click grid and randomizer

Jitter is anchored to the fixed grid, so the mean interval does not
drift and no one-second window exceeds target CPS plus one.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

**Test command for this task:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked schedule_tests`

---

### Task 5: Engine-Kern und Worker-Thread

**Files:**
- Modify: `apps/desktop/src-tauri/src/engine.rs`

**Interfaces:**
- Consumes: `Rng`, `press_offset`, `hold_duration` aus Task 4. `platform::{Platform, Clock, ClickButton, TargetId}` aus Task 2. `platform::mock::{MockPlatform, Call, target}` aus Task 3.
- Produces:
  - `engine::ClickParams { cps: f64, button: ClickButton, hold_ms: u32, randomizer: Option<f64>, target: Option<TargetId> }`
  - `engine::StopReason` mit `User`, `Hotkey`, `FocusLost`, `PermissionLost`, `HookFailed`, `PlatformError`
  - `engine::EngineEvent::Stopped(StopReason)`
  - `engine::Command` mit `Start(ClickParams)`, `Update(ClickParams)`, `Stop`, `Shutdown`
  - `engine::EngineCore` mit `new(platform: Arc<dyn Platform>, seed: u64)`, `is_running()`, `next_deadline() -> Option<Duration>`, `start(params, now: Duration)`, `update(params, now: Duration)`, `stop()`, `tick(now: Duration) -> Option<EngineEvent>`
  - `engine::EngineHandle` mit `spawn(platform: Arc<dyn Platform>, clock: Arc<dyn Clock>, on_event: Box<dyn Fn(EngineEvent) + Send>) -> std::io::Result<EngineHandle>` und `send(&self, command: Command) -> bool`. `Drop` beendet den Thread.

- [ ] **Step 1: Failing Tests für `EngineCore` schreiben**

Am Ende von `engine.rs` anfügen:

```rust
#[cfg(test)]
mod core_tests {
    use super::*;
    use crate::platform::mock::{target, Call, MockPlatform};
    use crate::platform::ClickButton;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn params(cps: f64) -> ClickParams {
        ClickParams {
            cps,
            button: ClickButton::Left,
            hold_ms: 25,
            randomizer: None,
            target: None,
        }
    }

    /// Führt alle fälligen Schritte bis einschließlich `end` aus, jeweils genau zum Fälligkeitszeitpunkt.
    fn run_until(core: &mut EngineCore, end: Duration) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Some(deadline) = core.next_deadline() {
            if deadline > end {
                break;
            }
            if let Some(event) = core.tick(deadline) {
                events.push(event);
            }
        }
        events
    }

    #[test]
    fn idle_core_has_no_deadline_and_does_nothing() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
        assert_eq!(core.tick(ms(500)), None);
        core.stop();
        assert!(p.calls().is_empty());
    }

    #[test]
    fn clicks_at_target_rate_with_down_up_pairs() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(1000));
        assert!(core.is_running());
        let events = run_until(&mut core, ms(1999));
        assert!(events.is_empty());
        assert_eq!(p.downs(), 10);
        assert_eq!(p.ups(), 10);
        for pair in p.calls().chunks(2) {
            assert_eq!(pair, [Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]);
        }
    }

    #[test]
    fn first_click_comes_immediately_and_release_after_hold() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(1000));
        assert_eq!(core.next_deadline(), Some(ms(1000)));
        core.tick(ms(1000));
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Left)]);
        assert_eq!(core.next_deadline(), Some(ms(1025)));
        core.tick(ms(1024));
        assert_eq!(p.ups(), 0);
        core.tick(ms(1025));
        assert_eq!(p.ups(), 1);
        assert_eq!(core.next_deadline(), Some(ms(1100)));
    }

    #[test]
    fn right_button_is_used_when_configured() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut right = params(10.0);
        right.button = ClickButton::Right;
        core.start(right, ms(0));
        run_until(&mut core, ms(50));
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Right), Call::Up(ClickButton::Right)]);
    }

    #[test]
    fn start_is_idempotent() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(40));
        core.start(params(20.0), ms(40));
        assert_eq!(core.next_deadline(), Some(ms(100)));
        run_until(&mut core, ms(999));
        assert_eq!(p.downs(), 10);
    }

    #[test]
    fn stop_while_pressed_releases_the_button() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 0);
        core.stop();
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]);
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
        core.stop();
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn stop_between_clicks_sends_nothing() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(50));
        core.stop();
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 1);
        assert_eq!(core.tick(ms(100)), None);
        assert_eq!(p.downs(), 1);
    }

    #[test]
    fn drop_while_pressed_releases_the_button() {
        let p = MockPlatform::new();
        {
            let mut core = EngineCore::new(p.clone(), 1);
            core.start(params(10.0), ms(0));
            core.tick(ms(0));
        }
        assert_eq!(p.ups(), 1);
    }

    #[test]
    fn stop_survives_failing_release() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        p.set_fail_up(true);
        core.stop();
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn failing_press_stops_with_platform_error() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        p.set_fail_down(true);
        core.start(params(10.0), ms(0));
        assert_eq!(core.tick(ms(0)), Some(EngineEvent::Stopped(StopReason::PlatformError)));
        assert!(!core.is_running());
        assert!(p.calls().is_empty());
    }

    #[test]
    fn failing_release_stops_with_platform_error() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        p.set_fail_up(true);
        assert_eq!(core.tick(ms(25)), Some(EngineEvent::Stopped(StopReason::PlatformError)));
        assert!(!core.is_running());
    }

    #[test]
    fn focus_loss_stops_before_the_click() {
        let p = MockPlatform::new();
        let game = target(7, "Minecraft");
        p.set_foreground(Some(game.clone()));
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(game.id.clone());
        core.start(focused, ms(0));
        run_until(&mut core, ms(250));
        assert_eq!(p.downs(), 3);
        p.set_foreground(Some(target(8, "Browser")));
        let events = run_until(&mut core, ms(1000));
        assert_eq!(events, vec![EngineEvent::Stopped(StopReason::FocusLost)]);
        assert_eq!(p.downs(), 3);
        assert_eq!(p.ups(), 3);
        assert!(!core.is_running());
    }

    #[test]
    fn missing_foreground_counts_as_focus_loss() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(target(7, "Minecraft").id);
        core.start(focused, ms(0));
        assert_eq!(core.tick(ms(0)), Some(EngineEvent::Stopped(StopReason::FocusLost)));
        assert_eq!(p.downs(), 0);
    }

    #[test]
    fn foreground_error_stops_with_platform_error() {
        let p = MockPlatform::new();
        p.set_fail_foreground(true);
        let mut core = EngineCore::new(p.clone(), 1);
        let mut focused = params(10.0);
        focused.target = Some(target(7, "Minecraft").id);
        core.start(focused, ms(0));
        assert_eq!(core.tick(ms(0)), Some(EngineEvent::Stopped(StopReason::PlatformError)));
        assert_eq!(p.downs(), 0);
    }

    #[test]
    fn update_restarts_the_grid_with_new_rate() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        run_until(&mut core, ms(50));
        core.update(params(20.0), ms(60));
        assert_eq!(core.next_deadline(), Some(ms(60)));
        run_until(&mut core, ms(1059));
        assert_eq!(p.downs(), 1 + 20);
    }

    #[test]
    fn update_while_pressed_releases_first() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        core.update(params(20.0), ms(10));
        assert_eq!(p.calls(), vec![Call::Down(ClickButton::Left), Call::Up(ClickButton::Left)]);
        assert!(core.is_running());
    }

    #[test]
    fn update_while_idle_does_not_start() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.update(params(20.0), ms(10));
        assert!(!core.is_running());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn late_wakeup_skips_missed_grid_points() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        core.start(params(10.0), ms(0));
        core.tick(ms(0));
        // Der Worker wacht erst bei 480 ms wieder auf. Die Rasterpunkte 100 bis 400 sind vorbei.
        core.tick(ms(480));
        assert_eq!(p.ups(), 1);
        assert_eq!(core.next_deadline(), Some(ms(500)));
        run_until(&mut core, ms(999));
        assert_eq!(p.downs(), 1 + 5);
    }

    #[test]
    fn long_pause_does_not_burst() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 1);
        let mut fast = params(22.0);
        fast.randomizer = Some(0.25);
        core.start(fast, ms(0));
        core.tick(ms(0));
        // Ruhezustand: zehn Minuten später.
        let wake = Duration::from_secs(600);
        core.tick(wake);
        assert_eq!(p.downs(), 1);
        assert_eq!(p.ups(), 1);
        let next = core.next_deadline().unwrap();
        assert!(next >= wake);
        assert!(next <= wake + Duration::from_secs_f64(1.25 / 22.0));
        run_until(&mut core, wake + Duration::from_secs(1));
        assert!(p.downs() <= 1 + 23, "downs {}", p.downs());
    }

    #[test]
    fn randomized_run_never_overlaps_and_keeps_rate() {
        let p = MockPlatform::new();
        let mut core = EngineCore::new(p.clone(), 42);
        let mut random = params(14.0);
        random.randomizer = Some(0.25);
        random.hold_ms = 100;
        core.start(random, ms(0));
        run_until(&mut core, Duration::from_secs(100));
        let calls = p.calls();
        for pair in calls.chunks(2) {
            assert!(matches!(pair, [Call::Down(_), Call::Up(_)]), "{pair:?}");
        }
        let downs = p.downs();
        assert!((1395..=1405).contains(&downs), "downs {downs}");
    }
}
```

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked core_tests`
Expected: FAIL beim Kompilieren, `cannot find ... EngineCore`.

- [ ] **Step 2: `EngineCore` implementieren**

Den `use`-Block am Anfang von `engine.rs` ersetzen durch:

```rust
use crate::config::HOLD_MAX_FRACTION;
use crate::platform::{ClickButton, Clock, Platform, TargetId};
use serde::Serialize;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
```

Zwischen `hold_duration` und dem ersten Testmodul einfügen:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct ClickParams {
    pub cps: f64,
    pub button: ClickButton,
    pub hold_ms: u32,
    /// Stärke des Randomizers, `None` wenn er aus ist.
    pub randomizer: Option<f64>,
    /// Zielfenster des Fokus-Checks, `None` wenn er aus ist.
    pub target: Option<TargetId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum StopReason {
    User,
    Hotkey,
    FocusLost,
    PermissionLost,
    HookFailed,
    PlatformError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEvent {
    Stopped(StopReason),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Start(ClickParams),
    Update(ClickParams),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    WaitPress { at: Duration },
    WaitRelease { at: Duration },
}

/// Synchroner Kern der Engine. Er kennt keine echte Zeit: Der Aufrufer fragt
/// `next_deadline` ab und ruft `tick` mit der aktuellen Zeit auf.
pub struct EngineCore {
    platform: Arc<dyn Platform>,
    rng: Rng,
    params: Option<ClickParams>,
    t0: Duration,
    k: u64,
    phase: Phase,
    pressed: Option<ClickButton>,
}

impl EngineCore {
    pub fn new(platform: Arc<dyn Platform>, seed: u64) -> Self {
        Self {
            platform,
            rng: Rng::new(seed),
            params: None,
            t0: Duration::ZERO,
            k: 0,
            phase: Phase::Idle,
            pressed: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn next_deadline(&self) -> Option<Duration> {
        match self.phase {
            Phase::Idle => None,
            Phase::WaitPress { at } | Phase::WaitRelease { at } => Some(at),
        }
    }

    /// Startet das Raster bei `now`. Läuft die Engine schon, passiert nichts.
    pub fn start(&mut self, params: ClickParams, now: Duration) {
        if self.is_running() {
            return;
        }
        self.begin(params, now);
    }

    /// Übernimmt neue Werte und beginnt das Raster neu. Im Leerlauf passiert nichts.
    pub fn update(&mut self, params: ClickParams, now: Duration) {
        if !self.is_running() {
            return;
        }
        self.release();
        self.begin(params, now);
    }

    /// Stoppt und gibt eine synthetisch gedrückte Taste frei. Mehrfach aufrufbar.
    pub fn stop(&mut self) {
        self.release();
        self.phase = Phase::Idle;
        self.params = None;
    }

    pub fn tick(&mut self, now: Duration) -> Option<EngineEvent> {
        let (button, hold_ms, cps, randomizer, target) = match &self.params {
            Some(p) => (p.button, p.hold_ms, p.cps, p.randomizer, p.target.clone()),
            None => return None,
        };
        match self.phase {
            Phase::WaitPress { at } if now >= at => {
                if let Some(target) = target {
                    match self.platform.foreground() {
                        Ok(Some(foreground)) if foreground.id == target => {}
                        Ok(_) => return Some(self.fail(StopReason::FocusLost)),
                        Err(_) => return Some(self.fail(StopReason::PlatformError)),
                    }
                }
                if self.platform.mouse_down(button).is_err() {
                    return Some(self.fail(StopReason::PlatformError));
                }
                self.pressed = Some(button);
                let hold = hold_duration(hold_ms, cps, randomizer, &mut self.rng);
                self.phase = Phase::WaitRelease { at: now + hold };
                None
            }
            Phase::WaitRelease { at } if now >= at => {
                self.pressed = None;
                if self.platform.mouse_up(button).is_err() {
                    return Some(self.fail(StopReason::PlatformError));
                }
                // Verpasste Rasterpunkte werden ausgelassen, es gibt kein Nachholen.
                let elapsed = now.saturating_sub(self.t0).as_secs_f64();
                let mut k = (self.k + 1).max((elapsed * cps).floor() as u64);
                let mut next = self.t0 + press_offset(k, cps, randomizer, &mut self.rng);
                while next < now {
                    k += 1;
                    next = self.t0 + press_offset(k, cps, randomizer, &mut self.rng);
                }
                self.k = k;
                self.phase = Phase::WaitPress { at: next };
                None
            }
            _ => None,
        }
    }

    fn begin(&mut self, params: ClickParams, now: Duration) {
        self.t0 = now;
        self.k = 0;
        let first = now + press_offset(0, params.cps, params.randomizer, &mut self.rng);
        self.params = Some(params);
        self.phase = Phase::WaitPress { at: first };
    }

    fn release(&mut self) {
        if let Some(button) = self.pressed.take() {
            // Ein Fehler beim Freigeben lässt sich hier nicht beheben. Der Zustand wird trotzdem Idle.
            let _ = self.platform.mouse_up(button);
        }
    }

    fn fail(&mut self, reason: StopReason) -> EngineEvent {
        self.stop();
        EngineEvent::Stopped(reason)
    }
}

impl Drop for EngineCore {
    fn drop(&mut self) {
        self.stop();
    }
}
```

- [ ] **Step 3: Kern-Tests bestehen sehen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked core_tests`
Expected: PASS, 20 Tests. Die Imports `mpsc`, `Receiver`, `RecvTimeoutError`, `Sender`, `JoinHandle` und `Clock` sind noch unbenutzt, der Compiler warnt davor. Das löst Step 5.

Schlägt `first_click_comes_immediately_and_release_after_hold` oder `late_wakeup_skips_missed_grid_points` wegen einer Abweichung von einer Nanosekunde fehl (Rundung in `Duration::from_secs_f64`), den Vergleich im Test auf eine Toleranz von einer Mikrosekunde umstellen und das als Ruling vermerken. Die Logik nicht ändern.

- [ ] **Step 4: Failing Tests für den Worker-Thread schreiben**

Am Ende von `engine.rs` anfügen:

```rust
#[cfg(test)]
mod thread_tests {
    use super::*;
    use crate::platform::mock::MockPlatform;
    use crate::platform::{ClickButton, SystemClock};
    use std::sync::{Arc, Mutex};

    fn fast() -> ClickParams {
        ClickParams {
            cps: 22.0,
            button: ClickButton::Left,
            hold_ms: 5,
            randomizer: None,
            target: None,
        }
    }

    fn spawn(p: &Arc<MockPlatform>) -> (EngineHandle, Arc<Mutex<Vec<EngineEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let handle = EngineHandle::spawn(
            p.clone(),
            Arc::new(SystemClock::new()),
            Box::new(move |event| sink.lock().unwrap().push(event)),
        )
        .unwrap();
        (handle, events)
    }

    #[test]
    fn worker_clicks_and_stops() {
        let p = MockPlatform::new();
        let (handle, events) = spawn(&p);
        assert!(handle.send(Command::Start(fast())));
        std::thread::sleep(Duration::from_millis(400));
        assert!(handle.send(Command::Stop));
        std::thread::sleep(Duration::from_millis(100));
        let downs = p.downs();
        // 400 ms bei 22 CPS sind rechnerisch 9 Klicks. Die Grenzen sind weit, weil der
        // Windows-Runner Wartezeiten auf rund 16 ms rundet.
        assert!((3..=10).contains(&downs), "downs {downs}");
        assert_eq!(p.ups(), downs);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(p.downs(), downs, "klickt nach Stop weiter");
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn drop_stops_the_thread_and_releases() {
        let p = MockPlatform::new();
        let (handle, _events) = spawn(&p);
        handle.send(Command::Start(fast()));
        std::thread::sleep(Duration::from_millis(120));
        drop(handle);
        let downs = p.downs();
        assert!(downs >= 1);
        assert_eq!(p.ups(), downs);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(p.downs(), downs);
    }

    #[test]
    fn worker_reports_self_stop() {
        let p = MockPlatform::new();
        p.set_fail_down(true);
        let (handle, events) = spawn(&p);
        handle.send(Command::Start(fast()));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            *events.lock().unwrap(),
            vec![EngineEvent::Stopped(StopReason::PlatformError)]
        );
        drop(handle);
    }
}
```

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked thread_tests`
Expected: FAIL beim Kompilieren, `cannot find ... EngineHandle`.

- [ ] **Step 5: Worker-Thread implementieren**

Nach `impl Drop for EngineCore` einfügen:

```rust
/// Der eine Worker-Thread der App. Er wartet abbrechbar auf den nächsten
/// Zeitpunkt oder die nächste Nachricht, ohne Busy-Wait.
pub struct EngineHandle {
    tx: Sender<Command>,
    join: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn spawn(
        platform: Arc<dyn Platform>,
        clock: Arc<dyn Clock>,
        on_event: Box<dyn Fn(EngineEvent) + Send>,
    ) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let seed = clock.now().as_nanos() as u64 ^ 0x9E37_79B9_7F4A_7C15;
        let core = EngineCore::new(platform, seed);
        let join = std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || run(core, clock, rx, on_event))?;
        Ok(Self {
            tx,
            join: Some(join),
        })
    }

    /// Liefert `false`, wenn der Worker nicht mehr läuft.
    pub fn send(&self, command: Command) -> bool {
        self.tx.send(command).is_ok()
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run(
    mut core: EngineCore,
    clock: Arc<dyn Clock>,
    rx: Receiver<Command>,
    on_event: Box<dyn Fn(EngineEvent) + Send>,
) {
    loop {
        let message = match core.next_deadline() {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(deadline) => rx.recv_timeout(deadline.saturating_sub(clock.now())),
        };
        let now = clock.now();
        match message {
            Ok(Command::Start(params)) => core.start(params, now),
            Ok(Command::Update(params)) => core.update(params, now),
            Ok(Command::Stop) => core.stop(),
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                core.stop();
                return;
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(event) = core.tick(now) {
                    on_event(event);
                }
            }
        }
    }
}
```

- [ ] **Step 6: Alle Engine-Tests bestehen sehen und committen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked engine::`
Expected: PASS, 30 Tests (7 Raster, 20 Kern, 3 Thread).

Run: `for i in 1 2 3 4 5; do cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked thread_tests 2>&1 | grep "test result"; done`
Expected: fünfmal `test result: ok. 3 passed`. Die Thread-Tests hängen an echter Zeit, deshalb der Mehrfachlauf.

Run: `pnpm check:rust`
Expected: ohne Befund, alle Tests grün.

```bash
git add apps/desktop/src-tauri/src/engine.rs
git commit -m "feat(core): add engine core and worker thread

Synchronous step machine driven by deadlines plus a thin thread shell
using recv_timeout. Releases a synthetically pressed button on stop,
update, error, shutdown and drop. Missed grid points are skipped.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

**Test command for this task:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked engine::`

---

### Task 6: Zustandsautomat

**Files:**
- Create: `apps/desktop/src-tauri/src/state.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs` (Zeile `pub mod state;` ergänzen)

**Interfaces:**
- Consumes: `config::{Config, ConfigPatch, Hotkey, Limits, LIMITS, Mode, hotkey_allowed}`, `engine::{ClickParams, StopReason}`, `error::ErrorCode`, `platform::{InputEvent, Permissions, Target, Trigger}`.
- Produces:
  - `state::Phase` mit `Idle`, `Capturing`, `Running`, `Blocked`
  - `state::BlockReason` mit `Permission`, `Hook`
  - `state::CaptureResult` mit `Captured(Hotkey)`, `Cancelled`, `Rejected(ErrorCode)`
  - `state::Keymap { esc: Trigger, label: fn(Trigger) -> String }`
  - `state::Input` mit `Start`, `Stop`, `StartCapture`, `CancelCapture`, `SelectTarget`, `CancelSelect`, `Physical(InputEvent)`, `Foreground { target: Target, is_self: bool }`, `EngineStopped(StopReason)`, `Permissions(Permissions)`, `HookLost`, `HookRestored`
  - `state::Effect` mit `EngineStart(ClickParams)`, `EngineUpdate(ClickParams)`, `EngineStop`, `SaveConfig`, `Capture(CaptureResult)`, `Error(ErrorCode)`
  - `state::Machine` mit `new(config: Config, keymap: Keymap, permissions: Permissions, settings_error: bool)`, `apply(&mut self, input: Input) -> Vec<Effect>`, `update_config(&mut self, patch: &ConfigPatch) -> Result<Vec<Effect>, ErrorCode>`, `phase() -> Phase`, `config() -> &Config`, `snapshot() -> Snapshot`
  - `state::Snapshot` (serialisierbar) mit `phase`, `config`, `limits`, `over_rule_limit`, `last_stop`, `block`, `permissions`, `target_name`, `selecting_target`, `settings_error`

Der Aufrufer (kommt im Plan für UI und IPC) führt die Effekte aus und sendet nach jedem `apply` den Zustand an die UI. Der Automat selbst ruft kein OS auf.

- [ ] **Step 1: Failing Tests schreiben**

In `apps/desktop/src-tauri/src/lib.rs` nach `pub mod platform;` die Zeile `pub mod state;` einfügen.

`apps/desktop/src-tauri/src/state.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigPatch, Hotkey, Mode};
    use crate::platform::mock::target;
    use crate::platform::{ClickButton, InputEvent, MouseButton, Permissions, Trigger};

    const ESC: Trigger = Trigger::Key(27);
    const F: Trigger = Trigger::Key(70);
    const G: Trigger = Trigger::Key(71);
    const LEFT: Trigger = Trigger::Mouse(MouseButton::Left);
    const X1: Trigger = Trigger::Mouse(MouseButton::X1);

    fn label(trigger: Trigger) -> String {
        format!("{trigger:?}")
    }

    fn keymap() -> Keymap {
        Keymap { esc: ESC, label }
    }

    fn machine(mode: Mode, hotkey: Option<Trigger>) -> Machine {
        let config = Config {
            mode,
            hotkey: hotkey.map(|trigger| Hotkey { trigger, label: label(trigger) }),
            ..Config::default()
        };
        Machine::new(config, keymap(), Permissions::GRANTED, false)
    }

    fn down(m: &mut Machine, t: Trigger) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Down(t)))
    }

    fn up(m: &mut Machine, t: Trigger) -> Vec<Effect> {
        m.apply(Input::Physical(InputEvent::Up(t)))
    }

    fn is_start(effects: &[Effect]) -> bool {
        matches!(effects, [Effect::EngineStart(_)])
    }

    #[test]
    fn starts_idle_and_builds_params_from_config() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.phase(), Phase::Idle);
        let effects = m.apply(Input::Start);
        assert_eq!(
            effects,
            vec![Effect::EngineStart(ClickParams {
                cps: 14.0,
                button: ClickButton::Left,
                hold_ms: 25,
                randomizer: None,
                target: None,
            })]
        );
        assert_eq!(m.phase(), Phase::Running);
    }

    #[test]
    fn start_and_stop_are_idempotent() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.apply(Input::Stop), vec![]);
        assert!(is_start(&m.apply(Input::Start)));
        assert_eq!(m.apply(Input::Start), vec![]);
        assert_eq!(m.apply(Input::Stop), vec![Effect::EngineStop]);
        assert_eq!(m.apply(Input::Stop), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::User));
    }

    #[test]
    fn hold_runs_only_while_hotkey_is_down() {
        let mut m = machine(Mode::Hold, Some(F));
        assert!(is_start(&down(&mut m, F)));
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(up(&mut m, F), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::Hotkey));
    }

    #[test]
    fn key_repeat_is_ignored() {
        let mut hold = machine(Mode::Hold, Some(F));
        assert!(is_start(&down(&mut hold, F)));
        assert_eq!(down(&mut hold, F), vec![]);
        assert_eq!(down(&mut hold, F), vec![]);
        assert_eq!(hold.phase(), Phase::Running);

        let mut toggle = machine(Mode::Toggle, Some(F));
        assert!(is_start(&down(&mut toggle, F)));
        assert_eq!(down(&mut toggle, F), vec![]);
        assert_eq!(toggle.phase(), Phase::Running);
    }

    #[test]
    fn toggle_switches_on_press_and_ignores_release() {
        let mut m = machine(Mode::Toggle, Some(X1));
        assert!(is_start(&down(&mut m, X1)));
        assert_eq!(up(&mut m, X1), vec![]);
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(down(&mut m, X1), vec![Effect::EngineStop]);
        assert_eq!(up(&mut m, X1), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut m = machine(Mode::Hold, Some(F));
        assert_eq!(down(&mut m, G), vec![]);
        assert_eq!(up(&mut m, G), vec![]);
        assert_eq!(down(&mut m, LEFT), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn capture_sets_hotkey_and_does_not_start() {
        let mut m = machine(Mode::Hold, None);
        assert_eq!(m.apply(Input::StartCapture), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        let expected = Hotkey { trigger: X1, label: label(X1) };
        assert_eq!(
            down(&mut m, X1),
            vec![
                Effect::SaveConfig,
                Effect::Capture(CaptureResult::Captured(expected.clone()))
            ]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.config().hotkey, Some(expected));
        // Das Loslassen der aufgenommenen Taste startet oder stoppt nichts.
        assert_eq!(up(&mut m, X1), vec![]);
        assert!(is_start(&down(&mut m, X1)));
    }

    #[test]
    fn capture_never_clicks_and_ignores_old_hotkey() {
        let mut m = machine(Mode::Hold, Some(F));
        m.apply(Input::StartCapture);
        assert_eq!(m.apply(Input::Start), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        let effects = down(&mut m, F);
        assert!(!effects.iter().any(|e| matches!(e, Effect::EngineStart(_))));
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn capture_is_cancelled_by_esc_and_by_command() {
        let mut m = machine(Mode::Hold, Some(F));
        m.apply(Input::StartCapture);
        assert_eq!(down(&mut m, ESC), vec![Effect::Capture(CaptureResult::Cancelled)]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.config().hotkey.as_ref().map(|h| h.trigger), Some(F));

        m.apply(Input::StartCapture);
        assert_eq!(
            m.apply(Input::CancelCapture),
            vec![Effect::Capture(CaptureResult::Cancelled)]
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.apply(Input::CancelCapture), vec![]);
    }

    #[test]
    fn capture_ignores_keys_already_held() {
        let mut m = machine(Mode::Hold, None);
        // Enter löst den Aufnahme-Button aus und ist beim Start der Aufnahme noch gedrückt.
        let enter = Trigger::Key(13);
        down(&mut m, enter);
        m.apply(Input::StartCapture);
        assert_eq!(down(&mut m, enter), vec![]);
        assert_eq!(m.phase(), Phase::Capturing);
        up(&mut m, enter);
        assert!(matches!(
            down(&mut m, G).as_slice(),
            [Effect::SaveConfig, Effect::Capture(CaptureResult::Captured(_))]
        ));
    }

    #[test]
    fn left_mouse_is_rejected_as_toggle_hotkey() {
        let mut toggle = machine(Mode::Toggle, Some(F));
        toggle.apply(Input::StartCapture);
        assert_eq!(
            down(&mut toggle, LEFT),
            vec![Effect::Capture(CaptureResult::Rejected(ErrorCode::HotkeyNotAllowed))]
        );
        assert_eq!(toggle.phase(), Phase::Idle);
        assert_eq!(toggle.config().hotkey.as_ref().map(|h| h.trigger), Some(F));

        let mut hold = machine(Mode::Hold, None);
        hold.apply(Input::StartCapture);
        assert!(matches!(
            down(&mut hold, LEFT).as_slice(),
            [Effect::SaveConfig, Effect::Capture(CaptureResult::Captured(_))]
        ));
    }

    #[test]
    fn capture_while_running_stops_first() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        up(&mut m, F);
        assert_eq!(m.apply(Input::StartCapture), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Capturing);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::User));
    }

    #[test]
    fn engine_stop_event_returns_to_idle_without_restart() {
        let mut m = machine(Mode::Hold, Some(F));
        down(&mut m, F);
        assert_eq!(m.apply(Input::EngineStopped(StopReason::FocusLost)), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::FocusLost));
        // Die Taste ist noch gedrückt: kein automatischer Neustart, auch nicht durch Key-Repeat.
        assert_eq!(down(&mut m, F), vec![]);
        assert_eq!(up(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert!(is_start(&down(&mut m, F)));
    }

    #[test]
    fn focus_check_needs_a_target() {
        let mut m = machine(Mode::Hold, Some(F));
        m.update_config(&ConfigPatch { focus_check_enabled: Some(true), ..Default::default() })
            .unwrap();
        assert_eq!(m.apply(Input::Start), vec![Effect::Error(ErrorCode::NoTarget)]);
        assert_eq!(down(&mut m, F), vec![Effect::Error(ErrorCode::NoTarget)]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn target_selection_takes_next_foreign_window() {
        let mut m = machine(Mode::Hold, None);
        m.update_config(&ConfigPatch { focus_check_enabled: Some(true), ..Default::default() })
            .unwrap();
        m.apply(Input::SelectTarget);
        assert!(m.snapshot().selecting_target);
        m.apply(Input::Foreground { target: target(1, "fabi.ac Clicker"), is_self: true });
        assert!(m.snapshot().selecting_target);
        m.apply(Input::Foreground { target: target(7, "Minecraft"), is_self: false });
        let snap = m.snapshot();
        assert!(!snap.selecting_target);
        assert_eq!(snap.target_name.as_deref(), Some("Minecraft"));
        // Spätere Fensterwechsel ändern das Ziel nicht mehr.
        m.apply(Input::Foreground { target: target(8, "Browser"), is_self: false });
        assert_eq!(m.snapshot().target_name.as_deref(), Some("Minecraft"));

        let effects = m.apply(Input::Start);
        match effects.as_slice() {
            [Effect::EngineStart(params)] => assert_eq!(params.target, Some(target(7, "x").id)),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn target_selection_can_be_cancelled() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::SelectTarget);
        assert_eq!(down(&mut m, ESC), vec![]);
        assert!(!m.snapshot().selecting_target);

        m.apply(Input::SelectTarget);
        m.apply(Input::SelectTarget);
        assert!(!m.snapshot().selecting_target);

        m.apply(Input::SelectTarget);
        m.apply(Input::CancelSelect);
        assert!(!m.snapshot().selecting_target);
        m.apply(Input::Foreground { target: target(7, "Minecraft"), is_self: false });
        assert_eq!(m.snapshot().target_name, None);
    }

    #[test]
    fn focus_check_off_sends_no_target() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::SelectTarget);
        m.apply(Input::Foreground { target: target(7, "Minecraft"), is_self: false });
        match m.apply(Input::Start).as_slice() {
            [Effect::EngineStart(params)] => assert_eq!(params.target, None),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn missing_permission_blocks_and_recovers_without_start() {
        let denied = Permissions { accessibility: false, input_monitoring: true };
        let mut m = Machine::new(Config::default(), keymap(), denied, false);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Permission));
        assert_eq!(m.apply(Input::Start), vec![Effect::Error(ErrorCode::PermissionMissing)]);
        assert_eq!(m.apply(Input::StartCapture), vec![Effect::Error(ErrorCode::PermissionMissing)]);
        assert_eq!(m.apply(Input::Permissions(Permissions::GRANTED)), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.snapshot().block, None);
    }

    #[test]
    fn permission_loss_while_running_stops_and_blocks() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        let denied = Permissions { accessibility: true, input_monitoring: false };
        assert_eq!(m.apply(Input::Permissions(denied)), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().last_stop, Some(StopReason::PermissionLost));
        up(&mut m, F);
        assert_eq!(down(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Blocked);
    }

    #[test]
    fn hook_loss_blocks_until_restored() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        assert_eq!(m.apply(Input::HookLost), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.snapshot().block, Some(BlockReason::Hook));
        assert_eq!(m.snapshot().last_stop, Some(StopReason::HookFailed));
        // Erteilte Berechtigungen allein heben einen Hook-Ausfall nicht auf.
        m.apply(Input::Permissions(Permissions::GRANTED));
        assert_eq!(m.phase(), Phase::Blocked);
        assert_eq!(m.apply(Input::HookRestored), vec![]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn blocking_cancels_capture() {
        let mut m = machine(Mode::Hold, None);
        m.apply(Input::StartCapture);
        assert_eq!(
            m.apply(Input::HookLost),
            vec![Effect::Capture(CaptureResult::Cancelled)]
        );
        assert_eq!(m.phase(), Phase::Blocked);
    }

    #[test]
    fn config_update_saves_and_updates_running_engine() {
        let mut m = machine(Mode::Toggle, Some(F));
        assert_eq!(
            m.update_config(&ConfigPatch { cps: Some(10.0), ..Default::default() }),
            Ok(vec![Effect::SaveConfig])
        );
        assert_eq!(m.update_config(&ConfigPatch { cps: Some(10.0), ..Default::default() }), Ok(vec![]));
        down(&mut m, F);
        let effects = m
            .update_config(&ConfigPatch { cps: Some(12.0), randomizer_enabled: Some(true), ..Default::default() })
            .unwrap();
        match effects.as_slice() {
            [Effect::SaveConfig, Effect::EngineUpdate(params)] => {
                assert_eq!(params.cps, 12.0);
                assert_eq!(params.randomizer, Some(0.10));
            }
            other => panic!("unexpected {other:?}"),
        }
        // Eine Änderung ohne Einfluss auf die Klicks startet das Raster nicht neu.
        assert_eq!(
            m.update_config(&ConfigPatch { language: Some(crate::config::Language::En), ..Default::default() }),
            Ok(vec![Effect::SaveConfig])
        );
    }

    #[test]
    fn invalid_config_update_changes_nothing() {
        let mut m = machine(Mode::Hold, Some(LEFT));
        let before = m.config().clone();
        assert_eq!(
            m.update_config(&ConfigPatch { cps: Some(99.0), ..Default::default() }),
            Err(ErrorCode::InvalidValue)
        );
        assert_eq!(
            m.update_config(&ConfigPatch { mode: Some(Mode::Toggle), ..Default::default() }),
            Err(ErrorCode::HotkeyNotAllowed)
        );
        assert_eq!(m.config(), &before);
    }

    #[test]
    fn enabling_focus_check_without_target_stops_a_running_engine() {
        let mut m = machine(Mode::Toggle, Some(F));
        down(&mut m, F);
        let effects = m
            .update_config(&ConfigPatch { focus_check_enabled: Some(true), ..Default::default() })
            .unwrap();
        assert_eq!(
            effects,
            vec![Effect::SaveConfig, Effect::EngineStop, Effect::Error(ErrorCode::NoTarget)]
        );
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn mode_change_while_hotkey_held() {
        let mut m = machine(Mode::Hold, Some(F));
        down(&mut m, F);
        m.update_config(&ConfigPatch { mode: Some(Mode::Toggle), ..Default::default() })
            .unwrap();
        // Im Toggle-Modus stoppt das Loslassen nicht mehr, erst der nächste Druck.
        assert_eq!(up(&mut m, F), vec![]);
        assert_eq!(m.phase(), Phase::Running);
        assert_eq!(down(&mut m, F), vec![Effect::EngineStop]);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn snapshot_reports_rule_limit_and_serializes() {
        let mut m = Machine::new(Config::default(), keymap(), Permissions::GRANTED, true);
        assert!(!m.snapshot().over_rule_limit);
        assert!(m.snapshot().settings_error);
        m.update_config(&ConfigPatch { cps: Some(14.1), ..Default::default() }).unwrap();
        let snap = m.snapshot();
        assert!(snap.over_rule_limit);
        assert_eq!(snap.limits.cps_max, 22.0);
        let json = serde_json::to_value(&snap).unwrap();
        assert_eq!(json["phase"], "Idle");
        assert_eq!(json["config"]["cps"], 14.1);
        assert_eq!(json["limits"]["rule_cps_limit"], 14.0);
        assert_eq!(json["permissions"]["accessibility"], true);
    }
}
```

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked state::`
Expected: FAIL beim Kompilieren, `cannot find ... Machine`.

- [ ] **Step 2: Automat implementieren**

Über dem Testmodul in `state.rs` einfügen:

```rust
use crate::config::{hotkey_allowed, Config, ConfigPatch, Hotkey, Limits, Mode, LIMITS};
use crate::engine::{ClickParams, StopReason};
use crate::error::ErrorCode;
use crate::platform::{InputEvent, Permissions, Target, Trigger};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Phase {
    Idle,
    Capturing,
    Running,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BlockReason {
    Permission,
    Hook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum CaptureResult {
    Captured(Hotkey),
    Cancelled,
    Rejected(ErrorCode),
}

/// Plattformabhängige Angaben, die der Automat braucht: der Code von Esc und
/// die Anzeigenamen der Tasten.
#[derive(Clone, Copy)]
pub struct Keymap {
    pub esc: Trigger,
    pub label: fn(Trigger) -> String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Start,
    Stop,
    StartCapture,
    CancelCapture,
    SelectTarget,
    CancelSelect,
    Physical(InputEvent),
    Foreground { target: Target, is_self: bool },
    EngineStopped(StopReason),
    Permissions(Permissions),
    HookLost,
    HookRestored,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    EngineStart(ClickParams),
    EngineUpdate(ClickParams),
    EngineStop,
    SaveConfig,
    Capture(CaptureResult),
    Error(ErrorCode),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub phase: Phase,
    pub config: Config,
    pub limits: Limits,
    pub over_rule_limit: bool,
    pub last_stop: Option<StopReason>,
    pub block: Option<BlockReason>,
    pub permissions: Permissions,
    pub target_name: Option<String>,
    pub selecting_target: bool,
    pub settings_error: bool,
}

/// Zustandsautomat der App. Reine Logik: Eingaben rein, Effekte raus.
pub struct Machine {
    phase: Phase,
    config: Config,
    keymap: Keymap,
    /// Physisch gedrückte Tasten. Grundlage für Key-Repeat und Aufnahme.
    held: Vec<Trigger>,
    permissions: Permissions,
    block: Option<BlockReason>,
    target: Option<Target>,
    selecting: bool,
    last_stop: Option<StopReason>,
    settings_error: bool,
}

impl Machine {
    pub fn new(
        config: Config,
        keymap: Keymap,
        permissions: Permissions,
        settings_error: bool,
    ) -> Self {
        let blocked = !permissions.all();
        Self {
            phase: if blocked { Phase::Blocked } else { Phase::Idle },
            config,
            keymap,
            held: Vec::new(),
            permissions,
            block: blocked.then_some(BlockReason::Permission),
            target: None,
            selecting: false,
            last_stop: None,
            settings_error,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            phase: self.phase,
            config: self.config.clone(),
            limits: LIMITS,
            over_rule_limit: self.config.over_rule_limit(),
            last_stop: self.last_stop,
            block: self.block,
            permissions: self.permissions,
            target_name: self.target.as_ref().map(|t| t.name.clone()),
            selecting_target: self.selecting,
            settings_error: self.settings_error,
        }
    }

    pub fn apply(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Start => self.start(),
            Input::Stop => self.stop(StopReason::User),
            Input::StartCapture => self.start_capture(),
            Input::CancelCapture => {
                if self.phase == Phase::Capturing {
                    self.phase = Phase::Idle;
                    vec![Effect::Capture(CaptureResult::Cancelled)]
                } else {
                    vec![]
                }
            }
            Input::SelectTarget => {
                if self.phase == Phase::Idle {
                    self.selecting = !self.selecting;
                }
                vec![]
            }
            Input::CancelSelect => {
                self.selecting = false;
                vec![]
            }
            Input::Physical(InputEvent::Down(trigger)) => self.key_down(trigger),
            Input::Physical(InputEvent::Up(trigger)) => self.key_up(trigger),
            Input::Foreground { target, is_self } => {
                if self.selecting && !is_self {
                    self.target = Some(target);
                    self.selecting = false;
                }
                vec![]
            }
            Input::EngineStopped(reason) => {
                if self.phase == Phase::Running {
                    self.phase = Phase::Idle;
                    self.last_stop = Some(reason);
                }
                vec![]
            }
            Input::Permissions(permissions) => {
                self.permissions = permissions;
                if !permissions.all() {
                    self.block(BlockReason::Permission, StopReason::PermissionLost)
                } else {
                    if self.phase == Phase::Blocked && self.block == Some(BlockReason::Permission) {
                        self.phase = Phase::Idle;
                        self.block = None;
                    }
                    vec![]
                }
            }
            Input::HookLost => self.block(BlockReason::Hook, StopReason::HookFailed),
            Input::HookRestored => {
                if self.phase == Phase::Blocked && self.block == Some(BlockReason::Hook) {
                    if self.permissions.all() {
                        self.phase = Phase::Idle;
                        self.block = None;
                    } else {
                        self.block = Some(BlockReason::Permission);
                    }
                }
                vec![]
            }
        }
    }

    /// Prüft und übernimmt ein Teil-Update. Bei einem Fehler bleibt alles unverändert.
    pub fn update_config(&mut self, patch: &ConfigPatch) -> Result<Vec<Effect>, ErrorCode> {
        let next = self.config.with_patch(patch)?;
        if next == self.config {
            return Ok(vec![]);
        }
        let params_before = self.params();
        self.config = next;
        let mut effects = vec![Effect::SaveConfig];
        if self.phase == Phase::Running {
            if self.config.focus_check_enabled && self.target.is_none() {
                effects.extend(self.stop(StopReason::User));
                effects.push(Effect::Error(ErrorCode::NoTarget));
            } else {
                let params = self.params();
                if params != params_before {
                    effects.push(Effect::EngineUpdate(params));
                }
            }
        }
        Ok(effects)
    }

    fn params(&self) -> ClickParams {
        ClickParams {
            cps: self.config.cps,
            button: self.config.click_button,
            hold_ms: self.config.hold_ms,
            randomizer: self
                .config
                .randomizer_enabled
                .then_some(self.config.randomizer_strength),
            target: if self.config.focus_check_enabled {
                self.target.as_ref().map(|t| t.id.clone())
            } else {
                None
            },
        }
    }

    fn start(&mut self) -> Vec<Effect> {
        match self.phase {
            Phase::Running | Phase::Capturing => vec![],
            Phase::Blocked => vec![Effect::Error(ErrorCode::PermissionMissing)],
            Phase::Idle => {
                if self.config.focus_check_enabled && self.target.is_none() {
                    return vec![Effect::Error(ErrorCode::NoTarget)];
                }
                self.phase = Phase::Running;
                self.last_stop = None;
                self.selecting = false;
                vec![Effect::EngineStart(self.params())]
            }
        }
    }

    fn stop(&mut self, reason: StopReason) -> Vec<Effect> {
        if self.phase != Phase::Running {
            return vec![];
        }
        self.phase = Phase::Idle;
        self.last_stop = Some(reason);
        vec![Effect::EngineStop]
    }

    fn start_capture(&mut self) -> Vec<Effect> {
        match self.phase {
            Phase::Capturing => vec![],
            Phase::Blocked => vec![Effect::Error(ErrorCode::PermissionMissing)],
            Phase::Idle | Phase::Running => {
                let effects = self.stop(StopReason::User);
                self.phase = Phase::Capturing;
                self.selecting = false;
                effects
            }
        }
    }

    fn block(&mut self, reason: BlockReason, stop: StopReason) -> Vec<Effect> {
        let effects = match self.phase {
            Phase::Running => {
                self.last_stop = Some(stop);
                vec![Effect::EngineStop]
            }
            Phase::Capturing => vec![Effect::Capture(CaptureResult::Cancelled)],
            Phase::Idle | Phase::Blocked => vec![],
        };
        // Ein Hook-Ausfall wird nicht von einer fehlenden Berechtigung überschrieben und umgekehrt
        // gilt: Die zuerst gemeldete Ursache bleibt, bis sie behoben ist.
        if self.phase != Phase::Blocked || self.block.is_none() {
            self.block = Some(reason);
        }
        self.phase = Phase::Blocked;
        self.selecting = false;
        effects
    }

    fn is_hotkey(&self, trigger: Trigger) -> bool {
        self.config.hotkey.as_ref().map(|h| h.trigger) == Some(trigger)
    }

    fn key_down(&mut self, trigger: Trigger) -> Vec<Effect> {
        if self.held.contains(&trigger) {
            // Key-Repeat oder eine Taste, die schon vor diesem Zustand gedrückt war.
            return vec![];
        }
        self.held.push(trigger);
        if self.selecting && trigger == self.keymap.esc {
            self.selecting = false;
            return vec![];
        }
        match self.phase {
            Phase::Blocked => vec![],
            Phase::Capturing => {
                self.phase = Phase::Idle;
                if trigger == self.keymap.esc {
                    return vec![Effect::Capture(CaptureResult::Cancelled)];
                }
                if !hotkey_allowed(self.config.mode, trigger) {
                    return vec![Effect::Capture(CaptureResult::Rejected(
                        ErrorCode::HotkeyNotAllowed,
                    ))];
                }
                let hotkey = Hotkey {
                    trigger,
                    label: (self.keymap.label)(trigger),
                };
                self.config.hotkey = Some(hotkey.clone());
                vec![
                    Effect::SaveConfig,
                    Effect::Capture(CaptureResult::Captured(hotkey)),
                ]
            }
            Phase::Idle | Phase::Running => {
                if !self.is_hotkey(trigger) {
                    return vec![];
                }
                match (self.config.mode, self.phase) {
                    (Mode::Toggle, Phase::Running) => self.stop(StopReason::Hotkey),
                    (_, Phase::Running) => vec![],
                    _ => self.start(),
                }
            }
        }
    }

    fn key_up(&mut self, trigger: Trigger) -> Vec<Effect> {
        self.held.retain(|held| *held != trigger);
        if self.phase == Phase::Running && self.config.mode == Mode::Hold && self.is_hotkey(trigger)
        {
            return self.stop(StopReason::Hotkey);
        }
        vec![]
    }
}
```

- [ ] **Step 3: Tests bestehen sehen**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked state::`
Expected: PASS, 26 Tests.

Prüfpunkte, falls ein Test fehlschlägt (Ursache suchen, nicht den Test anpassen):
- `engine_stop_event_returns_to_idle_without_restart`: `held` enthält die Taste noch, deshalb liefert der zweite `Down` nichts.
- `hook_loss_blocks_until_restored`: `Input::Permissions(GRANTED)` darf einen Block mit `BlockReason::Hook` nicht aufheben.
- `capture_never_clicks_and_ignores_old_hotkey`: In `Capturing` wird der alte Hotkey als neuer Hotkey aufgenommen, es entsteht kein `EngineStart`.

- [ ] **Step 4: Gesamtprüfung**

Run: `pnpm check`
Expected: Typecheck, Lint und Tests der Frontends grün, beide Builds fertig, `cargo fmt` ohne Ausgabe, Clippy ohne Warnung, `cargo test` mit 72 bestandenen Tests (13 Konfiguration, 3 Mock, 30 Engine, 26 Automat).

Run: `grep -rn "unwrap()\|expect(" apps/desktop/src-tauri/src --include=*.rs | grep -v "mod tests\|_tests" | awk -F: '{print $1}' | sort | uniq -c`
Danach für jede gemeldete Datei prüfen, dass alle Treffer unterhalb der ersten Zeile `#[cfg(test)]` liegen oder in `platform/mock.rs` stehen. Expected: kein `unwrap()` und kein `expect(` in produktivem Code.

- [ ] **Step 5: README-Stand und Commit**

In `README.md` bleibt der Abschnitt „Stand“ unverändert gültig (Gerüst und Kern fertig, die App klickt noch nicht). Den Wortlaut gegen den tatsächlichen Stand prüfen und nur bei Abweichung ändern.

```bash
git add apps/desktop/src-tauri/src/state.rs apps/desktop/src-tauri/src/lib.rs
git commit -m "feat(core): add state machine

Idle, Capturing, Running, Blocked as pure logic: inputs in, effects
out. Covers hold and toggle hotkeys, key repeat, capture, target
selection, permission and hook loss, config updates.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

**Test command for this task:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked state::`

---

## Abdeckung der Spec durch diesen Plan

| Spec | Task |
|---|---|
| Abschnitt 3, Aufbau des Repos | 1 |
| Abschnitt 4, Konfiguration und Speicherung | 2 |
| Abschnitt 5.1, Worker | 5 |
| Abschnitt 5.2, Zeitraster, Tastendauer, Verspätung, Zufall | 4, 5 |
| Abschnitt 5.3, Freigabe der Taste | 5 |
| Abschnitt 6, Zustandsautomat | 6 |
| Abschnitt 7, Hotkey-Logik, Key-Repeat, Aufnahme, Sperre der linken Maustaste | 6 (Logik), native Hooks im nächsten Plan |
| Abschnitt 8, Fokus-Check | 5 (Prüfung vor jedem Klick), 6 (Zielauswahl). Die Frist von 30 Sekunden löst der Aufrufer über `Input::CancelSelect` aus, sie kommt im Plan für UI und IPC |
| Abschnitt 9, Traits | 2, 3 |
| Abschnitt 13, `ci.yml` | 1 |
| Abschnitte 9.1, 9.2, 10, 11, 12, `release.yml` | Folgepläne |

Nicht in diesem Plan und damit nach seinem Abschluss weiter offen: native Klicks und Hooks (Windows, macOS), Berechtigungs-Ablauf, IPC-Kommandos, die eigentliche Bedienoberfläche mit Schriften und Wortmarke, das Widget mit Release-Abruf und CPS-Tester, `release.yml`, der Test auf Windows 11.
