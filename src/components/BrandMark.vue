<script setup lang="ts">
// Ícone do aplicativo (Joinha + 3 Estrelas: verde, limão, amarelo), com variação automática para tema claro e escuro via tokens de style.css.
const props = withDefaults(defineProps<{ size?: number }>(), { size: 28 });
const STAR = "M12 1.8l3.1 6.3 6.9 1-5 4.9 1.2 6.9L12 17.6 5.8 20.9 7 14 2 9.1l6.9-1z";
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
    <rect x="1.5" y="1.5" width="125" height="125" rx="27" fill="var(--brand-bg)" stroke="var(--brand-border)" stroke-width="3" />
    <g transform="translate(26 14) scale(3.15)" fill="var(--brand-thumb)">
      <rect x="2" y="10.5" width="4.4" height="10.5" rx="2" />
      <path d="M8.3 10.8 L11.4 3.4 C11.9 2.2 13.3 1.7 14.5 2.3 C15.4 2.8 15.9 3.8 15.6 4.9 L14.6 9.4 L19.4 9.4 C21.1 9.4 22.2 10.9 21.9 12.6 L20.5 18.7 C20.2 20.0 19.0 21.0 17.6 21.0 L9.9 21.0 C9.0 21.0 8.3 20.3 8.3 19.4 Z" />
    </g>
    <g transform="translate(25.7 91) scale(0.98)" fill="var(--brand-star-1)"><path :d="STAR" /></g>
    <g transform="translate(52.24 91) scale(0.98)" fill="var(--brand-star-2)"><path :d="STAR" /></g>
    <g transform="translate(78.78 91) scale(0.98)" fill="var(--brand-star-3)"><path :d="STAR" /></g>
  </svg>
</template>
