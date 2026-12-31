//! Claves de sol y de fa de las ediciones antiguas, por el dibujo: la media de las de unas 800 líneas de ediciones de dominio público
//! (dos estilos de cada una), con cuatro casillas por espacio. Las reglas de `detect_clef_key` miden trazos sueltos, y en un escaneo la
//! clave se parte o se une a lo que tiene al lado.

const CELLS: usize = 4;
const ROWS: usize = 36;
const COLS: usize = 12;

/// (clave, tinta de cada casilla, de «a», blanco, a «z»), desde 2,5 espacios por encima del pentagrama.
#[rustfmt::skip]
const SHAPES: [(&str, [&[u8; COLS]; ROWS]); 4] = [
    ("treble", [
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaabccbaa", b"aaaaacfhfbaa", b"aaaabglmhcaa",
        b"aaaaempkhdaa", b"aaabjqmhgdba", b"aaadnoggjebb", b"aabgnhejkdab", b"aabgjeglicab", b"aacgjiprhbab",
        b"aabfnrwrdaab", b"abciswvibaab", b"abfmrrkcaaab", b"bgqwwpcbaaab", b"drzyskbaaaab", b"kxxokjdcbaab",
        b"nrlfikhgebab", b"toekqpoomfba", b"wiesqommqlcb", b"tejtjkhgmodb", b"leilegfdikca", b"niglegidilca",
        b"llghdgkfmjba", b"fkifdgmmkdaa", b"dfgeegkjebaa", b"cddddelgbaaa", b"cghgcejfbaaa", b"gnqmfdifbaaa",
        b"jtvrheifbaaa", b"ksupihidbaaa", b"gnqnkigbaaaa", b"dgijifcbaaaa", b"cbcdcbaaaaaa", b"bbbbaaaaaaaa",
    ]),
    ("treble", [
        b"aaaaaaaaabba", b"aaaaaaabccbb", b"aaaaaabfhgcb", b"aaaaabgmnjdb", b"aaaabfnrnjeb", b"aaaadjspiieb",
        b"aaabempjfjfc", b"aaabfmjfgmgb", b"baabfjgflnfb", b"aabbehhmplca", b"baabejpvshba", b"aaabfryyodaa",
        b"aabclvwqfaaa", b"aaclstpgbbbb", b"abkxxsmdbbba", b"bgvzrkmfddbb", b"bmvrfgojhfdc", b"cmofempnlkgd",
        b"esmcntqonqne", b"htieunlkiprg", b"hqhgqefhcjqh", b"djhfkddhdglg", b"cjkfjedjfimd", b"bgkhhedkjkib",
        b"bcijgeelmida", b"abcfgeejkeba", b"abdffediidba", b"adjmlhfiidba", b"bgottlgiicaa", b"bhossmhihcaa",
        b"bflppliiebaa", b"achjkiifcaaa", b"aaceffdbaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
    ]),
    ("bass", [
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
        b"aaaaaaaaaaaa", b"aabaabbbbaaa", b"bccbbcdcbbbb", b"cfeddfigccec", b"gmieelsmdfic", b"kpjgcjytglmc",
        b"mrrlddvwjklb", b"kqqlccrukdeb", b"gmmibdtuifhb", b"dhidahzyhlmc", b"bbbbcoytdjjb", b"bbbchssiabba",
        b"bbcgpskbaaaa", b"cdfnuodbaaaa", b"dfkqldaaaaaa", b"dhjgcabaaaaa", b"edcbbbbaaaaa", b"bbaaaaaaaaaa",
        b"bbaaaaaaaaaa", b"aaaaaaaaaabb", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
    ]),
    ("bass", [
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aabaaaaaaaba", b"bbbcdcbbaabb", b"ifdelngbcdbb",
        b"kgccjvpdioeb", b"pojdeuwjjndb", b"oolecnriefcb", b"qrnecotldfbb", b"mokcctynipeb", b"ghebexzkgndc",
        b"cddchtsfdecb", b"cccfqulcbcbb", b"cceowpebbbab", b"dfntpgcbbbab", b"ejljfcbbaabb", b"hgfedbbaaaab",
        b"dcccbaaaaaab", b"cbbaaaaaaaab", b"bbbaabbababb", b"bbbbbbbbbabb", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
        b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa", b"aaaaaaaaaaaa",
    ]),
];

