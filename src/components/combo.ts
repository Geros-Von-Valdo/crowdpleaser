export interface ComboOption {
  value: number;
  label: string;
  /** texto secundário (também entra na busca), ex.: @usuario */
  sub?: string;
  avatarUrl?: string | null;
  /** etiqueta curta à direita, ex.: "Principal" */
  badge?: string;
  /** Desenha uma barra separando esta opção das seguintes (ex.: perfil principal). */
  separatorAfter?: boolean;
  disabled?: boolean;
}

/** Minúsculas e sem acentos, para buscar "joao" e achar "João". */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}
