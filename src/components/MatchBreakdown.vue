<script setup lang="ts">
import type { MatchParts } from "../types";

/** Como o match foi composto: informação de apoio, por isso discreta. */
defineProps<{ parts: MatchParts }>();
const rows = ["ratings", "genres", "directors", "overlap"] as const;
</script>

<template>
  <ul class="space-y-2">
    <li v-for="k in rows" :key="k">
      <div class="flex items-baseline justify-between gap-2 text-xs">
        <span class="text-muted">{{ $t(`match.parts.${k}`) }}</span>
        <span class="tabular-nums" :class="parts[k] === null ? 'text-muted' : 'font-medium'">{{ parts[k] === null ? "—" : parts[k] + "%" }}</span>
      </div>
      <div class="mt-1 h-1 overflow-hidden rounded-full bg-surface-2">
        <div class="h-full rounded-full bg-accent/70 transition-[width] duration-500" :style="{ width: (parts[k] ?? 0) + '%' }" />
      </div>
    </li>
  </ul>
</template>
