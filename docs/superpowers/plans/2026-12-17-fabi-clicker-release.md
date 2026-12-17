# fabi.ac Clicker, Teil 5: Release-Workflow, Paketierung und Doku (Etappe 6) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ein Tag `vX.Y.Z` erzeugt ein GitHub Release mit der portablen Windows-Datei und Prüfsummen, und jeder CI-Lauf liefert einen Windows-Testbuild für die Handproben.

**Architecture:** Die prüfbare Logik (Tag gegen App-Version, Architektur der Windows-Datei) liegt als Node-Skripte ohne Abhängigkeiten unter `tools/release/` und ist mit dem eingebauten Test-Runner von Node getestet. `release.yml` ruft diese Skripte auf und besteht sonst aus getrennten Jobs: prüfen, Windows bauen, macOS bauen (abschaltbar), veröffentlichen, Widget auf Pages. Rechte stehen je Job.

**Tech Stack:** GitHub Actions, Node 22 (`node --test`), pnpm 10, Rust stable, Tauri 2, `gh` auf dem Runner. Keine neuen Abhängigkeiten.

**Spec:** `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md` (dazu `CLAUDE.md`), hier Abschnitt 13.

Dieser Plan deckt Etappe 6 aus Abschnitt 16 der Spec ab. Alles wurde vorab in einem Wegwerf-Worktree gebaut: `pnpm check:ts` grün (9 Tests der Skripte, 57 im Widget, 53 in der Desktop-Oberfläche), beide Workflow-Dateien als YAML lesbar. Kein Workflow ist je gelaufen, weil es das GitHub-Repo noch nicht gibt. Die Workflows gelten bis zum ersten Lauf als ungeprüft, das betrifft besonders die Signierschritte, den macOS-Job und Pages.

## Global Constraints

- Arbeitsverzeichnis ist das Repo-Wurzelverzeichnis. Arbeit auf dem Branch `feat/release`, abgezweigt von `main`.
- Kein Push, kein Anlegen eines GitHub-Repos, kein Tag, kein Aktivieren von GitHub Pages. Dafür braucht es jeweils eine eigene Freigabe des Maintainers. Dieser Plan legt nur Dateien an.
- Asset-Namen exakt: `fabi-clicker-windows-x64.exe`, `fabi-clicker-macos-universal.dmg`, `SHA256SUMS.txt`.
- Rechte: `contents: read` als Standard, `contents: write` nur im Job `publish`, `pages: write` und `id-token: write` nur im Job `pages`.
- Jede Action ist auf einen Commit-Hash festgelegt, die Version steht als Kommentar dahinter. Die Hashes in diesem Plan wurden am 17.12.2026 mit `git ls-remote` gegen die Tags ermittelt.
- Werte aus `github.*` kommen nur über `env:` in Shell-Schritte, nie direkt in den Skripttext.
- Secrets erscheinen nicht in Logs und stehen nie in `if:`-Ausdrücken von Schritten (dafür `HAS_CERTIFICATE` im Job-`env`).
- Keine neuen Abhängigkeiten. Keine absoluten lokalen Pfade. Texte ohne Em-Dash (U+2014).
- Commits enden mit der Zeile `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

Festlegungen, die über die Spec hinausgehen:

- Der macOS-Build hängt an der Repo-Variable `BUILD_MACOS=true` und ist standardmäßig aus, weil der macOS-Adapter zurückgestellt ist. Die Spec verlangt „Publish erst nach beiden erfolgreichen Builds“. Hier gilt: Publish erst, wenn jeder gestartete Build grün ist.
- Pages hängt an der Repo-Variable `DEPLOY_PAGES=true`, damit das Aktivieren eine bewusste Handlung bleibt.
- Tags mit Zusatz (`v1.0.0-rc.1`) werden als Vorabversion veröffentlicht. Build-Metadaten (`+...`) sind nicht erlaubt.
- `ci.yml` legt den Windows-Build sieben Tage als Artefakt ab. Das ist der Weg zu den Handproben W1 bis W7 und H1 bis H11 ohne Rust unter Windows.
- Windows wird mit `signtool` und einem PFX aus Secrets signiert, falls vorhanden. Ungeprüft.

## Review Focus

1. Der Tag passt nicht zur Version in einer der drei Dateien. Erwartet: Der Lauf bricht vor jedem Build ab und nennt alle abweichenden Dateien. Test in Task 1.
2. Ein Tag wie `v1.2.3\nv9.9.9` oder mit Leerzeichen. Erwartet: abgelehnt. Test in Task 1.
3. Der Windows-Build liefert versehentlich eine Datei für eine andere Architektur. Erwartet: Abbruch vor dem Hochladen. Test der Erkennung in Task 1, Aufruf in Task 2.
4. Der macOS-Job ist abgeschaltet. Erwartet: Das Release erscheint trotzdem. Kein automatischer Test, erst der erste echte Lauf zeigt es.
5. Ein Build schlägt fehl. Erwartet: kein Release, auch kein halbes. Kein automatischer Test, folgt aus der `if`-Bedingung von `publish`.

---

### Task 1: Prüfskripte für Version und Architektur

**Files:**
- Create: `tools/release/version.mjs`, `version.test.mjs`, `check-version.mjs`, `pe-arch.mjs`, `pe-arch.test.mjs`
- Modify: `package.json`, `eslint.config.js`

**Interfaces:**
- Produces: `parseTag(tag): { version, prerelease } | null`, `cargoVersion(text): string | null`, `checkVersions(tag, { tauri, cargo, pkg }): { ok, version, prerelease, errors }`, `peMachine(buffer): "x64" | "x86" | "arm64" | null`. Kommandozeile: `node tools/release/check-version.mjs <tag>` (Exit 1 bei Abweichung, schreibt `version` und `prerelease` nach `$GITHUB_OUTPUT`) und `node tools/release/pe-arch.mjs <datei> <x64|x86|arm64>` (Exit 1 bei Abweichung). Root-Skript `pnpm test:tools`, Teil von `pnpm check:ts`.

- [ ] **Step 1: Branch anlegen, fehlschlagende Tests schreiben**

```bash
git switch -c feat/release
```

`tools/release/version.test.mjs`:

```js
import assert from "node:assert/strict";
import { test } from "node:test";
import { cargoVersion, checkVersions, parseTag } from "./version.mjs";

