<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { RouterLink } from "vue-router";
import { useProfilesStore } from "../stores/profiles";
import type { Stats } from "../types";
import BarList, { type BarItem } from "../components/BarList.vue";
import EmptyState from "../components/EmptyState.vue";
import PageHeader from "../components/PageHeader.vue";
import Panel from "../components/Panel.vue";
import PersonPicker from "../components/PersonPicker.vue";
import StatCard from "../components/StatCard.vue";

const profiles = useProfilesStore();
const selectedId = ref<number | null>(null);
const stats = ref<Stats | null>(null);
const error = ref<string | null>(null);

onMounted(async () => {
  await profiles.init();
  ensureSelected();
});

// o perfil principal é o padrão
function ensureSelected() {
  if (profiles.ordered.some((p) => p.id === selectedId.value)) return;
  selectedId.value = profiles.ordered[0]?.id ?? null;
}
watch(() => profiles.ordered.map((p) => p.id).join(","), ensureSelected);

watch(selectedId, async (id) => {
  stats.value = null;
  error.value = null;
  if (id === null) return;
  try {
    stats.value = await invoke<Stats>("profile_stats", { id });
  } catch (e) {
    error.value = String(e);
  }
});

const hint = (avg: number | null) => (avg === null ? undefined : `${avg.toFixed(2)}★`);
const toBars = (list: { name: string; count: number; avgRating: number | null }[]): BarItem[] =>
  list.map((i) => ({ name: i.name, count: i.count, hint: hint(i.avgRating) }));

const genres = computed(() => toBars(stats.value?.genres ?? []));
const directors = computed(() => toBars(stats.value?.directors ?? []));
const decades = computed(() => toBars(stats.value?.decades ?? []));
const maxRating = computed(() => Math.max(1, ...(stats.value?.ratings ?? []).map((r) => r.count)));
const hours = computed(() => Math.round((stats.value?.totals.totalRuntimeMinutes ?? 0) / 60));
const noDetails = computed(() => (stats.value?.genres.length ?? 0) === 0 && (stats.value?.totals.watched ?? 0) > 0);
</script>

<template>
  <section>
    <PageHeader :title="$t('analysis.title')" :description="$t('analysis.description')">
      <PersonPicker v-if="profiles.profiles.length" v-model="selectedId" :people="profiles.ordered" :main-id="profiles.mainId" :label="$t('analysis.person')" />
    </PageHeader>

    <EmptyState
      v-if="!profiles.profiles.length"
      icon="chart"
      :title="$t('group.addFirst')"
      :text="$t('group.addFirstText')"
    >
      <RouterLink to="/perfis" class="btn btn-primary">{{ $t("group.goProfiles") }}</RouterLink>
    </EmptyState>

    <template v-else>
      <p v-if="error" class="notice notice-danger mt-4" role="alert">{{ error }}</p>

      <template v-if="stats">
        <p v-if="stats.totals.pendingDetails > 0" class="notice notice-info mt-4">
          {{ $t("analysis.pending", { count: stats.totals.pendingDetails }, stats.totals.pendingDetails) }}
          <RouterLink to="/perfis" class="font-medium text-accent underline-offset-2 hover:underline">{{ $t("analysis.importLink") }}</RouterLink>
        </p>

        <div class="mt-5 grid gap-3 [grid-template-columns:repeat(auto-fit,minmax(10.5rem,1fr))]">
          <StatCard :label="$t('analysis.watched')" :value="stats.totals.watched" />
          <StatCard :label="$t('analysis.watchlist')" :value="stats.totals.watchlist" />
          <StatCard
            :label="$t('analysis.avg')"
            :value="stats.totals.avgRating === null ? '—' : stats.totals.avgRating.toFixed(2) + '★'"
            :hint="$t('analysis.ratedCount', { count: stats.totals.rated })"
          />
          <StatCard :label="$t('analysis.liked')" :value="stats.totals.liked" />
          <StatCard :label="$t('analysis.time')" :value="hours + ' h'" :hint="$t('analysis.timeHint')" />
        </div>

        <p v-if="noDetails" class="help mt-5">{{ $t("analysis.chartsLater") }}</p>

        <div class="mt-5 grid gap-4 xl:grid-cols-2">
          <Panel :title="$t('analysis.genres')"><BarList :items="genres" /></Panel>
          <Panel :title="$t('analysis.directors')"><BarList :items="directors" /></Panel>
          <Panel :title="$t('analysis.decades')"><BarList :items="decades" /></Panel>
          <Panel :title="$t('analysis.ratings')">
            <div v-if="stats.totals.rated" class="flex h-36 items-end gap-1.5" role="img" :aria-label="$t('analysis.ratings')">
              <div v-for="r in stats.ratings" :key="r.stars" class="flex flex-1 flex-col items-center justify-end gap-1">
                <span class="text-[11px] tabular-nums text-muted">{{ r.count || "" }}</span>
                <div class="w-full rounded-t bg-accent" :style="{ height: Math.max(r.count ? 3 : 0, (r.count / maxRating) * 92) + 'px' }" />
                <span class="text-[11px] text-muted">{{ r.stars }}★</span>
              </div>
            </div>
            <p v-else class="help">{{ $t("analysis.noRated") }}</p>
          </Panel>
        </div>
      </template>
    </template>
  </section>
</template>
