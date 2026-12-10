/**
 * Tooltips do app no lugar do balão nativo do navegador. Vale para qualquer elemento com `title`,
 * sem mudar os componentes: ao passar o mouse (ou focar pelo teclado) o `title` sai do elemento
 * (o navegador não mostra o dele), o nosso aparece, e o `title` volta ao sair.
 * Textos com quebra de linha (`\n`) viram linhas. Aparece depois de uma pequena espera.
 */
const DELAY_MS = 320;
const GAP = 8;

let tip: HTMLDivElement | null = null;
let target: HTMLElement | null = null;
let saved: string | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

function ensureTip(): HTMLDivElement {
  if (tip) return tip;
  tip = document.createElement("div");
  tip.className = "app-tooltip";
  tip.setAttribute("role", "tooltip");
  tip.id = "app-tooltip";
  document.body.appendChild(tip);
  return tip;
}

function place(el: HTMLElement, t: HTMLDivElement) {
  const r = el.getBoundingClientRect();
  const w = t.offsetWidth;
  const h = t.offsetHeight;
  let top = r.top - h - GAP;
  let below = false;
  if (top < 6) {
    top = r.bottom + GAP;
    below = true;
  }
  const left = Math.min(Math.max(6, r.left + r.width / 2 - w / 2), window.innerWidth - w - 6);
  t.style.top = `${Math.round(top)}px`;
  t.style.left = `${Math.round(left)}px`;
  t.dataset.side = below ? "below" : "above";
  // a setinha aponta para o centro do elemento mesmo quando o balão encosta na borda
  t.style.setProperty("--arrow-x", `${Math.round(r.left + r.width / 2 - left)}px`);
}

function hide() {
  clearTimeout(timer);
  if (target && saved !== null) {
    // só devolve se o Vue não trocou o texto enquanto o mouse estava em cima
    if (!target.hasAttribute("title")) target.setAttribute("title", saved);
    target.removeAttribute("aria-describedby");
  }
  target = null;
  saved = null;
  tip?.classList.remove("is-visible");
}

function show(el: HTMLElement) {
  const text = el.getAttribute("title");
  if (!text?.trim()) return;
  hide();
  target = el;
  saved = text;
  el.removeAttribute("title");
  timer = setTimeout(() => {
    if (target !== el || !el.isConnected) return;
    const t = ensureTip();
    t.textContent = text;
    t.classList.remove("is-visible");
    place(el, t);
    el.setAttribute("aria-describedby", t.id);
    requestAnimationFrame(() => t.classList.add("is-visible"));
  }, DELAY_MS);
}

const withTitle = (n: EventTarget | null) => (n instanceof Element ? (n.closest("[title]") as HTMLElement | null) : null);

export function installTooltips() {
  document.addEventListener("mouseover", (e) => {
    const el = withTitle(e.target);
    if (el && el !== target) show(el);
  });
  document.addEventListener("mouseout", (e) => {
    if (!target) return;
    const to = e.relatedTarget as Node | null;
    if (!to || !target.contains(to)) hide();
  });
  document.addEventListener("focusin", (e) => {
    const el = withTitle(e.target);
    if (el && el === e.target) show(el);
  });
  document.addEventListener("focusout", () => hide());
  document.addEventListener("mousedown", () => hide(), true);
  document.addEventListener("keydown", (e) => e.key === "Escape" && hide());
  window.addEventListener("scroll", () => hide(), true);
  window.addEventListener("blur", () => hide());
}
