<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { RouterLink } from "vue-router";
import { api, errorText, SETTINGS } from "../api";
import { usePaging } from "../composables/usePaging";
import { POOL, useGenreBoard } from "../composables/useGenreBoard";
import { useLazyPosters } from "../composables/useLazyPosters";
import { posterAtWidth } from "../lib/posters";
import { displayName, shortName } from "../lib/profile";
import { DEFAULT_CONFIG } from "../lib/recommend";
import { FOCUS_LEVELS, pickPerson, pickWeighted, random, SPIN_EASE, wheelTarget, type Participant } from "../lib/roulette";
import { bezierAt, clack, fanfare, muted, tick } from "../lib/sound";
import { usePostersStore } from "../stores/posters";
import { useProfilesStore } from "../stores/profiles";
import { useRouletteStore } from "../stores/roulette";
import { useSelectionStore } from "../stores/selection";
import type { FilmLookup, Recommendation, RecommendConfig, Suggestion } from "../types";
import Avatar from "../components/Avatar.vue";
import EmptyState from "../components/EmptyState.vue";
import FilmCard from "../components/FilmCard.vue";
import FilmLinks from "../components/FilmLinks.vue";
import GenreFilter from "../components/GenreFilter.vue";
import Icon from "../components/Icon.vue";
import PageHeader from "../components/PageHeader.vue";
import Pager from "../components/Pager.vue";
import Panel from "../components/Panel.vue";
import RouletteWheel from "../components/RouletteWheel.vue";
import BracketModal from "../components/BracketModal.vue";

/**
 * Roleta em 3 passos: 1) gira a roda com quem está marcado na barra lateral + pessoas sem
 * Letterboxd; 2) sugestões do grupo priorizando o gosto de quem saiu (filtro por gênero, como no
 * Match); 3) consulta avulsa "alguém já viu?".
 */
const profiles = useProfilesStore();
const posters = usePostersStore();
const selection = useSelectionStore();
const r = useRouletteStore();

onMounted(async () => {
  await Promise.all([profiles.init(), posters.init()]);
  try {
    const saved = await api.getSetting(SETTINGS.recommenderConfig);
    if (saved) baseConfig.value = { ...DEFAULT_CONFIG, ...JSON.parse(saved) };
  } catch {
    /* config inválida salva: usa o padrão */
  }
  configReady.value = true;
});

// ---- quem está na roda ----
const people = computed<Participant[]>(() => [
  ...selection.activeProfiles.map((p) => ({ key: "p:" + p.id, name: displayName(p), avatarUrl: p.avatarUrl, profileId: p.id })),
  ...r.extras.map((name) => ({ key: "x:" + name, name, avatarUrl: null, profileId: null })),
]);
const ids = computed(() => selection.activeIds);
const winner = computed(() => people.value.find((p) => p.key === r.winner) ?? null);
const members = computed(() => selection.activeProfiles.map((p) => ({ name: displayName(p), avatarUrl: p.avatarUrl })));
watch(people, (list) => {
  if (r.winner && !list.some((p) => p.key === r.winner)) r.winner = null;
});

const newExtra = ref("");
function addExtra() {
  if (r.addExtra(newExtra.value)) newExtra.value = "";
}

