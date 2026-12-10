<script setup lang="ts">
import Icon from "./Icon.vue";

/** Ícone discreto com a explicação no tooltip: mantém a tela limpa sem esconder o "porquê". */
defineProps<{ text: string; size?: number }>();
</script>

<template>
  <span class="inline-flex cursor-help align-middle text-muted/80 hover:text-text" :title="text" :aria-label="text" role="img" tabindex="0">
    <Icon name="info" :size="size ?? 14" />
  </span>
</template>
