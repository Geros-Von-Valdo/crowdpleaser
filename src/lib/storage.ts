/**
 * Preferências deste computador (localStorage). Tudo tolerante a falhas: sem armazenamento,
 * o app só não lembra a escolha. Preferências que valem para os dados ficam no banco (`api.setSetting`).
 */

/** Todas as chaves usadas, num lugar só (os valores antigos foram mantidos para não perder preferências). */
export const STORAGE_KEYS = {
  theme: "letterbox.theme",
  locale: "letterbox.locale",
  inactiveProfiles: "letterbox.inactiveProfiles",
  pageSize: "lb.pageSize",
  statsUnits: "lb.statsUnits",
  roulette: "lb.roulette",
  sound: "lb.sound",
} as const;

type StorageKey = (typeof STORAGE_KEYS)[keyof typeof STORAGE_KEYS];

export function readLocal(key: StorageKey): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function writeLocal(key: StorageKey, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* sem armazenamento: só não lembra */
  }
}

export function removeLocal(key: StorageKey): void {
  try {
    localStorage.removeItem(key);
  } catch {
    /* ignore */
  }
}

/** Lê JSON; devolve `fallback` se faltar ou estiver inválido. */
export function readLocalJson<T>(key: StorageKey, fallback: T): T {
  const raw = readLocal(key);
  if (raw === null) return fallback;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}
