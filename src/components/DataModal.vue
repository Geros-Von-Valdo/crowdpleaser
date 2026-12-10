<script setup lang="ts">
import { computed } from "vue";
import { errorText } from "../api";
import { fmtBytes } from "../lib/format";
import { displayName } from "../lib/profile";
import { timeAgo, fullDate } from "../lib/time";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import { usePostersStore } from "../stores/posters";
import { useImdbStore } from "../stores/imdb";
import { useUiStore } from "../stores/ui";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import InfoTip from "./InfoTip.vue";
import Modal from "./Modal.vue";
import ProfileStatus from "./ProfileStatus.vue";
import CheckPanel from "./CheckPanel.vue";
import ProgressBar from "./ProgressBar.vue";
import StepList from "./StepList.vue";

/** Tudo o que o app baixa, num lugar só: perfis (Letterboxd), dados do IMDb e pôsteres. */
const ui = useUiStore();
const profiles = useProfilesStore();
const posters = usePostersStore();
const imdb = useImdbStore();

const rows = computed(() =>
  profiles.ordered.map((p) => {
    const s = profiles.syncing[p.username];
    return { p, sync: s ? syncSteps(s) : null };
  }),
);
// perfis novos ainda sem linha na lista
const incoming = computed(() =>
  Object.entries(profiles.syncing)
    .filter(([name]) => !profiles.profiles.some((p) => p.username === name))
    .map(([name, s]) => ({ name, ...syncSteps(s) })),
);
const imdbDone = computed(() => imdb.progress.total - imdb.progress.pending - (imdb.cache?.unmatched ?? 0));
// sem dados = ainda não procurados + não localizados
const missingCount = computed(() => imdb.progress.pending + (imdb.cache?.unmatched ?? 0));
const showImdbSteps = computed(() => imdb.running || ["finished", "error", "stopped"].includes(imdb.progress.state));
</script>

