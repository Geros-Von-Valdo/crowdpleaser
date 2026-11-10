<script setup lang="ts">
import { computed } from "vue";

/** Anel de porcentagem: a métrica principal da aplicação. */
const props = withDefaults(defineProps<{ value: number | null; size?: number; label?: string }>(), { size: 120 });
const stroke = computed(() => Math.max(6, props.size * 0.09));
const r = computed(() => (props.size - stroke.value) / 2);
const circ = computed(() => 2 * Math.PI * r.value);
const dash = computed(() => (Math.max(0, Math.min(100, props.value ?? 0)) / 100) * circ.value);
</script>

<template>
  <div class="relative inline-flex shrink-0 items-center justify-center" :style="{ width: size + 'px', height: size + 'px' }" role="img" :aria-label="`${label ?? 'Match'}: ${value === null ? '—' : value + '%'}`">
    <svg :width="size" :height="size" :viewBox="`0 0 ${size} ${size}`" class="-rotate-90" aria-hidden="true">
      <circle :cx="size / 2" :cy="size / 2" :r="r" fill="none" stroke="var(--surface-2)" :stroke-width="stroke" />
      <circle
        v-if="value !== null"
        :cx="size / 2"
        :cy="size / 2"
        :r="r"
        fill="none"
        stroke="var(--accent)"
        :stroke-width="stroke"
        stroke-linecap="round"
        :stroke-dasharray="`${dash} ${circ}`"
        class="transition-[stroke-dasharray] duration-500"
      />
    </svg>
    <div class="absolute text-center leading-none">
      <div class="font-semibold tabular-nums tracking-tight" :style="{ fontSize: size * 0.3 + 'px' }">
        {{ value === null ? "—" : value }}<span v-if="value !== null" class="font-medium text-muted" :style="{ fontSize: size * 0.16 + 'px' }">%</span>
      </div>
      <div v-if="size >= 96" class="mt-1 text-xs text-muted">{{ label ?? "match" }}</div>
    </div>
  </div>
</template>
