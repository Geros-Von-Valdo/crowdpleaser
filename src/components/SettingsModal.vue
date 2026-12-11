<script setup lang="ts">
import { ref, watch } from "vue";
import { api, errorText } from "../api";
import ConfirmDialog from "./ConfirmDialog.vue";
import FilmLinks from "./FilmLinks.vue";
import Icon from "./Icon.vue";
import LanguageSelect from "./LanguageSelect.vue";
import Modal from "./Modal.vue";
import { fmtBytes } from "../lib/format";
import { getTheme, setTheme, type ThemeChoice } from "../lib/theme";
import { useAppStore } from "../stores/app";
import { useImdbStore } from "../stores/imdb";
import { usePostersStore } from "../stores/posters";
import { useProfilesStore } from "../stores/profiles";
import { useSelectionStore } from "../stores/selection";
import { useUiStore } from "../stores/ui";
import type { MissingFilm } from "../types";

/** Configurações num modal, por cima da tela em que a pessoa está. */
const ui = useUiStore();

const app = useAppStore();
const profiles = useProfilesStore();
const posters = usePostersStore();
const imdb = useImdbStore();
const selection = useSelectionStore();

const theme = ref<ThemeChoice>(getTheme());
function chooseTheme(c: ThemeChoice) {
  theme.value = c;
  setTheme(c);
}
const themes: { id: ThemeChoice; label: string }[] = [
  { id: "system", label: "settings.themeSystem" },
  { id: "light", label: "settings.themeLight" },
  { id: "dark", label: "settings.themeDark" },
];

// lista de filmes ignorados (para restaurar a qualquer momento)
const ignored = ref<MissingFilm[] | null>(null);
const ignoredError = ref<string | null>(null);
const restoring = ref<number | null>(null);

async function loadIgnored() {
  ignoredError.value = null;
  try {
    const all = await api.missingFilms(null);
    ignored.value = all.filter((f) => f.reason === "ignored");
  } catch (e) {
    ignoredError.value = errorText(e);
  }
}

async function restoreFilm(f: MissingFilm) {
  if (restoring.value !== null) return;
  restoring.value = f.id;
  ignoredError.value = null;
  try {
    await api.setFilmIgnored(f.id, false);
    ignored.value = (ignored.value ?? []).filter((x) => x.id !== f.id);
    void imdb.refresh();
  } catch (e) {
    ignoredError.value = errorText(e);
  } finally {
    restoring.value = null;
  }
}

const confirming = ref(false);
const confirmingClear = ref(false);
const wiping = ref(false);
const wipeError = ref<string | null>(null);
const wiped = ref(false);
const busy = () => imdb.running || posters.running;

async function wipeAll() {
  wiping.value = true;
  wipeError.value = null;
  try {
    await api.wipeAllData();
    selection.reset();
    ignored.value = [];
    await Promise.all([profiles.load(), app.loadDbStatus(), imdb.refresh(), imdb.loadCache(), posters.refresh()]);
    wiped.value = true;
    confirming.value = false;
  } catch (e) {
    wipeError.value = errorText(e);
  } finally {
    wiping.value = false;
  }
}
// os números do banco e a lista de ignorados são lidos a cada abertura
watch(
  () => ui.settingsOpen,
  (open) => {
    if (!open) return;
    wiped.value = false;
    theme.value = getTheme();
    app.loadDbStatus();
    loadIgnored();
  },
);
</script>

