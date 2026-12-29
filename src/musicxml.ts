// Exportación a MusicXML (score-partwise 3.1): una parte, un compás por cada compás de la partitura.
import { METERS, durOf, kindOf, restDur, tupRatio, type MeterId } from "./rhythm";
import { clefAt, keyAt, type Clef, type Resolved, type StaffSetup } from "./names";
import type { NoteState, Rest, Staff } from "./types";
import { groupSystems } from "./systems";

export interface XmlPage {
  staves: Staff[];
  notes: NoteState[];
  rests: Rest[];
  resolved: Resolved[];
  setup: StaffSetup[];
}

const TYPE: Record<string, string> = { breve: "breve", whole: "whole", half: "half", quarter: "quarter", eighth: "eighth", sixteenth: "16th", thirtysecond: "32nd", sixtyfourth: "64th" };
const STEP = ["C", "D", "E", "F", "G", "A", "B"];
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const dotsXml = (d: number) => (d >= 2 ? "<dot/><dot/>" : d === 1 ? "<dot/>" : "");
const tupXml = (t: number) => { if (!t) return ""; const q = tupRatio(t); return `<time-modification><actual-notes>${q.actual}</actual-notes><normal-notes>${q.normal}</normal-notes></time-modification>`; };
const DIV = 480; // divisiones por negra: enteras hasta la semifusa con puntillo y en tresillos y quintillos (1 semicorchea = 120)

const CLEF_SIGN: Record<Clef, [string, number]> = { treble: ["G", 2], bass: ["F", 4], alto: ["C", 3], tenor: ["C", 4], soprano: ["C", 1], mezzo: ["C", 2], baritone: ["C", 5] };
const clefXml = (c: Clef) => `<clef><sign>${CLEF_SIGN[c][0]}</sign><line>${CLEF_SIGN[c][1]}</line></clef>`;

interface Item {
  x: number;
  dur: number;
  rest?: Rest;
  notes: Array<{ n: NoteState; r: Resolved }>;
}

/** Compases de un pentagrama: cada uno con los elementos de su voz de arriba [0] y, a dos voces, de la de abajo [1]. */
function staffBars(pg: XmlPage, si: number): Item[][][] {
  const st = pg.staves[si];
  const bl = [...st.barlines].sort((a, b) => a - b);
  const sp = st.sp;
  const bars = new Map<number, Item[][]>();
  for (const lane of [0, 1]) {
    const raw: Item[] = [];
    const push = (x: number, dur: number, rest?: Rest, note?: { n: NoteState; r: Resolved }) => {
      const last = raw[raw.length - 1];
      if (last && Math.abs(last.x - x) < 0.5 * sp && !!note && last.notes.length > 0) {
        last.notes.push(note);
        last.dur = Math.min(last.dur, dur);
      } else raw.push({ x, dur, rest, notes: note ? [note] : [] });
    };
    const merged: Array<{ x: number; dur: number; rest?: Rest; note?: { n: NoteState; r: Resolved } }> = [
      ...pg.resolved.filter((r) => r.note.staff === si && (r.note.lane ?? 0) === lane).map((r) => ({ x: r.note.x, dur: durOf(r.note), note: { n: r.note, r } })),
      ...pg.rests.filter((r) => r.staff === si && (r.lane ?? 0) === lane).map((r) => ({ x: r.x, dur: restDur(r), rest: r })),
    ].sort((a, b) => a.x - b.x);
    merged.forEach((q) => push(q.x, q.dur, q.rest, q.note));
    raw.forEach((it) => {
      const b = bl.filter((x) => x < it.x).length;
      if (!bars.has(b)) bars.set(b, [[], []]);
      bars.get(b)![lane].push(it);
    });
  }
  return [...bars.keys()].sort((a, b) => a - b).map((k) => bars.get(k)!);
}

/**
 * `voices`: qué voces se exportan (0 = el pentagrama de arriba de cada sistema). Cada voz es una parte; los sistemas
 * de un solo pentagrama solo aportan a la voz 0 (en las demás partes quedan compases de silencio).
 */
