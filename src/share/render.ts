import { api } from "../api";
import { posterAtWidth } from "../lib/posters";

/** Imagem para compartilhar: desenhada direto no canvas, sem bibliotecas. */
export type ShareFormat = "square" | "story" | "wide";

export interface SharePerson {
  name: string;
  avatarUrl: string | null;
}

export interface ShareFilm {
  title: string;
  year: number | null;
  /** nota do IMDb, 0–10 */
  imdb: number | null;
  posterUrl: string | null;
}

export interface ShareInput {
  people: SharePerson[];
  match: number | null;
  matchLabel: string;
  films: ShareFilm[];
}

export const SIZES: Record<ShareFormat, [number, number]> = { square: [1080, 1080], story: [1080, 1920], wide: [1920, 1080] };
/** Quantidades oferecidas na janela de exportação. */
export const COUNTS = [1, 5, 10] as const;

/** Mesmas fontes do app (embutidas; `renderShare` espera elas carregarem antes de desenhar). */
const FONT = '"Plus Jakarta Sans",system-ui,-apple-system,"Segoe UI",sans-serif';
const DISPLAY = '"Archivo","Bahnschrift",sans-serif';
/** Cores sólidas da identidade (sem degradê), as mesmas do ícone em src-tauri/app-icon.svg. */
const C = { bg: "#0e1116", surface2: "#1d232c", text: "#e6e9ee", muted: "#98a2b1", lime: "#c6dc2e", iconBg: "#141920", green: "#3ec97a", gold: "#f5c518" };
const CLAPPER =
  "M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3ZM6.2 5.3l3.1 3.9M12.4 3.4l3.1 4M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-8Z";

// ---------------------------------------------------------------------------
// pôsteres
// ---------------------------------------------------------------------------
const cache = new Map<string, Promise<HTMLImageElement | null>>();

function decode(src: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

/** Pelo backend (o canvas não pode ler imagens de outro domínio): tenta 420 px e cai para o original. */
export function loadImage(url: string): Promise<HTMLImageElement | null> {
  let p = cache.get(url);
  if (!p) {
    const big = posterAtWidth(url, 420); // só pôsteres do IMDb mudam
    p = (async () => {
      for (const u of big === url ? [url] : [big, url]) {
        try {
          const img = await decode(await api.fetchImage(u));
          if (img) return img;
        } catch {
          /* tenta o próximo */
        }
      }
      return null;
    })();
    cache.set(url, p);
  }
  return p;
}

// ---------------------------------------------------------------------------
// desenho
// ---------------------------------------------------------------------------
type Ctx = CanvasRenderingContext2D;

function font(ctx: Ctx, px: number, weight = 400, family = FONT) {
  ctx.font = `${weight} ${px}px ${family}`;
}

/** Quebra o texto em até `maxLines` linhas; a última recebe reticências se faltar espaço. */
export function wrap(ctx: Ctx, text: string, maxW: number, maxLines: number): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  let line = "";
  for (let i = 0; i < words.length; i++) {
    const test = line ? `${line} ${words[i]}` : words[i];
    if (ctx.measureText(test).width <= maxW || !line) {
      line = test;
    } else {
      lines.push(line);
      line = words[i];
      if (lines.length === maxLines - 1) {
        line = words.slice(i).join(" ");
        break;
      }
    }
  }
  if (line) lines.push(line);
  return lines.slice(0, maxLines).map((l, i, arr) => (i === arr.length - 1 ? ellipsize(ctx, l, maxW) : l));
}

function ellipsize(ctx: Ctx, text: string, maxW: number): string {
  if (ctx.measureText(text).width <= maxW) return text;
  let t = text;
  while (t.length > 1 && ctx.measureText(t + "…").width > maxW) t = t.slice(0, -1);
  return t.trimEnd() + "…";
}

