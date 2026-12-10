<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { APP_NAME } from "../lib/brand";
import BrandMark from "./BrandMark.vue";
import Icon from "./Icon.vue";

defineEmits<{ menu: [] }>();

const win = getCurrentWindow();
const maximized = ref(false);
let stop: (() => void) | undefined;

async function refresh() {
  maximized.value = await win.isMaximized();
}
onMounted(async () => {
  await refresh();
  stop = await win.onResized(refresh);
});
onUnmounted(() => stop?.());
</script>

<template>
  <header class="relative z-50 flex h-9 shrink-0 select-none items-stretch border-b border-border bg-surface" data-tauri-drag-region>
    <button class="flex w-11 items-center justify-center text-muted transition-colors hover:bg-surface-2 hover:text-text md:hidden" :aria-label="$t('sidebar.openMenu')" @click="$emit('menu')">
      <Icon name="menu" :size="18" />
    </button>
    <div class="pointer-events-none flex items-center gap-2 pl-3 md:pl-3.5" data-tauri-drag-region>
      <BrandMark :size="20" />
      <span class="font-display text-[15px] font-extrabold tracking-tight">{{ APP_NAME }}</span>
    </div>
    <div class="flex-1" data-tauri-drag-region />
    <button class="flex w-11 items-center justify-center text-muted transition-colors hover:bg-surface-2 hover:text-text" :aria-label="$t('window.minimize')" @click="win.minimize()">
      <Icon name="minus" :size="15" />
    </button>
    <button class="flex w-11 items-center justify-center text-muted transition-colors hover:bg-surface-2 hover:text-text" :aria-label="maximized ? $t('window.restore') : $t('window.maximize')" @click="win.toggleMaximize()">
      <Icon :name="maximized ? 'restore' : 'square'" :size="13" />
    </button>
    <button class="flex w-11 items-center justify-center text-muted transition-colors hover:bg-[#c42b1c] hover:text-white" :aria-label="$t('window.close')" @click="win.close()">
      <Icon name="x" :size="16" />
    </button>
  </header>
</template>
