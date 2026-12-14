// Exportar el audio (WAV o MP3) renderizando con los mismos instrumentos que la reproducción.
import { DRONES, Instrument, getBank, loadInstrument } from "./sampler";
import { PlayOpts, Slot, click, drone, voice } from "./player";

const RATE = 44100;

export async function renderAudio(slots: Slot[], bpm: number, instrument: Instrument, o: PlayOpts = {}): Promise<AudioBuffer> {
  const ids = new Set<Instrument>([instrument, ...((o.inst ?? []).filter(Boolean) as Instrument[])]);
  await Promise.all([...ids].map((i) => loadInstrument(i)));
  const unit = 60 / bpm / 4;
  const beat = o.beat ?? 4, beats = o.beats ?? 4;
  const lead = (o.countIn ?? 0) * beats * beat * unit;
  const end = slots.reduce((m, s) => Math.max(m, s.t + s.dur), 0);
  const total = lead + end * unit + 1.5;
  const ctx = new OfflineAudioContext(2, Math.ceil(total * RATE), RATE);
  const main = getBank(instrument)!;
  for (const s of slots) {
    const vi = s.voice ?? 0;
    const vol = o.vol?.[vi] ?? 1;
    if (vol <= 0) continue;
    const bank = (o.inst?.[vi] ? getBank(o.inst[vi] as Instrument) : null) ?? main;
    const t = lead + s.t * unit;
    for (const q of s.notes) { const l = q.len * unit; voice(ctx as unknown as AudioContext, bank, q.midi, t, Math.max(0.05, Math.min(l * 0.95, l - 0.03)), vol); }
  }
  for (const m of DRONES[instrument] ?? []) drone(ctx as unknown as AudioContext, main, m, lead, end * unit);
  if (o.countIn) for (let k = 0; k < o.countIn * beats; k++) click(ctx as unknown as AudioContext, k * beat * unit, k % beats === 0);
  if (o.metronome) for (let k = 0; k * beat < end; k++) click(ctx as unknown as AudioContext, lead + k * beat * unit, k % beats === 0);
  return ctx.startRendering();
}

function toInt16(ch: Float32Array): Int16Array {
  const out = new Int16Array(ch.length);
  for (let i = 0; i < ch.length; i++) { const v = Math.max(-1, Math.min(1, ch[i])); out[i] = v < 0 ? v * 0x8000 : v * 0x7fff; }
  return out;
}

export function encodeWav(buf: AudioBuffer): Uint8Array {
  const l = toInt16(buf.getChannelData(0)), r = toInt16(buf.getChannelData(buf.numberOfChannels > 1 ? 1 : 0));
  const n = l.length;
  const out = new Uint8Array(44 + n * 4);
  const dv = new DataView(out.buffer);
  const str = (o: number, s: string) => { for (let i = 0; i < s.length; i++) dv.setUint8(o + i, s.charCodeAt(i)); };
  str(0, "RIFF"); dv.setUint32(4, 36 + n * 4, true); str(8, "WAVE"); str(12, "fmt ");
  dv.setUint32(16, 16, true); dv.setUint16(20, 1, true); dv.setUint16(22, 2, true);
  dv.setUint32(24, buf.sampleRate, true); dv.setUint32(28, buf.sampleRate * 4, true); dv.setUint16(32, 4, true); dv.setUint16(34, 16, true);
  str(36, "data"); dv.setUint32(40, n * 4, true);
  for (let i = 0; i < n; i++) { dv.setInt16(44 + i * 4, l[i], true); dv.setInt16(46 + i * 4, r[i], true); }
  return out;
}

export async function encodeMp3(buf: AudioBuffer): Promise<Uint8Array> {
  const { Mp3Encoder } = await import("@breezystack/lamejs");
  const enc = new Mp3Encoder(2, buf.sampleRate, 128);
  const l = toInt16(buf.getChannelData(0)), r = toInt16(buf.getChannelData(buf.numberOfChannels > 1 ? 1 : 0));
  const parts: Uint8Array[] = [];
  for (let i = 0; i < l.length; i += 1152) {
    const p = enc.encodeBuffer(l.subarray(i, i + 1152), r.subarray(i, i + 1152));
    if (p.length) parts.push(new Uint8Array(p));
  }
  const f = enc.flush();
  if (f.length) parts.push(new Uint8Array(f));
  const out = new Uint8Array(parts.reduce((s, p) => s + p.length, 0));
  let o = 0;
  for (const p of parts) { out.set(p, o); o += p.length; }
  return out;
}

export const bytesToB64 = (b: Uint8Array): string => {
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
};
