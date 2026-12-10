<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useLazyPosters } from "../composables/useLazyPosters";
import { defaultSize, replay, seedTop, seedWeighted, sizesFor, stageOf } from "../lib/bracket";
import { posterAtWidth } from "../lib/posters";
import { clack, fanfare, tick } from "../lib/sound";
import type { Suggestion } from "../types";
import AvatarStack from "./AvatarStack.vue";
import FilmLinks from "./FilmLinks.vue";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";

/**
 * Mata-mata da noite: chave de 4, 8 ou 16 filmes da lista na tela, um confronto 1×1 por vez,
 * até sobrar o campeão. Teclado: 1/← esquerda, 2/→ direita, Backspace/Z desfaz.
 */
const props = defineProps<{ open: boolean; films: Suggestion[]; people: { name: string; avatarUrl: string | null }[] }>();
const emit = defineEmits<{ close: [] }>();
const { t } = useI18n();

const sizes = computed(() => sizesFor(props.films.length));
const size = ref<number | null>(null);
const mode = ref<"top" | "draw">("top");
const entrants = ref<Suggestion[]>([]);
const picks = ref<(0 | 1)[]>([]);
const playing = computed(() => entrants.value.length > 0);
const view = computed(() => replay(entrants.value, picks.value));

watch(
  () => props.open,
  (o) => {
    if (!o) return;
    entrants.value = [];
    picks.value = [];
    size.value = defaultSize(props.films.length);
  },
);

function start() {
  const n = size.value;
  if (!n) return;
  entrants.value = mode.value === "top" ? seedTop(props.films, n) : seedWeighted(props.films, n, (f) => Math.max(1, f.score) ** 2);
  picks.value = [];
  clack();
}
function vote(side: 0 | 1) {
  if (!view.value.current) return;
  picks.value = [...picks.value, side];
  if (view.value.champion) fanfare();
  else tick();
}
function undo() {
  if (picks.value.length) picks.value = picks.value.slice(0, -1);
}
function again() {
  entrants.value = [];
  picks.value = [];
}

const stage = computed(() => {
  const c = view.value.current;
  if (!c) return "";
  const s = stageOf(c.matches * 2);
  return s === "final" ? t("bracket.stage.final") : `${t(`bracket.stage.${s}`)} · ${c.match + 1}/${c.matches}`;
});

function onKey(e: KeyboardEvent) {
  if (!props.open || !playing.value) return;
  const tag = (e.target as HTMLElement | null)?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA") return;
  if (e.key === "1" || e.key === "ArrowLeft") vote(0);
  else if (e.key === "2" || e.key === "ArrowRight") vote(1);
  else if (e.key === "Backspace" || e.key.toLowerCase() === "z") undo();
  else return;
  e.preventDefault();
}
window.addEventListener("keydown", onKey);
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));

// pôsteres sob demanda: os dois do confronto e o campeão
const visible = computed(() => {
  const c = view.value.current;
  return c ? [c.a, c.b] : view.value.champion ? [view.value.champion] : [];
});
useLazyPosters(visible, () => [props.films]);

const byName = computed(() => new Map(props.people.map((p) => [p.name, p])));
const wl = (f: Suggestion) => f.watchlistBy.map((n) => byName.value.get(n) ?? { name: n, avatarUrl: null });
const imdb = (f: Suggestion) => (f.avgRating === null ? null : (f.avgRating * 2).toFixed(1));
const thumb = (url: string) => posterAtWidth(url, 400);
function fallback(e: Event, original: string) {
  const img = e.target as HTMLImageElement;
  if (img.src !== original) img.src = original;
}
</script>

