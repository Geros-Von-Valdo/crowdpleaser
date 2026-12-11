<script setup lang="ts">
import { useId } from "vue";
import { APP_NAME } from "../lib/brand";

// Wordmark estilizado em formato de ingresso de cinema (adapta canhoto e estrelas ao tema claro/escuro).
const props = withDefaults(defineProps<{ height?: number }>(), { height: 24 });
const clipId = `cp-ticket-${useId()}`;
const TICKET_PATH =
  "M13 6 H104.5 A3.5 3.5 0 0 0 111.5 6 H275 Q282 6 282 13 V22.5 A5.5 5.5 0 0 0 282 33.5 V43 Q282 50 275 50 H111.5 A3.5 3.5 0 0 0 104.5 50 H13 Q6 50 6 43 V33.5 A5.5 5.5 0 0 0 6 22.5 V13 Q6 6 13 6 Z";
const STUB_OUTLINE =
  "M104.5 6 H13 Q6 6 6 13 V22.5 A5.5 5.5 0 0 0 6 33.5 V43 Q6 50 13 50 H104.5";
const STAR = "M12 1.8l3.1 6.3 6.9 1-5 4.9 1.2 6.9L12 17.6 5.8 20.9 7 14 2 9.1l6.9-1z";
</script>

<template>
  <svg
    xmlns="http://www.w3.org/2000/svg"
    :height="props.height"
    :width="Math.round((props.height * 288) / 56)"
    viewBox="0 0 288 56"
    class="shrink-0"
    role="img"
    :aria-label="APP_NAME"
  >
    <defs>
      <clipPath :id="clipId">
        <path :d="TICKET_PATH" />
      </clipPath>
    </defs>
    <g :clip-path="`url(#${clipId})`">
      <rect x="6" y="6" width="102" height="44" fill="var(--ticket-stub)" />
      <rect x="108" y="6" width="174" height="44" fill="var(--ticket-body)" />
      <line x1="108" y1="12.5" x2="108" y2="43.5" stroke="var(--ticket-seam)" stroke-width="2" stroke-dasharray="3.2 3.4" stroke-linecap="round" />
      <text
        x="60"
        y="25"
        text-anchor="middle"
        font-weight="900"
        font-size="20"
        letter-spacing="0.4"
        fill="var(--ticket-stub-fg)"
        style="font-family: var(--font-display)"
      >
        CROWD
      </text>
      <g transform="translate(35.5 32.2) scale(0.56)" fill="var(--brand-star-1)"><path :d="STAR" /></g>
      <g transform="translate(53.3 32.2) scale(0.56)" fill="var(--brand-star-2)"><path :d="STAR" /></g>
      <g transform="translate(71.1 32.2) scale(0.56)" fill="var(--brand-star-3)"><path :d="STAR" /></g>
      <text
        x="192"
        y="28.5"
        text-anchor="middle"
        dominant-baseline="central"
        font-weight="900"
        font-size="28"
        letter-spacing="0.7"
        fill="var(--ticket-body-fg)"
        style="font-family: var(--font-display)"
      >
        PLEASER
      </text>
    </g>
    <path :d="STUB_OUTLINE" fill="none" stroke="var(--ticket-stub-border)" stroke-width="1.6" stroke-linejoin="round" />
  </svg>
</template>
