//! ¿Hay una cabeza de nota en este grado, en la columna de este acorde? En fotos y escaneos, un modelo pequeño repasa lo que han leído
//! las reglas: en las ediciones antiguas las cabezas de un acorde se tocan, se rompen o se funden con las líneas adicionales.

use super::net::Model;

const SIDE: usize = 24;
const A: usize = 16;
const B: usize = 24;
const HIDDEN: usize = 48;

/// (nada, cabeza negra, cabeza hueca): la probabilidad de cada cosa en la columna `x`, a la altura `y` del grado `step`. Aprendido de unos
/// 1.100 escaneos de dominio público que recoge OLiMPiC (github.com/ufal/olimpic-icdar24) y de fotos simuladas.
pub fn look(clean: &[u8], bin: &[u8], w: usize, h: usize, (x, y, step): (f32, f32, i32), sp: f32) -> [f32; 3] {
    static MODEL: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    answer(MODEL.get_or_init(|| read(include_bytes!("heads.bin"), 3)), clean, bin, w, h, (x, y, step), sp)[..].try_into().unwrap()
}

/// (ninguno, uno, dos): la probabilidad de cada número de puntillos de la nota que está en (`x`, `y`). Aprendido de lo mismo.
pub fn dots(clean: &[u8], bin: &[u8], w: usize, h: usize, (x, y, step): (f32, f32, i32), sp: f32) -> [f32; 3] {
    static MODEL: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    // (se mira a la derecha de la cabeza)
    answer(MODEL.get_or_init(|| read(include_bytes!("dots.bin"), 3)), clean, bin, w, h, (x + 1.9 * sp, y, step), sp)[..].try_into().unwrap()
}

/// Lo que es la mancha centrada en (`x`, `y`): (nada, silencio de redonda, blanca, negra, corchea, semicorchea, fusa). Aprendido de lo mismo;
/// de fusas no había ejemplos.
pub fn rest(clean: &[u8], bin: &[u8], w: usize, h: usize, at: (f32, f32, i32), sp: f32) -> Vec<f32> {
    static MODEL: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    answer(MODEL.get_or_init(|| read(include_bytes!("rests.bin"), 7)), clean, bin, w, h, at, sp)
}

fn read(raw: &[u8], kinds: usize) -> Model {
    Model::read(raw, [(16 * 2 * A, A), (9 * A * B, B), ((SIDE / 4 * (SIDE / 4) * B + 2) * HIDDEN, HIDDEN), (HIDDEN * kinds, kinds)])
}

fn answer(m: &Model, clean: &[u8], bin: &[u8], w: usize, h: usize, (x, y, step): (f32, f32, i32), sp: f32) -> Vec<f32> {
    // la tinta en cuadraditos de un quinto de espacio, sin las líneas del pentagrama y con ellas
    let at = |k: usize| (((k as f32 + 0.5) / 3.0) * 0.2 - SIDE as f32 * 0.1) * sp;
    let place = |c: f32, k: usize, end: usize| Some((c + at(k)).floor()).filter(|&v| v >= 0.0 && v < end as f32).map(|v| v as usize);
    let xs: Vec<Option<usize>> = (0..3 * SIDE).map(|k| place(x, k, w)).collect();
    let mut input = vec![0f32; SIDE * SIDE * 2];
    for i in 0..3 * SIDE {
        let Some(row) = place(y, i, h) else { continue };
        for (j, col) in xs.iter().enumerate() {
            let Some(col) = col else { continue };
            let cell = (i / 3 * SIDE + j / 3) * 2;
            input[cell] += clean[row * w + col] as f32 / 9.0;
            input[cell + 1] += bin[row * w + col] as f32 / 9.0;
        }
    }
    let v = m.first(&input, (SIDE, SIDE, 2), 4, 2);
    let mut v = m.second(&v, (SIDE / 2, SIDE / 2, A), 3, 2);
    v.extend([step.rem_euclid(2) as f32, (step + 20).clamp(0, 60) as f32 / 40.0]);
    m.answer(&v)
}
