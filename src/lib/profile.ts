/** Nome exibido de um perfil (nome público ou, na falta dele, o username). */
export function displayName(p: { displayName: string | null; username: string }): string {
  return p.displayName ?? p.username;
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
