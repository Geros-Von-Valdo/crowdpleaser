<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "vue-i18n";
import type { Suggestion } from "../types";
import { COUNTS, fileName, renderShare, type SharePerson, type ShareFormat, type ShareInput } from "../share/render";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";

const props = defineProps<{ open: boolean; people: SharePerson[]; match: number | null; films: Suggestion[] }>();
defineEmits<{ close: [] }>();
const { t } = useI18n();

const format = ref<ShareFormat>("square");
const count = ref(5);
const canvas = ref<HTMLCanvasElement | null>(null);
const busy = ref(false);
const status = ref<{ kind: "ok" | "error"; text: string; path?: string } | null>(null);
let token = 0;

const formats: { id: ShareFormat; label: string }[] = [
  { id: "square", label: "share.square" },
  { id: "story", label: "share.story" },
  { id: "wide", label: "share.wide" },
];
// 1, 5 ou 10 imagens; com menos filmes que isso, oferece o total disponível
const counts = computed(() => {
  const len = props.films.length;
  const opts: number[] = COUNTS.filter((n) => n <= len);
  if (len > 1 && !opts.includes(len) && len < COUNTS[COUNTS.length - 1]) opts.push(len);
  return opts.length ? opts.sort((a, b) => a - b) : [1];
});
const effective = computed(() => (counts.value.includes(count.value) ? count.value : counts.value[counts.value.length - 1]));

const input = computed<ShareInput>(() => ({
  people: props.people,
  match: props.match,
  matchLabel: t("share.matchLabel"),
  films: props.films.slice(0, effective.value).map((f) => ({
    title: f.title,
    year: f.year,
    imdb: f.avgRating === null ? null : Math.round(f.avgRating * 20) / 10,
    posterUrl: f.posterUrl,
  })),
}));

async function draw() {
  const mine = ++token;
  busy.value = true;
  await nextTick();
  if (!canvas.value) {
    busy.value = false;
    return;
  }
  try {
    await renderShare(input.value, format.value, canvas.value);
  } catch (e) {
    if (mine === token) status.value = { kind: "error", text: t("share.failed", { error: String(e) }) };
  } finally {
    if (mine === token) busy.value = false;
  }
}

watch(
  () => props.open,
  (o) => {
    if (!o) return;
    status.value = null;
    draw();
  },
);
watch([format, count, input], () => {
  if (props.open) draw();
});

async function save() {
  if (!canvas.value) return;
  try {
    const path = await invoke<string>("save_image", { name: fileName(props.people, format.value), data: canvas.value.toDataURL("image/png") });
    status.value = { kind: "ok", text: t("share.saved", { path }), path };
  } catch (e) {
    status.value = { kind: "error", text: t("share.failed", { error: String(e) }) };
  }
}
async function copy() {
  if (!canvas.value) return;
  try {
    const blob = await new Promise<Blob>((res, rej) => canvas.value!.toBlob((b) => (b ? res(b) : rej(new Error("png"))), "image/png"));
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    status.value = { kind: "ok", text: t("share.copied") };
  } catch (e) {
    status.value = { kind: "error", text: t("share.failed", { error: String(e) }) };
  }
}
async function reveal() {
  if (!status.value?.path) return;
  try {
    const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
    await revealItemInDir(status.value.path);
  } catch {
    /* sem permissão ou fora do Tauri: o caminho continua visível */
  }
}
</script>

<template>
  <Modal :open="open" :title="$t('share.title')" :description="$t('share.description')" size="lg" @close="$emit('close')">
    <div class="grid gap-5 md:grid-cols-[1fr_15rem]">
      <div class="flex min-h-48 items-center justify-center rounded-lg bg-surface-2 p-3">
        <canvas ref="canvas" class="h-auto max-h-[56dvh] w-auto max-w-full rounded-md shadow-lg" :class="busy ? 'opacity-60' : ''" />
      </div>

      <div class="space-y-5">
        <div>
          <div class="mb-1.5 text-xs font-medium text-muted">{{ $t("share.format") }}</div>
          <div role="radiogroup" :aria-label="$t('share.format')" class="flex flex-col gap-1">
            <button
              v-for="f in formats"
              :key="f.id"
              role="radio"
              :aria-checked="format === f.id"
              class="flex h-9 cursor-pointer items-center justify-between rounded-md border px-3 text-sm transition-colors"
              :class="format === f.id ? 'border-text/40 bg-surface-2 font-medium' : 'border-border text-muted hover:bg-surface-2 hover:text-text'"
              @click="format = f.id"
            >
              {{ $t(f.label) }}
              <Icon v-if="format === f.id" name="check" :size="15" class="text-accent" />
            </button>
          </div>
        </div>

        <div>
          <div class="mb-1.5 text-xs font-medium text-muted">{{ $t("share.films") }}</div>
          <div role="radiogroup" :aria-label="$t('share.films')" class="flex gap-1">
            <button
              v-for="n in counts"
              :key="n"
              role="radio"
              :aria-checked="effective === n"
              class="h-9 flex-1 cursor-pointer rounded-md border text-sm tabular-nums transition-colors"
              :class="effective === n ? 'border-text/40 bg-surface-2 font-medium' : 'border-border text-muted hover:bg-surface-2 hover:text-text'"
              @click="count = n"
            >
              {{ n }}
            </button>
          </div>
        </div>

        <p v-if="status" class="notice text-xs" :class="status.kind === 'ok' ? 'notice-info' : 'notice-danger'" role="status">
          {{ status.text }}
          <button v-if="status.path" class="mt-1 flex cursor-pointer items-center gap-1 font-medium text-accent hover:underline" @click="reveal">
            <Icon name="folder" :size="13" />{{ $t("share.reveal") }}
          </button>
        </p>
      </div>
    </div>

    <template #footer>
      <button class="btn btn-ghost" @click="$emit('close')">{{ $t("common.close") }}</button>
      <button class="btn btn-secondary" :disabled="busy" @click="copy"><Icon name="restore" :size="16" />{{ $t("share.copy") }}</button>
      <button class="btn btn-primary" :disabled="busy" @click="save"><Icon name="download" :size="16" />{{ $t("share.save") }}</button>
    </template>
  </Modal>
</template>
