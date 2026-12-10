<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { errorText } from "../api";
import { profileHealth, type ProfileDiff } from "../lib/profileHealth";
import { fullDate, shortDate, timeAgo } from "../lib/time";
import { useProfilesStore } from "../stores/profiles";
import type { ErrorCode, ProfileSummary } from "../types";
import Icon from "./Icon.vue";

/**
 * Situação do perfil: selo (em dia / discrepante / erro / nunca baixado / verificando / na fila),
 * o que mudou em texto curto ao lado, e quando foi baixado e conferido.
 * `checking` é aceito por compatibilidade; o estado das filas (verificação e download) vem da store.
 */
const props = defineProps<{ profile: ProfileSummary; checking?: boolean }>();
const { t } = useI18n();
const store = useProfilesStore();

/** posição na fila de download (1, 2...) ou 0 se não está na fila */
const downloadPos = computed(() => store.queue.indexOf(props.profile.username) + 1);

/** verificando agora (com a etapa) ou esperando na fila */
const checkState = computed<"running" | "queued" | null>(() => {
  if (store.checkCurrent === props.profile.id) return "running";
  if (store.checkQueue.includes(props.profile.id)) return "queued";
  return null;
});
const stepLabel = computed(() => {
  const s = store.checkStep;
  if (checkState.value !== "running" || !s) return t("status.checking");
  return t("status.checkingStep", { step: s.step, steps: s.steps, what: t(`status.checkSteps.${s.step}`) });
});

/** "+3 filmes", "watchlist −2", "diário novo" */
function diffShort(d: ProfileDiff): string {
  if (d.kind === "activity") return t("status.shortActivity");
  const n = d.site - d.local;
  const signed = (n > 0 ? "+" : "−") + Math.abs(n);
  return t(d.kind === "films" ? "status.shortFilms" : "status.shortWatchlist", { n: signed }, Math.abs(n));
}

// rótulo curto por tipo de erro (a mensagem completa vai para o tooltip)
const SHORT_ERROR: Partial<Record<ErrorCode, string>> = {
  blocked: "status.errBlocked",
  profileNotFound: "status.errNotFound",
  pageNotFound: "status.errNotFound",
  network: "status.errNetwork",
  http: "status.errSite",
  unexpectedResponse: "status.errSite",
  profileUnreadable: "status.errSite",
};

function diffText(d: ProfileDiff): string {
  if (d.kind === "activity") return t("status.diffActivity");
  return t(d.kind === "films" ? "status.diffFilms" : "status.diffWatchlist", { site: d.site, local: d.local });
}

const health = computed(() => profileHealth(props.profile));

const view = computed(() => {
  const h = health.value;
  const synced = props.profile.lastSyncedAt;
  const lastDownload = synced ? t("status.lastDownload", { when: fullDate(synced) }) : t("status.never");
  const checked = props.profile.checkedAt ? t("status.checked", { when: fullDate(props.profile.checkedAt) }) : "";
  switch (h.kind) {
    case "never":
      return { cls: "badge-muted", icon: "clock", label: t("status.never"), tip: lastDownload };
    case "error":
      return {
        cls: "badge-danger",
        icon: "alert",
        label: t(SHORT_ERROR[h.error.code] ?? "status.error"),
        tip: `${errorText(h.error)}\n${t("status.attempt", { when: fullDate(h.at) })}\n${lastDownload}`,
      };
    case "changed":
      return {
        cls: "badge-warn",
        icon: "alert",
        label: t("status.changed"),
        tip: [t("status.changedHint"), ...h.diffs.map((d) => "• " + diffText(d)), checked, lastDownload].filter(Boolean).join("\n"),
      };
    case "ok":
      return { cls: "badge-ok", icon: "checkCircle", label: t("status.ok"), tip: [t("status.okHint"), checked, lastDownload].filter(Boolean).join("\n") };
  }
});
</script>

<template>
  <span class="inline-flex flex-wrap items-center gap-x-2 gap-y-1">
    <span v-if="downloadPos" class="badge badge-accent whitespace-nowrap">
      <Icon name="download" :size="12" />{{ $t("status.queuedDownload", { n: downloadPos }) }}
    </span>
    <span v-else-if="checkState" class="badge badge-muted whitespace-nowrap" :title="stepLabel">
      <Icon :name="checkState === 'running' ? 'scan' : 'clock'" :size="12" :class="checkState === 'running' ? 'animate-pulse' : ''" />
      {{ checkState === "running" ? stepLabel : $t("status.queued") }}
    </span>
    <template v-else>
      <span class="badge whitespace-nowrap" :class="view.cls" :title="view.tip">
        <Icon :name="view.icon" :size="12" />
        {{ view.label }}
      </span>
      <span v-if="health.kind === 'changed'" class="whitespace-nowrap text-xs font-medium text-warn" :title="view.tip">
        {{ health.diffs.map(diffShort).join(" · ") }}
      </span>
    </template>
    <span v-if="profile.lastSyncedAt" class="whitespace-nowrap text-xs text-muted" :title="view.tip">
      {{ $t("status.downloadedOn", { date: shortDate(profile.lastSyncedAt) }) }}<template v-if="profile.checkedAt && !checkState">
        · {{ $t("status.checkedAgo", { when: timeAgo(profile.checkedAt) }) }}</template
      >
    </span>
  </span>
</template>
