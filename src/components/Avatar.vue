<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{ src?: string | null; name: string; size?: number }>();
const px = computed(() => `${props.size ?? 32}px`);
const initials = computed(() =>
  props.name
    .split(/[\s_.-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((s) => s[0]?.toUpperCase())
    .join(""),
);
</script>

<template>
  <img
    v-if="src"
    :src="src"
    alt=""
    referrerpolicy="no-referrer"
    class="shrink-0 rounded-full bg-surface-2 object-cover"
    :style="{ width: px, height: px }"
  />
  <span
    v-else
    class="inline-flex shrink-0 items-center justify-center rounded-full bg-surface-2 font-semibold text-muted"
    :style="{ width: px, height: px, fontSize: `${(size ?? 32) * 0.38}px` }"
    aria-hidden="true"
  >
    {{ initials }}
  </span>
</template>
