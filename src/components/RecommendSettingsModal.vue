<script setup lang="ts">
import { ref, watch } from "vue";
import { parseGenreList, presetConfig, type Preset } from "../lib/recommend";
import type { RecommendConfig } from "../types";
import Modal from "./Modal.vue";

/** Parâmetros do recomendador: filtros, pesos e ajustes prontos. Edita a configuração ao vivo. */
const props = defineProps<{ open: boolean; members: number }>();
const emit = defineEmits<{ close: [] }>();
const config = defineModel<RecommendConfig>({ required: true });

// gêneros excluídos são digitados como texto livre ("Horror, Documentary")
const excludedText = ref("");
watch(
  () => props.open,
  (o) => {
    if (o) excludedText.value = config.value.excludedGenres.join(", ");
  },
  { immediate: true },
);
watch(excludedText, (text) => {
  const genres = parseGenreList(text);
  // só grava se mudou de fato (abrir o modal não deve disparar um novo cálculo)
  if (genres.join("\u0000") !== config.value.excludedGenres.join("\u0000")) config.value.excludedGenres = genres;
});

function apply(kind: Preset) {
  config.value = presetConfig(kind, config.value, props.members);
}

const presets: { id: Preset; label: string }[] = [
  { id: "balanced", label: "group.balanced" },
  { id: "consensus", label: "group.consensus" },
  { id: "discovery", label: "group.discovery" },
];

const weightFields = [
  { key: "weightWatchlist", label: "group.wWatchlist" },
  { key: "weightGenre", label: "group.wGenre" },
  { key: "weightRating", label: "group.wRating" },
  { key: "weightDirector", label: "group.wDirector" },
  { key: "seenPenalty", label: "group.wSeen" },
] as const;
</script>

<template>
  <Modal :open="open" :title="$t('group.settingsTitle')" size="lg" @close="emit('close')">
    <div class="mb-5 flex flex-wrap items-center gap-2">
      <span class="mr-1 text-sm text-muted">{{ $t("group.presets") }}</span>
      <button v-for="p in presets" :key="p.id" class="btn btn-secondary btn-sm" @click="apply(p.id)">{{ $t(p.label) }}</button>
    </div>

    <div class="grid gap-x-8 gap-y-6 lg:grid-cols-2">
      <fieldset class="space-y-4">
        <legend class="mb-3 text-sm font-semibold">{{ $t("group.filters") }}</legend>
        <label class="block text-sm">
          <span class="text-muted">{{ $t("group.maxSeen", { n: config.maxSeen }) }}</span>
          <input v-model.number="config.maxSeen" type="range" min="0" :max="Math.max(1, members)" class="mt-1.5 w-full accent-[var(--accent)]" />
        </label>
        <label class="block text-sm">
          <span class="text-muted">{{ $t("group.minWatchlist", { n: config.minWatchlist }) }}</span>
          <input v-model.number="config.minWatchlist" type="range" min="1" :max="Math.max(1, members)" class="mt-1.5 w-full accent-[var(--accent)]" />
        </label>
        <div class="grid grid-cols-2 gap-3">
          <label class="block text-sm">
            <span class="text-muted">{{ $t("group.yearRange") }}: {{ $t("group.from") }}</span>
            <input v-model.number="config.yearMin" type="number" class="input mt-1.5" />
          </label>
          <label class="block text-sm">
            <span class="text-muted">{{ $t("group.to") }}</span>
            <input v-model.number="config.yearMax" type="number" class="input mt-1.5" />
          </label>
        </div>
        <label class="block text-sm">
          <span class="text-muted">{{ $t("group.maxRuntime") }}</span>
          <input v-model.number="config.maxRuntime" type="number" :placeholder="$t('group.noLimit')" class="input mt-1.5" />
        </label>
        <label class="block text-sm">
          <span class="text-muted">{{ $t("group.excluded") }}</span>
          <input v-model="excludedText" placeholder="Horror, Documentary" class="input mt-1.5" />
          <span class="mt-1 block text-xs text-muted">{{ $t("group.excludedHint") }}</span>
        </label>
      </fieldset>

      <fieldset class="space-y-4">
        <legend class="mb-3 text-sm font-semibold">{{ $t("group.weights") }}</legend>
        <label v-for="f in weightFields" :key="f.key" class="block text-sm">
          <span class="text-muted">{{ $t(f.label) }}: <b class="font-semibold text-text tabular-nums">{{ config[f.key].toFixed(2) }}</b></span>
          <input v-model.number="config[f.key]" type="range" min="0" max="1" step="0.05" class="mt-1.5 w-full accent-[var(--accent)]" />
        </label>
        <label class="block text-sm">
          <span class="text-muted">{{ $t("group.genreMode") }}</span>
          <select v-model="config.genreMode" class="input mt-1.5">
            <option value="mean">{{ $t("group.modeMean") }}</option>
            <option value="min">{{ $t("group.modeMin") }}</option>
            <option value="majority">{{ $t("group.modeMajority") }}</option>
          </select>
        </label>
        <label class="flex items-start gap-2 text-sm">
          <input v-model="config.useRatings" type="checkbox" class="mt-0.5 h-4 w-4 accent-[var(--accent)]" />
          <span class="text-muted">{{ $t("group.useRatings") }}</span>
        </label>
      </fieldset>
    </div>
    <template #footer>
      <button class="btn btn-ghost" @click="apply('balanced')">{{ $t("group.reset") }}</button>
      <button class="btn btn-primary" @click="emit('close')">{{ $t("common.apply") }}</button>
    </template>
  </Modal>
</template>
