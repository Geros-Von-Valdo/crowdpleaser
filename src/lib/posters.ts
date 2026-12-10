/**
 * O IMDb entrega o pôster em tamanho original (pesado). As imagens da Amazon aceitam um sufixo de
 * tamanho (`._V1_UX200_.jpg`); outras URLs voltam como estão. Quem usa deve cair para a URL
 * original se a versão reduzida falhar.
 */
export function posterAtWidth(url: string, width: number): string {
  return url.replace(/\._V1_.*\.jpg$/i, `._V1_UX${width}_.jpg`);
}
