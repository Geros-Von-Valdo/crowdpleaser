<script setup lang="ts">
import { computed } from "vue";
import type { Comparison } from "../types";
import type { ProfileSummary } from "../stores/profiles";
import Avatar from "./Avatar.vue";
import DualBars from "./DualBars.vue";
import FilmLinks from "./FilmLinks.vue";
import Panel from "./Panel.vue";
import StatCard from "./StatCard.vue";

/**
 * Leitura geral do grupo. Com 2 pessoas entram as leituras da dupla (só dele / dos dois / só dela e
 * barras lado a lado de gêneros); com 3 ou mais, os mesmos números viram médias e uma matriz de gêneros.
 */
const props = defineProps<{ cmp: Comparison; people: ProfileSummary[] }>();

const n = computed(() => props.cmp.profiles.length);
const isPair = computed(() => n.value === 2);
const pair = computed(() => props.cmp.pairs[0] ?? null);

const nameOf = (p: ProfileSummary) => p.displayName ?? p.username;
// mesma ordem de cmp.profiles, que é a ordem de `shares` em groupGenres
const ordered = computed(() =>
  props.cmp.profiles.map((r) => props.people.find((p) => p.id === r.id)).filter((p): p is ProfileSummary => !!p),
);

function mean(xs: (number | null)[]): number | null {
  const v = xs.filter((x): x is number => x !== null);
  return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
}
const pct = (x: number | null) => (x === null ? "—" : Math.round(x * 100) + "%");

const stats = computed(() => {
  const ps = props.cmp.pairs;
  const rd = isPair.value ? (pair.value?.avgRatingDiff ?? null) : mean(ps.map((p) => p.avgRatingDiff));
  return {
    common: isPair.value ? (pair.value?.sharedWatched ?? 0) : props.cmp.watchedByAll,
    overlap: mean(ps.map((p) => p.jaccard)),
    genre: mean(ps.map((p) => p.genreSimilarity)),
    watchlist: isPair.value ? (pair.value?.sharedWatchlist ?? 0) : props.cmp.watchlistOverlap.filter((o) => o.count >= n.value).length,
    ratingDiff: rd,
  };
});

const onlyFirst = computed(() => (ordered.value[0] && pair.value ? ordered.value[0].watchedCount - pair.value.sharedWatched : 0));
const onlySecond = computed(() => (ordered.value[1] && pair.value ? ordered.value[1].watchedCount - pair.value.sharedWatched : 0));

const genres = computed(() => props.cmp.groupGenres.slice(0, 8));
const dualRows = computed(() => genres.value.map((g) => ({ name: g.name, a: (g.shares[0] ?? 0) * 100, b: (g.shares[1] ?? 0) * 100 })));
const matrixMax = computed(() => Math.max(0.01, ...genres.value.flatMap((g) => g.shares)));
</script>

