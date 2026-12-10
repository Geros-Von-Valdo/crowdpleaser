<script setup lang="ts">
/** Ordem das barras: natural (notas, décadas, faixas de duração) ou maiores primeiro. */
export type SortMode = "natural" | "top";

defineProps<{ modelValue: SortMode }>();
const emit = defineEmits<{ "update:modelValue": [SortMode] }>();
const options: { id: SortMode; label: string }[] = [
  { id: "natural", label: "sort.natural" },
  { id: "top", label: "sort.top" },
];
</script>

<template>
  <div role="radiogroup" :aria-label="$t('sort.label')" class="inline-flex shrink-0 rounded-md border border-border bg-surface-2 p-0.5 text-xs">
    <button
      v-for="o in options"
      :key="o.id"
      role="radio"
      :aria-checked="modelValue === o.id"
      :title="$t(o.label + 'Hint')"
      class="h-6 cursor-pointer rounded px-2 font-medium transition-colors"
      :class="modelValue === o.id ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
      @click="emit('update:modelValue', o.id)"
    >
      {{ $t(o.label) }}
    </button>
  </div>
</template>
