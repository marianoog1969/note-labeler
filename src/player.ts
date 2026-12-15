// Reproducción de las notas detectadas: una nota tras otra a un tempo fijo; los acordes suenan a la vez.
import { Bank, DEFAULT_INSTRUMENT, DRONES, Instrument, getBank, loadInstrument, pickSample } from "./sampler";

export function voice(ctx: AudioContext, bank: Bank, midi: number, t: number, dur: number, vol = 1, out?: AudioNode) {
  const s = pickSample(bank, midi);
  if (!s) return;
  const g = ctx.createGain();
  g.connect(out ?? ctx.destination);
  const end = t + dur;
  const src = ctx.createBufferSource();
  src.buffer = s.buf;
  src.playbackRate.value = s.rate;
  g.gain.setValueAtTime(0.0001, t);
  g.gain.linearRampToValueAtTime(0.9 * vol, t + 0.004);
  g.gain.setValueAtTime(0.9 * vol, Math.max(t + 0.01, end - 0.01));
  g.gain.linearRampToValueAtTime(0.0001, end + 0.14);
  src.connect(g);
  src.start(t);
  src.stop(end + 0.16);
}

/** Bordón de gaita: la muestra en bucle durante `dur` segundos, por debajo de la melodía. */
export function drone(ctx: AudioContext, bank: Bank, midi: number, t: number, dur: number, vol = 1) {
  const s = pickSample(bank, midi);
  if (!s || dur <= 0) return;
  const g = ctx.createGain();
  g.connect(ctx.destination);
  const src = ctx.createBufferSource();
  src.buffer = s.buf;
  src.playbackRate.value = s.rate;
  // bucle por la parte estable de la muestra (sin ataque ni final)
  const len = s.buf.duration;
  src.loop = true;
  src.loopStart = Math.min(0.4, len * 0.2);
  src.loopEnd = Math.max(src.loopStart + 0.2, len * 0.8);
  const end = t + dur;
  const lvl = 0.28 * vol;
  g.gain.setValueAtTime(0.0001, t);
  g.gain.linearRampToValueAtTime(lvl, t + 0.15);
  g.gain.setValueAtTime(lvl, Math.max(t + 0.2, end - 0.05));
  g.gain.linearRampToValueAtTime(0.0001, end + 0.3);
  src.connect(g);
  src.start(t);
  src.stop(end + 0.35);
}

export interface PlayNote { id: number; midi: number; staff: number; x: number; dur: number; tied: boolean; lane?: number }
export interface PlayRest { staff: number; x: number; dur: number; lane?: number }
/** dur y t en semicorcheas (1 negra = 4); `notes[].len` es lo que suena (más si está ligada); t = instante de inicio */
export interface Slot { ids: number[]; notes: { midi: number; len: number }[]; dur: number; staff: number; x: number; t: number; voice?: number; lane?: number }

export interface VoiceOpts {
  /** sistema y voz de cada pentagrama (si falta: cada pentagrama es su propio sistema) */
  sysOf?: (staff: number) => { sys: number; voice: number; bars: number[]; starts?: number[]; ends?: number[]; voltas?: { b0: number; b1: number; n: number }[] } | undefined;
  /** respetar repeticiones y casillas (por defecto sí) */
  repeats?: boolean;
  /** voces que suenan (por defecto todas) */
  enabled?: (voice: number) => boolean;
  /** instante inicial (para encadenar páginas) */
  startAt?: number;
}

interface Seg { t0: number; len: number; slots: Slot[]; start: boolean; end: boolean; volta: number }

/**
 * Orden de lectura con repeticiones: |: ... :| se toca dos veces; las casillas 1 y 2 se tocan solo en su pasada;
 * un :| sin |: previo vuelve al principio. Devuelve los instantes (copias con el tiempo nuevo) ordenados.
 */
