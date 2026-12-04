// Sistemas: pentagramas unidos por una barra que cruzan el hueco entre ellos (voces que suenan a la vez).
import type { Staff } from "./types";

export interface SysInfo { sys: number; voice: number; /** barras de compás del sistema (x), sin dobles, del pentagrama de arriba */ bars: number[] }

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
    g.forEach((si, v) => { t[si + base] = { sys: sysBase + k, voice: v, bars }; });
  });
  return t;
}

/** Nº máximo de voces simultáneas en un sistema. */
export function maxVoices(staves: Staff[]): number {
  return Math.max(1, ...groupSystems(staves).map((g) => g.length));
}
