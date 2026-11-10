<script setup lang="ts">
import Icon from "./Icon.vue";
defineProps<{ icon?: string; title: string; text?: string }>();
</script>

<template>
  <div class="flex flex-col items-center rounded-lg border border-dashed border-border px-6 py-12 text-center">
    <span class="mb-3 flex h-11 w-11 items-center justify-center rounded-full bg-surface-2 text-muted">
      <Icon :name="icon ?? 'film'" :size="22" />
    </span>
    <h3 class="font-semibold">{{ title }}</h3>
    <p v-if="text" class="help mt-1 max-w-md">{{ text }}</p>
    <div v-if="$slots.default" class="mt-4 flex flex-wrap justify-center gap-2"><slot /></div>
  </div>
</template>
