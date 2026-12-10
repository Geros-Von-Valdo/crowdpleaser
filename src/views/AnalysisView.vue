<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { RouterLink } from "vue-router";
import { api, errorText } from "../api";
import { fmtStars } from "../lib/format";
import { readLocalJson, STORAGE_KEYS, writeLocal } from "../lib/storage";
import { useImdbStore } from "../stores/imdb";
import { useProfilesStore } from "../stores/profiles";
import { useUiStore } from "../stores/ui";
import type { CountStat, Stats } from "../types";
import BarList, { type BarItem } from "../components/BarList.vue";
import EmptyState from "../components/EmptyState.vue";
import InfoTip from "../components/InfoTip.vue";
import PageHeader from "../components/PageHeader.vue";
import Panel from "../components/Panel.vue";
import PersonPicker from "../components/PersonPicker.vue";
import Icon from "../components/Icon.vue";
import StatCard from "../components/StatCard.vue";
import TasteChart from "../components/TasteChart.vue";
import UnitToggle, { type Unit } from "../components/UnitToggle.vue";
import SortToggle, { type SortMode } from "../components/SortToggle.vue";

const profiles = useProfilesStore();
const imdb = useImdbStore();
const ui = useUiStore();
const selectedId = ref<number | null>(null);
const stats = ref<Stats | null>(null);
const error = ref<string | null>(null);

onMounted(async () => {
  await profiles.init();
  ensureSelected();
});

// o perfil principal é o padrão
function ensureSelected() {
  if (profiles.ordered.some((p) => p.id === selectedId.value)) return;
  selectedId.value = profiles.ordered[0]?.id ?? null;
}
watch(() => profiles.ordered.map((p) => p.id).join(","), ensureSelected);

let latest = 0;
/** carregando outro perfil: os gráficos antigos ficam na tela (esmaecidos) até chegar o novo */
const loading = ref(false);
async function loadStats(clear: boolean) {
  const id = selectedId.value;
  const mine = ++latest;
  if (clear) stats.value = null;
  error.value = null;
  if (id === null) return;
  loading.value = true;
  try {
    const s = await api.profileStats(id);
    if (mine === latest) stats.value = s; // ignora a resposta de um perfil que já não está na tela
  } catch (e) {
    if (mine === latest) error.value = errorText(e);
  } finally {
    if (mine === latest) loading.value = false;
  }
}
// trocar de perfil não limpa a tela: sem isso a página encolhe e a rolagem volta para o topo
watch(selectedId, () => loadStats(false));
// terminou uma importação: recarrega sem piscar a tela
watch(
  () => imdb.progress.state,
  (s, old) => {
    if (old === "running" && s !== "running") loadStats(false);
  },
);

// Nº ou % e a ordem das barras: um controle só, no cabeçalho, lembrado neste computador.
// (Versões antigas guardavam um Nº/% por gráfico; vale o de gêneros.)
const saved = readLocalJson<{ unit?: Unit; sort?: SortMode; genres?: Unit }>(STORAGE_KEYS.statsUnits, {});
const unit = ref<Unit>(saved.unit ?? saved.genres ?? "count");
const sortMode = ref<SortMode>(saved.sort ?? "natural");
watch([unit, sortMode], ([u, o]) => writeLocal(STORAGE_KEYS.statsUnits, JSON.stringify({ unit: u, sort: o })));

/** maiores primeiro (empate: mantém a ordem natural) */
const ordered = <T extends { count: number }>(list: T[]): T[] =>
  sortMode.value === "top" ? [...list].sort((a, b) => b.count - a.count) : list;

const toBars = (list: CountStat[]): BarItem[] =>
  list.map((i) => ({ name: i.name, count: i.count, hint: i.avgRating === null ? undefined : fmtStars(i.avgRating) }));

const genres = computed(() => toBars(stats.value?.genres ?? []));
const directors = computed(() => toBars(stats.value?.directors ?? []));
const actors = computed(() => toBars(stats.value?.actors ?? []));
const decades = computed(() => ordered(toBars(stats.value?.decades ?? [])));
// "<80" → "< 80 min", "80-99" → "80–99 min", "150+" → "150+ min"
const runtimes = computed(() =>
  ordered(toBars(stats.value?.runtimes ?? []).map((b) => ({ ...b, name: b.name.replace("<", "< ").replace("-", "–") + " min" }))),
);
// notas: ordem natural = 5★ em cima
const ratings = computed<BarItem[]>(() =>
  ordered([...(stats.value?.ratings ?? [])].reverse().map((r) => ({ name: fmtRatingStars(r.stars), count: r.count }))),
);
const fmtRatingStars = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1)) + "★";
const runtimeTotal = computed(() => (stats.value?.runtimes ?? []).reduce((a, d) => a + d.count, 0));
// base de cada %: gêneros = assistidos com dados (um filme pode ter vários gêneros); décadas = assistidos com ano
const decadeTotal = computed(() => (stats.value?.decades ?? []).reduce((a, d) => a + d.count, 0));
/** nota mais dada (empate: a maior) */
const ratingMode = computed(() => {
  const r = stats.value?.ratings ?? [];
  return r.reduce((best, x) => (x.count >= (best?.count ?? -1) ? x : best), r[0])?.stars ?? null;
});
const hours = computed(() => Math.round((stats.value?.totals.totalRuntimeMinutes ?? 0) / 60));
const noDetails = computed(() => (stats.value?.genres.length ?? 0) === 0 && (stats.value?.totals.watched ?? 0) > 0);
</script>

