<script setup lang="ts">
/** value: 0–100, ou null para progresso indeterminado. */
defineProps<{ value: number | null; label?: string }>();
</script>

<template>
  <div
    role="progressbar"
    :aria-label="label"
    :aria-valuenow="value ?? undefined"
    aria-valuemin="0"
    aria-valuemax="100"
    class="h-2 w-full overflow-hidden rounded-full bg-surface-2"
  >
    <div
      class="h-full rounded-full bg-accent transition-[width] duration-300"
      :class="value === null ? 'w-1/3 animate-[slide_1.4s_ease-in-out_infinite]' : ''"
      :style="value === null ? undefined : { width: Math.max(0, Math.min(100, value)) + '%' }"
    />
  </div>
</template>

<style>
@keyframes slide {
  0% { transform: translateX(-100%); }
  100% { transform: translateX(300%); }
}
</style>
