<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, errorText } from "../api";
import { parseLetterboxdFiles, type ParsedLetterboxdExport } from "../lib/letterboxdCsv";
import { guessUsername } from "../lib/profile";
import { useImdbStore } from "../stores/imdb";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";
import ProgressBar from "./ProgressBar.vue";
import StepList from "./StepList.vue";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();
const { t } = useI18n();
const store = useProfilesStore();
const imdb = useImdbStore();

const LETTERBOXD_EXPORT_URL = "https://letterboxd.com/settings/data/";

const tab = ref<"online" | "csv">("online");
const input = ref("");
const working = ref(false);
const key = ref("");
const progress = computed(() => (working.value && store.syncing[key.value] ? syncSteps(store.syncing[key.value]) : null));
const isBlockedError = computed(() => store.errorCode === "blocked" || store.errorCode === "coolingDown");

// importação por CSV / ZIP
const fileInput = ref<HTMLInputElement | null>(null);
const parsed = ref<ParsedLetterboxdExport | null>(null);
const csvUsername = ref("");
const csvDisplay = ref("");
const csvError = ref<string | null>(null);

watch(
  () => props.open,
  (o) => {
    if (o) {
      tab.value = "online";
      input.value = "";
      parsed.value = null;
      csvUsername.value = "";
      csvDisplay.value = "";
      csvError.value = null;
      store.error = null;
      store.errorCode = null;
    }
  },
);

function switchToCsv() {
  const guessed = input.value.trim() ? guessUsername(input.value) : "";
  if (guessed && !csvUsername.value) csvUsername.value = guessed;
  store.error = null;
  store.errorCode = null;
  tab.value = "csv";
}

async function submitOnline() {
  const value = input.value.trim();
  if (!value || working.value) return;
  key.value = guessUsername(value);
  working.value = true;
  const ok = await store.add(value);
  working.value = false;
  if (ok) emit("close");
}

async function onFiles(e: Event) {
  const list = Array.from((e.target as HTMLInputElement).files ?? []);
  if (!list.length) return;
  csvError.value = null;
  try {
    const res = await parseLetterboxdFiles(list);
    if (!res.watched.length && !res.watchlist.length) {
      parsed.value = null;
      csvError.value = t("profiles.csvEmpty");
      return;
    }
    parsed.value = res;
    if (res.username) csvUsername.value = res.username;
    if (res.displayName) csvDisplay.value = res.displayName;
  } catch (err) {
    parsed.value = null;
    csvError.value = errorText(err);
  } finally {
    if (fileInput.value) fileInput.value.value = "";
  }
}

async function submitCsv() {
  if (!parsed.value || !csvUsername.value.trim() || working.value) return;
  working.value = true;
  csvError.value = null;
  try {
    await api.importProfileCsv({
      username: csvUsername.value.trim(),
      displayName: csvDisplay.value.trim() || null,
      watched: parsed.value.watched,
      watchlist: parsed.value.watchlist,
    });
    await store.load();
    void imdb.refresh();
    emit("close");
  } catch (err) {
    csvError.value = errorText(err);
  } finally {
    working.value = false;
  }
}
</script>

