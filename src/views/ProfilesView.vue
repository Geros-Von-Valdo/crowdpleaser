<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Comparison } from "../types";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import { useEnrichStore } from "../stores/enrich";
import { useImdbStore } from "../stores/imdb";
import { useUiStore } from "../stores/ui";
import AddProfileModal from "../components/AddProfileModal.vue";
import Avatar from "../components/Avatar.vue";
import EmptyState from "../components/EmptyState.vue";
import Icon from "../components/Icon.vue";
import PageHeader from "../components/PageHeader.vue";
import ProfileCard from "../components/ProfileCard.vue";
import ProgressBar from "../components/ProgressBar.vue";
import SuggestionsModal from "../components/SuggestionsModal.vue";

const store = useProfilesStore();
const enrich = useEnrichStore();
const imdb = useImdbStore();
const ui = useUiStore();

const addOpen = ref(false);
const suggestOpen = ref(false);

onMounted(() => {
  store.init();
  enrich.init();
  imdb.init();
});

// perfis em importação que ainda não estão na lista
const incoming = computed(() =>
  Object.entries(store.syncing)
    .filter(([name]) => !store.profiles.some((p) => p.username === name))
    .map(([name, p]) => ({ name, ...syncSteps(p) })),
);

// match de cada perfil com o perfil principal (métrica principal do aplicativo)
const matches = ref<Record<number, number>>({});
watch(
  () => [store.profiles.map((p) => p.id + ":" + p.watchedCount + ":" + p.watchlistCount).join(","), store.mainId],
  async () => {
    const main = store.mainId;
    if (main === null || store.profiles.length < 2) {
      matches.value = {};
      return;
    }
    try {
      const c = await invoke<Comparison>("compare_profiles", { ids: [main, ...store.profiles.map((p) => p.id).filter((id) => id !== main)] });
      const m: Record<number, number> = {};
      for (const p of c.pairs) {
        if (p.a === main) m[p.b] = p.matchPct;
        else if (p.b === main) m[p.a] = p.matchPct;
      }
      matches.value = m;
    } catch {
      matches.value = {};
    }
  },
  { immediate: true },
);
const busy = computed(() => imdb.running || enrich.running);
</script>

<template>
  <section>
    <PageHeader :title="$t('profiles.title')" :description="$t('profiles.description')">
      <button class="btn btn-secondary" @click="ui.dataOpen = true">
        <Icon name="database" :size="16" />{{ $t("profiles.data") }}
        <span v-if="busy" class="h-2 w-2 animate-pulse rounded-full bg-accent" aria-hidden="true" />
      </button>
      <button class="btn btn-secondary" :disabled="!store.main" @click="suggestOpen = true">
        <Icon name="users" :size="16" />{{ $t("profiles.suggestions") }}
      </button>
      <button class="btn btn-primary" @click="addOpen = true"><Icon name="plus" :size="16" />{{ $t("profiles.add") }}</button>
    </PageHeader>

    <div class="space-y-3">
      <ProfileCard v-if="store.main" :profile="store.main" main />
      <template v-if="store.others.length">
        <h2 class="section-title pt-3">{{ $t("profiles.others") }}</h2>
        <ProfileCard v-for="p in store.others" :key="p.id" :profile="p" :match="matches[p.id] ?? null" />
      </template>

      <!-- perfil novo em importação (ainda não está na lista) -->
      <div v-for="i in incoming" :key="i.name" class="card p-4">
        <div class="mb-3 flex items-center gap-3">
          <Avatar :name="i.name" :size="36" />
          <div class="min-w-0 flex-1">
            <div class="truncate font-medium">{{ i.name }}</div>
            <div class="truncate text-xs text-muted">{{ i.current?.label }}<template v-if="i.current?.detail"> · {{ i.current.detail }}</template></div>
          </div>
          <span class="text-sm font-semibold tabular-nums text-accent">{{ i.pct }}%</span>
        </div>
        <ProgressBar :value="i.pct" :label="i.name" />
      </div>

      <EmptyState
        v-if="!store.profiles.length && !incoming.length"
        icon="users"
        :title="$t('profiles.empty')"
        :text="$t('profiles.emptyText')"
      >
        <button class="btn btn-primary" @click="addOpen = true"><Icon name="plus" :size="16" />{{ $t("profiles.add") }}</button>
      </EmptyState>
    </div>

    <AddProfileModal :open="addOpen" @close="addOpen = false" />
    <SuggestionsModal :open="suggestOpen" @close="suggestOpen = false" />
  </section>
</template>
