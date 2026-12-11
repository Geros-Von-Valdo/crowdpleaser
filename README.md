<p align="center">
  <img src="public/logo.svg" alt="Crowdpleaser" width="380" />
</p>

# Crowdpleaser

App de desktop (Tauri 2 + Vue 3 + TypeScript) que compara perfis do Letterboxd e encontra o *crowdpleaser*: o filme
que agrada o grupo todo. Match entre pessoas, afinidades, filmes em comum e recomendações para assistir em grupo ou
em dupla. Disponível em português, inglês e francês.

## Como funciona

- Lê as páginas públicas do Letterboxd com calma (requisições espaçadas; para ao receber 403/429) — ou importa direto o `.zip` / `.csv` oficial exportado da sua conta do Letterboxd, sem nenhuma requisição ao site.
- Detalhes dos filmes (gêneros, direção, duração, nota) vêm dos arquivos públicos de dados do IMDb. Não há chaves de API. Curtas/itens sem ficha no IMDb podem ir para a lista de ignorados.
- Pôsteres são buscados sob demanda, só para o que está na tela.
- Os dados ficam num SQLite local (pasta de dados do app). Nada é enviado a servidores próprios.
- Cada perfil mostra quando foi baixado e se precisa de atenção (erro, filmes novos no site ou download antigo).
  "Verificar" lê só a página do perfil, uma requisição, para saber se vale baixar de novo.

## Estrutura

```
src/                      front-end (Vue 3 + TypeScript)
  api.ts                  ÚNICA porta para o backend: comandos (invoke) e eventos (listen), tipados
  types.ts                tipos espelhados dos structs do Rust
  lib/                    funções puras: formatação, match, perfis, pôsteres, presets, localStorage, tema
  composables/            lógica reaproveitável com estado (paginação, gêneros, pôsteres sob demanda)
  stores/                 estado global (Pinia): perfis, seleção, IMDb, pôsteres, interface
  components/ views/      telas e peças de interface
  share/render.ts         desenho da imagem exportada (canvas)
  i18n/                   pt-BR, en, fr (mesmas chaves nos três)
  lib/brand.ts            nome do app (o mesmo de productName no tauri.conf.json)

src-tauri/src/            backend (Rust)
  commands/               comandos chamados pelo front, um arquivo por assunto; estado compartilhado em mod.rs
  store/                  SQLite por assunto (perfis, filmes, pôsteres, configurações)
  analysis/               estatísticas, comparação/match e recomendações (puros, testados)
  scraper/                Letterboxd: cliente HTTP, parsers e paginação
  imdb.rs posters.rs      arquivos TSV do IMDb e pôsteres
  net.rs                  User-Agent, clientes HTTP e ritmo entre requisições
  share.rs db.rs          exportação de imagem e migrações do banco
  error.rs                AppError: todos os erros com código estável, traduzidos no front
```

Regras que mantêm o código consistente:
- O front só fala com o Rust por `src/api.ts`; um comando novo entra lá e em `commands/`.
- Estados e etapas trafegam como enums do Rust serializados em minúsculas, espelhados como uniões de strings em `types.ts`.
- Erros saem do Rust como código (`error.rs`, `{ code, ...params }`) e viram texto no front (`lib/errors.ts` + chaves `errors.*`). Nenhuma mensagem para a tela é escrita no Rust.
- Análises (consultas pesadas) rodam fora da thread principal, na conexão só de leitura (`Db::read` + `blocking`).
- Preferências deste computador usam `lib/storage.ts`; preferências ligadas aos dados ficam no banco (`api.setSetting`).
- Texto visível só via i18n, com a mesma chave nos três idiomas. Explicações longas vão em tooltip (`InfoTip`),
  não em parágrafos na tela.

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

## Licença

Distribuído sob a licença [MIT](LICENSE). Fontes embutidas (`Archivo` e `Plus Jakarta Sans`) seguem a licença SIL OFL 1.1 (textos em `src/assets/fonts/`).
