<script setup lang="ts">
/** Comparação lado a lado: barras que crescem para fora a partir do centro. Valores 0–100. */
import { computed } from "vue";

const props = defineProps<{ rows: { name: string; a: number; b: number }[]; aLabel: string; bLabel: string; empty?: string }>();
// as barras usam o maior valor como 100% da largura, para ficarem legíveis
const max = computed(() => Math.max(1, ...props.rows.flatMap((r) => [r.a, r.b])));
</script>

<template>
  <div v-if="rows.length">
    <div class="mb-2 flex justify-between text-xs font-medium text-muted">
      <span class="text-accent">{{ aLabel }}</span>
      <span class="text-accent-2">{{ bLabel }}</span>
    </div>
    <ul class="space-y-2">
      <li v-for="r in rows" :key="r.name" class="text-sm">
        <div class="mb-1 flex items-center justify-between gap-3 text-xs tabular-nums text-muted">
          <span class="w-9">{{ Math.round(r.a) }}%</span>
          <span class="truncate text-sm text-text" :title="r.name">{{ r.name }}</span>
          <span class="w-9 text-right">{{ Math.round(r.b) }}%</span>
        </div>
        <div class="grid grid-cols-2 gap-1">
          <div class="flex h-2 justify-end overflow-hidden rounded-l-full bg-surface-2">
            <div class="h-full bg-accent" :style="{ width: (r.a / max) * 100 + '%' }" />
          </div>
          <div class="h-2 overflow-hidden rounded-r-full bg-surface-2">
            <div class="h-full bg-accent-2" :style="{ width: (r.b / max) * 100 + '%' }" />
          </div>
        </div>
      </li>
    </ul>
  </div>
  <p v-else class="help">{{ empty }}</p>
</template>
