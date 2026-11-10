<script setup lang="ts">
defineProps<{ title: string; description?: string }>();
</script>

<template>
  <section class="card p-4 sm:p-5">
    <div class="mb-3 flex items-start justify-between gap-3">
      <div class="min-w-0">
        <h3 class="section-title">{{ title }}</h3>
        <p v-if="description" class="help mt-0.5">{{ description }}</p>
      </div>
      <slot name="actions" />
    </div>
    <slot />
  </section>
</template>
