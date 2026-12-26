//! Prepara las páginas escaneadas para el detector: aclara el papel y endereza el giro.
//!
//! Una página exportada por un programa de partituras tiene el papel blanco y las líneas horizontales: pasa tal cual.

/// Fracción de papel con grano a partir de la que la página se trata como un escaneo.
const GRAINY: f32 = 0.2;
/// Inclinación máxima que se corrige (unos 4 grados).
const MAX_SLOPE: f32 = 0.07;
/// Cuánto se afilan los trazos.
const FORCE: f32 = 3.5;
/// Cuánto se oscurecen los grises, para que no se corten los trazos finos que el escáner deja pálidos.
const INK: f32 = 20.0;

/// Página lista para el detector, con su inclinación (píxeles que baja cada línea por píxel hacia la derecha).
pub struct Scan {
    pub gray: Vec<u8>,
    pub slope: f32,
}

/// Devuelve la página corregida, o None si no hace falta tocar nada.
pub fn prepare(gray: &[u8], w: usize, h: usize) -> Option<Scan> {
    if w < 100 || h < 100 {
        return None;
    }
    let flat = whiten(gray, w, h);
    let page: &[u8] = flat.as_deref().unwrap_or(gray);
    let slope = find_slope(page, w, h);
    if slope == 0.0 {
        return flat.map(|gray| Scan { gray: sharpen(&gray, w, h), slope });
    }
    Some(Scan { gray: sharpen(&straighten(page, w, h, slope), w, h), slope })
}

/// Afila los trazos finos (plicas, palos de los sostenidos), que en un escaneo quedan en gris claro.
fn sharpen(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    sharpen_by(gray, w, h, FORCE, INK)
}

/// Afila con fuerza `force` y oscurece los grises hasta `ink`.
fn sharpen_by(gray: &[u8], w: usize, h: usize, force: f32, ink: f32) -> Vec<u8> {
    // desenfoque de 5 × 5 (1 4 6 4 1), por filas y por columnas
    let k = [1f32, 4.0, 6.0, 4.0, 1.0];
    let blur = |src: &[f32], step: usize, len: usize, at: &dyn Fn(usize) -> usize| -> Vec<f32> {
        (0..src.len())
            .map(|i| {
                let p = at(i);
                if p < 2 || p + 2 >= len {
                    return src[i];
                }
                (0..5).map(|j| k[j] * src[i + j * step - 2 * step]).sum::<f32>() / 16.0
            })
            .collect()
    };
    let src: Vec<f32> = gray.iter().map(|&v| v as f32).collect();
    let soft = blur(&blur(&src, 1, w, &|i| i % w), w, h, &|i| i / w);
    src.iter()
        .zip(&soft)
        .map(|(&v, &s)| {
            let sharp = (v + force * (v - s)).clamp(0.0, 255.0);
            // por encima de un cuarto de gris entra entero; el papel blanco no cambia
            let gray = ((255.0 - sharp) / 64.0).min(1.0);
            (sharp - ink * gray).max(0.0) as u8
        })
        .collect()
}

/// Punto de la página original que corresponde a (x, y) en la enderezada.
pub fn original(x: f32, y: f32, slope: f32, w: usize, h: usize) -> (f32, f32) {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let y0 = y + slope * (x - cx);
    (x - slope * (y - cy), y0)
}

