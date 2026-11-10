<script setup lang="ts">
import Icon from "./Icon.vue";

// Mesmo desenho do ícone do aplicativo (gerado por tools/gen_icons.py): clapperboard do Lucide sobre degradê verde-limão.
const props = withDefaults(defineProps<{ size?: number }>(), { size: 28 });
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center bg-gradient-to-br from-[#e2e53a] to-[#6fbf2e] text-[#10160a]"
    :style="{ width: props.size + 'px', height: props.size + 'px', borderRadius: props.size * 0.24 + 'px' }"
    aria-hidden="true"
  >
    <Icon name="clapperboard" :size="Math.round(props.size * 0.58)" />
  </span>
</template>
