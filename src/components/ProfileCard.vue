<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { syncSteps, useProfilesStore, type ProfileSummary } from "../stores/profiles";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import ProgressBar from "./ProgressBar.vue";

const props = defineProps<{ profile: ProfileSummary; main?: boolean; match?: number | null }>();
const { t, locale } = useI18n();
const store = useProfilesStore();

const name = computed(() => props.profile.displayName ?? props.profile.username);
const sync = computed(() => store.syncing[props.profile.username]);
const detail = computed(() => (sync.value ? syncSteps(sync.value) : null));
const confirming = ref(false);

const when = computed(() => {
  if (!props.profile.lastSyncedAt) return t("profiles.never");
  // SQLite devolve "YYYY-MM-DD HH:MM:SS" em UTC
  const d = new Date(props.profile.lastSyncedAt.replace(" ", "T") + "Z");
  return t("profiles.syncedAt", { date: d.toLocaleString(locale.value, { dateStyle: "medium", timeStyle: "short" }) });
});
</script>

<template>
  <article
    class="card relative p-4 sm:p-5"
    :class="main ? 'border-accent/60 bg-accent/[0.06] shadow-sm' : ''"
  >
    <span v-if="main" class="absolute inset-y-0 left-0 w-1 rounded-l-lg bg-accent" aria-hidden="true" />
    <div class="flex flex-wrap items-center gap-x-4 gap-y-3">
      <Avatar :src="profile.avatarUrl" :name="name" :size="main ? 72 : 44" :class="main ? 'ring-2 ring-accent ring-offset-2 ring-offset-surface' : ''" />

      <div class="min-w-0 flex-1 basis-48">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="truncate font-semibold tracking-tight" :class="main ? 'text-xl' : 'text-base'">{{ name }}</h3>
          <span v-if="main" class="badge badge-accent"><Icon name="star" :size="12" />{{ $t("profiles.mainBadge") }}</span>
        </div>
        <p class="text-xs text-muted">@{{ profile.username }} · {{ when }}</p>
        <p v-if="main" class="help mt-1 text-xs">{{ $t("profiles.mainHint") }}</p>
      </div>

      <dl class="flex gap-6 text-sm" :class="main ? '' : 'sm:gap-5'">
        <div v-if="match !== null && match !== undefined" :title="$t('match.withYou')">
          <dt class="text-xs text-muted">{{ $t("match.title") }}</dt>
          <dd class="font-semibold tabular-nums text-accent">{{ match }}%</dd>
        </div>
        <div>
          <dt class="text-xs text-muted">{{ $t("profiles.watched") }}</dt>
          <dd class="font-semibold tabular-nums" :class="main ? 'text-xl' : ''">{{ profile.watchedCount }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted">{{ $t("profiles.watchlistLabel") }}</dt>
          <dd class="font-semibold tabular-nums" :class="main ? 'text-xl' : ''">{{ profile.watchlistCount }}</dd>
        </div>
      </dl>

      <div class="flex items-center gap-1.5">
        <template v-if="!confirming">
          <button class="btn btn-secondary btn-sm" :disabled="!!sync" @click="store.resync(profile)">
            <Icon name="refresh" :size="15" />{{ $t("profiles.resync") }}
          </button>
          <button
            v-if="!main"
            class="btn btn-ghost btn-sm !px-2"
            :title="$t('profiles.makeMain')"
            :aria-label="$t('profiles.makeMain')"
            @click="store.setMain(profile.id)"
          >
            <Icon name="star" :size="16" />
          </button>
          <button
            class="btn btn-ghost btn-sm !px-2 hover:!text-danger"
            :title="$t('profiles.remove')"
            :aria-label="$t('profiles.remove')"
            :disabled="!!sync"
            @click="confirming = true"
          >
            <Icon name="trash" :size="16" />
          </button>
        </template>
        <template v-else>
          <span class="text-sm text-muted">{{ $t("profiles.removeConfirm", { name }) }}</span>
          <button class="btn btn-danger-solid btn-sm" @click="store.remove(profile)">{{ $t("profiles.yes") }}</button>
          <button class="btn btn-ghost btn-sm" @click="confirming = false">{{ $t("common.cancel") }}</button>
        </template>
      </div>
    </div>

    <div v-if="detail" class="mt-4">
      <div class="mb-1.5 flex items-baseline justify-between gap-3 text-sm">
        <span class="min-w-0 truncate">{{ detail.current?.label }}</span>
        <span class="font-semibold tabular-nums text-accent">{{ detail.pct }}%</span>
      </div>
      <ProgressBar :value="detail.pct" :label="detail.current?.label" />
      <p v-if="detail.current?.detail" class="mt-1.5 text-xs text-muted">{{ detail.current.detail }}</p>
    </div>
  </article>
</template>