<template>
  <Modal
    :open="open"
    :title="$t('profiles.addTitle')"
    :description="tab === 'online' ? $t('profiles.addHelp') : $t('profiles.csvHelp')"
    :dismissible="!working"
    @close="emit('close')"
  >
    <div role="tablist" class="mb-4 inline-flex rounded-md border border-border bg-surface-2 p-0.5 text-xs">
      <button
        type="button"
        role="tab"
        :aria-selected="tab === 'online'"
        :disabled="working"
        class="h-7 cursor-pointer rounded px-3 font-medium transition-colors"
        :class="tab === 'online' ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
        @click="tab = 'online'"
      >
        {{ $t("profiles.tabOnline") }}
      </button>
      <button
        type="button"
        role="tab"
        :aria-selected="tab === 'csv'"
        :disabled="working"
        class="h-7 cursor-pointer rounded px-3 font-medium transition-colors"
        :class="tab === 'csv' ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
        @click="tab = 'csv'"
      >
        {{ $t("profiles.tabCsv") }}
      </button>
    </div>

    <template v-if="tab === 'online'">
      <form id="add-profile" @submit.prevent="submitOnline">
        <label class="block text-sm font-medium" for="profile-input">{{ $t("profiles.fieldLabel") }}</label>
        <input
          id="profile-input"
          v-model="input"
          :disabled="working"
          :placeholder="$t('profiles.placeholder')"
          autocomplete="off"
          spellcheck="false"
          class="input mt-1.5"
          autofocus
        />
      </form>

      <div v-if="progress" class="mt-5 rounded-lg border border-border p-4">
        <div class="mb-1.5 flex items-baseline justify-between text-sm">
          <span class="text-muted">{{ $t("data.overall") }}</span>
          <span class="font-semibold tabular-nums">{{ progress.pct }}%</span>
        </div>
        <ProgressBar :value="progress.pct" :label="$t('data.overall')" class="mb-4" />
        <StepList :steps="progress.steps" />
      </div>
      <p v-if="store.error" class="notice notice-danger mt-4" role="alert">{{ store.error }}</p>
      <div v-if="store.error && isBlockedError" class="notice notice-info mt-3 space-y-2.5">
        <div>
          <p class="text-xs font-semibold text-text">{{ $t("profiles.blockedFallbackTitle") }}</p>
          <p class="mt-0.5 text-xs leading-relaxed text-muted">{{ $t("profiles.blockedFallbackHint") }}</p>
        </div>
        <div class="flex flex-wrap gap-2">
          <button type="button" class="btn btn-secondary btn-sm" :disabled="working" @click="switchToCsv">
            <Icon name="folder" :size="14" />{{ $t("profiles.useCsvInstead") }}
          </button>
          <button type="button" class="btn btn-ghost btn-sm" @click="openUrl(LETTERBOXD_EXPORT_URL)">
            <Icon name="external" :size="14" />{{ $t("profiles.csvOpenExport") }}
          </button>
        </div>
      </div>
    </template>

    <template v-else>
      <form id="import-csv-profile" class="space-y-4" @submit.prevent="submitCsv">
        <div class="notice notice-info flex flex-wrap items-center justify-between gap-2.5 text-xs">
          <span class="min-w-0 flex-1 leading-relaxed">{{ $t("profiles.csvFriendsHint") }}</span>
          <button type="button" class="btn btn-secondary btn-sm shrink-0" @click="openUrl(LETTERBOXD_EXPORT_URL)">
            <Icon name="external" :size="14" />{{ $t("profiles.csvOpenExport") }}
          </button>
        </div>
        <div>
          <input ref="fileInput" type="file" accept=".zip,.csv" multiple class="hidden" @change="onFiles" />
          <button
            type="button"
            class="flex w-full cursor-pointer flex-col items-center gap-1.5 rounded-lg border border-dashed border-border bg-surface-2/50 px-4 py-5 text-center transition-colors hover:border-accent hover:bg-surface-2"
            :disabled="working"
            @click="fileInput?.click()"
          >
            <Icon name="folder" :size="20" class="text-accent" />
            <span class="text-sm font-medium">{{ $t("profiles.csvPick") }}</span>
            <span class="text-xs text-muted">{{ $t("profiles.csvHint") }}</span>
          </button>
        </div>

        <div v-if="parsed" class="space-y-3 rounded-lg border border-border bg-surface-2/40 p-3.5">
          <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span class="font-semibold text-ok tabular-nums">
              {{ $t("profiles.csvSummary", { watched: parsed.watched.length, watchlist: parsed.watchlist.length }) }}
            </span>
            <span class="truncate text-muted">{{ parsed.filesUsed.join(" · ") }}</span>
          </div>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block">
              <span class="text-xs font-medium text-muted">{{ $t("profiles.csvUsernameLabel") }}</span>
              <input v-model="csvUsername" :disabled="working" autocomplete="off" spellcheck="false" class="input mt-1" placeholder="usuario" required />
            </label>
            <label class="block">
              <span class="text-xs font-medium text-muted">{{ $t("profiles.csvDisplayLabel") }}</span>
              <input v-model="csvDisplay" :disabled="working" autocomplete="off" class="input mt-1" />
            </label>
          </div>
        </div>
      </form>
      <p v-if="csvError" class="notice notice-danger mt-4" role="alert">{{ csvError }}</p>
    </template>

    <template #footer>
      <button class="btn btn-ghost" :disabled="working" @click="emit('close')">{{ $t("common.cancel") }}</button>
      <button v-if="tab === 'online'" type="submit" form="add-profile" class="btn btn-primary" :disabled="working || !input.trim()">
        <Icon name="plus" :size="16" />{{ $t("profiles.add") }}
      </button>
      <button v-else type="submit" form="import-csv-profile" class="btn btn-primary" :disabled="working || !parsed || !csvUsername.trim()">
        <Icon name="download" :size="16" />{{ $t("profiles.csvImport") }}
      </button>
    </template>
  </Modal>
</template>
