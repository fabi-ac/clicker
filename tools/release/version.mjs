// Prüft, ob ein Release-Tag zur Version der Desktop-App passt. Ohne Abhängigkeiten.

const PART = "(?:0|[1-9]\\d*|\\d*[A-Za-z-][0-9A-Za-z-]*)";
const TAG = new RegExp(`^v((?:0|[1-9]\\d*)\\.(?:0|[1-9]\\d*)\\.(?:0|[1-9]\\d*))(-${PART}(?:\\.${PART})*)?$`);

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
    const section = /^\s*\[([^\]]+)\]\s*(?:#.*)?$/.exec(line);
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
