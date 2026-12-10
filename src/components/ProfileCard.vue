<script setup lang="ts">
import { computed, ref } from "vue";
import { displayName } from "../lib/profile";
import { profileDiffs } from "../lib/profileHealth";
import { syncSteps, useProfilesStore } from "../stores/profiles";
import type { ProfileSummary } from "../types";
import Avatar from "./Avatar.vue";
import Icon from "./Icon.vue";
import ProfileStatus from "./ProfileStatus.vue";
import ProgressBar from "./ProgressBar.vue";

const props = defineProps<{ profile: ProfileSummary; main?: boolean; match?: number | null }>();
const store = useProfilesStore();

const name = computed(() => displayName(props.profile));
const sync = computed(() => store.syncing[props.profile.username]);
const detail = computed(() => (sync.value ? syncSteps(sync.value) : null));
const checking = computed(() => store.checking.has(props.profile.id));
const confirming = ref(false);
const cancelling = computed(() => store.cancelling.has(props.profile.username));
/** a última conferência achou o perfil em dia e nada foi baixado */
const skipped = computed(() => !sync.value && store.upToDate.has(props.profile.username) && !profileDiffs(props.profile).length);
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
          <span v-if="main" class="badge badge-accent" :title="$t('profiles.mainHint')"><Icon name="star" :size="12" />{{ $t("profiles.mainBadge") }}</span>
        </div>
        <div class="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted">
          <span>@{{ profile.username }}</span>
          <ProfileStatus v-if="!sync" :profile="profile" :checking="checking" />
        </div>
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
          <button
            class="btn btn-secondary btn-sm"
            :disabled="!!sync || store.resting"
            :title="store.resting ? $t('sync.wait') : $t('profiles.resyncHint')"
            @click="store.resync(profile, $event.shiftKey)"
          >
            <Icon name="refresh" :size="15" />{{ $t("profiles.resync") }}
          </button>
          <button
            class="btn btn-ghost btn-sm !px-2"
            :title="$t('status.check')"
            :aria-label="$t('status.check')"
            :disabled="!!sync || checking"
            @click="store.check(profile)"
          >
            <Icon name="scan" :size="16" />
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

    <div v-if="skipped" class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
      <span class="flex items-center gap-1.5"><Icon name="check" :size="13" class="text-accent" />{{ $t("profiles.upToDateSkipped") }}</span>
      <button class="cursor-pointer font-medium text-text underline decoration-border underline-offset-2 hover:decoration-accent disabled:cursor-not-allowed disabled:opacity-50" :disabled="store.resting" @click="store.resync(profile, true)">
        {{ $t("profiles.downloadAnyway") }}
      </button>
    </div>

    <div v-if="detail" class="mt-4">
      <div class="mb-1.5 flex items-baseline justify-between gap-3 text-sm">
        <span class="min-w-0 truncate">{{ detail.current?.label }}</span>
        <span class="flex items-center gap-2">
          <span class="font-semibold tabular-nums text-accent">{{ detail.pct }}%</span>
          <button class="btn btn-secondary btn-sm" :title="$t('sync.cancel')" :disabled="cancelling" @click="store.cancelSync(profile.username)">
            <Icon name="x" :size="14" />{{ cancelling ? $t("sync.cancelling") : $t("common.cancel") }}
          </button>
        </span>
      </div>
      <ProgressBar :value="detail.pct" :label="detail.current?.label" />
      <p v-if="detail.current?.detail" class="mt-1.5 text-xs text-muted">{{ detail.current.detail }}</p>
    </div>
  </article>
</template>
