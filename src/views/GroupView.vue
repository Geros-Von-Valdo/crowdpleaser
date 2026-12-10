<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { RouterLink } from "vue-router";
import { api, errorText, SETTINGS } from "../api";
import { usePaging } from "../composables/usePaging";
import { POOL, useGenreBoard } from "../composables/useGenreBoard";
import { useLazyPosters } from "../composables/useLazyPosters";
import { matchLevel, meanParts } from "../lib/match";
import { displayName } from "../lib/profile";
import { DEFAULT_CONFIG } from "../lib/recommend";
import { useProfilesStore } from "../stores/profiles";
import { usePostersStore } from "../stores/posters";
import { useSelectionStore } from "../stores/selection";
import { useUiStore } from "../stores/ui";
import type { Comparison, Recommendation, RecommendConfig } from "../types";
import Avatar from "../components/Avatar.vue";
import AvatarStack from "../components/AvatarStack.vue";
import EmptyState from "../components/EmptyState.vue";
import FilmCard from "../components/FilmCard.vue";
import GenreFilter from "../components/GenreFilter.vue";
import GroupOverview from "../components/GroupOverview.vue";
import Icon from "../components/Icon.vue";
import InfoTip from "../components/InfoTip.vue";
import MatchBreakdown from "../components/MatchBreakdown.vue";
import MatchRing from "../components/MatchRing.vue";
import OverlapList from "../components/OverlapList.vue";
import PageHeader from "../components/PageHeader.vue";
import CliqueHighlights from "../components/CliqueHighlights.vue";
import { cliques, combinations, MAX_CLIQUES } from "../lib/cliques";
import Pager from "../components/Pager.vue";
import Panel from "../components/Panel.vue";
import RecommendSettingsModal from "../components/RecommendSettingsModal.vue";
import BracketModal from "../components/BracketModal.vue";
import ShareModal from "../components/ShareModal.vue";
import Tabs from "../components/Tabs.vue";

const profiles = useProfilesStore();
const posters = usePostersStore();
const selection = useSelectionStore();
const ui = useUiStore();

// quem participa vem dos checkboxes da barra lateral
const selected = computed(() => selection.activeIds);
const n = computed(() => selected.value.length);
const config = ref<RecommendConfig>({ ...DEFAULT_CONFIG });
const tab = ref<"resumo" | "assistir" | "comum" | "panelinhas">("resumo");
/** "O que assistir": todas as sugestões ou só as que ninguém do grupo viu */
const onlyUnseen = ref(false);
const showConfig = ref(false);
const shareOpen = ref(false);

const rec = ref<Recommendation | null>(null);
const cmp = ref<Comparison | null>(null);
const error = ref<string | null>(null);
const loading = ref(false);
const posterError = ref<string | null>(null);

onMounted(async () => {
  await Promise.all([profiles.init(), posters.init()]);
  try {
    const saved = await api.getSetting(SETTINGS.recommenderConfig);
    if (saved) config.value = { ...DEFAULT_CONFIG, ...JSON.parse(saved), limit: DEFAULT_CONFIG.limit };
  } catch {
    /* config inválida salva: usa o padrão */
  }
  run();
});

// recalcula (com uma pequena espera) quando o grupo ou os parâmetros mudam
let timer: ReturnType<typeof setTimeout> | undefined;
watch(
  [selected, config],
  () => {
    clearTimeout(timer);
    timer = setTimeout(run, 250);
  },
  { deep: true },
);

// cada cálculo recebe um número; só o mais recente pode atualizar a tela
let latest = 0;

async function run() {
  const mine = ++latest;
  error.value = null;
  if (selected.value.length === 0) {
    rec.value = null;
    cmp.value = null;
    loading.value = false;
    return;
  }
  loading.value = true;
  try {
    const result = await api.analyzeGroup(selected.value, { ...config.value, limit: POOL });
    if (mine !== latest) return; // o grupo ou os parâmetros mudaram enquanto calculava
    rec.value = result.recommendation;
    cmp.value = result.comparison;
    api.setSetting(SETTINGS.recommenderConfig, JSON.stringify(config.value)).catch(() => {});
  } catch (e) {
    if (mine === latest) error.value = errorText(e);
  } finally {
    if (mine === latest) loading.value = false;
  }
}

