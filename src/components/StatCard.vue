<script setup lang="ts">
import InfoTip from "./InfoTip.vue";

/** Número-resumo. `hint` é um complemento curto do valor; explicações longas vão em `info` (tooltip). */
defineProps<{ label: string; value: string | number; hint?: string; info?: string }>();
</script>

<template>
  <div class="card p-4">
    <div class="flex items-start gap-1.5 text-sm text-muted">
      <span class="leading-snug">{{ label }}</span>
      <InfoTip v-if="info" :text="info" :size="13" class="mt-[3px]" />
    </div>
    <div class="mt-1 text-2xl font-semibold tabular-nums tracking-tight">{{ value }}</div>
    <div v-if="hint" class="mt-0.5 text-xs text-muted">{{ hint }}</div>
  </div>
</template>
