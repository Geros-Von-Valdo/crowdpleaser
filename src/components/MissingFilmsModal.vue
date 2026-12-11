<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { api, errorText } from "../api";
import { displayName } from "../lib/profile";
import { useImdbStore } from "../stores/imdb";
import { useProfilesStore } from "../stores/profiles";
import { useUiStore } from "../stores/ui";
import type { MissingFilm, MissingReason } from "../types";
import FilmLinks from "./FilmLinks.vue";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";

/** Lista dos filmes sem dados do IMDb (de um perfil ou de todos), com o motivo de cada um e ignore list. */
const ui = useUiStore();
const imdb = useImdbStore();
const profiles = useProfilesStore();

const films = ref<MissingFilm[] | null>(null);
const error = ref<string | null>(null);
const filter = ref<MissingReason | "all">("all");
const query = ref("");
const toggling = ref<number | null>(null);

const profileId = computed(() => ui.missing.profileId);
const who = computed(() => {
  const p = profiles.profiles.find((x) => x.id === profileId.value);
  return p ? displayName(p) : null;
});

let latest = 0;
async function load() {
  const mine = ++latest;
  error.value = null;
  try {
    const list = await api.missingFilms(profileId.value);
    if (mine === latest) films.value = list;
  } catch (e) {
    if (mine === latest) error.value = errorText(e);
  }
}
watch(
  () => ui.missing.open && ui.missing.profileId,
  () => {
    if (!ui.missing.open) return;
    films.value = null;
    filter.value = "all";
    query.value = "";
    load();
  },
);
// a importação terminou com o modal aberto: a lista muda
watch(
  () => imdb.progress.state,
  (s, old) => {
    if (ui.missing.open && old === "running" && s !== "running") load();
  },
);

const counts = computed(() => {
  const c: Record<MissingReason, number> = { pending: 0, noMatch: 0, error: 0, ignored: 0 };
  for (const f of films.value ?? []) c[f.reason]++;
  return c;
});
const activeTotal = computed(() => counts.value.pending + counts.value.noMatch + counts.value.error);
const filters = computed(() =>
  (["all", "pending", "noMatch", "error", "ignored"] as const)
    .map((id) => ({ id, n: id === "all" ? activeTotal.value : counts.value[id] }))
    .filter((f) => f.id === "all" || f.n > 0),
);
// busca sem acento e sem caixa
const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const shown = computed(() => {
  const q = fold(query.value.trim());
  return (films.value ?? []).filter((f) => {
    const inTab = filter.value === "all" ? f.reason !== "ignored" : f.reason === filter.value;
    return inTab && (!q || fold(`${f.title} ${f.year ?? ""}`).includes(q));
  });
});
const badge: Record<MissingReason, string> = {
  pending: "badge-muted",
  noMatch: "badge-warn",
  error: "badge-danger",
  ignored: "badge-muted",
};

async function setIgnored(f: MissingFilm, ignored: boolean) {
  if (toggling.value !== null) return;
  toggling.value = f.id;
  error.value = null;
  try {
    await api.setFilmIgnored(f.id, ignored);
    await load();
    void imdb.refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    toggling.value = null;
  }
}

function close() {
  ui.missing.open = false;
}
</script>

