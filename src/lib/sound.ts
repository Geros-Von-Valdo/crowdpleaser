/**
 * Sons da roleta, sintetizados na hora com Web Audio (sem arquivos): batida de claquete ao girar,
 * tique a cada fatia que passa pelo ponteiro e uma fanfarra curta no resultado.
 * Mudo é guardado neste computador (`lb.sound`).
 */
import { ref, watch } from "vue";
import { readLocal, STORAGE_KEYS, writeLocal } from "./storage";

export const muted = ref(readLocal(STORAGE_KEYS.sound) === "off");
watch(muted, (m) => writeLocal(STORAGE_KEYS.sound, m ? "off" : "on"));

let ctx: AudioContext | null = null;
function audio(): AudioContext | null {
  if (muted.value) return null;
  try {
    ctx ??= new AudioContext();
    if (ctx.state === "suspended") void ctx.resume();
    return ctx;
  } catch {
    return null;
  }
}

function noise(c: AudioContext, seconds: number): AudioBuffer {
  const buf = c.createBuffer(1, Math.ceil(c.sampleRate * seconds), c.sampleRate);
  const d = buf.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  return buf;
}

/** Batida seca de claquete. */
export function clack() {
  const c = audio();
  if (!c) return;
  const t = c.currentTime;
  const src = c.createBufferSource();
  src.buffer = noise(c, 0.09);
  const bp = c.createBiquadFilter();
  bp.type = "bandpass";
  bp.frequency.value = 2200;
  bp.Q.value = 0.9;
  const g = c.createGain();
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(0.55, t + 0.004);
  g.gain.exponentialRampToValueAtTime(0.0001, t + 0.08);
  src.connect(bp).connect(g).connect(c.destination);
  src.start(t);
  // corpo de madeira
  const o = c.createOscillator();
  o.type = "triangle";
  o.frequency.setValueAtTime(320, t);
  o.frequency.exponentialRampToValueAtTime(140, t + 0.06);
  const og = c.createGain();
  og.gain.setValueAtTime(0.25, t);
  og.gain.exponentialRampToValueAtTime(0.0001, t + 0.07);
  o.connect(og).connect(c.destination);
  o.start(t);
  o.stop(t + 0.08);
}

/** Tique da roda (pino batendo na lingueta). */
export function tick(volume = 1) {
  const c = audio();
  if (!c) return;
  const t = c.currentTime;
  const o = c.createOscillator();
  o.type = "square";
  o.frequency.setValueAtTime(1900, t);
  o.frequency.exponentialRampToValueAtTime(900, t + 0.025);
  const g = c.createGain();
  g.gain.setValueAtTime(0.08 * volume, t);
  g.gain.exponentialRampToValueAtTime(0.0001, t + 0.03);
  const hp = c.createBiquadFilter();
  hp.type = "highpass";
  hp.frequency.value = 600;
  o.connect(hp).connect(g).connect(c.destination);
  o.start(t);
  o.stop(t + 0.035);
}

/** Fanfarra curta (arpejo maior) para o resultado. */
export function fanfare() {
  const c = audio();
  if (!c) return;
  const t0 = c.currentTime + 0.02;
  const notes = [523.25, 659.25, 783.99, 1046.5];
  notes.forEach((f, i) => {
    const t = t0 + i * 0.09;
    const last = i === notes.length - 1;
    for (const detune of [-6, 6]) {
      const o = c.createOscillator();
      o.type = "triangle";
      o.frequency.value = f;
      o.detune.value = detune;
      const g = c.createGain();
      const len = last ? 0.9 : 0.22;
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.09, t + 0.015);
      g.gain.exponentialRampToValueAtTime(0.0001, t + len);
      o.connect(g).connect(c.destination);
      o.start(t);
      o.stop(t + len + 0.05);
    }
  });
}

/**
 * Progresso (0–1) de uma curva CSS `cubic-bezier(x1, y1, x2, y2)` no tempo `t` (0–1): o mesmo
 * cálculo do navegador, para os tiques acompanharem a roda.
 */
export function bezierAt(t: number, x1: number, y1: number, x2: number, y2: number): number {
  const bx = (s: number) => 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s ** 2 * x2 + s ** 3;
  const by = (s: number) => 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s ** 2 * y2 + s ** 3;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 30; i++) {
    const mid = (lo + hi) / 2;
    if (bx(mid) < t) lo = mid;
    else hi = mid;
  }
  return by((lo + hi) / 2);
}
