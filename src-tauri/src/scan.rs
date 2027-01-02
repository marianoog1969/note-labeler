//! Prepara las páginas escaneadas para el detector: aclara el papel, endereza el giro y aplana las líneas curvadas de una foto.
//!
//! Una página exportada por un programa de partituras tiene el papel blanco y las líneas horizontales: pasa tal cual.

/// Fracción de papel con grano a partir de la que la página se trata como un escaneo.
const GRAINY: f32 = 0.2;
/// Inclinación máxima que se corrige (unos 4 grados).
const MAX_SLOPE: f32 = 0.07;
/// Cuánto se afilan los trazos.
const FORCE: f32 = 3.5;
/// Cuánto se oscurecen los grises, para que no se corten los trazos finos que el escáner deja pálidos.
const INK: f32 = 60.0;
/// Lo mismo para buscar los huecos de las blancas.
const SOFT: f32 = 20.0;

/// Página lista para el detector, con su inclinación (píxeles que baja cada línea por píxel hacia la derecha).
pub struct Scan {
    pub gray: Vec<u8>,
    /// lo mismo con los grises sin oscurecer tanto: ahí no se cierran los huecos de las blancas
    pub open: Vec<u8>,
    pub slope: f32,
    /// lo que se curvan las líneas (papel combado, perspectiva), si se nota: lo que mide cada pasada sobre lo que dejó la anterior
    pub bend: Vec<Bend>,
    /// lo que se tumban las plicas (en una foto, además, no van paralelas): en el centro, y lo que cambia por píxel hacia la derecha
    lean: (f32, f32),
}

impl Scan {
    /// Punto de la página original que corresponde a (x, y) en la corregida.
    pub fn original(&self, x: f32, y: f32, w: usize, h: usize) -> (f32, f32) {
        let x = x + (y - h as f32 / 2.0) * (self.lean.0 + self.lean.1 * (x - w as f32 / 2.0));
        original(x, self.bend.iter().rev().fold(y, |y, b| y + b.at(x, y)), self.slope, w, h)
    }

    pub fn straight(&self) -> bool {
        self.slope == 0.0 && self.bend.is_empty() && self.lean == (0.0, 0.0)
    }
}

/// Un pentagrama encontrado en la página: primera línea, espacio, y de dónde a dónde va.
pub struct Lines {
    pub top: f32,
    pub sp: f32,
    pub x0: f32,
    pub x1: f32,
}

/// Devuelve la página corregida, o None si no hace falta tocar nada. `staves` busca los pentagramas de una página.
pub fn prepare(gray: &[u8], w: usize, h: usize, staves: &dyn Fn(&[u8]) -> Vec<Lines>) -> Option<Scan> {
    if w < 100 || h < 100 {
        return None;
    }
    let flat = whiten(gray, w, h);
    let page: &[u8] = flat.as_deref().unwrap_or(gray);
    // con una inclinación de partida (y, si las líneas quedan en gris claro, `pale`, oscureciéndolas para seguirlas): lo que se endereza, la página ya recta y los pentagramas que se ven en ella
    let level_by = |slope: f32, pale: bool| -> Option<(Scan, Option<Vec<u8>>, Vec<Lines>)> {
        let mut scan = Scan { gray: vec![], open: vec![], slope, bend: vec![], lean: (0.0, 0.0) };
        let mut level = (slope != 0.0).then(|| straighten(page, w, h, &|x, y| original(x, y, slope, w, h)));
        // (la segunda pasada afina lo que la primera, que sigue líneas muy torcidas, dejó a medias)
        for _ in 0..2 {
            let now = level.as_deref().unwrap_or(page);
            let Some(bend) = (if pale { Bend::find(&sharpen(now, w, h, INK), w, h) } else { Bend::find(now, w, h) }) else { break };
            scan.bend.push(bend);
            level = Some(straighten(page, w, h, &|x, y| scan.original(x, y, w, h)));
        }
        if scan.straight() && flat.is_none() {
            return None;
        }
        let found = staves(&sharpen(level.as_deref().unwrap_or(page), w, h, INK));
        Some((scan, level, found))
    };
    let (mut scan, mut level, mut found) = level_by(find_slope(page, w, h, false), false)?;
    // si no se ve ni un pentagrama, puede que lo negro de alrededor haya tapado la inclinación de las líneas, o que sean tan
    // finas que no se haya podido seguir su curva
    if found.is_empty() && flat.is_some() {
        let slope = find_slope(&sharpen(page, w, h, INK), w, h, true);
        if let Some(other) = level_by(slope, true).filter(|o| !o.2.is_empty()) {
            (scan, level, found) = other;
        }
    }
    // ya con los pentagramas a la vista, se sigue cada uno de punta a punta
    // (y otra vez: con las puntas ya más rectas se ven enteros)
    for _ in 0..2 {
        let Some(bend) = Bend::along(level.as_deref().unwrap_or(page), w, h, &found) else { break };
        scan.bend.push(bend);
        level = Some(straighten(page, w, h, &|x, y| scan.original(x, y, w, h)));
        found = staves(&sharpen(level.as_deref().unwrap_or(page), w, h, INK));
    }
    if let Some(lean) = find_lean(level.as_deref().unwrap_or(page), w, h, &found) {
        scan.lean = lean;
        level = Some(straighten(page, w, h, &|x, y| scan.original(x, y, w, h)));
    }
    let page: &[u8] = level.as_deref().unwrap_or(page);
    (scan.gray, scan.open) = (sharpen(page, w, h, INK), sharpen(page, w, h, SOFT));
    Some(scan)
}

