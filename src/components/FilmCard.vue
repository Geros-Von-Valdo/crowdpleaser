<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { Suggestion } from "../types";
import FilmLinks from "./FilmLinks.vue";
import Icon from "./Icon.vue";

const props = defineProps<{ film: Suggestion; rank: number }>();
const { t } = useI18n();

// ordem fixa de leitura: situação do grupo → afinidade → nota
const ORDER: Record<string, number> = { unseen: 0, seen: 1, watchlist: 2, genres: 3, director: 4, rating: 5 };
const rows = computed(() =>
  [...props.film.reasons]
    .sort((x, y) => (ORDER[x.kind] ?? 9) - (ORDER[y.kind] ?? 9))
    .map((r) => ({
      kind: r.kind,
      label: t(`reason.${r.kind}.label`),
      value: t(`reason.${r.kind}.value`, { count: r.count, total: r.total, pct: Math.round(r.value), value: r.value.toFixed(1) }),
      names: r.names ? r.names.split(/,\s*/).filter(Boolean) : [],
      pct: r.kind === "genres" ? Math.max(0, Math.min(100, r.value)) : null,
    })),
);

/**
 * O IMDb entrega o pôster em tamanho original (pesado). As imagens da Amazon aceitam um sufixo de
 * tamanho (`._V1_UX200_.jpg`); se a miniatura falhar, cai de volta para a URL original.
 */
function thumb(url: string): string {
  return url.replace(/\._V1_.*\.jpg$/i, "._V1_UX200_.jpg");
}
function fallback(e: Event, original: string) {
  const img = e.target as HTMLImageElement;
  if (img.src !== original) img.src = original;
}
</script>

<template>
  <article class="card flex gap-3 p-3 sm:gap-4 sm:p-4">
    <div class="relative shrink-0">
      <img
        v-if="film.posterUrl"
        :src="thumb(film.posterUrl)"
        alt=""
        loading="lazy"
        referrerpolicy="no-referrer"
        class="h-28 w-[4.75rem] rounded-md bg-surface-2 object-cover sm:h-32 sm:w-[5.5rem]"
        @error="fallback($event, film.posterUrl)"
      />
      <div v-else class="flex h-28 w-[4.75rem] items-center justify-center rounded-md bg-surface-2 text-muted sm:h-32 sm:w-[5.5rem]">
        <Icon name="film" :size="22" />
      </div>
      <span class="absolute -left-1.5 -top-1.5 flex h-6 min-w-6 items-center justify-center rounded-full border border-border bg-surface px-1 text-xs font-semibold tabular-nums">
        {{ rank }}
      </span>
    </div>

    <div class="min-w-0 flex-1">
      <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
        <h3 class="font-semibold leading-snug">{{ film.title }}</h3>
        <span class="text-sm text-muted">{{ film.year ?? "" }}</span>
        <span v-if="film.runtime" class="text-xs text-muted">{{ film.runtime }} {{ $t("common.min") }}</span>
        <FilmLinks :film="film" />
      </div>
      <div v-if="film.genres.length" class="mt-1.5 flex flex-wrap gap-1">
        <span v-for="g in film.genres" :key="g" class="badge badge-muted">{{ g }}</span>
      </div>
      <ul v-if="rows.length" class="mt-2.5 divide-y divide-border/60 rounded-md border border-border/70 text-sm">
        <li v-for="r in rows" :key="r.kind" class="grid gap-x-3 gap-y-1 px-3 py-1.5 sm:grid-cols-[7.5rem_1fr] sm:items-center">
          <span class="text-xs font-medium text-muted">{{ r.label }}</span>
          <span class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <span :class="r.kind === 'unseen' ? 'font-medium text-text' : 'text-text'">{{ r.value }}</span>
            <span v-if="r.pct !== null" class="h-1.5 w-16 overflow-hidden rounded-full bg-surface-2" aria-hidden="true">
              <span class="block h-full rounded-full bg-accent" :style="{ width: r.pct + '%' }" />
            </span>
            <span v-for="n in r.names" :key="n" class="badge badge-muted">{{ n }}</span>
          </span>
        </li>
      </ul>
      <p v-if="!film.hasDetails" class="mt-1.5 text-xs text-danger">{{ $t("film.noDetails") }}</p>
    </div>

    <div class="shrink-0 text-right" :title="`${Math.round(film.score)} ${$t('common.points')}`">
      <div class="text-2xl font-semibold tabular-nums leading-none">{{ Math.round(film.score) }}</div>
      <div class="mt-1 text-xs text-muted">{{ $t("common.points") }}</div>
    </div>
  </article>
</template>
