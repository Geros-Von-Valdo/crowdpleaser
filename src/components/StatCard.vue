<script setup lang="ts">
defineProps<{ label: string; value: string | number; hint?: string }>();
</script>

<template>
  <div class="card p-4">
    <div class="text-sm text-muted">{{ label }}</div>
    <div class="mt-1 text-2xl font-semibold tabular-nums tracking-tight">{{ value }}</div>
    <div v-if="hint" class="mt-0.5 text-xs text-muted">{{ hint }}</div>
  </div>
</template>