<template>
  <Modal
    :open="ui.missing.open"
    :title="$t('missing.title')"
    :description="who ? $t('missing.ofProfile', { name: who }) : $t('missing.allProfiles')"
    size="lg"
    @close="close"
  >
    <p v-if="error" class="notice notice-danger" role="alert">{{ error }}</p>
    <p v-else-if="!films" class="help">{{ $t("common.loading") }}</p>
    <div v-else-if="!films.length" class="py-6 text-center text-sm text-muted">
      <Icon name="checkCircle" :size="22" class="mx-auto mb-2 text-ok" />{{ $t("missing.none") }}
    </div>
    <template v-else>
      <div class="flex flex-wrap items-center gap-2">
        <div role="radiogroup" :aria-label="$t('missing.filter')" class="flex flex-wrap gap-1.5">
          <button
            v-for="f in filters"
            :key="f.id"
            role="radio"
            :aria-checked="filter === f.id"
            class="cursor-pointer rounded-full border px-3 py-1 text-xs transition-colors"
            :class="filter === f.id ? 'border-accent bg-accent/15 font-medium text-text' : 'border-border text-muted hover:bg-surface-2 hover:text-text'"
            @click="filter = f.id"
          >
            {{ $t(`missing.reason.${f.id}`) }} <span class="tabular-nums opacity-60">{{ f.n }}</span>
          </button>
        </div>
        <label class="relative ml-auto w-full sm:w-56">
          <span class="sr-only">{{ $t("missing.search") }}</span>
          <Icon name="search" :size="14" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-muted" />
          <input v-model="query" type="search" class="input h-8 w-full pl-8 text-sm" :placeholder="$t('missing.search')" />
        </label>
      </div>
      <p v-if="filter === 'ignored'" class="help mt-3">{{ $t("missing.ignoredHint") }}</p>
      <p v-else-if="filter === 'noMatch' || (filter === 'all' && counts.noMatch)" class="help mt-3">{{ $t("missing.noMatchHint") }}</p>

      <ul class="mt-3 divide-y divide-border rounded-lg border border-border">
        <li v-for="f in shown" :key="f.id" class="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
          <span class="min-w-0 flex-1 truncate" :title="f.title">
            {{ f.title }} <span class="text-muted">{{ f.year ?? "" }}</span>
          </span>
          <span v-if="!f.watched" class="badge badge-muted shrink-0">{{ $t("missing.watchlist") }}</span>
          <span class="badge shrink-0" :class="badge[f.reason]">{{ $t(`missing.reason.${f.reason}`) }}</span>
          <FilmLinks :film="{ ...f, imdbId: null }" />
          <button
            v-if="f.reason !== 'ignored'"
            type="button"
            class="inline-flex cursor-pointer items-center gap-1 rounded border border-border px-1.5 py-px text-[10px] font-semibold text-muted transition hover:border-danger/60 hover:text-danger disabled:opacity-50"
            :title="$t('missing.ignoreHint')"
            :disabled="toggling === f.id"
            @click="setIgnored(f, true)"
          >
            <Icon name="eyeOff" :size="11" />{{ $t("missing.ignore") }}
          </button>
          <button
            v-else
            type="button"
            class="inline-flex cursor-pointer items-center gap-1 rounded border border-border px-1.5 py-px text-[10px] font-semibold text-muted transition hover:border-accent hover:text-accent disabled:opacity-50"
            :title="$t('missing.unignoreHint')"
            :disabled="toggling === f.id"
            @click="setIgnored(f, false)"
          >
            <Icon name="undo" :size="11" />{{ $t("missing.unignore") }}
          </button>
        </li>
        <li v-if="!shown.length" class="px-3 py-3 text-sm text-muted">
          {{ filter === "all" && !activeTotal ? $t("missing.none") : $t("missing.noResults") }}
        </li>
      </ul>
    </template>

    <template #footer>
      <p v-if="imdb.running" class="mr-auto flex items-center gap-2 text-xs text-muted">
        <span class="h-2 w-2 animate-pulse rounded-full bg-accent" aria-hidden="true" />{{ $t("missing.running", { pct: imdb.overallPct ?? 0 }) }}
      </p>
      <button v-if="!imdb.running && counts.noMatch" class="btn btn-secondary" @click="imdb.retryUnmatched()">
        <Icon name="refresh" :size="15" />{{ $t("imdb.retry") }}
      </button>
      <button v-if="!imdb.running && counts.pending" class="btn btn-primary" @click="imdb.start()">
        <Icon name="download" :size="15" />{{ $t("imdb.importNow") }}
      </button>
      <button class="btn btn-secondary" @click="close">{{ $t("common.close") }}</button>
    </template>
  </Modal>
</template>
