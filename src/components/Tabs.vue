<script setup lang="ts" generic="T extends string">
defineProps<{ tabs: { id: T; label: string }[]; modelValue: T }>();
defineEmits<{ "update:modelValue": [T] }>();
</script>

<template>
  <div role="tablist" class="flex gap-1 overflow-x-auto border-b border-border">
    <button
      v-for="t in tabs"
      :key="t.id"
      role="tab"
      :aria-selected="modelValue === t.id"
      class="-mb-px shrink-0 cursor-pointer border-b-2 px-3.5 py-2.5 text-sm font-medium transition-colors"
      :class="modelValue === t.id ? 'border-accent text-text' : 'border-transparent text-muted hover:text-text'"
      @click="$emit('update:modelValue', t.id)"
    >
      {{ t.label }}
    </button>
    <div class="flex-1" />
    <slot name="actions" />
  </div>
</template>