const nameOf = (id: number) => cmp.value?.profiles.find((p) => p.id === id)?.name ?? String(id);

const pool = computed(() => (onlyUnseen.value ? rec.value?.unseen : rec.value?.candidates) ?? []);
const { genre, options: genreOptions, list } = useGenreBoard(pool);
const bracketOpen = ref(false);
const pairsByMatch = computed(() => [...(cmp.value?.pairs ?? [])].sort((x, y) => y.matchPct - x.matchPct));
const bestPair = computed(() => pairsByMatch.value[0] ?? null);
const lowestPair = computed(() => (pairsByMatch.value.length > 1 ? pairsByMatch.value[pairsByMatch.value.length - 1] : null));
const members = computed(() => selection.activeProfiles.map((p) => ({ name: displayName(p), avatarUrl: p.avatarUrl })));
const { page, pageSize, pages, paged, offset } = usePaging(list);
watch([tab, genre, onlyUnseen], () => (page.value = 1));
// os pôsteres das sugestões chegam um a um, conforme são buscados
useLazyPosters(paged, () => [rec.value?.candidates, rec.value?.unseen], (e) => (posterError.value = e));

const allTabs = [
  { id: "resumo", label: "group.tabs.overview" },
  { id: "assistir", label: "group.tabs.watch" },
  { id: "comum", label: "group.tabs.common" },
  { id: "panelinhas", label: "group.tabs.cliques" },
] as const;
// com 2 pessoas só existe uma panelinha: a aba some
const tabs = computed(() => allTabs.filter((t) => t.id !== "panelinhas" || n.value > 2));
const profileOf = (id: number) => selection.activeProfiles.find((p) => p.id === id);
const avatarOf = (id: number) => profileOf(id)?.avatarUrl ?? null;
watch(tabs, (t) => {
  if (!t.some((x) => x.id === tab.value)) tab.value = "resumo";
});
// panelinhas: tamanho de 2 até quantas pessoas estão marcadas
const { t } = useI18n();
const cliqueSize = ref(2);
watch(n, (v) => (cliqueSize.value = Math.min(Math.max(2, cliqueSize.value), Math.max(2, v))));
const ids = computed(() => cmp.value?.profiles.map((p) => p.id) ?? []);
const pairGroups = computed(() => cliques(cmp.value?.pairs ?? [], ids.value, 2));
const tooMany = computed(() => combinations(ids.value.length, cliqueSize.value) > MAX_CLIQUES);
const groupsOfSize = computed(() => (tab.value === "panelinhas" ? cliques(cmp.value?.pairs ?? [], ids.value, cliqueSize.value) : []));
const sizeLabel = (k: number) => t(k <= 5 ? `match.sizes.${k}` : "match.sizes.n", { n: k });
const parts = computed(() => (cmp.value ? meanParts(cmp.value.pairs.map((p) => p.matchParts)) : null));
</script>