export function buildMusicXml(pages: XmlPage[], title: string, bpm: number, meter: MeterId, voices: boolean[] = [true]): string {
  const m = METERS.find((x) => x.id === meter) ?? METERS[2];
  const maxV = Math.max(1, ...pages.map((pg) => Math.max(1, ...groupSystems(pg.staves).map((g) => g.length))));
  const parts: number[] = [];
  for (let v = 0; v < maxV; v++) if (voices[v] ?? true) parts.push(v);
  if (!parts.length) parts.push(0);
  let out = `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 3.1 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">\n<score-partwise version="3.1">\n`;
  out += `<work><work-title>${esc(title)}</work-title></work>\n<identification><encoding><software>Note Labeler</software></encoding></identification>\n`;
  out += `<part-list>${parts.map((v, k) => `<score-part id="P${k + 1}"><part-name>${maxV > 1 ? `Voz ${v + 1}` : "Melodía"}</part-name></score-part>`).join("")}</part-list>\n`;

  // compases de cada pentagrama, calculados una sola vez
  const cache = new Map<string, Item[][][]>();
  const bars = (pi: number, si: number) => {
    const k = `${pi}|${si}`;
    if (!cache.has(k)) cache.set(k, staffBars(pages[pi], si));
    return cache.get(k)!;
  };
  const barTicks = m.sixteenths * (DIV / 4);

  parts.forEach((v, partIdx) => {
    out += `<part id="P${partIdx + 1}">\n`;
    let mnum = 0;
    let lastKey: number | null = null;
    let lastClef: Clef | null = null;
    const tiePendingL = [new Set<number>(), new Set<number>()]; // por voz: alturas MIDI que llegan ligadas desde la nota anterior
    pages.forEach((pg, pi) => {
      for (const grp of groupSystems(pg.staves)) {
        const nMeas = Math.max(1, ...grp.map((si) => bars(pi, si).length));
        const si = grp[v];
        const own = si === undefined ? [] : bars(pi, si);
        const setup = pg.setup[si ?? grp[0]];
        for (let bi = 0; bi < nMeas; bi++) {
          mnum += 1;
          out += `<measure number="${mnum}">\n`;
          // (la armadura y la clave pueden cambiar dentro de la línea; un compás sin nada escrito sigue con la que hubiera)
          const firstX = (own[bi] ?? []).flat().reduce((x, it) => Math.min(x, it.x), Infinity);
          const barKey = Number.isFinite(firstX) ? keyAt(setup, firstX) : bi === 0 || lastKey === null ? setup.key : lastKey;
          const needKey = lastKey !== barKey;
          const barClef = Number.isFinite(firstX) ? clefAt(setup, firstX) : bi === 0 || lastClef === null ? setup.clef : lastClef;
          const needClef = lastClef !== barClef;
          if (mnum === 1 || needKey || needClef) {
            out += `<attributes>`;
            if (mnum === 1) out += `<divisions>${DIV}</divisions>`;
            if (needKey) out += `<key><fifths>${barKey}</fifths></key>`;
            if (mnum === 1) out += `<time><beats>${m.num}</beats><beat-type>${m.den}</beat-type></time>`;
            if (needClef) out += clefXml(barClef);
            out += `</attributes>\n`;
            lastKey = barKey;
            lastClef = barClef;
          }
          if (mnum === 1 && partIdx === 0) out += `<direction placement="above"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>${bpm}</per-minute></metronome></direction-type><sound tempo="${bpm}"/></direction>\n`;
          const lanes = own[bi];
          if (!lanes) {
            out += `<note><rest measure="yes"/><duration>${barTicks}</duration></note>\n`;
            out += `</measure>\n`;
            continue;
          }
          const two = lanes[1].length > 0;
          lanes.forEach((items, lane) => {
            if (lane === 1 && !two) return;
            const voiceXml = two ? `<voice>${lane + 1}</voice>` : "";
            const tiePending = tiePendingL[lane];
            if (lane === 1) {
              // vuelve al principio del compás para escribir la 2.ª voz
              const back = lanes[0].reduce((t, it) => t + Math.max(1, Math.round(it.dur * (DIV / 4))), 0);
              if (back > 0) out += `<backup><duration>${back}</duration></backup>\n`;
            }
            for (const it of items) {
              const itClef = clefAt(setup, it.x);
              if (lane === 0 && itClef !== lastClef) {
                out += `<attributes>${clefXml(itClef)}</attributes>\n`;
                lastClef = itClef;
              }
              const ticks = Math.max(1, Math.round(it.dur * (DIV / 4)));
              if (it.rest) {
                out += `<note><rest/><duration>${ticks}</duration>${voiceXml}<type>${TYPE[it.rest.kind]}</type>${dotsXml(it.rest.dots)}${tupXml(it.rest.tuplet)}</note>\n`;
                continue;
              }
              const nextPending = new Set<number>();
              it.notes.forEach(({ n, r }, k) => {
                const kind = kindOf(n);
                const stop = tiePending.has(r.midi);
                if (n.tied) nextPending.add(r.midi);
                out += `<note>${k > 0 ? "<chord/>" : ""}<pitch><step>${STEP[r.letter]}</step>${r.alter ? `<alter>${r.alter}</alter>` : ""}<octave>${r.octave}</octave></pitch><duration>${ticks}</duration>`;
                if (stop) out += `<tie type="stop"/>`;
                if (n.tied) out += `<tie type="start"/>`;
                out += `${voiceXml}<type>${TYPE[kind]}</type>${dotsXml(n.dots)}${tupXml(n.tuplet)}`;
                if (stop || n.tied) out += `<notations>${stop ? `<tied type="stop"/>` : ""}${n.tied ? `<tied type="start"/>` : ""}</notations>`;
                out += `</note>\n`;
              });
              tiePending.clear();
              nextPending.forEach((v2) => tiePending.add(v2));
            }
          });
          out += `</measure>\n`;
        }
      }
    });
    out += `</part>\n`;
  });
  out += `</score-partwise>\n`;
  return out;
}