export function expandRepeats(segs: Seg[], startAt: number): Slot[] {
  const out: Slot[] = [];
  let cursor = startAt;
  let repStart = 0;
  let pass = 1;
  const done = new Set<number>();
  let jumped = -1;
  let guard = 0;
  for (let i = 0; i < segs.length && guard++ < 5000; i++) {
    const sg = segs[i];
    if (sg.start && jumped !== i) { repStart = i; pass = 1; }
    jumped = -1;
    if (sg.volta && sg.volta !== pass && !(sg.volta > 2 && pass >= 2)) continue;
    for (const s of sg.slots) out.push({ ...s, t: cursor + (s.t - sg.t0) });
    cursor += sg.len;
    if (sg.end && !done.has(i)) {
      done.add(i);
      i = repStart - 1;
      jumped = repStart;
      pass = 2;
    } else if (sg.end) {
      pass = 1;
    }
  }
  return out.sort((a, b) => a.t - b.t || a.staff - b.staff || a.x - b.x);
}

/** Final (en semicorcheas) de una lista de instantes. */
export function endOf(slots: Slot[]): number {
  return slots.reduce((m, s) => Math.max(m, s.t + s.dur), 0);
}

/**
 * Agrupa notas y silencios en instantes. Dentro de cada pentagrama van de izquierda a derecha (las de la misma x forman
 * un acorde). Los pentagramas de un mismo sistema empiezan a la vez; el sistema siguiente empieza cuando acaba el más
 * largo de los que suenan. Devuelve los instantes ordenados por tiempo.
 */
