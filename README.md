# Letterbox Group Hug

App de desktop (Tauri 2 + Vue 3 + TypeScript) que compara perfis do Letterboxd: match entre pessoas, afinidades,
filmes em comum e recomendações para assistir em grupo ou em dupla. Disponível em português, inglês e francês.

## Como funciona

- Lê as páginas públicas do Letterboxd com calma (requisições espaçadas; para ao receber 403/429).
- Detalhes dos filmes (gêneros, direção, duração, nota) vêm dos arquivos públicos de dados do IMDb. Não há chaves de API.
- Pôsteres são buscados sob demanda, só para o que está na tela.
- Os dados ficam num SQLite local (pasta de dados do app). Nada é enviado a servidores próprios.

## Desenvolvimento

```bash
npm install
npm run tauri dev      # app completo
npm run build          # só o front-end
cd src-tauri && cargo test --lib
```

Ícones: `python tools/gen_icons.py` e depois `npx tauri icon src-tauri/app-icon.svg`.

## Aviso

Projeto não oficial, sem vínculo com o Letterboxd nem com o IMDb. Use com moderação e respeitando os termos de cada site.
