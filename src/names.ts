import type { Acc, Label, NoteState, Staff } from "./types";

/** Sol, Fa en 4.ª y Do en 3.ª (viola), 4.ª (tenor), 1.ª, 2.ª y 5.ª (música antigua) */
export type Clef = "treble" | "bass" | "alto" | "tenor" | "soprano" | "mezzo" | "baritone";
export type Notation = "latin" | "anglo";

const LATIN = ["Do", "Re", "Mi", "Fa", "Sol", "La", "Si"];
const ANGLO = ["C", "D", "E", "F", "G", "A", "B"];
// Índices de letra (C=0 … B=6) en el orden de aparición en la armadura
const FLATS_ORDER = [6, 2, 5, 1, 4, 0, 3]; // Si Mi La Re Sol Do Fa
const SHARPS_ORDER = [3, 0, 4, 1, 5, 2, 6]; // Fa Do Sol Re La Mi Si

/** Nota de la línea inferior, contada en grados desde do0: Mi4 en clave de Sol, Sol2 en la de Fa, y Fa3, Re3, Do4, La3 y Si2 en las de Do. */
const CLEF_BASE: Record<Clef, number> = { treble: 4 * 7 + 2, bass: 2 * 7 + 4, alto: 3 * 7 + 3, tenor: 3 * 7 + 1, soprano: 4 * 7, mezzo: 3 * 7 + 5, baritone: 2 * 7 + 6 };

export function keyAccidentals(key: number): Array<"b" | "#" | null> {
  const res: Array<"b" | "#" | null> = [null, null, null, null, null, null, null];
  if (key < 0) for (let i = 0; i < -key; i++) res[FLATS_ORDER[i]] = "b";
  if (key > 0) for (let i = 0; i < key; i++) res[SHARPS_ORDER[i]] = "#";
  return res;
}

export function letterOf(step: number, clef: Clef): number {
  return (((CLEF_BASE[clef] + step) % 7) + 7) % 7;
}

export interface Resolved {
  note: NoteState;
  letter: number;
  /** alteración efectiva ("b", "#", "n") o null si es natural sin signo */
  shown: "b" | "#" | "n" | null;
  text: string;
  /** altura MIDI real (con armadura y alteraciones aplicadas) */
  midi: number;
  /** para MusicXML */
  octave: number;
  alter: number;
}

export interface Options {
  /** "auto" = la detectada en cada pentagrama (si falta, la del anterior) */
  key: number | "auto";
  clef: Clef | "auto";
  notation: Notation;
  showKey: boolean;
}

/** Cambio de armadura dentro de un pentagrama: vale para las notas a la derecha de `x`. */
export interface KeyChange {
  x: number;
  key: number;
}

/** Cambio de clave dentro de un pentagrama: vale para las notas a la derecha de `x`. */
export interface ClefChange {
  x: number;
  clef: Clef;
}

export interface StaffSetup {
  /** armadura al comienzo del pentagrama */
  key: number;
  /** clave al comienzo del pentagrama */
  clef: Clef;
  changes: KeyChange[];
  clefs: ClefChange[];
}

/** Clave y armadura efectivas de cada pentagrama según el ajuste elegido. */
export function effectiveStaffSetup(staves: Staff[], key: number | "auto", clef: Clef | "auto"): StaffSetup[] {
  let lastKey = 0;
  let lastClef: Clef = "treble";
  return staves.map((s) => {
    if (s.key != null) lastKey = s.key;
    if (s.clef != null) lastClef = s.clef;
    const changes = key === "auto" ? (s.keys ?? []).map(([x, k]) => ({ x, key: k })) : [];
    const clefs = clef === "auto" ? (s.clefs ?? []).map(([x, c]) => ({ x, clef: c })) : [];
    const own = { key: key === "auto" ? lastKey : key, clef: clef === "auto" ? lastClef : clef, changes, clefs };
    if (clefs.length) lastClef = clefs[clefs.length - 1].clef;
    if (changes.length) lastKey = changes[changes.length - 1].key; // sigue en la línea de abajo si no trae la suya
    return own;
  });
}

/** Armadura en vigor en el punto `x` de un pentagrama. */
export function keyAt(s: StaffSetup | undefined, x: number): number {
  return (s?.changes ?? []).reduce((k, c) => (c.x < x ? c.key : k), s?.key ?? 0);
}

