/** Curva do giro da roda (CSS `cubic-bezier`): começa rápido e para devagar. */
export const SPIN_EASE = [0.15, 0.7, 0.1, 1] as const;

/** Quanto o gosto de quem saiu na roleta pesa nas sugestões (fatia do peso total). */
export const FOCUS_LEVELS = [
  { id: "light", share: 0.4 },
  { id: "strong", share: 0.6 },
  { id: "total", share: 0.9 },
] as const;
export type FocusLevel = (typeof FOCUS_LEVELS)[number]["id"];

/** Quem está na roleta: um perfil baixado ou alguém sem Letterboxd (só o nome). */
export interface Participant {
  /** "p:<id>" (perfil) ou "x:<nome>" (pessoa extra) */
  key: string;
  name: string;
  avatarUrl: string | null;
  profileId: number | null;
}

/** Número em [0, 1) de fonte criptográfica (sorteio justo). */
export function random(): number {
  const a = new Uint32Array(1);
  crypto.getRandomValues(a);
  return a[0] / 2 ** 32;
}

/** Sorteia um item de acordo com os pesos. */
export function pickWeighted<T extends { weight: number }>(items: T[], rnd: () => number = random): T | null {
  const total = items.reduce((s, x) => s + x.weight, 0);
  if (!total) return null;
  let r = rnd() * total;
  for (const x of items) {
    r -= x.weight;
    if (r < 0) return x;
  }
  return items[items.length - 1];
}

/** Quem escolhe: sorteio simples, todos com a mesma chance. */
export function pickPerson<K>(keys: K[], rnd: () => number = random): K | null {
  return keys.length ? keys[Math.floor(rnd() * keys.length)] : null;
}

/**
 * Giro da roda (graus, sentido horário, ponteiro no topo) para parar no meio da fatia `index` de
 * `count`, depois de `turns` voltas a partir de `current`. `jitter` (−1..1) desloca dentro da fatia.
 */
export function wheelTarget(current: number, index: number, count: number, turns = 5, jitter = 0): number {
  const slice = 360 / count;
  const center = (index + 0.5) * slice + jitter * slice * 0.35;
  const want = (((-center - current) % 360) + 360) % 360;
  return current + turns * 360 + want;
}