function rr(ctx: Ctx, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

function background(ctx: Ctx, w: number, h: number) {
  ctx.fillStyle = C.bg;
  ctx.fillRect(0, 0, w, h);
}

const THUMB = "M8.3 10.8 L11.4 3.4 C11.9 2.2 13.3 1.7 14.5 2.3 C15.4 2.8 15.9 3.8 15.6 4.9 L14.6 9.4 L19.4 9.4 C21.1 9.4 22.2 10.9 21.9 12.6 L20.5 18.7 C20.2 20.0 19.0 21.0 17.6 21.0 L9.9 21.0 C9.0 21.0 8.3 20.3 8.3 19.4 Z";
const STAR = "M12 1.8l3.1 6.3 6.9 1-5 4.9 1.2 6.9L12 17.6 5.8 20.9 7 14 2 9.1l6.9-1z";

/** Mini ícone do app (joinha + 3 estrelas: verde, limão, amarelo), mesma geometria de src-tauri/app-icon.svg (caixa 128). */
function appIcon(ctx: Ctx, x: number, y: number, size: number) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(size / 128, size / 128);
  ctx.fillStyle = C.iconBg;
  ctx.beginPath();
  ctx.roundRect(0, 0, 128, 128, 28);
  ctx.fill();
  ctx.save();
  ctx.translate(26, 14);
  ctx.scale(3.15, 3.15);
  ctx.fillStyle = C.lime;
  ctx.beginPath();
  ctx.roundRect(2, 10.5, 4.4, 10.5, 2);
  ctx.fill();
  ctx.fill(new Path2D(THUMB));
  ctx.restore();
  const starPath = new Path2D(STAR);
  for (const [sx, color] of [[25.7, C.green], [52.24, C.lime], [78.78, C.gold]] as const) {
    ctx.save();
    ctx.translate(sx, 91);
    ctx.scale(0.98, 0.98);
    ctx.fillStyle = color;
    ctx.fill(starPath);
    ctx.restore();
  }
  ctx.restore();
}

const TICKET_CLIP =
  "M13 6 H104.5 A3.5 3.5 0 0 0 111.5 6 H275 Q282 6 282 13 V22.5 A5.5 5.5 0 0 0 282 33.5 V43 Q282 50 275 50 H111.5 A3.5 3.5 0 0 0 104.5 50 H13 Q6 50 6 43 V33.5 A5.5 5.5 0 0 0 6 22.5 V13 Q6 6 13 6 Z";
const STUB_OUTLINE = "M104.5 6 H13 Q6 6 6 13 V22.5 A5.5 5.5 0 0 0 6 33.5 V43 Q6 50 13 50 H104.5";

/** Wordmark em formato de ingresso (mesma geometria de BrandWordmark.vue, caixa 288×56). */
function ticketWordmark(ctx: Ctx, x: number, y: number, height: number) {
  const k = height / 56;
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(k, k);
  ctx.save();
  ctx.clip(new Path2D(TICKET_CLIP));
  ctx.fillStyle = "#1b222c";
  ctx.fillRect(6, 6, 102, 44);
  ctx.fillStyle = C.lime;
  ctx.fillRect(108, 6, 174, 44);
  ctx.strokeStyle = C.iconBg;
  ctx.lineWidth = 2;
  ctx.lineCap = "round";
  ctx.setLineDash([3.2, 3.4]);
  ctx.beginPath();
  ctx.moveTo(108, 12.5);
  ctx.lineTo(108, 43.5);
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.textAlign = "center";
  ctx.textBaseline = "alphabetic";
  font(ctx, 20, 900, DISPLAY);
  ctx.fillStyle = C.text;
  ctx.fillText("CROWD", 60, 25);

  const starPath = new Path2D(STAR);
  for (const [sx, color] of [[35.5, C.green], [53.3, C.lime], [71.1, C.gold]] as const) {
    ctx.save();
    ctx.translate(sx, 32.2);
    ctx.scale(0.56, 0.56);
    ctx.fillStyle = color;
    ctx.fill(starPath);
    ctx.restore();
  }

  ctx.textBaseline = "middle";
  font(ctx, 28, 900, DISPLAY);
  ctx.fillStyle = C.iconBg;
  ctx.fillText("PLEASER", 192, 28.5);
  ctx.restore();

  ctx.strokeStyle = "#313d4d";
  ctx.lineWidth = 1.6;
  ctx.lineJoin = "round";
  ctx.stroke(new Path2D(STUB_OUTLINE));
  ctx.restore();
}

/** Assinatura discreta no rodapé: mini ícone + ingresso estilizado, no canto inferior direito. */
const SIGN_H = 38;
function signature(ctx: Ctx, w: number, h: number, margin: number) {
  const ticketW = Math.round((SIGN_H * 288) / 56);
  const iconS = SIGN_H - 4;
  const x = w - margin - ticketW - iconS - 10;
  const y = h - margin - SIGN_H;
  ctx.globalAlpha = 0.92;
  appIcon(ctx, x, y + 2, iconS);
  ticketWordmark(ctx, x + iconS + 10, y, SIGN_H);
  ctx.globalAlpha = 1;
}