const files = (version) => ({
  tauri: JSON.stringify({ version }),
  pkg: JSON.stringify({ name: "@fabi-clicker/desktop", version }),
  cargo: `[package]\nname = "fabi-clicker"\nversion = "${version}"\n\n[dependencies]\nserde = { version = "1" }\n`,
});

test("parseTag nimmt v plus SemVer an", () => {
  assert.deepEqual(parseTag("v1.2.3"), { version: "1.2.3", prerelease: false });
  assert.deepEqual(parseTag("v0.1.0"), { version: "0.1.0", prerelease: false });
  assert.deepEqual(parseTag("v1.0.0-rc.1"), { version: "1.0.0-rc.1", prerelease: true });
});

test("parseTag weist alles andere ab", () => {
  for (const bad of ["1.2.3", "v1.2", "v1.2.3.4", "v01.2.3", "v1.2.3-", "v1.2.3+build", "vabc", "", "v1.2.3\nv9.9.9", "v1.2.3 "]) {
    assert.equal(parseTag(bad), null, bad);
  }
});

test("cargoVersion liest nur die Version des Pakets, nicht die einer Abhängigkeit", () => {
  assert.equal(cargoVersion(files("0.4.0").cargo), "0.4.0");
  assert.equal(cargoVersion('[dependencies]\nfoo = { version = "9.9.9" }\n\n[package]\nversion = "0.4.0"\n'), "0.4.0");
  assert.equal(cargoVersion('[dependencies]\nversion = "9.9.9"\n'), null);
});

test("checkVersions ist grün, wenn Tag und alle drei Dateien übereinstimmen", () => {
  assert.deepEqual(checkVersions("v0.4.0", files("0.4.0")), {
    ok: true,
    version: "0.4.0",
    prerelease: false,
    errors: [],
  });
});

test("checkVersions nennt jede Datei, die abweicht", () => {
  const mixed = { ...files("0.4.0"), cargo: files("0.3.9").cargo, pkg: files("0.5.0").pkg };
  const result = checkVersions("v0.4.0", mixed);
  assert.equal(result.ok, false);
  assert.equal(result.errors.length, 2);
  assert.match(result.errors.join("\n"), /Cargo\.toml.*0\.3\.9/);
  assert.match(result.errors.join("\n"), /package\.json.*0\.5\.0/);
});

test("checkVersions lehnt einen Tag ab, der kein SemVer ist", () => {
  const result = checkVersions("release-1", files("0.4.0"));
  assert.equal(result.ok, false);
  assert.match(result.errors[0], /release-1/);
});

test("checkVersions übersteht defekte Dateien ohne Ausnahme", () => {
  const result = checkVersions("v0.4.0", { tauri: "{", pkg: "[]", cargo: "" });
  assert.equal(result.ok, false);
  assert.equal(result.errors.length, 3);
});
```

`tools/release/pe-arch.test.mjs`:

```js
import assert from "node:assert/strict";
import { test } from "node:test";
import { peMachine } from "./pe-arch.mjs";

