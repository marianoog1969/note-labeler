//! Las indicaciones de pedal del piano, «Ped.» y su asterisco. Donde caen encima de una plica o de una barra, sus trazos
//! parecían corchetes, puntillos o cabezas: se buscan por su dibujo y se borran antes de leer las notas.

/// Casillas por espacio del pentagrama en los dibujos.
const GRID: f32 = 8.0;

/// «Ped.» y el asterisco de las tipografías más usadas ('#' = tinta), sacados de sus tipos (licencia OFL).
const SHAPES: [&[&str]; 6] = [
    // Bravura, «Ped.»
    &[
        ".....########....................",
        "...##...#...##...................",
        "..#....##....##..###.............",
        ".#.....#.....###....###..........",
        "##....##..#..###......###........",
        "##....###..#####........###......",
        "##..#.####..###..........###.....",
        "#####..####...............##.....",
        ".###....###.....####...##.###....",
        ".........##.....#..##..#...##....",
        ".........##....##..##.##...##....",
        ".........#.....##.##..##...##....",
        ".........#.....##.#...##...###...",
        ".......####....###....##...##....",
        "......######...##....###...##....",
        "....###...########..####...##.##.",
        "...####...####..#####..##.##..###",
        "...###.....##....###....###...##.",
    ],
    // Bravura, asterisco
    &[
        "......##.......",
        "......###......",
        "..###.##..###..",
        "..###..#..###..",
        "..###..#.###...",
        ".....####......",
        "###..#..#..####",
        "######..#######",
        ".#...####...##.",
        "....#..#.#.....",
        "..###..#..###..",
        "..###.##..###..",
        "..##..###.##...",
        "......###......",
        "......##.......",
    ],
    // Emmentaler, «Ped.»
    &[
        ".....######...............",
        "...#.......#..............",
        "..#...#.....#..###........",
        ".#....#.....#.....##......",
        "##....#..#.##......##.....",
        "#...###...###.......##....",
        "##.#..##...#.........##...",
        "####..###.....###....###..",
        ".##....###...#..#...#..##.",
        "........##...#..#..#...##.",
        "........#....#.#...#...###",
        ".............##...##...###",
        "......###....##....#...###",
        ".....##.#######...###..##.",
        "....##...###..####..#..##.",
        "...##....#....##....####..",
    ],
    // Emmentaler, asterisco
    &[
        ".....##......",
        "..##.###.#...",
        ".###.##.###..",
        "..##..#.###..",
        "....####.....",
        "###.##.#..###",
        "#####..######",
        ".#..####...#.",
        "..###.#.###..",
        ".###..#.###..",
        "..##.######..",
        ".....###.....",
        "......#......",
    ],
    // MuseJazz, «Ped.»
    &[
        "..#####...........................",
        ".#######..........................",
        ".########.........................",
        "#########.........................",
        "#########...............##........",
        "###...###......###....#######.....",
        "###....##....#####...########.....",
        "###....##...######...#########....",
        "###...###..######...##########....",
        "###..####..#####....####...###....",
        "#########..###......###.....##....",
        ".########..##..###..###.....##....",
        ".#######...#######...##......#....",
        ".#######...#######...##......#....",
        ".######....#######...##......#....",
        ".####......#####.....###....##....",
        ".###.......###.......#########....",
        ".###.......########..#########....",
        "..##.......########..#########.##.",
        "..##.......########..########.####",
        "..##........#######..########.####",
        "..............................###.",
        "..............................##..",
    ],
    // MuseJazz, asterisco
    &[
        "......#......",
        "......##.....",
        "......##.....",
        "......##...##",
        ".###..##...##",
        "########..###",
        "########.###.",
        ".##########..",
        "...########..",
        "....######...",
        "....#######..",
        "..##########.",
        ".############",
        ".####.#######",
        "###...##..###",
        "......##..##.",
        "......##.....",
        "......#......",
        "......#......",
    ],
];