/** Clave en vigor en el punto `x` de un pentagrama. */
export function clefAt(s: StaffSetup | undefined, x: number): Clef {
  return (s?.clefs ?? []).reduce((k, c) => (c.x < x ? c.clef : k), s?.clef ?? "treble");
}

/**
 * Resuelve el nombre de cada nota. Las alteraciones puestas a mano se arrastran
 * hasta la siguiente barra de compás a las notas de la misma altura, como en una
 * partitura; la armadura se aplica al resto.
 */
export function resolveNames(notes: NoteState[], staves: Staff[], o: Options): Resolved[] {
  const setup = effectiveStaffSetup(staves, o.key, o.clef);
  const sorted = [...notes].sort((a, b) => a.staff - b.staff || a.x - b.x || b.step - a.step);
  const carry = new Map<string, Acc>(); // "staff|compás|nota" -> alteración
  const out: Resolved[] = [];
  const names = o.notation === "latin" ? LATIN : ANGLO;

  for (const n of sorted) {
    const st = staves[n.staff];
    const bar = st ? st.barlines.filter((b) => b < n.x).length : 0;
    const keyAcc = keyAccidentals(keyAt(setup[n.staff], n.x));
    const clefN = clefAt(setup[n.staff], n.x);
    const letter = letterOf(n.step, clefN);
    const dia = CLEF_BASE[clefN] + n.step; // C0 = 0
    const ck = `${n.staff}|${bar}|${dia}`; // (no el paso: tras un cambio de clave es otra nota)
    let eff: Acc = n.acc;
    if (eff === "auto") {
      const c = carry.get(ck);
      if (c) eff = c;
    } else {
      carry.set(ck, eff);
    }
    let shown: Resolved["shown"] = null;
    if (eff === "auto") {
      shown = o.showKey ? keyAcc[letter] : null;
    } else if (eff === "n") {
      shown = keyAcc[letter] ? "n" : null; // un becuadro sobre una nota natural no aporta nada
    } else {
      shown = eff;
    }
    // Si la alteración arrastrada coincide con la de la armadura y no se muestran las de armadura
    if (eff !== "auto" && eff === keyAcc[letter] && !o.showKey) shown = null;
    const alter = eff === "auto" ? (keyAcc[letter] === "#" ? 1 : keyAcc[letter] === "b" ? -1 : 0) : eff === "#" ? 1 : eff === "b" ? -1 : 0;
    const midi = 12 * (Math.floor(dia / 7) + 1) + [0, 2, 4, 5, 7, 9, 11][((dia % 7) + 7) % 7] + alter;
    out.push({ note: n, letter, shown, text: names[letter], midi, octave: Math.floor(dia / 7), alter });
  }
  return out;
}

export const ACC_SYMBOL: Record<string, string> = { b: "♭", n: "♮", "#": "♯" };

/** Lo que hay que sumar a `top` y `bottom` de un pentagrama en la columna x (0 si no está torcido). */
export const tiltAt = (st: Staff, x: number): number => {
  if (!st.bend?.length) return (st.slope ?? 0) * (x - (st.x0 + st.x1) / 2);
  const last = st.bend.length - 1;
  const p = Math.min(Math.max(((x - st.x0) / (st.x1 - st.x0)) * last, 0), last);
  const i = Math.min(Math.floor(p), last - 1);
  return st.bend[i] + (st.bend[i + 1] - st.bend[i]) * (p - i);
};

/** Etiquetas para exportar. Los acordes se apilan hacia abajo (nota aguda primero). */
export function buildLabels(resolved: Resolved[], staves: Staff[]): Label[] {
  const labels: Label[] = [];
  const groups = new Map<string, Resolved[]>();
  for (const r of resolved) {
    const st = staves[r.note.staff];
    const key = `${r.note.staff}|${Math.round(r.note.x / (0.4 * st.sp))}`;
    const g = groups.get(key) ?? [];
    g.push(r);
    groups.set(key, g);
  }
  for (const g of groups.values()) {
    g.sort((a, b) => b.note.step - a.note.step);
    g.forEach((r, i) => {
      const st = staves[r.note.staff];
      labels.push({
        id: r.note.id,
        x: r.note.x,
        y: st.bottom + tiltAt(st, r.note.x) + 3.1 * st.sp + i * 1.35 * st.sp,
        text: r.text,
        acc: r.shown,
      });
    });
  }
  return labels;
}
