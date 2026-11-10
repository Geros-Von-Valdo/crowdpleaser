
## Rodada: match, busca, exportação de imagem

- **Match (métrica principal)**: `analysis/group.rs::match_parts/match_percent`. Média ponderada de notas (35%), gêneros (30%), filmes em comum (20%) e diretores (15%); componente sem dados sai da conta e os pesos são redistribuídos. Poucas notas em comum são puxadas para 50% (priori de 5 filmes). `Comparison.groupMatch` = média dos pares. Aparece na Comparação (anel + decomposição), no Grupo (anel + ranking de pares) e em cada perfil (match com o principal).
- **Seletor com busca**: `Combobox.vue` (teclado, acentos ignorados) usado por `PersonPicker`.
- **Exportar imagem**: `ShareModal.vue` + `share/render.ts` (canvas: quadrado, vertical, horizontal). Pôsteres via comando `fetch_image` (somente hosts do IMDb/Amazon); PNG salvo em Downloads por `save_image`; "copiar" usa a área de transferência.
- **Perfil principal**: cartão no topo do menu lateral e cartão maior na página Perfis.

## Paginação e exportação de imagem (atualização)
- Listas de recomendações: 20 candidatos, paginação de 5 ou 10 por página (preferência em localStorage).
- Imagem exportada: apenas fotos de perfil (até 4, o resto vira "+N") e o % de match; sem nomes, veredito ou marca. Pôsteres em grade, 1, 5 ou 10 por imagem, nos formatos quadrado/story/wide. Avatares do Letterboxd entram pela allowlist de `fetch_image` (`ltrbxd.com`).

## Nome, imagem e gêneros (atualização)
- Nome do app: **Letterbox Group Hug** (título, barra, janela, productName, crate). O `identifier` do Tauri continua `com.w11.letterbox-analyzer` de propósito: mudar criaria outra pasta de dados e perderia o banco atual.
- Imagem: nomes sob as fotos; com 2 pessoas, foto — anel de match — foto; com 3+ (ou formato wide), anel em cima e fotos centralizadas embaixo.
- Recomendações: o backend devolve um conjunto de 200 candidatos; "Geral" mostra os 20 melhores e cada chip de gênero mostra os 20 melhores daquele gênero, renumerados de 1. A exportação de imagem usa a lista que está na tela. Pôsteres são buscados só para a página visível (`useLazyPosters`).

## Análise de grupo e dupla (fusão da Comparação)
- A tela "Comparação" foi removida (`/comparar` redireciona para `/grupo`); a tela se chama **Grupo e dupla**.
- Quem participa vem dos checkboxes da barra lateral. Com 2 pessoas aparecem as leituras de dupla: só de um / dos dois / só do outro e barras de gêneros lado a lado. Com 3+, os mesmos números viram médias, há "quem assistiu o quê" e uma matriz de gêneros por pessoa. A aba "Duplas" (ranking) só existe com 3+.
- O hero mostra o match e o detalhamento (média dos componentes entre as duplas, `meanParts`).
- Seletores de perfil: barra separando o perfil principal dos demais.

## Git
- `.gitignore` cobre target, bancos locais, `.env`, chaves e TSV do IMDb. O banco real fica na pasta de dados do app, fora do repositório.
- `tests/fixtures/*.html` são páginas de uma conta de teste (`Test_User`); `film_page.html` não era usado e foi removido.