<template>
  <section>
    <PageHeader :title="$t('group.title')">
      <button v-if="list.length" class="btn btn-secondary" aria-haspopup="dialog" @click="shareOpen = true">
        <Icon name="image" :size="16" />{{ $t("share.button") }}
      </button>
    </PageHeader>

    <EmptyState v-if="!profiles.profiles.length" icon="group" :title="$t('group.addFirst')" :text="$t('group.addFirstText')">
      <RouterLink to="/perfis" class="btn btn-primary">{{ $t("group.goProfiles") }}</RouterLink>
    </EmptyState>

    <template v-else>
      <!-- participantes (definidos na barra lateral) -->
      <div class="-mt-2 flex flex-wrap items-center gap-2">
        <span
          v-for="p in selection.activeProfiles"
          :key="p.id"
          class="flex min-w-0 max-w-56 items-center gap-2 rounded-full border border-border bg-surface py-1 pl-1 pr-3 text-sm"
          :title="displayName(p)"
        >
          <Avatar :src="p.avatarUrl" :name="displayName(p)" :size="22" /><span class="truncate">{{ displayName(p) }}</span>
        </span>
        <InfoTip :text="$t('group.membersHint')" />
      </div>

      <EmptyState v-if="n < 2" class="mt-5" icon="users" :title="$t('group.needTwo')" :text="$t('group.needTwoText')" />

      <template v-else>
        <!-- métrica principal -->
        <div v-if="cmp && cmp.groupMatch !== null" class="card mt-5 flex flex-wrap items-center gap-x-8 gap-y-5 p-5 sm:p-6">
          <MatchRing :value="cmp.groupMatch" :size="116" :label="$t('match.title')" />
          <div class="min-w-0 flex-1 basis-56">
            <div class="text-xs font-medium uppercase tracking-wide text-muted">{{ n === 2 ? $t("match.pair") : $t("match.group") }}</div>
            <div class="mt-1 flex items-center gap-2 text-2xl font-semibold tracking-tight">
              {{ $t(`match.verdict.${matchLevel(cmp.groupMatch)}`) }}
              <InfoTip :text="$t('match.how')" :size="15" />
            </div>
            <div v-if="n > 2 && bestPair" class="mt-3 flex flex-wrap gap-2">
              <span class="chip" :title="`${$t('match.best')}: ${nameOf(bestPair.a)} × ${nameOf(bestPair.b)}`">
                <Icon name="trendUp" :size="13" class="text-ok" />
                <AvatarStack :people="[{ name: nameOf(bestPair.a), avatarUrl: avatarOf(bestPair.a) }, { name: nameOf(bestPair.b), avatarUrl: avatarOf(bestPair.b) }]" :size="16" />
                <span class="tabular-nums">{{ bestPair.matchPct }}%</span>
              </span>
              <span v-if="lowestPair" class="chip" :title="`${$t('match.lowest')}: ${nameOf(lowestPair.a)} × ${nameOf(lowestPair.b)}`">
                <Icon name="trendDown" :size="13" class="text-danger" />
                <AvatarStack :people="[{ name: nameOf(lowestPair.a), avatarUrl: avatarOf(lowestPair.a) }, { name: nameOf(lowestPair.b), avatarUrl: avatarOf(lowestPair.b) }]" :size="16" />
                <span class="tabular-nums">{{ lowestPair.matchPct }}%</span>
              </span>
            </div>
          </div>
          <div v-if="parts" class="w-full sm:w-60"><MatchBreakdown :parts="parts" /></div>
        </div>

        <p v-if="rec && rec.missingDetails > 0" class="notice notice-info mt-4 flex flex-wrap items-center gap-x-2">
          <Icon name="info" :size="15" />
          {{ $t("group.missing", { count: rec.missingDetails }, rec.missingDetails) }}
          <button class="cursor-pointer font-medium text-accent underline-offset-2 hover:underline" aria-haspopup="dialog" @click="ui.dataOpen = true">{{ $t("group.downloadDetails") }}</button>
        </p>
        <p v-if="error" class="notice notice-danger mt-4" role="alert">{{ error }}</p>

        <Tabs v-model="tab" :tabs="tabs.map((x) => ({ id: x.id, label: $t(x.label) }))" class="mt-5" />

        <div v-if="tab === 'resumo' && cmp" class="mt-4 space-y-4">
          <!-- grupo: as duplas que mais combinam e as mais discrepantes -->
          <CliqueHighlights v-if="n > 2" :groups="pairGroups" :name-of="nameOf" :avatar-of="avatarOf" :limit="3" />
          <GroupOverview :cmp="cmp" :people="selection.activeProfiles" />
        </div>

        <!-- o que assistir -->
        <div v-else-if="tab === 'assistir'" class="mt-4 space-y-3">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div role="radiogroup" class="inline-flex rounded-md border border-border bg-surface p-0.5 text-sm">
              <button
                v-for="opt in [
                  { v: false, label: $t('group.all'), n: rec?.candidates.length ?? 0 },
                  { v: true, label: $t('group.unseenOnly'), n: rec?.unseen.length ?? 0 },
                ]"
                :key="String(opt.v)"
                role="radio"
                :aria-checked="onlyUnseen === opt.v"
                class="flex h-8 cursor-pointer items-center gap-2 rounded px-3 font-medium transition-colors"
                :class="onlyUnseen === opt.v ? 'bg-surface-2 text-text' : 'text-muted hover:text-text'"
                @click="onlyUnseen = opt.v"
              >
                {{ opt.label }}
              </button>
            </div>
            <button class="btn btn-secondary btn-sm" aria-haspopup="dialog" :disabled="list.length < 4" :title="$t('bracket.openHint')" @click="bracketOpen = true">
              <Icon name="trophy" :size="15" />{{ $t("bracket.open") }}
            </button>
            <button class="btn btn-secondary btn-sm" aria-haspopup="dialog" @click="showConfig = true">
              <Icon name="sliders" :size="15" />{{ $t("group.settings") }}
            </button>
          </div>
          <GenreFilter v-model="genre" :options="genreOptions" />
          <Pager v-if="list.length" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <FilmCard v-for="(f, i) in paged" :key="f.id" :film="f" :rank="offset + i + 1" :people="members" />
          <Pager v-if="list.length > pageSize" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <EmptyState v-if="rec && !list.length" icon="film" :title="$t('group.nothing')" />
          <p v-if="posterError" class="text-xs text-muted">{{ $t("group.posterError", { error: posterError }) }}</p>
        </div>

        <!-- em comum -->
        <div v-else-if="tab === 'comum' && cmp" class="mt-4 grid gap-4 lg:grid-cols-2">
          <Panel :title="$t('group.watchedBy', { all: cmp.watchedByAll })">
            <OverlapList :items="cmp.watchedOverlap" :group-size="cmp.profiles.length" />
          </Panel>
          <Panel :title="$t('group.watchlistBy')">
            <OverlapList :items="cmp.watchlistOverlap" :group-size="cmp.profiles.length" />
          </Panel>
        </div>

        <!-- panelinhas: duplas, trios, quartetos… do tamanho escolhido no controle -->
        <div v-else-if="tab === 'panelinhas' && cmp" class="mt-4 space-y-4">
          <div class="card flex flex-wrap items-center gap-x-5 gap-y-2 p-4">
            <label for="clique-size" class="text-sm font-medium">{{ $t("match.cliqueSize") }}</label>
            <input id="clique-size" v-model.number="cliqueSize" type="range" min="2" :max="n" step="1" class="min-w-40 flex-1 accent-[var(--accent)]" />
            <span class="min-w-28 text-right font-semibold">{{ sizeLabel(cliqueSize) }}</span>
          </div>
          <p v-if="tooMany" class="notice notice-info">{{ $t("match.tooMany") }}</p>
          <CliqueHighlights v-else :groups="groupsOfSize" :name-of="nameOf" :avatar-of="avatarOf" :limit="5" all />
        </div>

        <p v-if="loading" class="help mt-4">{{ $t("group.calculating") }}</p>
      </template>
    </template>

    <BracketModal :open="bracketOpen" :films="list" :people="members" @close="bracketOpen = false" />
    <RecommendSettingsModal v-model="config" :open="showConfig" :members="n" @close="showConfig = false" />
    <ShareModal :open="shareOpen" :people="members" :match="cmp?.groupMatch ?? null" :films="list" @close="shareOpen = false" />
  </section>
</template>
