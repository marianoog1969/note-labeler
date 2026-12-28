export interface Staff {
  top: number;
  bottom: number;
  sp: number;
  x0: number;
  x1: number;
  barlines: number[];
  /** clave detectada (null si no se reconoce) */
  clef?: "treble" | "bass" | "alto" | "tenor" | "soprano" | "mezzo" | "baritone" | null;
  /** armadura detectada: -7..7 (null si no se reconoce) */
  key?: number | null;
  /** unido al pentagrama siguiente (mismo sistema: voces simultáneas) */
  joined?: boolean;
  /** signos de repetición: [x de la barra, "start" | "end"] */
  repeats?: [number, "start" | "end"][];
  /** corchetes de casilla [x0, x1] */
  voltas?: [number, number][];
  /** cambios de armadura dentro de la línea: [x donde acaban los signos, armadura nueva] */
  keys?: [number, number][];
  /** cambios de clave dentro de la línea: [x donde acaba la clave nueva, clave] */
  clefs?: [number, "treble" | "bass" | "alto" | "tenor" | "soprano" | "mezzo" | "baritone"][];
  /** escaneo torcido: lo que bajan las líneas por píxel hacia la derecha (top y bottom son los del centro) */
  slope?: number;
  /** foto con las líneas curvadas: lo que hay que sumar a top y bottom en puntos repartidos de x0 a x1 */
  bend?: number[];
  /** indicaciones de compás (cifras apiladas) [x0, x1], también a mitad de línea */
  meters?: [number, number][];
}

export interface RawNote {
  staff: number;
  x: number;
  y: number;
  step: number;
  /** alteración detectada delante de la nota */
  acc?: "b" | "n" | "#" | null;
  /** ritmo detectado */
  hollow: boolean;
  stem: boolean;
  beams: number;
  dots: number;
  /** ligada con la siguiente nota de la misma altura */
  tied: boolean;
  /** 3 si es parte de un tresillo */
  tuplet: number;
  /** plica arriba (1), abajo (-1) o sin plica (0) */
  dir?: number;
  /** voz dentro del pentagrama (1 = la de plicas abajo en un compás a dos voces) */
  lane?: number;
}

export interface Rest {
  staff: number;
  x: number;
  y: number;
  kind: "whole" | "half" | "quarter" | "eighth" | "sixteenth" | "thirtysecond" | "sixtyfourth";
  dots: number;
  tuplet: number;
  /** voz dentro del pentagrama */
  lane?: number;
}

export interface Analysis {
  width: number;
  height: number;
  staves: Staff[];
  notes: RawNote[];
  rests: Rest[];
}

/** auto = lo que dicen la armadura y el compás; b/n/# = alteración puesta a mano */
export type Acc = "auto" | "b" | "n" | "#";

export interface NoteState extends Omit<RawNote, "acc"> {
  id: number;
  acc: Acc;
}

export interface PageData {
  analysis: Analysis;
  notes: NoteState[];
  view: [number, number, number, number];
  /** giro total con el que se analizó (el del PDF más `turn`) */
  rotate?: number;
  /** giro añadido a mano: 0, 90, 180 o 270 */
  turn?: number;
  /** con notas o silencios corregidos a mano */
  edited?: boolean;
}

export interface Label {
  id?: number;
  x: number;
  y: number;
  text: string;
  acc: "b" | "n" | "#" | null;
  color?: [number, number, number];
  size?: number;
}
