// Instrumentos con muestras reales. Los incluidos (FluidR3_GM, CC BY 3.0) están en public/sf/<id>/<nota midi>.mp3;
// los descargables están en una release de GitHub y la app los baja y guarda en caché la primera vez.
import { invoke } from "@tauri-apps/api/core";

export const SAMPLE_LO = 45; // A2
export const SAMPLE_HI = 99; // D#7

export type Bank = Map<number, AudioBuffer>;

/** Incluidos en la app. */
export const BUILTIN_IDS = ["acoustic_grand_piano", "alto_sax", "clarinet", "bagpipe"] as const;
/** Descargables bajo demanda (assets de la release `instruments-v1`). */
export const REMOTE_IDS = [
  "bagpipe_highland", "gaita_gallega", "flute", "whistle", "recorder", "oboe", "trumpet", "trombone",
  "violin", "cello", "acoustic_guitar_nylon", "accordion", "choir_aahs", "voice_oohs",
] as const;
export const INSTRUMENT_IDS = [...BUILTIN_IDS, ...REMOTE_IDS] as const;
export type Instrument = (typeof INSTRUMENT_IDS)[number];
export const DEFAULT_INSTRUMENT: Instrument = "acoustic_grand_piano";
export const isInstrument = (v: unknown): v is Instrument => (INSTRUMENT_IDS as readonly string[]).includes(v as string);

export const isRemote = (id: Instrument) => (REMOTE_IDS as readonly string[]).includes(id);

/** Bordones (notas midi) que suenan de fondo con las gaitas.
 *  Escocesa: dos tenores en La3 y el bajo en La2 (la tónica del puntero, escrito en La).
 *  Gallega: el ronco, dos octavas por debajo de la tónica de una gaita en Do. */
export const DRONES: Partial<Record<Instrument, number[]>> = { bagpipe_highland: [57, 57, 45], gaita_gallega: [48] };

const cache = new Map<string, Bank>();
const pending = new Map<string, Promise<Bank>>();
let decoder: OfflineAudioContext | null = null;

const base = () => (typeof import.meta !== "undefined" && import.meta.env?.BASE_URL) || "/";

async function loadOne(id: string, midi: number): Promise<AudioBuffer | null> {
  try {
    const r = await fetch(`${base()}sf/${id}/${midi}.mp3`);
    if (!r.ok) return null;
    decoder ??= new OfflineAudioContext(1, 1, 44100);
    return await decoder.decodeAudioData(await r.arrayBuffer());
  } catch {
    return null;
  }
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function decodeB64(b64: string): Promise<AudioBuffer | null> {
  try {
    const bin = atob(b64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    decoder ??= new OfflineAudioContext(1, 1, 44100);
    return await decoder.decodeAudioData(bytes.buffer);
  } catch {
    return null;
  }
}

/** Descarga (o lee de la caché local) un instrumento de GitHub. */
async function loadRemote(id: string, bank: Bank) {
  if (!inTauri()) throw new Error("downloadable instruments need the desktop app");
  const notes = await invoke<[number, string][]>("load_remote_instrument", { id });
  await Promise.all(notes.map(async ([m, b64]) => { const b = await decodeB64(b64); if (b) bank.set(m, b); }));
}

/** Instrumentos descargables que ya están en el equipo. */
export async function cachedInstruments(): Promise<Instrument[]> {
  if (!inTauri()) return [];
  try {
    return (await invoke<string[]>("cached_instruments")).filter(isInstrument);
  } catch {
    return [];
  }
}

/** Carga (una sola vez) todas las notas de un instrumento. Lanza si no se pudo cargar casi nada. */
export function loadInstrument(id: Instrument): Promise<Bank> {
  const hit = cache.get(id);
  if (hit) return Promise.resolve(hit);
  let p = pending.get(id);
  if (!p) {
    p = (async () => {
      const bank: Bank = new Map();
      if (isRemote(id)) {
        await loadRemote(id, bank);
        if (bank.size < 10) throw new Error(`no se pudo cargar el instrumento ${id}`);
        cache.set(id, bank);
        return bank;
      }
      const midis = Array.from({ length: SAMPLE_HI - SAMPLE_LO + 1 }, (_, i) => SAMPLE_LO + i);
      await Promise.all(
        midis.map(async (m) => {
          const b = await loadOne(id, m);
          if (b) bank.set(m, b);
        }),
      );
      if (bank.size < 10) throw new Error(`no se pudo cargar el instrumento ${id}`);
      cache.set(id, bank);
      return bank;
    })().finally(() => pending.delete(id));
    pending.set(id, p);
  }
  return p;
}

export const getBank = (id: Instrument): Bank | null => cache.get(id) ?? null;

/** Muestra más cercana y velocidad de reproducción para afinar. */
export function pickSample(bank: Bank, midi: number): { buf: AudioBuffer; rate: number } | null {
  let best = -1;
  let dist = 1e9;
  for (const k of bank.keys()) {
    const d = Math.abs(k - midi);
    if (d < dist) {
      dist = d;
      best = k;
    }
  }
  const buf = bank.get(best);
  return buf ? { buf, rate: Math.pow(2, (midi - best) / 12) } : null;
}
