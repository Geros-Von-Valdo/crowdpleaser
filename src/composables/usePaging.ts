import { computed, ref, watch, type Ref } from "vue";
import { readLocal, STORAGE_KEYS, writeLocal } from "../lib/storage";

export const PAGE_SIZES = [5, 10] as const;
const DEFAULT_SIZE = 10;

function savedSize(): number {
  const n = Number(readLocal(STORAGE_KEYS.pageSize));
  return (PAGE_SIZES as readonly number[]).includes(n) ? n : DEFAULT_SIZE;
}

/** Paginação simples de uma lista; o tamanho da página (5 ou 10) fica lembrado neste computador. */
export function usePaging<T>(items: Ref<readonly T[]>) {
  const pageSize = ref(savedSize());
  const page = ref(1);
  const pages = computed(() => Math.max(1, Math.ceil(items.value.length / pageSize.value)));
  const offset = computed(() => (page.value - 1) * pageSize.value);
  const paged = computed(() => items.value.slice(offset.value, offset.value + pageSize.value));

  // lista nova ou tamanho diferente: volta ao início sem deixar a página fora do intervalo
  watch([pageSize, () => items.value.length], () => {
    if (page.value > pages.value) page.value = pages.value;
  });
  watch(pageSize, (n) => {
    page.value = 1;
    writeLocal(STORAGE_KEYS.pageSize, String(n));
  });
  watch(page, () => document.querySelector("main")?.scrollTo({ top: 0, behavior: "smooth" }));

  return { page, pageSize, pages, paged, offset };
}