<template>
  <div class="space-y-4">
    <div class="grid gap-3 [grid-template-columns:repeat(auto-fit,minmax(11rem,1fr))]">
      <StatCard :label="isPair ? $t('group.sum.common') : $t('group.sum.commonAll')" :value="stats.common" />
      <StatCard :label="$t('group.sum.overlap')" :value="pct(stats.overlap)" :hint="isPair ? $t('group.sum.overlapPair') : $t('group.sum.overlapAvg')" />
      <StatCard :label="$t('group.sum.genre')" :value="pct(stats.genre)" :hint="isPair ? $t('group.sum.genreHint') : $t('group.sum.genreAvg')" />
      <StatCard :label="isPair ? $t('group.sum.wl') : $t('group.sum.wlAll')" :value="stats.watchlist" />
      <StatCard
        :label="$t('group.sum.rd')"
        :value="stats.ratingDiff === null ? '—' : stats.ratingDiff.toFixed(2) + '★'"
        :hint="isPair ? $t('group.sum.rdHint') : $t('group.sum.rdAvg')"
      />
    </div>

    <!-- dupla: só um / os dois / só o outro -->
    <div v-if="isPair && ordered.length === 2 && pair" class="card grid grid-cols-3 divide-x divide-border text-center">
      <div class="p-4">
        <Avatar :src="ordered[0].avatarUrl" :name="nameOf(ordered[0])" :size="36" class="mx-auto" />
        <div class="mt-2 text-2xl font-semibold tabular-nums text-accent">{{ onlyFirst }}</div>
        <div class="text-xs text-muted">{{ $t("group.sum.only", { name: nameOf(ordered[0]) }) }}</div>
      </div>
      <div class="flex flex-col justify-center p-4">
        <div class="text-2xl font-semibold tabular-nums">{{ pair.sharedWatched }}</div>
        <div class="text-xs text-muted">{{ $t("group.sum.both") }}</div>
      </div>
      <div class="p-4">
        <Avatar :src="ordered[1].avatarUrl" :name="nameOf(ordered[1])" :size="36" class="mx-auto" />
        <div class="mt-2 text-2xl font-semibold tabular-nums text-accent-2">{{ onlySecond }}</div>
        <div class="text-xs text-muted">{{ $t("group.sum.only", { name: nameOf(ordered[1]) }) }}</div>
      </div>
    </div>

    <!-- grupo: quanto cada pessoa já assistiu -->
    <Panel v-else :title="$t('group.sum.membersTitle')">
      <ul class="grid gap-3 [grid-template-columns:repeat(auto-fill,minmax(9rem,1fr))]">
        <li v-for="p in ordered" :key="p.id" class="flex items-center gap-2.5">
          <Avatar :src="p.avatarUrl" :name="nameOf(p)" :size="34" />
          <span class="min-w-0">
            <span class="block truncate text-sm font-medium">{{ nameOf(p) }}</span>
            <span class="block text-xs tabular-nums text-muted">{{ $t("group.sum.watched", { n: p.watchedCount }) }}</span>
          </span>
        </li>
      </ul>
    </Panel>

    <div class="grid gap-4 xl:grid-cols-2">
      <Panel :title="$t('group.sum.genres')" :description="$t('group.sum.genresDesc')">
        <p v-if="!genres.length" class="help">{{ $t("group.needDetails") }}</p>
        <DualBars v-else-if="isPair && ordered.length === 2" :rows="dualRows" :a-label="nameOf(ordered[0])" :b-label="nameOf(ordered[1])" />
        <!-- grupo: matriz gênero × pessoa, o tom indica a participação -->
        <div v-else class="overflow-x-auto">
          <table class="w-full min-w-[22rem] border-separate border-spacing-y-1 text-sm">
            <thead>
              <tr>
                <th class="w-28 text-left text-xs font-medium text-muted" />
                <th v-for="p in ordered" :key="p.id" class="px-1 pb-1 text-center">
                  <Avatar :src="p.avatarUrl" :name="nameOf(p)" :size="24" class="mx-auto" />
                  <div class="mx-auto mt-0.5 max-w-16 truncate text-[11px] font-normal text-muted" :title="nameOf(p)">{{ nameOf(p) }}</div>
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="g in genres" :key="g.name">
                <td class="truncate pr-2 text-sm">{{ g.name }}</td>
                <td v-for="(s, i) in g.shares" :key="i" class="px-0.5 text-center">
                  <div class="rounded-md py-1 text-xs tabular-nums" :style="{ background: `color-mix(in srgb, var(--accent) ${Math.round((s / matrixMax) * 55)}%, transparent)` }">
                    {{ Math.round(s * 100) }}%
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </Panel>

      <Panel :title="$t('group.disagree')">
        <ul v-if="cmp.disagreements.length" class="divide-y divide-border">
          <li v-for="d in cmp.disagreements" :key="d.film.id" class="py-2.5 text-sm first:pt-0">
            <div class="flex items-center justify-between gap-3">
              <span class="min-w-0 truncate font-medium">{{ d.film.title }} <span class="font-normal text-muted">{{ d.film.year }}</span></span>
              <FilmLinks :film="d.film" />
            </div>
            <div class="mt-0.5 text-xs text-muted">{{ d.ratings.map((r) => `${r.name}: ${r.rating}★`).join(" · ") }}</div>
          </li>
        </ul>
        <p v-else class="help">{{ $t("group.noDisagree") }}</p>
      </Panel>
    </div>
  </div>
</template>
