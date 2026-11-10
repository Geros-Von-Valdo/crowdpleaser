<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import Icon from "./Icon.vue";
import Modal from "./Modal.vue";
import ProgressBar from "./ProgressBar.vue";
import StepList from "./StepList.vue";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();
const store = useProfilesStore();

const input = ref("");
const working = ref(false);
const key = ref("");
const progress = computed(() => (working.value && store.syncing[key.value] ? syncSteps(store.syncing[key.value]) : null));

watch(
  () => props.open,
  (o) => {
    if (o) {
      input.value = "";
      store.error = null;
    }
  },
);

function normalize(v: string) {
  return v.trim().replace(/^.*letterboxd\.com\//i, "").replace(/^[@/]+/, "").split(/[/?#]/)[0].toLowerCase();
}

async function submit() {
  const value = input.value.trim();
  if (!value || working.value) return;
  key.value = normalize(value);
  working.value = true;
  const ok = await store.add(value);
  working.value = false;
  if (ok) emit("close");
}
</script>

<template>
  <Modal :open="open" :title="$t('profiles.addTitle')" :description="$t('profiles.addHelp')" :dismissible="!working" @close="emit('close')">
    <form id="add-profile" @submit.prevent="submit">
      <label class="block text-sm font-medium" for="profile-input">{{ $t("profiles.fieldLabel") }}</label>
      <input
        id="profile-input"
        v-model="input"
        :disabled="working"
        :placeholder="$t('profiles.placeholder')"
        autocomplete="off"
        spellcheck="false"
        class="input mt-1.5"
        autofocus
      />
    </form>

    <div v-if="progress" class="mt-5 rounded-lg border border-border p-4">
      <div class="mb-1.5 flex items-baseline justify-between text-sm">
        <span class="text-muted">{{ $t("data.overall") }}</span>
        <span class="font-semibold tabular-nums">{{ progress.pct }}%</span>
      </div>
      <ProgressBar :value="progress.pct" :label="$t('data.overall')" class="mb-4" />
      <StepList :steps="progress.steps" />
    </div>
    <p v-if="store.error" class="notice notice-danger mt-4" role="alert">{{ store.error }}</p>

    <template #footer>
      <button class="btn btn-ghost" :disabled="working" @click="emit('close')">{{ $t("common.cancel") }}</button>
      <button type="submit" form="add-profile" class="btn btn-primary" :disabled="working || !input.trim()">
        <Icon name="plus" :size="16" />{{ $t("profiles.add") }}
      </button>
    </template>
  </Modal>
</template>
