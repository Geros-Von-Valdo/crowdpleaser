<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { shortName } from "../lib/profile";
import type { GroupAward } from "../types";
import AvatarStack from "./AvatarStack.vue";
import Icon from "./Icon.vue";
import Panel from "./Panel.vue";

/** Selos do grupo: quem é o crítico ácido, o coração mole, as almas gêmeas… */
const props = defineProps<{ awards: GroupAward[]; avatarOf: (id: number) => string | null }>();
const { t, locale } = useI18n();

const ICON: Record<GroupAward["kind"], string> = {
  cinephile: "film",
  contrarian: "swap",
  crowdPleaser: "thumbsUp",
  harshCritic: "alert",
  generous: "heart",
  underground: "eyeOff",
  mainstream: "crown",
  marathoner: "clock",
  speedRunner: "zap",
  timeTraveler: "history",
  freshReleases: "flame",
  procrastinator: "bookmark",
  heartMachine: "heart",
  fiveStarFan: "star",
  directorFan: "clapperboard",
  genreLoyalist: "tag",
  soulmates: "sparkles",
  oilAndWater: "trendDown",
};

/** valor formatado conforme o selo: 2,8★ · 134 min · 89% · 12 mil votos · 7 de Nolan */
function value(a: GroupAward): string {
  const nf = (d: number) => new Intl.NumberFormat(locale.value, { maximumFractionDigits: d, minimumFractionDigits: d });
  const int = () => new Intl.NumberFormat(locale.value).format(Math.round(a.value));
  const compact = () => new Intl.NumberFormat(locale.value, { notation: "compact", maximumFractionDigits: 1 }).format(a.value);
  switch (a.kind) {
    case "cinephile":
      return t("awards.values.films", { v: int() });
    case "contrarian":
    case "crowdPleaser":
      return t("awards.values.diff", { v: nf(1).format(a.value) });
    case "harshCritic":
    case "generous":
      return t("awards.values.stars", { v: nf(1).format(a.value) });
    case "underground":
    case "mainstream":
      return t("awards.values.votes", { v: compact() });
    case "marathoner":
    case "speedRunner":
      return t("awards.values.minutes", { v: Math.round(a.value) });
    case "timeTraveler":
    case "freshReleases":
      return t("awards.values.year", { v: Math.round(a.value) });
    case "procrastinator":
      return t("awards.values.watchlist", { v: int() });
    case "heartMachine":
      return t("awards.values.liked", { v: Math.round(a.value) });
    case "fiveStarFan":
      return t("awards.values.fiveStars", { v: Math.round(a.value) });
    case "directorFan":
      return t("awards.values.director", { v: Math.round(a.value), label: a.label ?? "" });
    case "genreLoyalist":
      return t("awards.values.genre", { v: Math.round(a.value), label: a.label ?? "" });
    default:
      return Math.round(a.value) + "%";
  }
}
const people = (a: GroupAward) => a.profileIds.map((id, i) => ({ name: a.names[i] ?? "", avatarUrl: props.avatarOf(id) }));
</script>

<template>
  <Panel :title="$t('awards.title')">
    <ul class="grid gap-3 [grid-template-columns:repeat(auto-fill,minmax(14rem,1fr))]">
      <li v-for="a in awards" :key="a.kind" class="flex items-center gap-3 rounded-lg border border-border bg-surface-2/40 p-3" :title="$t(`awards.${a.kind}.hint`)">
        <AvatarStack :people="people(a)" :size="34" />
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-1.5 text-sm font-semibold">
            <Icon :name="ICON[a.kind]" :size="14" class="shrink-0 text-accent" />
            <span class="font-display truncate">{{ $t(`awards.${a.kind}.title`) }}</span>
          </div>
          <div class="truncate text-xs text-muted" :title="`${a.names.join(' & ')} · ${value(a)}`">{{ a.names.map((n) => shortName(n)).join(" & ") }} · <span class="tabular-nums">{{ value(a) }}</span></div>
        </div>
      </li>
    </ul>
  </Panel>
</template>