function clapper(ctx: Ctx, x: number, y: number, size: number, color: string) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(size / 24, size / 24);
  ctx.strokeStyle = color;
  ctx.lineWidth = 1.8;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.stroke(new Path2D(CLAPPER));
  ctx.restore();
}

function ring(ctx: Ctx, cx: number, cy: number, r: number, pct: number, label: string) {
  const lw = r * 0.18;
  ctx.lineWidth = lw;
  ctx.lineCap = "round";
  ctx.strokeStyle = C.surface2;
  ctx.beginPath();
  ctx.arc(cx, cy, r, 0, Math.PI * 2);
  ctx.stroke();
  ctx.strokeStyle = C.lime;
  ctx.beginPath();
  ctx.arc(cx, cy, r, -Math.PI / 2, -Math.PI / 2 + (Math.max(1, pct) / 100) * Math.PI * 2);
  ctx.stroke();

  ctx.textBaseline = "alphabetic";
  font(ctx, r * 0.78, 700, DISPLAY);
  const numW = ctx.measureText(String(pct)).width;
  font(ctx, r * 0.36, 600);
  const pw = ctx.measureText("%").width;
  const startX = cx - (numW + pw) / 2;
  ctx.textAlign = "left";
  font(ctx, r * 0.78, 700, DISPLAY);
  ctx.fillStyle = C.text;
  ctx.fillText(String(pct), startX, cy + r * 0.28);
  font(ctx, r * 0.36, 600);
  ctx.fillStyle = C.muted;
  ctx.fillText("%", startX + numW + 2, cy + r * 0.28);
  font(ctx, r * 0.24, 500);
  ctx.textAlign = "center";
  ctx.fillText(label, cx, cy + r * 0.62);
}

