<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { posterAtWidth } from "../lib/posters";
import type { Reason, Suggestion } from "../types";
import AvatarStack from "./AvatarStack.vue";
import FilmLinks from "./FilmLinks.vue";
import Icon from "./Icon.vue";

/**
 * Uma sugestão em uma linha de leitura: pôster, título e os motivos como etiquetas com ícone
 * (quem tem na watchlist, quem já viu, afinidade, direção, nota). O texto completo fica no tooltip.
 */
const props = defineProps<{ film: Suggestion; rank: number; people: { name: string; avatarUrl: string | null }[] }>();
const { t } = useI18n();

const byName = computed(() => new Map(props.people.map((p) => [p.name, p])));
const peopleOf = (names: string[]) => names.map((n) => byName.value.get(n) ?? { name: n, avatarUrl: null });

interface Chip {
  kind: Reason["kind"];
  icon: string;
  text: string;
  tip: string;
  people?: { name: string; avatarUrl: string | null }[];
  pct?: number;
  tone?: "accent";
}

const chips = computed<Chip[]>(() => {
  const f = props.film;
  const find = (k: Reason["kind"]) => f.reasons.find((r) => r.kind === k);
  const tip = (r: Reason) => {
    const base = t(`reason.${r.kind}.value`, { count: r.count, total: r.total, pct: Math.round(r.value), value: r.value.toFixed(1) });
    return r.names && r.kind !== "genres" ? `${base}: ${r.names}` : base;
  };
  const out: Chip[] = [];
  const unseen = find("unseen");
  const seen = find("seen");
  if (unseen) out.push({ kind: "unseen", icon: "sparkles", text: t("reason.unseen.label"), tip: tip(unseen), tone: "accent" });
  if (seen) out.push({ kind: "seen", icon: "eye", text: `${seen.count}/${seen.total}`, tip: `${t("reason.seen.label")}: ${tip(seen)}`, people: peopleOf(f.seenBy) });
  const wl = find("watchlist");
  if (wl) out.push({ kind: "watchlist", icon: "bookmark", text: `${wl.count}/${wl.total}`, tip: `${t("reason.watchlist.label")}: ${tip(wl)}`, people: peopleOf(f.watchlistBy) });
  const g = find("genres");
  if (g) out.push({ kind: "genres", icon: "heart", text: `${Math.round(g.value)}%`, tip: `${t("reason.genres.label")}: ${tip(g)}`, pct: Math.max(0, Math.min(100, g.value)) });
  const d = find("director");
  if (d) out.push({ kind: "director", icon: "clapperboard", text: d.names, tip: `${t("reason.director.label")}: ${tip(d)}` });
  const r = find("rating");
  if (r) out.push({ kind: "rating", icon: "star", text: r.value.toFixed(1), tip: `${t("reason.rating.label")}: ${tip(r)}` });
  return out;
});

/** Miniatura do pôster; se ela falhar, cai de volta para a URL original. */
const thumb = (url: string) => posterAtWidth(url, 200);
function fallback(e: Event, original: string) {
  const img = e.target as HTMLImageElement;
  if (img.src !== original) img.src = original;
}
</script>

<template>
  <article class="card flex gap-3 p-3 sm:gap-4">
    <div class="relative shrink-0">
      <img
        v-if="film.posterUrl"
        :src="thumb(film.posterUrl)"
        alt=""
        loading="lazy"
        referrerpolicy="no-referrer"
        class="h-24 w-16 rounded-md bg-surface-2 object-cover sm:h-[6.75rem] sm:w-[4.5rem]"
        @error="fallback($event, film.posterUrl)"
      />
      <div v-else class="flex h-24 w-16 items-center justify-center rounded-md bg-surface-2 text-muted sm:h-[6.75rem] sm:w-[4.5rem]">
        <Icon name="film" :size="20" />
      </div>
      <span class="absolute -left-1.5 -top-1.5 flex h-6 min-w-6 items-center justify-center rounded-full border border-border bg-surface px-1 text-xs font-semibold tabular-nums">
        {{ rank }}
      </span>
    </div>

    <div class="flex min-w-0 flex-1 flex-col justify-center gap-2">
      <div class="flex flex-wrap items-baseline gap-x-2 gap-y-1">
        <h3 class="font-semibold leading-snug">{{ film.title }}</h3>
        <span class="text-sm tabular-nums text-muted">{{ film.year ?? "" }}<template v-if="film.runtime"> · {{ film.runtime }} {{ $t("common.min") }}</template></span>
        <span v-if="film.genres.length" class="text-sm text-muted">· {{ film.genres.join(", ") }}</span>
      </div>

      <ul class="flex flex-wrap items-center gap-1.5">
        <li
          v-for="c in chips"
          :key="c.kind"
          class="chip"
          :class="c.tone === 'accent' ? 'border-accent/40 bg-accent/10 text-accent' : ''"
          :title="c.tip"
        >
          <Icon :name="c.icon" :size="13" :class="c.tone === 'accent' ? '' : 'text-muted'" />
          <AvatarStack v-if="c.people?.length" :people="c.people" :size="16" />
          <span v-if="c.pct !== undefined" class="h-1.5 w-10 overflow-hidden rounded-full bg-surface-2" aria-hidden="true">
            <span class="block h-full rounded-full bg-accent" :style="{ width: c.pct + '%' }" />
          </span>
          <span class="truncate tabular-nums">{{ c.text }}</span>
        </li>
      </ul>

      <p v-if="!film.hasDetails" class="flex items-center gap-1 text-xs text-warn">
        <Icon name="alert" :size="12" />{{ $t("film.noDetails") }}
      </p>
    </div>

    <div class="flex shrink-0 flex-col items-end justify-between gap-2">
      <div class="text-right" :title="$t('film.scoreHint')">
        <div class="text-2xl font-semibold leading-none tabular-nums text-accent">{{ Math.round(film.score) }}</div>
        <div class="mt-1 text-[11px] uppercase tracking-wide text-muted">{{ $t("common.points") }}</div>
      </div>
      <FilmLinks :film="film" />
    </div>
  </article>

</template>
