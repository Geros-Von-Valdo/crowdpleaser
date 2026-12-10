<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { i18n, t } from "./i18n";
import { RouterLink, RouterView, useRoute } from "vue-router";
import { syncSteps, useProfilesStore } from "./stores/profiles";
import { useSelectionStore } from "./stores/selection";
import { usePostersStore } from "./stores/posters";
import { useImdbStore } from "./stores/imdb";
import { useUiStore } from "./stores/ui";
import { displayName } from "./lib/profile";
import { APP_NAME } from "./lib/brand";
import DataModal from "./components/DataModal.vue";
import MissingFilmsModal from "./components/MissingFilmsModal.vue";
import SettingsModal from "./components/SettingsModal.vue";
import SuggestionsModal from "./components/SuggestionsModal.vue";
import ProgressBar from "./components/ProgressBar.vue";
import Avatar from "./components/Avatar.vue";
import Icon from "./components/Icon.vue";
import BrandMark from "./components/BrandMark.vue";
import TitleBar from "./components/TitleBar.vue";
import { getCurrentWindow } from "@tauri-apps/api/window";

const profiles = useProfilesStore();
const selection = useSelectionStore();
const posters = usePostersStore();
const imdb = useImdbStore();
const ui = useUiStore();
const route = useRoute();

// tarefas em andamento, exibidas como um indicador discreto que abre o modal de detalhes
const tasks = computed(() => {
  const list: { id: string; label: string; pct: number | null }[] = [];
  for (const [name, p] of Object.entries(profiles.syncing)) {
    const s = syncSteps(p);
    list.push({ id: "sync:" + name, label: `${name}: ${s.current?.label ?? ""}`, pct: s.pct });
  }
  if (profiles.queue.length) list.push({ id: "queue", label: i18n.global.t("suggest.queued", { n: profiles.queue.length }, profiles.queue.length), pct: null });
  if (imdb.running) list.push({ id: "imdb", label: imdb.activeStep?.label ?? "IMDb", pct: imdb.overallPct });
  if (posters.running) list.push({ id: "posters", label: t("posters.title"), pct: posters.progress.total ? Math.floor(posters.pct) : null });
  return list;
});
const menuOpen = ref(false);

onMounted(async () => {
  // barra de título própria só quando a janela nativa está sem moldura (tauri.conf: decorations=false)
  try {
    ui.customTitlebar = !(await getCurrentWindow().isDecorated());
  } catch {
    ui.customTitlebar = false; // navegador / pré-visualização
  }
  profiles.init();
  imdb.init();
  posters.init();
});
watch(() => route.path, () => (menuOpen.value = false));

// Troca de tela como rolo de filme: descer no menu puxa a película para cima, subir puxa para baixo.
const NAV_ORDER = ["/perfis", "/analise", "/grupo", "/roleta"];
const reelDir = ref<"reel-next" | "reel-prev">("reel-next");
const reeling = ref(false);
const mainEl = ref<HTMLElement | null>(null);
watch(
  () => route.path,
  (to, from) => {
    const i = NAV_ORDER.indexOf(to);
    const j = NAV_ORDER.indexOf(from);
    reelDir.value = i >= 0 && j >= 0 && i < j ? "reel-prev" : "reel-next";
    mainEl.value?.scrollTo({ top: 0 });
  },
);

const analyses = [
  { to: "/analise", key: "nav.analysis", icon: "chart" },
  { to: "/grupo", key: "nav.group", icon: "group" },
  { to: "/roleta", key: "nav.roulette", icon: "roulette" },
];
</script>

