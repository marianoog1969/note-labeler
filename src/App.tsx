import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { analyzePage, ask, exportPdf, isScoreFile, readScore, stem, pickMidiPath, pickAudioPath, pickProjectPath, pickPdfs, pickXmlPath, pickPdf, pickSavePath, readFileB64, writeFileB64, type PageLabels } from "./api";
import { Autosaver } from "./autosave";
import { DUR_KINDS, METERS, MIDI_PROGRAM, TUPLETS, barSums, buildMidi, durOf, guessMeter, kindOf, restDur, withKind, type DurKind, type MeterId } from "./rhythm";
import { buildMusicXml, type XmlPage } from "./musicxml";
import type { Slot } from "./player";
import { Icon } from "./icons";
import { openUrl } from "@tauri-apps/plugin-opener";
import { checkUpdate, RELEASES_URL } from "./update";
import { Player, buildSlots, endOf } from "./player";
import { renderAudio, encodeWav, encodeMp3, bytesToB64 } from "./audio";
import { sysTable, maxVoices, mergedBars, meterZones, type SysInfo } from "./systems";
import { BUILTIN_IDS, DEFAULT_INSTRUMENT, REMOTE_GROUPS, Instrument, InstrumentGroup, cachedInstruments, isInstrument, isRemote, loadInstrument } from "./sampler";
import Folkoteca, { FOLKOTECA_URL, isFolkPath, openWeb } from "./Folkoteca";
import { DONATE_URL, DONATE_CONFIGURED, DONATE_QR } from "./donate";
import { ACC_SYMBOL, buildLabels, effectiveStaffSetup, resolveNames, tiltAt, type Clef, type Notation } from "./names";
import { DPI, canvasToPngB64, loadPdf, renderPage, type PdfDoc } from "./pdf";
import type { Acc, Label, NoteState, PageData, Rest, Staff } from "./types";
import { COLOR_NAMES, STR, defaultLang, type Lang } from "./i18n";

const COLORS = {
  azul: { name: "Azul", css: "#1a40bf", rgb: [0.1, 0.25, 0.75] as [number, number, number] },
  negro: { name: "Negro", css: "#111111", rgb: [0, 0, 0] as [number, number, number] },
  rojo: { name: "Rojo", css: "#c0262d", rgb: [0.75, 0.15, 0.18] as [number, number, number] },
  verde: { name: "Verde", css: "#1b7f3b", rgb: [0.1, 0.5, 0.23] as [number, number, number] },
};
type ColorKey = keyof typeof COLORS;

const BASE_WIDTH = 900;
const DUR_SYM: Record<string, string> = { breve: "𝅜", whole: "𝅝", half: "𝅗𝅥", quarter: "♩", eighth: "♪", sixteenth: "𝅘𝅥𝅯", thirtysecond: "𝅘𝅥𝅰", sixtyfourth: "𝅘𝅥𝅱" };
const SETTINGS_KEY = "note-labeler.ajustes";
const RECENT_KEY = "note-labeler.recientes";
const VIEW_KEY = "note-labeler.vista";
const HISTORY_MAX = 100;

interface Settings {
  key: number | "auto";
  clef: Clef | "auto";
  notation: Notation;
  lang: Lang;
  showKey: boolean;
  scale: number;
  color: ColorKey;
  instrument: Instrument;
  tempo: number;
  meter: MeterId | "auto";
  vol: number[];
  vinst: (Instrument | "")[];
  vcol: string[];
  vsize: number[];
  solo: number;
  metro: boolean;
  countIn: boolean;
  repeats: boolean;
  /** voces (pentagramas de cada sistema) que suenan y se exportan */
  voices: boolean[];
  /** secciones del panel abiertas */
  open: Record<string, boolean>;
  /** versión del ajuste de idioma (para pasar a español por defecto una vez) */
  langV?: number;
}
const DEFAULTS: Settings = { key: "auto", clef: "auto", notation: defaultLang() === "en" ? "anglo" : "latin", lang: defaultLang(), langV: 2, showKey: true, scale: 1, color: "azul", instrument: DEFAULT_INSTRUMENT, tempo: 100, meter: "auto", vol: [1, 1, 1, 1], vinst: ["", "", "", ""], vcol: ["", "", "", ""], vsize: [1, 1, 1, 1], solo: -1, metro: false, countIn: false, repeats: true, voices: [true, true, true, true], open: { score: true, text: true, exp: true } };

function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) {
      const c = { ...DEFAULTS, ...JSON.parse(raw) };
      if (!isInstrument(c.instrument)) c.instrument = DEFAULT_INSTRUMENT;
      if (!(c.tempo >= 40 && c.tempo <= 240)) c.tempo = DEFAULTS.tempo;
      if (!c.langV) { c.lang = "es"; c.langV = 2; }
      if (!c.open || typeof c.open !== "object") c.open = DEFAULTS.open;
      if (!Array.isArray(c.voices) || c.voices.length !== 4) c.voices = DEFAULTS.voices;
      if (c.meter !== "auto" && !METERS.some((m) => m.id === c.meter)) c.meter = "auto";
      return c;
    }
  } catch { /* sin ajustes guardados */ }
  return DEFAULTS;
}
function loadRecent(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (raw) return JSON.parse(raw);
  } catch { /* nada */ }
  return [];
}
function loadViews(): Record<string, { page: number; pageW: number }> {
  try {
    const raw = localStorage.getItem(VIEW_KEY);
    if (raw) return JSON.parse(raw);
  } catch { /* nada */ }
  return {};
}
const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;

const nextTup = (t: number) => { const o = [0, ...TUPLETS]; return o[(o.indexOf(t) + 1) % o.length]; };
interface Snapshot { page: number; notes: NoteState[]; rests: Rest[] }
type Toast = { text: string; kind: "info" | "ok" | "error" } | null;

function Section({ id, title, open, onToggle, children }: { id: string; title: string; open: boolean; onToggle: (id: string) => void; children: React.ReactNode }) {
  return (
    <div className={"sect" + (open ? " open" : "")}>
      <button className="sect-head" onClick={() => onToggle(id)} aria-expanded={open}>
        <Icon name="chevron" size={14} />
        <span>{title}</span>
      </button>
      {open && <div className="sect-body">{children}</div>}
    </div>
  );
}

const fmtTime = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

