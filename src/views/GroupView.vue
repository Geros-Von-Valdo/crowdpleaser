<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { RouterLink } from "vue-router";
import { useProfilesStore } from "../stores/profiles";
import { useEnrichStore } from "../stores/enrich";
import { useSelectionStore } from "../stores/selection";
import { usePaging } from "../paging";
import { POOL, TOP, useGenreBoard, useLazyPosters } from "../genreBoard";
import GenreFilter from "../components/GenreFilter.vue";
import Pager from "../components/Pager.vue";
import {
  DEFAULT_CONFIG,
  type Comparison,
  type Recommendation,
  type RecommendConfig,
} from "../types";
import FilmCard from "../components/FilmCard.vue";
import FilmLinks from "../components/FilmLinks.vue";
import Avatar from "../components/Avatar.vue";
import EmptyState from "../components/EmptyState.vue";
import Icon from "../components/Icon.vue";
import PageHeader from "../components/PageHeader.vue";
import Modal from "../components/Modal.vue";
import Tabs from "../components/Tabs.vue";
import Panel from "../components/Panel.vue";
import MatchRing from "../components/MatchRing.vue";
import MatchBreakdown from "../components/MatchBreakdown.vue";
import GroupOverview from "../components/GroupOverview.vue";
import ShareModal from "../components/ShareModal.vue";
import { matchLevel, meanParts } from "../match";

const SETTING_KEY = "recommender_config";

const profiles = useProfilesStore();
const enrich = useEnrichStore();
const selection = useSelectionStore();

// quem participa vem dos checkboxes da barra lateral
const selected = computed(() => selection.activeIds);
const config = ref<RecommendConfig>({ ...DEFAULT_CONFIG });
const excludedText = ref("");
const tab = ref<"resumo" | "sugestoes" | "ninguem" | "intersecoes" | "compat">("resumo");
const showConfig = ref(false);
const shareOpen = ref(false);

const rec = ref<Recommendation | null>(null);
const cmp = ref<Comparison | null>(null);
const error = ref<string | null>(null);
const loading = ref(false);
const posterError = ref<string | null>(null);
let unlistenPoster: UnlistenFn | null = null;

onUnmounted(() => unlistenPoster?.());

onMounted(async () => {
  // os pôsteres das sugestões chegam um a um, conforme são buscados
  unlistenPoster = await listen<{ filmId: number; url: string | null }>("poster-ready", (e) => {
    for (const list of [rec.value?.candidates, rec.value?.unseen]) {
      for (const f of list ?? []) if (f.id === e.payload.filmId) f.posterUrl = e.payload.url;
    }
  });
  await Promise.all([profiles.init(), enrich.init()]);
  try {
    const saved = await invoke<string | null>("get_setting", { key: SETTING_KEY });
    if (saved) config.value = { ...DEFAULT_CONFIG, ...JSON.parse(saved), limit: DEFAULT_CONFIG.limit };
  } catch {
    /* config inválida salva: usa o padrão */
  }
  excludedText.value = config.value.excludedGenres.join(", ");
  run();
});

const n = computed(() => selected.value.length);

let timer: ReturnType<typeof setTimeout> | undefined;
watch(
  [selected, config, excludedText],
  () => {
    config.value.excludedGenres = excludedText.value
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    clearTimeout(timer);
    timer = setTimeout(run, 250);
  },
  { deep: true },
);

