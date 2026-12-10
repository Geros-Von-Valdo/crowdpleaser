<script setup lang="ts">
import { computed } from "vue";
import Avatar from "./Avatar.vue";

/** Avatares sobrepostos (quem tem o filme na watchlist, quem já viu…). Nomes no tooltip. */
const props = withDefaults(defineProps<{ people: { name: string; avatarUrl: string | null }[]; size?: number; max?: number }>(), {
  size: 18,
  max: 4,
});
const shown = computed(() => props.people.slice(0, props.max));
const rest = computed(() => props.people.length - shown.value.length);
</script>

<template>
  <span class="inline-flex items-center" :title="people.map((p) => p.name).join(', ')">
    <Avatar
      v-for="(p, i) in shown"
      :key="p.name"
      :src="p.avatarUrl"
      :name="p.name"
      :size="size"
      class="ring-2 ring-surface"
      :class="i ? '-ml-1.5' : ''"
    />
    <span v-if="rest > 0" class="-ml-1.5 inline-flex items-center justify-center rounded-full bg-surface-2 text-[10px] font-semibold text-muted ring-2 ring-surface" :style="{ width: size + 'px', height: size + 'px' }">+{{ rest }}</span>
  </span>
</template>