/** Kleinste Datei, die wie eine PE-Datei aussieht: DOS-Kopf, Zeiger bei 0x3c, Signatur, Maschinentyp. */
function fakePe(machine, offset = 0x80) {
  const buffer = Buffer.alloc(offset + 24);
  buffer.write("MZ", 0, "latin1");
  buffer.writeUInt32LE(offset, 0x3c);
  buffer.write("PE\0\0", offset, "latin1");
  buffer.writeUInt16LE(machine, offset + 4);
  return buffer;
}

test("erkennt x64, x86 und arm64", () => {
  assert.equal(peMachine(fakePe(0x8664)), "x64");
  assert.equal(peMachine(fakePe(0x014c)), "x86");
  assert.equal(peMachine(fakePe(0xaa64)), "arm64");
});

test("unbekannter Maschinentyp und kaputte Dateien ergeben null", () => {
  assert.equal(peMachine(fakePe(0x1234)), null);
  assert.equal(peMachine(Buffer.from("kein Programm")), null);
  assert.equal(peMachine(Buffer.alloc(0)), null);
  const badPointer = fakePe(0x8664);
  badPointer.writeUInt32LE(0xfffffff0, 0x3c);
  assert.equal(peMachine(badPointer), null);
  const noSignature = fakePe(0x8664);
  noSignature.write("XX", 0x80, "latin1");
  assert.equal(peMachine(noSignature), null);
});
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `node --test "tools/release/*.test.mjs"`
Expected: FAIL mit `ERR_MODULE_NOT_FOUND` für `version.mjs` und `pe-arch.mjs`.

- [ ] **Step 3: Umsetzen**

`tools/release/version.mjs`:

```js
// Prüft, ob ein Release-Tag zur Version der Desktop-App passt. Ohne Abhängigkeiten.

const TAG = /^v((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))(-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?$/;

/** `v1.2.3` oder `v1.2.3-rc.1`. Build-Metadaten (`+...`) sind nicht erlaubt. */
export function parseTag(tag) {
  const match = TAG.exec(tag);
  if (match === null) {
    return null;
  }
  return { version: match[1] + (match[2] ?? ""), prerelease: match[2] !== undefined };
}

/** Version aus dem Abschnitt `[package]` einer Cargo.toml. */
export function cargoVersion(text) {
  let inPackage = false;
  for (const line of text.split(/\r?\n/)) {
    const section = /^\s*\[(.+)\]\s*$/.exec(line);
    if (section !== null) {
      inPackage = section[1].trim() === "package";
      continue;
    }
    const version = /^\s*version\s*=\s*"([^"]+)"/.exec(line);
    if (inPackage && version !== null) {
      return version[1];
    }
  }
  return null;
}

function jsonVersion(text) {
  try {
    const value = JSON.parse(text);
    return typeof value === "object" && value !== null && typeof value.version === "string" ? value.version : null;
  } catch {
    return null;
  }
}

/**
 * `files`: Inhalte von `tauri.conf.json`, `Cargo.toml` und `package.json` der Desktop-App.
 * Liefert alle Abweichungen auf einmal, damit ein Lauf reicht, um sie zu beheben.
 */
export function checkVersions(tag, files) {
  const parsed = parseTag(tag);
  if (parsed === null) {
    return { ok: false, version: null, prerelease: false, errors: [`Tag "${tag}" ist kein SemVer-Tag der Form v1.2.3`] };
  }
  const found = [
    ["tauri.conf.json", jsonVersion(files.tauri)],
    ["Cargo.toml", cargoVersion(files.cargo)],
    ["package.json", jsonVersion(files.pkg)],
  ];
  const errors = found
    .filter(([, version]) => version !== parsed.version)
    .map(([name, version]) => `${name} hat Version ${version ?? "(nicht lesbar)"}, der Tag verlangt ${parsed.version}`);
  return { ok: errors.length === 0, version: parsed.version, prerelease: parsed.prerelease, errors };
}
```

`tools/release/check-version.mjs`:

```js
// Aufruf: node tools/release/check-version.mjs <tag>
// Schreibt `version` und `prerelease` nach $GITHUB_OUTPUT, wenn die Variable gesetzt ist.
import { appendFileSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { checkVersions } from "./version.mjs";

const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");

const tag = process.argv[2] ?? "";
const result = checkVersions(tag, {
  tauri: read("apps/desktop/src-tauri/tauri.conf.json"),
  cargo: read("apps/desktop/src-tauri/Cargo.toml"),
  pkg: read("apps/desktop/package.json"),
});

if (!result.ok) {
  for (const error of result.errors) {
    console.error(error);
  }
  process.exit(1);
}

console.log(`Tag ${tag} passt zur App-Version ${result.version}`);
if (process.env.GITHUB_OUTPUT) {
  appendFileSync(process.env.GITHUB_OUTPUT, `version=${result.version}\nprerelease=${result.prerelease}\n`);
}
```

