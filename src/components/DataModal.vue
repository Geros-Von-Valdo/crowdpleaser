<script setup lang="ts">
import { computed } from "vue";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import { useEnrichStore } from "../stores/enrich";
import { useImdbStore } from "../stores/imdb";
import { useUiStore } from "../stores/ui";
import { fmtBytes } from "../format";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";
import ProgressBar from "./ProgressBar.vue";
import StepList from "./StepList.vue";

const ui = useUiStore();
const profiles = useProfilesStore();
const enrich = useEnrichStore();
const imdb = useImdbStore();

const syncs = computed(() => Object.entries(profiles.syncing).map(([name, p]) => ({ name, ...syncSteps(p) })));
const posterPct = computed(() => (enrich.progress.total ? (enrich.progress.done / enrich.progress.total) * 100 : 0));
const imdbDone = computed(() => imdb.progress.total - imdb.progress.pending);
const showImdbSteps = computed(() => imdb.running || imdb.progress.state === "finished" || imdb.progress.state === "error" || imdb.progress.state === "stopped");
</script>

<template>
  <Modal :open="ui.dataOpen" :title="$t('data.title')" :description="$t('data.description')" size="lg" @close="ui.dataOpen = false">
    <div class="space-y-6">
      <!-- sincronização de perfis -->
      <section v-if="syncs.length">
        <h3 class="section-title mb-3">{{ $t("data.sync") }}</h3>
        <div class="space-y-4">
          <div v-for="s in syncs" :key="s.name" class="rounded-lg border border-border p-4">
            <div class="mb-3 flex items-center justify-between gap-3">
              <span class="font-medium">{{ s.name }}</span>
              <span class="text-sm font-semibold tabular-nums text-accent">{{ s.pct }}%</span>
            </div>
            <ProgressBar :value="s.pct" :label="s.name" class="mb-4" />
            <StepList :steps="s.steps" />
          </div>
        </div>
      </section>

      <!-- IMDb -->
      <section>
        <div class="mb-1 flex items-center justify-between gap-3">
          <h3 class="section-title">{{ $t("imdb.title") }}</h3>
          <div class="flex gap-2">
            <button v-if="imdb.running" class="btn btn-secondary btn-sm" @click="imdb.stop()">{{ $t("imdb.cancel") }}</button>
            <button v-else :disabled="imdb.progress.pending === 0" class="btn btn-primary btn-sm" @click="imdb.start()">
              <Icon :name="imdb.progress.pending === 0 && imdb.progress.total > 0 ? 'check' : 'download'" :size="15" />
              {{ imdb.progress.pending === 0 && imdb.progress.total > 0 ? $t("imdb.allImported") : $t("imdb.importNow") }}
            </button>
          </div>
        </div>
        <p class="help">{{ $t("imdb.help") }}</p>

        <dl class="mt-3 grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
          <div class="flex justify-between gap-3">
            <dt class="text-muted">{{ $t("imdb.coverage") }}</dt>
            <dd class="tabular-nums">{{ imdbDone }} / {{ imdb.progress.total }}</dd>
          </div>
          <div class="flex justify-between gap-3">
            <dt class="text-muted">{{ $t("imdb.storage") }}</dt>
            <dd class="tabular-nums">
              <template v-if="imdb.cache?.complete">{{ fmtBytes(imdb.cache.totalBytes) }}<template v-if="imdb.cache.ageDays !== null"> · {{ $t("imdb.ageShort", { days: imdb.cache.ageDays }) }}</template></template>
              <template v-else>{{ $t("imdb.notDownloadedShort") }}</template>
            </dd>
          </div>
        </dl>

        <div v-if="imdb.running" class="mt-4">
          <div class="mb-1.5 flex items-baseline justify-between text-sm">
            <span class="text-muted">{{ $t("data.overall") }}</span>
            <span class="font-semibold tabular-nums">{{ imdb.overallPct ?? 0 }}%</span>
          </div>
          <ProgressBar :value="imdb.overallPct" :label="$t('data.overall')" />
        </div>

        <div v-if="showImdbSteps" class="mt-4 rounded-lg border border-border p-4">
          <StepList :steps="imdb.steps" />
        </div>

        <div v-if="imdb.cache && imdb.cache.unmatched > 0 && !imdb.running" class="notice notice-info mt-3 flex flex-wrap items-center justify-between gap-2">
          <span>{{ $t("imdb.unmatched", { count: imdb.cache.unmatched }, imdb.cache.unmatched) }}</span>
          <button class="btn btn-secondary btn-sm" @click="imdb.retryUnmatched()">{{ $t("imdb.retry") }}</button>
        </div>
        <p v-if="imdb.progress.state === 'error' && imdb.progress.message" class="notice notice-danger mt-3" role="alert">{{ imdb.progress.message }}</p>
        <p v-if="imdb.error" class="notice notice-danger mt-3" role="alert">{{ imdb.error }}</p>
      </section>

      <!-- pôsteres -->
      <section>
        <div class="mb-1 flex items-center justify-between gap-3">
          <h3 class="section-title">{{ $t("posters.title") }}</h3>
          <button v-if="enrich.running" class="btn btn-secondary btn-sm" @click="enrich.stop()">{{ $t("posters.pause") }}</button>
          <button v-else :disabled="enrich.pending === 0 || enrich.progress.total === 0" class="btn btn-secondary btn-sm" @click="enrich.start()">
            {{ enrich.progress.done > 0 ? $t("posters.resume") : $t("posters.all") }}
          </button>
        </div>
        <p class="help">{{ $t("posters.help") }}</p>
        <p v-if="enrich.progress.total === 0" class="mt-2 text-sm text-muted">{{ $t("posters.stepOne") }}</p>
        <div v-else class="mt-3">
          <div class="mb-1.5 flex items-baseline justify-between text-sm">
            <span class="text-muted">{{ $t("posters.progress", { done: enrich.progress.done, total: enrich.progress.total, pct: Math.floor(posterPct) }) }}</span>
            <span class="font-semibold tabular-nums">{{ Math.floor(posterPct) }}%</span>
          </div>
          <ProgressBar :value="posterPct" :label="$t('posters.title')" />
          <p class="mt-1.5 text-xs text-muted">
            <template v-if="enrich.running && enrich.progress.current">{{ $t("posters.searching", { title: enrich.progress.current }) }} · </template>
            <template v-if="enrich.pending > 0">{{ $t("posters.remaining", { count: enrich.pending, min: enrich.etaMinutes }) }}</template>
            <template v-else>{{ $t("posters.allDone") }}</template>
          </p>
        </div>
        <p v-if="['blocked', 'error'].includes(enrich.progress.state) && enrich.progress.message" class="notice notice-danger mt-3" role="alert">{{ enrich.progress.message }}</p>
        <p v-if="enrich.error" class="notice notice-danger mt-3" role="alert">{{ enrich.error }}</p>
      </section>
    </div>
    <template #footer>
      <button class="btn btn-secondary" @click="ui.dataOpen = false">{{ $t("common.close") }}</button>
    </template>
  </Modal>
</template>
