/**
 * Mata-mata 1×1 de filmes. O estado é só a lista inicial + a sequência de votos (0 = esquerda,
 * 1 = direita): tudo o mais (rodadas, confronto atual, campeão) é recalculado por `replay`, então
 * desfazer é só tirar o último voto.
 */
import { random } from "./roulette";

export const BRACKET_SIZES = [4, 8, 16] as const;

/** Tamanhos possíveis para `available` filmes; com 2 ou 3 filmes, só a final (2). */
export function sizesFor(available: number): number[] {
  const s = BRACKET_SIZES.filter((n) => n <= available) as number[];
  return s.length ? s : available >= 2 ? [2] : [];
}

/** Tamanho padrão: 8 quando dá, senão o maior possível. */
export function defaultSize(available: number): number | null {
  const s = sizesFor(available);
  return s.includes(8) ? 8 : (s[s.length - 1] ?? null);
}

/**
 * Ordem clássica de cabeças de chave (1 enfrenta o último; 1 e 2 só se cruzam na final).
 * Ex.: 8 → [1, 8, 4, 5, 2, 7, 3, 6] (posições 1-based).
 */
export function seedOrder(n: number): number[] {
  let order = [1];
  while (order.length < n) {
    const size = order.length * 2;
    order = order.flatMap((s) => [s, size + 1 - s]);
  }
  return order;
}

/** Os `n` primeiros da lista (já ordenada do melhor para o pior), distribuídos como cabeças de chave. */
export function seedTop<T>(list: T[], n: number): T[] {
  return seedOrder(n).map((s) => list[s - 1]);
}

/** Sorteia `n` itens sem repetir, com chance proporcional a `weight`, e embaralha os confrontos. */
export function seedWeighted<T>(list: T[], n: number, weight: (x: T) => number, rnd: () => number = random): T[] {
  const pool = list.map((x) => ({ x, w: Math.max(0.0001, weight(x)) }));
  const picked: T[] = [];
  while (picked.length < n && pool.length) {
    const total = pool.reduce((s, p) => s + p.w, 0);
    let r = rnd() * total;
    let i = 0;
    for (; i < pool.length - 1; i++) {
      r -= pool[i].w;
      if (r < 0) break;
    }
    picked.push(pool.splice(i, 1)[0].x);
  }
  for (let i = picked.length - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1));
    [picked[i], picked[j]] = [picked[j], picked[i]];
  }
  return picked;
}

export interface BracketView<T> {
  /** rounds[0] = chave inicial; cada rodada seguinte, os vencedores já decididos */
  rounds: T[][];
  /** confronto em andamento (null quando há campeão) */
  current: { round: number; match: number; matches: number; a: T; b: T } | null;
  champion: T | null;
}

/** Recalcula a chave a partir dos votos. Votos a mais que o necessário são ignorados. */
export function replay<T>(entrants: T[], picks: readonly (0 | 1)[]): BracketView<T> {
  const rounds: T[][] = [entrants];
  let cur = entrants;
  let next: T[] = [];
  for (const p of picks) {
    if (cur.length < 2) break;
    const m = next.length;
    next.push(p === 0 ? cur[2 * m] : cur[2 * m + 1]);
    if (next.length === cur.length / 2) {
      rounds.push(next);
      cur = next;
      next = [];
    }
  }
  if (cur.length < 2) return { rounds, current: null, champion: cur[0] ?? null };
  if (next.length) rounds.push(next);
  const m = next.length;
  return { rounds, current: { round: rounds.length - (next.length ? 2 : 1), match: m, matches: cur.length / 2, a: cur[2 * m], b: cur[2 * m + 1] }, champion: null };
}

/** Nome da fase pelo número de filmes ainda vivos na rodada: 16 oitavas, 8 quartas, 4 semi, 2 final. */
export function stageOf(alive: number): "round16" | "quarter" | "semi" | "final" {
  return alive >= 16 ? "round16" : alive >= 8 ? "quarter" : alive >= 4 ? "semi" : "final";
}