<template>
  <Modal :open="ui.dataOpen" :title="$t('data.title')" size="lg" @close="ui.dataOpen = false">
    <div class="space-y-7">
      <!-- perfis (Letterboxd) -->
      <section>
        <div class="mb-2 flex items-center justify-between gap-3">
          <h3 class="section-title flex items-center gap-1.5">{{ $t("data.profiles") }} <InfoTip :text="$t('data.profilesHelp')" /></h3>
          <button v-if="profiles.profiles.length" class="btn btn-secondary btn-sm" :disabled="profiles.checkingAll" @click="profiles.checkAll()">
            <Icon name="scan" :size="15" :class="profiles.checkingAll ? 'animate-pulse' : ''" />{{ $t("status.checkAll") }}
          </button>
        </div>
        <CheckPanel class="mb-2" />
        <ul class="divide-y divide-border rounded-lg border border-border">
          <li v-for="{ p, sync } in rows" :key="p.id" class="px-3 py-2.5">
            <div class="flex items-center gap-3">
              <Avatar :src="p.avatarUrl" :name="displayName(p)" :size="28" />
              <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ displayName(p) }}</span>
              <span v-if="sync" class="text-xs font-semibold tabular-nums text-accent">{{ sync.pct }}%</span>
              <ProfileStatus v-else :profile="p" :checking="profiles.checking.has(p.id)" />
              <button
                v-if="sync || profiles.queue.includes(p.username)"
                class="btn btn-ghost btn-sm !px-2 hover:!text-danger"
                :title="$t('sync.cancel')"
                :aria-label="$t('sync.cancel')"
                @click="profiles.cancelSync(p.username)"
              >
                <Icon name="x" :size="15" />
              </button>
              <button
                v-else
                class="btn btn-ghost btn-sm !px-2"
                :title="$t('profiles.resync')"
                :aria-label="$t('profiles.resync')"
                @click="profiles.resync(p)"
              >
                <Icon name="refresh" :size="15" />
              </button>
            </div>
            <div v-if="sync" class="mt-2 pl-10">
              <ProgressBar :value="sync.pct" :label="displayName(p)" />
              <p class="mt-1 text-xs text-muted">{{ sync.current?.label }}<template v-if="sync.current?.detail"> · {{ sync.current.detail }}</template></p>
            </div>
          </li>
          <li v-for="i in incoming" :key="i.name" class="px-3 py-2.5">
            <div class="flex items-center gap-3">
              <Avatar :name="i.name" :size="28" />
              <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ i.name }}</span>
              <span class="text-xs font-semibold tabular-nums text-accent">{{ i.pct }}%</span>
            </div>
            <ProgressBar :value="i.pct" :label="i.name" class="mt-2" />
          </li>
          <li v-if="!rows.length && !incoming.length" class="px-3 py-3 text-sm text-muted">{{ $t("profiles.empty") }}</li>
        </ul>
      </section>

      <!-- IMDb -->
      <section>
        <div class="mb-2 flex items-center justify-between gap-3">
          <h3 class="section-title flex items-center gap-1.5">{{ $t("imdb.title") }} <InfoTip :text="$t('imdb.help')" /></h3>
          <button v-if="imdb.running" class="btn btn-secondary btn-sm" @click="imdb.stop()">{{ $t("imdb.cancel") }}</button>
          <button v-else :disabled="imdb.upToDate" class="btn btn-primary btn-sm" @click="imdb.start()">
            <Icon :name="imdb.upToDate && imdb.progress.total > 0 ? 'check' : 'download'" :size="15" />
            {{ imdb.upToDate && imdb.progress.total > 0 ? $t("imdb.allImported") : $t("imdb.importNow") }}
          </button>
        </div>

        <dl class="grid gap-x-6 gap-y-1.5 text-sm sm:grid-cols-3">
          <div>
            <dt class="text-xs text-muted">{{ $t("imdb.coverage") }}</dt>
            <dd class="flex flex-wrap items-baseline gap-x-2 tabular-nums">
              {{ imdbDone }} / {{ imdb.progress.total }}
              <button
                v-if="missingCount > 0"
                class="cursor-pointer text-xs font-medium text-accent underline-offset-2 hover:underline"
                aria-haspopup="dialog"
                @click="ui.showMissing(null)"
              >
                {{ $t("imdb.seeMissing", { n: missingCount }, missingCount) }}
              </button>
            </dd>
          </div>
          <div>
            <dt class="text-xs text-muted">{{ $t("imdb.files") }}</dt>
            <dd class="tabular-nums" :title="imdb.cache?.complete ? fmtBytes(imdb.cache.totalBytes) : ''">
              <template v-if="imdb.cache?.complete">
                {{ fmtBytes(imdb.cache.totalBytes) }}<template v-if="imdb.cache.ageDays !== null"> · {{ $t("imdb.ageShort", { days: imdb.cache.ageDays }, imdb.cache.ageDays) }}</template>
              </template>
              <template v-else>{{ $t("imdb.notDownloadedShort") }}</template>
            </dd>
          </div>
          <div>
            <dt class="text-xs text-muted">{{ $t("data.lastRun") }}</dt>
            <dd :title="fullDate(imdb.progress.lastFinishedAt)">{{ imdb.progress.lastFinishedAt ? timeAgo(imdb.progress.lastFinishedAt) : "—" }}</dd>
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
          <span class="flex gap-2">
            <button class="btn btn-secondary btn-sm" aria-haspopup="dialog" @click="ui.showMissing(null)">{{ $t("imdb.seeList") }}</button>
            <button class="btn btn-secondary btn-sm" @click="imdb.retryUnmatched()">{{ $t("imdb.retry") }}</button>
          </span>
        </div>
        <p v-if="!imdb.running && imdb.progress.pending === 0 && imdb.progress.castPending > 0" class="help mt-3">
          {{ $t("imdb.castPending", { n: imdb.progress.castPending }, imdb.progress.castPending) }}
        </p>
        <p v-if="imdb.progress.state === 'error' && imdb.progress.error" class="notice notice-danger mt-3" role="alert">{{ errorText(imdb.progress.error) }}</p>
        <p v-if="imdb.error" class="notice notice-danger mt-3" role="alert">{{ imdb.error }}</p>
      </section>

      <!-- pôsteres -->
      <section>
        <div class="mb-2 flex items-center justify-between gap-3">
          <h3 class="section-title flex items-center gap-1.5">{{ $t("posters.title") }} <InfoTip :text="$t('posters.help')" /></h3>
          <button v-if="posters.running" class="btn btn-secondary btn-sm" @click="posters.stop()">{{ $t("posters.pause") }}</button>
          <button v-else :disabled="posters.pending === 0 || posters.progress.total === 0" class="btn btn-secondary btn-sm" @click="posters.start()">
            <Icon name="download" :size="15" />{{ posters.progress.done > 0 ? $t("posters.resume") : $t("posters.all") }}
          </button>
        </div>
        <p v-if="posters.progress.total === 0" class="text-sm text-muted">{{ $t("posters.stepOne") }}</p>
        <template v-else>
          <div class="mb-1.5 flex items-baseline justify-between gap-3 text-sm">
            <span class="tabular-nums text-muted">{{ posters.progress.done }} / {{ posters.progress.total }}</span>
            <span class="font-semibold tabular-nums">{{ Math.floor(posters.pct) }}%</span>
          </div>
          <ProgressBar :value="posters.pct" :label="$t('posters.title')" />
          <p class="mt-1.5 flex flex-wrap justify-between gap-x-4 text-xs text-muted">
            <span>
              <template v-if="posters.running && posters.progress.current">{{ $t("posters.searching", { title: posters.progress.current }) }}</template>
              <template v-else-if="posters.pending > 0">{{ $t("posters.remaining", { count: posters.pending, min: posters.etaMinutes }) }}</template>
              <template v-else>{{ $t("posters.allDone") }}</template>
            </span>
            <span v-if="posters.progress.lastFinishedAt" :title="fullDate(posters.progress.lastFinishedAt)">
              {{ $t("data.lastRun") }}: {{ timeAgo(posters.progress.lastFinishedAt) }}
            </span>
          </p>
        </template>
        <p v-if="['blocked', 'error'].includes(posters.progress.state) && posters.progress.error" class="notice notice-danger mt-3" role="alert">{{ errorText(posters.progress.error) }}</p>
        <p v-if="posters.error" class="notice notice-danger mt-3" role="alert">{{ posters.error }}</p>
      </section>
    </div>
    <template #footer>
      <button class="btn btn-secondary" @click="ui.dataOpen = false">{{ $t("common.close") }}</button>
    </template>
  </Modal>
</template>