<template>
  <div class="flex h-full flex-col" :style="{ '--tb': ui.customTitlebar ? '2.25rem' : '0px' }">
  <TitleBar v-if="ui.customTitlebar" @menu="menuOpen = true" />
  <div class="flex min-h-0 flex-1 flex-col md:flex-row">
    <!-- barra superior (telas estreitas, quando não há barra de título própria) -->
    <div v-if="!ui.customTitlebar" class="flex h-12 shrink-0 items-center gap-2 border-b border-border bg-surface px-3 md:hidden">
      <button class="btn btn-ghost btn-sm !px-2" :aria-label="$t('sidebar.openMenu')" @click="menuOpen = true">
        <Icon name="menu" :size="20" />
      </button>
      <span class="font-display text-lg font-bold tracking-normal">{{ APP_NAME }}</span>
    </div>

    <div v-if="menuOpen" class="fixed bottom-0 left-0 right-0 top-[var(--tb)] z-30 bg-black/50 md:hidden" @click="menuOpen = false" />

    <aside
      class="fixed bottom-0 left-0 top-[var(--tb)] z-40 flex w-72 max-w-[85vw] -translate-x-full flex-col border-r border-border bg-surface pr-2.5 transition-transform duration-200 md:relative md:inset-auto md:w-56 md:translate-x-0 lg:w-64 xl:w-72"
      :class="{ 'translate-x-0': menuOpen }"
    >
      <!-- borda de película 35mm (corre junto quando troca de tela) -->
      <span
        class="film-edge pointer-events-none absolute inset-y-0 right-0 w-2.5"
        :class="reeling ? (reelDir === 'reel-prev' ? 'film-roll-prev' : 'film-roll-next') : ''"
        aria-hidden="true"
      />
      <div class="flex h-14 shrink-0 items-center justify-between px-4" :class="{ 'md:hidden': ui.customTitlebar }">
        <span class="font-display flex items-center gap-2 text-xl font-bold tracking-normal">
          <BrandMark :size="28" />
          {{ APP_NAME }}
        </span>
        <button class="btn btn-ghost btn-sm !px-2 md:hidden" :aria-label="$t('sidebar.closeMenu')" @click="menuOpen = false">
          <Icon name="x" :size="18" />
        </button>
      </div>

      <!-- perfil principal: identidade da pessoa que usa o aplicativo -->
      <RouterLink
        v-if="profiles.main"
        to="/perfis"
        class="mx-2 mt-2 flex items-center gap-3 rounded-lg border border-accent/40 bg-accent/[0.07] p-2.5 transition-colors hover:bg-accent/[0.12]"
        :title="$t('sidebar.main')"
      >
        <Avatar :src="profiles.main.avatarUrl" :name="displayName(profiles.main)" :size="40" class="ring-2 ring-accent ring-offset-2 ring-offset-surface" />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm font-semibold">{{ displayName(profiles.main) }}</span>
          <span class="block truncate text-xs text-muted">@{{ profiles.main.username }}</span>
        </span>
        <Icon name="star" :size="15" class="shrink-0 text-accent" />
      </RouterLink>

      <nav class="flex flex-col gap-0.5 px-2 pt-2" aria-label="Principal">
        <RouterLink to="/perfis" class="nav-link"><Icon name="users" />{{ $t("nav.profiles") }}</RouterLink>
        <div class="px-3 pb-1 pt-4 text-xs font-medium text-muted">{{ $t("nav.analyses") }}</div>
        <RouterLink v-for="item in analyses" :key="item.to" :to="item.to" class="nav-link">
          <Icon :name="item.icon" />{{ $t(item.key) }}
        </RouterLink>
      </nav>

      <!-- pessoas: define quem entra nas análises -->
      <div v-if="profiles.profiles.length" class="mt-4 flex min-h-0 flex-1 flex-col border-t border-border">
        <div class="flex items-center justify-between gap-2 px-4 pb-1 pt-3">
          <h2 class="min-w-0 truncate text-xs font-medium text-muted">
            {{ $t("sidebar.people") }}
            <span class="ml-1 tabular-nums">{{ selection.activeIds.length }}/{{ profiles.profiles.length }}</span>
          </h2>
          <button
            class="shrink-0 cursor-pointer rounded px-1.5 py-0.5 text-xs text-muted transition-colors hover:bg-surface-2 hover:text-text"
            @click="selection.activeIds.length === profiles.profiles.length ? selection.none() : selection.all()"
          >
            {{ selection.activeIds.length === profiles.profiles.length ? $t("sidebar.none") : $t("sidebar.all") }}
          </button>
        </div>
        <ul class="min-h-0 flex-1 space-y-0.5 overflow-y-auto px-2 pb-2">
          <li v-for="p in profiles.ordered" :key="p.id">
            <label class="group flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 transition-colors hover:bg-surface-2" :class="p.id === profiles.mainId ? 'bg-surface-2/60' : ''">
              <input
                type="checkbox"
                class="h-4 w-4 shrink-0 accent-[var(--accent)]"
                :checked="selection.isActive(p.id)"
                :aria-label="displayName(p)"
                @change="selection.toggle(p.id)"
              />
              <Avatar :src="p.avatarUrl" :name="displayName(p)" :size="p.id === profiles.mainId ? 32 : 26" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-sm" :class="selection.isActive(p.id) ? 'font-medium text-text' : 'text-muted'">
                  {{ displayName(p) }}
                </span>
                <span v-if="p.id === profiles.mainId" class="block text-xs text-muted">{{ $t("sidebar.main") }}</span>
              </span>
              <button
                type="button"
                class="flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded transition-opacity focus-visible:opacity-100"
                :class="p.id === profiles.mainId ? 'text-accent' : 'text-muted opacity-0 hover:text-text group-hover:opacity-100'"
                :title="p.id === profiles.mainId ? $t('sidebar.main') : $t('sidebar.setMain')"
                :aria-label="p.id === profiles.mainId ? $t('sidebar.main') : $t('sidebar.setMain')"
                :aria-pressed="p.id === profiles.mainId"
                @click.prevent="profiles.setMain(p.id)"
              >
                <svg width="16" height="16" viewBox="0 0 24 24" :fill="p.id === profiles.mainId ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z" /></svg>
              </button>
            </label>
          </li>
        </ul>
      </div>
      <div v-else class="flex-1" />

      <button
        v-if="tasks.length"
        class="mx-3 mb-3 shrink-0 cursor-pointer rounded-lg border border-border bg-surface-2 p-3 text-left transition-colors hover:border-accent/60"
        :aria-label="$t('activity.open')"
        @click="ui.dataOpen = true"
      >
        <div class="mb-1.5 flex items-center justify-between gap-2 text-xs">
          <span class="font-medium">{{ $t("activity.running", { n: tasks.length }, tasks.length) }}</span>
          <span class="tabular-nums text-accent">{{ tasks[0].pct ?? "…" }}{{ tasks[0].pct === null ? "" : "%" }}</span>
        </div>
        <ProgressBar :value="tasks[0].pct" :label="tasks[0].label" />
        <div class="mt-1.5 truncate text-xs text-muted">{{ tasks[0].label }}</div>
      </button>

      <div class="shrink-0 border-t border-border p-2">
        <button class="nav-link w-full cursor-pointer" :class="{ 'router-link-active': ui.settingsOpen }" aria-haspopup="dialog" @click="ui.settingsOpen = true; menuOpen = false">
          <Icon name="settings" />{{ $t("nav.settings") }}
        </button>
      </div>
    </aside>

    <DataModal />
    <MissingFilmsModal />
    <SettingsModal />
    <SuggestionsModal :open="ui.suggestOpen" @close="ui.suggestOpen = false" />

    <main ref="mainEl" class="min-h-0 min-w-0 flex-1 overflow-y-auto [scrollbar-gutter:stable]">
      <!-- quadros sólidos (100% da altura exata do <main> durante a troca): rolam colados como película, sem tremer -->
      <div class="grid min-h-full w-full grid-cols-[minmax(0,1fr)]" :class="{ 'h-full overflow-hidden': reeling }">
        <RouterView v-slot="{ Component, route: r }">
          <Transition
            :name="reelDir"
            @before-leave="reeling = true"
            @after-enter="reeling = false"
            @enter-cancelled="reeling = false"
            @leave-cancelled="reeling = false"
          >
            <div v-if="Component" :key="r.path" class="reel-frame min-w-0 bg-bg [grid-area:1/1]">
              <div class="mx-auto w-full max-w-6xl px-4 py-6 sm:px-6 lg:px-8 lg:py-8">
                <component :is="Component" />
              </div>
            </div>
          </Transition>
        </RouterView>
      </div>
    </main>
  </div>
  </div>
</template>
