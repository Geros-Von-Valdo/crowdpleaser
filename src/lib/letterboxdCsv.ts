import type { CsvFilmInput } from "../types";

export interface ParsedLetterboxdExport {
  username: string | null;
  displayName: string | null;
  watched: CsvFilmInput[];
  watchlist: CsvFilmInput[];
  filesUsed: string[];
}

/** Parser CSV (RFC 4180): lida com aspas, vírgulas internas, `""` escapado, CRLF/LF e BOM. */
export function parseCsv(text: string): Record<string, string>[] {
  const clean = text.replace(/^\uFEFF/, "");
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let inQuotes = false;

  for (let i = 0; i < clean.length; i++) {
    const ch = clean[i];
    if (inQuotes) {
      if (ch === '"') {
        if (clean[i + 1] === '"') {
          cell += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        cell += ch;
      }
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === ",") {
      row.push(cell);
      cell = "";
    } else if (ch === "\r" || ch === "\n") {
      if (ch === "\r" && clean[i + 1] === "\n") i++;
      row.push(cell);
      if (row.some((c) => c.trim() !== "")) rows.push(row);
      row = [];
      cell = "";
    } else {
      cell += ch;
    }
  }
  row.push(cell);
  if (row.some((c) => c.trim() !== "")) rows.push(row);
  if (rows.length < 2) return [];

  const headers = rows[0].map((h) => h.trim().toLowerCase());
  return rows.slice(1).map((r) => {
    const obj: Record<string, string> = {};
    headers.forEach((h, idx) => {
      obj[h] = (r[idx] ?? "").trim();
    });
    return obj;
  });
}

async function inflateRaw(data: Uint8Array): Promise<Uint8Array> {
  const copy = new Uint8Array(data);
  const stream = new Blob([copy]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const buf = await new Response(stream).arrayBuffer();
  return new Uint8Array(buf);
}

/**
 * Extrai os arquivos `.csv` de um `.zip` do Letterboxd usando apenas `DecompressionStream` nativo
 * do WebView2/Chromium (sem bibliotecas externas). Suporta STORE (0) e DEFLATE (8).
 */
async function extractZipCsvs(buffer: ArrayBuffer): Promise<{ name: string; text: string }[]> {
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);

  // Localiza End of Central Directory (0x06054b50) a partir do fim
  const minOffset = Math.max(0, bytes.length - 65557);
  let eocd = -1;
  for (let i = bytes.length - 22; i >= minOffset; i--) {
    if (view.getUint32(i, true) === 0x06054b50) {
      eocd = i;
      break;
    }
  }
  if (eocd < 0) throw new Error("ZIP inválido");

  const entryCount = view.getUint16(eocd + 10, true);
  let offset = view.getUint32(eocd + 16, true);
  const decoder = new TextDecoder("utf-8");
  const out: { name: string; text: string }[] = [];

  for (let i = 0; i < entryCount; i++) {
    if (offset + 46 > bytes.length || view.getUint32(offset, true) !== 0x02014b50) break;
    const method = view.getUint16(offset + 10, true);
    const compSize = view.getUint32(offset + 20, true);
    const nameLen = view.getUint16(offset + 28, true);
    const extraLen = view.getUint16(offset + 30, true);
    const commentLen = view.getUint16(offset + 32, true);
    const localOffset = view.getUint32(offset + 42, true);
    const name = decoder.decode(bytes.subarray(offset + 46, offset + 46 + nameLen));
    offset += 46 + nameLen + extraLen + commentLen;

    if (!name.toLowerCase().endsWith(".csv") || name.includes("__MACOSX/")) continue;
    if (localOffset + 30 > bytes.length || view.getUint32(localOffset, true) !== 0x04034b50) continue;
    const lNameLen = view.getUint16(localOffset + 26, true);
    const lExtraLen = view.getUint16(localOffset + 28, true);
    const dataStart = localOffset + 30 + lNameLen + lExtraLen;
    const slice = bytes.subarray(dataStart, dataStart + compSize);

    let raw: Uint8Array;
    if (method === 0) raw = slice;
    else if (method === 8) raw = await inflateRaw(slice);
    else continue;

    out.push({ name, text: decoder.decode(raw) });
  }
  return out;
}

function slugFromUri(uri: string): string | null {
  const m = uri.match(/letterboxd\.com\/film\/([^/?#]+)/i);
  return m ? m[1].toLowerCase() : null;
}

function parseYear(raw: string | undefined): number | null {
  if (!raw) return null;
  const n = Number.parseInt(raw, 10);
  return Number.isFinite(n) && n >= 1870 && n <= 2100 ? n : null;
}

function parseRating(raw: string | undefined): number | null {
  if (!raw) return null;
  const n = Number.parseFloat(raw.replace(",", "."));
  return Number.isFinite(n) && n >= 0.5 && n <= 5 ? n : null;
}

function filmKey(uri: string, title: string, year: number | null): string {
  const u = uri.trim().toLowerCase();
  if (u) return "u:" + u;
  return `t:${title.trim().toLowerCase()}|${year ?? ""}`;
}

function classifyCsv(path: string): "profile" | "watched" | "ratings" | "watchlist" | "likes" | null {
  const p = path.replace(/\\/g, "/").toLowerCase();
  const base = p.split("/").pop() ?? p;
  if (p.includes("deleted/") || p.includes("orphaned/")) return null;
  if (base === "profile.csv") return "profile";
  if (base === "watched.csv") return "watched";
  if (base === "ratings.csv") return "ratings";
  if (base === "watchlist.csv") return "watchlist";
  if (p.endsWith("likes/films.csv") || base === "likes-films.csv") return "likes";
  return null;
}

/**
 * Lê um arquivo `.zip` exportado do Letterboxd ou um conjunto de `.csv` (`profile.csv`, `watched.csv`,
 * `ratings.csv`, `watchlist.csv`, `likes/films.csv`) e devolve tudo pronto para `api.importProfileCsv`.
 */
export async function parseLetterboxdFiles(fileList: File[]): Promise<ParsedLetterboxdExport> {
  const csvs: { name: string; text: string }[] = [];
  for (const file of fileList) {
    if (file.name.toLowerCase().endsWith(".zip")) {
      const extracted = await extractZipCsvs(await file.arrayBuffer());
      csvs.push(...extracted);
    } else if (file.name.toLowerCase().endsWith(".csv")) {
      const rel = (file as File & { webkitRelativePath?: string }).webkitRelativePath || file.name;
      csvs.push({ name: rel, text: await file.text() });
    }
  }

  let username: string | null = null;
  let displayName: string | null = null;
  const watchedMap = new Map<string, CsvFilmInput>();
  const watchedByTitleYear = new Map<string, string>();
  const watchlistMap = new Map<string, CsvFilmInput>();
  const filesUsed: string[] = [];

  // Processa na ordem: profile → watched → ratings → likes → watchlist
  const order = { profile: 0, watched: 1, ratings: 2, likes: 3, watchlist: 4 } as const;
  const classified = csvs
    .map((f) => ({ ...f, kind: classifyCsv(f.name) }))
    .filter((f): f is { name: string; text: string; kind: keyof typeof order } => f.kind !== null)
    .sort((a, b) => order[a.kind] - order[b.kind]);

  for (const f of classified) {
    const rows = parseCsv(f.text);
    if (!rows.length) continue;
    filesUsed.push(f.name.split("/").slice(-2).join("/"));

    if (f.kind === "profile") {
      const r = rows[0];
      if (r["username"]) username = r["username"].trim();
      const full = [r["given name"], r["family name"]].filter(Boolean).join(" ").trim();
      if (full) displayName = full;
      continue;
    }

    for (const r of rows) {
      const title = r["name"] ?? "";
      if (!title) continue;
      const year = parseYear(r["year"]);
      const uri = r["letterboxd uri"] ?? "";
      const slug = slugFromUri(uri);
      const key = filmKey(uri, title, year);
      const tyKey = `${title.trim().toLowerCase()}|${year ?? ""}`;

      if (f.kind === "watched") {
        if (!watchedMap.has(key)) {
          watchedMap.set(key, { title, year, rating: null, liked: false, slug });
          watchedByTitleYear.set(tyKey, key);
        }
      } else if (f.kind === "ratings") {
        const rating = parseRating(r["rating"]);
        const existingKey = watchedMap.has(key) ? key : watchedByTitleYear.get(tyKey);
        if (existingKey) {
          const item = watchedMap.get(existingKey)!;
          if (rating !== null) item.rating = rating;
          if (!item.slug && slug) item.slug = slug;
        } else {
          watchedMap.set(key, { title, year, rating, liked: false, slug });
          watchedByTitleYear.set(tyKey, key);
        }
      } else if (f.kind === "likes") {
        const existingKey = watchedMap.has(key) ? key : watchedByTitleYear.get(tyKey);
        if (existingKey) {
          watchedMap.get(existingKey)!.liked = true;
        } else {
          watchedMap.set(key, { title, year, rating: null, liked: true, slug });
          watchedByTitleYear.set(tyKey, key);
        }
      } else if (f.kind === "watchlist") {
        if (!watchlistMap.has(key)) {
          watchlistMap.set(key, { title, year, rating: null, liked: false, slug });
        }
      }
    }
  }

  return {
    username,
    displayName,
    watched: [...watchedMap.values()],
    watchlist: [...watchlistMap.values()],
    filesUsed,
  };
}
