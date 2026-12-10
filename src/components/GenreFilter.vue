<script setup lang="ts">
import { computed, ref } from "vue";
import type { GenreOption } from "../composables/useGenreBoard";

const props = defineProps<{ options: GenreOption[]; modelValue: string | null }>();
const emit = defineEmits<{ "update:modelValue": [string | null] }>();
const LIMIT = 10;
const expanded = ref(false);
// o gênero escolhido sempre aparece, mesmo recolhido
const shown = computed(() => {
  if (expanded.value || props.options.length <= LIMIT) return props.options;
  const head = props.options.slice(0, LIMIT);
  const sel = props.options.find((o) => o.name === props.modelValue);
  return sel && !head.includes(sel) ? [...head, sel] : head;
});
const cls = (on: boolean) =>
  on ? "border-accent bg-accent/15 font-medium text-text" : "border-border text-muted hover:bg-surface-2 hover:text-text";
</script>

<template>
  <div role="radiogroup" :aria-label="$t('genres.label')" class="flex flex-wrap items-center gap-1.5">
    <button role="radio" :aria-checked="modelValue === null" class="cursor-pointer rounded-full border px-3 py-1 text-xs transition-colors" :class="cls(modelValue === null)" @click="emit('update:modelValue', null)">
      {{ $t("genres.all") }}
    </button>
    <button
      v-for="o in shown"
      :key="o.name"
      role="radio"
      :aria-checked="modelValue === o.name"
      class="cursor-pointer rounded-full border px-3 py-1 text-xs transition-colors"
      :class="cls(modelValue === o.name)"
      @click="emit('update:modelValue', o.name)"
    >
      {{ o.name }} <span class="tabular-nums opacity-60">{{ o.count }}</span>
    </button>
    <button v-if="options.length > LIMIT" class="cursor-pointer px-2 py-1 text-xs text-muted underline-offset-2 hover:text-text hover:underline" @click="expanded = !expanded">
      {{ expanded ? $t("genres.less") : $t("genres.more", { n: options.length - LIMIT }) }}
    </button>
  </div>
</template>
