<script setup lang="ts">
import { computed } from "vue";
import { SPIN_EASE, type Participant } from "../lib/roulette";

/**
 * Roda da roleta: uma fatia por pessoa, ponteiro fixo no topo. Quem gira é a tela (muda `angle`);
 * a roda só anima até o ângulo pedido em `duration` ms.
 */
const props = defineProps<{ people: Participant[]; angle: number; duration: number; winner: string | null; spinning: boolean }>();

const R = 100;
const EASE = `cubic-bezier(${SPIN_EASE.join(",")})`;
const point = (deg: number, r = R) => {
  const a = (deg * Math.PI) / 180;
  return `${(r * Math.sin(a)).toFixed(3)} ${(-r * Math.cos(a)).toFixed(3)}`;
};
const label = (name: string, max: number) => (name.length > max ? name.slice(0, max - 1) + "…" : name);

const slices = computed(() => {
  const n = props.people.length;
  const size = 360 / Math.max(1, n);
  const max = n > 12 ? 9 : n > 8 ? 11 : 14;
  return props.people.map((p, i) => {
    const s = i * size;
    const c = s + size / 2;
    const path = n === 1 ? null : `M0 0 L${point(s)} A${R} ${R} 0 ${size > 180 ? 1 : 0} 1 ${point(s + size)} Z`;
    // texto no raio; na metade esquerda gira 180° para não ficar de cabeça para baixo
    const flip = c > 180 ? " rotate(180)" : "";
    const textTransform = n === 1 ? "" : `rotate(${c - 90}) translate(${R * 0.6} 0)${flip}`;
    return { key: p.key, path, color: `var(--chart-${(i % 6) + 1})`, text: label(p.name, max), textTransform, extra: p.profileId === null };
  });
});
const fontSize = computed(() => (props.people.length > 12 ? 8.5 : props.people.length > 8 ? 10 : 12.5));
</script>

<template>
  <div class="relative aspect-square w-full">
    <!-- ponteiro -->
    <svg viewBox="-12 0 24 22" class="absolute left-1/2 top-0 z-10 w-7 -translate-x-1/2 -translate-y-1 drop-shadow" aria-hidden="true">
      <path d="M-10 0 H10 L0 20 Z" fill="var(--text)" stroke="var(--surface)" stroke-width="2" stroke-linejoin="round" />
    </svg>
    <div
      class="h-full w-full rounded-full shadow-lg ring-4 ring-border"
      :style="{ transform: `rotate(${angle}deg)`, transition: `transform ${duration}ms ${EASE}` }"
    >
      <svg viewBox="-102 -102 204 204" class="h-full w-full" role="img" :aria-label="people.map((p) => p.name).join(', ')">
        <template v-for="s in slices" :key="s.key">
          <path v-if="s.path" :d="s.path" :fill="s.color" stroke="var(--surface)" stroke-width="1" :opacity="!spinning && winner && winner !== s.key ? 0.45 : 1" />
          <circle v-else r="100" :fill="s.color" />
          <text
            :transform="s.textTransform"
            text-anchor="middle"
            dominant-baseline="central"
            :font-size="fontSize"
            font-weight="800"
            style="font-family: var(--font-display); letter-spacing: 0.02em"
            :font-style="s.extra ? 'italic' : 'normal'"
            fill="#fff"
            stroke="rgba(0,0,0,0.45)"
            stroke-width="2.5"
            paint-order="stroke"
          >
            {{ s.text }}
          </text>
        </template>
        <circle r="16" fill="var(--surface)" stroke="var(--border)" stroke-width="2" />
      </svg>
    </div>
  </div>
</template>