<template>
  <Modal :open="ui.settingsOpen" :title="$t('settings.title')" @close="ui.settingsOpen = false">
    <div class="divide-y divide-border">
      <section class="pb-5">
        <h3 class="section-title mb-2">{{ $t("settings.language") }}</h3>
        <div class="max-w-xs"><LanguageSelect /></div>
      </section>

      <section class="py-5">
        <h3 class="section-title mb-2">{{ $t("settings.appearance") }}</h3>
        <div role="radiogroup" :aria-label="$t('settings.theme')" class="inline-flex rounded-md border border-border bg-surface-2 p-0.5">
          <button
            v-for="t in themes"
            :key="t.id"
            role="radio"
            :aria-checked="theme === t.id"
            class="h-8 cursor-pointer rounded px-3.5 text-sm font-medium transition-colors"
            :class="theme === t.id ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
            @click="chooseTheme(t.id)"
          >
            {{ $t(t.label) }}
          </button>
        </div>
      </section>

      <section class="py-5">
        <div class="mb-1 flex items-center gap-2">
          <h3 class="section-title">{{ $t("settings.ignoredTitle") }}</h3>
          <span v-if="ignored?.length" class="badge badge-muted tabular-nums">{{ ignored.length }}</span>
        </div>
        <p class="help">{{ $t("missing.ignoredHint") }}</p>
        <p v-if="ignoredError" class="notice notice-danger mt-2" role="alert">{{ ignoredError }}</p>
        <p v-else-if="!ignored" class="help mt-2">{{ $t("common.loading") }}</p>
        <p v-else-if="!ignored.length" class="mt-2 text-xs text-muted">{{ $t("settings.ignoredEmpty") }}</p>
        <ul v-else class="mt-3 max-h-48 divide-y divide-border overflow-y-auto rounded-lg border border-border">
          <li v-for="f in ignored" :key="f.id" class="flex flex-wrap items-center gap-2 px-3 py-2 text-sm">
            <span class="min-w-0 flex-1 truncate" :title="f.title">
              {{ f.title }} <span class="text-muted">{{ f.year ?? "" }}</span>
            </span>
            <FilmLinks :film="{ ...f, imdbId: null }" />
            <button
              type="button"
              class="inline-flex cursor-pointer items-center gap-1 rounded border border-border px-1.5 py-px text-[10px] font-semibold text-muted transition hover:border-accent hover:text-accent disabled:opacity-50"
              :title="$t('missing.unignoreHint')"
              :disabled="restoring === f.id"
              @click="restoreFilm(f)"
            >
              <Icon name="undo" :size="11" />{{ $t("missing.unignore") }}
            </button>
          </li>
        </ul>
      </section>

      <section class="py-5">
        <h3 class="section-title mb-2">{{ $t("settings.database") }}</h3>
        <p v-if="app.error" class="notice notice-danger" role="alert">{{ app.error }}</p>
        <dl v-else-if="app.dbStatus" class="divide-y divide-border text-sm">
          <div class="flex justify-between gap-4 py-2 first:pt-0">
            <dt class="text-muted">{{ $t("settings.schema") }}</dt>
            <dd class="tabular-nums">{{ app.dbStatus.schemaVersion }}</dd>
          </div>
          <div class="flex justify-between gap-4 py-2">
            <dt class="text-muted">{{ $t("settings.file") }}</dt>
            <dd class="min-w-0 truncate" :title="app.dbStatus.dbPath">{{ app.dbStatus.dbPath }}</dd>
          </div>
          <div v-for="(count, table) in app.dbStatus.tables" :key="table" class="flex justify-between gap-4 py-2 last:pb-0">
            <dt class="text-muted">{{ $te(`settings.tables.${table}`) ? $t(`settings.tables.${table}`) : table }}</dt>
            <dd class="tabular-nums">{{ count }}</dd>
          </div>
        </dl>
        <p v-else class="help">{{ $t("common.loading") }}</p>
      </section>

      <section class="pt-5">
        <h3 class="section-title mb-3">{{ $t("settings.danger") }}</h3>
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="min-w-0">
            <h4 class="text-sm font-medium">
              {{ $t("settings.clearImdb") }}
              <span v-if="imdb.cache?.totalBytes" class="font-normal text-muted">({{ fmtBytes(imdb.cache.totalBytes) }})</span>
            </h4>
            <p class="help">{{ $t("settings.clearImdbNote") }}</p>
          </div>
          <button :disabled="busy() || !imdb.cache?.totalBytes" class="btn btn-secondary" @click="confirmingClear = true">
            {{ $t("settings.clearImdbBtn") }}
          </button>
        </div>

        <div class="mt-4 border-t border-border pt-4">
          <h4 class="text-sm font-medium">{{ $t("settings.wipeTitle") }}</h4>
          <p class="help mt-0.5">{{ $t("settings.wipeText") }}</p>
          <button :disabled="busy()" class="btn btn-danger mt-3" @click="confirming = true; wiped = false">
            {{ $t("settings.wipeBtn") }}
          </button>
          <p v-if="busy()" class="mt-2 text-xs text-muted">{{ $t("settings.busy") }}</p>
          <p v-if="wiped" class="mt-2 text-sm text-ok" role="status">{{ $t("settings.wiped") }}</p>
        </div>
      </section>
    </div>

    <template #footer>
      <button class="btn btn-secondary" @click="ui.settingsOpen = false">{{ $t("common.close") }}</button>
    </template>

    <ConfirmDialog
      :open="confirming"
      :title="$t('settings.wipeTitle')"
      :text="$t('settings.wipeText')"
      :confirm-label="wiping ? $t('settings.wiping') : $t('settings.confirm')"
      danger
      :busy="wiping"
      @close="confirming = false"
      @confirm="wipeAll()"
    >
      <p class="mt-3 text-sm font-medium text-danger">{{ $t("settings.sure") }}</p>
      <p v-if="wipeError" class="notice notice-danger mt-3" role="alert">{{ wipeError }}</p>
    </ConfirmDialog>

    <ConfirmDialog
      :open="confirmingClear"
      :title="$t('settings.clearImdb')"
      :text="$t('settings.clearImdbNote')"
      :confirm-label="$t('settings.clearImdbBtn')"
      @close="confirmingClear = false"
      @confirm="imdb.clearCache().then(() => (confirmingClear = false))"
    />
  </Modal>
</template>