/// La clave con que empieza un pentagrama (con `only`, la que se dice), cuánto se le parece (0 a 1), cuánto más que la otra, y la columna en que acaba.
pub fn opening(bin: &[u8], w: usize, h: usize, (x0, top, sp): (f32, f32, f32), only: Option<&str>) -> Option<(&'static str, f32, f32, f32)> {
    const WIDE: usize = 28;
    let cell = sp / CELLS as f32;
    let (left, up) = (x0 - sp, top - 2.5 * sp);
    if sp < 4.0 {
        return None;
    }
    let ink = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && bin[y as usize * w + x as usize] == 1;
    // (la línea que une los pentagramas, y lo que queda a su izquierda, no cuentan)
    let full = |x: isize| {
        let (a, b) = (top as isize, (top + 4.0 * sp) as isize);
        (a..=b).filter(|&y| ink(x, y)).count() as f32 >= 0.85 * (b + 1 - a) as f32
    };
    let from = (left as isize..=(x0 + 1.5 * sp) as isize).rev().find(|&x| full(x)).map_or(isize::MIN, |x| x + 2);
    let mut grid = vec![[0f32; WIDE]; ROWS];
    for (r, row) in grid.iter_mut().enumerate() {
        let (ya, yb) = ((up + r as f32 * cell).round() as isize, (up + (r + 1) as f32 * cell).round() as isize);
        for (c, v) in row.iter_mut().enumerate() {
            let (xa, xb) = ((left + c as f32 * cell).round() as isize, (left + (c + 1) as f32 * cell).round() as isize);
            let n = (ya..yb).map(|y| (xa.max(from)..xb).filter(|&x| ink(x, y)).count()).sum::<usize>();
            *v = n as f32 / ((yb - ya).max(1) * (xb - xa).max(1)) as f32;
        }
        // (sin las líneas del pentagrama: lo que tiene toda la fila)
        let mut sorted = row[4..].to_vec();
        sorted.sort_by(f32::total_cmp);
        let line = sorted[sorted.len() / 2];
        row.iter_mut().for_each(|v| *v = (*v - line).max(0.0));
    }
    let like = |shape: &[&[u8; COLS]; ROWS], at: usize| -> f32 {
        let n = (ROWS * COLS) as f32;
        let pairs = || (0..ROWS).flat_map(|r| (0..COLS).map(move |c| (r, c))).map(|(r, c)| (grid[r][at + c], (shape[r][c] - b'a') as f32));
        let (sa, sb) = pairs().fold((0.0, 0.0), |m, p| (m.0 + p.0, m.1 + p.1));
        let (ma, mb) = (sa / n, sb / n);
        let (ab, aa, bb) = pairs().fold((0.0, 0.0, 0.0), |m, (a, b)| (m.0 + (a - ma) * (b - mb), m.1 + (a - ma).powi(2), m.2 + (b - mb).powi(2)));
        if aa < 1e-3 { 0.0 } else { ab / (aa * bb).sqrt() }
    };
    let best = |kind: &str| {
        let hits = SHAPES.iter().filter(|s| s.0 == kind).flat_map(|s| (2..=WIDE - COLS).map(move |at| (like(&s.1, at), at, s.0)));
        hits.max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (g, f) = (best("treble")?, best("bass")?);
    let (own, other) = if only.map_or(g.0 >= f.0, |k| k == "treble") { (g, f) } else { (f, g) };
    Some((own.2, own.0, own.0 - other.0, left + (own.1 + COLS) as f32 * cell))
}

/// Casillas por espacio de los signos de la armadura.
const FINE: usize = 8;
const SIGN_ROWS: usize = 28;
const SIGN_COLS: usize = 10;

// (un sostenido y un bemol, sacados de las mismas ediciones)
#[rustfmt::skip]
const SHARP: [&[u8; SIGN_COLS]; SIGN_ROWS] = [
    b"baaaaaaabb", b"aaaaaabbbc", b"baaaabdcbb", b"cbcbacifbc", b"dcgeadnibc", b"ddlhadpibb", b"cclibdpibb",
    b"bcnkcfrnfb", b"bdqohnxwoc", b"bgtvtxzysc", b"dmtuuuvunb", b"hsuuttuoea", b"kwyxqpwjba", b"fpvndfshaa",
    b"bengacngba", b"acnibeqleb", b"adsmfmxvmb", b"bguuswzyqc", b"dmtttuutkc", b"irttsssmeb", b"mwywqrwibb",
    b"iqvofitgab", b"cgoibenebc", b"beoibdnfce", b"beqhbdkecg", b"cenfabfcce", b"cdidbbcbbd", b"bcdbbbbbbc",
];
#[rustfmt::skip]
const FLAT: [&[u8; SIGN_COLS]; SIGN_ROWS] = [
    b"dcbaaaabcd", b"ecbaaaaacd", b"ecbbaaabbd", b"dccbaaabbc", b"cdfdaaabce", b"bemfaaaabd", b"bgsibaabbd",
    b"agriaaabbc", b"aiwjaaaabc", b"aixjaaaabd", b"ahthaaabbc", b"afofaaabbc", b"ahvibaaabc", b"agxiabbbab",
    b"agujeikgca", b"aepmmopoic", b"agvumkswtg", b"agxqddrzxh", b"afsibcovsf", b"admdaenpjb", b"afrfcnwrfb",
    b"afsgivugbb", b"aerlqqgbbb", b"adoolebabb", b"aepmdaabbc", b"abgcaaaabc", b"bbbbaaabbc", b"dcbaaabbbc",
];

/// Cuánto se parece lo que sigue a la clave a cada armadura, de siete bemoles (0) a siete sostenidos (14): cada signo se busca en su sitio,
/// uno detrás de otro; `end` es la columna en que acaba la clave.
pub fn keys(bin: &[u8], w: usize, h: usize, (x0, top, sp): (f32, f32, f32), end: f32, line: &dyn Fn(bool, usize) -> f32) -> [f32; 15] {
    const ROWS: usize = 9 * FINE;
    const WIDE: usize = 16 * FINE;
    let mut out = [f32::MIN; 15];
    // (sin armadura, a veces la cifra del compás o el becuadro de la primera nota se parecen un poco a un signo)
    out[7] = 0.2;
    let cell = sp / FINE as f32;
    let (left, up) = (x0 - sp, top - 2.5 * sp);
    let ink = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && bin[y as usize * w + x as usize] == 1;
    let mut grid = vec![[0f32; WIDE]; ROWS];
    for (r, row) in grid.iter_mut().enumerate() {
        let ya = (up + r as f32 * cell).round() as isize;
        let yb = ((up + (r + 1) as f32 * cell).round() as isize).max(ya + 1);
        for (c, v) in row.iter_mut().enumerate() {
            let xa = (left + c as f32 * cell).round() as isize;
            let xb = ((left + (c + 1) as f32 * cell).round() as isize).max(xa + 1);
            let n = (ya..yb).map(|y| (xa..xb).filter(|&x| ink(x, y)).count()).sum::<usize>();
            *v = n as f32 / ((yb - ya) * (xb - xa)) as f32;
        }
        let mut sorted = row[2 * FINE..].to_vec();
        sorted.sort_by(f32::total_cmp);
        let on_line = sorted[sorted.len() / 2];
        row.iter_mut().for_each(|v| *v = (*v - on_line).max(0.0));
    }
    let end = ((end - left) / cell) as isize;
    let from = (end - (0.7 * FINE as f32) as isize).clamp(0, (WIDE - SIGN_COLS) as isize) as usize;
    let to = (end + (1.9 * FINE as f32) as isize).clamp(0, (WIDE - SIGN_COLS) as isize) as usize;
    for (shape, sharp, least) in [(&SHARP, true, 0.31), (&FLAT, false, 0.22)] {
        let n = (SIGN_ROWS * SIGN_COLS) as f32;
        let mean = shape.iter().flat_map(|r| r.iter()).map(|&v| v as f32).sum::<f32>() / n;
        let norm = shape.iter().flat_map(|r| r.iter()).map(|&v| (v as f32 - mean).powi(2)).sum::<f32>().sqrt();
        let model: Vec<Vec<f32>> = shape.iter().map(|r| r.iter().map(|&v| (v as f32 - mean) / norm).collect()).collect();
        // lo que se parece el sitio de la columna `x` al signo número `k`, algo más arriba o más abajo
        let like = |k: usize, x: usize| -> f32 {
            let at = ((2.5 + line(sharp, k) - if sharp { 0.0 } else { 0.55 } - 1.8) * FINE as f32).round() as isize;
            (at - 2..=at + 2)
                .map(|y| {
                    let cells = |r: usize| usize::try_from(y + r as isize).ok().and_then(|y| grid.get(y)).map(|row| &row[x..x + SIGN_COLS]);
                    let (mut sum, mut square, mut both) = (0.0, 0.0, 0.0);
                    for (r, m) in model.iter().enumerate() {
                        for (v, m) in cells(r).into_iter().flatten().zip(m) {
                            sum += v;
                            square += v * v;
                            both += v * m;
                        }
                    }
                    // (con poca tinta no se parece a nada)
                    both / ((square - sum * sum / n).max(0.0).sqrt() + 1.4)
                })
                .fold(f32::MIN, f32::max)
        };
        let last = WIDE - SIGN_COLS;
        let mut sums: Vec<f32> = (0..=last).map(|x| if (from..to).contains(&x) { like(0, x) - least } else { -9.0 }).collect();
        for k in 0..7 {
            let best = sums.iter().copied().fold(f32::MIN, f32::max);
            out[if sharp { 8 + k } else { 6 - k }] = best;
            if k == 6 {
                break;
            }
            let steps = (0.55 * FINE as f32) as usize..=(1.35 * FINE as f32) as usize;
            sums = (0..=last)
                .map(|x| {
                    let before = steps.clone().filter(|&s| s <= x).map(|s| sums[x - s]).fold(-9.0, f32::max);
                    if before < -5.0 { -9.0 } else { before + like(k + 1, x) - least }
                })
                .collect();
        }
    }
    out
}
