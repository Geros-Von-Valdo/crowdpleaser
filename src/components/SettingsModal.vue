<script setup lang="ts">
import { ref, watch } from "vue";
import { api, errorText } from "../api";
import LanguageSelect from "./LanguageSelect.vue";
import ConfirmDialog from "./ConfirmDialog.vue";
import Modal from "./Modal.vue";
import { fmtBytes } from "../lib/format";
import { getTheme, setTheme, type ThemeChoice } from "../lib/theme";
import { useAppStore } from "../stores/app";
import { useImdbStore } from "../stores/imdb";
import { usePostersStore } from "../stores/posters";
import { useProfilesStore } from "../stores/profiles";
import { useSelectionStore } from "../stores/selection";
import { useUiStore } from "../stores/ui";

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
    await Promise.all([profiles.load(), app.loadDbStatus(), imdb.refresh(), imdb.loadCache(), posters.refresh()]);
    wiped.value = true;
    confirming.value = false;
  } catch (e) {
    wipeError.value = errorText(e);
  } finally {
    wiping.value = false;
  }
}
// os números do banco são lidos a cada abertura
watch(
  () => ui.settingsOpen,
  (open) => {
    if (!open) return;
    wiped.value = false;
    theme.value = getTheme();
    app.loadDbStatus();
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