export default function App() {
  const [path, setPath] = useState<string | null>(null);
  const [doc, setDoc] = useState<PdfDoc | null>(null);
  const [page, setPage] = useState(1);
  const [pageInput, setPageInput] = useState("1");
  const [pages, setPages] = useState<Record<number, PageData>>({});
  const [selected, setSelectedRaw] = useState<number | null>(null);
  const setSelected = useCallback((v: number | null) => { setSelectedRaw(v); setMulti([]); }, []);
  const [mode, setMode] = useState<"select" | "add" | "rest">("select");
  const [multi, setMulti] = useState<number[]>([]);
  const [box, setBox] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const boxDrag = useRef(false);
  const [selRest, setSelRest] = useState<number | null>(null);
  const [cfg, setCfg] = useState<Settings>(loadSettings);
  const [pageW, setPageW] = useState(BASE_WIDTH);
  const [busy, setBusy] = useState(false);
  const [busyText, setBusyText] = useState("");
  const [toast, setToast] = useState<Toast>(null);
  const [newVer, setNewVer] = useState<string | null>(null);
  useEffect(() => { void checkUpdate(__APP_VERSION__).then(setNewVer); }, []);
  const [undoCount, setUndoCount] = useState(0);
  const [redoCount, setRedoCount] = useState(0);
  const [recent, setRecent] = useState<string[]>(loadRecent);
  const [help, setHelp] = useState(false);
  const [manual, setManual] = useState(false);
  const [donate, setDonate] = useState(false);
  const [galician, setGalician] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const [busyFrac, setBusyFrac] = useState<number | null>(null);
  const [loop, setLoop] = useState(false);
  const [pos, setPos] = useState(0);
  const [playIds, setPlayIds] = useState<number[]>([]);
  const [warnIdx, setWarnIdx] = useState(-1);
  const [stand, setStand] = useState(false);
  const [standFit, setStandFit] = useState<"page" | "width">("page");
  const [standW, setStandW] = useState(BASE_WIDTH);
  const [idle, setIdle] = useState(false);
  const savedView = useRef<{ page: number; pageW: number } | null>(null);

  const { key, clef, notation, showKey, scale, color, lang, instrument, tempo, meter, voices } = cfg;
  const { vol, vinst, vcol, vsize, solo, metro, countIn, repeats } = cfg;
  const voiceOn = useCallback((v: number) => (solo >= 0 ? v === solo : voices[v] ?? true), [solo, voices]);
  const L = STR[lang] ?? STR.en;
  const patchCfg = (p: Partial<Settings>) => setCfg((c) => ({ ...c, ...p }));
  const colorCss = COLORS[color]?.css ?? COLORS.azul.css;

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const viewRef = useRef<HTMLDivElement>(null);
  const rendered = useRef(new Map<number, HTMLCanvasElement>());
  const pagesRef = useRef<Record<number, PageData>>({});
  const pending = useRef(new Map<number, Promise<PageData>>());
  const undoStack = useRef<Snapshot[]>([]);
  const redoStack = useRef<Snapshot[]>([]);
  const nextId = useRef(1);
  const pendingProj = useRef<{ pages: Record<number, PageData>; file: string; savedAt: number } | null>(null);
  const saver = useRef<Autosaver | null>(null);
  /** giro añadido a cada página, y lo que había en ella con cada giro («página|grados») */
  const turns = useRef<Record<number, number>>({});
  const turned = useRef(new Map<string, PageData>());
  const toastTimer = useRef<number | undefined>(undefined);

  const data: PageData | undefined = pages[page];
  const numPages = doc?.numPages ?? 0;

  const notify = useCallback((text: string, kind: "info" | "ok" | "error" = "info") => {
    window.clearTimeout(toastTimer.current);
    setToast({ text, kind });
    if (kind !== "error") toastTimer.current = window.setTimeout(() => setToast(null), 4500);
  }, []);

  useEffect(() => {
    try { localStorage.setItem(SETTINGS_KEY, JSON.stringify(cfg)); } catch { /* ignorar */ }
  }, [cfg]);
  useEffect(() => { setPageInput(String(page)); }, [page]);

  // ------------------------------------------------------------------ carga
  const ensurePage = useCallback((d: PdfDoc, n: number): Promise<PageData> => {
    const cached = pagesRef.current[n];
    if (cached && rendered.current.has(n)) return Promise.resolve(cached);
    let p = pending.current.get(n);
    if (!p && cached) {
      // página cargada desde un proyecto: solo falta dibujarla
      p = (async () => {
        const r = await renderPage(d, n, cached.turn);
        rendered.current.set(n, r.canvas);
        const pd: PageData = { ...pagesRef.current[n] };
        pagesRef.current = { ...pagesRef.current, [n]: pd };
        setPages(pagesRef.current);
        return pd;
      })().finally(() => pending.current.delete(n));
      pending.current.set(n, p);
    }
    if (!p) {
      p = (async () => {
        const turn = turns.current[n] ?? 0;
        const r = await renderPage(d, n, turn);
        rendered.current.set(n, r.canvas);
        const analysis = await analyzePage(canvasToPngB64(r.canvas));
        const notes: NoteState[] = analysis.notes.map((rn) => ({
          ...rn,
          id: nextId.current++,
          acc: (rn.acc ?? "auto") as Acc,
        }));
        const pd: PageData = { analysis, notes, view: r.view, rotate: r.rotate, turn };
        pagesRef.current = { ...pagesRef.current, [n]: pd };
        setPages(pagesRef.current);
        return pd;
      })().finally(() => pending.current.delete(n));
      pending.current.set(n, p);
    }
    return p;
  }, []);

  const fitWidth = useCallback(() => {
    const el = viewRef.current;
    if (el) setPageW(Math.max(400, Math.min(1800, el.clientWidth - 48)));
  }, []);

  const openPath = useCallback(
    async (p: string) => {
      try {
        setBusy(true);
        setBusyText(L.openingPdf);
        const score = await readScore(p);
        const d = await loadPdf(score.b64);
        await saver.current?.flush();
        const saved = await Autosaver.read(score.key);
        const proj = pendingProj.current;
        // un proyecto manda sobre lo autoguardado, salvo que sean cambios suyos posteriores a guardarlo
        const restore = !!saved && (!proj || (saved.project === proj.file && saved.savedAt > proj.savedAt));
        const start: Record<number, PageData> = { ...proj?.pages, ...(restore ? saved.pages : {}) };
        void saver.current?.flush();
        saver.current = new Autosaver(score.key, () => pagesRef.current, (e) => notify(L.autosaveFail(String(e)), "error"));
        saver.current.project = proj?.file ?? saved?.project ?? null;
        Object.values(start).forEach((pg) => pg.notes.forEach((n) => { nextId.current = Math.max(nextId.current, n.id + 1); }));
        turns.current = Object.fromEntries(Object.entries(start).map(([n, pg]) => [n, pg.turn ?? 0]));
        turned.current.clear();
        rendered.current.clear();
        pending.current.clear();
        pagesRef.current = start;
        undoStack.current = [];
        redoStack.current = [];
        setUndoCount(0);
        setRedoCount(0);
        setPages(pagesRef.current);
        setSelected(null);
        setMode("select");
        setPath(p);
        setDoc(d);
        const sv = loadViews()[p];
        savedView.current = sv ?? null;
        setPage(sv && sv.page >= 1 && sv.page <= d.numPages ? sv.page : 1);
        setWarnIdx(-1);
        setToast(null);
        if (restore) notify(L.restored, "ok");
        setRecent((r) => {
          const nr = [p, ...r.filter((x) => x !== p)].slice(0, 5);
          try { localStorage.setItem(RECENT_KEY, JSON.stringify(nr)); } catch { /* ignorar */ }
          return nr;
        });
      } catch (e) {
        notify(L.openFail(baseName(p), String(e)), "error");
        setRecent((r) => {
          const nr = r.filter((x) => x !== p);
          try { localStorage.setItem(RECENT_KEY, JSON.stringify(nr)); } catch { /* ignorar */ }
          return nr;
        });
      } finally {
        setBusy(false);
      }
    },
    [notify, L]
  );

  const openPdf = async () => {
    try {
      const p = await pickPdf();
      if (p) await openPath(p);
    } catch (e) {
      notify(String(e), "error");
    }
  };

  // ------------------------------------------------------------ proyecto
  const saveProject = async () => {
    if (!doc || !path) return;
    try {
      const dst = await pickProjectPath(stem(path) + ".nlproj", true);
      if (!dst) return;
      const proj = { format: "note-labeler-project", v: 1, savedAt: Date.now(), pdf: path, cfg, page, pages: pagesRef.current };
      await writeFileB64(dst, bytesToB64(new TextEncoder().encode(JSON.stringify(proj))));
      if (saver.current) { saver.current.project = dst; saver.current.write(); }
      notify(L.projSaved(baseName(dst)), "ok");
    } catch (e) { notify(String(e), "error"); }
  };
  const openProjectFile = useCallback(async (file: string) => {
    try {
      const b = atob(await readFileB64(file));
      const proj = JSON.parse(new TextDecoder().decode(Uint8Array.from(b, (c) => c.charCodeAt(0))));
      if (proj.format !== "note-labeler-project") throw new Error("?");
      let pdf: string = proj.pdf;
      try { await readFileB64(pdf); } catch { const q = await pickPdf(); if (!q) return; pdf = q; }
      const pages = Object.fromEntries(Object.entries(proj.pages as Record<number, PageData>).map(([n, pg]) => [n, { ...pg, edited: true }]));
      pendingProj.current = { pages, file, savedAt: proj.savedAt ?? 0 };
      setCfg((c) => ({ ...c, ...proj.cfg, open: c.open }));
      await openPath(pdf);
      pendingProj.current = null;
      if (proj.page >= 1) setPage(proj.page);
      notify(L.projOpened(baseName(file)), "ok");
    } catch (e) { pendingProj.current = null; notify(L.projFail(String(e)), "error"); }
  }, [openPath, notify, L]);
  const openProject = async () => { const f = await pickProjectPath("", false); if (f) await openProjectFile(f); };

  // Exportar varias partituras de una vez, con los ajustes actuales
  const batchExport = async () => {
    try {
      const files = await pickPdfs();
      if (!files.length) return;
      setBusy(true);
      let done = 0;
      const failed: string[] = [];
      const written = new Set<string>();
      for (const f of files) {
        try {
          setBusyText(L.batchFile(baseName(f), done + 1, files.length));
          setBusyFrac(done / files.length);
          const d = await loadPdf((await readScore(f)).b64);
          const out: PageLabels[] = [];
          for (let n = 1; n <= d.numPages; n++) {
            const r = await renderPage(d, n);
            const an = await analyzePage(canvasToPngB64(r.canvas));
            const notes: NoteState[] = an.notes.map((rn, i) => ({ ...rn, id: i + 1, acc: (rn.acc ?? "auto") as Acc }));
            const res = resolveNames(notes, an.staves, { key, clef, notation, showKey });
            const lb = styleLabels(buildLabels(res, an.staves), notes, an.staves);
            out.push({ page: n, view: r.view, rotate: r.rotate, dpi: DPI, font_px: 1.2 * (an.staves[0]?.sp ?? 16.6) * scale, labels: lb });
          }
          // «foto.jpg» y «foto.pdf» en el mismo lote no pueden acabar en el mismo fichero
          let dst = stem(f) + L.suffix;
          for (let k = 2; written.has(dst.toLowerCase()); k++) dst = `${stem(f)} (${k})${L.suffix}`;
          written.add(dst.toLowerCase());
          await exportPdf(f, dst, out, COLORS[color].rgb);
        } catch { failed.push(baseName(f)); }
        done++;
      }
      notify(failed.length ? L.batchPartial(files.length - failed.length, files.length, failed.join(", ")) : L.batchDone(files.length), failed.length ? "error" : "ok");
    } catch (e) { notify(String(e), "error"); }
    finally { setBusy(false); setBusyFrac(null); }
  };

  /** Color y tamaño propios de cada voz en el PDF exportado. */
  const styleLabels = (lb: Label[], notes: NoteState[], staves: Staff[]): Label[] => {
    const st = sysTable(staves);
    const byId = new Map(notes.map((n) => [n.id, n.staff]));
    return lb.map((l) => {
      const si = l.id !== undefined ? byId.get(l.id) : undefined;
      const v = si !== undefined ? st[si]?.voice ?? 0 : 0;
      const c = vcol[v];
      const out: Label = { ...l };
      if (c && COLORS[c as ColorKey]) out.color = COLORS[c as ColorKey].rgb as [number, number, number];
      if (vsize[v] && vsize[v] !== 1) out.size = vsize[v];
      return out;
    });
  };

  // Arrastrar un PDF a la ventana
  useEffect(() => {
    let un: (() => void) | undefined;
    try {
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const t = e.payload.type;
          if (t === "enter" || t === "over") setDragOver(true);
          else if (t === "leave") setDragOver(false);
          else if (t === "drop") {
            setDragOver(false);
            const pj = e.payload.paths.find((x) => /\.nlproj$/i.test(x));
            const f = e.payload.paths.find((x) => isScoreFile(x));
            if (pj) void openProjectFile(pj);
            else if (f) void openPath(f);
            else notify(L.onlyPdf, "error");
          }
        })
        .then((u) => { un = u; })
        .catch(() => { /* fuera de Tauri */ });
    } catch { /* fuera de Tauri */ }
    return () => { un?.(); };
  }, [openPath, openProjectFile, notify, L]);

  // Girar la página 90° a la derecha. Cuatro giros la dejan como estaba, con sus correcciones.
  const rotatePage = async () => {
    const cur = pagesRef.current[page];
    if (!doc || busy) return;
    const from = turns.current[page] ?? 0;
    const to = (from + 90) % 360;
    const back = turned.current.get(`${page}|${to}`);
    if (cur?.edited && !back && !(await ask(L.rotateAsk, L.rotate, L.cancel))) return;
    if (cur) turned.current.set(`${page}|${from}`, cur);
    turns.current[page] = to;
    await reload(back ? { ...pagesRef.current, [page]: back } : withoutPage(page), (s) => s.page !== page);
    saver.current?.touch();
  };
  const withoutPage = (n: number) => {
    const rest = { ...pagesRef.current };
    delete rest[n];
    return rest;
  };
  /** Cambia las páginas por otras y vuelve a dibujar (y analizar, si hace falta) la que se ve. */
  const reload = async (next: Record<number, PageData>, keepUndo: (s: Snapshot) => boolean) => {
    stopPlay();
    undoStack.current = undoStack.current.filter(keepUndo);
    redoStack.current = redoStack.current.filter(keepUndo);
    setUndoCount(undoStack.current.length);
    setRedoCount(redoStack.current.length);
    setSelected(null);
    setSelRest(null);
    rendered.current.delete(page);
    pagesRef.current = next;
    setPages(next);
    try {
      setBusy(true);
      setBusyText(L.analyzingPage(page));
      await ensurePage(doc!, page);
    } catch (e) {
      notify(String(e), "error");
    } finally {
      setBusy(false);
    }
  };
  const hasFixes = useMemo(() => Object.values(pages).some((p) => p.edited || p.turn), [pages]);
  const discardFixes = async () => {
    if (!doc || busy || !(await ask(L.discardAsk, L.discard, L.cancel))) return;
    turns.current = {};
    turned.current.clear();
    rendered.current.clear();
    saver.current?.clear();
    await reload({}, () => false);
  };
  useEffect(() => {
    const save = () => void saver.current?.flush();
    window.addEventListener("pagehide", save);
    return () => window.removeEventListener("pagehide", save);
  }, []);

  // Al cambiar de página: analizar si hace falta
  useEffect(() => {
    if (!doc) return;
    let cancel = false;
    (async () => {
      try {
        setBusy(true);
        setBusyText(L.analyzingPage(page));
        await ensurePage(doc, page);
      } catch (e) {
        if (!cancel) notify(String(e), "error");
      } finally {
        if (!cancel) setBusy(false);
      }
    })();
    return () => { cancel = true; };
  }, [doc, page, ensurePage, notify, L]);

  useEffect(() => {
    const src = rendered.current.get(page);
    const cv = canvasRef.current;
    if (src && cv) {
      cv.width = src.width;
      cv.height = src.height;
      cv.getContext("2d")!.drawImage(src, 0, 0);
    }
  }, [data, page]);

  useEffect(() => {
    if (!doc) return;
    const sv = savedView.current;
    if (sv && sv.pageW >= 400 && sv.pageW <= 2800) setPageW(sv.pageW);
    else fitWidth();
  }, [doc, fitWidth]);
  // recordar página y zoom de cada partitura
  useEffect(() => {
    if (!doc || !path) return;
    const id = window.setTimeout(() => {
      try {
        const v = loadViews();
        delete v[path];
        const keep = Object.entries(v).slice(-29);
        localStorage.setItem(VIEW_KEY, JSON.stringify({ ...Object.fromEntries(keep), [path]: { page, pageW: Math.round(pageW) } }));
      } catch { /* ignorar */ }
    }, 400);
    return () => window.clearTimeout(id);
  }, [doc, path, page, pageW]);

  // Ctrl + rueda = zoom
  useEffect(() => {
    const el = viewRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      if (standRef.current) return;
      setPageW((w) => Math.max(400, Math.min(2800, w * (e.deltaY < 0 ? 1.1 : 1 / 1.1))));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // ---------------------------------------------------------------- nombres
  const resolved = useMemo(
    () => (data ? resolveNames(data.notes, data.analysis.staves, { key, clef, notation, showKey }) : []),
    [data, key, clef, notation, showKey]
  );
  const labels = useMemo(() => (data ? buildLabels(resolved, data.analysis.staves) : []), [data, resolved]);
  const sp = data?.analysis.staves[0]?.sp ?? 16.6;

  // ---------------------------------------------------------------- reproducción
  const player = useRef<Player | null>(null);
  if (!player.current) player.current = new Player();
  const [playing, setPlaying] = useState(false);
  const [instLoading, setInstLoading] = useState(false);
  // instrumentos descargables que ya están en el equipo (los demás llevan ↓ en el selector)
  const [cachedInst, setCachedInst] = useState<Set<string>>(new Set());
  useEffect(() => { void cachedInstruments().then((l) => setCachedInst(new Set(l))); }, []);
  const markCached = useCallback((id: Instrument) => setCachedInst((c) => (c.has(id) ? c : new Set([...c, id]))), []);
  const instOptions = (
    <>
      <optgroup label={L.instBuiltin}>
        {BUILTIN_IDS.map((id) => <option key={id} value={id}>{L.instNames[id]}</option>)}
      </optgroup>
      {(Object.keys(REMOTE_GROUPS) as InstrumentGroup[]).map((g) => (
        <optgroup key={g} label={L.instGroups[g]}>
          {REMOTE_GROUPS[g].map((id) => <option key={id} value={id}>{L.instNames[id] + (cachedInst.has(id) ? "" : " ↓")}</option>)}
        </optgroup>
      ))}
    </>
  );
  const sysT = useMemo(() => (data ? sysTable(data.analysis.staves) : {}), [data]);
  const nVoices = useMemo(() => (data ? Math.min(4, maxVoices(data.analysis.staves)) : 1), [data]);
  const slots = useMemo(
    () =>
      buildSlots(
        resolved.map((r) => ({ id: r.note.id, midi: r.midi, staff: r.note.staff, x: r.note.x, dur: durOf(r.note), tied: r.note.tied, lane: r.note.lane })),
        (data?.analysis.rests ?? []).map((r) => ({ staff: r.staff, x: r.x, dur: restDur(r), lane: r.lane })),
        (si) => data?.analysis.staves[si]?.sp ?? 16,
        { sysOf: (si) => sysT[si], enabled: voiceOn, repeats }
      ),
    [resolved, data, sysT, voiceOn, repeats]
  );
  const volRef = useRef(vol); volRef.current = vol;
  const vinstRef = useRef(vinst); vinstRef.current = vinst;
  const metroRef = useRef(metro); metroRef.current = metro;
  const countRef = useRef(countIn); countRef.current = countIn;
  const beatsRef = useRef(4);
  const beatU = useRef(4);
  { const mm = METERS.find((x) => x.id === meter); beatU.current = mm && mm.den === 8 ? 6 : 4; beatsRef.current = mm ? (mm.den === 8 ? mm.num / 3 : mm.num) : 4; }
  const slotsRef = useRef(slots);
  slotsRef.current = slots;
  const tempoRef = useRef(tempo);
  tempoRef.current = tempo;

  useEffect(() => {
    let cancel = false;
    player.current!.instrument = instrument;
    setInstLoading(true);
    const remote = isRemote(instrument) && !cachedInst.has(instrument);
    if (remote) notify(L.instDownloading);
    player.current!.setInstrument(instrument)
      .then(() => { if (isRemote(instrument)) markCached(instrument); })
      .catch(() => { if (!cancel) notify(remote ? L.instDownloadError : L.instError, "error"); })
      .finally(() => { if (!cancel) setInstLoading(false); });
    return () => { cancel = true; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instrument]);

  const loopTimer = useRef<number | undefined>(undefined);
  const stopPlay = useCallback(() => {
    window.clearTimeout(loopTimer.current);
    player.current!.stop();
    setPlayIds([]);
    setPlaying(false);
  }, []);

  const loopRef = useRef(loop);
  loopRef.current = loop;
  const seekRef = useRef(0);
  const standRef = useRef(stand);
  standRef.current = stand;
  /** página que se ve y total, para el final de la reproducción */
  const where = useRef({ page, numPages });
  where.current = { page, numPages };
  /** la reproducción sigue en cuanto esté lista la página a la que se ha pasado */
  const carryOn = useRef(false);
  useEffect(() => {
    vinst.forEach((id) => {
      if (id) void loadInstrument(id).then(() => { if (isRemote(id)) markCached(id); }).catch(() => notify(isRemote(id) ? L.instDownloadError : L.instError, "error"));
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vinst]);
  const totalT = useMemo(() => endOf(slots), [slots]);

  const playFrom = useCallback((t: number, countInBars = countRef.current ? 1 : 0) => {
    const sl = slotsRef.current;
    if (!sl.length) return;
    let from = sl.findIndex((s) => s.t >= t - 1e-6);
    if (from < 0) from = 0;
    const startT = sl[from].t;
    const ok = player.current!.play(
      sl,
      from,
      tempoRef.current,
      (ids) => { if (ids) { setPlayIds(ids); if (ids.length) setSelected(ids[0]); } else setPlayIds([]); },
      () => {
        setPlaying(false);
        setPlayIds([]);
        const { page: p, numPages: total } = where.current;
        if (standRef.current && total > 1 && (p < total || loopRef.current)) {
          carryOn.current = true;
          setPage(p < total ? p + 1 : 1);
        } else if (loopRef.current) loopTimer.current = window.setTimeout(() => playFromRef.current(startT), 150);
        else { setPos(0); if (standRef.current) setSelected(null); }
      },
      { vol: volRef.current, inst: vinstRef.current, metronome: metroRef.current, countIn: countInBars, beat: beatU.current, beats: beatsRef.current }
    );
    setPlaying(ok);
  }, []);
  const playFromRef = useRef(playFrom);
  playFromRef.current = playFrom;

  const startPlay = useCallback(() => {
    const sl = slotsRef.current;
    if (!sl.length) return;
    if (selected !== null) {
      const s = sl.find((q) => q.ids.includes(selected));
      if (s) { playFrom(s.t); return; }
    }
    playFrom(seekRef.current);
  }, [selected, playFrom]);

  const seek = useCallback((t: number) => {
    seekRef.current = t;
    setPos(t);
    if (player.current!.playing) playFrom(t);
  }, [playFrom]);

  const togglePlay = useCallback(() => {
    if (carryOn.current) carryOn.current = false;
    else if (player.current!.playing) stopPlay();
    else startPlay();
  }, [startPlay, stopPlay]);

  // posición de la barra de progreso mientras suena
  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const tick = () => {
      const p = player.current!.position();
      if (p !== null) setPos(p);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing]);

  // parar al cambiar de página o cerrar
  useEffect(() => { stopPlay(); seekRef.current = 0; setPos(0); }, [page, stopPlay]);
  useEffect(() => () => player.current?.stop(), []);

  // ---------------------------------------------------------------- atril
  // seguir tocando al pasar de página (las que no tienen música se saltan)
  useEffect(() => {
    if (!carryOn.current || !data) return;
    if (!slots.length) {
      if (page < numPages) setPage(page + 1); else carryOn.current = false;
      return;
    }
    carryOn.current = false;
    playFrom(0, 0);
  }, [data, slots, page, numPages, playFrom]);

  // la página siguiente se analiza antes de llegar a ella
  useEffect(() => {
    if (stand && doc && data && page < numPages) void ensurePage(doc, page + 1).catch(() => { /* se avisará al llegar */ });
  }, [stand, doc, data, page, numPages, ensurePage]);

  const toggleStand = useCallback((on: boolean) => {
    carryOn.current = false;
    (document.activeElement as HTMLElement | null)?.blur();
    setStand(on);
    if (on) { setMode("select"); setSelRest(null); setIdle(false); }
    try { void getCurrentWindow().setFullscreen(on).catch(() => { /* se queda en la ventana */ }); } catch { /* fuera de Tauri */ }
  }, []);

  const standGo = useCallback((dir: 1 | -1) => {
    const v = viewRef.current;
    // a lo ancho, primero se baja por la página
    if (dir === 1 && v && v.scrollTop + v.clientHeight < v.scrollHeight - 8) {
      v.scrollBy({ top: v.clientHeight * 0.85, behavior: "smooth" });
      return;
    }
    const to = page + dir;
    if (to < 1 || to > numPages) return;
    carryOn.current = player.current!.playing;
    setPage(to);
  }, [page, numPages]);

  // tamaño de la hoja en la pantalla
  useEffect(() => {
    if (!stand) return;
    const size = () => {
      const cv = canvasRef.current;
      if (!cv || !cv.height) return;
      const w = window.innerWidth;
      setStandW(standFit === "width" ? w : Math.min(w, (window.innerHeight * cv.width) / cv.height));
    };
    size();
    window.addEventListener("resize", size);
    return () => window.removeEventListener("resize", size);
  }, [stand, standFit, data, page]);
  useEffect(() => { if (stand) viewRef.current?.scrollTo({ top: 0 }); }, [stand, standFit, page]);

  // los mandos se esconden si no se mueve el ratón, y la pantalla no se apaga
  useEffect(() => {
    if (!stand) return;
    let timer = 0;
    const wake = () => {
      setIdle(false);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setIdle(true), 3000);
    };
    wake();
    window.addEventListener("mousemove", wake);
    window.addEventListener("touchstart", wake);
    let lock: WakeLockSentinel | null = null;
    let gone = false;
    navigator.wakeLock?.request("screen").then((l) => { if (gone) void l.release(); else lock = l; }).catch(() => { /* no disponible */ });
    return () => {
      gone = true;
      void lock?.release();
      window.clearTimeout(timer);
      window.removeEventListener("mousemove", wake);
      window.removeEventListener("touchstart", wake);
    };
  }, [stand]);

  // ---------------------------------------------------------------- edición
  const updateNotes = useCallback(
    (fn: (n: NoteState[]) => NoteState[]) => {
      const cur = pagesRef.current[page];
      if (!cur) return;
      undoStack.current.push({ page, notes: cur.notes, rests: cur.analysis.rests });
      if (undoStack.current.length > HISTORY_MAX) undoStack.current.shift();
      redoStack.current = [];
      setUndoCount(undoStack.current.length);
      setRedoCount(0);
      pagesRef.current = { ...pagesRef.current, [page]: { ...cur, notes: fn(cur.notes), edited: true } };
      setPages(pagesRef.current);
      saver.current?.touch();
    },
    [page]
  );

  const swap = useCallback((from: Snapshot[], to: Snapshot[]) => {
    const snap = from.pop();
    if (!snap) return;
    const cur = pagesRef.current[snap.page];
    if (!cur) return;
    to.push({ page: snap.page, notes: cur.notes, rests: cur.analysis.rests });
    pagesRef.current = { ...pagesRef.current, [snap.page]: { ...cur, notes: snap.notes, analysis: { ...cur.analysis, rests: snap.rests }, edited: true } };
    setPages(pagesRef.current);
    saver.current?.touch();
    setPage(snap.page);
    setSelected(null);
    setUndoCount(undoStack.current.length);
    setRedoCount(redoStack.current.length);
  }, []);
  const undo = useCallback(() => swap(undoStack.current, redoStack.current), [swap]);
  const redo = useCallback(() => swap(redoStack.current, undoStack.current), [swap]);

  const selSet = useMemo(() => new Set(multi.length > 1 ? multi : selected !== null ? [selected] : []), [multi, selected]);
  const setAcc = useCallback(
    (a: Acc) => {
      if (!selSet.size) return;
      updateNotes((ns) => ns.map((n) => (selSet.has(n.id) ? { ...n, acc: a } : n)));
    },
    [selSet, updateNotes]
  );

  const setKind = useCallback(
    (k: DurKind) => {
      if (!selSet.size) return;
      updateNotes((ns) => ns.map((n) => (selSet.has(n.id) ? { ...n, ...withKind(k) } : n)));
    },
    [selSet, updateNotes]
  );
  const toggleDot = useCallback(() => {
    if (!selSet.size) return;
    updateNotes((ns) => ns.map((n) => (selSet.has(n.id) ? { ...n, dots: (n.dots + 1) % 3 } : n)));
  }, [selSet, updateNotes]);

  const updateRests = useCallback(
    (fn: (r: Rest[]) => Rest[]) => {
      const cur = pagesRef.current[page];
      if (!cur) return;
      undoStack.current.push({ page, notes: cur.notes, rests: cur.analysis.rests });
      if (undoStack.current.length > HISTORY_MAX) undoStack.current.shift();
      redoStack.current = [];
      setUndoCount(undoStack.current.length);
      setRedoCount(0);
      pagesRef.current = { ...pagesRef.current, [page]: { ...cur, analysis: { ...cur.analysis, rests: fn(cur.analysis.rests) }, edited: true } };
      setPages(pagesRef.current);
      saver.current?.touch();
    },
    [page]
  );
  const patchRest = (p: Partial<Rest>) => { if (selRest === null) return; updateRests((rs) => rs.map((r, i) => (i === selRest ? { ...r, ...p } : r))); };
  const deleteRest = () => { if (selRest === null) return; updateRests((rs) => rs.filter((_, i) => i !== selRest)); setSelRest(null); };

  const toggleTied = useCallback(() => {
    if (!selSet.size) return;
    updateNotes((ns) => ns.map((n) => (selSet.has(n.id) ? { ...n, tied: !n.tied } : n)));
  }, [selSet, updateNotes]);
  const toggleTuplet = useCallback(() => {
    if (!selSet.size) return;
    updateNotes((ns) => ns.map((n) => (selSet.has(n.id) ? { ...n, tuplet: nextTup(n.tuplet) } : n)));
  }, [selSet, updateNotes]);

  const shiftPitch = useCallback(
    (d: 1 | -1) => {
      if (!selSet.size || !data) return;
      updateNotes((ns) =>
        ns.map((n) => {
          if (!selSet.has(n.id)) return n;
          const sp = data.analysis.staves[n.staff]?.sp ?? 0;
          return { ...n, step: n.step + d, y: n.y - d * sp / 2 };
        })
      );
    },
    [selSet, data, updateNotes]
  );

  const deleteSelected = useCallback(() => {
    if (!selSet.size) return;
    updateNotes((ns) => ns.filter((n) => !selSet.has(n.id)));
    setSelected(null);
  }, [selSet, updateNotes]);

  const ordered = useMemo(
    () => (data ? [...data.notes].sort((a, b) => a.staff - b.staff || a.x - b.x || b.step - a.step) : []),
    [data]
  );

  // ---------------------------------------------------------- avisos de compases
  interface Warn { staff: number; lane: number; x0: number; x1: number; top: number; bottom: number; sum: number; expected: number; noteId: number | null }
  const warns = useMemo<Warn[]>(() => {
    if (!data) return [];
    const st = data.analysis.staves;
    const base = buildSlots(
      resolved.map((r) => ({ id: r.note.id, midi: r.midi, staff: r.note.staff, x: r.note.x, dur: durOf(r.note), tied: r.note.tied, lane: r.note.lane })),
      data.analysis.rests.map((r) => ({ staff: r.staff, x: r.x, dur: restDur(r), lane: r.lane })),
      (si) => st[si]?.sp ?? 16
    );
    const bars = st.map((s) => mergedBars(s));
    const sums = new Map<string, { sum: number; id: number | null }>();
    for (const s of base) {
      const b = bars[s.staff].filter((x) => x < s.x).length;
      // a dos voces, cada voz del compás suma por su lado
      const k = `${s.staff}|${b}|${s.lane ?? 0}`;
      const cur = sums.get(k);
      sums.set(k, { sum: (cur?.sum ?? 0) + s.dur, id: cur?.id ?? (s.ids[0] ?? null) });
    }
    // los tresillos suman fracciones (2/3): se redondea para que 5,999999 cuente como 6
    sums.forEach((v) => { v.sum = Math.round(v.sum * 1000) / 1000; });
    const count = new Map<number, number>();
    sums.forEach((v) => count.set(v.sum, (count.get(v.sum) ?? 0) + 1));
    const meterSum = meter === "auto" ? null : (METERS.find((m) => m.id === meter)?.sixteenths ?? null);
    const plausible = new Set(METERS.map((m) => m.sixteenths as number));
    // zonas entre indicaciones de compás: cada una tiene su suma esperada (la más repetida en ella)
    const sb = (k: string) => k.split("|").slice(0, 2).join("|");
    const zones = meterZones(st, [...new Set([...sums.keys()].map(sb))].map((k) => k.split("|").map(Number) as [number, number]));
    const zoneCount = new Map<number, Map<number, number>>();
    sums.forEach((v, k) => {
      const z = zones.get(sb(k)) ?? 0;
      const m = zoneCount.get(z) ?? new Map<number, number>();
      m.set(v.sum, (m.get(v.sum) ?? 0) + 1);
      zoneCount.set(z, m);
    });
    const zoneExpected = new Map<number, number>();
    zoneCount.forEach((m, z) => { let bn = 1, best = 0; m.forEach((n, s) => { if (plausible.has(s) && n > bn) { bn = n; best = s; } }); if (best) zoneExpected.set(z, best); });
    const valid = (s: number, si = -1, b = -1) => (meterSum !== null ? s === meterSum : plausible.has(s) && (zoneExpected.get(zones.get(`${si}|${b}`) ?? -1) === s || (count.get(s) ?? 0) >= 3 || sums.get(`${si}|${b - 1}|0`)?.sum === s || sums.get(`${si}|${b + 1}|0`)?.sum === s));
    let expected = meterSum ?? 0;
    if (!expected) { let bn = 0; count.forEach((n, s) => { if (plausible.has(s) && n > bn) { bn = n; expected = s; } }); }
    const out: Warn[] = [];
    const lastBar = new Map<number, number>();
    const firstBar = new Map<number, number>();
    sums.forEach((_, k) => {
      const [si, b] = k.split("|").map(Number);
      lastBar.set(si, Math.max(lastBar.get(si) ?? -1, b));
      firstBar.set(si, Math.min(firstBar.get(si) ?? 1e9, b));
    });
    sums.forEach((v, k) => {
      const [si, b, lane] = k.split("|").map(Number);
      if (valid(v.sum, si, b) || !expected) return;
      const zExp = meterSum ?? zoneExpected.get(zones.get(sb(k)) ?? -1) ?? expected;
      // el primer y el último compás de una línea pueden ser incompletos (anacrusis, repeticiones)
      if (v.sum < zExp && (b === firstBar.get(si) || b === lastBar.get(si))) return;
      const s = st[si];
      const [x0, x1] = [b > 0 ? bars[si][b - 1] : s.x0, bars[si][b] ?? s.x1];
      const dy = tiltAt(s, (x0 + x1) / 2);
      out.push({ staff: si, lane, x0, x1, top: s.top + dy, bottom: s.bottom + dy, sum: v.sum, expected: zExp, noteId: v.id });
    });
    return out.sort((p, q) => p.staff - q.staff || p.x0 - q.x0);
  }, [data, resolved, meter]);

  /** Propuestas para cuadrar el compás del aviso actual: cambiar la figura de un acorde/nota (o de dos) para que sume lo esperado. */
  const fixes = useMemo(() => {
    const w = warns[warnIdx];
    if (!w || !data) return [] as { ids: number[]; label: string; changes: { ids: number[]; kind: DurKind; dots: number }[] }[];
    const sp = data.analysis.staves[w.staff].sp;
    const inBar = data.notes.filter((n) => n.staff === w.staff && (n.lane ?? 0) === w.lane && n.x > w.x0 && n.x <= w.x1).sort((p, q) => p.x - q.x);
    const groups: NoteState[][] = [];
    for (const n of inBar) {
      const g = groups[groups.length - 1];
      if (g && Math.abs(g[0].x - n.x) < 0.8 * sp) g.push(n); else groups.push([n]);
    }
    const restSum = data.analysis.rests.filter((r) => r.staff === w.staff && (r.lane ?? 0) === w.lane && r.x > w.x0 && r.x <= w.x1).reduce((s, r) => s + restDur(r), 0);
    const cur = groups.map((g) => durOf(g[0]));
    const base = cur.reduce((s, d) => s + d, 0) + restSum;
    const opts = (g: NoteState[]) => {
      const o: { kind: DurKind; dots: number; d: number }[] = [];
      for (const kind of DUR_KINDS) for (const dots of [0, 1, 2]) o.push({ kind, dots, d: durOf({ ...g[0], ...withKind(kind), dots }) });
      return o;
    };
    const names = (k: DurKind, d: number) => L.durNames[k].toLowerCase() + (d === 1 ? " ·" : d >= 2 ? " ··" : "");
    const out: { ids: number[]; label: string; changes: { ids: number[]; kind: DurKind; dots: number }[]; cost: number }[] = [];
    const eps = 1e-6;
    groups.forEach((g, i) => {
      for (const o of opts(g)) {
        if (Math.abs(base - cur[i] + o.d - w.expected) < eps && Math.abs(o.d - cur[i]) > eps)
          out.push({ ids: g.map((n) => n.id), label: `#${i + 1}: ${names(kindOf(g[0]), g[0].dots)} → ${names(o.kind, o.dots)}`, changes: [{ ids: g.map((n) => n.id), kind: o.kind, dots: o.dots }], cost: Math.abs(o.d - cur[i]) });
      }
    });
    if (!out.length && groups.length <= 14) {
      for (let i = 0; i < groups.length; i++) for (let j = i + 1; j < groups.length; j++) {
        const rest = base - cur[i] - cur[j];
        for (const a of opts(groups[i])) for (const b of opts(groups[j])) {
          if (Math.abs(rest + a.d + b.d - w.expected) < eps && (a.d !== cur[i] || b.d !== cur[j]))
            out.push({ ids: [...groups[i], ...groups[j]].map((n) => n.id), label: `#${i + 1}: ${names(a.kind, a.dots)} · #${j + 1}: ${names(b.kind, b.dots)}`, changes: [{ ids: groups[i].map((n) => n.id), kind: a.kind, dots: a.dots }, { ids: groups[j].map((n) => n.id), kind: b.kind, dots: b.dots }], cost: Math.abs(a.d - cur[i]) + Math.abs(b.d - cur[j]) });
        }
      }
    }
    return out.sort((p, q) => p.cost - q.cost).slice(0, 5);
  }, [warns, warnIdx, data, L]);
  const applyFix = (f: { changes: { ids: number[]; kind: DurKind; dots: number }[] }) => {
    updateNotes((ns) => ns.map((n) => {
      const c = f.changes.find((x) => x.ids.includes(n.id));
      return c ? { ...n, ...withKind(c.kind), dots: c.dots } : n;
    }));
  };

  const goWarn = useCallback((dir: 1 | -1) => {
    if (!warns.length) return;
    const i = warnIdx < 0 ? (dir === 1 ? 0 : warns.length - 1) : (warnIdx + dir + warns.length) % warns.length;
    setWarnIdx(i);
    const w = warns[i];
    if (w.noteId !== null) setSelected(w.noteId);
    window.setTimeout(() => (document.getElementById("warn-" + i) as unknown as SVGElement | null)?.scrollIntoView({ block: "center", inline: "center", behavior: "smooth" }), 30);
  }, [warns, warnIdx]);
  useEffect(() => { setWarnIdx(-1); }, [page, data]);

  const moveSelection = useCallback(
    (dir: 1 | -1, onlyMarked = false) => {
      const list = onlyMarked ? ordered.filter((n) => n.acc !== "auto") : ordered;
      if (!list.length) return;
      const pos = ordered.findIndex((n) => n.id === selected);
      let next: NoteState | undefined;
      if (pos < 0) next = dir === 1 ? list[0] : list[list.length - 1];
      else if (dir === 1) next = list.find((n) => ordered.indexOf(n) > pos) ?? list[list.length - 1];
      else next = [...list].reverse().find((n) => ordered.indexOf(n) < pos) ?? list[0];
      if (next) setSelected(next.id);
    },
    [ordered, selected]
  );

  // llevar la nota seleccionada a la vista
  useEffect(() => {
    if (selected === null) return;
    const el = svgRef.current?.querySelector(`[data-note="${selected}"]`);
    (el as SVGElement | null)?.scrollIntoView({ block: "center", inline: "center", behavior: "smooth" });
  }, [selected]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t && (t.tagName === "SELECT" || t.tagName === "INPUT")) return;
      const mod = e.ctrlKey || e.metaKey;
      if (stand) {
        // en el atril no se edita: sólo tocar y pasar página (también con un pedal, que manda estas teclas)
        if (mod || e.altKey) return;
        const act: Record<string, () => void> = {
          " ": togglePlay, Escape: () => toggleStand(false), f: () => toggleStand(false), F11: () => toggleStand(false),
          l: () => setLoop((v) => !v),
          ArrowRight: () => standGo(1), ArrowDown: () => standGo(1), PageDown: () => standGo(1),
          ArrowLeft: () => standGo(-1), ArrowUp: () => standGo(-1), PageUp: () => standGo(-1),
        };
        if (act[e.key]) { e.preventDefault(); act[e.key](); }
        return;
      }
      if (mod && e.key.toLowerCase() === "z") { e.preventDefault(); if (e.shiftKey) redo(); else undo(); return; }
      if (mod && e.key.toLowerCase() === "y") { e.preventDefault(); redo(); return; }
      if (mod || e.altKey) return;
      if (e.shiftKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
        e.preventDefault();
        shiftPitch(e.key === "ArrowUp" ? 1 : -1);
        return;
      }
      switch (e.key) {
        case "b": setAcc("b"); break;
        case "n": setAcc("n"); break;
        case "s": case "#": setAcc("#"); break;
        case "a": setAcc("auto"); break;
        case "Delete": case "Backspace": deleteSelected(); break;
        case "ArrowRight": e.preventDefault(); moveSelection(1); break;
        case "ArrowLeft": e.preventDefault(); moveSelection(-1); break;
        case "ArrowDown": e.preventDefault(); moveSelection(1, true); break;
        case "ArrowUp": e.preventDefault(); moveSelection(-1, true); break;
        case " ": e.preventDefault(); togglePlay(); break;
        case "f": case "F11": e.preventDefault(); if (data) toggleStand(true); break;
        case "l": setLoop((v) => !v); break;
        case ",": goWarn(-1); break;
        case ".": goWarn(1); break;
        case "PageDown": setPage((p) => Math.min(numPages || 1, p + 1)); break;
        case "PageUp": setPage((p) => Math.max(1, p - 1)); break;
        case "+": case "=": setMode("add"); break;
        case "v": setMode("select"); break;
        case "r": setMode("rest"); break;
        case "?": setHelp((h) => !h); break;
        case "g": e.preventDefault(); if (!busy) setGalician(true); break;
        case "F1": e.preventDefault(); setManual((v) => !v); break;
        case "Escape": setSelected(null); setMode("select"); setHelp(false); setDonate(false); setManual(false); setGalician(false); break;
        default: return;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setAcc, shiftPitch, togglePlay, deleteSelected, moveSelection, undo, redo, numPages, goWarn, busy, data, stand, standGo, toggleStand]);

  const onSvgClick = (e: React.MouseEvent<SVGSVGElement>) => {
    if (!data || !svgRef.current) return;
    if (boxDrag.current) return;
    if (mode === "select") { setSelected(null); setSelRest(null); return; }
    const pt = svgRef.current.createSVGPoint();
    pt.x = e.clientX;
    pt.y = e.clientY;
    const p = pt.matrixTransform(svgRef.current.getScreenCTM()!.inverse());
    let best = -1;
    let bd = Infinity;
    data.analysis.staves.forEach((s, i) => {
      const y = p.y - tiltAt(s, p.x);
      if (p.x < s.x0 || p.x > s.x1 || y < s.top - 4 * s.sp || y > s.bottom + 4 * s.sp) return;
      const d = Math.abs(y - (s.top + s.bottom) / 2);
      if (d < bd) { bd = d; best = i; }
    });
    if (best < 0) { notify(L.clickInStaff, "info"); return; }
    const s = data.analysis.staves[best];
    const dy = tiltAt(s, p.x);
    if (mode === "rest") {
      const r: Rest = { staff: best, x: p.x, y: (s.top + s.bottom) / 2 + dy, kind: "quarter", dots: 0, tuplet: 0 };
      updateRests((rs) => [...rs, r]);
      setSelected(null);
      setSelRest(data.analysis.rests.length);
      return;
    }
    const step = Math.round((s.bottom + dy - p.y) / (s.sp / 2));
    const n: NoteState = { id: nextId.current++, staff: best, x: p.x, y: s.bottom + dy - (step * s.sp) / 2, step, acc: "auto", hollow: false, stem: true, beams: 0, dots: 0, tied: false, tuplet: 0 };
    updateNotes((ns) => [...ns, n]);
    setSelected(n.id);
  };

  // --------------------------------------------------------------- exportar
  /** Notas y silencios de todas las páginas como instantes, más los compases y el compás (métrica) deducido. */
  const gatherTimeline = async () => {
    if (!doc) return null;
    const all: Slot[] = [];
    const play: Slot[] = [];
    let tOffP = 0;
    const xmlPages: XmlPage[] = [];
    const bl: Record<number, number[]> = {};
    let staffBase = 0;
    let tOff = 0;
    const sysAll: Record<number, SysInfo> = {};
    let sysBase = 0;
    for (let n = 1; n <= doc.numPages; n++) {
      setBusyText(L.preparing(n, doc.numPages));
      setBusyFrac((n - 1) / doc.numPages);
      const pd = await ensurePage(doc, n);
      const res = resolveNames(pd.notes, pd.analysis.staves, { key, clef, notation, showKey });
      Object.assign(sysAll, sysTable(pd.analysis.staves, staffBase, sysBase));
      sysBase += pd.analysis.staves.length;
      const sl = buildSlots(
        res.map((r) => ({ id: r.note.id, midi: r.midi, staff: r.note.staff + staffBase, x: r.note.x, dur: durOf(r.note), tied: r.note.tied, lane: r.note.lane })),
        pd.analysis.rests.map((r) => ({ staff: r.staff + staffBase, x: r.x, dur: restDur(r), lane: r.lane })),
        (si) => pd.analysis.staves[si - staffBase]?.sp ?? 16,
        { sysOf: (si) => sysAll[si], enabled: voiceOn, startAt: tOff, repeats: false }
      );
      all.push(...sl);
      const sp2 = repeats ? buildSlots(
        res.map((r) => ({ id: r.note.id, midi: r.midi, staff: r.note.staff + staffBase, x: r.note.x, dur: durOf(r.note), tied: r.note.tied, lane: r.note.lane })),
        pd.analysis.rests.map((r) => ({ staff: r.staff + staffBase, x: r.x, dur: restDur(r), lane: r.lane })),
        (si) => pd.analysis.staves[si - staffBase]?.sp ?? 16,
        { sysOf: (si) => sysAll[si], enabled: voiceOn, startAt: tOffP, repeats: true }
      ) : sl;
      play.push(...sp2);
      tOffP = Math.max(tOffP, endOf(sp2));
      tOff = Math.max(tOff, endOf(sl));
      pd.analysis.staves.forEach((st, si) => { bl[si + staffBase] = st.barlines; });
      xmlPages.push({ staves: pd.analysis.staves, notes: pd.notes, rests: pd.analysis.rests, resolved: res, setup: effectiveStaffSetup(pd.analysis.staves, key, clef) });
      staffBase += pd.analysis.staves.length;
    }
    const m: MeterId = meter === "auto" ? guessMeter(barSums(all, bl)) : meter;
    return { all, play, xmlPages, m };
  };

  const doAudio = async (mp3: boolean) => {
    if (!doc || !path) return;
    try {
      const dst = await pickAudioPath(stem(path) + (mp3 ? ".mp3" : ".wav"), mp3);
      if (!dst) return;
      setBusy(true);
      const tl = await gatherTimeline();
      if (!tl || !tl.play.some((s) => s.notes.length)) { notify(L.noNotes, "info"); return; }
      setBusyText(L.rendering);
      const mm = METERS.find((q) => q.id === tl.m);
      const buf = await renderAudio(tl.play, tempo, instrument, { vol, inst: vinst, metronome: metro, countIn: countIn ? 1 : 0, beat: mm && mm.den === 8 ? 6 : 4, beats: mm ? (mm.den === 8 ? mm.num / 3 : mm.num) : 4 });
      const bytes = mp3 ? await encodeMp3(buf) : encodeWav(buf);
      await writeFileB64(dst, bytesToB64(bytes));
      notify(L.audioSaved(baseName(dst)), "ok");
    } catch (e) {
      notify(String(e), "error");
    } finally {
      setBusy(false);
      setBusyFrac(null);
    }
  };

  const doMidi = async () => {
    if (!doc || !path) return;
    try {
      const dst = await pickMidiPath(stem(path) + ".mid");
      if (!dst) return;
      setBusy(true);
      const tl = await gatherTimeline();
      if (!tl || !tl.play.some((s) => s.notes.length)) { notify(L.noNotes, "info"); return; }
      const bytes = buildMidi(tl.play, tempo, MIDI_PROGRAM[instrument] ?? 0, tl.m);
      let bin = "";
      bytes.forEach((b) => (bin += String.fromCharCode(b)));
      await writeFileB64(dst, btoa(bin));
      notify(L.midiSaved(baseName(dst)), "ok");
    } catch (e) {
      notify(String(e), "error");
    } finally {
      setBusy(false);
      setBusyFrac(null);
    }
  };

  const doXml = async () => {
    if (!doc || !path) return;
    try {
      const dst = await pickXmlPath(stem(path) + ".musicxml");
      if (!dst) return;
      setBusy(true);
      const tl = await gatherTimeline();
      if (!tl || !tl.all.some((s) => s.notes.length)) { notify(L.noNotes, "info"); return; }
      const xml = buildMusicXml(tl.xmlPages, baseName(stem(path)), tempo, tl.m, voices);
      const bytes = new TextEncoder().encode(xml);
      let bin = "";
      bytes.forEach((b) => (bin += String.fromCharCode(b)));
      await writeFileB64(dst, btoa(bin));
      notify(L.xmlSaved(baseName(dst)), "ok");
    } catch (e) {
      notify(String(e), "error");
    } finally {
      setBusy(false);
      setBusyFrac(null);
    }
  };

  const doExport = async () => {
    if (!doc || !path) return;
    try {
      const def = stem(path) + L.suffix;
      const dst = await pickSavePath(def);
      if (!dst) return;
      setBusy(true);
      const out: PageLabels[] = [];
      for (let n = 1; n <= doc.numPages; n++) {
        setBusyText(L.preparing(n, doc.numPages));
        setBusyFrac((n - 1) / doc.numPages);
        const pd = await ensurePage(doc, n);
        const res = resolveNames(pd.notes, pd.analysis.staves, { key, clef, notation, showKey });
        const lb = styleLabels(buildLabels(res, pd.analysis.staves), pd.notes, pd.analysis.staves);
        const fsp = pd.analysis.staves[0]?.sp ?? 16.6;
        out.push({ page: n, view: pd.view, rotate: pd.rotate ?? 0, dpi: DPI, font_px: 1.2 * fsp * scale, labels: lb });
      }
      setBusyText(L.writing);
      await exportPdf(path, dst, out, COLORS[color].rgb);
      notify(L.saved(baseName(dst)), "ok");
    } catch (e) {
      notify(String(e), "error");
    } finally {
      setBusy(false);
      setBusyFrac(null);
    }
  };

  const goPage = (v: string) => {
    const n = Math.round(Number(v));
    if (Number.isFinite(n) && n >= 1 && n <= numPages) setPage(n);
    else setPageInput(String(page));
  };

  const selNote = data?.notes.find((n) => n.id === selected);
  const selRes = resolved.find((r) => r.note.id === selected);
  const total = data?.notes.length ?? 0;
  const marked = data?.notes.filter((n) => n.acc !== "auto").length ?? 0;
  const select = (id: number) => (e: React.MouseEvent) => {
    if (mode !== "select") return;
    e.stopPropagation();
    if (e.shiftKey || e.ctrlKey || e.metaKey) {
      const cur = selSet.has(id) ? [...selSet].filter((x) => x !== id) : [...selSet, id];
      setSelectedRaw(cur.length === 1 ? cur[0] : cur[cur.length - 1] ?? null);
      setMulti(cur);
      return;
    }
    setSelected(id);
  };
  const svgPoint = (e: React.MouseEvent) => {
    const pt = svgRef.current!.createSVGPoint();
    pt.x = e.clientX; pt.y = e.clientY;
    return pt.matrixTransform(svgRef.current!.getScreenCTM()!.inverse());
  };
  const onBoxDown = (e: React.MouseEvent<SVGSVGElement>) => {
    if (mode !== "select" || !data || e.button !== 0 || !svgRef.current) return;
    if ((e.target as Element).closest("[data-note],.rest-mark")) return;
    const p = svgPoint(e);
    boxDrag.current = false;
    setBox({ x0: p.x, y0: p.y, x1: p.x, y1: p.y });
  };
  const onBoxMove = (e: React.MouseEvent<SVGSVGElement>) => {
    if (!box || !svgRef.current) return;
    const p = svgPoint(e);
    if (Math.abs(p.x - box.x0) + Math.abs(p.y - box.y0) > 12) boxDrag.current = true;
    setBox({ ...box, x1: p.x, y1: p.y });
  };
  const onBoxUp = () => {
    if (!box || !data) { setBox(null); return; }
    if (boxDrag.current) {
      const [xa, xb] = [Math.min(box.x0, box.x1), Math.max(box.x0, box.x1)];
      const [ya, yb] = [Math.min(box.y0, box.y1), Math.max(box.y0, box.y1)];
      const ids = data.notes.filter((n) => n.x >= xa && n.x <= xb && n.y >= ya && n.y <= yb).map((n) => n.id);
      setSelRest(null);
      setSelectedRaw(ids.length ? ids[ids.length - 1] : null);
      setMulti(ids);
      window.setTimeout(() => { boxDrag.current = false; }, 0);
    }
    setBox(null);
  };
  /** Selecciona todas las notas de la página con la misma figura (duración, puntillo y grupo) que la seleccionada. */
  const selectSimilar = () => {
    if (!data || !selNote) return;
    const k = kindOf(selNote);
    const ids = data.notes.filter((n) => kindOf(n) === k && n.dots === selNote.dots && n.tuplet === selNote.tuplet).map((n) => n.id);
    setSelectedRaw(selNote.id);
    setMulti(ids);
    notify(L.similarN(ids.length), "info");
  };
  const toggleSect = (id: string) => setCfg((c) => ({ ...c, open: { ...c.open, [id]: c.open[id] === false } }));
  const sym = (r: { text: string; shown: "b" | "n" | "#" | null }) => r.text + (r.shown ? ACC_SYMBOL[r.shown] : "");

  return (
    <div className={"shell" + (stand ? " stand" : "") + (stand && idle ? " idle" : "")}>
      {/* ---------------------------------------------------------- cabecera */}
      <header className="top">
        <div className="brand">
          <Icon name="music" size={22} />
          <div>
            <div className="brand-name">Note Labeler <span className="ver">v{__APP_VERSION__}</span></div>
            <div className="brand-sub">{path ? baseName(path) : L.tagline}</div>
          </div>
        </div>
        <div className="top-actions">
          <button className="btn donate" onClick={() => setDonate(true)} title={L.donateTip}>
            <Icon name="heart" /> {L.donate}
          </button>
          <button
            className="btn"
            onClick={() => patchCfg({ lang: lang === "es" ? "en" : "es" })}
            title={L.language}
          >
            <Icon name="globe" /> {lang === "es" ? "EN" : "ES"}
          </button>
          <button className="btn" onClick={() => setManual(true)} title={L.manualTip}>
            <Icon name="file" /> {L.manual}
          </button>
          <button className="btn" onClick={() => setHelp(true)} title={L.helpTip}>
            <Icon name="help" /> {L.help}
          </button>
          <button className="btn" onClick={openPdf} disabled={busy} title={L.openTip}>
            <Icon name="folder" /> {L.open}
          </button>
          <button className="btn" onClick={doMidi} disabled={!doc || busy} title={L.midiTip}>
            <Icon name="download" /> MIDI
          </button>
          <button className="btn" onClick={() => doAudio(false)} disabled={!doc || busy} title={L.audioTip}>
            <Icon name="download" /> WAV
          </button>
          <button className="btn" onClick={() => doAudio(true)} disabled={!doc || busy} title={L.audioTip}>
            <Icon name="download" /> MP3
          </button>
          <button className="btn" onClick={doXml} disabled={!doc || busy} title={L.xmlTip}>
            <Icon name="download" /> MusicXML
          </button>
          <button className="btn primary" onClick={doExport} disabled={!doc || busy} title={L.exportTip}>
            <Icon name="download" /> {L.exportPdf}
          </button>
        </div>
      </header>

      <div className="main">
        {/* ---------------------------------------------------- panel de ajustes */}
        <aside className="panel left">
          <Section id="score" title={L.score} open={cfg.open.score !== false} onToggle={toggleSect}>
            <div className="row">
              <button className="btn" onClick={openProject} disabled={busy} title={L.openProjTip}>{L.openProj}</button>
              <button className="btn" onClick={saveProject} disabled={!doc || busy} title={L.saveProjTip}>{L.saveProj}</button>
            </div>
            <button className="btn" onClick={() => setGalician(true)} disabled={busy} title={L.galicianTip}>
              <Icon name="search" /> {L.galician}
            </button>
            <button className="btn" onClick={batchExport} disabled={busy} title={L.batchTip}>{L.batch}</button>
            <label className="field">
              <span>{L.keySig}</span>
              <select value={key} onChange={(e) => patchCfg({ key: e.target.value === "auto" ? "auto" : Number(e.target.value) })}>
                <option value="auto">{L.keyAuto}</option>
                {L.keys.map(([k, t]) => <option key={k} value={k}>{t}</option>)}
              </select>
            </label>
            <div className="field">
              <span>{L.clef}</span>
              <div className="seg">
                <button className={clef === "auto" ? "on" : ""} onClick={() => patchCfg({ clef: "auto" })}>{L.auto}</button>
                <button className={clef === "treble" ? "on" : ""} onClick={() => patchCfg({ clef: "treble" })}>{L.treble}</button>
                <button className={clef === "bass" ? "on" : ""} onClick={() => patchCfg({ clef: "bass" })}>{L.bass}</button>
              </div>
            </div>
            <label className="switch">
              <input type="checkbox" checked={showKey} onChange={(e) => patchCfg({ showKey: e.target.checked })} />
              <span className="track" />
              <span>{L.showKey}</span>
            </label>
          </Section>

          <Section id="text" title={L.text} open={cfg.open.text !== false} onToggle={toggleSect}>
            <div className="field">
              <span>{L.notation}</span>
              <div className="seg">
                <button className={notation === "latin" ? "on" : ""} onClick={() => patchCfg({ notation: "latin" })}>Do Re Mi</button>
                <button className={notation === "anglo" ? "on" : ""} onClick={() => patchCfg({ notation: "anglo" })}>C D E</button>
              </div>
            </div>
            <label className="field">
              <span>{L.size} <b>{Math.round(scale * 100)} %</b></span>
              <input type="range" min={0.7} max={1.6} step={0.05} value={scale} onChange={(e) => patchCfg({ scale: Number(e.target.value) })} />
            </label>
            <div className="field">
              <span>{L.color}</span>
              <div className="swatches">
                {(Object.keys(COLORS) as ColorKey[]).map((c) => (
                  <button
                    key={c}
                    className={"swatch" + (color === c ? " on" : "")}
                    style={{ background: COLORS[c].css }}
                    title={COLOR_NAMES[lang][c]}
                    onClick={() => patchCfg({ color: c })}
                  />
                ))}
              </div>
            </div>
          </Section>

          {nVoices > 0 && (
            <Section id="mix" title={L.mixer} open={cfg.open.mix !== false} onToggle={toggleSect}>
              {Array.from({ length: nVoices }, (_, v) => (
                <div className="mixcard" key={v}>
                  <div className="mixrow">
                  <span className="mixname">{L.voiceN(v + 1)}</span>
                  {nVoices > 1 && <button className={"chip" + (solo === v ? " on" : "")} onClick={() => patchCfg({ solo: solo === v ? -1 : v })} title={L.soloTip}>S</button>}
                  <select value={vinst[v] ?? ""} onChange={(e) => patchCfg({ vinst: vinst.map((x, i) => (i === v ? (e.target.value as Instrument | "") : x)) })} title={L.instTip}>
                    <option value="">{L.sameInst}</option>
                    {instOptions}
                  </select>
                  </div>
                  <input className="vol" type="range" min={0} max={1.5} step={0.1} value={vol[v] ?? 1} onChange={(e) => patchCfg({ vol: vol.map((x, i) => (i === v ? Number(e.target.value) : x)) })} title={L.volume} />
                </div>
              ))}
              {nVoices > 1 && (
                <>
                  <div className="muted small">{L.pdfStyle}</div>
                  {Array.from({ length: nVoices }, (_, v) => (
                    <div className="mixrow" key={"p" + v}>
                      <span className="mixname">{L.voiceN(v + 1)}</span>
                      <select value={vcol[v] ?? ""} onChange={(e) => patchCfg({ vcol: vcol.map((x, i) => (i === v ? e.target.value : x)) })}>
                        <option value="">{L.sameColor}</option>
                        {(Object.keys(COLORS) as ColorKey[]).map((c) => <option key={c} value={c}>{c}</option>)}
                      </select>
                      <select value={vsize[v] ?? 1} onChange={(e) => patchCfg({ vsize: vsize.map((x, i) => (i === v ? Number(e.target.value) : x)) })}>
                        <option value={0.8}>80%</option><option value={1}>100%</option><option value={1.2}>120%</option><option value={1.4}>140%</option>
                      </select>
                    </div>
                  ))}
                </>
              )}
              <label className="chk"><input type="checkbox" checked={repeats} onChange={(e) => patchCfg({ repeats: e.target.checked })} /> {L.useRepeats}</label>
              <label className="chk"><input type="checkbox" checked={metro} onChange={(e) => patchCfg({ metro: e.target.checked })} /> {L.metronome}</label>
              <label className="chk"><input type="checkbox" checked={countIn} onChange={(e) => patchCfg({ countIn: e.target.checked })} /> {L.countIn}</label>
            </Section>
          )}

          <Section id="exp" title={L.exportSect} open={cfg.open.exp !== false} onToggle={toggleSect}>
            <label className="field">
              <span>{L.meter}</span>
              <select value={meter} onChange={(e) => patchCfg({ meter: e.target.value as MeterId | "auto" })}>
                <option value="auto">{L.auto}</option>
                {METERS.map((m) => <option key={m.id} value={m.id}>{m.id}</option>)}
              </select>
              <small className="hint">{L.meterHint}</small>
            </label>
          </Section>

          {doc && (
            <div className="card">
              <div className="card-row"><Icon name="file" size={16} /> <b>{baseName(path ?? "")}</b></div>
              <div className="muted">{numPages} {L.page(numPages)}</div>
              <div className="muted">{L.analyzedOnExport(numPages)}</div>
              {hasFixes && (
                <div className="muted">
                  {L.autosaved} <button className="link" onClick={discardFixes} disabled={busy}>{L.discard}</button>
                </div>
              )}
              {path && isFolkPath(path) && (
                <div className="muted">
                  {L.galCredit} <button className="link" onClick={() => openWeb(FOLKOTECA_URL)}>Folkoteca Galega</button> (CC BY-NC 4.0)
                </div>
              )}
            </div>
          )}
        </aside>

        {/* ---------------------------------------------------------- partitura */}
        <section className="center">
          <div className="view" ref={viewRef} onClick={stand ? (e) => standGo(e.clientX > window.innerWidth / 2 ? 1 : -1) : undefined}>
            {!doc && (
              <div className={"drop" + (dragOver ? " over" : "")}>
                <Icon name="upload" size={40} />
                <div className="big">{L.dropHere}</div>
                <div className="muted">{L.or}</div>
                <button className="btn primary lg" onClick={openPdf} disabled={busy}>
                  <Icon name="folder" /> {L.openPdf}
                </button>
                <button className="btn lg" onClick={() => setGalician(true)} disabled={busy} title={L.galicianTip}>
                  <Icon name="search" /> {L.galician}
                </button>
                {recent.length > 0 && (
                  <div className="recent">
                    <div className="muted">{L.recent}</div>
                    {recent.map((r) => (
                      <button key={r} className="recent-item" onClick={() => void openPath(r)} title={r}>
                        <Icon name="file" size={16} /> {baseName(r)}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}
            {doc && (
              <div className="page" style={{ width: stand ? standW : pageW }}>
                <canvas ref={canvasRef} />
                {!data && busy && (
                  <div className="loading"><Icon name="spinner" size={28} /> {busyText || L.analyzing}</div>
                )}
                {data && (
                  <svg
                    ref={svgRef}
                    viewBox={`0 0 ${data.analysis.width} ${data.analysis.height}`}
                    onClick={onSvgClick}
                    onMouseDown={onBoxDown}
                    onMouseMove={onBoxMove}
                    onMouseUp={onBoxUp}
                    onMouseLeave={() => setBox(null)}
                    style={{ cursor: mode !== "select" ? "crosshair" : "default" }}
                  >
                    {labels.map((l, i) => (
                      <text
                        key={i}
                        x={l.x}
                        y={l.y}
                        textAnchor="middle"
                        fontSize={1.2 * sp * scale}
                        fontWeight={700}
                        fill={l.id === selected ? "#d6336c" : colorCss}
                        className="lbl"
                        style={{ cursor: mode === "add" ? "crosshair" : "pointer" }}
                        onClick={l.id !== undefined ? select(l.id) : undefined}
                      >
                        {l.text}
                        {l.acc ? ACC_SYMBOL[l.acc] : ""}
                      </text>
                    ))}
                    {box && boxDrag.current && <rect className="boxsel" x={Math.min(box.x0, box.x1)} y={Math.min(box.y0, box.y1)} width={Math.abs(box.x1 - box.x0)} height={Math.abs(box.y1 - box.y0)} />}
                    {warns.map((w, i) => (
                      <rect
                        key={"w" + i}
                        id={"warn-" + i}
                        className={"warn-mark" + (i === warnIdx ? " cur" : "")}
                        x={w.x0 + 2}
                        y={w.top - 1.6 * data.analysis.staves[w.staff].sp}
                        width={Math.max(4, w.x1 - w.x0 - 4)}
                        height={w.bottom - w.top + 3.2 * data.analysis.staves[w.staff].sp}
                        rx={6}
                      >
                        <title>{L.warnTip(w.sum / 4, w.expected / 4)}</title>
                      </rect>
                    ))}
                    {data.analysis.rests.map((r, i) => (
                      <rect key={"r" + i} className={"rest-mark" + (i === selRest ? " sel" : "")} style={{ cursor: "pointer", pointerEvents: "all" }} onClick={(e) => { if (mode !== "select") return; e.stopPropagation(); setSelRest(i); setSelected(null); }} x={r.x - 0.6 * sp} y={r.y - 1.4 * sp} width={1.2 * sp} height={2.8 * sp} rx={3}>
                        <title>{L.restNames[r.kind]}</title>
                      </rect>
                    ))}
                    {data.notes.map((n) => (
                      <circle
                        key={n.id}
                        data-note={n.id}
                        className={"hit" + (n.id === selected || selSet.has(n.id) ? " sel" : n.acc !== "auto" ? " marked" : "") + (playIds.includes(n.id) ? " now" : "")}
                        cx={n.x}
                        cy={n.y}
                        r={0.8 * sp}
                        style={{ cursor: mode === "add" ? "crosshair" : "pointer" }}
                        onClick={select(n.id)}
                      />
                    ))}
                  </svg>
                )}
              </div>
            )}
          </div>

          {/* barra de herramientas flotante */}
          {doc && (
            <div className="float tools">
              <button className={"ic" + (mode === "select" ? " on" : "")} onClick={() => setMode("select")} title={L.select}>
                <Icon name="cursor" />
              </button>
              <button className={"ic" + (mode === "rest" ? " on" : "")} onClick={() => setMode("rest")} disabled={!data} title={L.addRest}><span style={{ fontWeight: 700, fontSize: 13 }}>R</span></button>
              <button className={"ic" + (mode === "add" ? " on" : "")} onClick={() => setMode("add")} disabled={!data} title={L.add}>
                <Icon name="plus" />
              </button>
              <span className="vsep" />
              <button className="ic" onClick={undo} disabled={undoCount === 0} title={L.undo}><Icon name="undo" />{undoCount > 0 && <span className="badge">{undoCount}</span>}</button>
              <button className="ic" onClick={redo} disabled={redoCount === 0} title={L.redo}><Icon name="redo" />{redoCount > 0 && <span className="badge">{redoCount}</span>}</button>
              <span className="vsep" />
              <button className="ic" onClick={() => setPageW((w) => Math.max(400, w / 1.2))} title={L.zoomOut}><Icon name="zoomOut" /></button>
              <span className="zoom">{Math.round((pageW / BASE_WIDTH) * 100)} %</span>
              <button className="ic" onClick={() => setPageW((w) => Math.min(2800, w * 1.2))} title={L.zoomIn}><Icon name="zoomIn" /></button>
              <button className="ic" onClick={fitWidth} title={L.fit}><Icon name="fit" /></button>
              <span className="vsep" />
              <button className="ic" onClick={rotatePage} disabled={busy} title={L.rotateTip}><Icon name="rotate" /></button>
              <button className="ic" onClick={() => toggleStand(true)} disabled={!data} title={L.standTip}><Icon name="stand" /></button>
            </div>
          )}

          {/* mandos del atril */}
          {stand && (
            <div className="float standbar">
              <button className="ic" onClick={() => standGo(-1)} disabled={page <= 1} title={L.prevPage}><Icon name="left" /></button>
              <button className={"play-btn" + (playing ? " on" : "")} onClick={togglePlay} disabled={!data || !slots.length || instLoading} title={playing ? L.stopTip : L.playTip}>
                <Icon name={playing ? "stop" : "play"} size={20} />
              </button>
              <button className="ic" onClick={() => standGo(1)} disabled={page >= numPages && standFit === "page"} title={L.nextPage}><Icon name="right" /></button>
              <span className="standpos">{page} / {numPages}</span>
              <span className="vsep" />
              <button className="ic" onClick={() => patchCfg({ tempo: Math.max(40, tempo - 5) })} disabled={tempo <= 40} title={L.slower}><Icon name="minus" /></button>
              <span className="standpos" title={L.tempo}>{tempo} {L.bpm}</span>
              <button className="ic" onClick={() => patchCfg({ tempo: Math.min(240, tempo + 5) })} disabled={tempo >= 240} title={L.faster}><Icon name="plus" /></button>
              <span className="vsep" />
              <button className="btn" onClick={() => setStandFit((f) => (f === "page" ? "width" : "page"))}>{standFit === "page" ? L.fitWidthBtn : L.fitPageBtn}</button>
              <button className="btn" onClick={() => toggleStand(false)} title={L.standExitTip}><Icon name="x" /> {L.standExit}</button>
            </div>
          )}

          {/* navegación de páginas */}
          {doc && numPages > 1 && (
            <div className="float pager">
              <button className="ic" onClick={() => setPage((p) => Math.max(1, p - 1))} disabled={page <= 1} title={L.prevPage}>
                <Icon name="left" />
              </button>
              <span>{L.pageWord}</span>
              <input
                value={pageInput}
                onChange={(e) => setPageInput(e.target.value)}
                onBlur={(e) => goPage(e.target.value)}
                onKeyDown={(e) => { if (e.key === "Enter") goPage((e.target as HTMLInputElement).value); }}
                inputMode="numeric"
              />
              <span>{L.of} {numPages}</span>
              <button className="ic" onClick={() => setPage((p) => Math.min(numPages, p + 1))} disabled={page >= numPages} title={L.nextPage}>
                <Icon name="right" />
              </button>
            </div>
          )}

          {newVer && (
            <div className="toast ok update">
              <Icon name="globe" />
              <span>{L.newVersion} v{newVer}</span>
              <button className="btn" onClick={() => openUrl(RELEASES_URL).catch(() => window.open(RELEASES_URL, "_blank"))}>{L.download}</button>
              <button className="ic small" onClick={() => setNewVer(null)} title={L.close}><Icon name="x" size={14} /></button>
            </div>
          )}
          {/* avisos */}
          {busy && doc && data && (
            <div className="toast info">
              <Icon name="spinner" /> <span>{busyText}</span>
              {busyFrac !== null && <span className="bar"><i style={{ width: `${Math.round(busyFrac * 100)}%` }} /></span>}
            </div>
          )}
          {toast && !busy && (
            <div className={"toast " + toast.kind}>
              <Icon name={toast.kind === "ok" ? "check" : toast.kind === "error" ? "alert" : "help"} />
              <span>{toast.text}</span>
              <button className="ic small" onClick={() => setToast(null)} title={L.close}><Icon name="x" size={14} /></button>
            </div>
          )}
        </section>

        {/* -------------------------------------------------------- panel de nota */}
        <aside className="panel right">
          {multi.length > 1 ? (
            <>
              <h3>{L.multiSel(multi.length)}</h3>
              <div className="field">
                <span>{L.accidental}</span>
                <div className="seg">
                  <button onClick={() => setAcc("auto")}>A</button>
                  <button onClick={() => setAcc("b")}>♭</button>
                  <button onClick={() => setAcc("n")}>♮</button>
                  <button onClick={() => setAcc("#")}>♯</button>
                </div>
              </div>
              <div className="field">
                <span>{L.pitch}</span>
                <div className="seg">
                  <button onClick={() => shiftPitch(1)}>▲</button>
                  <button onClick={() => shiftPitch(-1)}>▼</button>
                </div>
              </div>
              <div className="field">
                <span>{L.duration}</span>
                <div className="seg five">
                  {DUR_KINDS.map((k) => (
                    <button key={k} onClick={() => setKind(k)} title={L.durNames[k]}>{DUR_SYM[k]}</button>
                  ))}
                </div>
                <div className="row">
                  <button className="btn" onClick={toggleDot}>{L.dot} ·</button>
                  <button className="btn" onClick={toggleTied}>{L.tie}</button>
                  <button className="btn" onClick={toggleTuplet}>{L.tuplet}</button>
                </div>
              </div>
              <button className="btn danger" onClick={deleteSelected}><Icon name="trash" /> {L.delete}</button>
            </>
          ) : selNote && selRes ? (
            <>
              <h3>{L.selectedNote}</h3>
              <div className="bignote" style={{ color: colorCss }}>{sym(selRes)}</div>
              <div className="muted center-t">{L.staff} {selNote.staff + 1}{selNote.acc !== "auto" ? ` · ${L.marked}` : ""}</div>

              <div className="field">
                <span>{L.accidental}</span>
                <div className="seg four">
                  <button className={selNote.acc === "auto" ? "on" : ""} onClick={() => setAcc("auto")} title={L.accAutoTip}>{L.auto}</button>
                  <button className={selNote.acc === "b" ? "on" : ""} onClick={() => setAcc("b")} title={L.flat}>♭</button>
                  <button className={selNote.acc === "n" ? "on" : ""} onClick={() => setAcc("n")} title={L.natural}>♮</button>
                  <button className={selNote.acc === "#" ? "on" : ""} onClick={() => setAcc("#")} title={L.sharp}>♯</button>
                </div>
              </div>

              <div className="field">
                <span>{L.pitch}</span>
                <div className="seg">
                  <button onClick={() => shiftPitch(1)} title={L.pitchUp}>▲</button>
                  <button onClick={() => shiftPitch(-1)} title={L.pitchDown}>▼</button>
                </div>
              </div>

              <div className="field">
                <span>{L.duration}</span>
                <div className="seg five">
                  {DUR_KINDS.map((k) => (
                    <button key={k} className={kindOf(selNote) === k ? "on" : ""} onClick={() => setKind(k)} title={L.durNames[k]}>{DUR_SYM[k]}</button>
                  ))}
                </div>
                <div className="row">
                  <button className={"btn" + (selNote.dots ? " primary" : "")} onClick={toggleDot} title={L.dotTip}>{L.dot} {"·".repeat(selNote.dots || 1)}</button>
                  <button className={"btn" + (selNote.tied ? " primary" : "")} onClick={toggleTied} title={L.tieTip}>{L.tie}</button>
                  <button className={"btn" + (selNote.tuplet ? " primary" : "")} onClick={toggleTuplet} title={L.tupletTip}>{selNote.tuplet ? L.tupletN(selNote.tuplet) : L.tuplet}</button>
                </div>
              </div>

              <div className="row">
                <button className="btn" onClick={() => moveSelection(-1)}><Icon name="left" /> {L.prev}</button>
                <button className="btn" onClick={() => moveSelection(1)}>{L.next} <Icon name="right" /></button>
              </div>
              <button className="btn" onClick={selectSimilar} title={L.similarTip}>{L.similar}</button>
              <button className="btn danger" onClick={deleteSelected}><Icon name="trash" /> {L.delete}</button>
            </>
          ) : selRest !== null && data?.analysis.rests[selRest] ? (
            <>
              <h3>{L.rest}</h3>
              <div className="field">
                <span>{L.duration}</span>
                <div className="seg five">
                  {(["whole", "half", "quarter", "eighth", "sixteenth", "thirtysecond", "sixtyfourth"] as const).map((k) => (
                    <button key={k} className={data.analysis.rests[selRest].kind === k ? "on" : ""} onClick={() => patchRest({ kind: k })} title={L.restNames[k]}>{({ whole: "1", half: "1/2", quarter: "1/4", eighth: "1/8", sixteenth: "1/16", thirtysecond: "1/32", sixtyfourth: "1/64" } as Record<string, string>)[k]}</button>
                  ))}
                </div>
                <div className="row">
                  <button className={"btn" + (data.analysis.rests[selRest].dots ? " primary" : "")} onClick={() => patchRest({ dots: (data.analysis.rests[selRest].dots + 1) % 3 })}>{L.dot} {"·".repeat(data.analysis.rests[selRest].dots || 1)}</button>
                  <button className={"btn" + (data.analysis.rests[selRest].tuplet ? " primary" : "")} onClick={() => patchRest({ tuplet: nextTup(data.analysis.rests[selRest].tuplet) })}>{data.analysis.rests[selRest].tuplet ? L.tupletN(data.analysis.rests[selRest].tuplet) : L.tuplet}</button>
                </div>
              </div>
              <button className="btn danger" onClick={deleteRest}><Icon name="trash" /> {L.delete}</button>
            </>
          ) : (
            <>
              <h3>{L.fixNotes}</h3>
              <p className="muted">
                {data
                  ? L.clickHint
                  : L.openToStart}
              </p>
            </>
          )}

          {data && (
            <>
              <h3>{L.review(page)}</h3>
              <div className="stats">
                <div><b>{total}</b><span>{L.notes}</span></div>
                <div><b>{marked}</b><span>{L.withAcc}</span></div>
              </div>
              <div className="row">
                <button className="btn" onClick={() => moveSelection(-1, true)} disabled={marked === 0} title={L.prevAcc}>
                  <Icon name="left" /> {L.prev}
                </button>
                <button className="btn" onClick={() => moveSelection(1, true)} disabled={marked === 0} title={L.nextAcc}>
                  {L.next} <Icon name="right" />
                </button>
              </div>
              <p className="muted small">{L.reviewHint}</p>

              <h3>{L.warnTitle}</h3>
              {warns.length === 0 ? (
                <p className="muted small ok-text"><Icon name="check" size={14} /> {L.warnNone}</p>
              ) : (
                <>
                  <div className="stats one"><div><b>{warns.length}</b><span>{L.warnCount(warns.length)}</span></div></div>
                  <div className="row">
                    <button className="btn" onClick={() => goWarn(-1)} title={L.prevWarn + " ( , )"}><Icon name="left" /> {L.prev}</button>
                    <button className="btn" onClick={() => goWarn(1)} title={L.nextWarn + " ( . )"}>{L.next} <Icon name="right" /></button>
                  </div>
                  <p className="muted small">{L.warnHint}</p>
                  {warnIdx >= 0 && (
                    <>
                      <h3>{L.fixBar}</h3>
                      {fixes.length === 0 ? <p className="muted small">{L.fixNone}</p> : (
                        <div className="fixes">
                          {fixes.map((f, i) => (
                            <button key={i} className="btn" onClick={() => applyFix(f)} onMouseEnter={() => { setSelectedRaw(f.ids[0]); setMulti(f.ids); }}>{f.label}</button>
                          ))}
                        </div>
                      )}
                    </>
                  )}
                </>
              )}
            </>
          )}
        </aside>
      </div>

      {/* ------------------------------------------------------ reproductor */}
      {doc && (
        <footer className="playerbar">
          <button className={"play-btn" + (playing ? " on" : "")} onClick={togglePlay} disabled={!data || !slots.length || instLoading} title={playing ? L.stopTip : L.playTip}>
            <Icon name={playing ? "stop" : "play"} size={20} />
          </button>
          <button className={"ic" + (loop ? " on" : "")} onClick={() => setLoop((v) => !v)} title={L.loopTip} disabled={!data}>
            <Icon name="loop" />
          </button>
          <div className="progress">
            <span className="time">{fmtTime(Math.min(pos, totalT) * 15 / Math.max(1, tempo))}</span>
            <input
              type="range"
              min={0}
              max={Math.max(1, totalT)}
              step={0.25}
              value={Math.min(pos, Math.max(1, totalT))}
              disabled={!slots.length}
              onChange={(e) => seek(Number(e.target.value))}
              style={{ ["--p" as string]: `${(Math.min(pos, totalT) / Math.max(1, totalT)) * 100}%` }}
              aria-label={L.progress}
            />
            <span className="time">{fmtTime(totalT * 15 / Math.max(1, tempo))}</span>
          </div>
          {nVoices > 1 && (
            <div className="voices-bar" title={L.voicesHint}>
              {Array.from({ length: nVoices }, (_, v) => (
                <button
                  key={v}
                  className={"chip" + (voices[v] ?? true ? " on" : "")}
                  onClick={() => {
                    const nv = voices.map((x, i) => (i === v ? !x : x));
                    if (!nv.slice(0, nVoices).some(Boolean)) return;
                    patchCfg({ voices: nv });
                  }}
                >
                  {L.voiceN(v + 1)}
                </button>
              ))}
            </div>
          )}
          <label className="tempo-box" title={L.tempo}>
            <span><b>{tempo}</b> {L.bpm}</span>
            <input type="range" min={40} max={240} step={5} value={tempo} onChange={(e) => patchCfg({ tempo: Number(e.target.value) })} />
          </label>
          <select className="inst" value={instrument} onChange={(e) => patchCfg({ instrument: e.target.value as Instrument })} title={L.instTip}>
            {instOptions}
          </select>
          {instLoading && <Icon name="spinner" size={16} />}
        </footer>
      )}

      {/* -------------------------------------------------------------- donar */}
      {donate && (
        <div className="modal-bg" onClick={() => setDonate(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-head">
              <h2>{L.supportTitle}</h2>
              <button className="ic" onClick={() => setDonate(false)} title={L.close}><Icon name="x" /></button>
            </div>
            <p className="donate-text">{L.supportText}</p>
            <button
              className="btn primary lg donate-go"
              disabled={!DONATE_CONFIGURED}
              onClick={() => openUrl(DONATE_URL).catch(() => window.open(DONATE_URL, "_blank"))}
            >
              <Icon name="heart" /> {L.donatePaypal}
            </button>
            {DONATE_QR && (
              <div className="donate-qr">
                <img src={DONATE_QR} alt={L.qrAlt} />
                <span>{L.qrText}</span>
              </div>
            )}
            {!DONATE_CONFIGURED && <p className="donate-note">Enlace sin configurar: edita <code>src/donate.ts</code>.</p>}
          </div>
        </div>
      )}

      {/* ------------------------------------------------------ música gallega */}
      {galician && (
        <Folkoteca
          L={L}
          onClose={() => setGalician(false)}
          onOpen={async (p) => { await openPath(p); setGalician(false); }}
        />
      )}

      {/* --------------------------------------------------------------- manual */}
      {manual && (
        <div className="modal-bg" onClick={() => setManual(false)}>
          <div className="modal wide" onClick={(e) => e.stopPropagation()}>
            <div className="modal-head">
              <h2>{L.manual}</h2>
              <button className="ic" onClick={() => setManual(false)} title={L.close}><Icon name="x" /></button>
            </div>
            <iframe className="manual-frame" title={L.manual} src={`${lang === "en" ? "manual.en.html" : "manual.html"}?v=${__APP_VERSION__}`} />
          </div>
        </div>
      )}

      {/* ---------------------------------------------------------------- ayuda */}
      {help && (
        <div className="modal-bg" onClick={() => setHelp(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-head">
              <h2>{L.shortcuts}</h2>
              <button className="ic" onClick={() => setHelp(false)} title={L.close}><Icon name="x" /></button>
            </div>
            <table>
              <tbody>
                {L.sc.map(([k, d]) => (
                  <tr key={k}><td>{k.split(" ").map((p, i) => <kbd key={i}>{p}</kbd>)}</td><td>{d}</td></tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