/// Lo que se borra de la página: 1 en los píxeles de una indicación de pedal. `bands` son las franjas donde se busca, cada una con
/// el espacio de su pentagrama: (arriba, abajo, espacio).
pub fn marks(bin: &[u8], w: usize, h: usize, bands: &[(f32, f32, f32)]) -> Option<Vec<u8>> {
    let mut out: Option<Vec<u8>> = None;
    // (los trazos finos pueden caer un píxel al lado)
    let mut wide = bin.to_vec();
    for y in 1..h - 1 {
        for p in y * w + 1..(y + 1) * w - 1 {
            wide[p] = bin[p] | bin[p - 1] | bin[p + 1] | bin[p - w] | bin[p + w];
        }
    }
    // (el asterisco solo se parece a un acorde de terceras: vale el que pisa una «P»)
    let mut found: Vec<(f32, f32, f32)> = Vec::new();
    for (star, shape) in [false, true].into_iter().flat_map(|star| SHAPES.iter().skip(star as usize).step_by(2).map(move |s| (star, s))) {
        if star && found.is_empty() {
            break;
        }
        let (cols, rows) = (shape[0].len(), shape.len());
        let ink = |c: isize, r: isize| c >= 0 && r >= 0 && (c as usize) < cols && (r as usize) < rows && shape[r as usize].as_bytes()[c as usize] == b'#';
        let cells = || (0..rows as isize).flat_map(|r| (0..cols as isize).map(move |c| (c, r)));
        // (salteadas, para descartar pronto un sitio que no lo es)
        let mix = |v: Vec<(isize, isize)>| -> Vec<(isize, isize)> { (0..7).flat_map(|k| v.iter().copied().skip(k).step_by(7)).collect() };
        let dark = mix(cells().filter(|&(c, r)| ink(c, r)).collect());
        let light = mix(cells().filter(|&(c, r)| !(-1..=1).any(|i| (-1..=1).any(|j| ink(c + i, r + j)))).collect());
        for (i, &(top, bottom, sp)) in bands.iter().enumerate() {
            let cell = sp / GRID;
            let at = |x0: f32, y0: f32, (c, r): (isize, isize)| ((x0 + (c as f32 + 0.5) * cell) as usize, (y0 + (r as f32 + 0.5) * cell) as usize);
            let (dx, dy) = (cols as f32 * cell, rows as f32 * cell);
            let fits = |x0: f32, y0: f32, slack: f32| -> Option<f32> {
                let (most, mut miss) = (((0.05 + slack) * dark.len() as f32) as usize, 0);
                for (k, &p) in dark.iter().enumerate() {
                    let (x, y) = at(x0, y0, p);
                    if wide[y * w + x] == 0 {
                        miss += 1;
                        if miss > most || miss > 2 + k / 4 { return None; }
                    }
                }
                let (most, mut full) = ((0.35 * light.len() as f32) as usize, 0);
                for &p in &light {
                    let (x, y) = at(x0, y0, p);
                    if bin[y * w + x] == 1 {
                        full += 1;
                        if full > most { return None; }
                    }
                }
                let (miss, full) = (miss as f32 / dark.len() as f32, full as f32 / light.len().max(1) as f32);
                // (con mucha tinta de más, como la de un acorde debajo, no le puede faltar ninguna: un puñado de fusas se le parece)
                (star || slack > 0.0 || full <= 0.25 || miss <= 0.015).then_some(miss + 0.3 * full)
            };
            let step = cell.max(1.0);
            // (lo que ya se ha mirado con el pentagrama de arriba, no)
            let seen = bands[..i].iter().filter(|b| (b.2 - sp).abs() < 0.02 * sp).map(|b| b.1 - dy).fold(1.0, f32::max);
            let mut y = top.max(seen);
            while y + dy + 2.0 < bottom.min(h as f32) {
                // (nunca va dentro de un pentagrama; `bands` empieza 7 espacios encima de él y acaba 8 debajo)
                if bands.iter().any(|b| y + dy > b.0 + 7.5 * b.2 && y < b.1 - 8.5 * b.2) {
                    y += step;
                    continue;
                }
                let mut x = 1.0;
                while x + dx + 2.0 < w as f32 {
                    let known = !star && found.iter().any(|&(fx, fy, _)| (x - fx).abs() < sp && (y - fy).abs() < sp);
                    if !known && (!star || found.iter().any(|&(fx, fy, fs)| fs == sp && (x - fx).abs() < 1.2 * sp && (y - fy).abs() < 1.2 * sp)) && fits(x, y, 0.1).is_some() {
                        let near = || (-3..=3).flat_map(|i| (-3..=3).map(move |j| (i as f32 * 0.5 * step, j as f32 * 0.5 * step)));
                        let best = near().filter(|d| x + d.0 >= 1.0 && y + d.1 >= 1.0 && x + d.0 + dx + 1.0 < w as f32 && y + d.1 + dy + 1.0 < h as f32).filter_map(|d| fits(x + d.0, y + d.1, 0.0).map(|q| (q, x + d.0, y + d.1))).min_by(|a, b| a.0.total_cmp(&b.0));
                        if let Some((_, x0, y0)) = best {
                            if !star { found.push((x0, y0, sp)); }
                            wipe(bin, w, h, (x0, y0, dx, dy), sp, &|c, r| (-1..=1).any(|i| ink(c + i, r)) || (-1..=1).any(|j| ink(c, r + j)), out.get_or_insert_with(|| vec![0; w * h]));
                            x += dx / 2.0;
                        }
                    }
                    x += step;
                }
                y += step;
            }
        }
    }
    out
}

