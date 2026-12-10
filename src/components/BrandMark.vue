<script setup lang="ts">
/** Ícone do aplicativo (claquete sobre rolo de filme). Fonte: src-tauri/app-icon.svg, copiado em public/favicon.svg. */
const props = withDefaults(defineProps<{ size?: number }>(), { size: 28 });
</script>

<template>
  <img src="/favicon.svg" alt="" aria-hidden="true" class="shrink-0" :width="props.size" :height="props.size" />
</template>