async function run() {
  error.value = null;
  if (selected.value.length === 0) {
    rec.value = null;
    cmp.value = null;
    return;
  }
  loading.value = true;
  try {
    const [r, c] = await Promise.all([
      invoke<Recommendation>("recommend_group", { ids: selected.value, config: { ...config.value, limit: POOL } }),
      invoke<Comparison>("compare_profiles", { ids: selected.value }),
    ]);
    rec.value = r;
    cmp.value = c;
    invoke("set_setting", { key: SETTING_KEY, value: JSON.stringify(config.value) }).catch(() => {});
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
}

function preset(kind: "equilibrado" | "consenso" | "descoberta") {
  const base = { ...DEFAULT_CONFIG, limit: config.value.limit, excludedGenres: config.value.excludedGenres };
  if (kind === "consenso") {
    config.value = {
      ...base,
      maxSeen: 0,
      minWatchlist: Math.max(1, Math.ceil(n.value * 0.75)),
      weightWatchlist: 0.6,
      weightGenre: 0.25,
      weightRating: 0.1,
      weightDirector: 0.05,
      genreMode: "min",
    };
  } else if (kind === "descoberta") {
    config.value = {
      ...base,
      maxSeen: Math.max(1, Math.floor(n.value / 2)),
      weightWatchlist: 0.15,
      weightGenre: 0.4,
      weightRating: 0.3,
      weightDirector: 0.15,
      seenPenalty: 0.1,
      genreMode: "majority",
    };
  } else {
    config.value = base;
  }
}

const nameOf = (id: number) => cmp.value?.profiles.find((p) => p.id === id)?.name ?? String(id);
const pct = (x: number | null) => (x === null ? "—" : Math.round(x * 100) + "%");

const pool = computed(() => (tab.value === "ninguem" ? rec.value?.unseen : rec.value?.candidates) ?? []);
const { genre, options: genreOptions, list } = useGenreBoard(pool);
const pairsByMatch = computed(() => [...(cmp.value?.pairs ?? [])].sort((x, y) => y.matchPct - x.matchPct));
const bestPair = computed(() => pairsByMatch.value[0] ?? null);
const lowestPair = computed(() => (pairsByMatch.value.length > 1 ? pairsByMatch.value[pairsByMatch.value.length - 1] : null));
const members = computed(() => selection.activeProfiles.map((p) => ({ name: p.displayName ?? p.username, avatarUrl: p.avatarUrl })));
const { page, pageSize, pages, paged, offset } = usePaging(list);
watch([tab, genre], () => (page.value = 1));
useLazyPosters(paged, (e) => (posterError.value = e));

const weightFields = [
  { key: "weightWatchlist", label: "group.wWatchlist" },
  { key: "weightGenre", label: "group.wGenre" },
  { key: "weightRating", label: "group.wRating" },
  { key: "weightDirector", label: "group.wDirector" },
  { key: "seenPenalty", label: "group.wSeen" },
] as const;

const allTabs = [
  { id: "resumo", label: "group.tabs.overview" },
  { id: "sugestoes", label: "group.tabs.suggestions" },
  { id: "ninguem", label: "group.tabs.unseen" },
  { id: "intersecoes", label: "group.tabs.overlaps" },
  { id: "compat", label: "group.tabs.compat" },
] as const;
// com 2 pessoas o ranking de duplas teria uma linha só: a aba some
const tabs = computed(() => allTabs.filter((t) => t.id !== "compat" || n.value > 2));
watch(tabs, (t) => {
  if (!t.some((x) => x.id === tab.value)) tab.value = "resumo";
});
const parts = computed(() => (cmp.value ? meanParts(cmp.value.pairs.map((p) => p.matchParts)) : null));
</script>

<template>
  <section>
    <PageHeader :title="$t('group.title')" :description="$t('group.description')">
      <button v-if="list.length" class="btn btn-secondary" aria-haspopup="dialog" @click="shareOpen = true">
        <Icon name="image" :size="16" />{{ $t("share.button") }}
      </button>
      <button
        v-if="tab === 'sugestoes' || tab === 'ninguem'"
        class="btn btn-secondary"
        aria-haspopup="dialog"
        @click="showConfig = true"
      >
        <Icon name="sliders" :size="16" />{{ $t("group.settings") }}
      </button>
    </PageHeader>

    <EmptyState v-if="!profiles.profiles.length" icon="group" :title="$t('group.addFirst')" :text="$t('group.addFirstText')">
      <RouterLink to="/perfis" class="btn btn-primary">{{ $t("group.goProfiles") }}</RouterLink>
    </EmptyState>

    <template v-else>
      <!-- participantes (definidos na barra lateral) -->
      <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
        <span class="text-sm font-medium">{{ $t("group.members") }}</span>
        <ul class="flex flex-wrap gap-2">
          <li v-for="p in selection.activeProfiles" :key="p.id" class="flex items-center gap-2 rounded-full border border-border bg-surface py-1 pl-1 pr-3 text-sm">
            <Avatar :src="p.avatarUrl" :name="p.displayName ?? p.username" :size="24" />
            {{ p.displayName ?? p.username }}
          </li>
        </ul>
        <span class="text-xs text-muted">{{ $t("group.membersHint") }}</span>
      </div>

      <EmptyState v-if="n < 2" class="mt-5" icon="users" :title="$t('group.needTwo')" :text="$t('group.needTwoText')" />

      <template v-else>
        <!-- métrica principal -->
        <div v-if="cmp && cmp.groupMatch !== null" class="card mt-5 flex flex-wrap items-center gap-x-8 gap-y-4 p-5 sm:p-6">
          <MatchRing :value="cmp.groupMatch" :size="120" :label="$t('match.title')" />
          <div class="min-w-0 flex-1 basis-60">
            <div v-if="n === 2 && bestPair" class="flex items-center gap-2 text-sm text-muted">
              <template v-for="(p, i) in selection.activeProfiles" :key="p.id">
                <span v-if="i" aria-hidden="true">×</span>
                <Avatar :src="p.avatarUrl" :name="p.displayName ?? p.username" :size="22" />{{ p.displayName ?? p.username }}
              </template>
            </div>
            <div v-else class="text-sm text-muted">{{ $t("match.group") }}</div>
            <div class="mt-0.5 text-2xl font-semibold tracking-tight">{{ $t(`match.verdict.${matchLevel(cmp.groupMatch)}`) }}</div>
            <p v-if="n === 2" class="help mt-1 max-w-md">{{ $t("match.how") }}</p>
            <p v-else-if="bestPair" class="help mt-1">
              {{ $t("match.best") }}: <span class="font-medium text-text">{{ nameOf(bestPair.a) }} × {{ nameOf(bestPair.b) }}</span> ({{ bestPair.matchPct }}%)
              <template v-if="lowestPair"> · {{ $t("match.lowest") }}: <span class="font-medium text-text">{{ nameOf(lowestPair.a) }} × {{ nameOf(lowestPair.b) }}</span> ({{ lowestPair.matchPct }}%)</template>
            </p>
          </div>
          <div v-if="parts" class="w-full sm:w-64"><MatchBreakdown :parts="parts" /></div>
        </div>

        <p v-if="rec && rec.missingDetails > 0" class="notice notice-info mt-4">
          {{ $t("group.missing", { count: rec.missingDetails }, rec.missingDetails) }}
          <RouterLink to="/perfis" class="font-medium text-accent underline-offset-2 hover:underline">{{ $t("group.downloadDetails") }}</RouterLink>
          {{ $t("group.moreAccurate") }}
        </p>
        <p v-if="error" class="notice notice-danger mt-4" role="alert">{{ error }}</p>
        <p v-if="posterError" class="mt-4 text-xs text-muted">{{ $t("group.posterError", { error: posterError }) }}</p>

        <Tabs v-model="tab" :tabs="tabs.map((x) => ({ id: x.id, label: $t(x.label) }))" class="mt-5" />

        <GroupOverview v-if="tab === 'resumo' && cmp" class="mt-4" :cmp="cmp" :people="selection.activeProfiles" />

        <!-- parâmetros (modal) -->
        <Modal :open="showConfig" :title="$t('group.settingsTitle')" size="lg" @close="showConfig = false">
          <div class="mb-5 flex flex-wrap items-center gap-2">
            <span class="mr-1 text-sm text-muted">{{ $t("group.presets") }}</span>
            <button class="btn btn-secondary btn-sm" @click="preset('equilibrado')">{{ $t("group.balanced") }}</button>
            <button class="btn btn-secondary btn-sm" @click="preset('consenso')">{{ $t("group.consensus") }}</button>
            <button class="btn btn-secondary btn-sm" @click="preset('descoberta')">{{ $t("group.discovery") }}</button>
          </div>

          <div class="grid gap-x-8 gap-y-6 lg:grid-cols-2">
            <fieldset class="space-y-4">
              <legend class="mb-3 text-sm font-semibold">{{ $t("group.filters") }}</legend>
              <label class="block text-sm">
                <span class="text-muted">{{ $t("group.maxSeen", { n: config.maxSeen }) }}</span>
                <input v-model.number="config.maxSeen" type="range" min="0" :max="Math.max(1, n)" class="mt-1.5 w-full accent-[var(--accent)]" />
              </label>
              <label class="block text-sm">
                <span class="text-muted">{{ $t("group.minWatchlist", { n: config.minWatchlist }) }}</span>
                <input v-model.number="config.minWatchlist" type="range" min="1" :max="Math.max(1, n)" class="mt-1.5 w-full accent-[var(--accent)]" />
              </label>
              <div class="grid grid-cols-2 gap-3">
                <label class="block text-sm">
                  <span class="text-muted">{{ $t("group.yearRange") }}: {{ $t("group.from") }}</span>
                  <input v-model.number="config.yearMin" type="number" class="input mt-1.5" />
                </label>
                <label class="block text-sm">
                  <span class="text-muted">{{ $t("group.to") }}</span>
                  <input v-model.number="config.yearMax" type="number" class="input mt-1.5" />
                </label>
              </div>
              <label class="block text-sm">
                <span class="text-muted">{{ $t("group.maxRuntime") }}</span>
                <input v-model.number="config.maxRuntime" type="number" :placeholder="$t('group.noLimit')" class="input mt-1.5" />
              </label>
              <label class="block text-sm">
                <span class="text-muted">{{ $t("group.excluded") }}</span>
                <input v-model="excludedText" placeholder="Horror, Documentary" class="input mt-1.5" />
                <span class="mt-1 block text-xs text-muted">{{ $t("group.excludedHint") }}</span>
              </label>
            </fieldset>

            <fieldset class="space-y-4">
              <legend class="mb-3 text-sm font-semibold">{{ $t("group.weights") }}</legend>
              <label v-for="f in weightFields" :key="f.key" class="block text-sm">
                <span class="text-muted">{{ $t(f.label) }}: <b class="font-semibold text-text tabular-nums">{{ config[f.key].toFixed(2) }}</b></span>
                <input v-model.number="config[f.key]" type="range" min="0" max="1" step="0.05" class="mt-1.5 w-full accent-[var(--accent)]" />
              </label>
              <label class="block text-sm">
                <span class="text-muted">{{ $t("group.genreMode") }}</span>
                <select v-model="config.genreMode" class="input mt-1.5">
                  <option value="mean">{{ $t("group.modeMean") }}</option>
                  <option value="min">{{ $t("group.modeMin") }}</option>
                  <option value="majority">{{ $t("group.modeMajority") }}</option>
                </select>
              </label>
              <label class="flex items-start gap-2 text-sm">
                <input v-model="config.useRatings" type="checkbox" class="mt-0.5 h-4 w-4 accent-[var(--accent)]" />
                <span class="text-muted">{{ $t("group.useRatings") }}</span>
              </label>
            </fieldset>
          </div>
                  <template #footer>
            <button class="btn btn-ghost" @click="preset('equilibrado')">{{ $t("group.reset") }}</button>
            <button class="btn btn-primary" @click="showConfig = false">{{ $t("common.apply") }}</button>
          </template>
        </Modal>

        <!-- recomendações -->
        <div v-if="tab === 'sugestoes' || tab === 'ninguem'" class="mt-4 space-y-3">
          <p v-if="rec" class="text-sm text-muted">
            {{ $t("group.poolSize", { count: rec.poolSize }) }}<template v-if="tab === 'ninguem'">{{ $t("group.onlyUnseen") }}</template>.
          </p>
          <GenreFilter v-model="genre" :options="genreOptions" />
          <p v-if="genre" class="text-sm font-medium">{{ $t("genres.top", { n: Math.min(TOP, list.length), genre }) }}</p>
          <Pager v-if="list.length" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <FilmCard v-for="(f, i) in paged" :key="f.id" :film="f" :rank="offset + i + 1" />
          <Pager v-if="list.length > pageSize" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <EmptyState v-if="rec && !list.length" icon="film" :title="$t('group.nothing')" />
        </div>

        <!-- interseções -->
        <div v-else-if="tab === 'intersecoes' && cmp" class="mt-4 grid gap-4 lg:grid-cols-2">
          <Panel :title="$t('group.watchedBy', { all: cmp.watchedByAll })">
            <ul v-if="cmp.watchedOverlap.length" class="divide-y divide-border">
              <li v-for="o in cmp.watchedOverlap.slice(0, 30)" :key="o.film.id" class="flex items-center justify-between gap-3 py-2 text-sm first:pt-0">
                <span class="min-w-0 truncate">{{ o.film.title }} <span class="text-muted">{{ o.film.year }}</span></span>
                <span class="flex shrink-0 items-center gap-3">
                  <FilmLinks :film="o.film" />
                  <span class="w-10 text-right text-xs tabular-nums text-muted" :title="o.members.join(', ')">{{ o.count }}/{{ cmp.profiles.length }}</span>
                </span>
              </li>
            </ul>
            <p v-else class="help">{{ $t("group.noneInCommon") }}</p>
          </Panel>
          <Panel :title="$t('group.watchlistBy')">
            <ul v-if="cmp.watchlistOverlap.length" class="divide-y divide-border">
              <li v-for="o in cmp.watchlistOverlap.slice(0, 30)" :key="o.film.id" class="flex items-center justify-between gap-3 py-2 text-sm first:pt-0">
                <span class="min-w-0 truncate">{{ o.film.title }} <span class="text-muted">{{ o.film.year }}</span></span>
                <span class="flex shrink-0 items-center gap-3">
                  <FilmLinks :film="o.film" />
                  <span class="w-10 text-right text-xs tabular-nums text-muted" :title="o.members.join(', ')">{{ o.count }}/{{ cmp.profiles.length }}</span>
                </span>
              </li>
            </ul>
            <p v-else class="help">{{ $t("group.noneInCommon") }}</p>
          </Panel>
        </div>

        <!-- compatibilidade -->
        <div v-else-if="tab === 'compat' && cmp" class="mt-4 space-y-4">
          <Panel :title="$t('match.ranking')" :description="$t('match.how')">
            <ul class="divide-y divide-border">
              <li v-for="p in pairsByMatch" :key="p.a + '-' + p.b" class="flex items-center gap-4 py-3 first:pt-0 last:pb-0">
                <div class="min-w-0 flex-1">
                  <div class="truncate font-medium">{{ nameOf(p.a) }} × {{ nameOf(p.b) }}</div>
                  <div class="mt-1.5 h-1.5 overflow-hidden rounded-full bg-surface-2">
                    <div class="h-full rounded-full bg-accent transition-[width] duration-500" :style="{ width: p.matchPct + '%' }" />
                  </div>
                  <div class="mt-1 text-xs text-muted">{{ $t("match.details", { shared: p.sharedWatched, genres: pct(p.genreSimilarity) }) }}</div>
                </div>
                <div class="w-16 shrink-0 text-right text-2xl font-semibold tabular-nums">{{ p.matchPct }}<span class="text-sm font-medium text-muted">%</span></div>
              </li>
            </ul>
          </Panel>
        </div>

        <p v-if="loading" class="help mt-4">{{ $t("group.calculating") }}</p>
      </template>
    </template>

    <ShareModal :open="shareOpen" :people="members" :match="cmp?.groupMatch ?? null" :films="list" @close="shareOpen = false" />
  </section>
</template>