// ---- giro ----
const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
const SPIN_MS = reduced ? 0 : 4500;
const spinning = ref(false);
async function spin() {
  const keys = people.value.map((p) => p.key);
  if (spinning.value || keys.length < 2) return;
  const picked = pickPerson(keys);
  if (picked === null) return;
  spinning.value = true;
  r.winner = null;
  const from = r.angle;
  const to = wheelTarget(from, keys.indexOf(picked), keys.length, 5, random() * 2 - 1);
  clack();
  r.angle = to;
  await ticksUntilStop(from, to, 360 / keys.length);
  spinning.value = false;
  r.winner = picked;
  fanfare();
}
/** Acompanha a roda (mesma curva do CSS) e faz um tique a cada fatia que passa pelo ponteiro. */
function ticksUntilStop(from: number, to: number, slice: number): Promise<void> {
  return new Promise((done) => {
    if (!SPIN_MS) return done();
    const start = performance.now();
    let last = Math.floor(from / slice);
    const frame = (now: number) => {
      const t = Math.min(1, (now - start) / SPIN_MS);
      const angle = from + (to - from) * bezierAt(t, ...SPIN_EASE);
      const cur = Math.floor(angle / slice);
      if (cur !== last) {
        last = cur;
        tick(0.6 + 0.4 * (1 - t));
      }
      if (t < 1) requestAnimationFrame(frame);
      else setTimeout(done, 150);
    };
    requestAnimationFrame(frame);
  });
}

/** direção da troca de passo: avançar desliza para a esquerda, voltar para a direita */
const stepDir = ref<"step-next" | "step-prev">("step-next");
function go(step: 1 | 2 | 3) {
  if (step === r.step) return;
  stepDir.value = step > r.step ? "step-next" : "step-prev";
  r.step = step;
}
/** depois da troca: se o topo dos passos ficou acima da tela, rola até ele (sem brigar com a animação) */
function revealStep() {
  const el = document.getElementById("roulette-step");
  if (el && el.getBoundingClientRect().top < 0) el.scrollIntoView({ block: "start", behavior: reduced ? "auto" : "smooth" });
}

// ---- passo 2: sugestões ----
const baseConfig = ref<RecommendConfig>({ ...DEFAULT_CONFIG });
const configReady = ref(false);
const rec = ref<Recommendation | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const posterError = ref<string | null>(null);
const focusId = computed(() => winner.value?.profileId ?? null);
const focusShare = computed(() => FOCUS_LEVELS.find((l) => l.id === r.focus)?.share ?? 0.6);
let latest = 0;
async function loadSuggestions() {
  const mine = ++latest;
  if (r.step !== 2 || !configReady.value || !ids.value.length) return;
  loading.value = true;
  error.value = null;
  try {
    const got = await api.rouletteSuggestions(ids.value, { ...baseConfig.value, limit: POOL, focus: focusId.value, focusShare: focusShare.value });
    if (mine === latest) rec.value = got;
  } catch (e) {
    if (mine === latest) error.value = errorText(e);
  } finally {
    if (mine === latest) loading.value = false;
  }
}
watch([() => r.step, ids, focusId, focusShare, configReady], loadSuggestions, { immediate: true });

const pool = computed(() => (r.unseenOnly ? rec.value?.unseen : rec.value?.candidates) ?? []);
const { genre, options: genreOptions, list } = useGenreBoard(pool);
const bracketOpen = ref(false);
const { page, pageSize, pages, paged, offset } = usePaging(list);
watch([genre, () => r.unseenOnly, focusId], () => (page.value = 1));
useLazyPosters(paged, () => [rec.value?.candidates, rec.value?.unseen, drawn.value ? [drawn.value] : []], (e) => (posterError.value = e));

/** "Sortear um destes": entre a lista na tela (gênero escolhido), mais chance para quem pontua mais. */
const drawn = ref<Suggestion | null>(null);
const drawnRank = computed(() => (drawn.value ? list.value.findIndex((f) => f.id === drawn.value!.id) + 1 : 0));
watch(list, (l) => {
  if (drawn.value && !l.some((f) => f.id === drawn.value!.id)) drawn.value = null;
});
function drawOne() {
  drawn.value = pickWeighted(list.value.map((film) => ({ film, weight: Math.max(1, film.score) ** 2 })))?.film ?? null;
}

