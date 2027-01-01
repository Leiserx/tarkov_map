const STORAGE_PREFIX = 'tkfmap.';

function resolveKey(key: string): string {
  return key.startsWith(STORAGE_PREFIX) ? key : `${STORAGE_PREFIX}${key}`;
}

export function readStorageString(key: string): string | null {
  try {
    return localStorage.getItem(resolveKey(key));
  } catch {
    return null;
  }
}

export function writeStorageString(key: string, value: string): void {
  try {
    localStorage.setItem(resolveKey(key), value);
  } catch {
    // Ignore quota or privacy-mode storage errors.
  }
}

export function readStorageBool(key: string, defaultValue: boolean): boolean {
  const raw = readStorageString(key);
  if (raw === null) return defaultValue;
  return raw !== 'false';
}

export function writeStorageBool(key: string, value: boolean): void {
  writeStorageString(key, String(value));
}

export function readStorageJson<T>(key: string): T | null {
  const raw = readStorageString(key);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export function writeStorageJson<T>(key: string, value: T): void {
  try {
    writeStorageString(key, JSON.stringify(value));
  } catch {
    // Ignore serialization or storage errors.
  }
}
