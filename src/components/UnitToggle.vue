<script setup lang="ts">
/** Alterna um gráfico entre quantidade de filmes e porcentagem. */
export type Unit = "count" | "pct";

defineProps<{ modelValue: Unit }>();
const emit = defineEmits<{ "update:modelValue": [Unit] }>();
const options: { id: Unit; label: string }[] = [
  { id: "count", label: "units.count" },
  { id: "pct", label: "units.pct" },
];
</script>

<template>
  <div role="radiogroup" :aria-label="$t('units.label')" class="inline-flex shrink-0 rounded-md border border-border bg-surface-2 p-0.5 text-xs">
    <button
      v-for="o in options"
      :key="o.id"
      role="radio"
      :aria-checked="modelValue === o.id"
      :title="$t(o.label + 'Hint')"
      class="h-6 min-w-8 cursor-pointer rounded px-2 font-medium tabular-nums transition-colors"
      :class="modelValue === o.id ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
      @click="emit('update:modelValue', o.id)"
    >
      {{ $t(o.label) }}
    </button>
  </div>
</template>
