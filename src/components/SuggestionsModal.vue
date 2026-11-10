<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { progressPct, syncSteps, useProfilesStore, type Suggested } from "../stores/profiles";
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
const scan = ref<{ kind: string; page: number; count: number } | null>(null);
const query = ref("");
let unlisten: UnlistenFn | null = null;
onUnmounted(() => unlisten?.());

async function load(refresh: boolean) {
  loading.value = true;
  error.value = null;
  scan.value = null;
  try {
    unlisten ??= await listen<{ kind: string; page: number; count: number }>("suggest-progress", (e) => (scan.value = e.payload));
    const r = await invoke<{ items: Suggested[] }>("suggest_profiles", { refresh });
    items.value = r.items;
  } catch (e) {
    error.value = String(e);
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

const visible = computed(() => {
  const q = query.value.trim().toLowerCase();
  return (items.value ?? [])
    .filter((x) => !store.profiles.some((p) => p.username === x.username))
    .filter((x) => !q || x.username.includes(q) || (x.displayName ?? "").toLowerCase().includes(q));
});
</script>

<template>
  <Modal
    :open="open"
    :title="$t('suggest.title')"
    :description="store.main ? $t('suggest.help', { name: store.main.displayName ?? store.main.username }) : ''"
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
      <input v-model="query" type="search" class="input mb-3" :placeholder="$t('suggest.search')" :aria-label="$t('suggest.search')" />
      <ul class="grid gap-2 sm:grid-cols-2">
        <li v-for="s in visible" :key="s.username" class="rounded-md border border-border p-2.5">
          <div class="flex items-center gap-3">
            <Avatar :src="s.avatarUrl" :name="s.displayName ?? s.username" :size="36" />
            <div class="min-w-0 flex-1">
              <div class="truncate text-sm font-medium">{{ s.displayName ?? s.username }}</div>
              <div class="truncate text-xs text-muted">@{{ s.username }}<span v-if="s.mutual"> · {{ $t("suggest.mutual") }}</span></div>
            </div>
            <button
              :disabled="!!store.syncing[s.username] || Object.keys(store.syncing).length > 0"
              class="btn btn-secondary btn-sm"
              @click="store.add(s.username)"
            >
              <Icon name="plus" :size="15" />{{ $t("common.add") }}
            </button>
          </div>
          <div v-if="store.syncing[s.username]" class="mt-2">
            <ProgressBar :value="progressPct(store.syncing[s.username])" :label="s.username" />
            <p class="mt-1 text-xs text-muted">{{ syncSteps(store.syncing[s.username]).current?.label }} · {{ progressPct(store.syncing[s.username]) }}%</p>
          </div>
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
