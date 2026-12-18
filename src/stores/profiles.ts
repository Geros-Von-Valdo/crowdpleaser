import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, errorText, onEvent, SETTINGS } from "../api";
import { isAppError } from "../lib/errors";
import { t } from "../i18n";
import { fmtEta, type StepView } from "../lib/format";
import { guessUsername } from "../lib/profile";
import { parseUtc } from "../lib/time";
import { profileHealth } from "../lib/profileHealth";
import type { CheckProgress, ErrorCode, ProfileSummary, SyncProgress, SyncStage } from "../types";

type SyncStep = Exclude<SyncStage, "done">;
const SYNC_ORDER: readonly SyncStep[] = ["profile", "watched", "watchlist", "saving"];
const SYNC_WEIGHT: Record<SyncStep, number> = { profile: 0.05, watched: 0.5, watchlist: 0.4, saving: 0.05 };

/** Ao abrir o app, verifica sozinho os perfis não verificados há mais que isso. */
const AUTO_CHECK_AFTER_MS = 60 * 60 * 1000;
/** a verificação automática roda uma vez por abertura do app */
let autoChecked = false;

/** Início de cada etapa por usuário: base da estimativa de tempo restante. */
const stageStart: Record<string, Record<string, number>> = {};

export function noteStage(p: SyncProgress) {
  const m = (stageStart[p.username] ??= {});
  m[p.stage] ??= Date.now();
  if (p.stage === "done") delete stageStart[p.username];
}

/** Etapas da sincronização de um perfil, com porcentagem e tempo estimado por etapa. */
export function syncSteps(p: SyncProgress): { steps: StepView[]; pct: number | null; current: StepView | null } {
  const cur = p.stage === "done" ? SYNC_ORDER.length : SYNC_ORDER.indexOf(p.stage);
  const steps: StepView[] = SYNC_ORDER.map((id, i) => {
    const state: StepView["state"] = i < cur ? "done" : i === cur ? "active" : "pending";
    let pct: number | null = null;
    let detail: string | undefined;
    if (state === "active" && (id === "watched" || id === "watchlist")) {
      const parts = [
        p.expected ? t("sync.items", { count: p.count, expected: p.expected, page: p.page }) : t("sync.itemsNoTotal", { count: p.count, page: p.page }),
      ];
      if (p.expected) {
        pct = Math.min(99, (p.count / p.expected) * 100);
        const started = stageStart[p.username]?.[id];
        const elapsed = started ? (Date.now() - started) / 1000 : 0;
        if (p.count > 0 && elapsed > 2) {
          const eta = fmtEta(((p.expected - p.count) * elapsed) / p.count);
          if (eta) parts.push(eta);
        }
      }
      detail = parts.join(" · ");
    }
    return { id, label: t(`sync.steps.${id}`), state, pct, detail };
  });
  let acc = 0;
  for (const s of steps) {
    const w = SYNC_WEIGHT[s.id as SyncStep];
    if (s.state === "done") acc += w;
    else if (s.state === "active") acc += w * ((s.pct ?? 0) / 100);
  }
  const pct = p.stage === "done" ? 100 : Math.min(99, Math.round(acc * 100));
  return { steps, pct, current: steps.find((s) => s.state === "active") ?? null };
}

export function progressPct(p: SyncProgress): number | null {
  return syncSteps(p).pct;
}

