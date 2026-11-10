<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { LOCALES, setLocale, type LocaleCode } from "../i18n";

const { locale } = useI18n();
</script>

<template>
  <select
    :value="locale"
    class="input h-8 text-xs" aria-label="Language"
    @change="setLocale(($event.target as HTMLSelectElement).value as LocaleCode)"
  >
    <option v-for="l in LOCALES" :key="l.code" :value="l.code">{{ l.label }}</option>
  </select>
</template>
