import { useEffect, useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { openFolkScore, savedFolkScores } from "./api";
import { Icon } from "./icons";
import type { STR } from "./i18n";

export const FOLKOTECA_URL = "https://folkotecagalega.gal";
const LICENSE_URL = `${FOLKOTECA_URL}/licenza`;
/** Filas que se añaden cada vez que se pulsa «Mostrar más». */
const STEP = 100;

/** Ficha de una partitura; las genera tools/folkoteca_catalogo.py. */
interface Score {
  id: string;
  title: string;
  type: string;
  file: string;
  kb: number;
  author?: string;
  arranger?: string;
  /** gaitero o grupo del que se recogió */
  source?: string;
  place?: string;
  book?: string;
  alt?: string;
  offline?: 1;
}

export const openWeb = (url: string) => void openUrl(url).catch(() => window.open(url, "_blank"));

/** Las partituras se guardan siempre en esta carpeta (ver folkoteca_dir en lib.rs). */
export const isFolkPath = (path: string) => /[\\/]Note Labeler[\\/]Folkoteca Galega[\\/]/.test(path);

/** Minúsculas y sin tildes: «muineira» encuentra «Muiñeira». */
const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

interface Props {
  L: (typeof STR)["es"];
  onClose: () => void;
  /** abre en la app el PDF ya guardado en el equipo */
  onOpen: (path: string) => Promise<void>;
}

export default function Folkoteca({ L, onClose, onOpen }: Props) {
  const [scores, setScores] = useState<Score[]>([]);
  const [saved, setSaved] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [type, setType] = useState("");
  const [offline, setOffline] = useState(false);
  const [limit, setLimit] = useState(STEP);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [noPreview, setNoPreview] = useState(false);
  const [opening, setOpening] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void import("./folkoteca.json").then((m) => setScores(m.default as Score[]));
    void savedFolkScores().then((l) => setSaved(new Set(l))).catch(() => { /* fuera de Tauri */ });
  }, []);

  const index = useMemo(
    () => scores.map((s) => plain([s.title, s.type, s.author, s.arranger, s.source, s.place, s.book, s.alt].filter(Boolean).join(" "))),
    [scores]
  );
  const types = useMemo(() => [...new Set(scores.map((s) => s.type))].sort((a, b) => a.localeCompare(b, "gl")), [scores]);
  const isSaved = (s: Score) => saved.has(`${s.type}/${s.file}`);
  const found = useMemo(() => {
    const words = plain(query).split(/\s+/).filter(Boolean);
    const phrase = words.join(" ");
    const hits = scores.filter(
      (s, i) =>
        (!type || s.type === type) &&
        (!offline || s.offline || saved.has(`${s.type}/${s.file}`)) &&
        words.every((w) => index[i].includes(w))
    );
    // primero las que llevan lo escrito en el título; el catálogo ya viene en orden alfabético
    const inTitle = new Set(phrase ? hits.filter((s) => plain(s.title).includes(phrase)) : hits);
    return [...inTitle, ...hits.filter((s) => !inTitle.has(s))];
  }, [scores, index, saved, query, type, offline]);

  const search = (fn: () => void) => { fn(); setLimit(STEP); setExpanded(null); setError(null); };

  const open = async (s: Score) => {
    if (opening) return;
    setOpening(s.id);
    setError(null);
    try {
      const path = await openFolkScore(s.id, s.type, s.file);
      await onOpen(path);
    } catch (e) {
      setError(String(e) === "download" ? L.galNoNet(s.title) : L.openFail(s.title, String(e)));
      setOpening(null);
    }
  };

  const detail = (s: Score) =>
    [s.author, s.arranger && `${L.galArranger} ${s.arranger}`, s.source && `${L.galSource} ${s.source}`, s.place, s.book]
      .filter(Boolean)
      .join(" · ");

  return (
    <div className="modal-bg" onClick={onClose}>
      <div
        className="modal wide gal"
        role="dialog"
        aria-label={L.galician}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          // que los atajos de la partitura no actúen mientras se busca
          e.stopPropagation();
          if (e.key === "Escape") onClose();
        }}
      >
        <div className="modal-head">
          <h2>{L.galician}</h2>
          <button className="ic" onClick={onClose} title={L.close}><Icon name="x" /></button>
        </div>

        <div className="gal-filters">
          <label className="gal-search">
            <Icon name="search" />
            <input
              autoFocus
              type="search"
              value={query}
              placeholder={L.galSearch}
              aria-label={L.galSearch}
              onChange={(e) => search(() => setQuery(e.target.value))}
            />
          </label>
          <select value={type} onChange={(e) => search(() => setType(e.target.value))} aria-label={L.galAll}>
            <option value="">{L.galAll}</option>
            {types.map((t) => <option key={t} value={t}>{t}</option>)}
          </select>
          <label className="chk" title={L.galOfflineTip}>
            <input type="checkbox" checked={offline} onChange={(e) => search(() => setOffline(e.target.checked))} /> {L.galOffline}
          </label>
          <span className="muted gal-count" aria-live="polite">{scores.length > 0 && L.galCount(found.length)}</span>
        </div>

        {error && <div className="gal-error" role="alert"><Icon name="alert" /> {error}</div>}

        <div className="gal-list">
          {scores.length > 0 && found.length === 0 && <p className="muted gal-none">{L.galNone}</p>}
          {found.slice(0, limit).map((s) => (
            <div className={"gal-item" + (expanded === s.id ? " open" : "")} key={s.id}>
              <div className="gal-row">
                <button
                  className="gal-info"
                  onClick={() => { setExpanded((x) => (x === s.id ? null : s.id)); setNoPreview(false); }}
                  aria-expanded={expanded === s.id}
                  title={L.galPreview}
                >
                  <Icon name="chevron" size={14} />
                  <span>
                    <b>{s.title}</b>
                    <small>{[s.type, detail(s)].filter(Boolean).join(" · ")}</small>
                  </span>
                </button>
                {(s.offline || isSaved(s)) && (
                  <span className="gal-tag"><Icon name="check" size={13} /> {s.offline ? L.galIncluded : L.galSaved}</span>
                )}
                <button className="btn" onClick={() => void open(s)} disabled={opening !== null} title={L.galOpenTip}>
                  {opening === s.id ? <><Icon name="spinner" size={15} /> {L.galOpening}</> : L.galOpen}
                </button>
              </div>
              {expanded === s.id && (
                <div className="gal-more">
                  {noPreview
                    ? <p className="muted small">{L.galNoPreview}</p>
                    : <img src={`${FOLKOTECA_URL}/pezas/${s.id}/@@images/preview`} alt="" onError={() => setNoPreview(true)} />}
                  <button className="link" onClick={() => openWeb(`${FOLKOTECA_URL}/pezas/${s.id}`)}>{L.galWeb}</button>
                </div>
              )}
            </div>
          ))}
          {found.length > limit && <button className="btn gal-next" onClick={() => setLimit((n) => n + STEP)}>{L.galMore}</button>}
        </div>

        <p className="gal-credit">
          {L.galCredit} <button className="link" onClick={() => openWeb(FOLKOTECA_URL)}>Folkoteca Galega</button>.{" "}
          <button className="link" onClick={() => openWeb(LICENSE_URL)}>{L.galLicense}</button>
        </p>
      </div>
    </div>
  );
}
