//! Lo mínimo para usar los modelos pequeños de `flags` y `heads`: dos convoluciones y dos capas densas, sin dependencias.

/// Los pesos, en enteros de un byte con una escala por capa.
pub struct Model {
    first: Layer,
    second: Layer,
    hidden: Layer,
    last: Layer,
}

struct Layer {
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Model {
    /// `sizes` son los pesos y las salidas de cada capa.
    pub fn read(mut raw: &[u8], sizes: [(usize, usize); 4]) -> Model {
        fn float(raw: &mut &[u8]) -> f32 {
            let v = f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            *raw = &raw[4..];
            v
        }
        let [first, second, hidden, last] = sizes.map(|(n, bias)| {
            let scale = float(&mut raw);
            let weights = raw[..n].iter().map(|&v| v as i8 as f32 * scale).collect();
            raw = &raw[n..];
            Layer { weights, bias: (0..bias).map(|_| float(&mut raw)).collect() }
        });
        Model { first, second, hidden, last }
    }

    pub fn first(&self, x: &[f32], shape: (usize, usize, usize), size: usize, stride: usize) -> Vec<f32> {
        conv(x, shape, &self.first, size, stride)
    }

    pub fn second(&self, x: &[f32], shape: (usize, usize, usize), size: usize, stride: usize) -> Vec<f32> {
        conv(x, shape, &self.second, size, stride)
    }

    /// La probabilidad de cada respuesta.
    pub fn answer(&self, x: &[f32]) -> Vec<f32> {
        let x: Vec<f32> = dense(x, &self.hidden).into_iter().map(|v| v.max(0.0)).collect();
        let out = dense(&x, &self.last);
        let top = out.iter().copied().fold(f32::MIN, f32::max);
        let all: f32 = out.iter().map(|v| (v - top).exp()).sum();
        out.iter().map(|v| (v - top).exp() / all).collect()
    }
}

/// Convolución de `size` × `size` con un margen de uno, y lo negativo a cero.
fn conv(x: &[f32], (rows, cols, from): (usize, usize, usize), k: &Layer, size: usize, stride: usize) -> Vec<f32> {
    let to = k.bias.len();
    let (r2, c2) = ((rows + 2 - size) / stride + 1, (cols + 2 - size) / stride + 1);
    let mut out = vec![0f32; r2 * c2 * to];
    for r in 0..r2 {
        for c in 0..c2 {
            let cell = &mut out[(r * c2 + c) * to..][..to];
            cell.copy_from_slice(&k.bias);
            for i in 0..size {
                for j in 0..size {
                    let (y, z) = (r * stride + i, c * stride + j);
                    if y == 0 || z == 0 || y > rows || z > cols {
                        continue;
                    }
                    for q in 0..from {
                        let v = x[((y - 1) * cols + z - 1) * from + q];
                        if v != 0.0 {
                            let w = &k.weights[((i * size + j) * from + q) * to..][..to];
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
pub fn pool(x: &[f32], (rows, cols, n): (usize, usize, usize)) -> Vec<f32> {
    let at = |r: usize, c: usize, q: usize| x[(r * cols + c) * n + q];
    (0..rows / 2)
        .flat_map(|r| (0..cols / 2).flat_map(move |c| (0..n).map(move |q| (r, c, q))))
        .map(|(r, c, q)| at(2 * r, 2 * c, q).max(at(2 * r, 2 * c + 1, q)).max(at(2 * r + 1, 2 * c, q)).max(at(2 * r + 1, 2 * c + 1, q)))
        .collect()
}

fn dense(x: &[f32], k: &Layer) -> Vec<f32> {
    let mut out = k.bias.clone();
    for (v, w) in x.iter().zip(k.weights.chunks(k.bias.len())).filter(|(v, _)| **v != 0.0) {
        out.iter_mut().zip(w).for_each(|(o, w)| *o += v * w);
    }
    out
}
