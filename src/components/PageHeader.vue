<script setup lang="ts">
defineProps<{ title: string; description?: string }>();
</script>

<template>
  <header class="mb-6 flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
    <div class="min-w-0">
      <h1 class="font-display text-4xl font-extrabold leading-none tracking-wide sm:text-[2.75rem]">{{ title }}</h1>
      <p v-if="description" class="help mt-2 max-w-2xl">{{ description }}</p>
    </div>
    <div v-if="$slots.default" class="flex flex-wrap items-center gap-2"><slot /></div>
  </header>
</template>
