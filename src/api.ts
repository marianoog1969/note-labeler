import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Analysis, Label } from "./types";

export const pickPdf = async (): Promise<string | null> => {
  const r = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  return typeof r === "string" ? r : null;
};

export const pickPdfs = async (): Promise<string[]> => {
  const r = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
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

export const analyzePage = (pngB64: string) => invoke<Analysis>("analyze_page", { pngB64 });

export interface PageLabels {
  page: number;
  view: [number, number, number, number];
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
