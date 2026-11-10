<script setup lang="ts">
import { computed } from "vue";

export interface BarItem {
  name: string;
  count: number;
  /** texto pequeno à direita, ex.: nota média */
  hint?: string;
}

const props = defineProps<{ items: BarItem[]; empty?: string }>();
const max = computed(() => Math.max(1, ...props.items.map((i) => i.count)));
</script>

<template>
  <ul v-if="items.length" class="space-y-1.5">
    <li v-for="i in items" :key="i.name" class="grid grid-cols-[minmax(5rem,9rem)_1fr_auto] items-center gap-3 text-sm">
      <span class="truncate" :title="i.name">{{ i.name }}</span>
      <div class="h-2 overflow-hidden rounded-full bg-surface-2">
        <div class="h-full rounded-full bg-accent" :style="{ width: (i.count / max) * 100 + '%' }" />
      </div>
      <span class="min-w-14 text-right tabular-nums text-muted">
        {{ i.count }}<template v-if="i.hint"> · {{ i.hint }}</template>
      </span>
    </li>
  </ul>
  <p v-else class="help">{{ empty ?? $t("common.noData") }}</p>
</template>