// ---- passo 3: alguém já viu? ----
const query = ref("");
const results = ref<FilmLookup[]>([]);
const searched = ref(false);
let latestLookup = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
watch([query, ids], () => {
  clearTimeout(timer);
  timer = setTimeout(lookup, 200);
});
async function lookup() {
  const mine = ++latestLookup;
  const q = query.value.trim();
  if (!q || !ids.value.length) {
    results.value = [];
    searched.value = false;
    return;
  }
  try {
    const got = await api.lookupFilm(q, ids.value);
    if (mine === latestLookup) {
      results.value = got;
      searched.value = true;
    }
  } catch (e) {
    if (mine === latestLookup) error.value = errorText(e);
  }
}
const seenCount = (f: FilmLookup) => f.people.filter((p) => p.watched).length;
const personOf = (id: number) => selection.activeProfiles.find((p) => p.id === id) ?? null;
const nameOf = (id: number) => {
  const p = personOf(id);
  return p ? displayName(p) : String(id);
};
useLazyPosters(results, () => [results.value]);
const thumb = (url: string) => posterAtWidth(url, 200);
function fallback(e: Event, original: string) {
  const img = e.target as HTMLImageElement;
  if (img.src !== original) img.src = original;
}

// passos sempre clicáveis quando há perfil na roda (sem sorteado, o 2 mostra as sugestões do grupo)
const steps = computed(() => [
  { n: 1 as const, label: "roulette.step1", hint: "roulette.step1Hint", enabled: true },
  { n: 2 as const, label: "roulette.step2", hint: "roulette.step2Hint", enabled: ids.value.length > 0 },
  { n: 3 as const, label: "roulette.step3", hint: "roulette.step3Hint", enabled: ids.value.length > 0 },
]);
</script>

