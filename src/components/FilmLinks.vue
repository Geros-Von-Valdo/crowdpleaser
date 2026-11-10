<script setup lang="ts">
import { computed } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";

const props = defineProps<{ film: { slug: string; imdbId: string | null; title: string; year: number | null } }>();

const letterboxd = computed(() => `https://letterboxd.com/film/${props.film.slug}/`);
// sem ID do IMDb (filme ainda não importado): abre a busca por título e ano
const imdb = computed(() =>
  props.film.imdbId
    ? `https://www.imdb.com/title/${props.film.imdbId}/`
    : `https://www.imdb.com/find/?s=tt&q=${encodeURIComponent(`${props.film.title} ${props.film.year ?? ""}`.trim())}`,
);
</script>

<template>
  <span class="inline-flex shrink-0 gap-1 align-middle">
    <button
      class="rounded border border-border px-1.5 py-px text-[10px] font-semibold text-muted transition hover:border-accent hover:text-accent"
      :title="$t('film.openLetterboxd')"
      @click.stop="openUrl(letterboxd)"
    >
      Letterboxd
    </button>
    <button
      class="rounded border border-border px-1.5 py-px text-[10px] font-semibold text-muted transition hover:border-accent hover:text-accent"
      :title="$t('film.openImdb')"
      @click.stop="openUrl(imdb)"
    >
      IMDb
    </button>
  </span>
</template>