/// Marca la tinta de una indicación, salvo la de lo que pasa por ella: una plica, una barra o una línea, que salen fuera de su
/// caja, y una cabeza, más gruesa que cualquier trazo suyo.
fn wipe(bin: &[u8], w: usize, h: usize, (x0, y0, dx, dy): (f32, f32, f32, f32), sp: f32, ink: &dyn Fn(isize, isize) -> bool, out: &mut [u8]) {
    let cell = sp / GRID;
    let out_of = (0.7 * sp) as usize;
    let on = |x: usize, y: usize| x < w && y < h && bin[y * w + x] == 1;
    let (xa, xb, ya, yb) = (x0 as usize, (x0 + dx).ceil() as usize, y0 as usize, (y0 + dy).ceil() as usize);
    // donde cabe el óvalo de una cabeza, hay una cabeza
    let (rx, ry) = (0.45 * sp, 0.36 * sp);
    let oval: Vec<(isize, isize)> = (-(ry as isize)..=ry as isize)
        .flat_map(|j| (-(rx as isize)..=rx as isize).map(move |i| (i, j)))
        .filter(|&(i, j)| (i as f32 / rx).powi(2) + (j as f32 / ry).powi(2) <= 1.0)
        .collect();
    let m = rx as usize + 1;
    let (ox, oy, ow) = (xa.saturating_sub(m), ya.saturating_sub(m), xb + 2 * m + 1 - xa);
    let mut heads = vec![false; ow * (yb + 2 * m + 1 - ya)];
    for y in oy + m..=yb {
        for x in ox + m..=xb {
            if oval.iter().all(|&(i, j)| on((x as isize + i) as usize, (y as isize + j) as usize)) {
                // (con un píxel más, el borde que el óvalo no llega a cubrir)
                for &(i, j) in &oval {
                    for (di, dj) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (px, py) = ((x as isize + i + di - ox as isize) as usize, (y as isize + j + dj - oy as isize) as usize);
                        if let Some(v) = heads.get_mut(py * ow + px) { *v = true; }
                    }
                }
            }
        }
    }
    let (mut marked, mut own) = (Vec::new(), 0usize);
    for y in ya..=yb.min(h - 1) {
        for x in xa..=xb.min(w - 1) {
            if !on(x, y) || !ink(((x as f32 + 0.5 - x0) / cell).floor() as isize, ((y as f32 + 0.5 - y0) / cell).floor() as isize) {
                continue;
            }
            let up = (1..=y).take_while(|&k| on(x, y - k)).count();
            let down = (1..h).take_while(|&k| on(x, y + k)).count();
            let left = (1..=x).take_while(|&k| on(x - k, y)).count();
            let right = (1..w).take_while(|&k| on(x + k, y)).count();
            let stem = y + down > yb + out_of || y < up + ya && ya - (y - up).min(ya) > out_of;
            let level = x + right > xb + out_of || x < left + xa && xa - (x - left).min(xa) > out_of;
            let head = heads[(y - oy) * ow + x - ox];
            own += 1;
            if !stem && !level && !head {
                marked.push(y * w + x);
            }
        }
    }
    // (si casi todo es de lo que pasa por ahí, no son letras: unas barras con sus plicas)
    if marked.len() * 10 >= own * 4 {
        marked.into_iter().for_each(|p| out[p] = 1);
    }
}