/// Afila los trazos finos (plicas, palos de los sostenidos), que en un escaneo quedan en gris claro.
fn sharpen(gray: &[u8], w: usize, h: usize, ink: f32) -> Vec<u8> {
    sharpen_by(gray, w, h, FORCE, ink)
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
    // (el margen blanco que rodea la foto al ponerla en la hoja no es papel)
    let blank = gray.chunks(w).filter(|r| r.iter().all(|&v| v >= 250)).count();
    let sides = (0..w).filter(|x| gray.iter().skip(*x).step_by(w).all(|&v| v >= 250)).count();
    let clean = gray.iter().filter(|&&v| v >= 250).count() - (blank * w + sides * (h - blank));
    // (una foto con poca luz deja el papel bastante oscuro)
    let mid = gray.iter().filter(|&&v| (70..250).contains(&v)).count();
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
/// Con `thin` sólo cuenta lo que destaca sobre las filas de al lado, no una mancha.
fn find_slope(gray: &[u8], w: usize, h: usize, thin: bool) -> f32 {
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
    if thin {
        ink.chunks_mut(h).for_each(|col| stand_out(col, w));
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

/// Cuánto se tumban las plicas y las barras de compás: (en el centro de la página, lo que cambia por píxel hacia la derecha).
/// None si no se nota. Se sigue cada trazo fino que cruza al menos tres espacios de un pentagrama.
fn find_lean(gray: &[u8], w: usize, h: usize, staves: &[Lines]) -> Option<(f32, f32)> {
    let mut found: Vec<(f32, f32)> = Vec::new(); // (x desde el centro, inclinación)
    for s in staves {
        let sp = s.sp;
        let wide = (0.45 * sp).max(3.0) as usize;
        // filas entre líneas, donde un trazo vertical va suelto
        let rows: Vec<usize> = (0..4)
            .flat_map(|k| [0.35f32, 0.5, 0.65].map(|f| (s.top + (k as f32 + f) * sp) as usize))
            .filter(|&y| y < h)
            .collect();
        // centro del trazo fino que pasa a un píxel de x, con los grises
        let stroke = |x: f32, y: usize| -> Option<f32> {
            let ink = |x: usize| 255.0 - gray[y * w + x] as f32;
            let at = x.round() as usize;
            if at < wide + 1 || at + wide + 2 >= w { return None; }
            let peak = (at - 1..=at + 1).max_by(|&a, &b| ink(a).total_cmp(&ink(b)))?;
            if ink(peak) < 90.0 { return None; }
            let half = 0.4 * ink(peak);
            let a = (1..=wide).find(|&k| ink(peak - k) < half)?;
            let b = (1..=wide).find(|&k| ink(peak + k) < half)?;
            if a + b > wide + 1 { return None; }
            let (sum, m) = (peak - a..=peak + b).fold((0.0, 0.0), |(t, m), x| (t + ink(x), m + ink(x) * x as f32));
            Some(m / sum)
        };
        for part in [&rows[..rows.len().min(9)], &rows[rows.len().min(3)..]] {
            let Some(&first) = part.first().filter(|_| part.len() == 9) else { continue };
            let mut last = 0f32;
            for x in s.x0.max(0.0) as usize..(s.x1 as usize).min(w) {
                let Some(x0) = stroke(x as f32, first).filter(|&c| c > last + 1.5 && (c - x as f32).abs() <= 0.5) else { continue };
                let mut at = x0;
                let points: Vec<(f32, f32)> = part.iter().map_while(|&y| { at = stroke(at, y)?; Some((y as f32, at)) }).collect();
                if points.len() < part.len() { continue; }
                last = x0;
                let n = points.len() as f32;
                let (my, mx) = (points.iter().map(|p| p.0).sum::<f32>() / n, points.iter().map(|p| p.1).sum::<f32>() / n);
                let lean = points.iter().map(|p| (p.0 - my) * (p.1 - mx)).sum::<f32>() / points.iter().map(|p| (p.0 - my).powi(2)).sum::<f32>();
                // (el borde de una cabeza o de una clave se curva)
                if points.iter().all(|p| (p.1 - mx - lean * (p.0 - my)).abs() < 0.6) && lean.abs() < 0.15 {
                    found.push((mx - w as f32 / 2.0, lean));
                }
            }
        }
    }
    if found.len() < 12 {
        return None;
    }
    let median = |mut v: Vec<f32>| { v.sort_by(f32::total_cmp); v[v.len() / 2] };
    let step = (found.len() / 200).max(1);
    let some: Vec<(f32, f32)> = found.iter().copied().step_by(step).collect();
    let turns: Vec<f32> = some.iter().enumerate().flat_map(|(i, a)| some[i + 1..].iter().filter(move |b| (b.0 - a.0).abs() > 0.2 * w as f32).map(move |b| (b.1 - a.1) / (b.0 - a.0))).collect();
    let turn = if turns.len() < 20 { 0.0 } else { median(turns) };
    let lean = median(found.iter().map(|f| f.1 - turn * f.0).collect());
    let sp = staves.iter().map(|s| s.sp).sum::<f32>() / staves.len() as f32;
    // (un cuarto de píxel a lo largo de una plica no se nota, y enderezarlo sólo emborrona)
    let most = (lean.abs() + turn.abs() * w as f32 / 2.0) * 3.5 * sp;
    (most > 0.25).then_some((lean, turn))
}

/// Deja de cada fila lo que destaca sobre las de al lado.
fn stand_out(col: &mut [f32], w: usize) {
    let (h, around) = (col.len(), (w / 180).max(4));
    let mut sum = vec![0f32; h + 1];
    (0..h).for_each(|y| sum[y + 1] = sum[y] + col[y]);
    for (y, v) in col.iter_mut().enumerate() {
        let (a, b) = (y.saturating_sub(around), (y + around + 1).min(h));
        *v = (*v - 1.5 * (sum[b] - sum[a]) / (b - a) as f32).max(0.0);
    }
}

/// Columnas en que se mide la curva de las líneas.
const COLS: usize = 48;
/// Inclinación máxima de un tramo de línea curvada respecto al anterior.
const STEEP: f32 = 0.1;
/// Alturas en que se mide.
const ROWS: usize = 40;

/// Cuánto sube o baja cada zona de la página respecto a la columna central, en píxeles.
pub struct Bend {
    /// por filas
    d: Vec<f32>,
    cols: usize,
    rows: usize,
    w: f32,
    h: f32,
}

impl Bend {
    fn at(&self, x: f32, y: f32) -> f32 {
        let part = |v: f32, len: f32, n: usize| {
            // (más allá de la última medida sigue recta)
            let t = v / len * n as f32 - 0.5;
            let i = t.clamp(0.0, (n - 2) as f32) as usize;
            (i, i + 1, t - i as f32)
        };
        let ((c0, c1, fx), (r0, r1, fy)) = (part(x, self.w, self.cols), part(y, self.h, self.rows));
        let row = |r: usize| self.d[r * self.cols + c0] * (1.0 - fx) + self.d[r * self.cols + c1] * fx;
        row(r0) * (1.0 - fy) + row(r1) * fy
    }

    /// Sigue las líneas desde el centro hacia los lados: en cada columna, el perfil de tinta por filas tiene que encajar con el
    /// de las anteriores, un poco más arriba o más abajo. None si la página ya está plana.
    fn find(gray: &[u8], w: usize, h: usize) -> Option<Bend> {
        // tinta de cada fila en cada columna de medida; una línea del pentagrama la llena
        let mut ink = vec![0f32; COLS * h];
        for y in 0..h {
            for (x, &v) in gray[y * w..(y + 1) * w].iter().enumerate() {
                if v < 205 {
                    ink[x * COLS / w * h + y] += COLS as f32 / w as f32;
                }
            }
        }
        ink.iter_mut().for_each(|v| *v = (*v - 0.45).max(0.0));
        // (la mesa oscura de alrededor llena todas las filas y no dice nada: cuenta lo que destaca sobre las de al lado)
        ink.chunks_mut(h).for_each(|col| stand_out(col, w));
        let half = h / 18;
        let reach = STEEP * w as f32 / COLS as f32;
        let mut d = vec![0f32; ROWS * COLS];
        let mut trust = vec![0f32; ROWS * COLS];
        let sample = |c: usize, y: f32| -> f32 {
            if y < 0.0 || y + 1.0 >= h as f32 {
                return 0.0;
            }
            let (i, f) = (y as usize, y.fract());
            ink[c * h + i] * (1.0 - f) + ink[c * h + i + 1] * f
        };
        for r in 0..ROWS {
            let mid = (r as f32 + 0.5) / ROWS as f32 * h as f32;
            let (ya, len) = (mid as isize - half as isize, 2 * half + 1);
            let cut = |c: usize, off: f32| -> Vec<f32> { (0..len).map(|k| sample(c, (ya + k as isize) as f32 + off)).collect() };
            let power = |v: &[f32]| v.iter().map(|a| a * a).sum::<f32>();
            let Some(start) = (0..COLS / 2).flat_map(|k| [COLS / 2 + k, COLS / 2 - k]).filter(|&c| c < COLS && c.abs_diff(COLS / 2) <= COLS / 4).find(|&c| power(&cut(c, 0.0)) >= 1.0) else { continue };
            let first = cut(start, 0.0);
            trust[r * COLS + start] = 1.0;
            for dir in [1isize, -1] {
                let (mut model, mut last, mut speed) = (first.clone(), 0f32, 0f32);
                let mut c = start as isize + dir;
                while c >= 0 && (c as usize) < COLS {
                    let at = c as usize;
                    let fit = |off: f32| -> f32 {
                        let v = cut(at, off);
                        let cross: f32 = v.iter().zip(&model).map(|(a, b)| a * b).sum();
                        cross / (power(&v) * power(&model)).sqrt().max(1e-3)
                    };
                    let steps = (reach * 4.0).ceil() as i32;
                    let guess = last + speed;
                    let (off, best) = (-steps..=steps).map(|k| guess + k as f32 * 0.25).map(|o| (o, fit(o) - 0.02 * (o - guess).abs() / reach)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((guess, 0.0));
                    if best >= 0.45 {
                        speed = 0.6 * speed + 0.4 * (off - last);
                        last = off;
                        trust[r * COLS + at] = best;
                        for (m, v) in model.iter_mut().zip(cut(at, off)) {
                            *m = 0.75 * *m + 0.25 * v;
                        }
                    } else {
                        // (donde no se ve la línea sigue como iba)
                        last += speed;
                        speed *= 0.8;
                    }
                    d[r * COLS + at] = last;
                    c += dir;
                }
            }
        }
        // cada altura toma la curva de las de alrededor que se han podido seguir, y luego se alisa a lo ancho
        let mut even = vec![0f32; ROWS * COLS];
        for c in 0..COLS {
            for r in 0..ROWS {
                let (mut sum, mut weight) = (0f32, 1e-6f32);
                for q in 0..ROWS {
                    let far = r.abs_diff(q) as f32;
                    let k = trust[q * COLS + c].powi(2) * ((-far * far / 4.5).exp() + 0.001 / (1.0 + far * far));
                    sum += k * d[q * COLS + c];
                    weight += k;
                }
                even[r * COLS + c] = sum / weight;
            }
        }
        for row in even.chunks_mut(COLS) {
            for _ in 0..6 {
                let old = row.to_vec();
                for c in 1..COLS - 1 {
                    row[c] = (old[c - 1] + 2.0 * old[c] + old[c + 1]) / 4.0;
                }
            }
            let mid = row[COLS / 2];
            row.iter_mut().for_each(|v| *v -= mid);
        }
        let bend = Bend { d: even, cols: COLS, rows: ROWS, w: w as f32, h: h as f32 };
        // ¿junta la tinta en menos filas?
        let score = |curved: bool| -> f64 {
            let mut rows = vec![0f32; h];
            for c in 0..COLS {
                let x = (c as f32 + 0.5) / COLS as f32 * w as f32;
                for (y, row) in rows.iter_mut().enumerate() {
                    *row += sample(c, y as f32 + if curved { bend.at(x, y as f32) } else { 0.0 });
                }
            }
            rows.iter().map(|&v| (v as f64) * (v as f64)).sum()
        };
        (score(true) > 1.05 * score(false)).then_some(bend)
    }

    /// Sigue las cinco líneas de cada pentagrama desde su centro hasta donde acaban, también más allá de lo que se había visto.
    fn along(gray: &[u8], w: usize, h: usize, staves: &[Lines]) -> Option<Bend> {
        const FINE: usize = 2 * COLS;
        let side = w as f32 / FINE as f32;
        let ink = |x: usize, y: f32| -> f32 {
            if y < 0.0 || y + 1.0 >= h as f32 {
                return 0.0;
            }
            let (i, f) = (y as usize, y.fract());
            255.0 - gray[i * w + x] as f32 * (1.0 - f) - gray[(i + 1) * w + x] as f32 * f
        };
        // cuánto más oscuras son las líneas que el centro de los espacios, si van `off` más abajo y bajan `tilt` de lado a lado
        let comb = |s: &Lines, c: usize, off: f32, tilt: f32| -> f32 {
            let (a, b) = ((c as f32 * side) as usize, (((c + 1) as f32 * side) as usize).min(w));
            let row = |y: f32| (a..b).map(|x| ink(x, y + tilt * ((x as f32 + 0.5) / side - c as f32 - 0.5))).sum::<f32>() / (b - a).max(1) as f32;
            // (la mediana: una barra o unas cabezas pueden tapar dos de las cinco)
            let gaps: Vec<f32> = (0..6).map(|k| row(s.top + (k as f32 - 0.5) * s.sp + off)).collect();
            let mut v: Vec<f32> = (0..5).map(|k| row(s.top + k as f32 * s.sp + off) - (gaps[k] + gaps[k + 1]) / 2.0).collect();
            v.sort_by(f32::total_cmp);
            v[2]
        };
        let mut curves: Vec<(f32, Vec<f32>)> = Vec::new();
        for s in staves {
            let mut d = vec![0f32; FINE];
            let mid = (((s.x0 + s.x1) / 2.0 / side) as usize).min(FINE - 1);
            let usual = {
                let mut v: Vec<f32> = ((s.x0 / side) as usize + 1..(s.x1 / side) as usize).map(|c| comb(s, c, 0.0, 0.0)).collect();
                v.sort_by(f32::total_cmp);
                v.get(v.len() * 3 / 4).copied().unwrap_or(0.0)
            };
            if usual < 20.0 {
                continue;
            }
            for dir in [1isize, -1] {
                let (mut last, mut speed, mut lost) = (0f32, 0f32, 0);
                let mut c = mid as isize;
                while c >= 0 && (c as usize) < FINE {
                    // (donde ya se veía el pentagrama está casi plano; más allá sigue la curva que lleve)
                    let known = (c as f32 + 0.5) * side > s.x0 && (c as f32 + 0.5) * side < s.x1;
                    let guess = last + speed;
                    let rest = if known { 0.0 } else { guess };
                    let (off, best) = (-8..=8).map(|k| guess + k as f32 * 0.25).map(|o| (o, comb(s, c as usize, o, dir as f32 * (o - last)) - usual * (0.1 * (o - guess).abs() + 0.04 * (o - rest).abs()))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((guess, 0.0));
                    if lost < 4 && best >= 0.35 * usual {
                        speed = 0.6 * speed + 0.4 * (off - last);
                        last = off;
                        lost = 0;
                    } else if known {
                        (last, speed) = (0.6 * last, 0.0);
                    } else {
                        lost += 1;
                        last += speed;
                        speed *= 0.8;
                    }
                    d[c as usize] = last;
                    c += dir;
                }
            }
            for _ in 0..6 {
                let old = d.clone();
                for c in 1..FINE - 1 {
                    d[c] = (old[c - 1] + 2.0 * old[c] + old[c + 1]) / 4.0;
                }
            }
            // (menos de medio píxel no molesta)
            d.iter_mut().for_each(|v| *v -= v.clamp(-0.4, 0.4));
            curves.push((s.top + 2.0 * s.sp, d));
        }
        curves.sort_by(|a, b| a.0.total_cmp(&b.0));
        if curves.iter().flat_map(|c| &c.1).all(|d| d.abs() < 0.6) {
            return None;
        }
        // entre dos pentagramas, la curva pasa poco a poco de la de uno a la del otro
        let rows = 2 * ROWS;
        let mut d = vec![0f32; rows * FINE];
        for (r, line) in d.chunks_mut(FINE).enumerate() {
            let y = (r as f32 + 0.5) / rows as f32 * h as f32;
            let i = curves.partition_point(|c| c.0 < y);
            let (a, b) = (&curves[i.saturating_sub(1)], &curves[i.min(curves.len() - 1)]);
            let k = if b.0 > a.0 { ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
            for (c, v) in line.iter_mut().enumerate() {
                *v = a.1[c] * (1.0 - k) + b.1[c] * k;
            }
        }
        Some(Bend { d, cols: FINE, rows, w: w as f32, h: h as f32 })
    }
}

/// Endereza la página: `from` dice de qué punto sale cada uno. (Cambia poco a poco: se calcula cada pocos píxeles y se reparte.)
fn straighten(gray: &[u8], w: usize, h: usize, from: &dyn Fn(f32, f32) -> (f32, f32)) -> Vec<u8> {
    const CELL: usize = 8;
    let cols = w / CELL + 2;
    let line = |r: usize| -> Vec<(f32, f32)> { (0..cols).map(|c| from((c * CELL) as f32, (r * CELL) as f32)).collect() };
    let mut out = vec![255u8; w * h];
    let (mut above, mut below) = (line(0), line(1));
    for y in 0..h {
        if y > 0 && y % CELL == 0 {
            above = std::mem::replace(&mut below, line(y / CELL + 1));
        }
        let t = (y % CELL) as f32 / CELL as f32;
        let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        for x in 0..w {
            let (c, s) = (x / CELL, (x % CELL) as f32 / CELL as f32);
            let (px, py) = mix(mix(above[c], above[c + 1], s), mix(below[c], below[c + 1], s), t);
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

/// Espacio entre líneas de la página (lo que separa cinco trazos seguidos de una columna), sin buscar aún los pentagramas.
fn space_of(ink: &[bool], w: usize, h: usize) -> Option<f32> {
    let mut hits = [0usize; 80];
    for x in (0..w).step_by(3) {
        let mids: Vec<usize> = strokes(h, &|y| ink[y * w + x]).iter().filter(|r| r.1 - r.0 < 12).map(|r| r.0 + r.1).collect();
        for m in mids.windows(5) {
            let steps = [m[1] - m[0], m[2] - m[1], m[3] - m[2], m[4] - m[3]];
            let (lo, hi) = (steps.iter().min()?, steps.iter().max()?);
            let sp = (m[4] - m[0] + 4) / 8;
            if hi - lo <= 4 + sp / 6 && (6..80).contains(&sp) {
                hits[sp] += 1;
            }
        }
    }
    let (sp, n) = (1..79).map(|d| (d, hits[d - 1] + hits[d] + hits[d + 1])).max_by_key(|p| p.1)?;
    let mean = (sp - 1..=sp + 1).map(|d| d * hits[d]).sum::<usize>() as f32 / n.max(1) as f32;
    (n >= 40).then_some(mean)
}

/// Tramos seguidos (desde, hasta sin incluir) donde se cumple `on`.
fn strokes(len: usize, on: &dyn Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = None;
    for i in 0..=len {
        match (from, i < len && on(i)) {
            (None, true) => from = Some(i),
            (Some(a), false) => {
                out.push((a, i));
                from = None;
            }
            _ => {}
        }
    }
    out
}

/// Completa las cinco líneas de cada pentagrama: se sigue de columna en columna y se pinta lo que falta, si el corte es corto.
fn join_lines(ink: &mut [bool], out: &mut [u8], w: usize, h: usize, sp: f32) {
    // (última columna, primera línea y espacio de cada columna en que se ven las cinco)
    let mut tracks: Vec<Vec<(usize, f32, f32)>> = Vec::new();
    for x in (0..w).step_by(2) {
        let runs = strokes(h, &|y| ink[y * w + x]);
        let mids: Vec<f32> = runs.iter().filter(|r| (r.1 - r.0) as f32 <= 0.35 * sp).map(|r| (r.0 + r.1 - 1) as f32 / 2.0).collect();
        for m in mids.windows(5) {
            let own = (m[4] - m[0]) / 4.0;
            if (own - sp).abs() > 0.06 * sp || m.windows(2).any(|p| (p[1] - p[0] - own).abs() > 0.12 * sp) {
                continue;
            }
            let near = |t: &&mut Vec<(usize, f32, f32)>| {
                let last = t[t.len() - 1];
                (last.1 - m[0]).abs() <= 0.15 * sp + 0.02 * (x - last.0) as f32 && ((x - last.0) as f32) < 12.0 * sp
            };
            match tracks.iter_mut().filter(near).max_by_key(|t| t.len()) {
                Some(t) => t.push((x, m[0], own)),
                None => tracks.push(vec![(x, m[0], own)]),
            }
        }
    }
    for t in tracks.iter().filter(|t| t.len() >= 20 && (t[t.len() - 1].0 - t[0].0) as f32 >= 8.0 * sp) {
        // la mediana de nueve columnas quita los saltos
        let calm: Vec<(usize, f32, f32)> = (0..t.len())
            .map(|i| {
                let near = &t[i.saturating_sub(4)..(i + 5).min(t.len())];
                let mid = |f: &dyn Fn(&(usize, f32, f32)) -> f32| {
                    let mut v: Vec<f32> = near.iter().map(f).collect();
                    v.sort_by(|a, b| a.total_cmp(b));
                    v[v.len() / 2]
                };
                (t[i].0, mid(&|p| p.1), mid(&|p| p.2))
            })
            .collect();
        for line in 0..5 {
            // altura de la línea en cada columna y si se ve
            let mut path: Vec<(usize, usize, bool)> = Vec::new();
            for p in calm.windows(2) {
                for x in p[0].0..p[1].0 {
                    let part = (x - p[0].0) as f32 / (p[1].0 - p[0].0) as f32;
                    let at = |q: &(usize, f32, f32)| q.1 + line as f32 * q.2;
                    let y = (at(&p[0]) * (1.0 - part) + at(&p[1]) * part).round() as usize;
                    path.push((x, y.min(h - 2).max(1), (y.saturating_sub(1)..=y + 1).any(|y| y < h && ink[y * w + x])));
                }
            }
            // (se repasa entera: a trozos es tan fina que salta de una fila a otra)
            for (a, b) in strokes(path.len(), &|i| !path[i].2) {
                if (b - a) as f32 <= 1.5 * sp {
                    path[a..b].iter_mut().for_each(|p| p.2 = true);
                }
            }
            for &(x, y, _) in path.iter().filter(|p| p.2) {
                for y in y..=y + (sp > 16.0) as usize {
                    (ink[y * w + x], out[y * w + x]) = (true, 0);
                }
            }
        }
    }
}

/// Repasa las plicas y las barras de compás: sus trozos van algo corridos unos de otros y ninguna columna las recorre enteras.
fn join_stems(ink: &[bool], out: &mut [u8], w: usize, h: usize, sp: f32, thin: usize) {
    // tinta de la columna y sus dos vecinas, y si es un trazo fino
    let near = |x: usize, y: usize| (x - 1..=x + 1).any(|x| ink[y * w + x]);
    let slim = |x: usize, y: usize| {
        let Some(x) = [x, x - 1, x + 1].into_iter().find(|&x| ink[y * w + x]) else { return false };
        let l = (1..=x.min(thin + 1)).take_while(|&k| ink[y * w + x - k]).count();
        l + 1 + (1..=thin + 1).take_while(|&k| x + k < w && ink[y * w + x + k]).count() <= thin
    };
    // (columna, desde, hasta, filas con tinta en la propia columna)
    let mut found: Vec<(usize, usize, usize, usize)> = Vec::new();
    for x in 1..w - 1 {
        let runs: Vec<(usize, usize)> = strokes(h, &|y| near(x, y));
        let mut i = 0;
        while i < runs.len() {
            let mut j = i;
            while j + 1 < runs.len() && (runs[j + 1].0 - runs[j].1) as f32 <= 0.5 * sp {
                j += 1;
            }
            let mut own = &runs[i..=j];
            i = j + 1;
            // (una línea del pentagrama cerca de la punta no es parte de la plica)
            let line = |r: &(usize, usize)| ((r.1 - r.0) as f32) < 0.25 * sp;
            while own.len() > 1 && line(&own[0]) { own = &own[1..]; }
            while own.len() > 1 && line(&own[own.len() - 1]) { own = &own[..own.len() - 1]; }
            let (a, b) = (own[0].0, own[own.len() - 1].1);
            let full: usize = own.iter().map(|r| r.1 - r.0).sum();
            let fine = (a..b).filter(|&y| slim(x, y)).count();
            if (b - a) as f32 >= 2.0 * sp && full * 10 >= (b - a) * 7 && fine as f32 >= 0.5 * sp && fine * 10 >= (b - a) * 2 {
                found.push((x, a, b, (a..b).filter(|&y| ink[y * w + x]).count()));
            }
        }
    }
    // de varias columnas seguidas, la que más tinta tiene
    for &(x, a, b, own) in &found {
        let beaten = found.iter().any(|o| o.0 != x && o.0.abs_diff(x) <= 3 && o.1 < b && o.2 > a && (o.3, o.0) > (own, x));
        if !beaten {
            for y in a..b {
                (out[y * w + x], out[y * w + x + 1]) = (0, 0);
            }
        }
    }
}

/// La barra de unión que se queda corta: se alarga hasta la plica que tiene al lado.
fn join_beams(out: &mut [u8], w: usize, h: usize, sp: f32) {
    let ink: Vec<bool> = out.iter().map(|&v| v < 160).collect();
    let gap = (0.3 * sp).max(2.0) as usize;
    // alto de la tinta en una columna, a partir de una fila
    let tall = |x: usize, y: usize| {
        let up = (1..=y).take_while(|&k| ink[(y - k) * w + x]).count();
        (up + 1 + (y + 1..h).take_while(|&k| ink[k * w + x]).count()) as f32 / sp
    };
    let beam = |r: (usize, usize), x: usize, y: usize| (r.1 - r.0) as f32 > 1.4 * sp && (0.25..0.9).contains(&tall(x, y));
    let stem = |r: (usize, usize), y: usize| ((r.1 - r.0) as f32) < 0.35 * sp && tall((r.0 + r.1) / 2, y) > 1.8;
    for y in 0..h {
        for p in strokes(w, &|x| ink[y * w + x]).windows(2) {
            let (a, b) = (p[0], p[1]);
            if b.0 - a.1 <= gap && (beam(a, a.1.saturating_sub(3), y) && stem(b, y) || stem(a, y) && beam(b, (b.0 + 2).min(w - 1), y)) {
                out[y * w + a.1..y * w + b.0].fill(0);
            }
        }
    }
}

/// Música impresa con tipos sueltos (libros antiguos): las líneas, las barras y las plicas están hechas de trozos que no llegan
/// a tocarse. Une los trozos, o devuelve None si la página no es así.
pub fn mend(gray: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if w < 100 || h < 100 {
        return None;
    }
    let flat = whiten(gray, w, h);
    let page: &[u8] = flat.as_deref().unwrap_or(gray);
    let mut ink: Vec<bool> = page.iter().map(|&v| v < 160).collect();
    let sp = space_of(&ink, w, h)?;
    let mut out = page.to_vec();
    // a lo ancho: cortes entre dos trozos largos de línea o de barra
    let (gap, long) = ((0.3 * sp).max(2.0) as usize, (0.6 * sp) as usize);
    let (mut cuts, mut length) = (0usize, 0usize);
    let mut fill = Vec::new();
    for y in 0..h {
        let runs = strokes(w, &|x| ink[y * w + x]);
        length += runs.iter().map(|r| r.1 - r.0).filter(|&l| l as f32 > 3.0 * sp).sum::<usize>();
        for p in runs.windows(2) {
            let (a, b) = (p[0], p[1]);
            if b.0 - a.1 <= gap && a.1 - a.0 >= long && b.1 - b.0 >= long {
                // (sólo cuenta si el corte es blanco de verdad: una línea pálida o que cambia de fila no está cortada)
                let white = (a.1..b.0).any(|x| (y.saturating_sub(1)..=(y + 1).min(h - 1)).all(|r| page[r * w + x] > 200));
                cuts += (white && (a.1 - a.0).min(b.1 - b.0) as f32 > 1.5 * sp) as usize;
                fill.extend((a.1..b.0).map(|x| y * w + x));
            }
        }
    }
    if cuts < 20 || (cuts as f32) * 100.0 * sp < 2.6 * length as f32 {
        return None;
    }
    for i in fill {
        (ink[i], out[i]) = (true, 0);
    }
    join_lines(&mut ink, &mut out, w, h, sp);
    // a lo alto: una plica fina y lo que sigue por arriba o por abajo, sea otro trozo, la cabeza o la barra
    let (gap, thin) = ((0.5 * sp) as usize, (0.28 * sp).max(3.0) as usize);
    let width = |x: usize, y: usize| {
        let l = (1..=x.min(thin + 1)).take_while(|&k| ink[y * w + x - k]).count();
        l + 1 + (1..=thin + 1).take_while(|&k| x + k < w && ink[y * w + x + k]).count()
    };
    let mut fill = Vec::new();
    for x in 0..w {
        let runs = strokes(h, &|y| ink[y * w + x]);
        for p in runs.windows(2) {
            let (a, b) = (p[0], p[1]);
            if b.0 - a.1 > gap || a.1 - a.0 < 2 || b.1 - b.0 < 2 {
                continue;
            }
            // filas finas seguidas desde el corte
            let up = (0..a.1 - a.0).take_while(|&k| width(x, a.1 - 1 - k) <= thin).count() as f32;
            let down = (0..b.1 - b.0).take_while(|&k| width(x, b.0 + k) <= thin).count() as f32;
            let tall = |r: (usize, usize)| (r.1 - r.0) as f32 >= 0.3 * sp;
            if up >= 0.3 * sp && tall(b) || down >= 0.3 * sp && tall(a) {
                fill.extend((a.1..b.0).map(|y| y * w + x));
            }
        }
    }
    for i in fill {
        (ink[i], out[i]) = (true, 0);
    }
    join_stems(&ink, &mut out, w, h, sp, thin);
    join_beams(&mut out, w, h, sp);
    // (el borde gris de cada trozo, junto a lo que se ha pintado, dejaría otra vez un corte de un píxel)
    out.iter_mut().filter(|v| **v < 160).for_each(|v| *v /= 2);
    Some(out)
}
