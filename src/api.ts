import { invoke } from "@tauri-apps/api/core";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import type { Analysis, Label } from "./types";

/** Lo que se puede abrir como partitura: PDF y fotos. */
const SCORE_EXT = ["pdf", "jpg", "jpeg", "png"];
export const isScoreFile = (path: string) => SCORE_EXT.some((e) => path.toLowerCase().endsWith("." + e));
/** Ruta sin la extensión de partitura, para proponer el nombre de lo que se exporta. */
export const stem = (path: string) => (isScoreFile(path) ? path.slice(0, path.lastIndexOf(".")) : path);

export const pickPdf = async (): Promise<string | null> => {
  const r = await open({ multiple: false, filters: [{ name: "PDF, JPG, PNG", extensions: SCORE_EXT }] });
  return typeof r === "string" ? r : null;
};

export const pickPdfs = async (): Promise<string[]> => {
  const r = await open({ multiple: true, filters: [{ name: "PDF, JPG, PNG", extensions: SCORE_EXT }] });
  return Array.isArray(r) ? r : typeof r === "string" ? [r] : [];
};

export const pickProjectPath = async (defaultPath: string, saving: boolean): Promise<string | null> => {
  if (saving) return save({ defaultPath, filters: [{ name: "Note Labeler", extensions: ["nlproj"] }] });
  const r = await open({ multiple: false, filters: [{ name: "Note Labeler", extensions: ["nlproj"] }] });
  return typeof r === "string" ? r : null;
};

export const pickSavePath = (defaultPath: string): Promise<string | null> =>
  save({ defaultPath, filters: [{ name: "PDF", extensions: ["pdf"] }] });

export const pickMidiPath = (defaultPath: string): Promise<string | null> =>
  save({ defaultPath, filters: [{ name: "MIDI", extensions: ["mid"] }] });

export const pickAudioPath = (defaultPath: string, mp3: boolean): Promise<string | null> =>
  save({ defaultPath, filters: [mp3 ? { name: "MP3", extensions: ["mp3"] } : { name: "WAV", extensions: ["wav"] }] });

export const pickXmlPath = (defaultPath: string): Promise<string | null> =>
  save({ defaultPath, filters: [{ name: "MusicXML", extensions: ["musicxml", "xml"] }] });

export const writeFileB64 = (path: string, dataB64: string) => invoke<void>("write_file_b64", { path, dataB64 });

export const readFileB64 = (path: string) => invoke<string>("read_file_b64", { path });

/** Lee una partitura (PDF, o foto convertida a PDF) y la huella de su contenido. */
export const readScore = (path: string) => invoke<{ b64: string; key: string }>("read_score", { path });

export const autosaveRead = (key: string) => invoke<string | null>("autosave_read", { key });
export const autosaveWrite = (key: string, data: string) => invoke<void>("autosave_write", { key, data });
export const autosaveDelete = (key: string) => invoke<void>("autosave_delete", { key });

export const analyzePage = (pngB64: string) => invoke<Analysis>("analyze_page", { pngB64 });

export interface PageLabels {
  page: number;
  view: [number, number, number, number];
  /** giro total con el que se analizó */
  rotate: number;
  dpi: number;
  font_px: number;
  labels: Label[];
}

export const exportPdf = (src: string, dst: string, pages: PageLabels[], color: [number, number, number]) =>
  invoke<void>("export_pdf", { req: { src, dst, color, pages } });

/** Ruta en el equipo de una partitura de la Folkoteca Galega; la descarga si hace falta. */
export const openFolkScore = (id: string, kind: string, file: string) => invoke<string>("folkoteca_open", { id, kind, file });

/** Partituras de la Folkoteca que ya están en el equipo, como «tipo/fichero». */
export const savedFolkScores = () => invoke<string[]>("folkoteca_saved");

export const ask = (text: string, ok: string, cancel: string) => confirm(text, { title: "Note Labeler", kind: "warning", okLabel: ok, cancelLabel: cancel });