export function buildSlots(notes: PlayNote[], rests: PlayRest[], sp: (staff: number) => number, opts: VoiceOpts = {}): Slot[] {
  // lane: voz dentro del pentagrama (dos voces en un compás); cada una lleva su propio tiempo
  type It = { staff: number; lane: number; x: number; note?: PlayNote; rest?: PlayRest };
  const items: It[] = [
    ...notes.map((n) => ({ staff: n.staff, lane: n.lane ?? 0, x: n.x, note: n })),
    ...rests.map((r) => ({ staff: r.staff, lane: r.lane ?? 0, x: r.x, rest: r })),
  ].sort((a, b) => a.staff - b.staff || a.lane - b.lane || a.x - b.x);
  const slots: Slot[] = [];
  const tiedFlags: boolean[][] = []; // por slot, por nota
  let last: It | null = null;
  for (const it of items) {
    const cur = slots[slots.length - 1];
    if (last && cur && last.staff === it.staff && last.lane === it.lane && Math.abs(it.x - last.x) < 0.5 * sp(it.staff)) {
      if (it.note) {
        cur.ids.push(it.note.id);
        cur.notes.push({ midi: it.note.midi, len: it.note.dur });
        tiedFlags[tiedFlags.length - 1].push(it.note.tied);
        cur.dur = Math.min(cur.dur, it.note.dur);
      }
    } else {
      const d = it.note ? it.note.dur : it.rest!.dur;
      slots.push({ ids: it.note ? [it.note.id] : [], notes: it.note ? [{ midi: it.note.midi, len: d }] : [], dur: d, staff: it.staff, x: it.x, t: 0, lane: it.lane });
      tiedFlags.push(it.note ? [it.note.tied] : []);
    }
    last = it;
  }
  // ligaduras: la nota siguiente de la misma altura no se vuelve a tocar y alarga a la primera
  for (let i = 0; i < slots.length; i++) {
    for (let k = 0; k < slots[i].notes.length; k++) {
      let cur = slots[i].notes[k];
      let ci = i;
      let tied = tiedFlags[i][k];
      while (tied && ci + 1 < slots.length && slots[ci + 1].staff === slots[i].staff && slots[ci + 1].lane === slots[i].lane) {
        const nx = slots[ci + 1];
        const j = nx.notes.findIndex((q) => q.midi === cur.midi);
        if (j < 0) break;
        const cont = nx.notes[j];
        slots[i].notes[k].len += nx.dur;
        tied = tiedFlags[ci + 1][j];
        nx.notes.splice(j, 1);
        tiedFlags[ci + 1].splice(j, 1);
        ci += 1;
        cur = cont;
        if (!tied) break;
      }
    }
  }
  // tiempos: por pentagrama desde 0; por sistema todos juntos
  const enabled = opts.enabled ?? (() => true);
  const info = (st: number) => opts.sysOf?.(st) ?? { sys: -1 - st, voice: 0, bars: [] as number[] };
  const bySys = new Map<number, { bars: number[]; staves: Map<number, Slot[]>; inf: ReturnType<typeof info> }>();
  const order: number[] = [];
  for (const s of slots) {
    const inf = info(s.staff);
    const { sys, voice, bars } = inf;
    s.voice = voice;
    if (!enabled(voice)) continue;
    if (!bySys.has(sys)) { bySys.set(sys, { bars, staves: new Map(), inf }); order.push(sys); }
    const m = bySys.get(sys)!.staves;
    const key = s.staff * 4 + (s.lane ?? 0);
    if (!m.has(key)) m.set(key, []);
    m.get(key)!.push(s);
  }
  const out: Slot[] = [];
  const segs: Seg[] = [];
  let t0 = opts.startAt ?? 0;
  for (const sys of order) {
    // los compases de todas las voces del sistema se alinean por barra: un error en un compás no desplaza el resto
    const { bars, staves, inf } = bySys.get(sys)!;
    const perBar = new Map<number, Slot[][]>();
    staves.forEach((list) => {
      const mine = new Map<number, Slot[]>();
      for (const s of list) {
        const b = bars.filter((x) => x < s.x).length;
        if (!mine.has(b)) mine.set(b, []);
        mine.get(b)!.push(s);
      }
      mine.forEach((l, b) => { if (!perBar.has(b)) perBar.set(b, []); perBar.get(b)!.push(l); });
    });
    for (const b of [...perBar.keys()].sort((x, y) => x - y)) {
      let len = 0;
      const mine: Slot[] = [];
      for (const l of perBar.get(b)!) {
        let acc = 0;
        for (const s of l) { s.t = t0 + acc; acc += s.dur; out.push(s); mine.push(s); }
        len = Math.max(len, acc);
      }
      segs.push({ t0, len, slots: mine, start: !!inf.starts?.includes(b), end: !!inf.ends?.includes(b), volta: inf.voltas?.find((v) => b >= v.b0 && b <= v.b1)?.n ?? 0 });
      t0 += len;
    }
  }
  const sorted = out.sort((a, b) => a.t - b.t || a.staff - b.staff || a.x - b.x);
  if (opts.repeats === false || !segs.some((s) => s.start || s.end || s.volta)) return sorted;
  return expandRepeats(segs, opts.startAt ?? 0);
}

export interface PlayOpts {
  /** volumen por voz (0..1.5) */
  vol?: number[];
  /** instrumento por voz (si falta, el general) */
  inst?: (Instrument | "")[];
  metronome?: boolean;
  /** compases de cuenta atrás antes de empezar (0 = ninguno) */
  countIn?: number;
  /** semicorcheas por pulso y pulsos por compás */
  beat?: number;
  beats?: number;
}

export function click(ctx: AudioContext, t: number, accent: boolean) {
  const o = ctx.createOscillator();
  const g = ctx.createGain();
  o.frequency.value = accent ? 1500 : 1000;
  g.gain.setValueAtTime(0.0001, t);
  g.gain.linearRampToValueAtTime(accent ? 0.5 : 0.3, t + 0.002);
  g.gain.exponentialRampToValueAtTime(0.0001, t + 0.05);
  o.connect(g);
  g.connect(ctx.destination);
  o.start(t);
  o.stop(t + 0.07);
}

export class Player {
  private ctx: AudioContext | null = null;
  private timers: number[] = [];
  playing = false;
  private startCtx = 0;
  private startBase = 0;
  private unitSec = 0.15;
  instrument: Instrument = DEFAULT_INSTRUMENT;

