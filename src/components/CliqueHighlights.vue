<script setup lang="ts">
import { computed } from "vue";
import { fmtPct } from "../lib/format";
import { shortName } from "../lib/profile";
import type { Clique } from "../lib/cliques";
import AvatarStack from "./AvatarStack.vue";
import Icon from "./Icon.vue";
import InfoTip from "./InfoTip.vue";
import Panel from "./Panel.vue";

/**
 * Panelinhas lado a lado: as que mais combinam e as mais discrepantes (menor match). As duas
 * listas nunca repetem: com poucas panelinhas, metade vai para cada lado. `all` mostra também a
 * lista completa (só quando ela não cabe nas duas).
 */
const props = defineProps<{
  /** já ordenadas do maior match para o menor */
  groups: Clique[];
  nameOf: (id: number) => string;
  avatarOf: (id: number) => string | null;
  /** máximo por lista */
  limit: number;
  all?: boolean;
}>();

const best = computed(() => props.groups.slice(0, Math.min(props.limit, Math.ceil(props.groups.length / 2))));
const worst = computed(() => {
  const k = Math.min(props.limit, Math.floor(props.groups.length / 2));
  return k ? props.groups.slice(-k).reverse() : [];
});
const lists = computed(() => [
  { id: "best", title: "match.topMatches", icon: "trendUp", tone: "text-ok", bar: "bg-accent", items: best.value },
  { id: "worst", title: "match.topDiscrepancies", icon: "trendDown", tone: "text-danger", bar: "bg-danger", items: worst.value },
]);
/** a lista completa mostra no máximo isto (com muita gente as combinações explodem) */
const ALL_MAX = 100;
const showAll = computed(() => props.all && props.groups.length > props.limit * 2);
const people = (g: Clique) => g.ids.map((id) => ({ name: props.nameOf(id), avatarUrl: props.avatarOf(id) }));
const full = (g: Clique) => g.ids.map(props.nameOf).join(g.ids.length === 2 ? " × " : ", ");
const title = (g: Clique) => g.ids.map((id) => shortName(props.nameOf(id))).join(g.ids.length === 2 ? " × " : ", ");
const key = (g: Clique) => g.ids.join("-");
</script>

<template>
  <div class="space-y-4">
    <div class="grid gap-4 lg:grid-cols-2">
      <template v-for="l in lists" :key="l.id">
        <Panel v-if="l.items.length" :title="$t(l.title)">
          <template #actions>
            <span class="flex items-center gap-2"><Icon :name="l.icon" :size="16" :class="l.tone" /><InfoTip :text="$t('match.how')" /></span>
          </template>
          <ol class="divide-y divide-border">
            <li v-for="(g, i) in l.items" :key="key(g)" class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0">
              <span class="w-4 shrink-0 text-right text-xs tabular-nums text-muted">{{ i + 1 }}</span>
              <AvatarStack :people="people(g)" :size="26" />
              <div class="min-w-0 flex-1">
                <div class="truncate text-sm font-medium" :title="full(g)">{{ title(g) }}</div>
                <div class="mt-1 h-1.5 overflow-hidden rounded-full bg-surface-2">
                  <div class="h-full rounded-full transition-[width] duration-500" :class="l.bar" :style="{ width: g.matchPct + '%' }" />
                </div>
                <div class="mt-1 truncate text-xs text-muted">
                  <template v-if="g.pair">{{ $t("match.details", { shared: g.pair.sharedWatched, genres: fmtPct(g.pair.genreSimilarity) }) }}</template>
                  <template v-else-if="g.weakest">{{ $t("match.weakest", { a: shortName(nameOf(g.weakest.a)), b: shortName(nameOf(g.weakest.b)), pct: g.weakest.matchPct }) }}</template>
                </div>
              </div>
              <div class="w-14 shrink-0 text-right text-xl font-semibold tabular-nums">{{ g.matchPct }}<span class="text-xs font-medium text-muted">%</span></div>
            </li>
          </ol>
        </Panel>
      </template>
    </div>

    <Panel v-if="showAll" :title="$t('match.allGroups', { n: groups.length })">
      <ul class="divide-y divide-border">
        <li v-for="g in groups.slice(0, ALL_MAX)" :key="key(g)" class="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0">
          <AvatarStack :people="people(g)" :size="24" />
          <div class="min-w-0 flex-1 truncate text-sm font-medium" :title="full(g)">{{ title(g) }}</div>
          <div class="h-1.5 w-24 shrink-0 overflow-hidden rounded-full bg-surface-2">
            <div class="h-full rounded-full bg-accent" :style="{ width: g.matchPct + '%' }" />
          </div>
          <div class="w-12 shrink-0 text-right font-semibold tabular-nums">{{ g.matchPct }}%</div>
        </li>
      </ul>
    </Panel>
  </div>
</template>
