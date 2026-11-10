<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from "vue";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import { fold, type ComboOption } from "./combo";

/** Lista suspensa com busca: digite para filtrar, ↑/↓ para navegar, Enter para escolher, Esc para fechar. */
const props = defineProps<{
  modelValue: number | null;
  options: ComboOption[];
  searchPlaceholder: string;
  emptyText: string;
  label?: string;
  placeholder?: string;
}>();
const emit = defineEmits<{ "update:modelValue": [number] }>();

let seq = 0;
const uid = `cb${++seq}${Math.random().toString(36).slice(2, 6)}`;
const root = ref<HTMLElement | null>(null);
const search = ref<HTMLInputElement | null>(null);
const list = ref<HTMLElement | null>(null);
const open = ref(false);
const query = ref("");
const active = ref(0);

const current = computed(() => props.options.find((o) => o.value === props.modelValue));
const filtered = computed(() => {
  const q = fold(query.value.trim());
  return q ? props.options.filter((o) => fold(`${o.label} ${o.sub ?? ""}`).includes(q)) : props.options;
});

function onOutside(e: PointerEvent) {
  if (root.value && !root.value.contains(e.target as Node)) close();
}
async function show() {
  if (open.value) return;
  open.value = true;
  query.value = "";
  active.value = Math.max(0, props.options.findIndex((o) => o.value === props.modelValue));
  document.addEventListener("pointerdown", onOutside);
  await nextTick();
  search.value?.focus();
  scrollToActive();
}
function close(refocus = false) {
  open.value = false;
  document.removeEventListener("pointerdown", onOutside);
  if (refocus) (root.value?.querySelector("button[role=combobox]") as HTMLElement | null)?.focus();
}
onBeforeUnmount(() => document.removeEventListener("pointerdown", onOutside));

function scrollToActive() {
  nextTick(() => list.value?.querySelector<HTMLElement>(`[data-i="${active.value}"]`)?.scrollIntoView({ block: "nearest" }));
}
function move(delta: number) {
  const n = filtered.value.length;
  if (!n) return;
  let i = active.value;
  for (let k = 0; k < n; k++) {
    i = (i + delta + n) % n;
    if (!filtered.value[i].disabled) break;
  }
  active.value = i;
  scrollToActive();
}
function choose(o: ComboOption | undefined) {
  if (!o || o.disabled) return;
  emit("update:modelValue", o.value);
  close(true);
}
function onSearchKey(e: KeyboardEvent) {
  if (e.key === "ArrowDown") (e.preventDefault(), move(1));
  else if (e.key === "ArrowUp") (e.preventDefault(), move(-1));
  else if (e.key === "Enter") (e.preventDefault(), choose(filtered.value[active.value]));
  else if (e.key === "Escape") (e.preventDefault(), e.stopPropagation(), close(true));
  else if (e.key === "Tab") close();
}
</script>

<template>
  <div ref="root" class="relative w-full min-w-0 sm:w-64">
    <button
      type="button"
      role="combobox"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-controls="`${uid}-list`"
      :aria-label="label"
      class="input flex h-10 items-center gap-2 pl-2 pr-9 text-left font-medium"
      @click="open ? close() : show()"
      @keydown.down.prevent="show"
    >
      <Avatar v-if="current" :src="current.avatarUrl" :name="current.label" :size="26" />
      <span class="min-w-0 flex-1 truncate" :class="current ? '' : 'font-normal text-muted'">{{ current?.label ?? placeholder }}</span>
      <Icon name="chevron" :size="16" class="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-muted" />
    </button>

    <div v-if="open" class="absolute left-0 z-50 mt-1 w-full min-w-[17rem] overflow-hidden rounded-lg border border-border bg-surface shadow-xl">
      <div class="relative border-b border-border p-2">
        <Icon name="search" :size="15" class="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-muted" />
        <input
          ref="search"
          v-model="query"
          type="text"
          class="input h-9 pl-8"
          :placeholder="searchPlaceholder"
          :aria-label="searchPlaceholder"
          :aria-controls="`${uid}-list`"
          :aria-activedescendant="filtered[active] ? `${uid}-o${active}` : undefined"
          autocomplete="off"
          spellcheck="false"
          @keydown="onSearchKey"
          @input="active = 0"
        />
      </div>
      <ul :id="`${uid}-list`" ref="list" role="listbox" class="max-h-64 overflow-y-auto p-1">
        <template v-for="(o, i) in filtered" :key="o.value">
          <li
            :id="`${uid}-o${i}`"
            :data-i="i"
            role="option"
            :aria-selected="o.value === modelValue"
            :aria-disabled="o.disabled"
            class="flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 text-sm"
            :class="[i === active ? 'bg-surface-2' : '', o.disabled ? 'cursor-not-allowed opacity-40' : '']"
            @mousemove="active = i"
            @click="choose(o)"
          >
            <Avatar :src="o.avatarUrl" :name="o.label" :size="28" />
            <span class="min-w-0 flex-1">
              <span class="block truncate font-medium">{{ o.label }}</span>
              <span v-if="o.sub" class="block truncate text-xs text-muted">{{ o.sub }}</span>
            </span>
            <span v-if="o.badge" class="badge badge-accent">{{ o.badge }}</span>
            <Icon v-if="o.value === modelValue" name="check" :size="15" class="text-accent" />
          </li>
          <li v-if="o.separatorAfter && i < filtered.length - 1" role="separator" class="mx-2 my-1 h-px bg-border" />
        </template>
        <li v-if="!filtered.length" class="px-3 py-4 text-center text-sm text-muted">{{ emptyText }}</li>
      </ul>
    </div>
  </div>
</template>