export const useProfilesStore = defineStore("profiles", () => {
  const profiles = ref<ProfileSummary[]>([]);
  /** username (minúsculo) → último progresso, enquanto estiver sincronizando */
  const syncing = ref<Record<string, SyncProgress>>({});
  const error = ref<string | null>(null);
  const errorCode = ref<ErrorCode | null>(null);
  /** perfil principal ("eu"): base das sugestões de perfis */
  const mainId = ref<number | null>(null);
  const main = computed(() => profiles.value.find((p) => p.id === mainId.value) ?? null);
  /** perfil principal primeiro; os demais na ordem de cadastro */
  const ordered = computed(() => [...profiles.value].sort((a, b) => Number(b.id === mainId.value) - Number(a.id === mainId.value)));
  const others = computed(() => ordered.value.filter((p) => p.id !== mainId.value));
  let unlisten: UnlistenFn | null = null;
  let unlistenCheck: UnlistenFn | null = null;

  async function init() {
    unlisten ??= await onEvent("sync-progress", (p) => {
      noteStage(p);
      syncing.value = { ...syncing.value, [p.username]: p };
    });
    unlistenCheck ??= await onEvent("check-progress", (p) => {
      if (p.id === checkCurrent.value) checkStep.value = p;
    });
    await load();
    if (!autoChecked) {
      autoChecked = true;
      autoCheck();
    }
  }

  /** Verificação rápida automática ao abrir o app (só dos perfis verificados há mais de 1 h). */
  function autoCheck() {
    const now = Date.now();
    const due = ordered.value.filter((p) => now - (parseUtc(p.checkedAt ?? p.lastSyncedAt)?.getTime() ?? 0) >= AUTO_CHECK_AFTER_MS);
    if (due.length) enqueueChecks(due, true);
  }

  async function load() {
    profiles.value = await api.listProfiles();
    try {
      const v = await api.getSetting(SETTINGS.mainProfileId);
      const id = v ? Number(v) : null;
      mainId.value = id !== null && profiles.value.some((p) => p.id === id) ? id : null;
    } catch {
      mainId.value = null;
    }
    // sem principal definido, o primeiro perfil adicionado assume o papel (dá para trocar a qualquer momento)
    if (mainId.value === null && profiles.value.length) await setMain(profiles.value[0].id);
  }

  async function setMain(id: number) {
    mainId.value = id;
    try {
      await api.setSetting(SETTINGS.mainProfileId, String(id));
    } catch (e) {
      error.value = errorText(e);
      errorCode.value = isAppError(e) ? e.code : null;
    }
  }

  /**
   * Fila de downloads de perfil: um por vez, na ordem dos pedidos (o backend também só baixa um
   * perfil por vez e espaça cada requisição). Quem está esperando aparece em `queue`.
   */
  const queue = ref<string[]>([]);
  /** username → mensagem do último erro de download (some ao tentar de novo) */
  const failures = ref<Record<string, string>>({});
  /** adicionados nesta sessão (para as sugestões mostrarem "adicionado" em vez de sumir) */
  const recentlyAdded = ref<Set<string>>(new Set());
  let chain: Promise<unknown> = Promise.resolve();
  /** cancelamento pedido e ainda não concluído (o botão Cancelar não manda de novo) */
  const cancelling = ref<Set<string>>(new Set());
  /** alguns segundos depois de cancelar, ninguém começa download (contra cliques em rajada) */
  const resting = ref(false);
  let restTimer: ReturnType<typeof setTimeout> | undefined;
  const REST_AFTER_CANCEL_MS = 4000;
  function restAfterCancel() {
    resting.value = true;
    clearTimeout(restTimer);
    restTimer = setTimeout(() => (resting.value = false), REST_AFTER_CANCEL_MS);
  }
  /** perfis que a conferência achou em dia (nada foi baixado); some ao baixar de novo */
  const upToDate = ref<Set<string>>(new Set());

  function enqueue(username: string, task: () => Promise<unknown>): Promise<boolean> {
    if (resting.value || syncing.value[username] || queue.value.includes(username)) return Promise.resolve(false);
    const { [username]: _, ...rest } = failures.value;
    failures.value = rest;
    queue.value = [...queue.value, username];
    const turn = chain.then(async () => {
      if (!queue.value.includes(username)) return false; // saiu da fila antes da vez
      queue.value = queue.value.filter((u) => u !== username);
      return runNow(username, task);
    });
    chain = turn.catch(() => {});
    return turn;
  }

  /** Cancela o download de um perfil: tira da fila ou interrompe o que está baixando. */
  function cancelSync(username: string) {
    if (queue.value.includes(username)) dequeue(username);
    else if (syncing.value[username] && !cancelling.value.has(username)) {
      cancelling.value = new Set(cancelling.value).add(username);
      restAfterCancel();
      void api.cancelSync(username).catch(() => {});
    }
  }

  /** Cancela tudo: esvazia a fila e interrompe o download em andamento. */
  function cancelAll() {
    queue.value = [];
    const running = Object.keys(syncing.value).filter((u) => !cancelling.value.has(u));
    if (!running.length) return;
    cancelling.value = new Set([...cancelling.value, ...running]);
    restAfterCancel();
    void api.cancelSync(null).catch(() => {});
  }

  /** Tira da fila um pedido que ainda não começou. */
  function dequeue(username: string) {
    queue.value = queue.value.filter((u) => u !== username);
  }

  async function runNow(username: string, task: () => Promise<unknown>): Promise<boolean> {
    error.value = null;
    errorCode.value = null;
    syncing.value = { ...syncing.value, [username]: { username, stage: "profile", page: 0, count: 0, expected: null } };
    // A lista é recarregada sem `await`: o próximo da fila começa assim que este download acaba,
    // sem esperar a releitura (que pode demorar se a importação do IMDb estiver gravando).
    try {
      await task();
      recentlyAdded.value = new Set(recentlyAdded.value).add(username);
      void load().catch(() => {});
      return true;
    } catch (e) {
      if (isAppError(e) && e.code === "cancelled") return false; // cancelado pela pessoa: não é erro
      const msg = errorText(e);
      error.value = msg;
      errorCode.value = isAppError(e) ? e.code : null;
      failures.value = { ...failures.value, [username]: msg };
      void load().catch(() => {}); // o erro fica registrado no perfil
      return false;
    } finally {
      const { [username]: _, ...rest } = syncing.value;
      syncing.value = rest;
      if (cancelling.value.has(username)) {
        const next = new Set(cancelling.value);
        next.delete(username);
        cancelling.value = next;
      }
    }
  }

  /**
   * Fila de verificações: uma por vez (cada uma faz 3 requisições pequenas, e o backend ainda
   * espaça cada requisição). Pedidos repetidos não entram de novo; perfis baixando são pulados.
   */
  const checkQueue = ref<number[]>([]);
  /** perfil sendo verificado agora */
  const checkCurrent = ref<number | null>(null);
  const checkStep = ref<CheckProgress | null>(null);
  /** a rodada de verificação (para o progresso e o resumo no fim) */
  const checkRun = ref<{ total: number; done: number; ok: number; changed: number; failed: number; auto: boolean; finishedAt: number | null } | null>(null);
  let checkWorker: Promise<void> | null = null;

  /** compatível com quem já perguntava "está verificando este?" */
  const checking = computed(() => new Set([...(checkCurrent.value !== null ? [checkCurrent.value] : []), ...checkQueue.value]));
  const checkingAll = computed(() => checkCurrent.value !== null || checkQueue.value.length > 0);

  /** 0–100 da rodada atual, contando a etapa (1 de 3) do perfil em andamento */
  const checkPct = computed(() => {
    const r = checkRun.value;
    if (!r || !r.total) return null;
    const partial = checkCurrent.value !== null && checkStep.value ? (checkStep.value.step - 1) / checkStep.value.steps : 0;
    return Math.min(100, Math.round(((r.done + partial) / r.total) * 100));
  });

  function replace(updated: ProfileSummary) {
    profiles.value = profiles.value.map((p) => (p.id === updated.id ? updated : p));
  }

  function enqueueChecks(list: ProfileSummary[], auto = false) {
    const fresh = list.filter(
      (p) => p.id !== checkCurrent.value && !checkQueue.value.includes(p.id) && !syncing.value[p.username] && !queue.value.includes(p.username),
    );
    if (!fresh.length) return;
    const run = checkRun.value;
    if (!run || run.finishedAt !== null) {
      checkRun.value = { total: fresh.length, done: 0, ok: 0, changed: 0, failed: 0, auto, finishedAt: null };
    } else {
      run.total += fresh.length;
      run.auto = run.auto && auto;
    }
    checkQueue.value = [...checkQueue.value, ...fresh.map((p) => p.id)];
    checkWorker ??= drainChecks().finally(() => (checkWorker = null));
  }

  async function drainChecks() {
    while (checkQueue.value.length) {
      const [id, ...rest] = checkQueue.value;
      checkQueue.value = rest;
      const p = profiles.value.find((x) => x.id === id);
      const run = checkRun.value!;
      if (!p || syncing.value[p.username]) {
        run.total = Math.max(0, run.total - 1);
        continue;
      }
      checkCurrent.value = id;
      checkStep.value = null;
      try {
        const updated = await api.checkProfile(id);
        replace(updated);
        const h = profileHealth(updated).kind;
        if (h === "changed") run.changed++;
        else if (h === "error") run.failed++;
        else run.ok++;
      } catch {
        run.failed++;
        await load().catch(() => {});
      } finally {
        run.done++;
        checkCurrent.value = null;
        checkStep.value = null;
      }
    }
    if (checkRun.value) checkRun.value.finishedAt = Date.now();
  }

  /** Verifica um perfil (entra na fila de verificações). */
  function check(p: ProfileSummary) {
    enqueueChecks([p]);
  }

  /** Verifica todos, um por vez. */
  function checkAll() {
    enqueueChecks(ordered.value);
  }

  /** Para a rodada: o que está em andamento termina, o resto sai da fila. */
  function stopChecks() {
    const run = checkRun.value;
    if (run) run.total -= checkQueue.value.length;
    checkQueue.value = [];
  }

  function dismissCheckRun() {
    if (checkRun.value?.finishedAt !== null) checkRun.value = null;
  }

  /** perfis cuja última verificação mostrou mudanças */
  const changedProfiles = computed(() => ordered.value.filter((p) => profileHealth(p).kind === "changed"));

  /** Atualiza (download incremental) só os perfis com mudanças. */
  function syncChanged() {
    for (const p of changedProfiles.value) void resync(p, false, false); // a verificação já achou mudança
  }

  /** `input` pode ser URL ou username. Entra na fila; resolve com true se o download deu certo. */
  function add(input: string): Promise<boolean> {
    return enqueue(guessUsername(input), () => api.addProfile(input));
  }

  /**
   * Atualiza um perfil num pedido só ao backend: ele confere (perfil, RSS e 1ª página da watchlist)
   * e, se nada mudou, não baixa nada (fica em `upToDate`); senão baixa só o que mudou, reaproveitando
   * essas leituras. Cancelar vale para tudo. `force` relê a lista inteira (Shift+clique ou "Baixar
   * mesmo assim"); `checkFirst = false` quando uma verificação acabou de achar mudança.
   */
  function resync(p: ProfileSummary, force = false, checkFirst = !force): Promise<boolean> {
    return enqueue(p.username, async () => {
      const before = p.lastSyncedAt;
      const updated = await api.syncProfile(p.id, force, checkFirst && !!before);
      replace(updated);
      const next = new Set(upToDate.value);
      if (before && updated.lastSyncedAt === before) next.add(p.username);
      else next.delete(p.username);
      upToDate.value = next;
    });
  }

  /** Põe todos os perfis na fila: cada um é conferido e só baixa se mudou. */
  async function syncAll(): Promise<{ ok: number; failed: number }> {
    const results = await Promise.all(ordered.value.map((p) => resync(p)));
    const ok = results.filter(Boolean).length;
    return { ok, failed: results.length - ok };
  }

  /** algum perfil baixando ou na fila */
  const busy = computed(() => queue.value.length > 0 || Object.keys(syncing.value).length > 0);

  async function remove(p: ProfileSummary) {
    error.value = null;
    errorCode.value = null;
    try {
      await api.removeProfile(p.id);
      await load();
    } catch (e) {
      error.value = errorText(e);
      errorCode.value = isAppError(e) ? e.code : null;
    }
  }

  return {
    profiles, syncing, queue, failures, recentlyAdded, checking, checkingAll, error, errorCode, mainId, main, ordered, others,
    busy, cancelling, resting, upToDate, setMain, init, load, add, resync, syncAll, dequeue, cancelSync, cancelAll, check, checkAll, remove,
    checkQueue, checkCurrent, checkStep, checkRun, checkPct, changedProfiles, stopChecks, dismissCheckRun, syncChanged,
  };
});
