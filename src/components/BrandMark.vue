<script setup lang="ts">
// Mesmo desenho do ícone do aplicativo (src-tauri/app-icon.svg): joinha limão + 3 pontos (ouro, limão, petróleo) sobre grafite sólido.
const props = withDefaults(defineProps<{ size?: number }>(), { size: 28 });
</script>

<template>
  <svg
    xmlns="http://www.w3.org/2000/svg"
    :width="props.size"
    :height="props.size"
    viewBox="0 0 128 128"
    class="shrink-0"
    aria-hidden="true"
  >
    <rect x="1.5" y="1.5" width="125" height="125" rx="27" fill="#141920" stroke="var(--border)" stroke-width="3" />
    <g transform="translate(26 16) scale(3.15)" fill="#c6dc2e">
      <rect x="2" y="10.5" width="4.4" height="10.5" rx="2" />
      <path d="M8.3 10.8 L11.4 3.4 C11.9 2.2 13.3 1.7 14.5 2.3 C15.4 2.8 15.9 3.8 15.6 4.9 L14.6 9.4 L19.4 9.4 C21.1 9.4 22.2 10.9 21.9 12.6 L20.5 18.7 C20.2 20.0 19.0 21.0 17.6 21.0 L9.9 21.0 C9.0 21.0 8.3 20.3 8.3 19.4 Z" />
    </g>
    <circle cx="40" cy="103" r="8.5" fill="#f0b04a" />
    <circle cx="64" cy="103" r="8.5" fill="#c6dc2e" />
    <circle cx="88" cy="103" r="8.5" fill="#4db6ac" />
  </svg>
</template>
