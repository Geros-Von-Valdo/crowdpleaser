<script setup lang="ts">
import { computed, useId } from "vue";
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
const AVATAR_AT = 66; // raio do centro do avatar (sem nome na fatia: a foto ocupa o espaço)

const slices = computed(() => {
  const n = props.people.length;
  const size = 360 / Math.max(1, n);
  return props.people.map((p, i) => {
    const s = i * size;
    const c = s + size / 2;
    const path = n === 1 ? null : `M0 0 L${point(s)} A${R} ${R} 0 ${size > 180 ? 1 : 0} 1 ${point(s + size)} Z`;
    const avatarTransform = n === 1 ? "translate(0 -50)" : `rotate(${c}) translate(0 ${-AVATAR_AT})`;
    return {
      key: p.key,
      path,
      color: `var(--chart-${(i % 6) + 1})`,
      initial: [...p.name.trim()][0]?.toUpperCase() ?? "?",
      avatarUrl: p.avatarUrl,
      avatarTransform,
      extra: p.profileId === null,
    };
  });
});
// foto no meio da fatia: a maior que cabe na largura da fatia naquele raio (máx. 22)
const avatarR = computed(() => {
  const n = props.people.length;
  return n === 1 ? 30 : Math.max(5, Math.min(22, AVATAR_AT * Math.sin((180 / Math.max(1, n)) * (Math.PI / 180)) * 0.8));
});
const clipId = `wheel-avatar-${useId()}`;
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
        <defs>
          <clipPath :id="clipId"><circle :r="avatarR" /></clipPath>
        </defs>
        <template v-for="s in slices" :key="s.key">
          <path v-if="s.path" :d="s.path" :fill="s.color" stroke="var(--surface)" stroke-width="1" :opacity="!spinning && winner && winner !== s.key ? 0.45 : 1" />
          <circle v-else r="100" :fill="s.color" />
          <!-- foto da pessoa na borda da fatia (inicial para quem não tem Letterboxd ou foto) -->
          <g :transform="s.avatarTransform" :opacity="!spinning && winner && winner !== s.key ? 0.5 : 1">
            <circle :r="avatarR + 1.6" fill="var(--surface)" />
            <!-- inicial sempre atrás: se a foto falhar ou expirar, não fica um círculo vazio -->
            <circle :r="avatarR" fill="rgba(0,0,0,0.28)" />
            <text text-anchor="middle" dominant-baseline="central" :font-size="avatarR * 1.05" font-weight="700" fill="#fff" style="font-family: var(--font-display)">
              {{ s.initial }}
            </text>
            <image
              v-if="s.avatarUrl"
              :href="s.avatarUrl"
              :x="-avatarR"
              :y="-avatarR"
              :width="avatarR * 2"
              :height="avatarR * 2"
              preserveAspectRatio="xMidYMid slice"
              :clip-path="`url(#${clipId})`"
            />
          </g>
        </template>
        <circle r="16" fill="var(--surface)" stroke="var(--border)" stroke-width="2" />
      </svg>
    </div>
  </div>
</template>
