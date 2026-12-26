// Autoguardado: las páginas corregidas de cada partitura se guardan solas y se recuperan al volver a abrirla.
import { autosaveDelete, autosaveRead, autosaveWrite } from "./api";
import type { PageData } from "./types";

export interface Saved {
  savedAt: number;
  /** proyecto .nlproj del que vienen, si lo hay */
  project: string | null;
  pages: Record<number, PageData>;
}

const DELAY = 400;

/** Una partitura abierta. Las escrituras van en fila, para que la última que se pide sea la que queda. */
export class Autosaver {
  private timer: number | undefined;
  private queue: Promise<void> = Promise.resolve();
  project: string | null = null;

  constructor(readonly key: string, private pages: () => Record<number, PageData>, private onError: (e: unknown) => void) {}

  static async read(key: string): Promise<Saved | null> {
    try {
      const raw = await autosaveRead(key);
      const s = raw ? (JSON.parse(raw) as Saved) : null;
      return s && s.pages && Object.keys(s.pages).length ? s : null;
    } catch {
      return null;
    }
  }

  /** Hay cambios: se guardan enseguida, juntando los que lleguen seguidos. */
  touch() {
    window.clearTimeout(this.timer);
    this.timer = window.setTimeout(() => this.write(), DELAY);
  }

  /** Guarda ya lo que estuviera esperando; termina cuando está en el disco. */
  flush(): Promise<void> {
    if (this.timer !== undefined) this.write();
    return this.queue;
  }

  write() {
    window.clearTimeout(this.timer);
    this.timer = undefined;
    const pages = Object.fromEntries(Object.entries(this.pages()).filter(([, p]) => p.edited || p.turn));
    const s: Saved = { savedAt: Date.now(), project: this.project, pages };
    this.push(() => autosaveWrite(this.key, JSON.stringify(s)));
  }

  clear() {
    window.clearTimeout(this.timer);
    this.timer = undefined;
    this.push(() => autosaveDelete(this.key));
  }

  private push(job: () => Promise<void>) {
    this.queue = this.queue.then(job).catch(this.onError);
  }
}
