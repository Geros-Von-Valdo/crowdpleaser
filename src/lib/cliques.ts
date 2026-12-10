import type { PairStat } from "../types";

/** Uma panelinha: k pessoas e o match delas (média do match de cada dupla dentro do grupo). */
export interface Clique {
  ids: number[];
  matchPct: number;
  /** com 2 pessoas: a própria dupla */
  pair: PairStat | null;
  /** com 3+ pessoas: a dupla que menos combina dentro da panelinha */
  weakest: PairStat | null;
}

/** Quantas combinações de `k` em `n` (para não travar a tela com grupos enormes). */
export function combinations(n: number, k: number): number {
  if (k < 0 || k > n) return 0;
  let c = 1;
  for (let i = 1; i <= k; i++) c = (c * (n - k + i)) / i;
  return Math.round(c);
}

/** Acima disso a lista de panelinhas não é calculada (a tela avisa). */
export const MAX_CLIQUES = 200_000;

/**
 * Todas as panelinhas de `k` pessoas entre `ids`, do maior match para o menor. O match de uma
 * panelinha segue a regra do grupo: média do match das duplas dentro dela.
 */
export function cliques(pairs: PairStat[], ids: number[], k: number): Clique[] {
  if (k < 2 || k > ids.length || combinations(ids.length, k) > MAX_CLIQUES) return [];
  const byKey = new Map<string, PairStat>();
  for (const p of pairs) {
    byKey.set(p.a + ":" + p.b, p);
    byKey.set(p.b + ":" + p.a, p);
  }
  const out: Clique[] = [];
  const pick: number[] = [];
  const walk = (start: number) => {
    if (pick.length === k) {
      const members = pick.map((i) => ids[i]);
      let sum = 0;
      let count = 0;
      let weakest: PairStat | null = null;
      for (let x = 0; x < k; x++)
        for (let y = x + 1; y < k; y++) {
          const p = byKey.get(members[x] + ":" + members[y]);
          if (!p) continue;
          sum += p.matchPct;
          count++;
          if (!weakest || p.matchPct < weakest.matchPct) weakest = p;
        }
      if (count) out.push({ ids: members, matchPct: Math.round(sum / count), pair: k === 2 ? weakest : null, weakest: k > 2 ? weakest : null });
      return;
    }
    for (let i = start; i <= ids.length - (k - pick.length); i++) {
      pick.push(i);
      walk(i + 1);
      pick.pop();
    }
  };
  walk(0);
  return out.sort((x, y) => y.matchPct - x.matchPct);
}
