export const DEFAULT_REPO = "fabi-ac/clicker";

const REPO_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]*\/[A-Za-z0-9][A-Za-z0-9._-]*$/;

export function parseRepo(value: string | null): string {
  if (value !== null && REPO_PATTERN.test(value)) {
    return value;
  }
  return DEFAULT_REPO;
}

/**
 * Das Repo steht zur Bauzeit fest (`VITE_REPO`), nie in der Adresse der Seite. Sonst könnte
 * jeder einen Link auf das Widget bauen, der fremde Dateien unter der Wortmarke anbietet.
 */
export function configuredRepo(buildValue: string | undefined): string {
  return parseRepo(buildValue ?? null);
}
