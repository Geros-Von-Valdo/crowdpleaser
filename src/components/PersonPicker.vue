<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { displayName } from "../lib/profile";
import type { ProfileSummary } from "../types";
import Combobox from "./Combobox.vue";
import type { ComboOption } from "./combo";

/** Seletor de uma pessoa, com busca. O perfil principal vem primeiro e marcado. */
const props = defineProps<{ modelValue: number | null; people: ProfileSummary[]; mainId: number | null; disabledIds?: number[]; label?: string }>();
defineEmits<{ "update:modelValue": [number] }>();
const { t } = useI18n();

const options = computed<ComboOption[]>(() =>
  props.people.map((p) => ({
    value: p.id,
    label: displayName(p),
    sub: "@" + p.username,
    avatarUrl: p.avatarUrl,
    badge: p.id === props.mainId ? t("combo.main") : undefined,
    disabled: props.disabledIds?.includes(p.id),
    separatorAfter: p.id === props.mainId,
  })),
);
</script>

<template>
  <Combobox
    :model-value="modelValue"
    :options="options"
    :label="label"
    :search-placeholder="$t('combo.search')"
    :empty-text="$t('combo.empty')"
    @update:model-value="$emit('update:modelValue', $event)"
  />
</template>