function initials(name: string): string {
  return name
    .split(/[\s_.-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((s) => s[0]?.toUpperCase())
    .join("");
}

/** Foto de perfil redonda com contorno; sem foto, as iniciais. */
function avatar(ctx: Ctx, img: HTMLImageElement | null, name: string, cx: number, cy: number, d: number) {
  const r = d / 2;
  ctx.save();
  ctx.beginPath();
  ctx.arc(cx, cy, r, 0, Math.PI * 2);
  ctx.clip();
  if (img) {
    const s = Math.max(d / img.width, d / img.height);
    ctx.drawImage(img, cx - (img.width * s) / 2, cy - (img.height * s) / 2, img.width * s, img.height * s);
  } else {
    ctx.fillStyle = C.surface2;
    ctx.fillRect(cx - r, cy - r, d, d);
    font(ctx, d * 0.38, 700);
    ctx.fillStyle = C.muted;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(initials(name), cx, cy + 1);
  }
  ctx.restore();
  ctx.strokeStyle = C.lime;
  ctx.lineWidth = Math.max(3, d * 0.035);
  ctx.beginPath();
  ctx.arc(cx, cy, r + ctx.lineWidth * 0.9, 0, Math.PI * 2);
  ctx.stroke();
}

function poster(ctx: Ctx, img: HTMLImageElement | null, x: number, y: number, w: number, h: number, r: number) {
  ctx.save();
  rr(ctx, x, y, w, h, r);
  ctx.clip();
  if (img) {
    const s = Math.max(w / img.width, h / img.height);
    const dw = img.width * s;
    const dh = img.height * s;
    ctx.drawImage(img, x + (w - dw) / 2, y + (h - dh) / 2, dw, dh);
  } else {
    ctx.fillStyle = C.surface2;
    ctx.fillRect(x, y, w, h);
    const s = Math.min(w, h) * 0.4;
    clapper(ctx, x + (w - s) / 2, y + (h - s) / 2, s, C.muted);
  }
  ctx.restore();
  ctx.strokeStyle = "rgba(255,255,255,0.10)";
  ctx.lineWidth = 2;
  rr(ctx, x + 1, y + 1, w - 2, h - 2, r);
  ctx.stroke();
}

function meta(f: ShareFilm): string {
  return [f.year, f.imdb !== null ? `IMDb ${f.imdb.toFixed(1)}` : null].filter(Boolean).join(" · ");
}

// ---------------------------------------------------------------------------
// grade de pôsteres
// ---------------------------------------------------------------------------
interface Area { x: number; y: number; w: number; h: number }
const GAP = 20;
const fontFor = (cw: number) => Math.max(15, Math.min(30, cw * 0.105));
const textH = (cw: number) => fontFor(cw) * 3.5 + 12;

/** Escolhe colunas e tamanho para que o maior pôster possível caiba na área. */
export function gridPlan(n: number, area: Area): { cols: number; cw: number } {
  let best = { cols: 1, cw: 40 };
  for (let cols = 1; cols <= n; cols++) {
    const rows = Math.ceil(n / cols);
    let cw = Math.floor((area.w - GAP * (cols - 1)) / cols);
    while (cw > 40 && rows * (cw * 1.5 + textH(cw)) + (rows - 1) * GAP > area.h) cw -= 2;
    if (cw > best.cw) best = { cols, cw };
  }
  return best;
}

function drawGrid(ctx: Ctx, films: ShareFilm[], imgs: (HTMLImageElement | null)[], area: Area) {
  const { cols, cw } = gridPlan(films.length, area);
  const rows = Math.ceil(films.length / cols);
  const ph = cw * 1.5;
  const cell = ph + textH(cw);
  const total = rows * cell + (rows - 1) * GAP;
  const y0 = area.y + (area.h - total) / 2;
  const f = fontFor(cw);
  films.forEach((film, i) => {
    const r = Math.floor(i / cols);
    const inRow = r === rows - 1 ? films.length - r * cols : cols; // última fileira centralizada
    const rowW = inRow * cw + (inRow - 1) * GAP;
    const x = area.x + (area.w - rowW) / 2 + (i - r * cols) * (cw + GAP);
    const y = y0 + r * (cell + GAP);
    poster(ctx, imgs[i], x, y, cw, ph, Math.max(8, cw * 0.06));
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    font(ctx, f, 700);
    ctx.fillStyle = C.text;
    const ls = wrap(ctx, film.title, cw, 2);
    ls.forEach((l, k) => ctx.fillText(l, x, y + ph + f * 1.25 + k * f * 1.2));
    font(ctx, f * 0.86, 500);
    ctx.fillStyle = C.muted;
    ctx.fillText(ellipsize(ctx, meta(film), cw), x, y + ph + f * 1.25 + (ls.length - 1) * f * 1.2 + f * 1.15);
  });
}

// ---------------------------------------------------------------------------
// cabeçalho: fotos de perfil com nome + anel do match, sempre centralizados
// ---------------------------------------------------------------------------
interface Slot { x: number; y: number; name: string; img: HTMLImageElement | null; extra: boolean }
interface HeaderPlan {
  height: number;
  ring: { cx: number; cy: number; r: number } | null;
  d: number;
  fs: number;
  nameW: number;
  slots: Slot[];
}
interface HeaderOpts { cx: number; top: number; width: number; d: number; r: number; hasRing: boolean; stack?: boolean }

/**
 * Com exatamente duas pessoas e match: foto — anel — foto, na mesma linha.
 * Nos demais casos: anel em cima e a fileira de fotos (até 4, o resto vira "+N") logo abaixo.
 */
function planHeader(people: SharePerson[], imgs: (HTMLImageElement | null)[], o: HeaderOpts): HeaderPlan {
  const shown = people.slice(0, 4);
  const extra = people.length - shown.length;
  const fs = Math.max(18, Math.min(34, o.d * 0.2));
  const labelGap = fs * 1.7; // distância do centro da foto até a linha de base do nome
  const slotOf = (i: number, x: number, y: number): Slot => ({ x, y, name: shown[i].name, img: imgs[i] ?? null, extra: false });
  const ringOuter = o.r * 1.1;

  if (o.hasRing && people.length === 2 && !o.stack) {
    const cy = o.top + Math.max(ringOuter, o.d / 2 + 4);
    const off = ringOuter + o.d * 0.4 + o.d / 2;
    return {
      height: cy - o.top + o.d / 2 + labelGap - o.d / 2 + fs * 0.6 + 8,
      ring: { cx: o.cx, cy, r: o.r },
      d: o.d,
      fs,
      nameW: Math.min(o.width / 2 - off + o.d / 2, o.d * 2.4),
      slots: [slotOf(0, o.cx - off, cy), slotOf(1, o.cx + off, cy)],
    };
  }

  let y = o.top;
  let ring: HeaderPlan["ring"] = null;
  if (o.hasRing) {
    ring = { cx: o.cx, cy: y + ringOuter, r: o.r };
    y += ringOuter * 2 + o.d * 0.3;
  }
  const slotsN = shown.length + (extra > 0 ? 1 : 0);
  const pitch = Math.min(o.d * 1.9, (o.width - 0) / slotsN);
  const d = Math.min(o.d, pitch * 0.62);
  const fs2 = Math.max(16, Math.min(fs, d * 0.2));
  const cy = y + d / 2;
  const x0 = o.cx - ((slotsN - 1) * pitch) / 2;
  const slots: Slot[] = shown.map((_, i) => slotOf(i, x0 + i * pitch, cy));
  if (extra > 0) slots.push({ x: x0 + shown.length * pitch, y: cy, name: "+" + extra, img: null, extra: true });
  return {
    height: cy + d / 2 + fs2 * 1.7 - o.top + 4,
    ring,
    d,
    fs: fs2,
    nameW: pitch - 12,
    slots,
  };
}

function drawHeader(ctx: Ctx, plan: HeaderPlan, match: number | null, matchLabel: string) {
  if (plan.ring && match !== null) ring(ctx, plan.ring.cx, plan.ring.cy, plan.ring.r, match, matchLabel);
  for (const s of plan.slots) {
    avatar(ctx, s.img, s.name, s.x, s.y, plan.d);
    if (s.extra) continue;
    ctx.textAlign = "center";
    ctx.textBaseline = "alphabetic";
    font(ctx, plan.fs, 600);
    ctx.fillStyle = C.text;
    ctx.fillText(ellipsize(ctx, s.name, plan.nameW), s.x, s.y + plan.d / 2 + plan.fs * 1.55);
  }
}

// ---------------------------------------------------------------------------
// layouts
// ---------------------------------------------------------------------------
export async function renderShare(input: ShareInput, format: ShareFormat, canvas: HTMLCanvasElement): Promise<void> {
  const [w, h] = SIZES[format];
  // o Canvas só usa a fonte embutida se ela já estiver carregada
  await Promise.all(
    ['700 40px "Archivo"', '400 20px "Plus Jakarta Sans"', '600 20px "Plus Jakarta Sans"', '700 20px "Plus Jakarta Sans"'].map((f) =>
      document.fonts.load(f).catch(() => []),
    ),
  );
  await document.fonts.ready;
  const [posterImgs, avatarImgs] = await Promise.all([
    Promise.all(input.films.map((f) => (f.posterUrl ? loadImage(f.posterUrl) : Promise.resolve(null)))),
    Promise.all(input.people.slice(0, 4).map((p) => (p.avatarUrl ? loadImage(p.avatarUrl) : Promise.resolve(null)))),
  ]);
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("canvas indisponível");
  background(ctx, w, h);
  const hasRing = input.match !== null;
  const triad = hasRing && input.people.length === 2;

  if (format === "wide") {
    // painel à esquerda, tudo centralizado nele; pôsteres à direita
    const cx = 370;
    const base: HeaderOpts = { cx, top: 0, width: 620, d: 130, r: 140, hasRing, stack: true };
    const height = planHeader(input.people, avatarImgs, base).height;
    const plan = planHeader(input.people, avatarImgs, { ...base, top: (h - height) / 2 });
    drawHeader(ctx, plan, input.match, input.matchLabel);
    // rodapé livre para a assinatura
    drawGrid(ctx, input.films, posterImgs, { x: 740, y: 60, w: w - 740 - 70, h: h - 60 - (SIGN_H + 70) });
    signature(ctx, w, h, 40);
    return;
  }

  const o: HeaderOpts =
    format === "square"
      ? { cx: w / 2, top: 50, width: w - 120, d: triad ? 140 : 100, r: triad ? 100 : 66, hasRing }
      : { cx: w / 2, top: 80, width: w - 120, d: triad ? 210 : 150, r: triad ? 150 : 110, hasRing };
  const plan = planHeader(input.people, avatarImgs, o);
  drawHeader(ctx, plan, input.match, input.matchLabel);
  const gridTop = o.top + plan.height + (format === "square" ? 26 : 50);
  const margin = format === "square" ? 30 : 50;
  drawGrid(ctx, input.films, posterImgs, { x: 60, y: gridTop, w: w - 120, h: h - gridTop - (margin + SIGN_H + 24) });
  signature(ctx, w, h, margin);
}

export function fileName(people: SharePerson[], format: ShareFormat): string {
  return `crowdpleaser-${people.slice(0, 3).map((p) => p.name).join("-")}-${format}`;
}