`tools/release/pe-arch.mjs`:

```js
// Liest den Maschinentyp aus dem Kopf einer Windows-Programmdatei (PE).
// Aufruf: node tools/release/pe-arch.mjs <datei> <x64|x86|arm64>
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const MACHINES = new Map([
  [0x8664, "x64"],
  [0x014c, "x86"],
  [0xaa64, "arm64"],
]);

export function peMachine(buffer) {
  if (buffer.length < 0x40 || buffer.toString("latin1", 0, 2) !== "MZ") {
    return null;
  }
  const offset = buffer.readUInt32LE(0x3c);
  if (offset + 6 > buffer.length || buffer.toString("latin1", offset, offset + 4) !== "PE\0\0") {
    return null;
  }
  return MACHINES.get(buffer.readUInt16LE(offset + 4)) ?? null;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, expected] = process.argv.slice(2);
  if (file === undefined || expected === undefined) {
    console.error("Aufruf: node tools/release/pe-arch.mjs <datei> <x64|x86|arm64>");
    process.exit(2);
  }
  const actual = peMachine(readFileSync(file));
  if (actual !== expected) {
    console.error(`${file}: Architektur ${actual ?? "unbekannt"}, erwartet ${expected}`);
    process.exit(1);
  }
  console.log(`${file}: ${actual}`);
}
```

Root-Skripte und Lint (die Skripte laufen in Node, nicht im Browser):

```diff
diff --git a/eslint.config.js b/eslint.config.js
index 39e4e6e..158e7a5 100644
--- a/eslint.config.js
+++ b/eslint.config.js
@@ -11,7 +11,7 @@ export default tseslint.config(
     rules: { "@typescript-eslint/no-explicit-any": "error" },
   },
   {
-    files: ["**/*.config.{js,ts}", "eslint.config.js"],
+    files: ["**/*.config.{js,ts}", "eslint.config.js", "tools/**/*.mjs"],
     languageOptions: { globals: { ...globals.node } },
   },
 );
diff --git a/package.json b/package.json
index ea57049..6ed7871 100644
--- a/package.json
+++ b/package.json
@@ -9,12 +9,13 @@
     "typecheck": "pnpm -r typecheck",
     "lint": "eslint .",
     "test": "pnpm -r test",
+    "test:tools": "node --test \"tools/release/*.test.mjs\"",
     "build": "pnpm -r build",
     "rust:fmt": "cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml --check",
     "rust:clippy": "cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --locked --all-targets -- -D warnings",
     "rust:test": "cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked",
     "rust:check:windows": "cargo clippy --manifest-path tools/core-check/Cargo.toml --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings",
-    "check:ts": "pnpm typecheck && pnpm lint && pnpm test && pnpm build",
+    "check:ts": "pnpm typecheck && pnpm lint && pnpm test && pnpm test:tools && pnpm build",
     "check:rust": "pnpm rust:fmt && pnpm rust:clippy && pnpm rust:test",
     "check": "pnpm check:ts && pnpm check:rust"
   },
```

- [ ] **Step 4: Tests und Probeläufe**

Run: `pnpm test:tools`
Expected: `# pass 9`, `# fail 0`.

Run: `node tools/release/check-version.mjs v0.1.0; node tools/release/check-version.mjs v0.2.0; echo "exit=$?"`
Expected: erste Zeile `Tag v0.1.0 passt zur App-Version 0.1.0`, danach drei Zeilen mit je einer abweichenden Datei und `exit=1`.

Run: `pnpm check:ts`
Expected: grün, inklusive Lint über `tools/`.

- [ ] **Step 5: Commit**

```bash
git add tools/release package.json eslint.config.js
git commit -m "feat(release): Prüfskripte für Tag, App-Version und Architektur" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: Release-Workflow und Windows-Testbuild in CI

**Files:**
- Create: `.github/workflows/release.yml`
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: die Kommandozeilen aus Task 1, `VITE_REPO` des Widgets (Teil 4).
- Produces: Jobs `verify`, `build-windows`, `build-macos`, `publish`, `pages`. Repo-Variablen `BUILD_MACOS`, `DEPLOY_PAGES`. Secrets `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`, `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`. CI-Artefakt `fabi-clicker-windows-testbuild`.

Für Workflows gibt es lokal keinen Test, der Verhalten belegt. Geprüft wird nur, was sich ohne GitHub prüfen lässt.

- [ ] **Step 1: Workflow anlegen**

`.github/workflows/release.yml`:

```yaml
name: Release

