<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from "vue";
import Icon from "./Icon.vue";

const props = withDefaults(defineProps<{ open: boolean; title: string; description?: string; size?: "sm" | "md" | "lg"; dismissible?: boolean }>(), {
  size: "md",
  dismissible: true,
});
const emit = defineEmits<{ close: [] }>();
const el = ref<HTMLDialogElement | null>(null);

function sync() {
  const d = el.value;
  if (!d) return;
  if (props.open && !d.open) d.showModal();
  if (!props.open && d.open) d.close();
}
watch(() => props.open, () => nextTick(sync));
onMounted(sync);

// Esc e clique no fundo respeitam `dismissible`
function onCancel(e: Event) {
  e.preventDefault();
  if (props.dismissible) emit("close");
}
function onBackdrop(e: MouseEvent) {
  if (props.dismissible && e.target === el.value) emit("close");
}
</script>

<template>
  <dialog
    ref="el"
    :aria-label="title"
    class="m-auto w-[min(calc(100vw-2rem),var(--w))] max-w-none rounded-xl border border-border bg-surface p-0 text-text shadow-2xl backdrop:bg-black/55 max-sm:m-0 max-sm:mt-auto max-sm:w-full max-sm:rounded-b-none"
    :style="{ '--w': size === 'sm' ? '26rem' : size === 'lg' ? '56rem' : '40rem' }"
    @cancel="onCancel"
    @click="onBackdrop"
  >
    <div v-if="open" class="flex max-h-[min(88dvh,52rem)] flex-col">
      <header class="flex items-start justify-between gap-4 border-b border-border px-5 py-4">
        <div class="min-w-0">
          <h2 class="text-lg font-semibold tracking-tight">{{ title }}</h2>
          <p v-if="description" class="help mt-0.5">{{ description }}</p>
        </div>
        <button v-if="dismissible" class="btn btn-ghost btn-sm -mr-2 !px-2" :aria-label="$t('common.close')" @click="emit('close')">
          <Icon name="x" :size="18" />
        </button>
      </header>
      <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4"><slot /></div>
      <footer v-if="$slots.footer" class="flex flex-wrap items-center justify-end gap-2 border-t border-border px-5 py-3">
        <slot name="footer" />
      </footer>
    </div>
  </dialog>
</template>
