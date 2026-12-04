// Sistemas: pentagramas unidos por una barra que cruzan el hueco entre ellos (voces que suenan a la vez).
import type { Staff } from "./types";

export interface Volta { b0: number; b1: number; n: number }
export interface SysInfo {
  sys: number; voice: number;
  /** barras de compás del sistema (x), sin dobles, del pentagrama de arriba */
  bars: number[];
  /** compases (índice como en buildSlots: nº de barras a su izquierda) donde empieza / acaba una repetición */
  starts?: number[]; ends?: number[];
  voltas?: Volta[];
}

/** Repeticiones y casillas de un sistema, traducidas a índices de compás. */
function repeatInfo(staves: Staff[], g: number[], bars: number[]): { starts: number[]; ends: number[]; voltas: Volta[] } {
  const st0 = staves[g[0]];
  const sp = st0.sp;
  const starts = new Set<number>(), ends = new Set<number>();
  for (const si of g) for (const [x, k] of staves[si].repeats ?? []) {
    if (k === "start") starts.add(bars.filter((b) => b <= x + 1).length);
    else ends.add(bars.filter((b) => b < x - 1).length);
  }
  const barOf = (x: number) => bars.filter((b) => b < x).length;
  const raw = (st0.voltas ?? []).map(([a, b]) => ({ x0: a, x1: b })).sort((p, q) => p.x0 - q.x0);
  const voltas: Volta[] = [];
  raw.forEach((v, i) => {
    const b0 = barOf(v.x0 + 2), b1 = Math.max(b0, barOf(v.x1 - sp));
    const next = raw[i + 1], prev = raw[i - 1];
    let n = 1;
    if (prev && Math.abs(prev.x1 - v.x0) < 2 * sp) n = (voltas[voltas.length - 1]?.n ?? 1) + 1;
    else if (!next || Math.abs(next.x0 - v.x1) >= 2 * sp) n = ends.has(b1) ? 1 : 2; // casilla suelta
    voltas.push({ b0, b1, n });
  });
  return { starts: [...starts].sort((a, b) => a - b), ends: [...ends].sort((a, b) => a - b), voltas };
}

/** Barras de compás sin duplicados (una doble barra o una repetición cuenta una sola vez). */
export function mergedBars(st: Staff): number[] {
  const out: number[] = [];
  [...st.barlines].sort((a, b) => a - b).forEach((x) => { if (!out.length || x - out[out.length - 1] > 1.2 * st.sp) out.push(x); });
  return out;
}

/** Grupos de índices de pentagrama que forman un sistema, en orden. */
export function groupSystems(staves: Staff[]): number[][] {
  const out: number[][] = [];
  let cur: number[] = [];
  staves.forEach((s, i) => {
    cur.push(i);
    if (!s.joined || i === staves.length - 1) { out.push(cur); cur = []; }
  });
  return out;
}

/** Para cada pentagrama (con desplazamiento `base` en la numeración global): su sistema y su voz (0 = el de arriba). */
export function sysTable(staves: Staff[], base = 0, sysBase = 0): Record<number, SysInfo> {
  const t: Record<number, SysInfo> = {};
  groupSystems(staves).forEach((g, k) => {
    const bars = mergedBars(staves[g[0]]);
    const rep = repeatInfo(staves, g, bars);
    g.forEach((si, v) => { t[si + base] = { sys: sysBase + k, voice: v, bars, ...rep }; });
  });
  return t;
}

/** Nº máximo de voces simultáneas en un sistema. */
export function maxVoices(staves: Staff[]): number {
  return Math.max(1, ...groupSystems(staves).map((g) => g.length));
}

/**
 * Zona de compás de cada compás: cambia donde hay una indicación de compás (6/8 a mitad de línea, etc.).
 * Cada voz de los sistemas lleva su propia cuenta. Devuelve un mapa "pentagrama|compás" -> zona.
 */
export function meterZones(staves: Staff[], measures: Array<[number, number]>): Map<string, number> {
  const out = new Map<string, number>();
  const lane = new Map<number, number>();
  const voiceOf = new Map<number, number>();
  groupSystems(staves).forEach((g) => g.forEach((si, v) => voiceOf.set(si, v)));
  const byStaff = new Map<number, number[]>();
  for (const [si, b] of measures) byStaff.set(si, [...(byStaff.get(si) ?? []), b]);
  staves.forEach((st, si) => {
    const v = voiceOf.get(si) ?? 0;
    const bars = mergedBars(st);
    const marks = (st.meters ?? []).map(([a]) => bars.filter((x) => x < a).length).sort((a, b) => a - b);
    const z0 = lane.get(v) ?? 0;
    // una indicación al principio de la línea (antes de la primera nota) sólo abre zona si no es la primera
    let z = z0;
    const bs = (byStaff.get(si) ?? []).sort((a, b) => a - b);
    let mi = 0;
    for (const b of bs) {
      while (mi < marks.length && marks[mi] <= b) { z++; mi++; }
      out.set(`${si}|${b}`, z);
    }
    lane.set(v, z + (marks.length - mi));
  });
  return out;
}
