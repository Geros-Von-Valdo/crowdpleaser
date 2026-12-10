<script setup lang="ts">
import CheckPanel from "../components/CheckPanel.vue";
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api } from "../api";
import { shortDate } from "../lib/time";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import { usePostersStore } from "../stores/posters";
import { useImdbStore } from "../stores/imdb";
import { useUiStore } from "../stores/ui";
import AddProfileModal from "../components/AddProfileModal.vue";
import Avatar from "../components/Avatar.vue";
import EmptyState from "../components/EmptyState.vue";
import Icon from "../components/Icon.vue";
import PageHeader from "../components/PageHeader.vue";
import ProfileCard from "../components/ProfileCard.vue";
import ProgressBar from "../components/ProgressBar.vue";

const store = useProfilesStore();
const posters = usePostersStore();
const imdb = useImdbStore();
const ui = useUiStore();

const addOpen = ref(false);

onMounted(() => {
  store.init();
  posters.init();
  imdb.init();
});

// perfis em importação que ainda não estão na lista
const incoming = computed(() =>
  Object.entries(store.syncing)
    .filter(([name]) => !store.profiles.some((p) => p.username === name))
    .map(([name, p]) => ({ name, ...syncSteps(p) })),
);

// fila de download só de perfis novos: os que já estão na lista mostram "na fila" no próprio card
const queuedNew = computed(() => store.queue.filter((name) => !store.profiles.some((p) => p.username === name)));

// match de cada perfil com o perfil principal (métrica principal do aplicativo)
const matches = ref<Record<number, number>>({});
let latest = 0; // só a resposta mais recente atualiza a tela
watch(
  () => [store.profiles.map((p) => p.id + ":" + p.watchedCount + ":" + p.watchlistCount).join(","), store.mainId],
  async () => {
    const mine = ++latest;
    const main = store.mainId;
    if (main === null || store.profiles.length < 2) {
      matches.value = {};
      return;
    }
    let m: Record<number, number> = {};
    try {
      const c = await api.compareProfiles([main, ...store.profiles.map((p) => p.id).filter((id) => id !== main)]);
      for (const p of c.pairs) {
        if (p.a === main) m[p.b] = p.matchPct;
        else if (p.b === main) m[p.a] = p.matchPct;
      }
    } catch {
      m = {};
    }
    if (mine === latest) matches.value = m;
  },
  { immediate: true },
);
const busy = computed(() => imdb.running || posters.running);

// resumo dinâmico no lugar de um texto fixo: quantos perfis e quando foi o último download
const { t } = useI18n();
const summary = computed(() => {
  const n = store.profiles.length;
  if (!n) return "";
  const last = store.profiles.map((p) => p.lastSyncedAt ?? "").sort().pop();
  const parts = [t("profiles.count", { n }, n)];
  if (last) parts.push(t("profiles.lastDownload", { when: shortDate(last) }));
  return parts.join(" · ");
});
</script>

<template>
  <section>
    <PageHeader :title="$t('profiles.title')" :description="summary">
      <button
        v-if="store.profiles.length"
        class="btn btn-secondary"
        :disabled="store.checkingAll"
        :title="$t('status.checkAllHint')"
        :aria-label="$t('status.checkAllHint')"
        @click="store.checkAll()"
      >
        <Icon name="scan" :size="16" :class="store.checkingAll ? 'animate-pulse' : ''" />
      </button>
      <!-- baixando: o mesmo lugar vira "Cancelar" (fila + download em andamento) -->
      <button
        v-if="store.busy"
        class="btn btn-secondary"
        :title="$t('sync.cancelAllHint')"
        :disabled="store.cancelling.size > 0 && !store.queue.length"
        @click="store.cancelAll()"
      >
        <Icon name="x" :size="16" />{{ store.cancelling.size && !store.queue.length ? $t("sync.cancelling") : $t("common.cancel") }}
        <span class="badge tabular-nums" :title="$t('profiles.syncingAll', { n: store.queue.length + Object.keys(store.syncing).length })">
          {{ store.queue.length + Object.keys(store.syncing).length }}
        </span>
      </button>
      <button
        v-else-if="store.profiles.length"
        class="btn btn-secondary"
        :disabled="store.resting"
        :title="store.resting ? $t('sync.wait') : $t('profiles.syncAllHint')"
        @click="store.syncAll()"
      >
        <Icon name="refresh" :size="16" />{{ $t("profiles.syncAll") }}
      </button>
      <button class="btn btn-secondary" @click="ui.dataOpen = true">
        <Icon name="database" :size="16" />{{ $t("profiles.data") }}
        <span v-if="busy" class="h-2 w-2 animate-pulse rounded-full bg-accent" aria-hidden="true" />
      </button>
      <button class="btn btn-secondary" :disabled="!store.main" @click="ui.suggestOpen = true">
        <Icon name="users" :size="16" />{{ $t("profiles.suggestions") }}
        <span v-if="store.queue.length" class="badge badge-accent tabular-nums">{{ store.queue.length }}</span>
      </button>
      <button class="btn btn-primary" @click="addOpen = true"><Icon name="plus" :size="16" />{{ $t("profiles.add") }}</button>
    </PageHeader>

    <div class="space-y-3">
      <CheckPanel />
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

      <!-- perfis na fila de download (ainda não começaram) -->
      <div v-for="name in queuedNew" :key="'q:' + name" class="card flex items-center gap-3 p-4">
        <Avatar :name="name" :size="36" />
        <div class="min-w-0 flex-1">
          <div class="truncate font-medium">{{ name }}</div>
          <div class="truncate text-xs text-muted">{{ $t("suggest.position", { n: store.queue.indexOf(name) + 1 }) }}</div>
        </div>
        <button class="btn btn-ghost btn-sm" @click="ui.suggestOpen = true">{{ $t("profiles.suggestions") }}</button>
        <button class="btn btn-ghost btn-sm !px-2" :title="$t('suggest.unqueue')" :aria-label="$t('suggest.unqueue')" @click="store.dequeue(name)">
          <Icon name="x" :size="15" />
        </button>
      </div>

      <EmptyState
        v-if="!store.profiles.length && !incoming.length && !queuedNew.length"
        icon="users"
        :title="$t('profiles.empty')"
        :text="$t('profiles.emptyText')"
      >
        <button class="btn btn-primary" @click="addOpen = true"><Icon name="plus" :size="16" />{{ $t("profiles.add") }}</button>
      </EmptyState>
    </div>

    <AddProfileModal :open="addOpen" @close="addOpen = false" />
  </section>
</template>
