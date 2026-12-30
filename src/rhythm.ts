// Duraciones a partir de lo detectado (cabeza hueca, plica, barras, puntillos) y exportación a MIDI.
import type { NoteState } from "./types";
import type { Slot } from "./player";

/** Cifras de grupo especial que se reconocen: 3 (tresillo), 5 (quintillo), 6 (seisillo), 7 (septillo), 9 (nonillo) y, en compases de tres (6/8, 9/8...), 2 (dosillo), 4 (cuatrillo), 34 (3 en el tiempo de 4), 46 (4 en el de 6), 53 (5 en el de 3), 56 (5 en el de 6) y 76 (7 en el de 6); 21 es el trémolo entre dos notas, que se reparten lo que vale una. */
export const TUPLETS = [3, 2, 4, 5, 6, 7, 9, 34, 46, 53, 56, 76, 21] as const;
/** Notas reales / notas normales: 3:2, 5:4, 6:4, 7:4, 9:8; dosillo 2:3 y cuatrillo 4:3. */
export function tupRatio(t: number): { actual: number; normal: number } {
  if (t === 2) return { actual: 2, normal: 3 };
  if (t === 4) return { actual: 4, normal: 3 };
  if (t === 3) return { actual: 3, normal: 2 };
  if (t === 5) return { actual: 5, normal: 4 };
  if (t === 6) return { actual: 6, normal: 4 };
  if (t === 7) return { actual: 7, normal: 4 };
  if (t === 9) return { actual: 9, normal: 8 };
  if (t === 34) return { actual: 3, normal: 4 };
  if (t === 46) return { actual: 4, normal: 6 };
  if (t === 53) return { actual: 5, normal: 3 };
  if (t === 56) return { actual: 5, normal: 6 };
  if (t === 76) return { actual: 7, normal: 6 };
  if (t === 21) return { actual: 2, normal: 1 };
  return { actual: 1, normal: 1 };
}
const tupFactor = (t: number) => { const q = tupRatio(t); return q.normal / q.actual; };
const dotFactor = (d: number) => (d >= 2 ? 1.75 : d === 1 ? 1.5 : 1);

/** Duración en semicorcheas: cuadrada 32 (hueca, sin plica y con `beams` 1), redonda 16, blanca 8, negra 4, corchea 2, semicorchea 1, fusa 0,5, semifusa 0,25; el puntillo suma la mitad (el doble, tres cuartos más). */
export function durOf(n: Pick<NoteState, "hollow" | "stem" | "beams" | "dots" | "tuplet">): number {
  let base: number;
  if (n.hollow) base = n.stem ? 8 : n.beams ? 32 : 16;
  else base = [4, 2, 1, 0.5, 0.25][Math.min(Math.max(n.beams, 0), 4)]; // 3 barras: fusa; 4: semifusa
  return base * dotFactor(n.dots) * tupFactor(n.tuplet);
}

const REST_BASE: Record<string, number> = { whole: 16, half: 8, quarter: 4, eighth: 2, sixteenth: 1, thirtysecond: 0.5, sixtyfourth: 0.25 };
export function restDur(r: { kind: string; dots: number; tuplet: number }): number {
  return REST_BASE[r.kind] * dotFactor(r.dots) * tupFactor(r.tuplet);
}

export type DurKind = "breve" | "whole" | "half" | "quarter" | "eighth" | "sixteenth" | "thirtysecond" | "sixtyfourth";
export const DUR_KINDS: DurKind[] = ["breve", "whole", "half", "quarter", "eighth", "sixteenth", "thirtysecond", "sixtyfourth"];

export function kindOf(n: Pick<NoteState, "hollow" | "stem" | "beams">): DurKind {
  if (n.hollow) return n.stem ? "half" : n.beams ? "breve" : "whole";
  return n.beams >= 4 ? "sixtyfourth" : n.beams === 3 ? "thirtysecond" : n.beams === 2 ? "sixteenth" : n.beams === 1 ? "eighth" : "quarter";
}

export function withKind(k: DurKind): Pick<NoteState, "hollow" | "stem" | "beams"> {
  switch (k) {
    case "breve": return { hollow: true, stem: false, beams: 1 };
    case "whole": return { hollow: true, stem: false, beams: 0 };
    case "half": return { hollow: true, stem: true, beams: 0 };
    case "quarter": return { hollow: false, stem: true, beams: 0 };
    case "eighth": return { hollow: false, stem: true, beams: 1 };
    case "sixteenth": return { hollow: false, stem: true, beams: 2 };
    case "thirtysecond": return { hollow: false, stem: true, beams: 3 };
    default: return { hollow: false, stem: true, beams: 4 };
  }
}

