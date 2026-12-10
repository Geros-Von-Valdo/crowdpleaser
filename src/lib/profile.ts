/** Nome exibido de um perfil (nome público ou, na falta dele, o username). */
export function displayName(p: { displayName: string | null; username: string }): string {
  return p.displayName ?? p.username;
}

/**
 * Nome curto para lugares apertados (roda, chips, frases): nomes do Letterboxd podem ser enormes
 * ("Fulano de Tal 🎬 | cinéfilo"). Cabe inteiro → inteiro; senão o primeiro nome, se fizer sentido;
 * senão corta com reticências. O nome completo vai no `title`.
 */
export function shortName(name: string, max = 16): string {
  const clean = name.trim().replace(/\s+/g, " ");
  if ([...clean].length <= max) return clean;
  // primeira palavra com letras (pula emoji e enfeites do começo)
  const first = clean.split(/[\s|·•,/]+/).find((w) => /\p{L}/u.test(w));
  if (first && [...first].length >= 2 && [...first].length <= max) return first;
  return [...clean].slice(0, max - 1).join("").trimEnd() + "…";
}

/**
 * Username a partir do que a pessoa digitou (URL, @usuario...), em minúsculas. Serve só para
 * acompanhar o progresso na tela enquanto o backend valida de verdade (`parse_username` no Rust).
 */
export function guessUsername(input: string): string {
  return input
    .trim()
    .replace(/^.*letterboxd\.com\//i, "")
    .replace(/^[@/]+/, "")
    .split(/[/?#]/)[0]
    .toLowerCase();
}