on:
  push:
    tags: ["v*"]

permissions:
  contents: read

concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false

# Schalter als Repo-Variablen (Settings > Secrets and variables > Actions > Variables):
#   BUILD_MACOS=true   baut zusätzlich die macOS-Datei (der macOS-Adapter ist noch zurückgestellt)
#   DEPLOY_PAGES=true  veröffentlicht das Widget auf GitHub Pages (Pages muss dafür aktiviert sein)

jobs:
  verify:
    name: Tag gegen App-Version prüfen
    runs-on: ubuntu-latest
    outputs:
      version: ${{ steps.check.outputs.version }}
      prerelease: ${{ steps.check.outputs.prerelease }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version: 22
      - id: check
        run: node tools/release/check-version.mjs "$TAG"
        env:
          TAG: ${{ github.ref_name }}

  build-windows:
    name: Windows x64
    needs: verify
    runs-on: windows-latest
    env:
      HAS_CERTIFICATE: ${{ secrets.WINDOWS_CERTIFICATE != '' }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - uses: pnpm/action-setup@73e46992e05b19abd31f2f3c20e0e7370d762115 # v6.1.1
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version: 22
          cache: pnpm
      - uses: dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1 # stable
        with:
          toolchain: stable
          targets: x86_64-pc-windows-msvc
          components: clippy, rustfmt
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
      - run: pnpm --filter @fabi-clicker/desktop tauri build --no-bundle --target x86_64-pc-windows-msvc
      - name: Portable Datei benennen und Architektur prüfen
        shell: bash
        run: |
          cp apps/desktop/src-tauri/target/x86_64-pc-windows-msvc/release/fabi-clicker.exe fabi-clicker-windows-x64.exe
          node tools/release/pe-arch.mjs fabi-clicker-windows-x64.exe x64
      - name: Signieren
        if: env.HAS_CERTIFICATE == 'true'
        shell: pwsh
        env:
          WINDOWS_CERTIFICATE: ${{ secrets.WINDOWS_CERTIFICATE }}
          WINDOWS_CERTIFICATE_PASSWORD: ${{ secrets.WINDOWS_CERTIFICATE_PASSWORD }}
        run: |
          $pfx = Join-Path $env:RUNNER_TEMP "certificate.pfx"
          [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE))
          try {
            $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" |
              Sort-Object FullName -Descending | Select-Object -First 1
            if ($null -eq $signtool) { throw "signtool.exe nicht gefunden" }
            & $signtool.FullName sign /f $pfx /p $env:WINDOWS_CERTIFICATE_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 fabi-clicker-windows-x64.exe
            if ($LASTEXITCODE -ne 0) { throw "Signieren fehlgeschlagen" }
          } finally {
            Remove-Item $pfx -Force
          }
          "Windows: signiert." >> $env:GITHUB_STEP_SUMMARY
      - name: Hinweis auf unsignierte Datei
        if: env.HAS_CERTIFICATE != 'true'
        shell: bash
        run: |
          echo "Windows: **unsigniert** (Secret WINDOWS_CERTIFICATE fehlt). SmartScreen warnt beim ersten Start." >> "$GITHUB_STEP_SUMMARY"
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: windows
          path: fabi-clicker-windows-x64.exe
          if-no-files-found: error
          retention-days: 7

  build-macos:
    name: macOS universal
    needs: verify
    if: vars.BUILD_MACOS == 'true'
    runs-on: macos-latest
    env:
      HAS_CERTIFICATE: ${{ secrets.APPLE_CERTIFICATE != '' }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - uses: pnpm/action-setup@73e46992e05b19abd31f2f3c20e0e7370d762115 # v6.1.1
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version: 22
          cache: pnpm
      - uses: dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1 # stable
        with:
          toolchain: stable
          targets: aarch64-apple-darwin, x86_64-apple-darwin
          components: clippy, rustfmt
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
      - name: Bauen, signieren und notarisieren
        if: env.HAS_CERTIFICATE == 'true'
        run: pnpm --filter @fabi-clicker/desktop tauri build --target universal-apple-darwin --bundles dmg
        env:
          APPLE_CERTIFICATE: ${{ secrets.APPLE_CERTIFICATE }}
          APPLE_CERTIFICATE_PASSWORD: ${{ secrets.APPLE_CERTIFICATE_PASSWORD }}
          APPLE_SIGNING_IDENTITY: ${{ secrets.APPLE_SIGNING_IDENTITY }}
          APPLE_ID: ${{ secrets.APPLE_ID }}
          APPLE_PASSWORD: ${{ secrets.APPLE_PASSWORD }}
          APPLE_TEAM_ID: ${{ secrets.APPLE_TEAM_ID }}
      - name: Bauen ohne Signatur
        if: env.HAS_CERTIFICATE != 'true'
        run: |
          pnpm --filter @fabi-clicker/desktop tauri build --target universal-apple-darwin --bundles dmg
          echo "macOS: **unsigniert** (Secret APPLE_CERTIFICATE fehlt). Gatekeeper blockiert den ersten Start." >> "$GITHUB_STEP_SUMMARY"
      - name: Datei benennen und beide Architekturen prüfen
        run: |
          bundle=apps/desktop/src-tauri/target/universal-apple-darwin/release/bundle
          archs=$(lipo -archs "$bundle/macos/fabi.ac Clicker.app/Contents/MacOS/fabi-clicker")
          echo "Architekturen: $archs"
          case " $archs " in *" x86_64 "*) ;; *) echo "x86_64 fehlt"; exit 1 ;; esac
          case " $archs " in *" arm64 "*) ;; *) echo "arm64 fehlt"; exit 1 ;; esac
          cp "$bundle"/dmg/*.dmg fabi-clicker-macos-universal.dmg
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: macos
          path: fabi-clicker-macos-universal.dmg
          if-no-files-found: error
          retention-days: 7

  publish:
    name: GitHub Release
    needs: [verify, build-windows, build-macos]
    # Läuft nur, wenn jeder gestartete Build grün ist. Der macOS-Build darf abgeschaltet sein.
    if: >-
      ${{ !cancelled()
      && needs.verify.result == 'success'
      && needs.build-windows.result == 'success'
      && (needs.build-macos.result == 'success' || needs.build-macos.result == 'skipped') }}
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          path: release
          merge-multiple: true
      - name: Prüfsummen schreiben
        working-directory: release
        run: |
          sha256sum fabi-clicker-* > SHA256SUMS.txt
          cat SHA256SUMS.txt
      - name: Release anlegen
        working-directory: release
        run: |
          flags=()
          if [ "$PRERELEASE" = "true" ]; then flags+=(--prerelease); fi
          gh release create "$TAG" --repo "$GITHUB_REPOSITORY" --verify-tag --title "$TAG" --generate-notes "${flags[@]}" fabi-clicker-* SHA256SUMS.txt
        env:
          GH_TOKEN: ${{ github.token }}
          TAG: ${{ github.ref_name }}
          PRERELEASE: ${{ needs.verify.outputs.prerelease }}

  pages:
    name: Widget auf GitHub Pages
    needs: publish
    if: ${{ !cancelled() && needs.publish.result == 'success' && vars.DEPLOY_PAGES == 'true' }}
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deploy.outputs.page_url }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - uses: pnpm/action-setup@73e46992e05b19abd31f2f3c20e0e7370d762115 # v6.1.1
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version: 22
          cache: pnpm
      - run: pnpm install --frozen-lockfile
      - run: pnpm --filter @fabi-clicker/web-widget build
        env:
          VITE_REPO: ${{ github.repository }}
      - uses: actions/configure-pages@45bfe0192ca1faeb007ade9deae92b16b8254a0d # v6.0.0
      - uses: actions/upload-pages-artifact@184611a949513b20f61dfa428290541c8711cfdf # v5.0.1
        with:
          path: apps/web-widget/dist
      - id: deploy
        uses: actions/deploy-pages@368f82528645a54fb793d4d04e342629a3f51346 # v5.0.1
```

- [ ] **Step 2: Testbuild in `ci.yml` ergänzen**

```diff
diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml
index f93fffe..f602613 100644
--- a/.github/workflows/ci.yml
+++ b/.github/workflows/ci.yml
@@ -33,3 +33,11 @@ jobs:
       - run: pnpm install --frozen-lockfile
       - run: pnpm check
       - run: pnpm --filter @fabi-clicker/desktop tauri build --no-bundle
+      # Testbuild für die Handproben unter Windows. Unsigniert, kein Release.
+      - if: runner.os == 'Windows'
+        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
+        with:
+          name: fabi-clicker-windows-testbuild
+          path: apps/desktop/src-tauri/target/release/fabi-clicker.exe
+          if-no-files-found: error
+          retention-days: 7
```

- [ ] **Step 3: Statische Prüfungen**

Run: `ruby -ryaml -e 'Dir[".github/workflows/*.yml"].each { |f| YAML.load_file(f); puts "#{f} ok" }'`
Expected: zwei Zeilen mit `ok`.

Run: `grep -n "uses:" .github/workflows/*.yml | grep -vE "@[0-9a-f]{40} # "`
Expected: keine Ausgabe (jede Action ist auf einen Hash festgelegt).

Run: `grep -nE "run:.*\$\{\{ *(github|inputs)\." .github/workflows/*.yml`
Expected: keine Ausgabe (kein Kontextwert direkt im Skripttext).

Falls `actionlint` installiert ist: `actionlint` ohne Befund. Nicht eigens installieren.

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/release.yml .github/workflows/ci.yml
git commit -m "ci: Release-Workflow und Windows-Testbuild als Artefakt" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: Doku

**Files:**
- Modify: `README.md`, `CLAUDE.md`

- [ ] **Step 1: README und CLAUDE.md ergänzen**

```diff
diff --git a/CLAUDE.md b/CLAUDE.md
index a95ce3c..754e093 100644
--- a/CLAUDE.md
+++ b/CLAUDE.md
@@ -131,4 +131,5 @@ Eigene Freigabe des Maintainers nötig für: GitHub-Repo anlegen, ersten Push, ersten
 - Festlegung aus dem Review von Etappe 4: Über dem eigenen Fenster klickt die Engine nicht, und ein Mausklick dort wird nicht als Hotkey aufgenommen (`Platform::pointer_over_own_window`). Die Windows-Abfrage dazu ist nur typgeprüft.
 - `commands.rs` und `lib.rs` hängen an Tauri und sind für das Windows-Target nicht typgeprüft (`tools/core-check` bindet sie nicht ein). Beleg kommt erst vom Windows-Build.
 - Etappe 5 (Web-Widget) ist umgesetzt. Geprüft in Headless-Chrome mit Mock-Zuständen. Nicht geprüft: Safari, Firefox, Touch, Screenreader, der Abruf eines echten Releases, GitHub Pages. Der Hinweistext im CPS-Test nennt nur die Maus, ein primärer Touch- oder Stift-Kontakt zählt technisch ebenfalls.
+- Etappe 6: `release.yml` ist geschrieben und nur auf YAML-Syntax geprüft. Kein Workflow ist je gelaufen (kein GitHub-Repo). Der macOS-Build und Pages hängen an den Repo-Variablen `BUILD_MACOS` und `DEPLOY_PAGES`, beide standardmäßig aus. Signierschritte sind ungeprüft.
 - Die Tastendauer (`hold_ms`) hat kein Bedienelement, sie ist nur über `settings.json` änderbar.
diff --git a/README.md b/README.md
index 515b529..4ce3e3d 100644
--- a/README.md
+++ b/README.md
@@ -6,7 +6,7 @@ Nutzung nur dort, wo Autoclicker erlaubt sind. Die App tarnt sich nicht und vers
 
 ## Stand
 
-Im Aufbau. Fertig sind der getestete Kern (Konfiguration, Engine, Zustandsautomat), der Windows-Adapter, die Verdrahtung (`controller.rs`), die IPC-Kommandos und die Bedienoberfläche in Deutsch und Englisch. Damit ist die App unter Windows dem Code nach bedienbar. Das Web-Widget ist fertig, aber noch nirgends veröffentlicht. Es fehlt der Release-Workflow, der macOS-Adapter ist zurückgestellt: Auf macOS startet die App und zeigt „Nicht unterstützt“.
+Im Aufbau. Fertig sind der getestete Kern (Konfiguration, Engine, Zustandsautomat), der Windows-Adapter, die Verdrahtung (`controller.rs`), die IPC-Kommandos und die Bedienoberfläche in Deutsch und Englisch. Damit ist die App unter Windows dem Code nach bedienbar. Das Web-Widget ist fertig, aber noch nirgends veröffentlicht. Der Release-Workflow ist geschrieben, aber noch nie gelaufen, weil es das GitHub-Repo noch nicht gibt. Der macOS-Adapter ist zurückgestellt: Auf macOS startet die App und zeigt „Nicht unterstützt“.
 
 Auf Windows 11 ist bisher nichts gelaufen. Der Windows-Adapter ist nur typgeprüft, Hooks, Klicks, Hotkey-Aufnahme, Fokus-Check und Timer-Genauigkeit gelten bis zum Test dort als ungeprüft. Die Handproben dafür stehen in `docs/superpowers/plans/` (Teil 2, Task 6 und Teil 3, Task 6).
 
@@ -97,6 +97,34 @@ Vorschau ohne Netz: `pnpm --filter @fabi-clicker/web-widget dev`, dann `?mock=ok
 
 Nicht geprüft sind bisher Safari, Firefox, Touch-Geräte, Screenreader, der Abruf eines echten Releases und der Betrieb auf GitHub Pages.
 
+## Release
+
+Ein Release entsteht durch einen Tag `vX.Y.Z` (`.github/workflows/release.yml`). Der Workflow ist bisher nie gelaufen, die Schritte unten sind deshalb ungeprüft.
+
+1. Version an drei Stellen gleich setzen: `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src-tauri/Cargo.toml` (danach `cargo check`, damit `Cargo.lock` folgt) und `apps/desktop/package.json`.
+2. Vorab prüfen: `node tools/release/check-version.mjs v0.2.0` und `pnpm check`.
+3. Committen, Tag setzen und pushen: `git tag v0.2.0 && git push origin main v0.2.0`.
+
+Der Workflow prüft Tag und Versionen, baut unter Windows die portable Datei `fabi-clicker-windows-x64.exe`, prüft deren Architektur und legt erst danach das GitHub Release mit der Datei und `SHA256SUMS.txt` an. Ein Tag mit Zusatz wie `v0.2.0-rc.1` wird als Vorabversion veröffentlicht. Das Widget zeigt nur das neueste reguläre Release.
+
+Schalter (Repo-Variablen unter Settings > Secrets and variables > Actions):
+
+- `BUILD_MACOS=true` baut zusätzlich `fabi-clicker-macos-universal.dmg`. Solange der macOS-Adapter fehlt, bleibt der Schalter aus. Das Widget zeigt bei macOS dann „Diese Datei fehlt im Release.“
+- `DEPLOY_PAGES=true` veröffentlicht nach dem Release das Widget auf GitHub Pages. Dazu muss Pages im Repo mit der Quelle „GitHub Actions“ aktiviert sein.
+
+Signierung (Secrets, alle optional):
+
+- Windows: `WINDOWS_CERTIFICATE` (PFX, Base64) und `WINDOWS_CERTIFICATE_PASSWORD`.
+- macOS: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`.
+
+Ohne Secrets baut der Workflow unsigniert und schreibt das in die Zusammenfassung des Laufs. Folgen: Windows zeigt beim ersten Start die SmartScreen-Warnung („Weitere Informationen“, dann „Trotzdem ausführen“). macOS blockiert den ersten Start, bis die App unter Systemeinstellungen > Datenschutz & Sicherheit freigegeben ist. Unter Windows braucht die App die WebView2-Runtime, die bei Windows 11 vorinstalliert ist.
+
+Prüfsumme einer heruntergeladenen Datei vergleichen: `Get-FileHash fabi-clicker-windows-x64.exe -Algorithm SHA256` (PowerShell) gegen die Zeile in `SHA256SUMS.txt`.
+
+### Testbuild für Windows ohne Release
+
+Jeder Push auf `main` und jeder Pull Request baut in `ci.yml` unter Windows und legt die unsignierte `fabi-clicker.exe` sieben Tage lang als Artefakt `fabi-clicker-windows-testbuild` am Lauf ab (Actions > Lauf > Artifacts). Damit lassen sich die Handproben aus `docs/superpowers/plans/` fahren, ohne Rust unter Windows zu installieren.
+
 ## Aufbau
 
 - `apps/desktop`: Tauri-App, UI in `src`, Rust in `src-tauri`
```

- [ ] **Step 2: Gesamtprüfung und Commit**

Run: `pnpm check`
Expected: alles grün.

```bash
git add README.md CLAUDE.md
git commit -m "docs: Release-Prozess, Signierung und Testbuild" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

## Nach diesem Plan: Schritte, die eine eigene Freigabe des Maintainers brauchen

Diese Schritte gehören nicht zur Umsetzung. Sie stehen hier, damit die Reihenfolge klar ist.

1. Vor dem ersten Push entscheiden, ob Spec und Pläne so öffentlich werden sollen (sie nennen lokale Ordnernamen und einen Vornamen).
2. GitHub-Repo anlegen und `main` pushen (Konto vorher prüfen). Der erste CI-Lauf zeigt, ob der Windows-Code baut und die Tests bestehen, und liefert den Testbuild.
3. Handproben unter Windows mit dem Testbuild (Teil 2: W1 bis W7, Teil 3: H1 bis H11).
4. Erst danach: Version setzen, Tag pushen, Release prüfen.
5. Pages aktivieren und `DEPLOY_PAGES=true` setzen, Widget in fabi.ac einbetten (eigener Folgeauftrag).
