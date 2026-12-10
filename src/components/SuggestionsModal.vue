<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText, onEvent } from "../api";
import { displayName } from "../lib/profile";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import type { Suggested, SuggestProgress } from "../types";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";
import ProgressBar from "./ProgressBar.vue";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();
const store = useProfilesStore();

const items = ref<Suggested[] | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const scan = ref<SuggestProgress | null>(null);
let unlisten: UnlistenFn | null = null;
onUnmounted(() => unlisten?.());

async function load(refresh: boolean) {
  loading.value = true;
  error.value = null;
  scan.value = null;
  try {
    unlisten ??= await onEvent("suggest-progress", (p) => (scan.value = p));
    items.value = (await api.suggestProfiles(refresh)).items;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

// ao abrir, mostra o resultado salvo (se houver) sem novas requisições ao site
watch(
  () => props.open,
  (o) => {
    if (o && !items.value && !loading.value && store.main) load(false);
  },
);

// quem já é perfil some da lista, menos quem acabou de ser adicionado por aqui (mostra "adicionado")
const visible = computed(() => {
  const have = new Set(store.profiles.map((p) => p.username));
  return (items.value ?? []).filter((x) => store.recentlyAdded.has(x.username) || !have.has(x.username));
});

/** progresso de quem está baixando, calculado uma vez por evento (não por item da lista) */
const progress = computed(() => {
  const out: Record<string, { pct: number | null; label?: string; detail?: string }> = {};
  for (const [name, p] of Object.entries(store.syncing)) {
    const s = syncSteps(p);
    out[name] = { pct: s.pct, label: s.current?.label, detail: s.current?.detail };
  }
  return out;
});

/** Situação de cada sugestão: baixando, na fila (posição), erro, adicionado ou disponível. */
function stateOf(username: string) {
  if (store.syncing[username]) return "syncing" as const;
  if (store.queue.includes(username)) return "queued" as const;
  if (store.failures[username]) return "failed" as const;
  if (store.recentlyAdded.has(username)) return "added" as const;
  return "idle" as const;
}
const current = computed(() => Object.keys(store.syncing)[0] ?? null);
</script>

<template>
  <Modal
    :open="open"
    :title="$t('suggest.title')"
    :description="store.main ? $t('suggest.help', { name: displayName(store.main) }) : ''"
    size="lg"
    @close="emit('close')"
  >
    <div v-if="loading">
      <div class="mb-1.5 text-sm text-muted">
        {{ scan ? $t("suggest.progress", { kind: $t(`suggest.${scan.kind}`), page: scan.page, count: scan.count }) : $t("suggest.starting") }}
      </div>
      <ProgressBar :value="null" :label="$t('suggest.title')" />
    </div>
    <p v-if="error" class="notice notice-danger" role="alert">{{ error }}</p>

    <template v-if="items && !loading">
      <div v-if="current || store.queue.length" class="notice notice-info mb-3 space-y-2" role="status" aria-live="polite">
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span class="h-2 w-2 animate-pulse rounded-full bg-accent" aria-hidden="true" />
          <span v-if="current" class="font-medium">{{ $t("suggest.downloading", { name: current }) }}</span>
          <span v-else class="font-medium">{{ $t("suggest.startingNext") }}</span>
          <span v-if="current && progress[current]" class="text-muted">
            {{ progress[current].label }}<template v-if="progress[current].detail"> · {{ progress[current].detail }}</template>
          </span>
          <span v-if="current && progress[current]" class="ml-auto font-semibold tabular-nums text-accent">{{ progress[current].pct ?? 0 }}%</span>
          <button class="btn btn-secondary btn-sm" @click="store.cancelAll()"><Icon name="x" :size="14" />{{ $t("sync.cancelAll") }}</button>
        </div>
        <ProgressBar v-if="current" :value="progress[current]?.pct ?? null" :label="current" />
        <div class="text-xs text-muted">
          <template v-if="store.queue.length">{{ $t("suggest.queued", { n: store.queue.length }, store.queue.length) }} · </template>{{ $t("suggest.queueHint") }}
        </div>
      </div>
      <ul class="grid gap-2 sm:grid-cols-2">
        <li v-for="s in visible" :key="s.username" class="rounded-md border border-border p-2.5">
          <div class="flex items-center gap-3">
            <Avatar :src="s.avatarUrl" :name="displayName(s)" :size="36" />
            <div class="min-w-0 flex-1">
              <div class="truncate text-sm font-medium">{{ displayName(s) }}</div>
              <div class="truncate text-xs text-muted">@{{ s.username }}<span v-if="s.mutual"> · {{ $t("suggest.mutual") }}</span></div>
            </div>
            <button v-if="stateOf(s.username) === 'idle'" class="btn btn-secondary btn-sm" @click="store.add(s.username)">
              <Icon name="plus" :size="15" />{{ $t("common.add") }}
            </button>
            <span v-else-if="stateOf(s.username) === 'queued'" class="flex items-center gap-1">
              <span class="badge badge-muted whitespace-nowrap">
                <Icon name="clock" :size="12" />{{ $t("suggest.position", { n: store.queue.indexOf(s.username) + 1 }) }}
              </span>
              <button class="btn btn-ghost btn-sm !px-1.5" :title="$t('suggest.unqueue')" :aria-label="$t('suggest.unqueue')" @click="store.dequeue(s.username)">
                <Icon name="x" :size="14" />
              </button>
            </span>
            <span v-else-if="stateOf(s.username) === 'syncing'" class="badge badge-accent whitespace-nowrap">
              <Icon name="download" :size="12" class="animate-pulse" />{{ $t("suggest.downloadingShort", { pct: progress[s.username]?.pct ?? 0 }) }}
            </span>
            <span v-else-if="stateOf(s.username) === 'added'" class="badge badge-ok whitespace-nowrap"><Icon name="check" :size="12" />{{ $t("suggest.added") }}</span>
            <button v-else-if="stateOf(s.username) === 'failed'" class="btn btn-secondary btn-sm" @click="store.add(s.username)">
              <Icon name="refresh" :size="15" />{{ $t("suggest.retry") }}
            </button>
          </div>
          <div v-if="progress[s.username]" class="mt-2">
            <ProgressBar :value="progress[s.username].pct" :label="s.username" />
            <p class="mt-1 text-xs text-muted">
              {{ progress[s.username].label }}
              <template v-if="progress[s.username].detail"> · {{ progress[s.username].detail }}</template>
              · {{ progress[s.username].pct }}%
            </p>
          </div>
          <p v-if="stateOf(s.username) === 'failed'" class="mt-2 flex items-start gap-1.5 text-xs text-danger" role="alert">
            <Icon name="alert" :size="13" class="mt-px shrink-0" />{{ store.failures[s.username] }}
          </p>
        </li>
      </ul>
      <p v-if="!visible.length" class="help py-6 text-center">{{ $t("suggest.empty") }}</p>
    </template>

    <template #footer>
      <button v-if="items" :disabled="loading" class="btn btn-ghost" @click="load(true)">
        <Icon name="refresh" :size="15" />{{ $t("suggest.refresh") }}
      </button>
      <button class="btn btn-secondary" @click="emit('close')">{{ $t("common.close") }}</button>
    </template>
  </Modal>
</template>