<template>
  <section>
    <PageHeader :title="$t('roulette.title')" :description="$t('roulette.subtitle')">
      <button
        class="btn btn-secondary !px-2.5"
        :aria-pressed="!muted"
        :title="muted ? $t('roulette.soundOn') : $t('roulette.soundOff')"
        :aria-label="muted ? $t('roulette.soundOn') : $t('roulette.soundOff')"
        @click="muted = !muted"
      >
        <Icon :name="muted ? 'volumeOff' : 'volume'" :size="17" />
      </button>
    </PageHeader>

    <EmptyState v-if="!profiles.profiles.length && !r.extras.length" icon="roulette" :title="$t('group.addFirst')" :text="$t('group.addFirstText')">
      <RouterLink to="/perfis" class="btn btn-primary">{{ $t("group.goProfiles") }}</RouterLink>
    </EmptyState>

    <template v-else>
      <!-- passos: botões grandes, clicáveis a qualquer momento -->
      <ol class="mb-6 grid gap-3 sm:grid-cols-3" :aria-label="$t('roulette.title')">
        <li v-for="st in steps" :key="st.n">
          <button
            class="flex w-full cursor-pointer items-center gap-4 rounded-xl border-2 px-4 py-3.5 text-left transition-colors disabled:cursor-not-allowed disabled:opacity-50"
            :class="r.step === st.n ? 'border-accent bg-accent/10' : 'border-border bg-surface hover:border-accent/60 hover:bg-surface-2'"
            :aria-current="r.step === st.n ? 'step' : undefined"
            :disabled="!st.enabled"
            @click="go(st.n)"
          >
            <span
              class="flex h-11 w-11 shrink-0 items-center justify-center rounded-full text-lg font-semibold tabular-nums"
              :class="r.step === st.n ? 'bg-accent text-accent-fg' : 'bg-surface-2 text-text'"
              ><span class="font-display text-2xl font-bold leading-none">{{ st.n }}</span></span
            >
            <span class="min-w-0">
              <span class="block text-base font-semibold">{{ $t(st.label) }}</span>
              <span class="block truncate text-xs text-muted">{{ st.n === 1 && winner ? $t("roulette.chooses", { name: shortName(winner.name) }) : $t(st.hint) }}</span>
            </span>
          </button>
        </li>
      </ol>

      <p v-if="error" class="notice notice-danger mb-4" role="alert">{{ error }}</p>

      <!-- os passos ocupam a mesma célula da grade: o que sai e o que entra se cruzam sem pulo de altura -->
      <div id="roulette-step" class="grid scroll-mt-4 overflow-x-clip">
        <Transition :name="stepDir" @after-enter="revealStep">
        <!-- 1. roleta -->
        <div v-if="r.step === 1" class="grid items-start gap-6 [grid-area:1/1] lg:grid-cols-[minmax(0,30rem)_1fr]">
          <div class="mx-auto w-full max-w-[30rem]">
            <RouletteWheel v-if="people.length" :people="people" :angle="r.angle" :duration="SPIN_MS" :winner="r.winner" :spinning="spinning" />
            <EmptyState v-else icon="users" :title="$t('roulette.needPeople')" :text="$t('roulette.needPeopleText')" />
            <button class="btn btn-primary mt-5 h-12 w-full text-base" :disabled="spinning || people.length < 2" @click="spin()">
              <Icon name="roulette" :size="18" :class="spinning ? 'animate-spin' : ''" />{{ spinning ? $t("roulette.spinning") : $t("roulette.spin") }}
            </button>
          </div>

          <div class="space-y-4">
            <!-- resultado -->
            <div v-if="winner && !spinning" :key="r.winner ?? ''" class="card marquee border-accent/60 bg-accent/[0.06] p-5" role="status">
              <div class="flex items-center gap-4">
                <Avatar :src="winner.avatarUrl" :name="winner.name" :size="56" class="ring-2 ring-accent ring-offset-2 ring-offset-surface" />
                <div class="min-w-0">
                  <div class="font-display line-clamp-2 break-words text-4xl font-bold leading-tight tracking-normal" :title="winner.name">{{ $t("roulette.chooses", { name: shortName(winner.name, 24) }) }}</div>
                  <div v-if="winner.profileId === null" class="text-xs text-muted">{{ $t("roulette.noLetterboxd") }}</div>
                </div>
              </div>
              <div class="mt-4 flex flex-wrap gap-2">
                <button v-if="ids.length" class="btn btn-primary" @click="go(2)">
                  {{ winner.profileId === null ? $t("roulette.toGroupSuggestions") : $t("roulette.toSuggestions", { name: shortName(winner.name) }) }}<Icon name="chevron" :size="15" class="-rotate-90" />
                </button>
                <button v-if="ids.length" class="btn btn-secondary" @click="go(3)"><Icon name="search" :size="15" />{{ $t("roulette.toLookup") }}</button>
              </div>
            </div>

            <Panel :title="$t('roulette.peopleTitle')" :description="$t('roulette.peopleHint')">
              <ul class="flex flex-wrap gap-2">
                <li
                  v-for="p in people"
                  :key="p.key"
                  class="flex min-w-0 items-center gap-2 rounded-full border border-border bg-surface py-1 pl-1 text-sm"
                  :class="p.profileId === null ? 'pr-1' : 'pr-3'"
                >
                  <Avatar :src="p.avatarUrl" :name="p.name" :size="22" />
                  <span class="max-w-44 truncate" :class="p.profileId === null ? 'italic' : ''" :title="p.name">{{ p.name }}</span>
                  <button
                    v-if="p.profileId === null"
                    class="btn btn-ghost btn-sm h-6 !px-1"
                    :title="$t('roulette.removeExtra', { name: p.name })"
                    :aria-label="$t('roulette.removeExtra', { name: p.name })"
                    @click="r.removeExtra(p.name)"
                  >
                    <Icon name="x" :size="13" />
                  </button>
                </li>
              </ul>
              <form class="mt-3 flex gap-2" @submit.prevent="addExtra()">
                <input v-model="newExtra" class="input min-w-0 flex-1" maxlength="40" :placeholder="$t('roulette.extraPlaceholder')" :aria-label="$t('roulette.extraPlaceholder')" />
                <button class="btn btn-secondary" :disabled="!newExtra.trim()"><Icon name="plus" :size="15" />{{ $t("common.add") }}</button>
              </form>
            </Panel>
          </div>
        </div>

        <!-- 2. sugestões -->
        <div v-else-if="r.step === 2" class="space-y-3 [grid-area:1/1]">
          <div class="card flex flex-wrap items-center gap-x-5 gap-y-3 p-4">
            <Avatar v-if="winner" :src="winner.avatarUrl" :name="winner.name" :size="40" />
            <div class="min-w-0 flex-1 basis-56">
              <div class="font-semibold">
                {{ winner && winner.profileId !== null ? $t("roulette.suggestionsFor", { name: shortName(winner.name, 24) }) : $t("roulette.suggestionsGroup") }}
              </div>
              <div class="text-xs text-muted">
                {{ winner && winner.profileId === null ? $t("roulette.extraWinnerHint", { name: shortName(winner.name) }) : $t("roulette.suggestionsHint") }}
              </div>
            </div>
            <div v-if="focusId !== null" class="flex items-center gap-2 text-sm">
              <span class="text-muted">{{ $t("roulette.focus") }}</span>
              <div role="radiogroup" :aria-label="$t('roulette.focus')" class="inline-flex rounded-md border border-border bg-surface-2 p-0.5 text-xs">
                <button
                  v-for="l in FOCUS_LEVELS"
                  :key="l.id"
                  role="radio"
                  :aria-checked="r.focus === l.id"
                  class="h-6 cursor-pointer rounded px-2 font-medium transition-colors"
                  :class="r.focus === l.id ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
                  @click="r.focus = l.id"
                >
                  {{ $t(`roulette.focusLevels.${l.id}`) }}
                </button>
              </div>
            </div>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-3">
            <div role="radiogroup" class="inline-flex rounded-md border border-border bg-surface p-0.5 text-sm">
              <button
                v-for="opt in [
                  { v: false, label: $t('group.all') },
                  { v: true, label: $t('group.unseenOnly') },
                ]"
                :key="String(opt.v)"
                role="radio"
                :aria-checked="r.unseenOnly === opt.v"
                class="flex h-8 cursor-pointer items-center gap-2 rounded px-3 font-medium transition-colors"
                :class="r.unseenOnly === opt.v ? 'bg-surface-2 text-text' : 'text-muted hover:text-text'"
                @click="r.unseenOnly = opt.v"
              >
                {{ opt.label }}
              </button>
            </div>
            <div class="flex flex-wrap gap-2">
              <button class="btn btn-secondary btn-sm" :disabled="!list.length" @click="drawOne()"><Icon name="roulette" :size="15" />{{ $t("roulette.drawOne") }}</button>
              <button class="btn btn-secondary btn-sm" aria-haspopup="dialog" :disabled="list.length < 4" :title="$t('bracket.openHint')" @click="bracketOpen = true"><Icon name="trophy" :size="15" />{{ $t("bracket.open") }}</button>
              <button class="btn btn-secondary btn-sm" @click="go(3)"><Icon name="search" :size="15" />{{ $t("roulette.somethingElse") }}</button>
            </div>
          </div>
          <GenreFilter v-model="genre" :options="genreOptions" />

          <div v-if="drawn" class="rounded-xl border-2 border-accent p-1.5" role="status">
            <div class="flex items-center justify-between gap-2 px-2 pb-1.5 pt-0.5 text-xs font-medium text-accent">
              <span class="flex items-center gap-1.5"><Icon name="roulette" :size="13" />{{ $t("roulette.drawn") }}</span>
              <button class="btn btn-ghost btn-sm h-6 !px-1" :aria-label="$t('common.close')" @click="drawn = null"><Icon name="x" :size="13" /></button>
            </div>
            <FilmCard :film="drawn" :rank="drawnRank" :people="members" />
          </div>

          <Pager v-if="list.length" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <FilmCard v-for="(f, i) in paged" :key="f.id" :film="f" :rank="offset + i + 1" :people="members" />
          <Pager v-if="list.length > pageSize" v-model:page="page" v-model:page-size="pageSize" :total="list.length" :pages="pages" />
          <EmptyState v-if="rec && !list.length && !loading" icon="film" :title="$t('group.nothing')" />
          <p v-if="loading" class="help">{{ $t("group.calculating") }}</p>
          <p v-if="posterError" class="text-xs text-muted">{{ $t("group.posterError", { error: posterError }) }}</p>

          <div class="flex flex-wrap gap-2 pt-2">
            <button class="btn btn-ghost" @click="go(1)"><Icon name="chevron" :size="15" class="rotate-90" />{{ $t("roulette.spinAgain") }}</button>
          </div>
        </div>

        <!-- 3. consulta -->
        <div v-else class="space-y-4 [grid-area:1/1]">
          <Panel :title="$t('roulette.lookupTitle')" :description="$t('roulette.lookupHint')">
            <div class="relative">
              <Icon name="search" :size="16" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
              <input v-model="query" type="search" class="input w-full !pl-9" :placeholder="$t('roulette.lookupPlaceholder')" :aria-label="$t('roulette.lookupTitle')" />
            </div>
            <p v-if="r.extras.length" class="help mt-2">{{ $t("roulette.lookupExtras") }}</p>
            <ul v-if="results.length" class="mt-3 divide-y divide-border">
              <li v-for="f in results" :key="f.id" class="flex gap-3 py-3 first:pt-1 last:pb-0">
                <img
                  v-if="f.posterUrl"
                  :src="thumb(f.posterUrl)"
                  alt=""
                  loading="lazy"
                  referrerpolicy="no-referrer"
                  class="h-16 w-11 shrink-0 rounded bg-surface-2 object-cover"
                  @error="fallback($event, f.posterUrl)"
                />
                <div v-else class="flex h-16 w-11 shrink-0 items-center justify-center rounded bg-surface-2 text-muted"><Icon name="film" :size="16" /></div>
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <span class="min-w-0 truncate font-medium">{{ f.title }} <span class="font-normal text-muted">{{ f.year }}</span></span>
                    <FilmLinks :film="f" />
                    <span class="badge" :class="seenCount(f) ? 'badge-ok' : 'badge-muted'">{{ $t("roulette.seenCount", { n: seenCount(f), total: f.people.length }) }}</span>
                  </div>
                  <div class="mt-2 flex flex-wrap gap-1.5 text-xs">
                    <span
                      v-for="p in f.people"
                      :key="p.id"
                      class="chip h-6 pl-0.5"
                      :class="p.watched ? '' : 'opacity-70'"
                      :title="`${nameOf(p.id)}: ${p.watched ? $t('roulette.watched') : p.watchlist ? $t('roulette.wants') : $t('roulette.notSeen')}`"
                    >
                      <Avatar :src="personOf(p.id)?.avatarUrl" :name="nameOf(p.id)" :size="18" />
                      <span class="max-w-24 truncate">{{ nameOf(p.id) }}</span>
                      <template v-if="p.watched">
                        <Icon name="eye" :size="12" class="text-ok" />
                        <span v-if="p.rating !== null" class="tabular-nums">{{ p.rating }}★</span>
                        <Icon v-if="p.liked" name="heart" :size="12" class="text-danger" />
                      </template>
                      <template v-else-if="p.watchlist"><Icon name="bookmark" :size="12" class="text-accent" />{{ $t("roulette.wants") }}</template>
                      <span v-else class="text-muted">{{ $t("roulette.notSeen") }}</span>
                    </span>
                  </div>
                </div>
              </li>
            </ul>
            <p v-else-if="searched" class="help mt-3">{{ $t("roulette.lookupNone") }}</p>
          </Panel>
        </div>
        </Transition>
      </div>
    </template>
    <BracketModal :open="bracketOpen" :films="list" :people="members" @close="bracketOpen = false" />
  </section>
</template>