<template>
  <Modal :open="open" :title="$t('bracket.title')" :description="$t('bracket.subtitle')" size="lg" @close="emit('close')">
    <!-- montar a chave -->
    <div v-if="!playing" class="space-y-5">
      <p v-if="!sizes.length" class="help">{{ $t("bracket.notEnough") }}</p>
      <template v-else>
        <div>
          <div class="mb-2 text-sm font-medium">{{ $t("bracket.size") }}</div>
          <div role="radiogroup" class="inline-flex rounded-md border border-border bg-surface-2 p-0.5 text-sm">
            <button
              v-for="n in sizes"
              :key="n"
              role="radio"
              :aria-checked="size === n"
              class="h-8 min-w-14 cursor-pointer rounded px-3 font-medium tabular-nums transition-colors"
              :class="size === n ? 'bg-surface text-text shadow-sm' : 'text-muted hover:text-text'"
              @click="size = n"
            >
              {{ $t("bracket.films", { n }) }}
            </button>
          </div>
        </div>
        <div>
          <div class="mb-2 text-sm font-medium">{{ $t("bracket.pickHow") }}</div>
          <div class="grid gap-2 sm:grid-cols-2">
            <label
              v-for="m in (['top', 'draw'] as const)"
              :key="m"
              class="flex cursor-pointer gap-3 rounded-lg border p-3 transition-colors"
              :class="mode === m ? 'border-accent bg-accent/10' : 'border-border hover:bg-surface-2'"
            >
              <input v-model="mode" type="radio" :value="m" class="mt-1 accent-[var(--accent)]" />
              <span>
                <span class="block text-sm font-medium">{{ $t(`bracket.mode.${m}`) }}</span>
                <span class="block text-xs text-muted">{{ $t(`bracket.mode.${m}Hint`, { n: size ?? 0 }) }}</span>
              </span>
            </label>
          </div>
        </div>
        <button class="btn btn-primary" :disabled="!size" @click="start()"><Icon name="trophy" :size="16" />{{ $t("bracket.start") }}</button>
      </template>
    </div>

    <!-- confronto -->
    <div v-else-if="view.current" class="space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="font-display text-2xl font-bold tracking-normal">{{ stage }}</div>
        <div class="flex items-center gap-2 text-xs text-muted">
          <span>{{ $t("bracket.keys") }}</span>
          <button class="btn btn-ghost btn-sm" :disabled="!picks.length" @click="undo()"><Icon name="undo" :size="14" />{{ $t("bracket.undo") }}</button>
        </div>
      </div>
      <div class="grid grid-cols-2 gap-3 sm:gap-5">
        <div
          v-for="(f, side) in [view.current.a, view.current.b]"
          :key="f.id + '-' + side"
          class="group flex flex-col overflow-hidden rounded-xl border-2 border-border bg-surface text-left transition hover:-translate-y-0.5 hover:border-accent has-[:focus-visible]:border-accent"
        >
          <button
            type="button"
            class="flex flex-1 cursor-pointer flex-col text-left focus-visible:outline-none"
            @click="vote(side as 0 | 1)"
          >
            <div class="relative aspect-[2/3] w-full bg-surface-2">
              <img v-if="f.posterUrl" :src="thumb(f.posterUrl)" alt="" referrerpolicy="no-referrer" class="h-full w-full object-cover" @error="fallback($event, f.posterUrl)" />
              <div v-else class="flex h-full items-center justify-center text-muted"><Icon name="film" :size="40" /></div>
              <span class="absolute left-2 top-2 flex h-7 w-7 items-center justify-center rounded-md bg-black/60 text-sm font-semibold text-white">{{ side + 1 }}</span>
            </div>
            <div class="space-y-1.5 p-3 pb-2">
              <div class="line-clamp-2 font-semibold leading-snug">{{ f.title }} <span class="font-normal text-muted">{{ f.year }}</span></div>
              <div class="flex flex-wrap items-center gap-2 text-xs text-muted">
                <span v-if="imdb(f)" class="tabular-nums"><Icon name="star" :size="12" class="inline text-accent" /> {{ imdb(f) }}</span>
                <span v-if="f.watchlistBy.length" class="flex items-center gap-1"><Icon name="bookmark" :size="12" /><AvatarStack :people="wl(f)" :size="16" /></span>
              </div>
            </div>
          </button>
          <div class="px-3 pb-3 pt-0.5">
            <FilmLinks :film="f" />
          </div>
        </div>
      </div>
    </div>

    <!-- campeão -->
    <div v-else-if="view.champion" class="flex flex-col items-center gap-4 py-2 text-center" role="status">
      <div class="text-sm font-medium text-muted">{{ $t("bracket.champion") }}</div>
      <div class="marquee w-48 overflow-hidden rounded-xl">
        <img v-if="view.champion.posterUrl" :src="thumb(view.champion.posterUrl)" alt="" referrerpolicy="no-referrer" class="aspect-[2/3] w-full object-cover" @error="fallback($event, view.champion.posterUrl)" />
        <div v-else class="flex aspect-[2/3] items-center justify-center bg-surface-2 text-muted"><Icon name="film" :size="40" /></div>
      </div>
      <div class="font-display text-3xl font-bold tracking-normal">{{ view.champion.title }} <span class="text-xl font-semibold text-muted">{{ view.champion.year }}</span></div>
      <FilmLinks :film="view.champion" />
      <div class="flex flex-wrap justify-center gap-2 pt-2">
        <button class="btn btn-ghost" @click="undo()"><Icon name="undo" :size="15" />{{ $t("bracket.undo") }}</button>
        <button class="btn btn-secondary" @click="again()"><Icon name="refresh" :size="15" />{{ $t("bracket.again") }}</button>
        <button class="btn btn-primary" @click="emit('close')">{{ $t("common.close") }}</button>
      </div>
    </div>
  </Modal>
</template>
