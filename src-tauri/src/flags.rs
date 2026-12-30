//! Barras y corchetes de una plica en fotos y escaneos. En vez de reglas, un modelo pequeño que mira el dibujo alrededor de la punta
//! de la plica.

const COLS: usize = 24;
const ROWS: usize = 30;
const CELL: f32 = 0.17;
const EXTRA: usize = 2;

/// Lo que ve el modelo: la cantidad de tinta en cuadraditos de un sexto de espacio alrededor de la punta de la plica, sin las líneas del
/// pentagrama y con ellas, siempre con la punta arriba. `stem` es (columna de la plica, punta, hacia arriba) y `cy` el centro de la cabeza.
pub fn patch(clean: &[u8], bin: &[u8], w: usize, h: usize, stem: (f32, f32, bool), cy: f32, sp: f32) -> Vec<f32> {
    let (sx, tip, up) = stem;
    let cell = CELL * sp;
    let mut out = Vec::with_capacity(2 * COLS * ROWS + EXTRA);
    for img in [clean, bin] {
        for r in 0..ROWS {
            for c in 0..COLS {
                let (mut on, mut all) = (0u32, 0u32);
                // (con la punta en la fila 9; la plica, en la columna 11)
                let (a, b) = ((r as f32 - 9.0) * cell, (c as f32 - 11.0) * cell);
                for i in 0..4 {
                    for j in 0..4 {
                        let dy = a + (i as f32 + 0.5) * cell / 4.0;
                        let x = sx + b + (j as f32 + 0.5) * cell / 4.0;
                        let y = if up { tip + dy } else { tip - dy };
                        all += 1;
                        if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                            on += img[y as usize * w + x as usize] as u32;
                        }
                    }
                }
                out.push(on as f32 / all as f32);
            }
        }
    }
    out.push((cy - tip).abs() / sp / 4.0);
    out.push(up as u8 as f32);
    out
}

/// Cuántas barras o corchetes ve el modelo (de 0 a 3) y con qué seguridad. Aprendido de unas 21.000 plicas de los escaneos de dominio
/// público que recoge OLiMPiC (github.com/ufal/olimpic-icdar24) y de fotos simuladas.
pub fn count(input: &[f32]) -> (u8, f32) {
    static MODEL: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    let m = MODEL.get_or_init(|| Model::read(include_bytes!("flags.bin")));
    let n = COLS * ROWS;
    // (fila, columna, canal), como lo guarda el entrenamiento
    let mut x: Vec<f32> = (0..n).flat_map(|k| [input[k], input[n + k]]).collect();
    x = pool(&conv(&x, (ROWS, COLS, 2), &m.a, &m.ab), (ROWS, COLS, A));
    x = pool(&conv(&x, (ROWS / 2, COLS / 2, A), &m.b, &m.bb), (ROWS / 2, COLS / 2, B));
    x.extend(&input[2 * n..2 * n + EXTRA]);
    let x: Vec<f32> = dense(&x, &m.c, &m.cb).into_iter().map(|v| v.max(0.0)).collect();
    let out = dense(&x, &m.d, &m.db);
    let top = out.iter().copied().fold(f32::MIN, f32::max);
    let all: f32 = out.iter().map(|v| (v - top).exp()).sum();
    (out.iter().position(|&v| v == top).unwrap_or(0) as u8, 1.0 / all)
}

const A: usize = 12;
const B: usize = 24;
const HIDDEN: usize = 48;

/// Los pesos, en enteros de un byte con una escala por capa.
struct Model {
    a: Vec<f32>,
    ab: Vec<f32>,
    b: Vec<f32>,
    bb: Vec<f32>,
    c: Vec<f32>,
    cb: Vec<f32>,
    d: Vec<f32>,
    db: Vec<f32>,
}

impl Model {
    fn read(mut raw: &[u8]) -> Model {
        fn float(raw: &mut &[u8]) -> f32 {
            let v = f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            *raw = &raw[4..];
            v
        }
        let mut layer = |weights: usize, bias: usize| {
            let scale = float(&mut raw);
            let w: Vec<f32> = raw[..weights].iter().map(|&v| v as i8 as f32 * scale).collect();
            raw = &raw[weights..];
            (w, (0..bias).map(|_| float(&mut raw)).collect::<Vec<f32>>())
        };
        let (a, ab) = layer(9 * 2 * A, A);
        let (b, bb) = layer(9 * A * B, B);
        let (c, cb) = layer(((ROWS / 4) * (COLS / 4) * B + EXTRA) * HIDDEN, HIDDEN);
        let (d, db) = layer(HIDDEN * 4, 4);
        Model { a, ab, b, bb, c, cb, d, db }
    }
}

/// Convolución de 3 × 3 que conserva el tamaño, y lo negativo a cero.
fn conv(x: &[f32], (rows, cols, from): (usize, usize, usize), k: &[f32], bias: &[f32]) -> Vec<f32> {
    let to = bias.len();
    let mut out = vec![0f32; rows * cols * to];
    for r in 0..rows {
        for c in 0..cols {
            let cell = &mut out[(r * cols + c) * to..][..to];
            cell.copy_from_slice(bias);
            for i in 0..3 {
                for j in 0..3 {
                    let (y, z) = (r + i, c + j);
                    if y == 0 || z == 0 || y > rows || z > cols {
                        continue;
                    }
                    for q in 0..from {
                        let v = x[((y - 1) * cols + z - 1) * from + q];
                        if v != 0.0 {
                            let w = &k[((i * 3 + j) * from + q) * to..][..to];
                            cell.iter_mut().zip(w).for_each(|(o, w)| *o += v * w);
                        }
                    }
                }
            }
            cell.iter_mut().for_each(|v| *v = v.max(0.0));
        }
    }
    out
}

/// El mayor de cada cuadro de 2 × 2.
fn pool(x: &[f32], (rows, cols, n): (usize, usize, usize)) -> Vec<f32> {
    let at = |r: usize, c: usize, q: usize| x[(r * cols + c) * n + q];
    (0..rows / 2)
        .flat_map(|r| (0..cols / 2).flat_map(move |c| (0..n).map(move |q| (r, c, q))))
        .map(|(r, c, q)| at(2 * r, 2 * c, q).max(at(2 * r, 2 * c + 1, q)).max(at(2 * r + 1, 2 * c, q)).max(at(2 * r + 1, 2 * c + 1, q)))
        .collect()
}

fn dense(x: &[f32], k: &[f32], bias: &[f32]) -> Vec<f32> {
    let mut out = bias.to_vec();
    for (v, w) in x.iter().zip(k.chunks(bias.len())).filter(|(v, _)| **v != 0.0) {
        out.iter_mut().zip(w).for_each(|(o, w)| *o += v * w);
    }
    out
}