/// Papel gris, con grano o con sombra: lo lleva a blanco y la tinta a negro, con la luz de cada zona. None si ya es blanco.
fn whiten(gray: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let clean = gray.iter().filter(|&&v| v >= 250).count();
    let mid = gray.iter().filter(|&&v| (150..250).contains(&v)).count();
    if clean > mid || (mid as f32) < GRAINY * gray.len() as f32 {
        return None;
    }
    // papel de cada casilla: la mediana de los píxeles más claros que la mitad (la tinta ocupa poco)
    let side = (w / 24).max(16);
    let (cols, rows) = (w.div_ceil(side), h.div_ceil(side));
    let mut paper = vec![0f32; cols * rows];
    let mut noise: Vec<f32> = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let mut hist = [0usize; 256];
            let mut n = 0;
            for y in r * side..((r + 1) * side).min(h) {
                for x in c * side..((c + 1) * side).min(w) {
                    hist[gray[y * w + x] as usize] += 1;
                    n += 1;
                }
            }
            let at = |q: f32| -> f32 {
                let (goal, mut sum) = ((q * n as f32) as usize, 0);
                (0..256).find(|&v| { sum += hist[v]; sum > goal }).unwrap_or(255) as f32
            };
            // (con mucha tinta la mediana baja: el papel está entre los más claros)
            let (m, hi) = (at(0.6), at(0.9));
            paper[r * cols + c] = m;
            noise.push(hi - m);
        }
    }
    noise.sort_by(f32::total_cmp);
    let grain = noise[noise.len() / 2];
    // una casilla tapada por tinta (una barra gorda, un borde negro) toma el papel de sus vecinas
    let known = paper.clone();
    for r in 0..rows {
        for c in 0..cols {
            let mut near: Vec<f32> = (r.saturating_sub(1)..=(r + 1).min(rows - 1)).flat_map(|a| (c.saturating_sub(1)..=(c + 1).min(cols - 1)).map(move |b| (a, b))).map(|(a, b)| known[a * cols + b]).collect();
            near.sort_by(f32::total_cmp);
            paper[r * cols + c] = near[near.len() / 2].max(60.0);
        }
    }
    // tinta: el tono del 1 % más oscuro
    let mut hist = [0usize; 256];
    gray.iter().for_each(|&v| hist[v as usize] += 1);
    let (goal, mut sum) = (gray.len() / 100, 0);
    let ink = (0..256).find(|&v| { sum += hist[v]; sum > goal }).unwrap_or(0) as f32;
    let light = |x: usize, y: usize| -> f32 {
        let at = |p: usize, n: usize| {
            let t = (p as f32 / side as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (t as usize, (t as usize + 1).min(n - 1), t.fract())
        };
        let ((c0, c1, fx), (r0, r1, fy)) = (at(x, cols), at(y, rows));
        let mix = |r: usize| paper[r * cols + c0] * (1.0 - fx) + paper[r * cols + c1] * fx;
        mix(r0) * (1.0 - fy) + mix(r1) * fy
    };
    let mut out = vec![255u8; w * h];
    for y in 0..h {
        for x in 0..w {
            // (el grano del papel tiene que quedar en blanco del todo)
            let white = light(x, y) - 1.6 * grain;
            let black = ink.min(white - 30.0);
            out[y * w + x] = ((gray[y * w + x] as f32 - black) / (white - black) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    Some(out)
}

/// Inclinación de las líneas del pentagrama: con la buena, la tinta se junta en unas pocas filas. 0 si la página está recta.
fn find_slope(gray: &[u8], w: usize, h: usize) -> f32 {
    const STRIPS: usize = 128;
    // tinta de cada fila en cada tira vertical
    let mut ink = vec![0f32; STRIPS * h];
    for y in 0..h {
        for (x, &v) in gray[y * w..(y + 1) * w].iter().enumerate() {
            if v < 205 {
                ink[x * STRIPS / w * h + y] += 1.0;
            }
        }
    }
    let score = |slope: f32| -> f64 {
        let mut rows = vec![0f32; h];
        for s in 0..STRIPS {
            let x = (s as f32 + 0.5) / STRIPS as f32 * w as f32 - w as f32 / 2.0;
            let d = slope * x;
            let (whole, part) = (d.floor() as isize, d - d.floor());
            for (y, row) in rows.iter_mut().enumerate() {
                let a = y as isize + whole;
                if a >= 0 && a + 1 < h as isize {
                    let k = s * h + a as usize;
                    *row += ink[k] * (1.0 - part) + ink[k + 1] * part;
                }
            }
        }
        rows.iter().map(|&v| (v as f64) * (v as f64)).sum()
    };
    let best = |from: f32, to: f32, step: f32| -> f32 {
        let n = ((to - from) / step).round() as usize;
        (0..=n).map(|k| from + k as f32 * step).map(|s| (s, score(s))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0.0, |b| b.0)
    };
    let rough = best(-MAX_SLOPE, MAX_SLOPE, 0.001);
    let fine = best(rough - 0.001, rough + 0.001, 0.0001);
    // (una línea que en toda la página baja menos de dos píxeles se lee bien, y enderezarla sólo la emborrona)
    if fine.abs() * w as f32 <= 2.0 || fine.abs() > MAX_SLOPE - 0.002 || score(fine) < 1.03 * score(0.0) {
        0.0
    } else {
        fine
    }
}

/// Gira la página para dejar horizontales las líneas.
fn straighten(gray: &[u8], w: usize, h: usize, slope: f32) -> Vec<u8> {
    let mut out = vec![255u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = original(x as f32, y as f32, slope, w, h);
            if px < 0.0 || py < 0.0 || px + 1.0 >= w as f32 || py + 1.0 >= h as f32 {
                continue;
            }
            let (ix, iy) = (px as usize, py as usize);
            let (fx, fy) = (px - ix as f32, py - iy as f32);
            let at = |x: usize, y: usize| gray[y * w + x] as f32;
            let v = (at(ix, iy) * (1.0 - fx) + at(ix + 1, iy) * fx) * (1.0 - fy) + (at(ix, iy + 1) * (1.0 - fx) + at(ix + 1, iy + 1) * fx) * fy;
            out[y * w + x] = v.round() as u8;
        }
    }
    out
}

/// La página al doble de tamaño, con interpolación cúbica para que los bordes no se emborronen.
pub fn double(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    // cada píxel nuevo cae a un cuarto de píxel de uno viejo (Catmull-Rom en 0,25)
    const K: [f32; 4] = [-0.0703125, 0.8671875, 0.2265625, -0.0234375];
    let at = |i: isize, len: usize| i.clamp(0, len as isize - 1) as usize;
    let mut wide = vec![0f32; 2 * w * h];
    for (row, out) in gray.chunks(w).zip(wide.chunks_mut(2 * w)) {
        for (x, o) in out.iter_mut().enumerate() {
            let (i, dir) = ((x / 2) as isize, if x % 2 == 0 { -1 } else { 1 });
            *o = (0..4).map(|k| K[k] * row[at(i + dir * (k as isize - 1), w)] as f32).sum();
        }
    }
    let mut out = vec![0u8; 4 * w * h];
    for (y, line) in out.chunks_mut(2 * w).enumerate() {
        let (i, dir) = ((y / 2) as isize, if y % 2 == 0 { -1 } else { 1 });
        let rows: [&[f32]; 4] = std::array::from_fn(|k| &wide[at(i + dir * (k as isize - 1), h) * 2 * w..][..2 * w]);
        for (x, o) in line.iter_mut().enumerate() {
            *o = (0..4).map(|k| K[k] * rows[k][x]).sum::<f32>().round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Realza los trazos finos de una página de letra pequeña, que no llegan a un píxel de ancho y quedan grises.
pub fn crisp(gray: &[u8], w: usize, h: usize, force: f32) -> Vec<u8> {
    sharpen_by(gray, w, h, force, 40.0)
}
