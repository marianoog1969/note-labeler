//! Barras y corchetes de una plica en fotos y escaneos. En vez de reglas, un modelo pequeño que mira el dibujo alrededor de la punta
//! de la plica.

use super::net::{pool, Model};

const COLS: usize = 24;
const ROWS: usize = 30;
const CELL: f32 = 0.17;
const EXTRA: usize = 2;
/// (salidas de cada capa)
const A: usize = 12;
const B: usize = 24;
const HIDDEN: usize = 48;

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
    let m = MODEL.get_or_init(|| Model::read(include_bytes!("flags.bin"), [(9 * 2 * A, A), (9 * A * B, B), (((ROWS / 4) * (COLS / 4) * B + EXTRA) * HIDDEN, HIDDEN), (HIDDEN * 4, 4)]));
    let n = COLS * ROWS;
    // (fila, columna, sin líneas o con ellas), como lo guarda el entrenamiento
    let x: Vec<f32> = (0..n).flat_map(|k| [input[k], input[n + k]]).collect();
    let x = pool(&m.first(&x, (ROWS, COLS, 2), 3, 1), (ROWS, COLS, A));
    let mut x = pool(&m.second(&x, (ROWS / 2, COLS / 2, A), 3, 1), (ROWS / 2, COLS / 2, B));
    x.extend(&input[2 * n..2 * n + EXTRA]);
    let out = m.answer(&x);
    let best = (0..4).max_by(|&a, &b| out[a].total_cmp(&out[b])).unwrap_or(0);
    (best as u8, out[best])
}
