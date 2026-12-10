<script setup lang="ts">
import { computed } from "vue";
import { fmtStars, fmtStarsDiff } from "../lib/format";
import type { Taste, TasteFilm } from "../types";
import FilmLinks from "./FilmLinks.vue";

/**
 * "Você × público": quanto a sua nota se afasta da nota média do IMDb.
 * Barras divergentes por gênero (à direita = você dá mais que o público) e os filmes com as maiores diferenças.
 */
const props = defineProps<{ taste: Taste }>();

// escala simétrica; pelo menos meia estrela para diferenças pequenas não parecerem enormes
const scale = computed(() => Math.max(0.5, ...props.taste.genres.map((g) => Math.abs(g.diff))));
const width = (d: number) => (Math.abs(d) / scale.value) * 50 + "%";
const verdict = computed(() => {
  const d = props.taste.avgDiff ?? 0;
  return d > 0.1 ? "taste.generous" : d < -0.1 ? "taste.harsh" : "taste.aligned";
});
const lists = computed<{ key: string; films: TasteFilm[] }[]>(() => [
  { key: "taste.above", films: props.taste.above },
  { key: "taste.below", films: props.taste.below },
]);
</script>

<template>
  <div v-if="taste.compared">
    <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
      <span class="text-2xl font-semibold tabular-nums tracking-tight" :class="(taste.avgDiff ?? 0) >= 0 ? 'text-accent' : 'text-accent-2'">
        {{ fmtStarsDiff(taste.avgDiff) }}
      </span>
      <span class="text-sm">{{ $t(verdict) }}</span>
    </div>
    <p class="help mt-0.5">{{ $t("taste.base", { n: taste.compared }, taste.compared) }}</p>

    <div class="mt-4 grid gap-x-10 gap-y-6 lg:grid-cols-2">
    <!-- por gênero: barras a partir do centro -->
    <div v-if="taste.genres.length">
    <h4 class="mb-1.5 text-xs font-medium text-muted">{{ $t("taste.byGenre") }}</h4>
    <ul class="space-y-1.5" :aria-label="$t('taste.byGenre')">
      <li v-for="g in taste.genres" :key="g.name" class="grid grid-cols-[minmax(5rem,8rem)_1fr_3.75rem] items-center gap-3 text-sm">
        <span class="truncate" :title="`${g.name} · ${$t('taste.films', { n: g.count }, g.count)}`">{{ g.name }}</span>
        <div class="relative h-2 rounded-full bg-surface-2">
          <div class="absolute inset-y-[-3px] left-1/2 w-px bg-border" aria-hidden="true" />
          <div
            class="absolute inset-y-0 rounded-full transition-[width] duration-300"
            :class="g.diff >= 0 ? 'left-1/2 bg-accent' : 'right-1/2 bg-accent-2'"
            :style="{ width: width(g.diff) }"
          />
        </div>
        <span class="text-right text-xs tabular-nums text-muted">{{ fmtStarsDiff(g.diff) }}</span>
      </li>
    </ul>
    <div class="mt-1 grid grid-cols-[minmax(5rem,8rem)_1fr_3.75rem] gap-3 text-[11px] text-muted">
      <span />
      <span class="flex justify-between"><span>← {{ $t("taste.less") }}</span><span>{{ $t("taste.more") }} →</span></span>
      <span />
    </div>
    </div>

    <!-- maiores diferenças -->
    <div class="grid content-start gap-4 sm:grid-cols-2">
      <section v-for="l in lists" :key="l.key">
        <h4 class="mb-1.5 text-xs font-medium text-muted">{{ $t(l.key) }}</h4>
        <ul v-if="l.films.length" class="space-y-1.5">
          <li v-for="f in l.films" :key="f.id" class="flex items-center justify-between gap-2 text-sm">
            <span class="min-w-0">
              <span class="block truncate" :title="f.title">{{ f.title }} <span class="text-muted">{{ f.year }}</span></span>
              <span class="block truncate whitespace-nowrap text-xs tabular-nums text-muted">
                {{ $t("taste.you") }} {{ f.rating }}★ · {{ $t("taste.public") }} {{ fmtStars(f.avgRating) }}
              </span>
            </span>
            <FilmLinks :film="f" />
          </li>
        </ul>
        <p v-else class="help">—</p>
      </section>
    </div>
    </div>
  </div>
  <p v-else class="help">{{ $t("taste.empty") }}</p>
</template>
