<script setup lang="ts">
import { computed } from "vue";
import Icon from "./Icon.vue";
import { PAGE_SIZES } from "../composables/usePaging";

const props = defineProps<{ total: number; page: number; pages: number; pageSize: number }>();
const emit = defineEmits<{ "update:page": [number]; "update:pageSize": [number] }>();
const from = computed(() => (props.total ? (props.page - 1) * props.pageSize + 1 : 0));
const to = computed(() => Math.min(props.total, props.page * props.pageSize));
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 text-sm">
    <span class="text-muted tabular-nums">{{ $t("pager.range", { from, to, total }) }}</span>
    <div class="flex items-center gap-3">
      <div role="radiogroup" :aria-label="$t('pager.perPage')" class="flex items-center gap-1.5">
        <span class="text-xs text-muted">{{ $t("pager.perPage") }}</span>
        <button
          v-for="n in PAGE_SIZES"
          :key="n"
          role="radio"
          :aria-checked="pageSize === n"
          class="h-8 w-9 cursor-pointer rounded-md border text-xs tabular-nums transition-colors"
          :class="pageSize === n ? 'border-text/40 bg-surface-2 font-medium' : 'border-border text-muted hover:bg-surface-2 hover:text-text'"
          @click="emit('update:pageSize', n)"
        >
          {{ n }}
        </button>
      </div>
      <div class="flex items-center gap-1">
        <button class="btn btn-secondary btn-sm !px-2" :disabled="page <= 1" :aria-label="$t('pager.prev')" @click="emit('update:page', page - 1)">
          <Icon name="chevron" :size="15" class="rotate-90" />
        </button>
        <span class="min-w-14 text-center text-xs tabular-nums text-muted">{{ page }} / {{ pages }}</span>
        <button class="btn btn-secondary btn-sm !px-2" :disabled="page >= pages" :aria-label="$t('pager.next')" @click="emit('update:page', page + 1)">
          <Icon name="chevron" :size="15" class="-rotate-90" />
        </button>
      </div>
    </div>
  </div>
</template>
