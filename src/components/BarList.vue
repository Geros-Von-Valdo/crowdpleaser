<script setup lang="ts">
import { computed } from "vue";
import { fmtShare } from "../lib/format";

export interface BarItem {
  name: string;
  count: number;
  /** texto pequeno à direita, ex.: nota média */
  hint?: string;
}

/**
 * Barras horizontais. Com `unit = "pct"` o número vira a fatia de `total` (ex.: % dos filmes);
 * o comprimento das barras não muda, só o rótulo.
 */
const props = defineProps<{
  items: BarItem[];
  empty?: string;
  unit?: "count" | "pct";
  total?: number;
  /** cor das barras (ex.: "var(--chart-3)"); padrão: o acento */
  color?: string;
}>();
const max = computed(() => Math.max(1, ...props.items.map((i) => i.count)));
const label = (n: number) => (props.unit === "pct" ? fmtShare(n, props.total ?? 0) : String(n));
</script>

<template>
  <ul v-if="items.length" class="space-y-1.5">
    <li v-for="i in items" :key="i.name" class="grid grid-cols-[minmax(5rem,9rem)_1fr_auto] items-center gap-3 text-sm">
      <span class="truncate" :title="i.name">{{ i.name }}</span>
      <div class="h-2 overflow-hidden rounded-full bg-surface-2">
        <div
          class="h-full rounded-full bg-accent transition-[width] duration-300"
          :style="{ width: (i.count / max) * 100 + '%', backgroundColor: color }"
        />
      </div>
      <span class="min-w-14 text-right tabular-nums text-muted" :title="unit === 'pct' ? String(i.count) : undefined">
        {{ label(i.count) }}<template v-if="i.hint"> · {{ i.hint }}</template>
      </span>
    </li>
  </ul>
  <p v-else class="help">{{ empty ?? $t("common.noData") }}</p>
</template>
