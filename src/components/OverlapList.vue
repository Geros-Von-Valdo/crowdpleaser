<script setup lang="ts">
import type { Overlap } from "../types";
import FilmLinks from "./FilmLinks.vue";

/** Filmes em comum no grupo, com "quantos de quantos" (o nome de quem tem fica no tooltip). */
withDefaults(defineProps<{ items: Overlap[]; groupSize: number; limit?: number }>(), { limit: 30 });
</script>

<template>
  <ul v-if="items.length" class="divide-y divide-border">
    <li v-for="o in items.slice(0, limit)" :key="o.film.id" class="flex items-center justify-between gap-3 py-2 text-sm first:pt-0">
      <span class="min-w-0 truncate">{{ o.film.title }} <span class="text-muted">{{ o.film.year }}</span></span>
      <span class="flex shrink-0 items-center gap-3">
        <FilmLinks :film="o.film" />
        <span class="w-10 text-right text-xs tabular-nums text-muted" :title="o.members.join(', ')">{{ o.count }}/{{ groupSize }}</span>
      </span>
    </li>
  </ul>
  <p v-else class="help">{{ $t("group.noneInCommon") }}</p>
</template>