<template>
  <section>
    <!-- cabeçalho fixo: o seletor de perfil acompanha a rolagem -->
    <div class="sticky top-0 z-20 -mx-4 -mt-6 bg-bg/90 px-4 pt-6 backdrop-blur sm:-mx-6 sm:px-6 lg:-mx-8 lg:-mt-8 lg:px-8 lg:pt-8">
      <PageHeader :title="$t('analysis.title')" class="!mb-0 pb-4">
        <div v-if="stats" class="flex items-center gap-2">
          <UnitToggle v-model="unit" />
          <SortToggle v-model="sortMode" />
        </div>
        <PersonPicker v-if="profiles.profiles.length" v-model="selectedId" :people="profiles.ordered" :main-id="profiles.mainId" :label="$t('analysis.person')" />
      </PageHeader>
    </div>

    <EmptyState
      v-if="!profiles.profiles.length"
      icon="chart"
      :title="$t('group.addFirst')"
      :text="$t('group.addFirstText')"
    >
      <RouterLink to="/perfis" class="btn btn-primary">{{ $t("group.goProfiles") }}</RouterLink>
    </EmptyState>

    <template v-else>
      <p v-if="error" class="notice notice-danger mt-4" role="alert">{{ error }}</p>

      <template v-if="stats">
        <div v-if="stats.totals.pendingDetails > 0" class="notice notice-info mt-1 flex flex-wrap items-center gap-x-3 gap-y-2">
          <span class="flex items-center gap-2">
            <Icon name="info" :size="15" />
            {{ $t("analysis.pending", { count: stats.totals.pendingDetails }, stats.totals.pendingDetails) }}
          </span>
          <span class="ml-auto flex gap-2">
            <button class="btn btn-secondary btn-sm" aria-haspopup="dialog" @click="ui.showMissing(selectedId)">
              <Icon name="eye" :size="14" />{{ $t("analysis.seeMissing") }}
            </button>
            <button class="btn btn-primary btn-sm" aria-haspopup="dialog" @click="ui.dataOpen = true">
              <Icon name="download" :size="14" />{{ $t("analysis.importLink") }}
            </button>
          </span>
        </div>

        <div class="kpi-grid mt-4">
          <StatCard :label="$t('analysis.watched')" :value="stats.totals.watched" />
          <StatCard :label="$t('analysis.watchlist')" :value="stats.totals.watchlist" />
          <StatCard
            :label="$t('analysis.avg')"
            :value="fmtStars(stats.totals.avgRating)"
            :hint="$t('analysis.ratedCount', { count: stats.totals.rated })"
          />
          <StatCard :label="$t('analysis.liked')" :value="stats.totals.liked" />
          <StatCard :label="$t('analysis.time')" :value="hours + ' h'" :info="$t('analysis.timeHint')" />
        </div>

        <p v-if="noDetails" class="help mt-5">{{ $t("analysis.chartsLater") }}</p>

        <div class="mt-5 grid gap-4 transition-opacity xl:grid-cols-2" :class="loading ? 'opacity-60' : ''" :aria-busy="loading">
          <Panel :title="$t('analysis.genres')">
            <template v-if="unit === 'pct'" #actions>
              <InfoTip :text="$t('analysis.genresPct', { n: stats.totals.detailed })" />
            </template>
            <BarList :items="genres" color="var(--chart-1)" :unit="unit" :total="stats.totals.detailed" />
          </Panel>

          <Panel :title="$t('analysis.ratings')">
            <template v-if="stats.totals.rated">
              <BarList :items="ratings" color="var(--chart-2)" :unit="unit" :total="stats.totals.rated" />
              <p class="mt-3 border-t border-border pt-3 text-sm text-muted">
                {{ $t("analysis.ratingsSummary", { avg: (stats.totals.avgRating ?? 0).toFixed(2), mode: ratingMode, n: stats.totals.rated }) }}
              </p>
            </template>
            <p v-else class="help">{{ $t("analysis.noRated") }}</p>
          </Panel>

          <Panel :title="$t('analysis.directors')"><BarList :items="directors" color="var(--chart-3)" /></Panel>

          <Panel :title="$t('analysis.actors')">
            <template #actions><InfoTip :text="$t('analysis.actorsHint')" /></template>
            <BarList :items="actors" color="var(--chart-4)" :empty="stats.totals.withoutCast ? $t('analysis.actorsPending') : undefined" />
            <p v-if="actors.length && stats.totals.withoutCast" class="help mt-3">
              {{ $t("analysis.actorsPartial", { n: stats.totals.withoutCast }, stats.totals.withoutCast) }}
            </p>
            <button v-if="stats.totals.withoutCast && !imdb.running" class="btn btn-secondary btn-sm mt-3" @click="imdb.start()">
              <Icon name="download" :size="14" />{{ $t("analysis.actorsImport") }}
            </button>
          </Panel>

          <Panel :title="$t('analysis.decades')">
            <BarList :items="decades" color="var(--chart-5)" :unit="unit" :total="decadeTotal" />
          </Panel>

          <Panel :title="$t('analysis.runtimes')">
            <BarList :items="runtimes" color="var(--chart-6)" :unit="unit" :total="runtimeTotal" />
          </Panel>

          <Panel :title="$t('taste.title')" class="xl:col-span-2">
            <template #actions><InfoTip :text="$t('taste.help')" /></template>
            <TasteChart :taste="stats.taste" />
          </Panel>
        </div>
      </template>
    </template>
  </section>
</template>
