<script setup lang="ts">
import Modal from "./Modal.vue";

defineProps<{ open: boolean; title: string; text?: string; confirmLabel: string; danger?: boolean; busy?: boolean }>();
defineEmits<{ confirm: []; close: [] }>();
</script>

<template>
  <Modal :open="open" :title="title" size="sm" :dismissible="!busy" @close="$emit('close')">
    <p v-if="text" class="help">{{ text }}</p>
    <slot />
    <template #footer>
      <button class="btn btn-ghost" :disabled="busy" @click="$emit('close')">{{ $t("common.cancel") }}</button>
      <button class="btn" :class="danger ? 'btn-danger-solid' : 'btn-primary'" :disabled="busy" @click="$emit('confirm')">
        {{ confirmLabel }}
      </button>
    </template>
  </Modal>
</template>
