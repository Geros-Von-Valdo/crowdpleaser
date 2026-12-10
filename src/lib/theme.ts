import { readLocal, STORAGE_KEYS, writeLocal } from "./storage";

export type ThemeChoice = "system" | "light" | "dark";

const darkQuery = () => window.matchMedia("(prefers-color-scheme: dark)");

export function getTheme(): ThemeChoice {
  const v = readLocal(STORAGE_KEYS.theme);
  return v === "light" || v === "dark" || v === "system" ? v : "system";
}

function resolved(choice: ThemeChoice): "light" | "dark" {
  if (choice !== "system") return choice;
  return darkQuery().matches ? "dark" : "light";
}

export function applyTheme(choice: ThemeChoice = getTheme()) {
  document.documentElement.dataset.theme = resolved(choice);
}

export function setTheme(choice: ThemeChoice) {
  writeLocal(STORAGE_KEYS.theme, choice);
  applyTheme(choice);
}

export function initTheme() {
  applyTheme();
  darkQuery().addEventListener("change", () => {
    if (getTheme() === "system") applyTheme("system");
  });
}