  private ensure(): AudioContext {
    if (!this.ctx || this.ctx.state === "closed") {
      const AC = window.AudioContext || (window as any).webkitAudioContext;
      this.ctx = new AC();
    }
    if (this.ctx.state === "suspended") void this.ctx.resume();
    return this.ctx;
  }

  async setInstrument(id: Instrument): Promise<void> {
    this.instrument = id;
    await loadInstrument(id);
  }

  /** Una nota suelta (al seleccionarla). */
  beep(midi: number) {
    if (this.playing) return;
    const bank = getBank(this.instrument);
    if (!bank) return;
    try {
      const ctx = this.ensure();
      voice(ctx, bank, midi, ctx.currentTime + 0.01, 0.6);
    } catch { /* sin audio */ }
  }

  /** Reproduce desde el instante `from`. Devuelve false si no hay nada que sonar o el instrumento no está cargado. */
  play(slots: Slot[], from: number, bpm: number, onNote: (ids: number[] | null) => void, onEnd: () => void, o: PlayOpts = {}): boolean {
    const bank = getBank(this.instrument);
    if (!slots.length || !bank) return false;
    this.stop();
    const ctx = this.ensure();
    const unit = 60 / bpm / 4; // segundos por semicorchea (bpm = negras por minuto)
    const beat = o.beat ?? 4, beats = o.beats ?? 4;
    const lead = (o.countIn ?? 0) * beats * beat * unit;
    const t0 = ctx.currentTime + 0.08 + lead;
    this.playing = true;
    const start = Math.min(Math.max(0, from), slots.length - 1);
    const base = slots[start].t;
    this.startCtx = t0;
    this.startBase = base;
    this.unitSec = unit;
    let endT = 0;
    for (let i = start; i < slots.length; i++) {
      const t = t0 + (slots[i].t - base) * unit;
      const vi = slots[i].voice ?? 0;
      const vol = o.vol?.[vi] ?? 1;
      const vb = (o.inst?.[vi] ? getBank(o.inst[vi] as Instrument) : null) ?? bank;
      if (vol > 0) slots[i].notes.forEach((q) => { const l = q.len * unit; voice(ctx, vb, q.midi, t, Math.max(0.05, Math.min(l * 0.95, l - 0.03)), vol); });
      endT = Math.max(endT, slots[i].t + slots[i].dur - base);
    }
    const byT = new Map<number, number[]>();
    for (let i = start; i < slots.length; i++) {
      const k = slots[i].t;
      byT.set(k, [...(byT.get(k) ?? []), ...slots[i].ids]);
    }
    byT.forEach((ids, k) => {
      const t = t0 + (k - base) * unit;
      this.timers.push(window.setTimeout(() => onNote(ids), Math.max(0, (t - ctx.currentTime) * 1000)));
    });
    const totalSec = endT * unit;
    for (const m of DRONES[this.instrument] ?? []) drone(ctx, bank, m, t0, totalSec);
    if (o.countIn) for (let k = 0; k < o.countIn * beats; k++) click(ctx, t0 - lead + k * beat * unit, k % beats === 0);
    if (o.metronome) for (let k = 0; k * beat < endT; k++) click(ctx, t0 + k * beat * unit, k % beats === 0);
    this.timers.push(
      window.setTimeout(() => {
        this.playing = false;
        this.timers = [];
        onNote(null);
        onEnd();
      }, (t0 - ctx.currentTime + totalSec) * 1000 + 150),
    );
    return true;
  }

  /** Posición actual en semicorcheas (o null si no suena nada). */
  position(): number | null {
    if (!this.playing || !this.ctx) return null;
    return this.startBase + Math.max(0, (this.ctx.currentTime - this.startCtx) / this.unitSec);
  }

  stop() {
    this.timers.forEach((t) => window.clearTimeout(t));
    this.timers = [];
    this.playing = false;
    if (this.ctx) {
      void this.ctx.close().catch(() => undefined);
      this.ctx = null;
    }
  }
}