/** Compases que se ofrecen: etiqueta, semicorcheas por compás, numerador y denominador. */
export const METERS = [
  { id: "2/4", sixteenths: 8, num: 2, den: 4 },
  { id: "3/4", sixteenths: 12, num: 3, den: 4 },
  { id: "4/4", sixteenths: 16, num: 4, den: 4 },
  { id: "3/8", sixteenths: 6, num: 3, den: 8 },
  { id: "6/8", sixteenths: 12, num: 6, den: 8 },
  { id: "9/8", sixteenths: 18, num: 9, den: 8 },
  { id: "12/8", sixteenths: 24, num: 12, den: 8 },
] as const;
export type MeterId = (typeof METERS)[number]["id"];

/** Compás más probable a partir de la suma de cada compás de la partitura (la más repetida). */
export function guessMeter(barSums: number[]): MeterId {
  const c = new Map<number, number>();
  for (const s of barSums) if (s >= 4) c.set(s, (c.get(s) ?? 0) + 1);
  let best = 0, bn = 0;
  c.forEach((n, s) => { if (n > bn) { bn = n; best = s; } });
  const pick: Record<number, MeterId> = { 6: "3/8", 8: "2/4", 12: "6/8", 16: "4/4", 18: "9/8", 24: "12/8" };
  return pick[best] ?? "4/4";
}

export const MIDI_PROGRAM: Record<string, number> = { acoustic_grand_piano: 0, alto_sax: 65, clarinet: 71, bagpipe: 109,
  bagpipe_highland: 109, gaita_gallega: 109, flute: 73, whistle: 78, recorder: 74, oboe: 68, trumpet: 56, trombone: 57,
  violin: 40, cello: 42, acoustic_guitar_nylon: 24, accordion: 21, choir_aahs: 52, voice_oohs: 53,
  shanai: 111, piccolo: 72, ocarina: 79, pan_flute: 75, english_horn: 69, bassoon: 70, soprano_sax: 64, tenor_sax: 66, baritone_sax: 67,
  french_horn: 60, tuba: 58, fiddle: 110, viola: 41, contrabass: 43, string_ensemble_1: 48, acoustic_guitar_steel: 25, banjo: 105,
  orchestral_harp: 46, tango_accordion: 23, harmonica: 22, church_organ: 19, harpsichord: 6, marimba: 12, vibraphone: 11, glockenspiel: 9 };

function vlq(v: number): number[] {
  const out = [v & 0x7f];
  while ((v >>= 7) > 0) out.unshift((v & 0x7f) | 0x80);
  return out;
}

/** Archivo MIDI (formato 0, una pista) con las notas en su instante (las voces de un sistema suenan a la vez). bpm = negras por minuto. */
export function buildMidi(slots: Slot[], bpm: number, program: number, meter: MeterId): Uint8Array {
  const PPQ = 480;
  const tick = PPQ / 4; // por semicorchea
  const m = METERS.find((x) => x.id === meter) ?? METERS[2];
  const us = Math.round(60_000_000 / bpm);
  const evs: Array<{ t: number; on: boolean; n: number }> = [];
  let t = 0;
  for (const s of slots) {
    const t0 = Math.round(s.t * tick);
    for (const nt of s.notes) {
      const len = Math.round(nt.len * tick);
      const gap = Math.min(12, Math.floor(len / 8));
      const midi = Math.min(127, Math.max(0, nt.midi));
      evs.push({ t: t0, on: true, n: midi }, { t: t0 + len - gap, on: false, n: midi });
    }
    t = Math.max(t, Math.round((s.t + s.dur) * tick));
  }
  evs.sort((a, b) => a.t - b.t || (a.on ? 1 : 0) - (b.on ? 1 : 0)); // al mismo instante suenan antes los «off»
  const ev: number[] = [];
  ev.push(0, 0xff, 0x51, 3, (us >> 16) & 255, (us >> 8) & 255, us & 255);
  ev.push(0, 0xff, 0x58, 4, m.num, Math.log2(m.den), 24, 8);
  ev.push(0, 0xc0, program & 127);
  let last = 0;
  for (const e of evs) {
    ev.push(...vlq(e.t - last), e.on ? 0x90 : 0x80, e.n, e.on ? 80 : 0);
    last = e.t;
  }
  ev.push(...vlq(Math.max(0, t - last)), 0xff, 0x2f, 0);
  const head = [0x4d, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, PPQ >> 8, PPQ & 255];
  const L = ev.length;
  const trk = [0x4d, 0x54, 0x72, 0x6b, (L >>> 24) & 255, (L >>> 16) & 255, (L >>> 8) & 255, L & 255];
  return new Uint8Array([...head, ...trk, ...ev]);
}

/** Suma de duraciones de cada compás de cada pentagrama, para adivinar el compás. */
export function barSums(slots: Slot[], barlines: Record<number, number[]>): number[] {
  const sums = new Map<string, number>();
  for (const s of slots) {
    const b = (barlines[s.staff] ?? []).filter((x) => x < s.x).length;
    const k = `${s.staff}|${b}|${s.lane ?? 0}`;
    sums.set(k, (sums.get(k) ?? 0) + s.dur);
  }
  return [...sums.values()];
}
