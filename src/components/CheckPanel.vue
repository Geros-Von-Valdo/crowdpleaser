<script setup lang="ts">
import { computed, watch } from "vue";
import { useProfilesStore } from "../stores/profiles";
import Icon from "./Icon.vue";
import ProgressBar from "./ProgressBar.vue";

/**
 * Rodada de verificação dos perfis: barra com %, quem está sendo conferido e em que etapa,
 * quantos faltam; no fim, o resumo (em dia / com mudanças / erro) e o atalho para atualizar
 * só os que mudaram.
 */
const store = useProfilesStore();

const run = computed(() => store.checkRun);
const running = computed(() => !!run.value && run.value.finishedAt === null);
const current = computed(() => store.profiles.find((p) => p.id === store.checkCurrent) ?? null);
const waiting = computed(() => store.checkQueue.length);

// rodada automática sem novidades: o resumo some sozinho
watch(
  () => run.value?.finishedAt,
  (at) => {
    const r = run.value;
    if (at && r && r.auto && !r.changed && !r.failed) setTimeout(() => store.dismissCheckRun(), 6000);
  },
);
</script>

<template>
  <div v-if="run" class="rounded-lg border border-border bg-surface px-4 py-3" role="status" aria-live="polite">
    <template v-if="running">
      <div class="mb-2 flex items-center gap-3">
        <Icon name="scan" :size="16" class="animate-pulse text-accent" />
        <p class="min-w-0 flex-1 truncate text-sm font-medium">
          {{ $t(run.auto ? "check.runningAuto" : "check.running") }}
        </p>
        <span class="text-sm font-semibold tabular-nums text-accent">{{ store.checkPct ?? 0 }}%</span>
        <button class="btn btn-ghost btn-sm" @click="store.stopChecks()">{{ $t("check.stop") }}</button>
      </div>
      <ProgressBar :value="store.checkPct" :label="$t('check.running')" />
      <p class="mt-1.5 text-xs text-muted">
        {{ $t("check.progress", { done: run.done, total: run.total }) }}
        <template v-if="current">
          · {{ $t("check.now", { name: current.displayName || current.username }) }}
          <template v-if="store.checkStep">({{ $t(`status.checkSteps.${store.checkStep.step}`) }}, {{ store.checkStep.step }}/{{ store.checkStep.steps }})</template>
        </template>
        <template v-if="waiting"> · {{ $t("check.waiting", { n: waiting }, waiting) }}</template>
        · {{ $t("check.paced") }}
      </p>
    </template>
    <div v-else class="flex flex-wrap items-center gap-x-3 gap-y-2">
      <Icon :name="run.changed || run.failed ? 'alert' : 'checkCircle'" :size="16" :class="run.changed || run.failed ? 'text-warn' : 'text-ok'" />
      <p class="min-w-0 flex-1 text-sm">
        <span class="font-medium">{{ $t("check.done") }}</span>
        <span class="text-muted">
          · {{ $t("check.ok", { n: run.ok }, run.ok) }}
          <template v-if="run.changed"> · <span class="font-medium text-warn">{{ $t("check.changed", { n: run.changed }, run.changed) }}</span></template>
          <template v-if="run.failed"> · <span class="font-medium text-danger">{{ $t("check.failed", { n: run.failed }, run.failed) }}</span></template>
        </span>
      </p>
      <button v-if="store.changedProfiles.length" class="btn btn-primary btn-sm" :disabled="store.busy" @click="store.syncChanged()">
        <Icon name="refresh" :size="15" />{{ $t("check.syncChanged", { n: store.changedProfiles.length }, store.changedProfiles.length) }}
      </button>
      <button class="btn btn-ghost btn-sm !px-2" :aria-label="$t('check.dismiss')" :title="$t('check.dismiss')" @click="store.dismissCheckRun()">
        <Icon name="x" :size="15" />
      </button>
    </div>
  </div>
</template>
