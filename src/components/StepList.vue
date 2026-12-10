<script setup lang="ts">
import type { StepView } from "../lib/format";
import Icon from "./Icon.vue";
import ProgressBar from "./ProgressBar.vue";

defineProps<{ steps: StepView[] }>();
</script>

<template>
  <ol class="space-y-3">
    <li v-for="s in steps" :key="s.id" class="flex gap-3" :aria-current="s.state === 'active' ? 'step' : undefined">
      <span
        class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border text-[10px]"
        :class="{
          'border-ok bg-ok/15 text-ok': s.state === 'done',
          'border-accent text-accent': s.state === 'active',
          'border-border text-muted': s.state === 'pending' || s.state === 'skipped',
          'border-danger bg-danger/15 text-danger': s.state === 'error',
        }"
      >
        <Icon v-if="s.state === 'done' || s.state === 'skipped'" name="check" :size="12" />
        <Icon v-else-if="s.state === 'error'" name="x" :size="12" />
        <span v-else-if="s.state === 'active'" class="h-2 w-2 animate-pulse rounded-full bg-accent" />
      </span>
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline justify-between gap-3">
          <span class="text-sm" :class="s.state === 'pending' ? 'text-muted' : 'font-medium'">{{ s.label }}</span>
          <span v-if="s.state === 'active' && s.pct !== null" class="text-sm font-semibold tabular-nums text-accent">{{ Math.floor(s.pct) }}%</span>
          <span v-else-if="s.state === 'done'" class="text-xs text-ok">100%</span>
        </div>
        <ProgressBar v-if="s.state === 'active'" class="mt-1.5" :value="s.pct" :label="s.label" />
        <p v-if="s.detail" class="mt-1 text-xs text-muted">{{ s.detail }}</p>
      </div>
    </li>
  </ol>
</template>
