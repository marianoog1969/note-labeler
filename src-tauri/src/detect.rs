//! Detección de pentagramas, cabezas de nota y barras de compás en una página
//! de partitura renderizada a escala de grises.
//!
//! Método: localizar las 5 líneas de cada pentagrama, aislar las cabezas de nota
//! con una apertura morfológica elíptica (quita líneas, plicas y barras) y
//! convertir la posición vertical de cada cabeza en un "paso" diatónico
//! (0 = línea inferior del pentagrama, 1 = primer espacio, 2 = segunda línea...).

use serde::Serialize;

#[path = "scan.rs"]
mod scan;
#[path = "clef.rs"]
mod clef;
#[path = "flags.rs"]
mod flags;
#[path = "heads.rs"]
mod heads;
#[path = "net.rs"]
mod net;
#[path = "pedal.rs"]
mod pedal;

#[derive(Serialize, Clone, Debug)]
pub struct Staff {
    pub top: f32,
    pub bottom: f32,
    pub sp: f32,
    pub x0: f32,
    pub x1: f32,
    pub barlines: Vec<f32>,
    /// grosor de las líneas del pentagrama, en píxeles
    pub line_px: f32,
    /// clave detectada: "treble" (Sol), "bass" (Fa en 4.ª), "soprano", "mezzo", "alto", "tenor" o "baritone" (Do en 1.ª a 5.ª); None si no se reconoce
    pub clef: Option<String>,
    /// armadura detectada: -7..-1 bemoles, 0 ninguna, 1..7 sostenidos; None si no se reconoce
    pub key: Option<i32>,
    /// unido al pentagrama siguiente por una barra que cruza el hueco (forman un sistema: voces simultáneas)
    pub joined: bool,
    /// signos de repetición junto a una barra: (x de la barra, "start" |: o "end" :|)
    pub repeats: Vec<(f32, String)>,
    /// corchetes de casilla (1.ª/2.ª) sobre el pentagrama: (x0, x1)
    pub voltas: Vec<(f32, f32)>,
    /// indicaciones de compás (dos cifras apiladas) en el pentagrama: (x0, x1); también la del comienzo
    pub meters: Vec<(f32, f32)>,
    /// cambios de armadura dentro de la línea: (x donde acaban los signos, armadura nueva)
    pub keys: Vec<(f32, i32)>,
    /// cambios de clave dentro de la línea: (x donde acaba la clave nueva, su nombre como en `clef`)
    pub clefs: Vec<(f32, String)>,
    /// inclinación en un escaneo torcido: lo que bajan las líneas por píxel. `top` y `bottom` son los del centro
    pub slope: f32,
    /// en una foto con las líneas curvadas, lo que hay que sumar a `top` y `bottom` en puntos repartidos de `x0` a `x1`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bend: Vec<f32>,
    /// en un escaneo o una foto, sus líneas no caen siempre en la misma fila
    #[serde(skip)]
    pub wavy: bool,
    /// impreso con tipos sueltos (`scan::mend`)
    #[serde(skip)]
    pub worn: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Note {
    pub staff: usize,
    pub x: f32,
    pub y: f32,
    /// 0 = línea inferior del pentagrama; +1 por cada línea/espacio hacia arriba.
    pub step: i32,
    /// Alteración escrita justo delante de la nota: "b", "n" o "#" (None si no hay).
    pub acc: Option<String>,
    /// cabeza hueca (blanca o redonda)
    pub hollow: bool,
    /// tiene plica
    pub stem: bool,
    /// barras o corchetes en la plica (0 = negra/blanca, 1 = corchea, 2 = semicorchea…); en una hueca sin plica, 1 = cuadrada
    pub beams: u8,
    /// puntillos a la derecha de la cabeza
    pub dots: u8,
    /// ligada con la siguiente nota de la misma altura
    pub tied: bool,
    /// número del grupo especial al que pertenece (2, 3, 4, 5, 6, 7 o 9; 34 = 3:4, 46 = 4:6, 53 = 5:3, 56 = 5:6 y 76 = 7:6; 21 = trémolo entre dos notas, que se reparten lo que vale una), o 0
    pub tuplet: u8,
    /// plica hacia arriba (1), hacia abajo (-1) o sin plica (0)
    pub dir: i8,
    /// voz dentro del pentagrama: 0, o 1 para la voz de plicas abajo en un compás a dos voces
    pub lane: u8,
}

#[derive(Serialize, Clone, Debug)]
pub struct Rest {
    pub staff: usize,
    pub x: f32,
    pub y: f32,
    /// "whole", "half", "quarter", "eighth", "sixteenth" o "thirtysecond"
    pub kind: String,
    pub dots: u8,
    pub tuplet: u8,
    /// voz dentro del pentagrama (ver Note::lane)
    pub lane: u8,
}

#[derive(Serialize, Clone, Debug)]
pub struct Analysis {
    pub width: u32,
    pub height: u32,
    pub staves: Vec<Staff>,
    pub notes: Vec<Note>,
    pub rests: Vec<Rest>,
}

const DARK: u8 = 140;
const DARK_LINE: u8 = 205;

/// Las imágenes de la página en blanco y negro, con distintos umbrales.
struct Page {
    w: usize,
    h: usize,
    bin: Vec<u8>,
    /// las líneas del pentagrama pueden ser muy finas y quedar en gris claro: se buscan con un umbral más tolerante
    bin_line: Vec<u8>,
    /// cabezas huecas de contorno fino
    bin_h: Vec<u8>,
    faint: Vec<u8>,
    /// impresa con tipos sueltos (`scan::mend`)
    worn: bool,
}

/// Lo que se lee con un tamaño de pentagrama dado.
struct Heads {
    staves: Vec<Staff>,
    notes: Vec<Note>,
    /// cajas de las cabezas
    boxes: Vec<(usize, usize, usize, usize)>,
    header_ends: Vec<Option<usize>>,
}

/// Lee una página. Un escaneo torcido o gris se corrige antes, y lo leído se devuelve en su sitio de la página original.
pub fn analyze(gray: &[u8], w: usize, h: usize) -> Analysis {
    let lines = |page: &[u8]| -> Vec<scan::Lines> {
        let ink: Vec<u8> = page.iter().map(|&v| (v < DARK_LINE) as u8).collect();
        let mut staves = find_staves(&ink, w, h, true);
        staves.iter_mut().for_each(|s| reach_ends(&ink, w, h, s));
        staves.iter().map(|s| scan::Lines { top: s.top, sp: s.sp, x0: s.x0, x1: s.x1 }).collect()
    };
    let mended = scan::mend(gray, w, h);
    let gray = mended.as_deref().unwrap_or(gray);
    let Some(scan) = scan::prepare(gray, w, h, &lines) else {
        return read_sized(gray, gray, w, h, mended.is_some() || printed_by_hand(gray, w, h), mended.is_some());
    };
    let mut a = read_sized(&scan.gray, &scan.open, w, h, true, mended.is_some());
    if scan.straight() {
        return a;
    }
    let at = |x: f32, y: f32| scan.original(x, y, w, h);
    for n in &mut a.notes {
        (n.x, n.y) = at(n.x, n.y);
    }
    for r in &mut a.rests {
        (r.x, r.y) = at(r.x, r.y);
    }
    for s in &mut a.staves {
        let y = (s.top + s.bottom) / 2.0;
        let mid = at((s.x0 + s.x1) / 2.0, y).1;
        if !scan.bend.is_empty() {
            const POINTS: usize = 25;
            s.bend = (0..POINTS).map(|k| at(s.x0 + (s.x1 - s.x0) * k as f32 / (POINTS - 1) as f32, y).1 - mid).collect();
        }
        let shift = |x: &mut f32| *x = at(*x, y).0;
        s.barlines.iter_mut().for_each(shift);
        s.repeats.iter_mut().for_each(|r| shift(&mut r.0));
        s.keys.iter_mut().for_each(|k| shift(&mut k.0));
        s.clefs.iter_mut().for_each(|c| shift(&mut c.0));
        s.voltas.iter_mut().chain(&mut s.meters).for_each(|(a, b)| {
            shift(a);
            shift(b);
        });
        shift(&mut s.x0);
        shift(&mut s.x1);
        (s.top, s.bottom, s.slope) = (s.top + mid - y, s.bottom + mid - y, scan.slope);
    }
    a
}

/// ¿Es el escaneo en blanco y negro de una edición antigua, ya derecho? Las líneas de sus pentagramas tienen mellas y cambian de fila y de
/// grosor; las de un programa de partituras son todas iguales de punta a punta.
fn printed_by_hand(gray: &[u8], w: usize, h: usize) -> bool {
    let ink: Vec<u8> = gray.iter().map(|&v| (v < DARK_LINE) as u8).collect();
    let mut rough: Vec<f32> = Vec::new();
    for s in find_staves(&ink, w, h, false) {
        for k in 0..5 {
            let y = s.top + k as f32 * s.sp;
            let (a, b) = ((y - 0.45 * s.sp).max(0.0) as usize, ((y + 0.45 * s.sp) as usize).min(h - 1));
            // (sólo donde la línea va sola)
            let mut seen: std::collections::BTreeMap<(usize, usize), usize> = std::collections::BTreeMap::new();
            for x in s.x0.max(0.0) as usize..=(s.x1 as usize).min(w - 1) {
                if let [r] = runs_in(&ink, w, x, a, b)[..] {
                    if ((r.1 - r.0 + 1) as f32) < 0.5 * s.sp && r.0 > a && r.1 < b {
                        *seen.entry(r).or_default() += 1;
                    }
                }
            }
            let (all, most) = (seen.values().sum::<usize>(), seen.values().max().copied().unwrap_or(0));
            if all as f32 >= 0.2 * (s.x1 - s.x0) {
                rough.push(1.0 - most as f32 / all as f32);
            }
        }
    }
    rough.sort_by(f32::total_cmp);
    rough.get(rough.len() / 2).is_some_and(|&r| r >= 0.25)
}

/// Espacio entre líneas por debajo del que los signos no tienen píxeles bastantes para distinguirlos.
const SMALL: f32 = 11.5;

/// Una página de letra pequeña se lee al doble de tamaño.
fn read_sized(gray: &[u8], open: &[u8], w: usize, h: usize, wavy: bool, worn: bool) -> Analysis {
    let line: Vec<u8> = gray.iter().map(|&v| (v < DARK_LINE) as u8).collect();
    if !staff_sizes(&find_staves(&line, w, h, wavy)).first().is_some_and(|s| s.0 < SMALL) {
        return read_page(gray, open, w, h, wavy, worn);
    }
    let mut a = read_page(&scan::double(&scan::crisp(gray, w, h, 0.7), w, h), &scan::double(&scan::crisp(open, w, h, 2.5), w, h), 2 * w, 2 * h, wavy, worn);
    (a.width, a.height) = (w as u32, h as u32);
    // (el centro de un píxel cae entre los dos en que se convierte)
    let half = |v: &mut f32| *v = (*v - 0.5) / 2.0;
    a.notes.iter_mut().for_each(|n| [&mut n.x, &mut n.y].into_iter().for_each(half));
    a.rests.iter_mut().for_each(|r| [&mut r.x, &mut r.y].into_iter().for_each(half));
    for s in &mut a.staves {
        [&mut s.top, &mut s.bottom, &mut s.x0, &mut s.x1].into_iter().chain(&mut s.barlines).for_each(half);
        s.repeats.iter_mut().for_each(|r| half(&mut r.0));
        s.keys.iter_mut().for_each(|k| half(&mut k.0));
        s.clefs.iter_mut().for_each(|c| half(&mut c.0));
        s.voltas.iter_mut().chain(&mut s.meters).for_each(|(a, b)| [a, b].into_iter().for_each(half));
        s.sp /= 2.0;
        s.line_px /= 2.0;
    }
    a
}

/// `sharp` es la misma página, quizá más afilada: en ella se buscan los huecos de las blancas.
fn read_page(gray: &[u8], sharp: &[u8], w: usize, h: usize, wavy: bool, worn: bool) -> Analysis {
    let under = |gray: &[u8], t: u8| -> Vec<u8> { gray.iter().map(|&v| (v < t) as u8).collect() };
    let mut page = Page { w, h, bin: under(gray, DARK), bin_line: under(gray, DARK_LINE), bin_h: under(sharp, 180), faint: under(sharp, 235), worn };
    let mut staves = find_staves(&page.bin_line, w, h, wavy);
    if wavy {
        staves.iter_mut().for_each(|s| reach_ends(&page.bin_line, w, h, s));
    }
    staves.iter_mut().for_each(|s| (s.wavy, s.worn) = (wavy, worn));
    if staves.is_empty() {
        return Analysis { width: w as u32, height: h as u32, staves, notes: vec![], rests: vec![] };
    }
    let bands: Vec<(f32, f32, f32)> = staves.iter().map(|s| (s.top - 7.0 * s.sp, s.bottom + 8.0 * s.sp, s.sp)).collect();
    if let Some(marks) = pedal::marks(&page.bin, w, h, &bands) {
        for img in [&mut page.bin, &mut page.bin_line, &mut page.bin_h, &mut page.faint] {
            img.iter_mut().zip(&marks).filter(|(_, &m)| m == 1).for_each(|(v, _)| *v = 0);
        }
    }
    let breves = unbar_breves(&mut page, &staves);
    // Las cabezas se buscan por su tamaño. Si la página mezcla pentagramas grandes y pequeños (la segunda gaita, el
    // solista sobre el piano), se lee una vez con cada tamaño y cada pentagrama se queda con lo leído con el suyo.
    let sizes = staff_sizes(&staves);
    let mut read = in_parallel(&sizes, |(sp, own)| read_heads(&page, &staves, *sp, own)).into_iter();
    let mut found = read.next().unwrap();
    for ((_, own), other) in sizes[1..].iter().zip(read) {
        let mine = |b: &(usize, usize, usize, usize)| staff_of(&staves, (b.0 + b.2) as f32 / 2.0, (b.1 + b.3) as f32 / 2.0).map_or(false, |i| own.contains(&i));
        found.notes.retain(|n| !own.contains(&n.staff));
        found.notes.extend(other.notes.into_iter().filter(|n| own.contains(&n.staff)));
        found.notes.sort_by_key(|n| n.staff);
        found.boxes.retain(|b| !mine(b));
        found.boxes.extend(other.boxes.into_iter().filter(|b| mine(b)));
        for &i in own {
            found.staves[i] = other.staves[i].clone();
            found.header_ends[i] = other.header_ends[i];
        }
    }
    let Heads { mut staves, mut notes, boxes: head_boxes, header_ends } = found;

    let Page { bin, bin_line, .. } = &page;
    let clean0 = remove_staff_lines(bin, w, h, &staves);
    let comps0 = components(&clean0, w, h);
    settle_halves(&clean0, w, h, &staves, &mut notes);
    drop_rest_gaps(&comps0, &clean0, w, &staves, &mut notes);
    drop_fermatas(&comps0, &clean0, w, &staves, &mut notes);
    drop_eights(&clean0, w, h, &staves, &mut notes);
    // (dos veces: el 4 de arriba de un 4/4 tiene debajo el otro, que parece la segunda cabeza de un acorde hasta que se quita)
    for _ in 0..2 {
        drop_gaps(&clean0, &bin, w, h, &staves, &mut notes);
    }
    mend_chords(&clean0, &bin_line, w, h, &staves, &mut notes);
    missing_heads(&clean0, &bin_line, w, h, &staves, &header_ends, &mut notes);
    let mut rests = detect_rests(&comps0, &clean0, &bin, w, h, &staves, &head_boxes, &header_ends, &notes);
    recount_rests(&comps0, &clean0, &bin_line, w, h, &staves, &notes, &mut rests);
    // (un silencio de semicorchea manuscrito, pegado a la nota que sigue, no es su bemol ni su sostenido: entre los dos no cabe un signo)
    for n in notes.iter_mut().filter(|n| n.acc.as_deref().is_some_and(|a| a != "n")) {
        let sp = staves[n.staff].sp;
        if rests.iter().any(|r| r.staff == n.staff && matches!(r.kind.as_str(), "sixteenth" | "thirtysecond") && (0.9 * sp..1.8 * sp).contains(&(n.x - r.x)) && (r.y - n.y).abs() < 1.5 * sp) {
            n.acc = None;
        }
    }
    rests.retain(|r| !staves[r.staff].meters.iter().any(|&(a, b)| r.x >= a - 0.2 * staves[r.staff].sp && r.x <= b + 0.2 * staves[r.staff].sp));
    detect_ties(&comps0, &clean0, w, &staves, &mut notes);
    beams_of_other(&bin_line, &clean0, w, h, &staves, &mut notes);
    slim_flags(&clean0, w, h, &staves, &mut notes);
    recount_dots(&clean0, &bin_line, w, h, &staves, &mut notes);
    recount_beams(&clean0, &bin_line, w, h, &staves, &mut notes);
    share_last_dot(&staves, &mut notes, &rests);
    mark_joined(&bin_line, w, h, &mut staves);
    detect_tuplets(&comps0, &clean0, &bin, w, &staves, &mut notes, &mut rests);
    assign_lanes(&staves, &mut notes, &mut rests);
    tremolo_pairs(&comps0, &clean0, w, &staves, &mut notes);
    beamed_groups(&comps0, &clean0, &bin_line, w, h, &staves, &mut notes, &rests);
    drop_flag_naturals(&bin_line, w, h, &staves, &mut notes);
    split_voices(&bin_line, w, h, &staves, &mut notes, &mut rests);
    stretched_groups(&bin_line, w, h, &staves, &mut notes, &mut rests);
    implied_tuplets(&bin_line, w, h, &staves, &mut notes, &mut rests);
    bars_like_marked(&bin_line, w, h, &staves, &mut notes, &rests);
    needless_fours(&bin_line, w, h, &staves, &mut notes, &mut rests);
    compound_groups(&bin_line, w, h, &staves, &mut notes, &mut rests);
    twin_tuplets(&staves, &mut notes);
    for n in notes.iter_mut().filter(|n| n.hollow && !n.stem) {
        n.beams = breves.iter().any(|b| (b.0 - n.x).abs() < 0.5 * staves[n.staff].sp && (b.1 - n.y).abs() < 0.4 * staves[n.staff].sp) as u8;
    }
    Analysis { width: w as u32, height: h as u32, staves, notes, rests }
}

/// Cuadradas (el doble de una redonda): una redonda con uno o dos palos cortos a cada lado. Se borran los palos, para que se lea
/// como las demás redondas, y se devuelve el centro de cada una.
fn unbar_breves(page: &mut Page, staves: &[Staff]) -> Vec<(f32, f32)> {
    let (w, h) = (page.w, page.h);
    let mut found: Vec<(f32, f32)> = Vec::new();
    let (mut strokes, mut rests): (Vec<(usize, usize, usize, usize, usize)>, Vec<_>) = Default::default();
    for s in staves {
        let sp = s.sp;
        let bin = &page.bin;
        // palo corto que pasa por la fila `y`: hasta dónde llega hacia arriba y hacia abajo (los de un acorde se tocan)
        let bar = |x: usize, y: usize| -> Option<(usize, usize)> {
            let far = (3.0 * sp) as usize;
            let up = (0..=far.min(y)).take_while(|&k| bin[(y - k) * w + x] == 1).count();
            let down = (0..=far.min(h - 1 - y)).take_while(|&k| bin[(y + k) * w + x] == 1).count();
            (up.min(down) as f32 >= 0.42 * sp && (up + down) as f32 <= 3.4 * sp).then(|| (y + 1 - up, y + down - 1))
        };
        // (borde del hueco, pared, hueco, pared) de una redonda entre las columnas `a` y `b`
        let ring = |a: usize, b: usize, y: usize| {
            let row = |y: usize| {
                let ink = |x: usize| bin[y * w + x] == 1;
                let mid = (a + b) / 2;
                let hole = |x: usize| !ink(x);
                let l = (a..mid).rev().take_while(|&x| hole(x)).count();
                let r = (mid..b).take_while(|&x| hole(x)).count();
                let wall_l = (a..mid - l).rev().take_while(|&x| ink(x)).count();
                let wall_r = (mid + r..b).take_while(|&x| ink(x)).count();
                hole(mid) && (0.3 * sp..=1.15 * sp).contains(&((l + r) as f32)) && wall_l as f32 >= 0.2 * sp && wall_r as f32 >= 0.2 * sp
            };
            let d = (0.22 * sp).round() as usize;
            // (y cerrado por arriba y por abajo: el blanco entre dos cabezas seguidas no lo está)
            let mid = (a + b) / 2;
            let hole = |y: usize| (a..mid).rev().take_while(|&x| bin[y * w + x] == 0).count() + (mid..b).take_while(|&x| bin[y * w + x] == 0).count();
            let (inside, edge) = (hole(y - d).max(hole(y + d)), (0.4 * sp).round() as usize);
            row(y - d) && row(y + d) && hole(y - edge) < inside && hole(y + edge) < inside && hole(y - edge) + hole(y + edge) <= inside * 3 / 2
        };
        let margin = (2.0 * sp) as usize;
        for k in -8..=16 {
            let y = (s.top + k as f32 * sp / 2.0).round() as usize;
            if y < margin || y + margin >= h {
                continue;
            }
            let mut x = (s.x0 as usize).max(margin);
            let end = (s.x1 as usize).min(w - margin);
            while x < end {
                x += 1;
                if bar(x, y).is_none() || bar(x - 1, y).is_some() {
                    continue;
                }
                // hasta dónde llega el palo, o el de dentro si hay dos (la cabeza puede ir pegada a él)
                let inward = |from: usize, step: isize| {
                    let at = |k: usize| (from as isize + step * k as isize) as usize;
                    let thick = |k0: usize| (0..(0.2 * sp).round().max(2.0) as usize).take_while(|&k| bar(at(k0 + k), y).is_some()).count();
                    let one = thick(0);
                    let white = |x: usize| [y - (0.25 * sp) as usize, y + (0.25 * sp) as usize].iter().any(|&y| bin[y * w + x] == 0);
                    let second = (one..=(0.42 * sp).round() as usize).find(|&k| k > one && bar(at(k), y).is_some_and(|(a, b)| (y - a).min(b - y) as f32 >= 0.53 * sp)).filter(|&k| (one..k).any(|k| white(at(k))));
                    at(second.map_or(one, |k| k + thick(k)) - 1)
                };
                let left = inward(x, 1);
                // (el más lejano que cierre una redonda: más allá puede estar la plica de la otra voz)
                let ends = (x + (1.8 * sp) as usize..=(x + (2.9 * sp) as usize).min(end)).rev().filter(|&q| bar(q, y).is_some() && bar(q + 1, y).is_none());
                let ends: Vec<(usize, usize)> = ends.map(|q| (q, inward(q, -1))).collect();
                let Some(&(right, inner)) = ends.iter().find(|q| q.1 > left + sp as usize && ring(left + 1, q.1, y)).or(ends.first()) else { continue };
                // (por fuera de los palos no hay nada)
                let around = (0.25 * sp) as usize;
                let free = |x: usize| bin[(y - around) * w + x] == 0 && bin[(y + around) * w + x] == 0;
                // (el palo de fuera, si va algo inclinado, no cabe en una columna: se mira en cada dos)
                let outward = |from: usize, step: isize| {
                    let at = |k: usize| (from as isize + step * k as isize) as usize;
                    let near = (0.4 * sp) as usize;
                    let full = |x: usize| (y - near..=y + near).filter(|&y| page.bin_line[y * w + x] == 1 || page.bin_line[y * w + x + 1] == 1).count() * 10 >= (2 * near + 1) * 9;
                    // (la plica de al lado pasa de largo)
                    let (over, under) = bar(from, y).map_or((y, y), |(a, b)| (a.saturating_sub((0.45 * sp) as usize), (b + (0.45 * sp) as usize).min(h - 1)));
                    let short = |x: usize| [over, under].iter().all(|&y| bin[y * w + x] == 0 && bin[y * w + x + 1] == 0 || bin[y * w + x - 2] == 1 && bin[y * w + x + 3] == 1);
                    ((0.15 * sp).ceil() as usize..=(0.45 * sp) as usize).find(|&k| full(at(k)) && free(at(k - 1)) && short(at(k))).map_or(from, |k| at(k + 1))
                };
                let (x_out, right_out) = (outward(x, -1), outward(right, 1));
                if inner <= left + sp as usize || !free(x_out - 2) || !free(right_out + 2) || !ring(left + 1, inner, y) {
                    continue;
                }
                let (Some(p), Some(q)) = (bar(x, y), bar(right, y)) else { continue };
                if p.0.abs_diff(q.0) as f32 > 0.3 * sp || p.1.abs_diff(q.1) as f32 > 0.3 * sp {
                    continue;
                }
                let (cx, cy) = ((left + inner) as f32 / 2.0, y as f32);
                if !found.iter().any(|f| (f.0 - cx).abs() < sp && (f.1 - cy).abs() < 0.3 * sp) {
                    found.push((cx, cy));
                    let (a, b) = (p.0.min(q.0), p.1.max(q.1));
                    let more = (0.25 * sp) as usize;
                    strokes.push((x_out - 2, left, a - more, b + more, x_out - 4));
                    strokes.push((inner, right_out + 2, a - more, b + more, right_out + 4));
                    // (lo que queda del palo de dentro, si va inclinado)
                    rests.push((left, left + 2, a - 1, b + 1, x_out - 4));
                    rests.push((inner - 2, inner, a - 1, b + 1, right_out + 4));
                }
                x = right;
            }
        }
    }
    // (las filas en las que hay tinta justo al lado son las líneas del pentagrama: se quedan)
    let thin = (0.25 * staves[0].sp) as usize;
    for img in [&mut page.bin, &mut page.bin_line, &mut page.bin_h, &mut page.faint] {
        for &(x0, x1, y0, y1, beside) in &strokes {
            for y in (y0..=y1).filter(|&y| y < h) {
                if img[y * w + beside] == 0 {
                    img[y * w + x0..=y * w + x1].fill(0);
                }
            }
        }
        for &(x0, x1, y0, y1, beside) in &rests {
            for y in (y0..=y1).filter(|&y| y < h && img[y * w + beside] == 0).collect::<Vec<_>>() {
                for x in x0..=x1 {
                    let ink = |x: usize| img[y * w + x] == 1;
                    let (l, r) = ((0..=x).rev().take_while(|&x| ink(x)).count(), (x..w).take_while(|&x| ink(x)).count());
                    // (más ancho que un palo, es de una cabeza)
                    if l > 0 && l + r - 1 <= thin {
                        img[y * w + x + 1 - l..y * w + x + r].fill(0);
                    }
                }
            }
        }
    }
    found
}

/// La plica de una negra roza la cabeza hueca de la otra voz, y los bordes gruesos de ésta parecen barras: si a los lados de la
/// plica no hay nada más, la negra no lleva ninguna.
fn beams_of_other(bin: &[u8], clean: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    let fixed: Vec<usize> = (0..notes.len()).filter(|&i| {
        let (n, sp) = (&notes[i], staves[notes[i].staff].sp);
        if n.hollow || !n.stem || n.beams == 0 || n.dir == 0 {
            return false;
        }
        let down = n.dir < 0;
        let beside: Vec<f32> = notes.iter().filter(|m| m.staff == n.staff && m.hollow && m.dir != n.dir && (m.x - n.x).abs() < 1.5 * sp && (0.8 * sp..3.2 * sp).contains(&(if down { m.y - n.y } else { n.y - m.y }))).map(|m| m.y).collect();
        if beside.is_empty() {
            return false;
        }
        let edge = |d: f32| (n.x + d * sp).round().max(0.0) as usize;
        let Some((col, s, e)) = stem_run(bin, w, h, edge(-0.65), edge(0.65), n.y, sp) else { return false };
        let tip = if down { e } else { s } as f32;
        let (a, b) = if down { (n.y + 0.75 * sp, tip) } else { (tip, n.y - 0.75 * sp) };
        let d = (0.5 * sp).round() as usize;
        if col <= d || col + d >= w || b <= a || beside.iter().any(|y| (tip - y).abs() < 0.8 * sp) {
            return false;
        }
        [col - d, col + d].iter().all(|&x| {
            runs_in(clean, w, x, a as usize, (b as usize).min(h - 1)).iter().all(|r| ((r.1 - r.0 + 1) as f32) < 0.2 * sp || beside.iter().any(|y| r.0 as f32 >= y - 0.8 * sp && r.1 as f32 <= y + 0.8 * sp))
        })
    }).collect();
    // (y la plica que pasa junto a otras cabezas negras, de su acorde o de la otra voz: no hay nada grueso a sus lados más que
    // ellas, y la punta asoma limpia más allá de la última)
    let bare: Vec<usize> = (0..notes.len()).filter(|&i| {
        let (n, sp) = (&notes[i], staves[notes[i].staff].sp);
        if n.hollow || !n.stem || n.beams == 0 || fixed.contains(&i) {
            return false;
        }
        let edge = |d: f32| (n.x + d * sp).round().max(0.0) as usize;
        // (la de su lado, si la hay: por el otro puede pasar la de la otra voz)
        let own = edge(if n.dir < 0 { -0.65 } else { 0.65 });
        let Some((col, s, e)) = stem_run(bin, w, h, own, own, n.y, sp).or_else(|| stem_run(bin, w, h, edge(-0.65), edge(0.65), n.y, sp)) else { return false };
        let on: Vec<(f32, f32)> = notes.iter().filter(|m| (m.x - col as f32).abs() < 1.0 * sp && m.y > s as f32 - 0.6 * sp && m.y < e as f32 + 0.6 * sp).map(|m| (m.x, m.y)).collect();
        let (first, last) = (on.iter().map(|q| q.1).fold(f32::MAX, f32::min), on.iter().map(|q| q.1).fold(f32::MIN, f32::max));
        let (over, under) = (first - s as f32, e as f32 - last);
        if on.len() < 2 || last - first < 0.8 * sp || over.max(under) < 0.9 * sp || over.min(under) > 0.7 * sp {
            return false;
        }
        let near = (0.25 * sp).round() as usize;
        // (ni lleva a uno de sus lados otra plica que siga más allá de esas cabezas: ésa es la suya)
        let longer = [(edge(0.65), 1.0f32, first.min(n.y)), (edge(-0.65), -1.0, last.max(n.y))].iter().any(|&(side, dir, far)| {
            (side.saturating_sub(3)..=(side + 3).min(w - 1)).filter(|x| x.abs_diff(col) > 1 || (dir > 0.0) != (over > under)).any(|x| {
                (9..=20).all(|k| {
                    let y = far - dir * k as f32 * 0.1 * sp;
                    y >= 0.0 && (y as usize) < h && bin[y as usize * w + x] == 1
                })
            })
        });
        // (ni es el corchete de la otra voz, que se tuerce: la plica acaba en seco)
        let past = (1..=(0.35 * sp) as usize).filter_map(|k| if over > under { s.checked_sub(k) } else { Some((e + k).min(h - 1)) });
        let bent = past.into_iter().any(|y| (col.saturating_sub(near)..=(col + near).min(w - 1)).any(|x| clean[y * w + x] == 1));
        if longer || bent {
            return false;
        }
        let d = (0.5 * sp).round() as usize;
        if col <= d || col + d >= w {
            return false;
        }
        // (cada cabeza sólo tapa lo que queda de su lado)
        let clean_at = |x: usize, y0: f32, y1: f32| {
            runs_in(clean, w, x, y0.max(0.0) as usize, (y1 as usize).min(h - 1)).iter().all(|r| ((r.1 - r.0 + 1) as f32) < 0.27 * sp || (r.0..=r.1).all(|q| on.iter().any(|p| (q as f32 - p.1).abs() <= 0.65 * sp && (x as f32 - p.0).abs() <= 0.75 * sp)))
        };
        let tip = if over > under { (s as f32 - 0.2 * sp, s as f32 + 0.8 * sp) } else { (e as f32 - 0.8 * sp, e as f32 + 0.2 * sp) };
        [col - d, col + d].iter().all(|&x| clean_at(x, s as f32 - 0.3 * sp, e as f32 + 0.3 * sp)) && [col - near, col + near].iter().all(|&x| clean_at(x, tip.0, tip.1))
    }).collect();
    for i in fixed.into_iter().chain(bare) {
        notes[i].beams = 0;
    }
}

/// Un solo puntillo para dos voces a distancia de tercera, las dos en una línea, cuando son lo último del compás: si sólo lo llevara
/// una, detrás de la otra habría algo más.
fn share_last_dot(staves: &[Staff], notes: &mut [Note], rests: &[Rest]) {
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem && notes[i].dir != 0).collect::<Vec<_>>() {
        let (a, sp) = (&notes[i], staves[notes[i].staff].sp);
        let Some(end) = staves[a.staff].barlines.iter().copied().filter(|&b| b > a.x + 1.5 * sp).min_by(f32::total_cmp) else { continue };
        let more = notes.iter().any(|m| m.staff == a.staff && m.x > a.x + 1.7 * sp && m.x < end) || rests.iter().any(|r| r.staff == a.staff && r.x > a.x + 1.2 * sp && r.x < end);
        let twin = |b: &Note| {
            b.staff == a.staff && b.stem && b.dots == 1 && b.hollow == a.hollow && b.beams == a.beams && (1..=2).contains(&b.step.abs_diff(a.step)) && (b.x - a.x).abs() < 1.6 * sp
        };
        if !more && notes.iter().any(twin) {
            notes[i].dots = 1;
            continue;
        }
        // (con distinta figura: hasta la nota siguiente de ésta, la otra voz suma vez y media lo que vale)
        if a.step.rem_euclid(2) != 0 {
            continue;
        }
        let Some(b) = notes.iter().find(|b| b.staff == a.staff && b.stem && b.dots == 1 && b.dir == -a.dir && b.step.abs_diff(a.step) == 2 && (0.25..1.4).contains(&((b.x - a.x).abs() / sp))) else { continue };
        let next = notes.iter().filter(|m| m.staff == a.staff && m.dir == a.dir && m.x > a.x + 1.7 * sp && m.x < end).map(|m| m.x).fold(f32::MAX, f32::min);
        let to = if next < f32::MAX { next - 0.5 * sp } else { end };
        if rests.iter().any(|r| r.staff == a.staff && r.x > a.x && r.x < to) {
            continue;
        }
        let mut voice: Vec<&Note> = notes.iter().filter(|m| m.staff == a.staff && m.dir == b.dir && m.x > b.x - 0.3 * sp && m.x < to).collect();
        voice.sort_by(|p, q| p.x.total_cmp(&q.x));
        voice.dedup_by(|q, p| q.x - p.x < 0.6 * sp);
        // (y la nota siguiente de ésta va a la vez que otra de la otra voz)
        let level = next == f32::MAX || notes.iter().any(|m| m.staff == a.staff && m.dir == b.dir && (m.x - next).abs() < 1.5 * sp);
        if level && voice.len() >= 2 && (voice.iter().map(|m| note_value(m)).sum::<f32>() - 1.5 * note_value(a)).abs() < 1e-3 {
            notes[i].dots = 1;
        }
    }
}

/// El blanco entre un corchete y el silencio de negra que le sigue no es una blanca: ninguna nota toca un silencio.
fn drop_rest_gaps(comps: &[Comp], clean: &[u8], w: usize, staves: &[Staff], notes: &mut Vec<Note>) {
    notes.retain(|n| {
        let sp = staves[n.staff].sp;
        let rest = |c: &&Comp| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
            (0.6..=1.3).contains(&cw) && (2.4..=3.4).contains(&ch) && c.x1 as f32 > n.x && (c.x0 as f32) < n.x + 0.75 * sp && c.y0 as f32 <= n.y && c.y1 as f32 >= n.y
        };
        !n.hollow || !comps.iter().filter(rest).any(|c| RestShape::of(clean, w, c, (c.y0, c.y1), sp).zigzag)
    });
}

/// El calderón de la letra manuscrita es una cúpula maciza con dos patas y el punto entre ellas: la cúpula no es una cabeza.
fn drop_fermatas(comps: &[Comp], clean: &[u8], w: usize, staves: &[Staff], notes: &mut Vec<Note>) {
    let fermata = |c: &Comp, sp: f32| {
        let (cw, ch) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
        if !(1.2..=2.0).contains(&(cw as f32 / sp)) || !(2.2..=3.3).contains(&(ch as f32 / sp)) {
            return false;
        }
        let row = |y: usize| (c.x0..=c.x1).filter(|&x| clean[y * w + x] == 1).count() as f32 / cw as f32;
        // patas: sólo tinta en los dos bordes, con blanco (y quizá el punto) en medio
        let legs = |y: usize| {
            let side = cw / 3;
            let ink = |a: usize, b: usize| (a..=b).any(|x| clean[y * w + x] == 1);
            ink(c.x0, c.x0 + side) && ink(c.x1 - side, c.x1) && row(y) <= 0.6
        };
        let share = |a: f32, b: f32, up: bool, f: &dyn Fn(usize) -> bool| {
            let rows = (a * ch as f32) as usize..(b * ch as f32) as usize;
            let n = rows.len().max(1);
            rows.filter(|&k| f(if up { c.y0 + k } else { c.y1 - k })).count() as f32 / n as f32
        };
        [true, false].iter().any(|&up| share(0.15, 0.45, up, &|y| row(y) >= 0.75) >= 0.9 && share(0.7, 0.95, up, &legs) >= 0.85)
    };
    notes.retain(|n| {
        let sp = staves[n.staff].sp;
        let holds = |c: &&Comp| c.x0 as f32 <= n.x && c.x1 as f32 >= n.x && c.y0 as f32 <= n.y && c.y1 as f32 >= n.y;
        n.hollow || !comps.iter().filter(holds).any(|c| fermata(c, sp))
    });
}

/// Huecos que no son de una blanca ni de una redonda: el que queda entre un corchete y el silencio de al lado o entre una ligadura
/// y un sostenido, el del 4 de un compás con letra manuscrita y el de una letra de ensayo dentro de su recuadro.
fn drop_gaps(clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut Vec<Note>) {
    let heads: Vec<(usize, f32, f32)> = notes.iter().map(|n| (n.staff, n.x, n.y)).collect();
    let first: Vec<f32> = (0..staves.len()).map(|k| notes.iter().filter(|n| n.staff == k && !n.hollow).map(|n| n.x).fold(f32::MAX, f32::min)).collect();
    notes.retain(|n| {
        let (s, sp) = (&staves[n.staff], staves[n.staff].sp);
        if !n.hollow || n.x < 3.0 * sp || n.x + 3.0 * sp >= w as f32 || n.y < 3.0 * sp || n.y + 3.0 * sp >= h as f32 {
            return true;
        }
        let ink = |img: &[u8], x: f32, y: f32| img[y.round() as usize * w + x.round() as usize] == 1;
        // el hueco de una cabeza es un óvalo: igual de lejos del centro por un lado que por el contrario
        let far = |k: usize| {
            let (sin, cos) = (k as f32 * std::f32::consts::PI / 8.0).sin_cos();
            (0..60).map(|t| t as f32 / 40.0).find(|q| ink(clean, n.x + cos * q * sp, n.y + sin * q * sp)).unwrap_or(1.5)
        };
        // (una redonda ligada, con el borde abierto por un lado, también es irregular, pero no tanto)
        if (0..8).map(|k| (far(k) - far(k + 8)).abs()).sum::<f32>() >= 4.5 && (0..16).filter(|&k| far(k) >= 1.45).count() >= 3 {
            return false;
        }
        // el del 4: su palo, a la derecha, sigue por debajo del hueco y acaba en un pie; antes de la primera nota
        if n.stem && n.x < first[n.staff] && n.x < s.x0 + 12.0 * sp && n.y > s.top && n.y < s.bottom {
            let foot = |x: f32, y: f32| {
                let run = |d: f32| (0..60).take_while(|&t| ink(bin, x + d * t as f32 * 0.05 * sp, y)).count() as f32 * 0.05;
                (0.7..2.0).contains(&(run(1.0) + run(-1.0)))
            };
            let post = |x: f32| (-18..=20).all(|j| ink(bin, x, n.y + j as f32 * 0.05 * sp)) && (20..=32).any(|j| foot(x, n.y + j as f32 * 0.05 * sp));
            // (en un acorde, o con otra voz debajo, la plica es el palo, y la cabeza de debajo, el pie)
            let mate = heads.iter().any(|o| o.0 == n.staff && (o.1 - n.x).abs() < 1.6 * sp && (0.7 * sp..6.0 * sp).contains(&(o.2 - n.y)));
            if (6..=17).any(|k| post(n.x + k as f32 * 0.05 * sp)) && !mate {
                return false;
            }
        }
        // el recuadro: un trazo vertical a cada lado, más alto que la letra
        let wall = |side: f32| (32..=100).any(|k| {
            let x = n.x + side * k as f32 * 0.025 * sp;
            let run = |d: f32| (0..60).take_while(|&t| ink(bin, x, n.y + d * t as f32 * 0.05 * sp)).count() as f32 * 0.05;
            run(1.0) > 0.4 && run(-1.0) > 0.4 && run(1.0) + run(-1.0) >= 2.2
        });
        n.stem || n.y >= s.top - sp && n.y <= s.bottom + sp || !(wall(1.0) && wall(-1.0))
    });
}

/// El 8 de un compás que no se ha reconocido (un 1/8, o el 6/8 que avisa al final de la línea): dos anillos, uno encima del otro,
/// con el trazo grueso de otra cifra encima y nada debajo. A dos blancas de un acorde les asoma la plica.
fn drop_eights(clean: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut Vec<Note>) {
    let hollows: Vec<(usize, f32, f32)> = notes.iter().filter(|n| n.hollow).map(|n| (n.staff, n.x, n.y)).collect();
    notes.retain(|n| {
        let sp = staves[n.staff].sp;
        let half = (0.85 * sp) as usize;
        let cx = n.x.round() as usize;
        if !n.hollow || cx < half || cx + half >= w || n.y < 3.0 * sp || n.y + 3.0 * sp >= h as f32 {
            return true;
        }
        // (en un acorde de redondas hay otra encima o debajo, y son más anchas que los anillos de la cifra)
        let reach = (1.1 * sp) as usize;
        let wide = cx >= reach && cx + reach < w && (-3..=3).any(|k| {
            let y = (n.y + k as f32 * 0.1 * sp).round() as usize;
            // (del centro hacia fuera, hasta donde acaba el trazo: al lado puede haber una barra de compás)
            let edge = |right: bool| {
                let ink = |d: usize| clean[y * w + if right { cx + d } else { cx - d }] == 1;
                let inner = (0..reach).find(|&d| ink(d))?;
                (inner..=reach).take_while(|&d| ink(d)).last()
            };
            matches!((edge(false), edge(true)), (Some(l), Some(r)) if (l + r) as f32 >= 1.5 * sp)
        });
        if wide && hollows.iter().any(|o| o.0 == n.staff && (o.1 - n.x).abs() < 0.5 * sp && (0.8 * sp..3.2 * sp).contains(&(o.2 - n.y).abs())) {
            return true;
        }
        let row = |y: f32| &clean[y.round() as usize * w + cx - half..=y.round() as usize * w + cx + half];
        let ring = |y: f32| {
            let r = row(y);
            let core = (0.12 * sp) as usize;
            r[half - core..=half + core].iter().all(|&p| p == 0) && r[..half].contains(&1) && r[half..].contains(&1)
        };
        let ink = |y: f32| row(y).iter().filter(|&&p| p == 1).count() as f32;
        let rows = |a: f32, b: f32| (0..=8).map(move |k| a + (b - a) * k as f32 / 8.0);
        let eight = |top: f32, low: f32| {
            ring(top) && ring(low) && rows(low + 0.85 * sp, low + 1.1 * sp).all(|y| ink(y) <= 0.1 * sp) && rows(top - 1.6 * sp, top - 0.8 * sp).filter(|&y| ink(y) >= 0.4 * sp).count() >= 7
        };
        // (la cifra de abajo de un compás llena la mitad de abajo del pentagrama, y no tiene plica a un lado)
        let low = (staves[n.staff].bottom - n.y) / sp;
        if !(0.2..=1.8).contains(&low) {
            return true;
        }
        let (ya, yb) = ((n.y - 3.0 * sp) as usize, (n.y + 3.0 * sp) as usize);
        let stem = (cx - half..=cx + half).filter(|x| x.abs_diff(cx) as f32 >= 0.35 * sp).any(|x| runs_in(clean, w, x, ya, yb).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 2.2 * sp));
        stem || !(eight(n.y, n.y + 1.05 * sp) || eight(n.y - 1.05 * sp, n.y))
    });
}

/// Un cambio de compás se imprime igual en todos los pentagramas del sistema: donde una ligadura cruza las cifras de uno y no
/// se reconocen, valen las del de encima o el de debajo si el dibujo es el mismo.
fn same_meters(clean: &[u8], w: usize, h: usize, staves: &mut [Staff]) {
    let n = staves.len();
    for _ in 0..2 {
        for si in 0..n {
            for other in [si.wrapping_sub(1), si + 1].into_iter().filter(|&o| o < n) {
                let (s, o) = (&staves[si], &staves[other]);
                let sp = s.sp;
                if (s.x0 - o.x0).abs() > 0.5 * sp || (s.x1 - o.x1).abs() > 0.5 * sp || (s.sp - o.sp).abs() > 0.03 * sp || (s.top - o.top).abs() > 20.0 * sp {
                    continue;
                }
                let copy = |&&(a, b): &&(f32, f32)| {
                    let near = s.meters.iter().any(|m| m.0 < b + sp && m.1 > a - sp);
                    let ink = |st: &Staff, x: usize, k: usize| {
                        let y = (st.top + k as f32).round() as usize;
                        y < h && x < w && clean[y * w + x] == 1
                    };
                    let (mut both, mut all) = (0, 0);
                    for k in 0..(4.0 * sp) as usize {
                        for x in a as usize..=b as usize {
                            let (p, q) = (ink(s, x, k), ink(o, x, k));
                            both += (p && q) as usize;
                            all += (p || q) as usize;
                        }
                    }
                    !near && all as f32 >= 1.5 * sp * sp && both * 4 >= all * 3
                };
                let found: Vec<(f32, f32)> = o.meters.iter().filter(copy).copied().collect();
                staves[si].meters.extend(found);
                staves[si].meters.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
    }
}

/// ¿Es el blanco de dentro de una clave de fa? A su derecha pasa la curva de la clave, gruesa y alta, y detrás están los dos puntos.
fn bass_loop(comps: &[Comp], clean: &[u8], bin: &[u8], w: usize, n: &Note, s: &Staff) -> bool {
    let sp = s.sp;
    // (un acorde de blancas con puntillo también tiene dos puntos detrás, pero lleva plica: un trazo recto más largo que la curva)
    let stem = |x: usize| {
        let y = n.y.max(0.0) as usize;
        let ink = |y: usize| x < w && (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|q| bin.get(y * w + q) == Some(&1));
        let long = |y: usize| (0..y).rev().take_while(|&y| ink(y)).count() + (y..).take_while(|&y| ink(y)).count() >= (2.8 * sp) as usize;
        (y.saturating_sub((0.6 * sp) as usize)..=y + (0.6 * sp) as usize).any(|y| ink(y) && long(y))
    };
    if ((n.x - 0.9 * sp).max(0.0) as usize..(n.x + 0.9 * sp) as usize).any(stem) {
        return false;
    }
    if !(-0.2..=1.4).contains(&((n.y - s.top) / sp)) || bass_dots(comps, s, (n.x + 0.9 * sp, n.x + 2.6 * sp)).is_none() {
        return false;
    }
    let (ya, yb) = (s.top.max(0.0) as usize, s.bottom as usize);
    // (cortada donde la cruzan las líneas borradas: se cuentan las filas con tinta)
    let tall = |x: usize| x < w && (1.0..=2.8).contains(&((ya..=yb).filter(|&y| clean[y * w + x] == 1).count() as f32 / sp));
    let mut run = 0;
    ((n.x + 0.2 * sp) as usize..(n.x + 1.6 * sp) as usize).any(|x| {
        run = if tall(x) { run + 1 } else { 0 };
        run as f32 >= 0.28 * sp
    })
}

/// ¿Es el ojo de una «p» en cursiva (piano)? Su palo sigue por debajo, a la izquierda, y acaba en un remate.
fn inside_p(bin: &[u8], w: usize, h: usize, n: &Note, sp: f32) -> bool {
    // (tramo de tinta más ancho de una fila, entre 1,5 espacios a la izquierda del centro y 0,3 a la derecha)
    let widest = |k: f32| {
        let y = (n.y + k * sp).round() as usize;
        let (xa, xb) = ((n.x - 1.5 * sp).max(0.0) as usize, ((n.x + 0.3 * sp) as usize).min(w - 1));
        let (mut run, mut most) = (0, 0);
        for x in xa..=xb {
            run = if y < h && bin[y * w + x] == 1 { run + 1 } else { 0 };
            most = most.max(run);
        }
        most as f32 / sp
    };
    let leg = (0..4).all(|k| (0.15..=0.6).contains(&widest(0.65 + 0.08 * k as f32)));
    // (una blanca con su plica hacia arriba, en la línea adicional, no es una letra)
    let stem = ((n.x + 0.2 * sp) as usize..=((n.x + 1.1 * sp) as usize).min(w - 1))
        .any(|x| runs_in(bin, w, x, (n.y - 3.5 * sp).max(0.0) as usize, (n.y as usize).min(h - 1)).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 2.0 * sp && r.1 as f32 >= n.y - 0.6 * sp));
    leg && !stem && (0..8).any(|k| widest(1.05 + 0.08 * k as f32) >= 0.7) && widest(1.9) < 0.1
}

/// ¿Es el triángulo que queda entre una barra muy inclinada, la plica de su última nota y una línea del pentagrama? A un lado tiene la
/// plica, recta y larga, y por debajo (o por encima) la barra, que se aleja de ella inclinada.
fn beam_corner(clean: &[u8], w: usize, h: usize, n: &Note, sp: f32) -> bool {
    let col = |dx: f32| Some((n.x + dx * sp).round()).filter(|&x| x >= 0.0 && x < w as f32).map(|x| x as usize);
    let (ya, yb) = ((n.y - 4.0 * sp).max(0.0) as usize, ((n.y + 4.0 * sp) as usize).min(h - 1));
    [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].iter().any(|&(sx, sy): &(f32, f32)| {
        // (cuánto sigue la plica hacia el lado de la barra y hacia el otro)
        let stem = (5..=17).filter_map(|k| col(sx * k as f32 * 0.05)).any(|x| {
            runs_in(clean, w, x, ya, yb).iter().any(|r| {
                let (up, down) = (n.y - r.0 as f32, r.1 as f32 - n.y);
                let (near, far) = if sy > 0.0 { (down, up) } else { (up, down) };
                far >= 1.6 * sp && (0.2 * sp..=1.2 * sp).contains(&near)
            })
        });
        if !stem {
            return false;
        }
        let mut last: Option<f32> = None;
        [0.1f32, -0.35, -0.8, -1.2].iter().all(|&dx| {
            let Some(x) = col(sx * dx) else { return false };
            let mid = |r: &(usize, usize)| (r.0 + r.1) as f32 / 2.0;
            let wanted = |r: &&(usize, usize)| {
                (0.25 * sp..=0.95 * sp).contains(&((r.1 - r.0 + 1) as f32)) && match last {
                    None => (0.25 * sp..=1.0 * sp).contains(&(sy * (mid(r) - n.y))),
                    Some(y) => (0.05 * sp..=0.5 * sp).contains(&(sy * (y - mid(r)))),
                }
            };
            last = runs_in(clean, w, x, ya, yb).iter().find(wanted).map(mid);
            last.is_some()
        })
    })
}

/// ¿Es el blanco de un «C» de compasillo, entre el arco y la bola, que en una foto se queda cerrado? El arco, grueso, sigue por debajo a
/// la izquierda, y a la derecha sólo queda su punta fina (en un acorde de redondas las dos paredes son gruesas).
fn inside_c(clean: &[u8], w: usize, h: usize, n: &Note, s: &Staff) -> bool {
    let sp = s.sp;
    let mid = (s.top + s.bottom) / 2.0;
    if !(0.05..0.8).contains(&((mid - n.y) / sp)) || n.x < 2.0 * sp || n.x + 2.0 * sp >= w as f32 {
        return false;
    }
    // (primera tinta a un lado del centro del hueco y su grosor)
    let wall = |k: f32, right: bool| -> Option<(f32, f32)> {
        let y = (n.y + k * sp).round() as usize;
        let ink = |d: usize| y < h && clean[y * w + if right { n.x as usize + d } else { n.x as usize - d }] == 1;
        let far = (0..=(1.0 * sp) as usize).find(|&d| ink(d))?;
        Some((far as f32 / sp, (far..(2.0 * sp) as usize).take_while(|&d| ink(d)).count() as f32 / sp))
    };
    let ball = wall(0.0, true).is_some_and(|r| (0.4..0.85).contains(&r.1));
    // (seguido y de un grueso parecido; debajo de una redonda puede haber una ligadura, que no lo tiene)
    let arc = [0.0, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95, 1.1].iter().filter(|&&k| wall(k, false).is_some_and(|r| (0.05..=0.6).contains(&r.0) && (0.35..0.8).contains(&r.1))).count() >= 7;
    let open = [0.65, 0.8].iter().all(|&k| wall(k, true).is_none_or(|r| r.0 >= 0.35 && r.1 <= 0.25));
    ball && arc && open
}

/// ¿Es el blanco de dentro de un 4? A su derecha tiene el palo de la cifra, más grueso que una plica y más alto que una cabeza.
fn inside_four(bin: &[u8], w: usize, h: usize, n: &Note, sp: f32) -> bool {
    let (x, y) = (n.x.round() as usize, n.y.round() as usize);
    let tall = |x: usize| {
        let ink = |y: usize| x < w && y < h && bin[y * w + x] == 1;
        let up = (0..(3.0 * sp) as usize).take_while(|&k| y >= k && ink(y - k)).count();
        let down = (1..(3.0 * sp) as usize).take_while(|&k| ink(y + k)).count();
        (1.3 * sp..=2.7 * sp).contains(&((up + down) as f32)) && up as f32 >= 0.4 * sp && down as f32 >= 0.5 * sp
    };
    let mut run = 0;
    (x..x + (1.1 * sp) as usize).any(|q| {
        run = if tall(q) { run + 1 } else { 0 };
        run as f32 >= 0.32 * sp
    })
}

/// Una blanca en una línea adicional tiene el hueco partido en dos; si algo tapa una mitad (el punto de un calderón) se lee por la
/// otra, medio espacio corrida. La plica lo dice: acaba a la altura del centro de la cabeza, no medio espacio más allá.
fn settle_halves(clean: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    let ink = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && clean[y as usize * w + x as usize] == 1;
    for i in (0..notes.len()).filter(|&i| notes[i].hollow && notes[i].stem && notes[i].dir != 0).collect::<Vec<_>>() {
        let n = &notes[i];
        let (s, d) = (&staves[n.staff], n.dir as isize);
        let sp = s.sp;
        let outside = n.y < s.top - 0.2 * sp || n.y > s.bottom + 0.2 * sp;
        let alone = !notes.iter().enumerate().any(|(j, m)| j != i && (m.x - n.x).abs() < 1.6 * sp && (m.y - n.y).abs() < 4.0 * sp);
        if !outside || !alone {
            continue;
        }
        // la columna de tinta más larga del lado de la plica que pasa por encima (o por debajo) de la cabeza: hasta dónde llega
        let from = (n.y - d as f32 * 1.4 * sp) as isize;
        let end = ((0.3 * sp) as isize..=(sp as isize))
            .map(|k| n.x as isize + d * k)
            .filter(|&x| ink(x, from))
            .map(|x| {
                let run = |step: isize| (1..(5.0 * sp) as isize).take_while(|&k| ink(x, from + step * k)).count() as isize;
                (run(d) + run(-d), from + d * run(d))
            })
            .max();
        let Some((long, end)) = end else { continue };
        let past = (end as f32 - n.y) * d as f32 / sp;
        if long as f32 >= 2.0 * sp && (0.42..=0.75).contains(&past) {
            notes[i].y += 0.5 * sp * d as f32;
            notes[i].step -= d as i32;
        }
    }
}

/// Tamaños de pentagrama de la página: el más corriente primero, cada uno con los pentagramas que lo tienen.
fn staff_sizes(staves: &[Staff]) -> Vec<(f32, Vec<usize>)> {
    if staves.is_empty() {
        return vec![];
    }
    let mut left: Vec<usize> = (0..staves.len()).collect();
    let mut sizes = Vec::new();
    while !left.is_empty() {
        left.sort_by(|&a, &b| staves[a].sp.total_cmp(&staves[b].sp));
        let sp = staves[left[left.len() / 2]].sp;
        // (en una foto o un escaneo el mismo tamaño varía un poco)
        let (own, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&&i| (staves[i].sp / sp - 1.0).abs() <= 0.08);
        sizes.push((sp, own));
        left = rest;
    }
    sizes
}

/// Cabeza de tipo suelto alrededor del trozo `c`: un óvalo inclinado casi lleno, con blanco alrededor. Devuelve su caja entera.
/// `least`: parte del óvalo que tiene que estar llena; `most`: tinta que puede haber en el anillo de fuera.
fn typed_head(bin: &[u8], w: usize, h: usize, c: &Comp, sp: f32, (least, most): (f32, f32)) -> Option<Comp> {
    let (mx, my) = (c.sx / c.area as f32, c.sy / c.area as f32);
    let reach = (0.85 * sp) as isize;
    // distancia al centro medida en óvalos: 1 en el borde
    let far = |dx: f32, dy: f32| {
        let (along, across) = (0.77 * dx - 0.64 * dy, 0.64 * dx + 0.77 * dy);
        ((along / (0.56 * sp)).powi(2) + (across / (0.42 * sp)).powi(2)).sqrt()
    };
    let slack = (0.25 * sp) as isize;
    let mut best: Option<(f32, usize, isize, isize)> = None;
    for oy in -slack..=slack {
        for ox in -slack..=slack {
            let (cx, cy) = (mx as isize + ox, my as isize + oy);
            if cx < reach || cy < reach || cx + reach >= w as isize || cy + reach >= h as isize {
                continue;
            }
            let (mut inside, mut ink, mut ring, mut spill) = (0, 0, 0, 0);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let v = bin[(cy + dy) as usize * w + (cx + dx) as usize] as usize;
                    let d = far(dx as f32, dy as f32);
                    if d <= 0.95 {
                        (inside, ink) = (inside + 1, ink + v);
                    } else if (1.12..=1.45).contains(&d) {
                        (ring, spill) = (ring + 1, spill + v);
                    }
                }
            }
            let (full, dirt) = (ink as f32 / inside as f32, spill as f32 / ring as f32);
            if full >= least && dirt <= most && best.map_or(true, |b| full - dirt > b.0) {
                best = Some((full - dirt, ink, cx, cy));
            }
        }
    }
    let (_, ink, cx, cy) = best?;
    let (rx, ry) = ((0.49 * sp) as isize, (0.48 * sp) as isize);
    Some(Comp { x0: (cx - rx) as usize, x1: (cx + rx) as usize, y0: (cy - ry) as usize, y1: (cy + ry) as usize, area: ink, sx: (cx * ink as isize) as f32, sy: (cy * ink as isize) as f32, wide_scan: false })
}

/// ¿Lo que hay en (cx, cy) es un trozo de barra, que sigue igual de alto más allá de lo que mide una cabeza?
fn beam_piece(bin: &[u8], w: usize, h: usize, cx: f32, cy: f32, sp: f32) -> bool {
    // tramo de tinta de la columna `x` que pasa por la fila `y`
    let run = |x: usize, y: usize| -> Option<(usize, usize)> {
        if bin[y * w + x] == 0 {
            return None;
        }
        let a = (0..=y).rev().take_while(|&q| bin[q * w + x] == 1).last()?;
        let b = (y..h).take_while(|&q| bin[q * w + x] == 1).last()?;
        Some((a, b))
    };
    let side = |step: isize| -> usize {
        let (mut x, mut y, mut n) = (cx as isize, cy as usize, 0);
        while x >= 0 && (x as usize) < w {
            match run(x as usize, y) {
                Some((a, b)) if (0.5 * sp..=1.05 * sp).contains(&((b - a + 1) as f32)) => y = (a + b) / 2,
                _ => break,
            }
            n += 1;
            x += step;
        }
        n
    };
    (side(1) + side(-1)) as f32 >= 1.5 * sp
}

/// Cabezas de nota con su figura y su alteración, y clave, armadura, barras y compases de cada pentagrama, buscados con
/// un espacio entre líneas de `sp` píxeles. Sólo valen las de los pentagramas `own`, los de ese tamaño.
const WORN: (f32, f32) = (0.75, 0.55);

fn read_heads(page: &Page, staves: &[Staff], sp: f32, own: &[usize]) -> Heads {
    let Page { w, h, bin, bin_line, bin_h, faint, worn } = page;
    let (w, h) = (*w, *h);
    let mut staves = staves.to_vec();

    // (los tipos gastados tienen cabezas melladas o sin un trozo)
    let (ew, eh) = if *worn { WORN } else { (0.85, 0.66) };
    let opened = open_ellipse(&bin, w, h, (ew * sp).round().max(3.0), (eh * sp).round().max(3.0));
    let (comps, runs) = split_seconds(components(&opened, w, h), &opened, &bin_line, w, h, sp);

    let mut notes: Vec<Note> = Vec::new();
    // cajas de cabezas aceptadas (para excluir sus plicas al buscar barras de compás)
    let mut head_boxes: Vec<(usize, usize, usize, usize)> = Vec::new();
    // (borde izquierdo de la cabeza, y central) de cada nota, en el mismo orden que `notes`
    let mut note_boxes: Vec<(usize, f32)> = Vec::new();
    // origen de cada nota para medir su ritmo: (x0, x1, y central, hueca)
    let mut rhy_src: Vec<(usize, usize, f32, bool)> = Vec::new();

    // Los programas antiguos de gaita escocesa dibujan cabezas más pequeñas: ni las mayores de la página llegan a 0,9 espacios
    // de alto (en los demás grabados pasan de 0,95). Sólo entonces se admiten cabezas más bajas y estrechas.
    let small_font = {
        let mut hs: Vec<f32> = comps
            .iter()
            .filter(|c| (0.8 * sp..=2.0 * sp).contains(&((c.x1 - c.x0 + 1) as f32)) && ((c.y1 - c.y0 + 1) as f32) < 1.7 * sp && c.area as f32 > 0.2 * sp * sp)
            .filter(|c| has_stem(&bin_line, w, h, c, c.sy / c.area as f32, sp))
            .map(|c| (c.y1 - c.y0 + 1) as f32 / sp)
            .collect();
        hs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        hs.len() >= 12 && hs[hs.len() * 9 / 10] < 0.91
    };
    let (min_w, min_h) = if small_font || *worn { (0.88 * sp, 0.6 * sp) } else { (1.0 * sp, 0.78 * sp) };
    // (área, ancho, alto, acorde) de cada cabeza aceptada, en el mismo orden que `head_boxes`
    let mut head_size: Vec<(usize, f32, f32, bool)> = Vec::new();
    for mut c in comps {
        // (en un libro viejo, la cabeza mellada o con la plica corta se reconoce por su forma)
        let mut typed = false;
        if *worn && ((c.x1 - c.x0) as f32) < 1.3 * sp && ((c.y1 - c.y0) as f32) < 1.3 * sp {
            if let Some(whole) = typed_head(&bin, w, h, &c, sp, (0.88, 0.3)) {
                (c, typed) = (whole, true);
            }
        }
        let cw = (c.x1 - c.x0 + 1) as f32;
        let ch = (c.y1 - c.y0 + 1) as f32;
        if (c.area as f32) < 0.33 * sp * sp || cw < min_w || cw > 2.0 * sp {
            continue;
        }
        let cx = c.sx / c.area as f32;
        let cy = c.sy / c.area as f32;
        // pentagrama más cercano dentro de su banda
        let mut best: Option<(usize, f32)> = None;
        for (i, s) in staves.iter().enumerate() {
            if cx < s.x0 || cx > s.x1 {
                continue;
            }
            if cy < s.top - REACH * s.sp || cy > s.bottom + REACH * s.sp {
                continue;
            }
            // más allá de 4 espacios sólo con línea adicional (descarta texto y dinámicas)
            if cy < s.top - 4.0 * s.sp || cy > s.bottom + 4.0 * s.sp {
                let st = ((s.bottom - cy) / (s.sp / 2.0)).round() as i32;
                if !has_ledger(&bin, &bin_line, w, h, s, st, cx) {
                    continue;
                }
            }
            let d = (cy - (s.top + s.bottom) / 2.0).abs();
            if best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        let Some((si, _)) = best else { continue };
        let si = by_ledgers(&bin, &bin_line, w, h, &staves, si, cx, cy);
        // (cerca del pentagrama basta con que se vea algo de la primera línea adicional: una letra de «D.C.» o un segno no la tienen)
        // (entre dos pentagramas puede ser la del otro)
        let s = &staves[si];
        let held = |s: &Staff| cy >= s.top - 8.0 * s.sp && cy <= s.bottom + 8.0 * s.sp && ledger_at(&bin_line, w, h, s, if cy < s.top { 10 } else { -2 }, cx, 0.7);
        if (cy < s.top - 1.4 * s.sp || cy > s.bottom + 1.4 * s.sp) && !staves.iter().any(held) {
            continue;
        }
        if !own.contains(&si) {
            continue; // sus cabezas, de otro tamaño, falsearían la típica
        }
        let is_chord = ch >= 1.7 * sp;
        // la barra gruesa de una repetición (Harmony Assistant) es tan ancha como una cabeza, pero todas sus filas miden igual
        if is_chord {
            let mut widths: Vec<usize> = (c.y0..=c.y1).map(|y| (c.x0..=c.x1).filter(|&x| opened[y * w + x] == 1).count()).collect();
            widths.sort();
            let mid = widths[widths.len() / 2];
            if widths.iter().filter(|&&v| v.abs_diff(mid) <= 1).count() as f32 > 0.8 * ch {
                continue;
            }
        }
        if !is_chord && ch < min_h {
            continue; // demasiado aplanado para ser una cabeza: trozo de barra
        }
        if !is_chord && !has_stem(&bin_line, w, h, &c, cy, sp) && !(*worn && broken_stem(&bin_line, w, h, &c, cy, sp, if typed { 1.1 } else { 1.9 }))
            // (la segunda voz de un dúo, encajada bajo la primera, puede llevar plicas de menos de dos espacios hasta su barra)
            && !(!*worn && short_beamed(&bin, w, h, &c, cy, sp) && typed_head(&bin, w, h, &c, sp, (0.97, 0.3)).is_some())
        {
            continue;
        }
        if *worn && !is_chord && beam_piece(&bin, w, h, cx, cy, sp) {
            continue;
        }
        let s = &staves[si];
        let (n_heads, row) = head_rows(&opened, w, &c, sp);
        for k in 0..n_heads {
            let yy = row(k);
            let step = step_by_ledgers(&bin_line, w, h, s, cx, yy).unwrap_or(((s.bottom - yy) / (s.sp / 2.0)).round() as i32);
            notes.push(Note { staff: si, x: cx, y: s.bottom - step as f32 * s.sp / 2.0, step, acc: None, hollow: false, stem: true, beams: 0, dots: 0, tied: false, tuplet: 0, dir: 0, lane: 0 });
            note_boxes.push((c.x0, yy));
            rhy_src.push((c.x0, c.x1, cy, false));
        }
        head_boxes.push((c.x0, c.y0, c.x1, c.y1));
        head_size.push((c.area, cw, ch, is_chord));
    }
    // Notas de adorno con barra (abcm2ps, gaita: {gde}, {GdGe}): la cabeza mide como la mitad de una normal pero
    // pasa el filtro de tamaño. Y el trozo de barra de semicorchea suelto junto a una plica (abcm2ps: «A3/2 B1/2»)
    // parece una cabeza baja. Se descartan las cabezas sueltas de menos del 55 % del área típica y del 85 % de su
    // anchura, o de menos del 78 % del área y del 80 % de la altura típicas (con bastantes cabezas para que la
    // típica sea fiable).
    {
        let lone: Vec<&(usize, f32, f32, bool)> = head_size.iter().filter(|h| !h.3).collect();
        if lone.len() >= 12 {
            // la típica se mide sólo con las cabezas grandes: en gaita los adornos pueden ser más que las notas
            // (dobles, grips, taorluaths: 2-4 adornos por nota) y la mediana de todas caería en un adorno
            let mut areas: Vec<usize> = lone.iter().map(|h| h.0).collect();
            areas.sort();
            let p90 = areas[areas.len() * 9 / 10] as f32;
            let big: Vec<&&(usize, f32, f32, bool)> = lone.iter().filter(|h| h.0 as f32 >= 0.7 * p90).collect();
            let med = |f: &dyn Fn(&(usize, f32, f32, bool)) -> f32| -> f32 {
                let mut v: Vec<f32> = big.iter().map(|h| f(h)).collect();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                v[v.len() / 2]
            };
            let (ma, mw, mh) = (med(&|h| h.0 as f32), med(&|h| h.1), med(&|h| h.2));
            // (en un libro antiguo las cabezas son tipos inclinados, y las que tocan una línea salen bastante mayores)
            let (few, low) = if *worn { (0.45, 0.55) } else { (0.6, 0.78) };
            let small: Vec<(usize, usize, usize, usize)> = head_boxes
                .iter()
                .zip(head_size.iter())
                .filter(|(_, hs)| !hs.3 && ((hs.0 as f32) < few * ma && hs.1 < 0.85 * mw || (hs.0 as f32) < low * ma && hs.2 < 0.8 * mh))
                .map(|(b, _)| *b)
                .collect();
            if !small.is_empty() {
                // (se mira también la altura: el trozo de barra puede ocupar justo las mismas columnas que la cabeza de su plica)
                let keep: Vec<bool> = rhy_src.iter().map(|r| !small.iter().any(|b| b.0 == r.0 && b.2 == r.1 && r.2 >= b.1 as f32 && r.2 <= b.3 as f32)).collect();
                let mut k = keep.iter();
                notes.retain(|_| *k.next().unwrap());
                let mut k = keep.iter();
                note_boxes.retain(|_| *k.next().unwrap());
                let mut k = keep.iter();
                rhy_src.retain(|_| *k.next().unwrap());
                head_boxes.retain(|b| !small.contains(b));
            }
        }
    }

    // (en un libro viejo las plicas van a trozos: se sueldan antes de medir las figuras)
    let (bin, bin_line) = if *worn {
        let (mut a, mut b) = (bin.to_vec(), bin_line.to_vec());
        for r in &rhy_src {
            if let Some((x, y0, y1)) = split_stem(&bin_line, w, h, r.0, r.1, r.2, sp) {
                (y0..=y1).for_each(|y| (a[y * w + x], b[y * w + x]) = (1, 1));
            }
        }
        (std::borrow::Cow::Owned(a), std::borrow::Cow::Owned(b))
    } else {
        (std::borrow::Cow::Borrowed(&bin[..]), std::borrow::Cow::Borrowed(&bin_line[..]))
    };
    let clean0 = remove_staff_lines(&bin, w, h, &staves);
    let comps0 = components(&clean0, w, h);
    // Indicación de tempo encima del pentagrama («♩ = 85», «♩. = 100»): su figura no es una nota
    // (el «=» se busca en la imagen sin limpiar: una de sus rayas puede caer donde iría una línea adicional y borrarse)
    let equals = find_equals(&components(&bin, w, h), sp);
    {
        let keep: Vec<bool> = rhy_src.iter().zip(notes.iter()).map(|(r, n)| !tempo_figure(&equals, r.0, r.1, r.2, &staves[n.staff], &rhy_src)).collect();
        if keep.contains(&false) {
            let gone: Vec<(usize, usize)> = rhy_src.iter().zip(&keep).filter(|(_, k)| !**k).map(|(r, _)| (r.0, r.1)).collect();
            let gone_y: Vec<f32> = rhy_src.iter().zip(&keep).filter(|(_, k)| !**k).map(|(r, _)| r.2).collect();
            let mut k = keep.iter();
            notes.retain(|_| *k.next().unwrap());
            let mut k = keep.iter();
            note_boxes.retain(|_| *k.next().unwrap());
            let mut k = keep.iter();
            rhy_src.retain(|_| *k.next().unwrap());
            head_boxes.retain(|b| !gone.iter().zip(&gone_y).any(|(g, &y)| *g == (b.0, b.2) && y >= b.1 as f32 && y <= b.3 as f32));
        }
    }

    // Signos entre paréntesis, ya sueltos de las cabezas macizas: sus huecos no son cabezas
    let bracketed: Vec<Sign> = {
        let loose = without_heads(&clean0, w, h, &staves, &notes, &head_boxes);
        let marks = components(&loose, w, h);
        let mut signs = find_signs(&marks, &loose, w, sp);
        widen_to_brackets(&mut signs, &marks, &loose, w, sp);
        signs.into_iter().filter(|g| (g.x1 - g.x0) as f32 >= 1.5 * sp).collect()
    };
    // (y los que las líneas del pentagrama parten en trozos)
    let (broken, whole_signs) = signs_across_lines(&bin, &clean0, w, h, &staves, sp);

    // Los ♯ y ♮ altos de la letra manuscrita, enteros y sueltos: una de sus franjas parece una cabeza con plica, y el blanco que queda entre
    // uno y el silencio de al lado, una blanca
    let tall_signs: Vec<Comp> = {
        // (sin los restos de las líneas del pentagrama, que los unen con lo de al lado)
        let mut img = clean0.clone();
        for x in 0..w {
            for r in runs_in(&clean0, w, x, 0, h - 1).iter().filter(|r| ((r.1 - r.0 + 1) as f32) < 0.35 * sp) {
                (r.0..=r.1).for_each(|y| img[y * w + x] = 0);
            }
        }
        components(&img, w, h)
            .into_iter()
            .filter(|c| {
                let b = (c.x0, c.y0, c.x1, c.y1);
                (0.9..1.35).contains(&((c.x1 - c.x0 + 1) as f32 / sp)) && (3.6..4.6).contains(&((c.y1 - c.y0 + 1) as f32 / sp)) && leaning_sharp(&img, w, b, sp) || tall_natural(&img, w, b, sp)
            })
            .collect()
    };
    // (ni el corchete ancho de una corchea, pegado a la punta de su plica: por encima de una cabeza con la plica a la izquierda no sigue)
    let tips: Vec<(usize, usize, f32)> = rhy_src.iter().filter_map(|r| {
        let s = stem_run(&bin_line, w, h, r.0, r.1, r.2, sp)?;
        (s.0 as f32 > (r.0 + r.1) as f32 / 2.0 && r.2 - s.1 as f32 >= 2.4 * sp).then_some((s.0, s.1, r.2))
    }).collect();
    let on_flag = |r: &(usize, usize, f32, bool)| tips.iter().any(|&(x, tip, y)| {
        let cx = (r.0 + r.1) as f32 / 2.0;
        r.0 + 2 >= x && (0.3 * sp..1.0 * sp).contains(&(cx - x as f32)) && (0.6 * sp..1.8 * sp).contains(&(r.2 - tip as f32)) && y - r.2 >= 1.2 * sp
            // (la esquina de arriba, junto a la plica, está llena; la de una cabeza, vacía)
            && ((r.2 - 0.6 * sp).max(0.0) as usize..=r.2 as usize).all(|q| bin_line[q * w + (x + ((0.3 * sp) as usize).max(3)).min(w - 1)] == 1)
    });
    let flags: Vec<bool> = rhy_src.iter().map(|r| rhy_src.iter().filter(|q| *q == r).count() == 1 && on_flag(r)).collect();
    if !tall_signs.is_empty() || flags.contains(&true) {
        let gone: Vec<(usize, usize, f32)> = rhy_src.iter().zip(&flags).filter(|(_, f)| **f).map(|(r, _)| (r.0, r.1, r.2)).collect();
        head_boxes.retain(|b| !gone.iter().any(|g| (g.0, g.1) == (b.0, b.2) && g.2 >= b.1 as f32 && g.2 <= b.3 as f32));
        let keep: Vec<bool> = rhy_src.iter().zip(&flags).map(|(r, f)| !f && !tall_signs.iter().any(|c| r.0 + 2 >= c.x0 && r.1 <= c.x1 + 2 && r.2 > c.y0 as f32 && r.2 < c.y1 as f32)).collect();
        let mut k = keep.iter();
        notes.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        note_boxes.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        rhy_src.retain(|_| *k.next().unwrap());
        head_boxes.retain(|b| !tall_signs.iter().any(|c| b.0 + 2 >= c.x0 && b.2 <= c.x1 + 2 && b.1 + 2 >= c.y0 && b.3 <= c.y1 + 2));
    }

    // Cabezas huecas (blancas y redondas)
    // el cuadrado central de un sostenido es un hueco cerrado: no es una blanca
    let found_hollows = detect_hollow(&bin_h, &faint, &bin_line, w, h, &staves, sp);
    let holes: Vec<(f32, f32)> = found_hollows.iter().map(|o| (o.cx, o.cy)).collect();
    let gaps: Vec<(f32, f32, bool)> = found_hollows.iter().map(|o| (o.cx, o.cy, o.wedge)).collect();
    let hollows: Vec<Hollow> = found_hollows
        .into_iter()
        .filter(|hh| hh.pen || stacked(&bin, w, h, hh, &holes, sp) || !sharp_like(&bin, w, h, &Comp { x0: hh.x0, y0: hh.y0, x1: hh.x1, y1: hh.y1, area: 0, sx: 0.0, sy: 0.0, wide_scan: false }, hh.cy, sp, staves.iter().any(|s| s.wavy)))
        .filter(|hh| !flat_like(&bin_line, w, h, hh, sp))
        // (ni el blanco entre el palo de un bemol y la ligadura que lo cruza, encima de la panza)
        .filter(|hh| !above_belly(&bin_line, w, h, hh, sp))
        .filter(|hh| !between_poles(&bin, w, h, hh, sp))
        .filter(|hh| !after_sign(&bin, w, h, hh, &gaps, sp))
        // (ni el de un ♯ pegado a una barra o a una ligadura, delante de su nota)
        .filter(|hh| !rhy_src.iter().any(|r| {
            let gap = r.0 as f32 - hh.cx;
            (0.0..2.2 * sp).contains(&gap) && (r.2 - hh.cy).abs() < 1.2 * sp && tied_sharp(&clean0, w, h, r.0, r.2, sp).is_some_and(|g| hh.cx >= g.x0 as f32 && hh.cx <= g.x1 as f32)
        }))
        .filter(|hh| hh.pen || !beside_arpeggio(&comps0, &clean0, w, hh, sp))
        .filter(|hh| !bracketed.iter().chain(&broken).any(|g| hh.cx > g.x0 as f32 && hh.cx < g.x1 as f32 && (hh.cy - g.center).abs() < 1.3 * sp))
        .filter(|hh| !flag_at_barline(&bin, w, h, &staves, hh, sp))
        // (en las puntas de un signo sólo hay un palo: si allí hay un hueco, el «signo» es la plica de esa blanca con las rayas de un trémolo)
        .filter(|hh| !tall_signs.iter().any(|c| (hh.x1.min(c.x1) as f32 - hh.x0.max(c.x0) as f32) > 0.3 * sp && (hh.cy - (c.y0 + c.y1) as f32 / 2.0).abs() < 1.2 * sp))
        // el blanco que queda entre una alteración y su nota, a la misma altura y casi encima de ella, tampoco
        .filter(|hh| !notes.iter().any(|n| (n.x - hh.cx).abs() < sp && (n.y - hh.cy).abs() < 0.3 * sp))
        .collect();
    // cabezas ya vistas (macizas y huecas): un grupo ancho de la cabecera que tenga una no es armadura
    let heads_xy: Vec<(f32, f32)> = notes.iter().map(|n| (n.x, n.y)).chain(hollows.iter().map(|hh| (hh.cx, hh.cy))).collect();
    let mut header_ends: Vec<Option<usize>> = staves.iter().map(|st| header_end(&clean0, w, h, st, &heads_xy, notes.len())).collect();
    // si en un pentagrama no se pudo medir el encabezado, se usa el más corto de los otros con el mismo margen
    // izquierdo (no el primero que salga: en gaita, el adorno de la primera nota puede alargar el de otro pentagrama
    // y entonces se comería la primera nota de éste)
    // (en una foto, el trazo izquierdo de una clave manuscrita queda suelto y parece ella: ni una clave ni una nota son tan estrechas)
    let wide = |i: usize, x: usize| x as f32 - staves[i].x0 >= 2.5 * staves[i].sp;
    if header_ends.iter().enumerate().filter(|(i, e)| e.is_some_and(|x| wide(*i, x))).count() * 2 >= header_ends.len() {
        for (i, e) in header_ends.iter_mut().enumerate() {
            if staves[i].wavy && e.is_some_and(|x| x as f32 - staves[i].x0 <= 1.0 * staves[i].sp) {
                *e = None;
            }
        }
    }
    let measured = header_ends.clone();
    for i in 0..header_ends.len() {
        if header_ends[i].is_none() {
            header_ends[i] = (0..staves.len())
                .filter(|&j| j != i && (staves[j].x0 - staves[i].x0).abs() < 3.0 && (staves[j].sp - staves[i].sp).abs() < 1.0)
                .filter_map(|j| measured[j])
                .min();
            // (en una foto torcida los pentagramas no empiezan en la misma columna: vale lo que mide el encabezado desde el borde)
            // (si nadie más empieza ahí, el borde está mal medido)
            let near = |j: usize, k: f32| j != i && (staves[j].x0 - staves[i].x0).abs() < k * staves[i].sp;
            if header_ends[i].is_none() && staves[i].wavy && (0..staves.len()).any(|j| near(j, 0.8)) {
                header_ends[i] = (0..staves.len())
                    .filter(|&j| near(j, 1.5) && (staves[j].sp - staves[i].sp).abs() < 1.0)
                    .filter_map(|j| measured[j].map(|x| (x as f32 - staves[j].x0 + staves[i].x0).max(0.0) as usize))
                    .min();
            }
        }
    }
    // (donde se ve el dibujo de la clave no hay notas: en un escaneo sus rizos parecen blancas)
    let drawn: Vec<Option<f32>> = staves
        .iter()
        .map(|s| if s.wavy && !s.worn { clef::opening(&bin, w, h, (s.x0, s.top, s.sp), None).filter(|c| c.1 >= 0.4 && c.2 >= 0.08).map(|c| c.3 - 0.5 * s.sp) } else { None })
        .collect();
    for (e, x) in header_ends.iter_mut().zip(&drawn) {
        if let Some(x) = x {
            *e = Some(e.unwrap_or(0).max(*x as usize));
        }
    }
    for hh in hollows {
        let Some(si) = staff_of(&staves, hh.cx, hh.cy) else { continue };
        let si = by_ledgers(&bin, &bin_line, w, h, &staves, si, hh.cx, hh.cy);
        let s = &staves[si];
        let step = step_by_ledgers(&bin_line, w, h, s, hh.cx, hh.cy).unwrap_or(((s.bottom - hh.cy) / (s.sp / 2.0)).round() as i32);
        let ny = s.bottom - step as f32 * s.sp / 2.0;
        if notes.iter().any(|n| n.staff == si && (n.x - hh.cx).abs() < 0.7 * sp && (n.y - ny).abs() < 0.7 * sp) {
            continue;
        }
        // el hueco entre una plica y el puntillo de su nota no es una cabeza (la de una segunda va más separada)
        if s.wavy && notes.iter().any(|n| {
            !n.hollow && n.staff == si && (0.75..1.05).contains(&((hh.cx - n.x) / s.sp)) && (0.25..0.7).contains(&((n.y - hh.cy) / s.sp)) && {
                let rows = || (n.y - 2.2 * s.sp).max(0.0) as usize..n.y as usize;
                ((n.x + 0.35 * s.sp) as usize..(n.x + 0.8 * s.sp) as usize).any(|x| x < w && rows().all(|y| bin_line[y * w + x] == 1))
            }
        }) {
            continue;
        }
        if !has_ledger(&bin, &bin_line, w, h, s, step, hh.cx) || in_word(&comps0, &hh, s) || chord_letter(&bin, w, h, &hh, s) || tempo_figure(&equals, hh.x0, hh.x1, hh.cy, s, &rhy_src) {
            continue;
        }
        if let Some(hx) = header_ends[si] {
            if hh.cx <= hx as f32 + 0.3 * s.sp {
                continue; // clave, armadura o compás: sus óvalos no son notas
            }
        }
        notes.push(Note { staff: si, x: hh.cx, y: ny, step, acc: None, hollow: true, stem: false, beams: 0, dots: 0, tied: false, tuplet: 0, dir: 0, lane: 0 });
        note_boxes.push((hh.x0, hh.cy));
        rhy_src.push((hh.x0, hh.x1, hh.cy, true));
        head_boxes.push((hh.x0, hh.y0, hh.x1, hh.y1));
    }

    for (i, s) in staves.iter_mut().enumerate() {
        let _ = i;
        s.barlines = find_barlines(&bin, &bin_line, w, h, s, &head_boxes);
        if *worn {
            // (el palo de la clave, repasado, parece una barra)
            s.barlines.retain(|&x| x < s.x0 + 0.5 * s.sp || x > s.x0 + 4.0 * s.sp);
        }
    }

    // Clave y armadura de cada pentagrama
    let clean = remove_staff_lines(&bin, w, h, &staves);
    for s in staves.iter_mut() {
        s.repeats = find_repeats(&clean, w, h, s);
        s.voltas = find_voltas(&clean, w, h, s);
    }
    for si in 0..staves.len() {
        let first_x = notes
            .iter()
            .filter(|n| n.staff == si && drawn[si].is_none_or(|x| n.x > x))
            .map(|n| n.x)
            .fold(f32::INFINITY, f32::min);
        let (clef, key) = detect_clef_key(&bin, &clean, w, h, &comps0, &staves[si], first_x);
        staves[si].clef = clef;
        staves[si].key = key;
    }
    keys_by_drawing(&bin, &bin_line, w, h, &mut staves);
    let mut key = 0;
    for si in 0..staves.len() {
        let heads: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].staff == si).map(|i| note_boxes[i].0.saturating_sub(if notes[i].hollow { (0.4 * staves[si].sp) as usize } else { 0 })).collect();
        staves[si].clefs = clef_changes(&bin, &clean, w, h, &comps0, &staves[si]);
        key = staves[si].key.unwrap_or(key);
        staves[si].keys = key_changes(&bin, &clean, w, h, &staves[si], &heads, &bracketed, key);
        key = staves[si].keys.last().map_or(key, |k| k.1);
    }

    // Alteraciones: cada signo se asigna a la nota cuya altura esté más cerca de su centro
    // (importa en los acordes, donde varias notas comparten la misma ventana de búsqueda).
    // (en una segunda, la cabeza de la derecha tiene su alteración a la izquierda de la otra, y la de la izquierda su
    // puntillo a la derecha de la otra: se busca desde los bordes de las dos)
    let edges: Vec<(usize, usize)> = (0..notes.len())
        .map(|i| {
            let sp = staves[notes[i].staff].sp;
            let pair = (0..notes.len()).filter(|&j| notes[j].staff == notes[i].staff && is_second((rhy_src[i].0, note_boxes[i].1), (rhy_src[j].0, note_boxes[j].1), sp));
            // (en un acorde la de la izquierda es la de abajo; si es la de arriba son dos voces, cada una con su puntillo)
            let (a, b) = pair.fold((rhy_src[i].0, rhy_src[i].1), |(a, b), j| {
                let chord = note_boxes[i].1 > note_boxes[j].1;
                (a.min(rhy_src[j].0), if chord { b.max(rhy_src[j].1) } else { b })
            });
            // (y si la segunda la forman otras dos notas del mismo acorde, los puntillos de todas van detrás de la de la derecha)
            let same = |j: usize| notes[j].staff == notes[i].staff && (note_boxes[j].1 - note_boxes[i].1).abs() <= 4.5 * sp;
            let past = (0..notes.len())
                .filter(|&k| same(k) && rhy_src[k].0.abs_diff(rhy_src[i].0) as f32 <= 0.25 * sp)
                .flat_map(|k| (0..notes.len()).filter(move |&j| same(j) && j != k).map(move |j| (k, j)))
                .filter(|&(k, j)| rhy_src[j].0 > rhy_src[k].0 + (0.6 * sp) as usize && note_boxes[k].1 > note_boxes[j].1 && is_second((rhy_src[k].0, note_boxes[k].1), (rhy_src[j].0, note_boxes[j].1), sp))
                .map(|(_, j)| rhy_src[j].1)
                .max();
            (a, b.max(past.unwrap_or(0)))
        })
        .collect();
    let found: Vec<Option<(String, f32)>> = (0..notes.len())
        .map(|i| detect_accidental(&bin, &clean0, w, h, edges[i].0, note_boxes[i].1, &staves[notes[i].staff], &head_boxes))
        // (la plica de una nota de adorno y el palo de su becuadro tampoco son un ♯: en medio está su cabeza, maciza)
        .enumerate()
        .map(|(i, f)| f.filter(|(k, _)| k != "#" || !small_head_before(&bin, w, h, edges[i].0, note_boxes[i].1, staves[notes[i].staff].sp)))
        .collect();
    // (ni una clave en mitad del pentagrama ni los corchetes de un adorno son una alteración)
    let not_sign: Vec<&Comp> = comps0
        .iter()
        .filter(|c| (c.x1 - c.x0 + 1) as f32 >= 1.4 * sp && (c.y1 - c.y0 + 1) as f32 >= 1.8 * sp && ((c.x1 - c.x0 + 1) as f32) < 3.6 * sp)
        .filter(|c| {
            let clef = staff_of(&staves, (c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0).is_some_and(|i| clef_like(&clean0, w, &comps0, c, &staves[i]));
            // la plica del adorno, con su cabeza a la izquierda, al pie
            let grace = |x: usize, foot: usize| {
                let (xa, xb) = (x.saturating_sub((0.65 * sp) as usize), x.saturating_sub((0.2 * sp) as usize));
                // (más alta que una línea adicional)
                let rows = foot.saturating_sub((0.5 * sp) as usize)..=foot;
                let ink: usize = rows.clone().map(|y| clean0[y * w + xa..=y * w + xb].iter().filter(|&&p| p == 1).count()).sum();
                ink * 2 > rows.count() * (xb - xa + 1)
            };
            clef || (c.x1 - c.x0 + 1) as f32 <= 2.1 * sp && (c.x0..=c.x0 + (0.9 * sp) as usize).any(|x| [&clean0[..], &bin[..]].iter().any(|img| runs_in(img, w, x, c.y0, c.y1).iter().any(|&(a, b)| (b - a + 1) as f32 >= 1.9 * sp && grace(x, b) && !(c.x0..x.saturating_sub((0.3 * sp) as usize)).any(|q| runs_in(img, w, q, a, b).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 1.0 * sp)))))
        })
        .collect();
    let found: Vec<Option<(String, f32)>> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| f.filter(|&(_, y)| !not_sign.iter().any(|c| c.x1 < edges[i].0 && (edges[i].0 - c.x1) as f32 <= 1.6 * sp && y >= c.y0 as f32 && y <= c.y1 as f32)))
        .collect();
    // (ni el adorno tachado cuya ligadura toca la nota: el palo del supuesto bemol acaba en una cabeza, pegada a su izquierda)
    let found: Vec<Option<(String, f32)>> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            f.filter(|(kind, y)| {
                let (e, sp, y) = (edges[i].0, staves[notes[i].staff].sp, *y as usize);
                let from = |k: f32| e.saturating_sub((k * sp) as usize);
                let headed = |x: usize| {
                    let (a, b) = (y.saturating_sub((2.5 * sp) as usize), (y + (1.8 * sp) as usize).min(h - 1));
                    runs_in(&bin, w, x, a, b).iter().any(|&(a, b)| {
                        let n = (0.25 * sp) as usize;
                        // (un doble bemol tiene otro palo a la izquierda)
                        let twin = (x - (1.0 * sp) as usize..x - (0.3 * sp) as usize).any(|x| runs_in(&bin, w, x, a, b).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 1.4 * sp));
                        !twin &&
                        (b - a + 1) as f32 >= 1.9 * sp && a <= y && b >= y && b > n && (b - n..b).all(|q| (x - (0.65 * sp) as usize..x).all(|x| clean0[q * w + x] == 1) && clean0[q * w + x - (1.0 * sp) as usize] == 0)
                    })
                };
                kind != "b" || !(from(1.9).max((1.1 * sp) as usize)..from(0.2)).any(headed)
            })
        })
        .collect();
    // (ni la punta del corchete de la nota de antes, un bemol: es del mismo trazo que su plica y su cabeza)
    let found: Vec<Option<(String, f32)>> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            f.filter(|(kind, _)| {
                let (edge, y, sp) = (edges[i].0 as f32, note_boxes[i].1, staves[notes[i].staff].sp);
                let near = |c: &&Comp| (c.x1 as f32) < edge + 2.0 && c.x1 as f32 > edge - 1.3 * sp && (c.y1 - c.y0) as f32 >= 1.6 * sp && (c.y0 as f32) < y + 0.5 * sp && c.y1 as f32 > y - sp;
                // (un grupo entero, con sus barras, no es un corchete)
                let flagged = |c: &Comp| ((c.x1 - c.x0) as f32) < 4.0 * sp && (0..notes.len()).any(|j| j != i && !notes[j].hollow && notes[j].x > c.x0 as f32 && notes[j].x < c.x1 as f32 && note_boxes[j].1 > c.y0 as f32 && note_boxes[j].1 < c.y1 as f32);
                let marks: Vec<&Comp> = comps0.iter().filter(near).collect();
                // (ni la plica que baja de la otra voz, pegada a una blanca)
                let hung = || (0..notes.len()).any(|j| {
                    j != i && notes[j].staff == notes[i].staff && note_boxes[j].1 < y - 1.5 * sp
                        && (edges[j].0.saturating_sub((0.4 * sp) as usize)..edges[j].0 + 3).any(|x| (x as f32) < edge && x as f32 > edge - 1.3 * sp && ((note_boxes[j].1 + 0.6 * sp) as usize..=(y as usize).min(h - 1)).all(|q| bin_line[q * w + x] == 1))
                });
                kind != "b" || if marks.is_empty() { !hung() } else { !marks.iter().all(|c| flagged(c)) }
            })
        })
        .collect();
    // (ni el arco que cierra el compás «C» manuscrito, más alto que el pentagrama y más ancho que un becuadro)
    let arcs: Vec<&Comp> = comps0.iter().filter(|c| (1.25 * sp..1.85 * sp).contains(&((c.x1 - c.x0 + 1) as f32)) && (4.6 * sp..5.8 * sp).contains(&((c.y1 - c.y0 + 1) as f32)) && (c.area as f32) < 0.45 * ((c.x1 - c.x0 + 1) * (c.y1 - c.y0 + 1)) as f32).collect();
    let found: Vec<Option<(String, f32)>> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| f.filter(|(k, y)| k != "n" || !arcs.iter().any(|c| c.x1 < edges[i].0 && (edges[i].0 - c.x1) as f32 <= 1.6 * sp && *y > c.y0 as f32 && *y < c.y1 as f32 && comps0.iter().any(|o| o.x1 as f32 <= c.x0 as f32 + 0.6 * sp && o.x1 as f32 >= c.x0 as f32 - 0.8 * sp && (1.9 * sp..3.2 * sp).contains(&((o.y1 - o.y0 + 1) as f32)) && o.y0 > c.y0 && o.y1 < c.y1))))
        .collect();
    // (la altura de un bemol es la de su panza, más abajo que la mitad del signo)
    let found: Vec<Option<(String, f32)>> = found.into_iter().enumerate().map(|(i, f)| f.map(|(k, y)| if k == "b" { (k, y + 0.65 * staves[notes[i].staff].sp) } else { (k, y) })).collect();
    // Signos enteros: cada uno es de la nota de su misma altura, aunque en un acorde vayan escalonados en varias columnas
    let mut loose = without_heads(&clean0, w, h, &staves, &notes, &head_boxes);
    // (el trocito de línea que queda entre una barra de compás y un signo muy cercano los une: fuera)
    for s in &staves {
        let thin = (0.25 * s.sp) as usize;
        for &b in &s.barlines {
            for x in b as usize + 1..((b + 0.8 * s.sp) as usize).min(w) {
                for k in 0..5 {
                    let y = (s.top + k as f32 * (s.bottom - s.top) / 4.0) as usize;
                    let Some(y) = (y.saturating_sub(1)..=(y + 1).min(h - 1)).find(|&y| loose[y * w + x] == 1) else { continue };
                    let a = (0..=y).rev().take_while(|&y| loose[y * w + x] == 1).last().unwrap_or(y);
                    let z = (y..h).take_while(|&y| loose[y * w + x] == 1).last().unwrap_or(y);
                    if z - a < thin {
                        (a..=z).for_each(|y| loose[y * w + x] = 0);
                    }
                }
            }
        }
    }
    let loose_comps = components(&loose, w, h);
    let mut signs = find_signs(&loose_comps, &loose, w, sp);
    widen_to_brackets(&mut signs, &loose_comps, &loose, w, sp);
    // (la plica con su corchete, sin la cabeza, parece un bemol: el palo es la plica de una nota)
    signs.retain(|g| {
        g.kind != "b" || !(0..notes.len()).any(|j| {
            let sp = staves[notes[j].staff].sp;
            (rhy_src[j].1 as f32 - g.x0 as f32).abs() < 0.4 * sp && (note_boxes[j].1 - g.center).abs() < 2.0 * sp
                && stem_run(&bin_line, w, h, rhy_src[j].0, rhy_src[j].1, note_boxes[j].1, sp).is_some_and(|s| s.0 as f32 > notes[j].x && s.0.abs_diff(g.x0) <= (0.12 * sp).ceil() as usize && (s.1 as f32) < note_boxes[j].1 - 2.0 * sp)
        })
    });
    // (ni la blanca de la otra voz, con su plica)
    let on_head = |g: &Sign| notes.iter().any(|n| n.x > g.x0 as f32 - 0.3 * sp && n.x < g.x1 as f32 + 0.3 * sp && (n.y - g.center).abs() < 2.5 * sp);
    // (los que van entre paréntesis y partidos por las líneas, en lugar de lo que se haya leído de sus trozos)
    let broken: Vec<Sign> = broken.into_iter().filter(|g| !on_head(g)).collect();
    signs.retain(|g| g.kind != "b" || !on_head(g));
    signs.retain(|g| !broken.iter().any(|b| g.x0.max(b.x0) < g.x1.min(b.x1) && (g.center - b.center).abs() < 1.2 * sp));
    signs.extend(broken.iter().map(|g| Sign { ..*g }));
    // (y los ♯ y ♮ a los que tocan por arriba una ligadura o por abajo una barra: se miran sólo a la altura de la nota)
    let mut whole_signs = whole_signs;
    for i in (0..notes.len()).filter(|&i| found[i].is_none()) {
        let st = &staves[notes[i].staff];
        if let Some(g) = tied_sharp(&clean0, w, h, edges[i].0, notes[i].y, st.sp).or_else(|| tied_natural(&clean0, w, h, edges[i].0, notes[i].y, st.sp)) {
            let same = |o: &Sign| o.x0 <= g.x1 && o.x1 >= g.x0 && (o.center - g.center).abs() < 1.5 * st.sp;
            // (el mismo signo, leído con el trozo de ligadura que llega hasta la nota)
            signs.retain(|o| !(same(o) && o.kind == g.kind && o.x1 >= edges[i].0));
            if !whole_signs.iter().any(same) {
                whole_signs.push(g);
            }
        }
    }
    // (y los que un resto de línea une con otro, si están a la altura justa de una nota)
    for g in &whole_signs {
        let read = signs.iter().any(|o| g.x0.max(o.x0) < g.x1.min(o.x1) && (g.center - o.center).abs() < 1.5 * sp);
        let beside = (0..notes.len()).any(|i| {
            let st = &staves[notes[i].staff];
            let gap = edges[i].0 as f32 - g.x1 as f32;
            found[i].is_none() && (notes[i].y - g.center).abs() <= 0.35 * st.sp && (0.0..=2.6 * st.sp).contains(&gap)
                && header_ends[notes[i].staff].is_none_or(|hx| g.x0 > hx) && !st.barlines.iter().any(|&b| b > g.x0 as f32 - 0.3 * st.sp && b < edges[i].0 as f32)
        });
        if !read && beside && !on_head(g) {
            signs.push(Sign { ..*g });
        }
    }
    // los signos de un cambio de armadura no son de la nota que sigue
    let in_key = |x: f32, s: &Staff| s.keys.iter().any(|&(end, _)| x <= end + 2.0 && !s.barlines.iter().any(|&b| b > x && b < end));
    // (la cabeza de una voz, apartada a la derecha por la de la otra, una tercera más arriba o más abajo, tiene el suyo detrás de las dos)
    let lefts: Vec<(usize, usize)> = (0..notes.len())
        .map(|i| {
            let sp = staves[notes[i].staff].sp;
            let aside = |j: &usize| {
                let (dx, dy) = ((notes[i].x - notes[*j].x) / sp, (note_boxes[*j].1 - note_boxes[i].1).abs() / sp);
                notes[*j].staff == notes[i].staff && (0.85..1.6).contains(&dx) && (0.35..1.3).contains(&dy)
            };
            ((0..notes.len()).filter(aside).map(|j| edges[j].0).fold(edges[i].0, usize::min), edges[i].1)
        })
        .collect();
    let mut owners = sign_owners(&signs, &staves, &header_ends, &notes, &lefts, &note_boxes);
    // (los que han quedado algo más lejos, con un paréntesis en medio: de la primera nota que venga detrás, si está a su
    // altura justa y no tiene otro)
    for k in 0..signs.len() {
        let g = &signs[k];
        // (ni una cifra del compás ni una letra de «Ped.»)
        if owners[k].is_some() || g.kind == "b" || (g.x1 - g.x0) as f32 > 1.6 * sp {
            continue;
        }
        // (ni los de un cambio de armadura, que van en fila)
        if signs.iter().enumerate().any(|(j, o)| j != k && owners[j].is_none() && o.x0.max(g.x0).saturating_sub(o.x1.min(g.x1)) as f32 <= 1.2 * sp && (o.center - g.center).abs() <= 4.0 * sp) {
            continue;
        }
        let next = (0..notes.len())
            .filter(|&i| edges[i].0 > g.x1 && (edges[i].0 - g.x1) as f32 <= 2.0 * sp && (notes[i].y - g.center).abs() <= 4.0 * sp && staff_of(&staves, g.x1 as f32, g.center) == Some(notes[i].staff))
            .min_by_key(|&i| edges[i].0);
        let Some(first) = next else { continue };
        let st = &staves[notes[first].staff];
        let own = (0..notes.len()).find(|&i| notes[i].staff == notes[first].staff && edges[i].0.abs_diff(edges[first].0) as f32 <= 0.5 * sp && (notes[i].y - g.center).abs() <= 0.35 * sp);
        let clear = !st.barlines.iter().any(|&b| b > g.x0 as f32 - 0.3 * sp && b < edges[first].0 as f32) && header_ends[notes[first].staff].is_none_or(|hx| g.x0 > hx);
        // (el paréntesis, entre el signo y la nota: sin él sería el corchete de la nota de antes o la armadura)
        let bracket = (g.x1 + 2..edges[first].0.saturating_sub((0.3 * sp) as usize)).any(|x| runs_in(&bin_line, w, x, (g.center - 1.3 * sp).max(0.0) as usize, ((g.center + 1.3 * sp) as usize).min(h - 1)).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.6 * sp));
        if let Some(i) = own.filter(|&i| clear && bracket && found[i].is_none() && !owners.contains(&Some(i))) {
            owners[k] = Some(i);
        }
    }
    for (g, o) in signs.iter().zip(&owners) {
        if let Some(i) = o.filter(|&i| !in_key(g.x1 as f32, &staves[notes[i].staff])) {
            notes[i].acc = Some(g.kind.to_string());
        }
    }
    for i in 0..notes.len() {
        let Some((kind, center)) = &found[i] else { continue };
        // lo que vio esta nota ya es un signo de otra
        let taken = signs.iter().zip(&owners).any(|(g, o)| {
            let near = |x: f32| x >= edges[i].0 as f32 - 1.7 * sp && x <= edges[i].0 as f32;
            o.is_some() && near(g.x1 as f32) && (g.center - center).abs() < 1.5 * sp
        });
        // (ni el hueco entre dos sostenidos, uno encima del otro, que son de otras notas del acorde)
        let taken = taken || kind == "n" && [-1.0f32, 1.0].iter().all(|d| signs.iter().zip(&owners).any(|(g, o)| {
            let gap = edges[i].0 as f32 - g.x1 as f32;
            o.is_some() && g.kind != "n" && (-0.8 * sp..=1.7 * sp).contains(&gap) && (1.2 * sp..2.2 * sp).contains(&(d * (g.center - center)))
        }));
        if notes[i].acc.is_some() || taken || in_key(edges[i].0 as f32 - 1.7 * sp, &staves[notes[i].staff]) {
            continue;
        }
        // (ni las dos cifras del compás, que van justo delante de la nota y llenan el pentagrama de arriba abajo)
        let meter = {
            let s = &staves[notes[i].staff];
            let (xa, xb) = (edges[i].0.saturating_sub((1.7 * s.sp) as usize), edges[i].0.saturating_sub((0.3 * s.sp) as usize));
            let line = |x: usize| s.barlines.iter().any(|&b| (b - x as f32).abs() <= 0.3 * s.sp) || runs_in(&bin_line, w, x, s.top as usize, (s.bottom as usize).min(h - 1)).iter().any(|r| (r.1 - r.0) as f32 >= 3.6 * s.sp);
            let xs: Vec<usize> = (xa..xb).filter(|&x| !line(x)).collect();
            let rows = |a: f32, b: f32| (a.max(0.0) as usize..=(b as usize).min(h - 1)).filter(|&y| xs.iter().any(|&x| clean0[y * w + x] == 1)).count() as f32;
            // (un becuadro manuscrito es igual de alto, pero la mitad de estrecho; y dos signos en escalera ya se han leído)
            let inked = |x: usize| (s.top as usize..=(s.bottom as usize).min(h - 1)).filter(|&y| clean0[y * w + x] == 1).count() as f32 >= 0.3 * s.sp;
            let cols: Vec<usize> = (xa.saturating_sub((1.3 * s.sp) as usize)..xb).rev().filter(|&x| inked(x)).collect();
            let run = cols.windows(2).take_while(|p| p[0] - p[1] <= 3).count();
            let wide = run as f32 >= 1.15 * s.sp;
            let read = signs.iter().any(|g| g.x1 < edges[i].0 && g.x1 as f32 > edges[i].0 as f32 - 1.3 * s.sp && (g.center - center).abs() < 0.8 * s.sp);
            // (la barra del grupo, sobre la línea de arriba o de abajo, sigue hasta esta nota)
            let beam = [s.top, s.bottom].iter().any(|&l| ((l - 0.5 * s.sp).max(0.0) as usize..=((l + 0.7 * s.sp) as usize).min(h - 1)).any(|y| (edges[i].0.saturating_sub((0.3 * s.sp) as usize)..edges[i].0 + (0.5 * s.sp) as usize).all(|x| clean0[y * w + x] == 1)));
            wide && !read && !beam && rows(s.top, s.bottom) >= 0.92 * (s.bottom - s.top) && rows(s.top - 1.2 * s.sp, s.top - 0.3 * s.sp) < 1.0 && rows(s.bottom + 0.3 * s.sp, s.bottom + 1.2 * s.sp) < 1.0
        };
        if meter {
            continue;
        }
        // (ni un silencio de negra, que baja más que la cabeza de una nota sola: un ♯ está justo a su altura)
        let alone = !(0..notes.len()).any(|j| j != i && notes[j].staff == notes[i].staff && edges[j].0.abs_diff(edges[i].0) as f32 <= 1.5 * sp);
        if *kind == "#" && alone && (notes[i].y - center).abs() > 0.65 * sp && !signs.iter().any(|g| g.x1 < edges[i].0 && g.x1 as f32 > edges[i].0 as f32 - 1.7 * sp && (g.center - center).abs() < 1.5 * sp) {
            continue;
        }
        // (ni la plica de la corchea de antes con su corchete, si ahí no se ha leído ningún signo)
        let read = signs.iter().any(|g| (g.x1 as f32) < edges[i].0 as f32 + 0.2 * sp && g.x1 as f32 > edges[i].0 as f32 - 1.6 * sp && (g.center - center).abs() < 1.5 * sp);
        let flag = !read && (0..notes.len()).any(|j| {
            j != i && notes[j].staff == notes[i].staff && !notes[j].hollow && (1.6 * sp..3.2 * sp).contains(&(notes[i].x - notes[j].x)) && note_boxes[j].1 > *center
                && stem_run(&bin_line, w, h, rhy_src[j].0, rhy_src[j].1, note_boxes[j].1, sp).is_some_and(|s| {
                    // (su corchete vuelve hacia abajo a la derecha de la plica, y acaba en punta sin tocar nada)
                    let x = s.0 + (0.75 * sp) as usize;
                    let born = runs_in(&bin_line, w, (s.0 + (0.3 * sp) as usize).min(w - 1), s.1, s.1 + (1.2 * sp) as usize).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.4 * sp);
                    // (y la barra de un grupo sigue recta, también si sube)
                    let beam = runs_in(&bin_line, w, (s.0 + (1.1 * sp) as usize).min(w - 1), s.1.saturating_sub((0.8 * sp) as usize), s.1 + (0.8 * sp) as usize).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.35 * sp);
                    born && !beam && s.0 as f32 > notes[j].x && s.0 + (0.8 * sp) as usize <= edges[i].0 && (s.1 as f32) < *center - 0.5 * sp && s.2 as f32 > *center && edges[i].0 as f32 - s.0 as f32 <= 1.8 * sp
                        && runs_in(&bin_line, w, x.min(w - 1), s.1, *center as usize).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.3 * sp)
                })
        });
        if flag {
            continue;
        }
        let rival = (0..notes.len()).any(|j| {
            j != i
                && edges[j].0 == edges[i].0
                && notes[j].staff == notes[i].staff
                && found[j].is_some()
                && (notes[j].y - center).abs() < (notes[i].y - center).abs()
        });
        // (ni el de la cabeza de la otra voz, algo desplazada, que está a la altura del signo)
        let other = (notes[i].y - center).abs() > 0.8 * sp && (0..notes.len()).any(|j| {
            j != i && notes[j].staff == notes[i].staff && edges[j].0.abs_diff(edges[i].0) as f32 <= sp && (notes[j].y - center).abs() < 0.4 * sp
                && found[j].as_ref().is_some_and(|f| f.0 == *kind && (f.1 - center).abs() < 0.8 * sp)
        });
        // (ni un becuadro ya leído entero que está a otra altura)
        let astray = kind == "n" && signs.iter().zip(&owners).any(|(g, o)| {
            o.is_none() && g.kind == "n" && (0.0..1.7 * sp).contains(&(edges[i].0 as f32 - g.x1 as f32)) && (g.center - center).abs() < 0.6 * sp && (0.48 * sp..0.62 * sp).contains(&(g.center - note_boxes[i].1).abs())
        });
        // (en un acorde con una segunda, la cabeza de la derecha no ve su signo, que va delante de las dos)
        let mate = (0..notes.len()).find(|&j| {
            notes[j].staff == notes[i].staff && notes[j].hollow == notes[i].hollow && notes[j].step.abs_diff(notes[i].step) == 1 && (0.9..1.6).contains(&((notes[j].x - notes[i].x) / sp))
                && (note_boxes[j].1 - center).abs() < 0.2 * sp && (note_boxes[i].1 - center).abs() > 0.4 * sp && notes[j].acc.is_none() && found[j].is_none()
        });
        if !rival && !other && !astray {
            notes[mate.unwrap_or(i)].acc = Some(kind.clone());
        }
    }

    // (el ruido de una foto mella los palos de un ♮, que entonces parece un ♯, un ♭ o nada: se comprueba su dibujo entero)
    for i in (0..notes.len()).filter(|&i| notes[i].acc.as_deref() != Some("n")).collect::<Vec<_>>() {
        let st = &staves[notes[i].staff];
        let Some(x) = blurred_natural(&bin, &clean0, w, h, edges[i].0, note_boxes[i].1, st.sp) else { continue };
        if !in_key(x + 0.6 * st.sp, st) && header_ends[notes[i].staff].is_none_or(|hx| x > hx as f32) {
            notes[i].acc = Some("n".into());
        }
    }

    // la plica de una blanca que cruza todo el pentagrama no es una barra de compás: sale del borde de su cabeza
    for (k, s) in staves.iter_mut().enumerate() {
        let sp = s.sp;
        s.barlines.retain(|&b| !notes.iter().any(|n| n.staff == k && (0.45 * sp..0.95 * sp).contains(&(b - n.x).abs()) && n.y > s.top - 4.0 * sp && n.y < s.bottom + 4.0 * sp));
    }

    // Ritmo: plica, barras/corchetes y puntillos de cada cabeza
    let mut dot_y = vec![0f32; notes.len()];
    let mut cache: std::collections::HashMap<(usize, usize, i32), (bool, u8, i8)> = std::collections::HashMap::new();
    // cabezas de la punta de un acorde muy abierto: la plica sigue más allá de ellas
    let mut ends: Vec<(usize, usize, f32)> = Vec::new();
    for i in 0..notes.len() {
        let (x0, x1, cy, hollow) = rhy_src[i];
        let sp_i = staves[notes[i].staff].sp;
        // cabezas de otra voz (con su propia plica) pegadas a ésta: junto a la plica no son barras
        let near: Vec<(f32, f32, usize, bool)> = (0..notes.len())
            .filter(|&j| rhy_src[j] != rhy_src[i] && notes[j].staff == notes[i].staff && (note_boxes[j].1 - cy).abs() < 4.2 * sp_i)
            // (y en un grupo muy apretado, la de la nota siguiente, que asoma a la altura de ésta)
            .filter(|&j| {
                let dx = notes[j].x - notes[i].x;
                dx.abs() < sp_i || !hollow && !rhy_src[j].3 && (0.0..1.75 * sp_i).contains(&dx) && (note_boxes[j].1 - cy).abs() < if dx > 1.4 * sp_i { 3.4 } else { 1.6 } * sp_i
            })
            // (de lejos, un trozo de barra pegado a la punta de la plica también parece una cabeza)
            .filter(|&j| (note_boxes[j].1 - cy).abs() < 2.2 * sp_i || raw_beam_sides(&bin_line, w, h, rhy_src[j], sp_i, 0) == (false, false))
            // (la redonda no tiene plica: cuenta como una muy lejana)
            .filter_map(|j| {
                let run = stem_run(&bin_line, w, h, rhy_src[j].0, rhy_src[j].1, note_boxes[j].1, sp_i);
                let stem = run.map(|s| s.0);
                // plica que se aleja de esta cabeza
                let away = run.is_some_and(|(_, a, b)| {
                    let hy = note_boxes[j].1;
                    if hy > cy { a as f32 > cy + 0.7 * sp_i && b as f32 > hy + 1.8 * sp_i } else { (b as f32) < cy - 0.7 * sp_i && (a as f32) < hy - 1.8 * sp_i }
                });
                let whole = rhy_src[j].3 && (note_boxes[j].1 - cy).abs() < 1.2 * sp_i;
                stem.or(whole.then_some(usize::MAX)).map(|s| (notes[j].x, note_boxes[j].1, s, rhy_src[j].3, away))
            })
            // (dos corchetes que se juntan encierran un hueco que parece una blanca, con su plica saliendo de dentro de esta cabeza)
            .filter(|&(_, hy, stem, _, away)| hollow || away || (hy - cy).abs() < 1.8 * sp_i || stem <= x0 + 1 || stem >= x1 - 1)
            .map(|(x, y, stem, open, _)| (x, y, stem, open))
            .collect();
        let mut r = *cache
            .entry((x0, x1, cy as i32))
            .or_insert_with(|| stem_and_beams(&bin_line, &clean0, w, h, x0, x1, cy, sp_i, 0, hollow, small_font, &near));
        // acorde de dos voces: una plica hacia arriba (voz de arriba) y otra hacia abajo (voz de abajo)
        let mates: Vec<usize> = (0..notes.len()).filter(|&j| rhy_src[j] == rhy_src[i]).collect();
        if !hollow && mates.len() >= 2 {
            // cada plica sale de su cabeza: la de arriba hacia arriba y la de abajo hacia abajo
            let (top, low) = mates.iter().fold((f32::MAX, f32::MIN), |(a, b), &j| (a.min(note_boxes[j].1), b.max(note_boxes[j].1)));
            let up = stem_and_beams(&bin_line, &clean0, w, h, x0, x1, top, sp_i, 1, false, small_font, &near);
            let dn = stem_and_beams(&bin_line, &clean0, w, h, x0, x1, low, sp_i, -1, false, small_font, &near);
            if up.0 && dn.0 {
                let mut steps: Vec<i32> = mates.iter().map(|&j| notes[j].step).collect();
                steps.sort();
                let above = steps.iter().filter(|&&st| st > notes[i].step).count();
                let below = steps.iter().filter(|&&st| st < notes[i].step).count();
                r = if below >= above { up } else { dn };
            }
        }
        // En la segunda de un acorde la nota de arriba va a la derecha. Si está a la izquierda son dos voces: la suya sube y la otra
        // baja, aunque las dos plicas caigan en la misma columna y parezcan una sola.
        if !hollow {
            // (en un grupo apretado la cabeza de la izquierda roza la plica de la siguiente, pero ésa sólo va hacia un lado)
            let both = |s: &(usize, usize, usize)| s.1 as f32 <= cy - 1.8 * sp_i && s.2 as f32 >= cy + 1.8 * sp_i;
            let column = |k: usize| stem_run(&bin_line, w, h, rhy_src[k].0, rhy_src[k].1, note_boxes[k].1, sp_i).filter(both).map(|s| s.0);
            let beside = |sign: f32| (0..notes.len()).any(|j| {
                let (dx, dy) = ((notes[j].x - notes[i].x) * sign / sp_i, (note_boxes[j].1 - cy) * sign / sp_i);
                notes[j].staff == notes[i].staff && !notes[j].hollow && (0.7..1.3).contains(&dx) && (0.3..0.75).contains(&dy) && column(j).zip(column(i)).is_some_and(|(a, b)| a.abs_diff(b) <= 2)
            });
            let own = if beside(1.0) { 1 } else if beside(-1.0) { -1 } else { 0 };
            if own != 0 && r.0 && r.2 != own {
                let q = stem_and_beams(&bin_line, &clean0, w, h, x0, x1, cy, sp_i, 2 * own, false, small_font, &near);
                if q.0 {
                    r = q;
                }
            }
        }
        // Acorde muy abierto: la plica acaba en una de sus cabezas, y las barras están en la otra punta, más allá de la última. Lo que
        // hay por el medio son las demás cabezas y sus líneas adicionales.
        if !hollow && r.0 {
            let run = |k: usize| stem_run(&bin_line, w, h, rhy_src[k].0, rhy_src[k].1, note_boxes[k].1, sp_i);
            if let Some((col, a, b)) = run(i) {
                let own: Vec<usize> = (0..notes.len())
                    .filter(|&j| notes[j].staff == notes[i].staff && !notes[j].hollow && (notes[j].x - notes[i].x).abs() < 1.4 * sp_i && (j == i || run(j).is_some_and(|s| s.0.abs_diff(col) <= 2 && s.1.abs_diff(a) <= 3 && s.2.abs_diff(b) <= 3)))
                    .collect();
                let (top, low) = own.iter().fold((i, i), |(p, q), &j| (if note_boxes[j].1 < note_boxes[p].1 { j } else { p }, if note_boxes[j].1 > note_boxes[q].1 { j } else { q }));
                let (up, down) = ((note_boxes[top].1 - a as f32) / sp_i, (b as f32 - note_boxes[low].1) / sp_i);
                let end = if up >= 1.4 && down < 0.7 { Some((top, 1)) } else if down >= 1.4 && up < 0.7 { Some((low, -1)) } else { None };
                // (si de esta cabeza sale otra plica hacia el otro lado, la larga es la de la otra voz, que pasa rozándola)
                let crossed = |dir: i8| r.2 == -dir && other_stem(&bin_line, w, h, notes[i].x, col, notes[i].y, -dir, sp_i);
                if let Some((end, dir)) = end.filter(|q| note_boxes[low].1 - note_boxes[top].1 >= 2.4 * sp_i && !crossed(q.1) && if r.2 == q.1 { r.1 > 0 } else { (col as f32 > notes[i].x) == (q.1 == 1) }) {
                    let q = stem_and_beams(&bin_line, &clean0, w, h, rhy_src[end].0, rhy_src[end].1, note_boxes[end].1, sp_i, 2 * dir, false, small_font, &near);
                    if q.0 && q.2 == dir {
                        ends.push((rhy_src[end].0, rhy_src[end].1, rhy_src[end].2));
                        r = (true, stub_flag(&clean0, w, (col, a, b), dir, if dir == 1 { up } else { down }, sp_i, q.1), dir);
                    }
                }
            }
        }
        // La cabeza de la otra voz encima de la barra, junto a la punta de esta plica: la tapa o la hace parecer doble. Se mira la
        // barra al otro lado de esa cabeza y lo que asoma de ella junto a la plica.
        // (la cabeza fundida con la barra de la otra voz forma un bulto ancho, que también roza las plicas de ésa)
        // (y la que va justo debajo de una blanca roza la plica de ésta, que es más larga)
        let under = r.1 == 0 && r.2 == 1 && (0..notes.len()).any(|j| notes[j].staff == notes[i].staff && notes[j].hollow && (notes[j].x - notes[i].x).abs() < 0.35 * sp_i && (0.75..1.7).contains(&((cy - note_boxes[j].1) / sp_i)));
        if !hollow && r.0 && mates.len() == 1 && (under || (x1 - x0) as f32 > 1.4 * sp_i) {
            if let Some(s) = own_stem(&clean0, &bin_line, w, h, rhy_src[i], sp_i).filter(|s| s.3 != r.2) {
                let wide = (1.2 * sp_i) as usize;
                let (xa, xb) = if s.3 == 1 { (s.0.saturating_sub(wide), s.0) } else { (s.0, (s.0 + wide).min(w - 1)) };
                let q = stem_and_beams(&bin_line, &clean0, w, h, xa, xb, cy, sp_i, 2 * s.3, false, small_font, &near);
                if q.0 && q.2 == s.3 && q.1 > 0 {
                    r = q;
                }
            }
        }
        if !hollow && r.0 && r.1 <= 4 {
            // (fundida ella misma con la otra barra, su plica se mide desde el óvalo)
            let clear = |k: usize| own_stem(&clean0, &bin_line, w, h, rhy_src[k], sp_i);
            let col = stem_run(&bin_line, w, h, x0, x1, cy, sp_i).filter(|s| (s.0 as f32 > notes[i].x) == (r.2 == 1)).or_else(|| clear(i).filter(|s| s.3 == r.2).map(|s| (s.0, s.1, s.2)));
            if let Some((col, a, b)) = col {
                let tip = if r.2 == 1 { a } else { b } as f32;
                let lid = (0..notes.len()).find(|&j| {
                    j != i && notes[j].staff == notes[i].staff && !notes[j].hollow && (0.3..1.2).contains(&((notes[j].x - col as f32).abs() / sp_i)) && (note_boxes[j].1 - tip).abs() < if r.1 >= 2 { 1.0 + 0.6 * (r.1 - 1) as f32 } else { 1.3 } * sp_i && (note_boxes[j].1 - cy).abs() > if r.1 >= 2 { 1.3 } else { 1.5 } * sp_i
                        // (con su propia plica hacia el otro lado: un trozo de barra cuelga de la de ésta)
                        && (stem_run(&bin_line, w, h, rhy_src[j].0, rhy_src[j].1, note_boxes[j].1, sp_i).is_some_and(|q| {
                            let past = if r.2 == 1 { q.2 as f32 - note_boxes[j].1 } else { note_boxes[j].1 - q.1 as f32 };
                            q.0.abs_diff(col) > 3 && (q.0 as f32 > notes[j].x) == (r.2 == -1) && past > 1.8 * sp_i
                        }) || clear(j).is_some_and(|q| {
                            // (y no es un trozo de barra entre dos plicas: la otra acabaría en la cabeza de su nota)
                            let far = if r.2 == 1 { q.2 } else { q.1 } as f32;
                            let ends_in_head = (0..notes.len()).any(|k| k != j && k != i && notes[k].staff == notes[i].staff && (note_boxes[k].1 - far).abs() < 0.6 * sp_i && (0.2..0.9).contains(&((q.0 as f32 - notes[k].x) * r.2 as f32 / sp_i)));
                            q.0.abs_diff(col) > 3 && q.3 == -r.2 && !ends_in_head
                        }))
                });
                if let Some(j) = lid {
                    let (hx, hy) = (notes[j].x, note_boxes[j].1);
                    let side = (hx - col as f32).signum();
                    // (la barra de fuera, y cuántas hay)
                    let bars = |x: f32| {
                        let deep = (1.2 + 0.75 * r.1.saturating_sub(2) as f32) * sp_i;
                        let (ya, yb) = if r.2 == 1 { (tip - 1.2 * sp_i, tip + deep) } else { (tip - deep, tip + 1.2 * sp_i) };
                        let runs = runs_in(&clean0, w, (x.max(0.0) as usize).min(w - 1), ya.max(0.0) as usize, (yb as usize).min(h - 1));
                        let runs: Vec<_> = runs.into_iter().filter(|r| (r.1 - r.0 + 1) as f32 > 0.25 * sp_i).collect();
                        let even = runs.iter().all(|q| (0.35 * sp_i..=0.68 * sp_i).contains(&((q.1 - q.0 + 1) as f32)));
                        let out = if r.2 == 1 { runs.first() } else { runs.last() }?;
                        (even && runs.len() == r.1.max(2) as usize - 1).then(|| (out.0 + out.1) as f32 / 2.0)
                    };
                    // (algo más allá si una línea adicional o la plica de esa cabeza la ensanchan ahí)
                    let from = (0..5).map(|k| 0.8 + 0.15 * k as f32).find(|k| [0.0, 0.2, 0.4].iter().all(|d| bars(hx + side * (k + d) * sp_i).is_some())).unwrap_or(0.8);
                    let past = [from, from + 0.2, from + 0.4].map(|k| bars(hx + side * k * sp_i));
                    // (una segunda barra asomaría por debajo de la cabeza, entre ella y la plica)
                    let inner = (0..(0.3 * sp_i) as usize).map(|k| col as f32 + side * (0.2 * sp_i + k as f32)).all(|x| {
                        let ry = 0.65 * sp_i;
                        runs_in(&clean0, w, (x as usize).min(w - 1), (tip - 1.6 * sp_i).max(0.0) as usize, ((tip + 1.6 * sp_i) as usize).min(h - 1)).iter().all(|q| (q.0 as f32) > hy - ry - 1.0 && (q.1 as f32) < hy + ry + 1.0 || (q.1 - q.0 + 1) as f32 <= 0.68 * sp_i && ((q.0 + q.1) as f32 / 2.0 - tip).abs() < (0.5 + 0.75 * r.1.saturating_sub(2) as f32) * sp_i)
                    });
                    if let (Some(p), Some(_), Some(q)) = (past[0], past[1], past[2]) {
                        // (la barra, prolongada, llega a la punta de la plica)
                        let slope = (q - p) / (0.4 * sp_i);
                        let gap = (hx + side * from * sp_i - col as f32).abs();
                        let at = p - slope * gap;
                        // (la punta es el borde de fuera de la barra; y un píxel de más en la inclinación crece con la distancia)
                        let mid = tip + r.2 as f32 * 0.25 * sp_i;
                        if slope.abs() < 0.45 && (at - mid).abs() < 0.5 * sp_i + gap / (0.4 * sp_i) && (r.1 == 0 || r.1 >= 2 && inner) {
                            r.1 = r.1.max(2) - 1;
                        }
                    }
                }
            }
        }
        // Una redonda pegada a la blanca de la otra voz, una segunda más allá, toca su plica por el lado que no es. Se la conoce por
        // la pared del otro lado, a la altura del centro: el doble de gruesa que la de una blanca.
        if hollow && r.0 {
            let up = r.2 == 1;
            let at = stem_run(&bin_line, w, h, x0, x1, cy, sp_i).map_or(notes[i].x, |s| s.0 as f32);
            let mate = (0..notes.len()).any(|j| {
                let (dx, dy) = ((notes[j].x - notes[i].x) / sp_i, (note_boxes[j].1 - cy).abs() / sp_i);
                (0.75..1.7).contains(&if up { -dx } else { dx }) && dy < 0.75
            });
            if mate && (at > notes[i].x) != up {
                let row = (cy + if notes[i].step.rem_euclid(2) == 0 { 0.12 * sp_i } else { 0.0 }).round() as usize;
                let out = |k: usize| (notes[i].x as usize).checked_add_signed(if up { k as isize } else { -(k as isize) }).filter(|&x| x < w && row < h);
                let ink = |k: usize| out(k).is_some_and(|x| bin[row * w + x] == 1);
                let from = (0..(1.2 * sp_i) as usize).find(|&k| ink(k)).unwrap_or(0);
                let wall = (from..from + (2.0 * sp_i) as usize).take_while(|&k| ink(k)).count() as f32 / sp_i;
                // (y es más ancha que ella: el contorno de una blanca de trazo gordo mide lo mismo de grueso)
                if (0.42..0.8).contains(&wall) && from as f32 / sp_i + wall > 0.81 {
                    r = (false, 0, 0);
                }
            }
        }
        let two_voices = !hollow && r.2 == -1 && mates.len() >= 2 && mates.iter().any(|&j| notes[j].step > notes[i].step);
        let (stem, beams, dir) = r;
        // (una redonda pegada a la plica de otra voz)
        let stem = stem && !(hollow && wide_whole(&clean0, w, notes[i].x, note_boxes[i].1, sp_i));
        notes[i].stem = stem;
        notes[i].dir = if hollow && !stem { 0 } else { dir };
        notes[i].beams = if hollow { 0 } else { beams };
        // un punto justo encima o debajo de otra cabeza es su picado, y dentro de ella, su borde: no son puntillos de ésta
        // (un bajo por debajo del pentagrama, con la plica hacia abajo, tiene las notas de arriba más cerca de su puntillo)
        let low = dir == -1 && note_boxes[i].1 > staves[notes[i].staff].bottom + 0.8 * sp_i;
        let other_head = |d: &Comp| {
            let (dx, dy) = ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0);
            // (ni la panza de un bemol)
            // (de los que son de una nota: un corchete con su puntillo también se parece a un bemol)
            if signs.iter().zip(&owners).any(|(g, o)| o.is_some() && d.x0 >= g.x0 && d.x1 <= g.x1 && (dy - g.center).abs() < 1.2 * sp_i) {
                return true;
            }
            // (detrás de una blanca, una nota tan cerca es de la otra voz: lo que hay entre las dos a la altura de la blanca es su puntillo)
            let squeezed = |n: &Note| hollow && !n.hollow && n.x - notes[i].x < 1.7 * sp_i && (dy - note_boxes[i].1).abs() < 0.15 * sp_i && (n.y - dy).abs() > 0.9 * sp_i;
            // (ni es el picado de una nota con la plica hacia arriba, que lo lleva debajo)
            let voice = |k: usize| {
                let n = &notes[k];
                // (a la altura de la nota o, si está en una línea y su plica baja, en el espacio de debajo)
                let level = (dy - note_boxes[i].1).abs() < 0.15 * sp_i || dir == -1 && notes[i].step.rem_euclid(2) == 0 && (dy - note_boxes[i].1 - 0.5 * sp_i).abs() < 0.15 * sp_i;
                n.staff == notes[i].staff && n.x - notes[i].x < 1.7 * sp_i && level && n.y - dy > 0.85 * sp_i
                    && stem_run(&bin_line, w, h, rhy_src[k].0, rhy_src[k].1, note_boxes[k].1, sp_i).is_some_and(|s| s.0 as f32 > n.x && (s.1 as f32) < n.y - 1.8 * sp_i)
                    || n.staff == notes[i].staff && n.hollow && n.x - notes[i].x < 1.7 * sp_i && (dy - note_boxes[i].1).abs() < 0.15 * sp_i && n.y - dy > 0.85 * sp_i && other_stem(&bin_line, w, h, n.x, 0, n.y, 1, sp_i)
            };
            notes.iter().enumerate().filter(|(k, n)| n.x > x1 as f32 && !squeezed(n) && !voice(*k)).any(|(_, n)| {
                let (ax, ay) = ((n.x - dx).abs(), (n.y - dy).abs());
                // (la cabeza de otra voz, pegada a ésta, sí puede tener encima su puntillo)
                (n.x > x1 as f32 + 0.9 * sp_i && ax < 0.35 * sp_i || n.x > x1 as f32 + 0.78 * sp_i && ax < 0.13 * sp_i) && (0.7 * sp_i..if low { 1.75 } else { 2.0 } * sp_i).contains(&ay) || ax < 0.7 * sp_i && ay < 0.55 * sp_i
            })
        };
        let (dots, at) = count_dots(&clean0, &bin, w, h, edges[i].1, note_boxes[i].1, &staves[notes[i].staff], Some((beams >= 1 && dir == 1, hollow, beams == 0)), &other_head);
        // (a dos voces, el puntillo de la nota de abajo que está en una línea va en el espacio de debajo)
        dot_y[i] = at;
        let voice_above = || (0..notes.len()).any(|j| notes[j].staff == notes[i].staff && (notes[j].x - notes[i].x).abs() < 0.7 * sp_i && notes[j].step > notes[i].step && notes[j].step <= notes[i].step + 4);
        let lower = (two_voices || (hollow || low && beams == 0) && dir == -1 && voice_above()) && notes[i].step.rem_euclid(2) == 0;
        // (una blanca con la plica hacia abajo también lo lleva ahí, aunque la voz de arriba calle, y su ligadura arranca de él)
        let tied = hollow && dir == -1 && notes[i].step.rem_euclid(2) == 0;
        // (ni la negra de arriba cuando la otra voz va por debajo y su plica sube pegada a ella: el puntillo va detrás de esa plica)
        let behind = !hollow && beams == 0 && dir == -1 && notes[i].step.rem_euclid(2) == 0 && (0..notes.len()).any(|j| {
            notes[j].staff == notes[i].staff && (notes[j].step < notes[i].step - 3 && (0.2..1.0).contains(&((notes[j].x - notes[i].x) / sp_i)) || notes[j].step < notes[i].step - 2 && (1.0..1.7).contains(&((notes[j].x - notes[i].x) / sp_i)))
                && stem_run(&bin_line, w, h, rhy_src[j].0, rhy_src[j].1, note_boxes[j].1, sp_i).is_some_and(|s| s.0 as f32 > notes[j].x && (s.1 as f32) < cy + 0.8 * sp_i)
        });
        notes[i].dots = if dots == 0 && (lower || tied || behind) {
            let glued = (tied || behind).then_some((false, hollow, true));
            let (dots, at) = count_dots(&clean0, &bin, w, h, edges[i].1, note_boxes[i].1 + 0.55 * sp_i, &staves[notes[i].staff], glued, &other_head);
            if dots > 0 && !lower && !behind {
                dot_y[i] = at;
            }
            dots
        } else {
            dots
        };
    }

    // Acorde con una segunda: la nota apartada al otro lado de la plica la toca por el lado contrario, pero la plica no sigue más allá de
    // las demás notas por ahí. Es del acorde, con su sentido y sus barras.
    for i in (0..notes.len()).filter(|&i| notes[i].stem && !notes[i].hollow && notes[i].beams == 0).collect::<Vec<_>>() {
        let (sp, d) = (staves[notes[i].staff].sp, notes[i].dir as i32);
        let mate = |j: &usize| {
            let (a, b) = (&notes[i], &notes[*j]);
            b.staff == a.staff && b.stem && !b.hollow && b.dir as i32 == -d && b.beams > 0 && (b.step - a.step) as i32 == d && (0.75..1.45).contains(&((b.x - a.x) * d as f32 / sp))
        };
        let Some(j) = (0..notes.len()).find(mate) else { continue };
        let Some((_, s, e)) = stem_run(&bin_line, w, h, rhy_src[i].0, rhy_src[i].1, note_boxes[i].1, sp) else { continue };
        // la cabeza más alejada de ese lado que está en la misma plica
        let far = (0..notes.len())
            .filter(|&k| notes[k].staff == notes[i].staff && (notes[k].x - notes[j].x).abs() < 0.3 * sp && (s as f32 - 0.6 * sp..=e as f32 + 0.6 * sp).contains(&note_boxes[k].1))
            .map(|k| note_boxes[k].1)
            .fold(note_boxes[i].1, |m, y| if d == 1 { m.min(y) } else { m.max(y) });
        let past = if d == 1 { far - s as f32 } else { e as f32 - far };
        if past < 0.8 * sp {
            (notes[i].dir, notes[i].beams) = (notes[j].dir, notes[j].beams);
        }
    }

    // Acorde de las dos manos con una sola plica, que va de un pentagrama al otro: dura lo que diga la punta que queda libre,
    // más allá de todas sus cabezas
    let mut spread: Vec<(Vec<usize>, u8, i8)> = Vec::new();
    for i in (0..notes.len()).filter(|&i| !notes[i].hollow) {
        let sp = staves[notes[i].staff].sp;
        let near = (0.3 * sp) as usize;
        let ink = |x: usize, y: usize| x < w && bin_line[y * w + x] == 1;
        for x in (edges[i].0.saturating_sub(near)..edges[i].0 + near).chain(edges[i].1.saturating_sub(near)..edges[i].1 + near) {
            let y0 = note_boxes[i].1 as usize;
            if !ink(x, y0) {
                continue;
            }
            let a = (0..=y0).rev().take_while(|&y| ink(x, y)).last().unwrap_or(y0);
            let b = (y0..h).take_while(|&y| ink(x, y)).last().unwrap_or(y0);
            if ((b - a) as f32) < 6.0 * sp {
                continue;
            }
            // cabezas pegadas a la plica, a un lado o al otro
            let own: Vec<usize> = (0..notes.len())
                .filter(|&j| {
                    let y = note_boxes[j].1;
                    // (dos cabezas seguidas pueden ir en un solo bulto, con la plica en medio)
                    let side = edges[j].0.abs_diff(x).min(edges[j].1.abs_diff(x)) <= near || (0.35..0.8).contains(&((notes[j].x - x as f32).abs() / sp));
                    side && y >= a as f32 - 0.45 * sp && y <= b as f32 + 0.45 * sp && notes[j].staff.abs_diff(notes[i].staff) <= 1
                })
                .collect();
            if own.iter().all(|&j| notes[j].staff == notes[i].staff) || own.iter().any(|&j| notes[j].hollow) {
                continue;
            }
            let top = *own.iter().min_by(|&&p, &&q| note_boxes[p].1.total_cmp(&note_boxes[q].1)).unwrap();
            let low = *own.iter().max_by(|&&p, &&q| note_boxes[p].1.total_cmp(&note_boxes[q].1)).unwrap();
            let (up, down) = ((note_boxes[top].1 - a as f32) / sp, (b as f32 - note_boxes[low].1) / sp);
            let (end, dir) = if up >= 2.0 && down < 1.0 { (top, 1) } else if down >= 2.0 && up < 1.0 { (low, -1) } else { continue };
            // (la cabeza de la punta, a la izquierda de la plica si sube y a la derecha si baja)
            let wide = (1.15 * sp) as usize;
            let (xa, xb) = if notes[end].x < x as f32 { (x.saturating_sub(wide), x) } else { (x, (x + wide).min(w - 1)) };
            let q = stem_and_beams(&bin_line, &clean0, w, h, xa, xb, note_boxes[end].1, sp, 2 * dir, false, small_font, &[]);
            if q.0 && q.2 == dir {
                spread.push((own, q.1, dir));
                break;
            }
        }
    }
    for (own, beams, dir) in spread {
        for j in own {
            notes[j].stem = true;
            notes[j].beams = beams;
            notes[j].dir = dir;
        }
    }
    // un mismo puntillo no es de dos voces a distancia de tercera: es de la nota que lo tiene a su altura (o en el espacio de
    // encima, si está en una línea). En un acorde de una sola voz cada nota tiene el suyo.
    for i in 0..notes.len() {
        let sp = staves[notes[i].staff].sp;
        let off = |k: usize| (dot_y[k] - note_boxes[k].1 + if notes[k].step.rem_euclid(2) == 0 { 0.5 * sp } else { 0.0 }).abs();
        let rival = |j: usize| {
            notes[j].staff == notes[i].staff
                && notes[j].step.abs_diff(notes[i].step) == 2
                && (notes[j].x - notes[i].x).abs() < 0.7 * sp
                // (las de una misma plica duran lo mismo: el de ésta puede estar tapado por su ligadura)
                && !(notes[i].dir != 0 && !notes[i].hollow && !notes[j].hollow && notes[j].dir == notes[i].dir && notes[j].beams == notes[i].beams && (notes[j].x - notes[i].x).abs() < 0.2 * sp)
                && notes[j].dots > 0
                && (dot_y[j] - dot_y[i]).abs() < 0.3 * sp
                && off(j) + 0.3 * sp < off(i)
        };
        // otro puntillo a la altura de la nota `k` o, si está en una línea, en el espacio de encima o en el de debajo
        let another = |k: usize| {
            let (xa, xb) = (edges[k].1 + (0.35 * sp) as usize, (edges[k].1 as f32 + 1.45 * sp) as usize);
            let at = |dy: f32| {
                let y = note_boxes[k].1 + dy;
                let far = |d: &Comp| ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.3 * sp || ((d.y0 + d.y1) as f32 / 2.0 - dot_y[k]).abs() < 0.3 * sp;
                // (al borrar una línea adicional se puede partir)
                [&clean0[..], &bin[..]].iter().any(|img| find_dot(img, w, h, xa, xb, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &far).is_some())
            };
            if notes[k].step.rem_euclid(2) == 0 { at(-0.5 * sp) || at(0.5 * sp) } else { at(0.0) }
        };
        if notes[i].dots > 0 && (0..notes.len()).any(|j| rival(j) && !another(j)) {
            if !another(i) {
                notes[i].dots = 0;
            }
        }
    }
    // Blanca de la voz de abajo con la cabeza de la otra voz a su derecha, más baja: la plica que sube a su lado es de la otra
    for i in (0..notes.len()).filter(|&i| notes[i].hollow && notes[i].stem && notes[i].dir == 1).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let other = notes.iter().any(|b| b.staff == notes[i].staff && b.stem && b.dir == 1 && (0.1..1.3).contains(&((b.x - notes[i].x) / sp)) && (1..=5).contains(&(notes[i].step - b.step)));
        if other && plain_stem(&bin_line, w, h, edges[i].0, note_boxes[i].1, -1, sp) {
            notes[i].dir = -1;
        }
    }
    // Y al revés: la blanca de la voz de arriba (la cabeza de abajo, apartada a la derecha) roza la plica que baja de la otra
    for i in (0..notes.len()).filter(|&i| notes[i].hollow && notes[i].stem && notes[i].dir == -1).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let other = notes.iter().any(|b| b.staff == notes[i].staff && b.stem && b.dir == -1 && (0.25..1.3).contains(&((notes[i].x - b.x) / sp)) && (2..=5).contains(&(b.step - notes[i].step)));
        if other && plain_stem(&bin_line, w, h, edges[i].1, note_boxes[i].1, 1, sp) {
            notes[i].dir = 1;
        }
    }
    // dos voces a distancia de segunda: el puntillo que está a la altura de la de la derecha, que va en un espacio, es sólo suyo
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 1 && notes[i].step.rem_euclid(2) == 0).collect::<Vec<_>>() {
        let (a, sp) = (&notes[i], staves[notes[i].staff].sp);
        let owner = (0..notes.len()).any(|j| {
            let b = &notes[j];
            b.staff == a.staff && b.dots > 0 && b.step == a.step + 1 && a.dir * b.dir == -1 && (0.7..1.7).contains(&((b.x - a.x) / sp)) && (dot_y[j] - dot_y[i]).abs() < 0.2 * sp
        });
        if owner {
            notes[i].dots = 0;
        }
    }
    // Dos voces con las cabezas una al lado de la otra: los puntillos de las dos van en columna a la derecha de la segunda, y el de
    // la primera queda lejos de ella. Es el que está a su altura (o en el espacio de encima o de debajo, si está en una línea).
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let beside = |j: &usize| {
            let (a, b) = (&notes[i], &notes[*j]);
            b.staff == a.staff && (0.1..1.6).contains(&((b.x - a.x) / sp)) && a.dir * b.dir != 1 && (1..=5).contains(&a.step.abs_diff(b.step))
                // (si esa voz ya tiene nota en la columna de ésta, la de al lado es la siguiente)
                && !(b.dir != 0 && notes.iter().any(|m| m.staff == a.staff && m.stem && m.dir == b.dir && m.step != a.step && (m.x - a.x).abs() < 0.3 * sp && b.x - m.x > 0.7 * sp))
                // (y si hay otra de esta voz en la columna de aquélla, también)
                && !(a.dir != 0 && b.x - a.x > 0.7 * sp && notes.iter().any(|m| m.staff == a.staff && m.stem && m.dir == a.dir && m.step != b.step && (m.x - b.x).abs() < 0.3 * sp))
        };
        let Some(j) = (0..notes.len()).filter(beside).max_by_key(|&j| notes[j].dots) else { continue };
        let right = |k: usize| edges[k].1;
        let (xa, xb) = (right(j) + (0.35 * sp) as usize, (right(j) as f32 + 1.45 * sp) as usize);
        let find = |y: f32| find_dot(&clean0, w, h, xa, xb, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &|d| ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.3 * sp);
        // (OpenSheetMusicDisplay lo pone a la distancia de siempre, y cae pegado a la plica de la segunda)
        let on_stem = |y: f32| notes[j].dir == 1 && (notes[j].dots == 0 || (y - dot_y[j]).abs() > 0.6 * sp) && dot_on_stem(&clean0, w, h, right(j), y, sp);
        if if notes[i].step.rem_euclid(2) == 0 { on_stem(note_boxes[i].1 - 0.5 * sp) } else { on_stem(note_boxes[i].1) } {
            notes[i].dots = 1;
            continue;
        }
        if notes[j].dots == 0 {
            continue;
        }
        let Some(mate) = find(dot_y[j]) else { continue };
        let own = |dy: f32| {
            let y = note_boxes[i].1 + dy;
            (y - dot_y[j]).abs() > 0.6 * sp && find(y).is_some_and(|d| d.x0.abs_diff(mate.x0) as f32 <= 0.2 * sp)
        };
        // (la segunda, en una línea, se ha quedado con el de ésta, y el suyo está en el espacio de debajo)
        let swapped = notes[i].step.rem_euclid(2) != 0 && notes[j].step.rem_euclid(2) == 0 && (note_boxes[i].1 - dot_y[j]).abs() < 0.25 * sp
            && find(note_boxes[j].1 + 0.5 * sp).is_some_and(|d| d.x0.abs_diff(mate.x0) as f32 <= 0.2 * sp);
        if swapped || if notes[i].step.rem_euclid(2) == 0 { own(-0.5 * sp) || own(0.5 * sp) } else { own(0.0) } {
            notes[i].dots = 1;
        }
    }
    // Dos voces a distancia de tercera, las dos en una línea: el puntillo de la de abajo va en el espacio de debajo, y la
    // ligadura que sale de su nota puede taparlo en parte
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem && notes[i].step.rem_euclid(2) == 0 && notes[i].beams == 0).collect::<Vec<_>>() {
        let s = &staves[notes[i].staff];
        let sp = s.sp;
        let above = |j: &usize| {
            let (a, b) = (&notes[i], &notes[*j]);
            b.staff == a.staff && b.dots == 1 && (b.x - a.x).abs() < 1.6 * sp && a.dir * b.dir == -1 && b.hollow == a.hollow && b.beams == 0 && (1..=if (b.x - a.x).abs() < 0.3 * sp { 9 } else { 3 }).contains(&(b.step - a.step))
        };
        // (o sin esa otra nota al lado, en un compás con otra voz por arriba)
        let voice = || {
            let (from, to) = (s.barlines.iter().copied().filter(|&b| b < notes[i].x).fold(s.x0, f32::max), s.barlines.iter().copied().filter(|&b| b > notes[i].x).fold(s.x1, f32::min));
            let bar: Vec<&Note> = notes.iter().filter(|n| n.staff == notes[i].staff && n.x > from && n.x < to && n.stem).collect();
            let over = bar.iter().filter(|n| n.dir == 1 && n.step >= notes[i].step).count();
            // (la otra puede cruzarse por debajo, justo a su lado)
            let crossed = bar.iter().any(|b| b.dir == 1 && b.step < notes[i].step - 2 && (b.x - notes[i].x).abs() < 1.35 * sp);
            notes[i].dir == -1 && crossed || notes[i].dir == -1 && over > 0 && bar.iter().filter(|n| n.dir == -1).any(|a| bar.iter().any(|b| b.dir == 1 && (a.x - b.x).abs() < 1.6 * sp && b.step > a.step))
        };
        let j = match (0..notes.len()).find(above) {
            Some(j) => j,
            None if !notes[i].hollow && voice() => i,
            None => continue,
        };
        let x1 = edges[i].1.max(edges[j].1);
        let y = note_boxes[i].1 + 0.5 * sp;
        // (ni un paréntesis de la alteración que viene detrás)
        let sign = |d: &Comp| signs.iter().any(|g| (d.x0 as f32) > g.x0 as f32 - 0.7 * sp && (d.x0 as f32) < g.x1 as f32 + 0.7 * sp && (y - g.center).abs() < 1.5 * sp);
        let bad = |d: &Comp| ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.3 * sp || s.barlines.iter().any(|&b| b > notes[i].x && b < d.x0 as f32) || i == j && sign(d);
        if find_glued_dot(&clean0, w, h, x1, (x1 as f32 + 1.45 * sp) as usize, note_boxes[i].1 + sp, s, (false, notes[i].hollow, !notes[i].hollow), &bad).is_some() {
            notes[i].dots = 1;
        }
    }
    // el puntillo de un bajo blanco puede quedar más lejos, detrás de la columna de las notas de arriba (la guitarra). Fuera del
    // pentagrama y a su altura exacta, sin otra cabeza cerca, no puede ser otra cosa.
    for i in (0..notes.len()).filter(|&i| (notes[i].hollow || notes[i].dir == -1 && notes[i].beams == 0) && notes[i].dots == 0).collect::<Vec<_>>() {
        let s = &staves[notes[i].staff];
        let (sp, cy) = (s.sp, note_boxes[i].1);
        let above = (0..notes.len()).any(|j| j != i && notes[j].staff == notes[i].staff && (-0.7..2.0).contains(&((notes[j].x - notes[i].x) / sp)) && notes[j].step > notes[i].step);
        if cy < s.bottom + 0.8 * sp || !above {
            continue;
        }
        let y = cy - if notes[i].step.rem_euclid(2) == 0 { 0.5 * sp } else { 0.0 };
        let (xa, xb) = (edges[i].1 + (1.3 * sp) as usize, (edges[i].1 as f32 + 2.7 * sp) as usize);
        let bad = |d: &Comp| {
            let (dx, dy) = ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0);
            (dy - y).abs() > 0.25 * sp || s.barlines.iter().any(|&b| b > notes[i].x && b < dx) || notes.iter().any(|n| (n.x - dx).abs() < 1.2 * sp && (n.y - dy).abs() < 2.0 * sp)
        };
        if find_dot(&clean0, w, h, xa, xb, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &bad).is_some() {
            notes[i].dots = 1;
        }
    }
    // Puntillos algo separados de sus notas (los de dos voces o un acorde ancho van todos en la misma columna): cada uno a la altura de
    // la suya, al menos dos en columna, y sin nada en medio
    let mut spaced: Vec<usize> = Vec::new();
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem).collect::<Vec<_>>() {
        let s = &staves[notes[i].staff];
        let sp = s.sp;
        let dot = |j: usize| -> Option<(f32, f32)> {
            let to = note_boxes[j].1;
            let from = edges[i].1 as f32;
            let bad = |d: &Comp| {
                let dx = (d.x0 + d.x1) as f32 / 2.0;
                s.barlines.iter().any(|&b| b > notes[i].x && b < dx + 1.5 * sp) || notes.iter().any(|n| n.staff == notes[i].staff && n.x > notes[i].x + 1.4 * sp && n.x < dx + 0.7 * sp && (n.y - to).abs() < 2.0 * sp)
            };
            let at = |dy: f32| {
                let y = to + dy * sp;
                let off = |d: &Comp| bad(d) || ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.25 * sp;
                find_dot(&clean0, w, h, (from + 1.3 * sp) as usize, (from + 2.6 * sp) as usize, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &off).map(|d| ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0))
            };
            if notes[j].step.rem_euclid(2) == 0 { at(-0.5).or_else(|| at(0.5)) } else { at(0.0) }
        };
        let Some(own) = dot(i) else { continue };
        let mate = |j: usize| j != i && notes[j].staff == notes[i].staff && notes[j].stem && notes[j].step.abs_diff(notes[i].step) >= 2 && (-0.3..1.4).contains(&((notes[j].x - notes[i].x) / sp)) && dot(j).is_some_and(|d| (d.0 - own.0).abs() <= 0.2 * sp && (d.1 - own.1).abs() >= 0.8 * sp);
        if (0..notes.len()).any(mate) {
            spaced.push(i);
        }
    }
    // (y no es el de la blanca de la otra voz, uno o dos pasos más arriba o más abajo)
    let white = |i: usize| notes.iter().enumerate().any(|(k, n)| {
        n.staff == notes[i].staff && n.hollow && (n.dots > 0 || spaced.contains(&k)) && n.step.abs_diff(notes[i].step) <= 2 && (n.x - notes[i].x).abs() < 1.4 * staves[n.staff].sp
    });
    let own: Vec<usize> = spaced.iter().copied().filter(|&i| notes[i].hollow || !white(i)).collect();
    own.into_iter().for_each(|i| notes[i].dots = 1);
    // Acorde con dos notas seguidas, una a cada lado de la plica: los puntillos van todos en columna detrás de las de la
    // derecha, y los de las cabezas de la izquierda quedan lejos de ellas. Las de una misma plica duran todas lo mismo.
    let mut lent: Vec<(f32, f32, i8)> = Vec::new();
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem && notes[i].dir != 0).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let across = |a: &Note, b: &Note| (0.7..1.5).contains(&((b.x - a.x) / sp)) && b.step.abs_diff(a.step) == 1;
        let same = |b: &Note| {
            let a = &notes[i];
            b.staff == a.staff && b.stem && b.dir == a.dir && b.hollow == a.hollow && b.beams == a.beams && b.step.abs_diff(a.step) <= 8
        };
        // (la columna de la izquierda, donde está ésta, y la de la derecha)
        let left: Vec<&Note> = notes.iter().filter(|b| same(b) && (b.x - notes[i].x).abs() < 0.4 * sp).collect();
        let right: Vec<&Note> = notes.iter().filter(|b| same(b) && (0.7..1.5).contains(&((b.x - notes[i].x) / sp))).collect();
        if left.iter().any(|a| right.iter().any(|b| across(a, b))) {
            // (si no lo tienen la mayoría de las de la derecha, lo que hay detrás de una es el arranque de una ligadura)
            let dotted = right.iter().filter(|b| b.dots > 0).count();
            let dots = if 2 * dotted > right.len() { right.iter().map(|b| b.dots).max().unwrap_or(0) } else { 0 };
            if dots > 0 {
                lent.push((notes[i].x, notes[i].y, notes[i].dir));
            }
            notes[i].dots = dots;
        }
    }
    // Las notas de un acorde en una misma columna y con la misma plica duran lo mismo: la que tiene el puntillo tapado por su ligadura
    // toma el de las demás
    let had: Vec<u8> = notes.iter().map(|n| n.dots).collect();
    for i in (0..notes.len()).filter(|&i| had[i] == 0 && notes[i].stem && notes[i].dir != 0).collect::<Vec<_>>() {
        let a = &notes[i];
        let sp = staves[a.staff].sp;
        let mate = (0..notes.len()).filter(|&j| {
            let b = &notes[j];
            j != i && had[j] > 0 && b.staff == a.staff && b.stem && b.dir == a.dir && b.hollow == a.hollow && b.beams == a.beams && (b.x - a.x).abs() < 0.2 * sp && (2..=9).contains(&b.step.abs_diff(a.step))
        }).min_by_key(|&j| notes[j].step.abs_diff(a.step));
        // (o de la otra voz, justo al lado: entonces el punto tiene que asomar entre lo que lo tapa)
        let other = mate.is_none();
        let mate = mate.or_else(|| (0..notes.len()).filter(|&j| {
            let b = &notes[j];
            j != i && had[j] == 1 && b.staff == a.staff && b.stem && b.dir == -a.dir && b.hollow == a.hollow && (b.x - a.x).abs() < 1.5 * sp && (1..=9).contains(&b.step.abs_diff(a.step))
        }).min_by_key(|&j| notes[j].step.abs_diff(a.step)));
        let Some(j) = mate else { continue };
        // (en la columna del otro puntillo y a la altura del suyo hay tinta de sobra para uno)
        let (xa, xb) = (edges[j].1 + (0.35 * sp) as usize, (edges[j].1 as f32 + 1.45 * sp) as usize);
        let y = dot_y[j];
        let Some(d) = find_dot(&clean0, w, h, xa, xb, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &|d| ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.3 * sp) else { continue };
        if other && d.x0 <= edges[i].1 {
            continue;
        }
        let half = (d.y1 - d.y0) as f32 / 2.0;
        let full = |dy: f32| {
            let c = note_boxes[i].1 + dy * sp;
            // (y no es el mismo)
            (c - y).abs() > 0.6 * sp && (-1..=1).any(|k| {
                let ys = (c - half).round() as isize + k..=(c + half).round() as isize + k;
                let all: Vec<bool> = ys.filter(|&y| y >= 0 && (y as usize) < h).flat_map(|y| (d.x0..=d.x1).map(move |x| (x, y as usize))).map(|(x, y)| clean0[y * w + x] == 1).collect();
                let side = |x0: usize, x1: usize| {
                    let all: Vec<bool> = ((c - half).round() as isize + k..=(c + half).round() as isize + k).filter(|&y| y >= 0 && (y as usize) < h).flat_map(|y| (x0..=x1.min(w - 1)).map(move |x| (x, y as usize))).map(|(x, y)| clean0[y * w + x] == 1).collect();
                    all.iter().filter(|&&q| q).count() * 100 <= 60 * all.len()
                };
                let wide = d.x1 - d.x0 + 1;
                all.iter().filter(|&&q| q).count() * 100 >= 78 * all.len() && (!other || side(d.x0.saturating_sub(wide), d.x0.saturating_sub(1)) && side(d.x1 + 1, d.x1 + wide))
            })
        };
        if if notes[i].step.rem_euclid(2) == 0 { full(-0.5) || full(0.5) } else { full(0.0) } {
            notes[i].dots = had[j];
        }
    }
    // dos redondas iguales pegadas, una de cada voz: el puntillo, a la derecha de las dos, es de ambas
    for i in 0..notes.len() {
        let twin = |n: &Note| n.staff == notes[i].staff && n.step == notes[i].step && n.hollow && !n.stem && (1.0..2.0).contains(&((n.x - notes[i].x) / staves[n.staff].sp));
        if notes[i].hollow && !notes[i].stem && notes[i].dots == 0 {
            if let Some(d) = notes.iter().find(|n| twin(n)).map(|n| n.dots) {
                notes[i].dots = d;
            }
        }
    }
    // lo mismo con plicas (una sube y la otra baja), si hay dos puntillos en columna: uno a su altura y otro un espacio más arriba o más abajo
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let twin = |j: &usize| {
            let (a, b) = (&notes[i], &notes[*j]);
            b.staff == a.staff && b.step == a.step && b.dots == 1 && (0.8..2.1).contains(&((b.x - a.x) / sp)) && (a.dir * b.dir == -1 || !a.stem || !b.stem) && (a.hollow || b.hollow)
        };
        let Some(j) = (0..notes.len()).find(twin) else { continue };
        let (xa, xb) = (edges[j].1 + (0.35 * sp) as usize, (edges[j].1 as f32 + 1.45 * sp) as usize);
        let dot = |y: f32| find_dot(&clean0, w, h, xa, xb, y.max(0.0) as usize, (y as usize + 1).min(h - 1), sp, &|d| ((d.y0 + d.y1) as f32 / 2.0 - y).abs() > 0.3 * sp);
        let Some(own) = dot(dot_y[j]) else { continue };
        if [-1.0, 1.0].iter().any(|k| dot(dot_y[j] + k * sp).is_some_and(|d| d.x0.abs_diff(own.x0) as f32 <= 0.2 * sp)) {
            notes[i].dots = 1;
        }
    }

    // Trozo de barra de semicorchea y barra principal casi pegados (abcm2ps: «B1/2 e3/2», «e3/4 B/4»): la apertura los
    // funde en un bulto del tamaño de una cabeza, colgado de la punta de la plica de la nota de verdad.
    {
        // notas tan juntas que las cabezas se tocan: la cabeza vecina no es una barra
        let packed = |g: usize| {
            let (b, sp) = (rhy_src[g], staves[notes[g].staff].sp);
            rhy_src.iter().any(|o| {
                let gap = (o.0 as f32 - b.1 as f32).max(b.0 as f32 - o.1 as f32);
                o.0 != b.0 && gap < 0.6 * sp && (o.2 - b.2).abs() <= 1.3 * sp
            })
        };
        // (la de una voz encima de la barra de la otra: su plica sale hacia el otro lado y acaba en su propia barra)
        let own_stem = |g: usize| own_stem(&clean0, &bin_line, w, h, rhy_src[g], staves[notes[g].staff].sp).map(|s| (s.0, if s.3 == 1 { s.1 } else { s.2 }));
        let crossed = |g: usize| {
            let (r, sp) = (rhy_src[g], staves[notes[g].staff].sp);
            let at = stem_run(&bin_line, w, h, r.0, r.1, r.2, sp).and_then(|(x, a, b)| {
                let (up, down) = ((r.2 - a as f32) / sp, (b as f32 - r.2) / sp);
                if down >= 2.0 && up < 0.8 && (x as f32) < notes[g].x { Some((x, b)) } else if up >= 2.0 && down < 0.8 && x as f32 > notes[g].x { Some((x, a)) } else { None }
            });
            let Some((x, tip)) = at.or_else(|| own_stem(g)) else { return false };
            // (o en su corchete)
            [(-0.6f32, 0.35, 0.7, 0.7), (0.6, 0.35, 0.7, 0.7), (0.3, 0.25, 1.6, 1.2)].iter().any(|&(d, least, most, reach)| {
                let reach = (reach * sp) as usize;
                let q = (x as f32 + d * sp).max(0.0) as usize;
                q < w && runs_in(&bin_line, w, q, tip.saturating_sub(reach), (tip + reach).min(h - 1)).iter().any(|r| (least * sp..=most * sp).contains(&((r.1 - r.0 + 1) as f32)))
            })
        };
        let oval = |g: usize| -> Option<f32> {
            let (r, sp) = (rhy_src[g], staves[notes[g].staff].sp);
            let edge = (0.12 * sp).round() as usize;
            // (fundida con la barra, el centro del bulto queda más cerca de ella)
            [0.0, 0.25, -0.25].iter().find_map(|d| {
                let c = Comp { x0: r.0, x1: r.1, y0: 0, y1: 0, area: 1, sx: notes[g].x, sy: r.2 + d * sp, wide_scan: false };
                typed_head(&clean0, w, h, &c, 1.06 * sp, (0.95, if crossed(g) { 0.75 } else { 0.4 })).map(|c| (c.x0, c.x1, c.sy / c.area as f32)).filter(|c| stem_run(&bin_line, w, h, c.0.saturating_sub(edge), c.1 + edge, c.2, sp).is_some())
                    // (el final de una barra, en la punta de la plica de su propia nota, tiene casi el tamaño de una cabeza)
                    .filter(|c| {
                        let run = |a: usize, b: usize, y: f32| stem_run(&bin_line, w, h, a.saturating_sub(edge), b + edge, y, sp);
                        let Some((x, _, _)) = run(c.0, c.1, c.2) else { return false };
                        !(0..notes.len()).any(|o| {
                            o != g && notes[o].staff == notes[g].staff && !notes[o].hollow && (notes[o].x - notes[g].x).abs() < 2.0 * sp && (rhy_src[o].2 - c.2).abs() > 1.2 * sp
                                && run(rhy_src[o].0, rhy_src[o].1, rhy_src[o].2).is_some_and(|(q, a, b)| q.abs_diff(x) <= edge.max(2) && a as f32 <= c.2 + 0.5 * sp && b as f32 >= c.2 - 0.5 * sp
                                    && !(crossed(g) && own_stem(o).is_some_and(|(s, _)| s.abs_diff(x) as f32 > 0.5 * sp))
                                    // (su cabeza está en la otra punta)
                                    && (!crossed(g) || (rhy_src[o].2 - a as f32).min(b as f32 - rhy_src[o].2) < 0.8 * sp))
                        })
                    })
                    .map(|c| c.2)
                    // (la cabeza de al lado, en un acorde, ya está contada)
                    .filter(|cy| (0..notes.len()).all(|o| o == g || notes[o].staff != notes[g].staff || (notes[o].x - notes[g].x).abs() > 0.7 * sp || (notes[o].y - cy).abs() > 0.4 * sp))
            })
        };
        // (una cabeza de adorno pegada a la barra que tiene debajo forma otro bulto: la barra le sale por los dos lados)
        let ghost: Vec<bool> = (0..notes.len())
            .map(|g| {
                !notes[g].hollow
                    // (las de una escalera ya se han mirado: son cabezas)
                    && !runs.contains(&(rhy_src[g].0, rhy_src[g].1, rhy_src[g].2))
                    && !ends.contains(&(rhy_src[g].0, rhy_src[g].1, rhy_src[g].2))
                    && ([&clean0[..], &bin_line[..]].iter().any(|img| stem_to_stem(img, w, h, notes[g].x, rhy_src[g].2, staves[notes[g].staff].sp))
                        || !packed(g) && raw_beam_sides(&bin_line, w, h, rhy_src[g], staves[notes[g].staff].sp, 0) == (true, true)
                        || notes[g].dir != 0 && (0..notes.len()).any(|r| {
                        notes[r].staff == notes[g].staff
                            && !notes[r].hollow
                            && notes[r].beams >= 1
                            && beam_blob(&bin_line, &clean0, w, h, rhy_src[r], rhy_src[g], &rhy_src, notes[r].dir, staves[notes[g].staff].sp, packed(g))
                    }))
            })
            .collect();
        // (no lo es la cabeza de la otra voz que roza la barra: un óvalo entero, con blanco alrededor)
        let real: Vec<Option<f32>> = (0..notes.len()).map(|g| if ghost[g] { oval(g) } else { None }).collect();
        let ghost: Vec<bool> = ghost.iter().zip(&real).map(|(g, r)| *g && r.is_none()).collect();
        for (g, cy) in real.iter().enumerate().filter_map(|(g, r)| r.map(|cy| (g, cy))) {
            let s = &staves[notes[g].staff];
            let step = ((s.bottom - cy) / (s.sp / 2.0)).round() as i32;
            (notes[g].step, notes[g].y) = (step, s.bottom - step as f32 * s.sp / 2.0);
            (note_boxes[g].1, rhy_src[g].2) = (cy, cy);
        }
        let mut k = ghost.iter();
        notes.retain(|_| !*k.next().unwrap());
        let mut k = ghost.iter();
        note_boxes.retain(|_| !*k.next().unwrap());
        let mut k = ghost.iter();
        rhy_src.retain(|_| !*k.next().unwrap());
    }
    share_chord_rhythm(&bin_line, &clean0, w, h, &staves, &rhy_src, &note_boxes, &mut notes, small_font);
    // (si al final su plica era la del otro lado, es otra voz y el puntillo no es suyo)
    for n in notes.iter_mut().filter(|n| lent.iter().any(|l| l.0 == n.x && l.1 == n.y && l.2 == -n.dir)) {
        n.dots = 0;
    }
    // una sola cabeza para dos voces (la guitarra: un bajo con puntillo y el arpegio que sale de él): lleva una plica barrada y otra,
    // hacia el otro lado, sin nada. El puntillo es de la larga, salvo que la barrada sea la primera de un ritmo con puntillo.
    for i in (0..notes.len()).filter(|&i| notes[i].dots > 0 && notes[i].beams > 0 && notes[i].dir != 0).collect::<Vec<_>>() {
        let sp = staves[notes[i].staff].sp;
        let n = &notes[i];
        let after = notes.iter().filter(|m| m.staff == n.staff && m.dir == n.dir && m.beams > 0 && m.x > n.x + 0.8 * sp).min_by(|a, b| a.x.total_cmp(&b.x));
        let uneven = after.is_some_and(|m| m.x < n.x + 9.0 * sp && m.beams > n.beams);
        let edge = if n.dir == 1 { rhy_src[i].0 } else { rhy_src[i].1 };
        // (si la siguiente también lleva puntillo, 9/16, el puntillo es de las dos; en un acorde, por ese lado siguen las otras cabezas)
        // (y el puntillo no es de la otra voz, apartada a la derecha)
        let beside = notes.iter().any(|m| m.staff == n.staff && m.dir == -n.dir && m.dots > 0 && (0.7..1.7).contains(&((m.x - n.x) / sp)) && (m.y - n.y).abs() < 1.8 * sp);
        let dotted = !beside && after.is_some_and(|m| m.x < n.x + 9.0 * sp && m.beams == n.beams && m.dots == n.dots);
        let chord = !beside && notes.iter().any(|m| m.staff == n.staff && !m.hollow && m.beams == n.beams && (m.x - n.x).abs() < 0.3 * sp && (0.8..=2.2).contains(&((m.y - n.y) * n.dir as f32 / sp)));
        if !uneven && !dotted && !chord && plain_stem(&bin_line, w, h, edge, rhy_src[i].2, -n.dir, sp) {
            notes[i].dots = 0;
        }
    }
    // El puntillo de una nota en una línea, con la otra voz una tercera más abajo y apartada a la derecha, cae encima de la cabeza
    // de ésta y sólo asoma por arriba. Las cabezas son simétricas: la que sube más de lo que baja lleva un puntillo pegado.
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem && notes[i].dir == -1 && notes[i].step.rem_euclid(2) == 0).collect::<Vec<_>>() {
        let (a, sp) = (&notes[i], staves[notes[i].staff].sp);
        let bump = notes.iter().any(|b| {
            if b.staff != a.staff || b.hollow || !b.stem || b.dir != 1 || b.step != a.step - 2 || !(0.85..1.6).contains(&((b.x - a.x) / sp)) {
                return false;
            }
            let (cy, r) = (b.y.round() as usize, (0.38 * sp) as usize);
            let most = (1.2 * sp) as usize;
            let reach = |up: bool| {
                ((b.x as usize).saturating_sub(r)..=(b.x as usize + r).min(w - 1))
                    .map(|x| (1..=most).take_while(|&k| if up { k <= cy && bin[(cy - k) * w + x] == 1 } else { cy + k < h && bin[(cy + k) * w + x] == 1 }).count())
                    .collect::<Vec<_>>()
            };
            let (up, down) = (reach(true), reach(false));
            let (u, d) = (*up.iter().max().unwrap_or(&0) as f32 / sp, *down.iter().max().unwrap_or(&0) as f32 / sp);
            // (el borde de una cabeza sube poco a poco; el del puntillo, de golpe)
            let m = ((0.15 * sp).round() as usize).max(2);
            let jump = up.windows(m + 1).map(|v| v[m] as f32 - v[0] as f32).fold(0.0, f32::max) / sp;
            (0.62..0.86).contains(&u) && u - d > 0.04 && d > 0.35 && jump >= 0.2
        });
        if bump {
            notes[i].dots = 1;
        }
    }
    // Dos voces a distancia de tercera, las dos en una línea: MuseScore les pone un solo puntillo, en el espacio de en medio. Es de
    // las dos si duran lo mismo: la nota siguiente de cada una va a la vez.
    for i in (0..notes.len()).filter(|&i| notes[i].dots == 0 && notes[i].stem && notes[i].dir != 0 && notes[i].step.rem_euclid(2) == 0).collect::<Vec<_>>() {
        let (a, sp) = (&notes[i], staves[notes[i].staff].sp);
        let next = |n: &Note| notes.iter().filter(|m| m.staff == n.staff && m.stem && m.dir == n.dir && m.x > n.x + 1.7 * sp).map(|m| m.x).min_by(f32::total_cmp);
        let bar = |x: f32| staves[a.staff].barlines.iter().any(|&b| b > a.x && b < x);
        // (o las dos primeras cabezas que vienen después van juntas, si no se sabe a qué voz es cada una)
        let together = |x: f32| {
            let mut then: Vec<&Note> = notes.iter().filter(|m| m.staff == a.staff && m.x > x + 1.2 * sp && m.x < x + 8.0 * sp && !bar(m.x)).collect();
            then.sort_by(|p, q| p.x.total_cmp(&q.x));
            let short = |m: &Note| m.stem && !m.hollow && m.beams > a.beams;
            then.len() >= 2 && then[1].x - then[0].x < 0.8 * sp && then[..2].iter().all(|m| short(m))
                // (o la siguiente es una sola cabeza con las dos plicas)
                || then.first().is_some_and(|m| short(m) && both_stems(&bin_line, w, h, m, sp))
        };
        let shared = notes.iter().any(|b| {
            b.staff == a.staff && b.stem && b.dots == 1 && b.dir == -a.dir && b.hollow == a.hollow && b.beams == a.beams
                && b.step.abs_diff(a.step) == 2
                && (0.25..1.4).contains(&((b.x - a.x).abs() / sp))
                && (next(a).zip(next(b)).is_some_and(|(p, q)| (p - q).abs() < 1.55 * sp && p < a.x + 12.0 * sp && !bar(p.max(q))) || a.beams > 0 && together(a.x.max(b.x)))
        });
        if shared {
            notes[i].dots = 1;
        }
    }
    // Hueco entre los corchetes o las barras y la plica de una nota: parece una blanca, pero está pegado a la plica, entre
    // la cabeza y la punta. (El centro de una blanca de otra voz queda a más de 0,8 espacios de una plica que no es suya.)
    {
        let ghost: Vec<bool> = (0..notes.len())
            .map(|g| {
                notes[g].hollow
                    && (0..notes.len()).any(|f| {
                        let (sp, cy) = (staves[notes[f].staff].sp, rhy_src[f].2);
                        let gy = rhy_src[g].2;
                        if notes[f].hollow || notes[f].beams == 0 || (notes[f].x - notes[g].x).abs() > 2.0 * sp || (gy < cy) != (notes[f].dir == 1) {
                            return false;
                        }
                        let side = if notes[f].dir == 1 { rhy_src[f].1 } else { rhy_src[f].0 } as f32;
                        // (con su propia plica al otro lado y hacia el otro lado, es la blanca de la otra voz)
                        if notes[g].stem && notes[g].dir == -notes[f].dir && stem_run(&bin_line, w, h, rhy_src[g].0, rhy_src[g].1, gy, sp).is_some_and(|s| (s.0 as f32 - side).abs() > 0.8 * sp) {
                            return false;
                        }
                        // (o hacia el mismo lado: un palo recto y largo por el otro borde del hueco, que empieza o acaba en él)
                        let (near, m) = (gy as usize, (0.3 * sp) as usize);
                        let own_stick = |edge: usize| {
                            (edge.saturating_sub(m)..=(edge + m).min(w - 1)).filter(|&x| (x as f32 - side).abs() > 0.8 * sp).any(|x| {
                                let ink = |y: usize| bin_line[y * w + x] == 1;
                                let up = (1..=near.min((4.0 * sp) as usize)).take_while(|&k| ink(near - k)).count() as f32;
                                let down = (1..=(4.0 * sp) as usize).take_while(|&k| near + k < h && ink(near + k)).count() as f32;
                                // (los corchetes encadenados también, pero son más gruesos que una plica)
                                let wide = |y: usize| (x.saturating_sub(m)..=(x + m).min(w - 1)).filter(|&q| bin_line[y * w + q] == 1 && bin_line[(y + 1).min(h - 1) * w + q] == 1 && bin_line[(y + 2).min(h - 1) * w + q] == 1).count() as f32 > 0.3 * sp;
                                let rows = if up > down { near - up as usize..near } else { near..near + down as usize };
                                let thick = rows.clone().filter(|&y| wide(y)).count();
                                up.max(down) >= 2.0 * sp && up.min(down) <= 0.6 * sp && thick * 4 <= rows.len()
                            })
                        };
                        let outside = gy < staves[notes[g].staff].top - 0.8 * sp || gy > staves[notes[g].staff].bottom + 0.8 * sp;
                        if outside && (own_stick(rhy_src[g].0) || own_stick(rhy_src[g].1)) {
                            return false;
                        }
                        stem_run(&bin_line, w, h, rhy_src[f].0, rhy_src[f].1, cy, sp).map_or(false, |(x, a, b)| {
                            // (en la columna de la cabeza y lejos de las barras es la blanca de la otra voz, con las dos plicas juntas)
                            let tip = if notes[f].dir == 1 { a } else { b } as f32;
                            // (con la plica hacia abajo, el corchete cae en esa misma columna)
                            let mate = notes[f].dir == 1 && (notes[g].x - notes[f].x).abs() <= 0.15 * sp && (gy - tip).abs() >= (1.0 + notes[f].beams as f32) * sp;
                            !mate
                                && (x as f32 - side).abs() <= 0.25 * sp
                                && (notes[g].x - x as f32).abs() < 0.8 * sp
                                && (gy - cy).abs() > 0.7 * sp
                                && gy > a as f32 - 0.2 * sp
                                && gy < b as f32 + 0.2 * sp
                        })
                    })
            })
            .collect();
        let mut k = ghost.iter();
        notes.retain(|_| !*k.next().unwrap());
        let mut k = ghost.iter();
        note_boxes.retain(|_| !*k.next().unwrap());
        let mut k = ghost.iter();
        rhy_src.retain(|_| !*k.next().unwrap());
    }

    // Dos voces en las mismas cabezas, cada una con su plica y sus barras: todas las del grupo cuentan con la plica hacia el mismo lado
    {
        let mut order: Vec<usize> = (0..notes.len()).filter(|&i| !notes[i].hollow && notes[i].stem && notes[i].beams > 0).collect();
        order.sort_by(|&a, &b| notes[a].staff.cmp(&notes[b].staff).then(notes[a].x.total_cmp(&notes[b].x)));
        let both = |notes: &[Note], i: usize| {
            let sp = staves[notes[i].staff].sp;
            both_stems(&bin_line, w, h, &notes[i], sp) && [1, -1].iter().all(|&want| {
                let q = stem_and_beams(&bin_line, &clean0, w, h, rhy_src[i].0, rhy_src[i].1, note_boxes[i].1, sp, want, false, small_font, &[]);
                q.0 && q.1 == notes[i].beams && q.2 == want
            })
        };
        let near = |notes: &[Note], i: usize, j: usize| {
            notes[i].staff == notes[j].staff && notes[i].beams == notes[j].beams && (1.6..5.0).contains(&((notes[j].x - notes[i].x) / staves[notes[i].staff].sp))
        };
        for p in 1..order.len() {
            if !near(&notes, order[p - 1], order[p]) || notes[order[p - 1]].dir * notes[order[p]].dir != -1 || !both(&notes, order[p - 1]) || !both(&notes, order[p]) {
                continue;
            }
            // (hacia arriba, y las de antes y las de después también)
            let (mut a, mut b) = (p - 1, p);
            while a > 0 && near(&notes, order[a - 1], order[a]) && both(&notes, order[a - 1]) { a -= 1; }
            while b + 1 < order.len() && near(&notes, order[b], order[b + 1]) && both(&notes, order[b + 1]) { b += 1; }
            order[a..=b].iter().for_each(|&k| notes[k].dir = 1);
        }
    }

    notes.sort_by(|a, b| {
        a.staff
            .cmp(&b.staff)
            .then(a.x.partial_cmp(&b.x).unwrap())
            .then(b.step.cmp(&a.step))
    });
    // Los corchetes de una plica hacia abajo se enroscan bajo la cabeza y su hueco parece una blanca:
    // una cabeza hueca justo debajo de una maciza con corchetes y la plica hacia abajo es ese corchete
    // (una blanca no puede compartir plica con una corchea).
    {
        let ghost: Vec<bool> = notes
            .iter()
            .map(|hn| {
                hn.hollow
                    && notes.iter().any(|f| {
                        let sp_f = staves[f.staff].sp;
                        // (si cuenta la plica de la otra voz, hacia arriba, la de abajo tiene que seguir más allá del hueco)
                        let down = if f.dir == -1 { hn.y } else { hn.y + sp_f };
                        f.staff == hn.staff
                            && !f.hollow
                            && (f.dir == -1 || hn.dir == 1)
                            && f.beams >= 1
                            && (f.x - hn.x).abs() < 0.5 * sp_f
                            && hn.y - f.y > 1.2 * sp_f
                            && hn.y - f.y < 4.0 * sp_f
                            // (la plica baja hasta el hueco: si acaba antes, en su barra, es la blanca de la otra voz)
                            && (((f.x - 0.95 * sp_f).max(0.0) as usize)..=(f.x - 0.3 * sp_f).max(0.0) as usize)
                                .any(|x| ((f.y + 0.4 * sp_f) as usize..=(down as usize).min(h - 1)).filter(|&y| bin_line[y * w + x] == 0).count() <= 2)
                            // (y con su propia plica, que sube por la derecha de la corchea hasta pasarla, es la blanca de la otra voz)
                            && !(((hn.x + 0.3 * sp_f).max(f.x + 0.6 * sp_f) as usize)..=((hn.x + 0.8 * sp_f) as usize).min(w - 1))
                                .any(|x| ((f.y - 0.8 * sp_f).max(0.0) as usize..=(hn.y - 0.5 * sp_f) as usize).all(|y| bin_line[y * w + x] == 1))
                    })
            })
            .collect();
        let mut k = 0;
        notes.retain(|_| {
            k += 1;
            !ghost[k - 1]
        });
    }
    // Indicaciones de compás (también a mitad de pentagrama): sus cifras no son notas
    for si in 0..staves.len() {
        let m = find_meters(&clean0, w, &comps0, &staves[si]);
        staves[si].meters = m;
    }
    // (las manuscritas de debajo de un «1» o de un «4», unidas a otra cosa, se conocen por el hueco del «4», leído como una blanca)
    for n in notes.iter().filter(|n| n.hollow) {
        if let Some(m) = pen_four(&bin, w, h, n.x, n.y, &staves[n.staff]) {
            staves[n.staff].meters.push(m);
        }
    }
    staves.iter_mut().for_each(|s| s.meters.sort_by(|a, b| a.0.total_cmp(&b.0)));
    same_meters(&clean0, w, h, &mut staves);
    {
        let inside = |si: usize, x: f32| staves[si].meters.iter().any(|&(a, b)| x >= a - 0.2 * staves[si].sp && x <= b + 0.2 * staves[si].sp);
        // ni los blancos de una clave de do o de fa a mitad de línea
        let c_clefs = |n: &Note| {
            let s = &staves[n.staff];
            s.clefs.iter().any(|(x, k)| !matches!(k.as_str(), "treble" | "bass") && (x - 2.7 * s.sp..x + 0.2 * s.sp).contains(&n.x))
        };
        // (ni los de la clave de do del principio: lleva una barra muy gruesa que va de la primera línea a la última; la del corchete del
        // sistema sigue más allá)
        let first_c: Vec<Option<f32>> = staves.iter().map(|s| {
            let sp = s.sp;
            let (ya, yb) = ((s.top + 0.15 * sp) as usize, ((s.bottom - 0.15 * sp) as usize).min(h - 1));
            let full = |x: usize| (ya..=yb).filter(|&y| bin[y * w + x] == 1).count() * 20 >= (yb + 1 - ya) * 19;
            let from = s.x0.max(0.0) as usize;
            let mut start = None;
            for x in from..((s.x0 + 4.0 * sp) as usize).min(w) {
                match (full(x), start) {
                    (true, None) => start = Some(x),
                    (false, Some(a)) => {
                        let mid = (a + x) / 2;
                        let free = |y: f32| y < 0.0 || y as usize >= h || bin[y as usize * w + mid] == 0;
                        if (0.35 * sp..=0.9 * sp).contains(&((x - a) as f32)) && free(s.top - 0.7 * sp) && free(s.bottom + 0.7 * sp) {
                            return Some(a as f32);
                        }
                        start = None;
                    }
                    _ => {}
                }
            }
            None
        }).collect();
        let c_clefs = |n: &Note| c_clefs(n) || first_c[n.staff].is_some_and(|x| n.x > x && n.x < x + 2.9 * staves[n.staff].sp);
        notes.retain(|n| !(n.hollow && (c_clefs(n) || beam_corner(&clean0, w, h, n, staves[n.staff].sp) || !n.stem && inside_c(&clean0, w, h, n, &staves[n.staff]) || bass_loop(&comps0, &clean0, &bin, w, n, &staves[n.staff]))));
        // ni el hueco entre dos cabezas de un acorde y el arpegio o la alteración de al lado (la de una segunda va más separada)
        let around: Vec<(f32, f32)> = notes.iter().map(|n| (n.x, n.y)).collect();
        let gap = |n: &Note| {
            let sp = staves[n.staff].sp;
            let next = |k: f32| around.iter().any(|b| (0.5..1.05).contains(&((b.0 - n.x).abs() / sp)) && (0.3..0.7).contains(&(k * (b.1 - n.y) / sp)));
            next(1.0) && next(-1.0)
        };
        notes.retain(|n| !(n.hollow && gap(n)));
        // (en un acorde hay otra cabeza debajo)
        let heads: Vec<(f32, f32)> = notes.iter().map(|n| (n.x, n.y)).collect();
        let below = |n: &Note, sp: f32| heads.iter().any(|h| (h.0 - n.x).abs() < 1.5 * sp && (0.3 * sp..2.2 * sp).contains(&(h.1 - n.y)));
        notes.retain(|n| !(n.hollow && n.y > staves[n.staff].bottom + 0.8 * staves[n.staff].sp && !below(n, staves[n.staff].sp) && inside_p(&bin, w, h, n, staves[n.staff].sp)));
        // (dos redondas a distancia de tercera también hacen un trazo grueso y alto a la derecha)
        let whites: Vec<(f32, f32)> = notes.iter().filter(|n| n.hollow).map(|n| (n.x, n.y)).collect();
        let pair = |n: &Note, sp: f32| whites.iter().any(|q| (q.0 - n.x).abs() < 0.3 * sp && (0.8 * sp..1.3 * sp).contains(&(q.1 - n.y).abs()));
        notes.retain(|n| !inside(n.staff, n.x) && !(n.hollow && !pair(n, staves[n.staff].sp) && n.y > staves[n.staff].top && n.y < staves[n.staff].bottom && inside_four(&bin, w, h, n, staves[n.staff].sp)));
        // clave y armadura: sus signos (un sostenido tiene «plica») no son notas
        notes.retain(|n| header_ends[n.staff].map_or(true, |hx| n.x > hx as f32 + 0.3 * staves[n.staff].sp));
    }
    Heads { staves, notes, boxes: head_boxes, header_ends }
}

/// Las notas de un acorde comparten plica y, por tanto, barras: se cuentan una vez, desde la cabeza más cercana a la punta.
/// Cada cabeza por su cuenta se equivoca de sentido cuando el acorde es ancho: la de abajo de una octava con la plica hacia
/// abajo ve más plica por encima, y toma la cabeza de arriba por una barra.
fn share_chord_rhythm(
    bin: &[u8],
    dark: &[u8],
    w: usize,
    h: usize,
    staves: &[Staff],
    src: &[(usize, usize, f32, bool)],
    note_boxes: &[(usize, f32)],
    notes: &mut [Note],
    thin: bool,
) {
    // dos voces a distancia de tercera, la de abajo algo corrida a la derecha: su plica sube rozando la cabeza de arriba, pero la de
    // arriba tiene la suya, que nace en ella y baja por la izquierda
    for a in 0..notes.len() {
        let (sp, y) = (staves[notes[a].staff].sp, note_boxes[a].1);
        let pair = |b: usize| {
            let (dx, dy) = (src[b].0 as f32 - src[a].0 as f32, note_boxes[b].1 - y);
            !src[b].3 && notes[b].dir == 1 && notes[b].staff == notes[a].staff && (0.8 * sp..=1.25 * sp).contains(&dy) && (0.18 * sp..=0.7 * sp).contains(&dx)
        };
        if src[a].3 || notes[a].dir != 1 || !(0..notes.len()).any(pair) {
            continue;
        }
        let near = ((0.15 * sp) as usize).max(2);
        let own = (src[a].0.saturating_sub(near)..=src[a].0 + near).any(|x| {
            runs_in(bin, w, x, (y - 2.0 * sp).max(0.0) as usize, ((y + 3.5 * sp) as usize).min(h - 1)).iter().any(|r| r.0 as f32 >= y - 0.7 * sp && r.0 as f32 <= y + 0.6 * sp && r.1 as f32 >= y + 2.4 * sp)
        });
        let q = if own { stem_and_beams(bin, dark, w, h, src[a].0, src[a].1, y, sp, -2, false, thin, &[]) } else { (false, 0, 0) };
        if q.0 && q.2 == -1 {
            // (y el borde de la otra cabeza no es una barra: se cuentan por debajo de ella)
            let foot = |x: usize| {
                let ya = (0..notes.len()).filter(|&b| pair(b)).map(|b| note_boxes[b].1 + 0.7 * sp).fold(y, f32::max) as usize;
                runs_in(dark, w, x, ya, ((y + 5.5 * sp) as usize).min(h - 1)).iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.3 * sp).count() as u8
            };
            let side = (0.45 * sp).round() as usize;
            let beams = q.1.min(foot(src[a].0.saturating_sub(side)).max(foot(src[a].0 + side)));
            notes[a].dir = -1;
            notes[a].beams = beams;
        }
    }
    // plica (columna, inicio, fin) de cada cabeza maciza
    let stems: Vec<Option<(usize, usize, usize)>> = (0..notes.len())
        .map(|i| if src[i].3 { None } else { stem_run(bin, w, h, src[i].0, src[i].1, note_boxes[i].1, staves[notes[i].staff].sp) })
        .collect();
    let staff_of_note: Vec<usize> = notes.iter().map(|n| n.staff).collect();
    let second = |a: usize, b: usize| {
        let sp = staves[staff_of_note[a]].sp;
        // (en un acorde la de la derecha es la de arriba; al revés son dos voces)
        let chord = (src[a].0 > src[b].0) == (note_boxes[a].1 < note_boxes[b].1);
        chord && staff_of_note[a] == staff_of_note[b] && is_second((src[a].0, note_boxes[a].1), (src[b].0, note_boxes[b].1), sp)
    };
    // dos voces a distancia de segunda o de tercera: la de arriba con la plica hacia abajo y la de abajo, algo corrida a la derecha, con
    // la plica hacia arriba. No son un acorde.
    let mut voices: Vec<(usize, usize)> = Vec::new();
    for a in (0..notes.len()).filter(|&a| notes[a].dir == -1 && stems[a].is_some()) {
        let sp = staves[notes[a].staff].sp;
        voices.extend((0..notes.len()).filter(|&b| notes[b].dir == 1 && stems[b].is_some() && notes[b].staff == notes[a].staff).filter(|&b| {
            let (dx, dy) = (src[b].0 as f32 - src[a].0 as f32, note_boxes[b].1 - note_boxes[a].1);
            (0.3 * sp..=1.25 * sp).contains(&dy) && (0.2 * sp..=0.8 * sp).contains(&dx)
        }).map(|b| (a, b)));
    }
    // (y el borde de la cabeza de la otra no es una barra)
    for &(a, b) in &voices {
        for (n, up) in [(a, false), (b, true)] {
            let sp = staves[notes[n].staff].sp;
            let own = if up { src[n].1 } else { src[n].0 };
            let Some((col, s, e)) = stems[n].filter(|t| notes[n].beams > 0 && t.0.abs_diff(own) as f32 <= 0.3 * sp) else { continue };
            // (hasta 2,3 espacios desde la punta, sin llegar a la otra cabeza)
            let (near, edge) = ((2.3 * sp) as usize, 0.65 * sp);
            let (ya, yb) = if up { (s.saturating_sub(2), (s + near).min((note_boxes[a].1 - edge).max(0.0) as usize)) } else { (e.saturating_sub(near).max((note_boxes[b].1 + edge) as usize), (e + 2).min(h - 1)) };
            let side = (0.45 * sp).round() as usize;
            let count = |x: usize| if ya >= yb { 0 } else { runs_in(dark, w, x, ya, yb).iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.2 * sp).count() as u8 };
            notes[n].beams = notes[n].beams.min(count(col.saturating_sub(side)).max(count((col + side).min(w - 1))));
        }
    }
    let mut done = vec![false; notes.len()];
    for i in 0..notes.len() {
        let Some((col, s, e)) = stems[i] else { continue };
        if done[i] {
            continue;
        }
        let sp = staves[notes[i].staff].sp;
        let tol = (0.7 * sp) as usize;
        let group: Vec<usize> = (0..notes.len())
            .filter(|&j| {
                // una encima de otra: la nota de al lado también puede rozar esta plica
                let column = src[j].0.abs_diff(src[i].0) as f32 <= 0.35 * sp || second(j, i) || (0..notes.len()).any(|k| second(j, k) && src[k].0.abs_diff(src[i].0) as f32 <= 0.35 * sp);
                column && !voices.contains(&(i, j)) && !voices.contains(&(j, i)) && notes[j].staff == notes[i].staff && stems[j].map_or(false, |t| t.0.abs_diff(col) <= 3 && t.1.abs_diff(s) <= tol && t.2.abs_diff(e) <= tol)
            })
            .collect();
        for &j in &group {
            done[j] = true;
        }
        let y = |j: usize| note_boxes[j].1;
        let top = group.iter().copied().min_by(|&a, &b| y(a).total_cmp(&y(b))).unwrap();
        let low = group.iter().copied().max_by(|&a, &b| y(a).total_cmp(&y(b))).unwrap();
        if y(low) - y(top) < 0.7 * sp {
            continue;
        }
        // lo que sobresale la plica por cada lado: si sobresale por los dos son dos voces
        let (over, under) = (y(top) - s as f32, e as f32 - y(low));
        if over.max(under) < 1.8 * sp || over.min(under) > 0.8 * sp {
            continue;
        }
        let (tip, dir) = if over > under { (top, 1) } else { (low, -1) };
        // dos voces pegadas, cada una con su plica: la del otro extremo sale de su cabeza por el otro lado y hacia el otro lado
        let far = if dir == 1 { low } else { top };
        let other = notes[far].stem && notes[far].dir == -dir && {
            let reach = (2.2 * sp) as usize;
            let (a, b) = if dir == 1 { (src[far].0.saturating_sub(2), src[far].0 + 2) } else { (src[far].1.saturating_sub(2), src[far].1 + 2) };
            (a..=b).filter(|&x| x < w && x.abs_diff(col) > (0.6 * sp) as usize).any(|x| {
                let at = |k: usize| if dir == 1 { y(far) as usize + k } else { (y(far) as usize).saturating_sub(k) };
                ((0.4 * sp) as usize..=reach).filter(|&k| at(k) >= h || bin[at(k) * w + x] == 0).count() <= 1
            })
        };
        // (las redondas de la otra voz pegadas a la plica no son barras)
        let wholes: Vec<(f32, f32, usize, bool)> = (0..notes.len())
            .filter(|&j| notes[j].staff == notes[i].staff && notes[j].hollow && !notes[j].stem && (notes[j].x - col as f32).abs() <= 1.6 * sp && y(j) > s as f32 && y(j) < e as f32)
            .map(|j| (notes[j].x, y(j), usize::MAX, true))
            .collect();
        let (stem, beams, _) = stem_and_beams(bin, dark, w, h, src[tip].0, src[tip].1, y(tip), sp, 2 * dir, src[tip].3, thin, &wholes);
        let beams = if src[tip].3 { beams } else { stub_flag(dark, w, (col, s, e), dir, over.max(under) / sp, sp, beams) };
        if stem {
            for j in group {
                if other && j != tip && notes[j].dir == -dir {
                    continue;
                }
                notes[j].stem = true;
                notes[j].dir = dir;
                notes[j].beams = beams;
            }
        }
    }
}

/// Corchete de un acorde cuya plica asoma poco: cae pegado a la cabeza de la punta y no se ve, o, si es gordo, parece dos. Se conoce
/// en que nace de la punta hacia la derecha, y en que no llega tan lejos como una barra. `past`: lo que asoma, en espacios.
fn stub_flag(clean: &[u8], w: usize, (col, a, b): (usize, usize, usize), dir: i8, past: f32, sp: f32, beams: u8) -> u8 {
    if beams != 0 && beams != 2 {
        return beams;
    }
    let rows = (0..(0.9 * sp) as usize).filter(|&k| {
        let y = if dir == 1 { a + k } else { b - k };
        let ink = |x: usize| clean[y * w + x] == 1;
        // (una línea adicional sale por los dos lados)
        (col..w).take_while(|&x| ink(x)).count() as f32 >= 0.22 * sp && (0..=col).rev().take_while(|&x| ink(x)).count() as f32 <= 0.3 * sp
    });
    if (rows.count() as f32) < 0.2 * sp {
        return beams;
    }
    let far = (col + (1.4 * sp) as usize).min(w - 1);
    let (ya, yb) = if dir == 1 { (a, a + (0.6 * sp) as usize) } else { (b - (0.6 * sp) as usize, b) };
    if beams == 0 && past < 1.8 || beams == 2 && past < 2.2 && runs_in(clean, w, far, ya, yb).is_empty() { 1 } else { beams }
}

/// ¿Son dos cabezas (borde izquierdo, altura) a medio espacio, una a cada lado de la misma plica?
fn is_second(a: (usize, f32), b: (usize, f32), sp: f32) -> bool {
    (0.3 * sp..=0.75 * sp).contains(&(a.1 - b.1).abs()) && (0.85 * sp..=1.3 * sp).contains(&(a.0.abs_diff(b.0) as f32))
}

/// ¿Sale de la cabeza de centro `cx` una plica en el sentido `dir`, distinta de la de la columna `other`?
fn other_stem(bin: &[u8], w: usize, h: usize, cx: f32, other: usize, cy: f32, dir: i8, sp: f32) -> bool {
    let from = cy as usize;
    let edge = cx + dir as f32 * 0.66 * sp;
    let step = |k: usize| if dir == 1 { from.wrapping_sub(k) } else { from + k };
    let (xa, xb) = ((edge - 0.24 * sp).max(0.0) as usize, (edge + 0.24 * sp) as usize);
    (xa..=xb).filter(|x| x.abs_diff(other) as f32 > 0.6 * sp).any(|x| ((0.5 * sp) as usize..=(2.2 * sp) as usize).all(|k| x < w && step(k) < h && bin[step(k) * w + x] == 1))
}

/// ¿Sale del borde `edge` de una cabeza una plica en el sentido `dir`, y sólo en ése, sin barra ni corchete en la punta?
fn plain_stem(bin: &[u8], w: usize, h: usize, edge: usize, cy: f32, dir: i8, sp: f32) -> bool {
    let (from, m, long) = (cy as usize, (0.3 * sp) as usize, (4.5 * sp) as usize);
    let ink = |x: usize, y: usize| x < w && y < h && bin[y * w + x] == 1;
    let run = |x: usize, dir: i8| (1..=long).take_while(|&k| ink(x, if dir == 1 { from.wrapping_sub(k) } else { from + k })).count();
    (edge.saturating_sub(m)..=edge + m).any(|x| {
        let (own, back) = (run(x, dir), run(x, -dir));
        let side = (0.45 * sp).round() as usize;
        let tip = |x: usize| (own.saturating_sub((1.4 * sp) as usize)..=own).filter(|&k| ink(x, if dir == 1 { from.wrapping_sub(k) } else { from + k })).count() as f32;
        (2.0 * sp..4.5 * sp).contains(&(own as f32)) && back as f32 <= 0.6 * sp && tip(x + side).max(tip(x.saturating_sub(side))) <= 0.28 * sp
    })
}

/// Racha vertical más larga (columna, inicio, fin) que toca un lado de la cabeza a la altura `cy`.
fn stem_run(bin: &[u8], w: usize, h: usize, x0: usize, x1: usize, cy: f32, sp: f32) -> Option<(usize, usize, usize)> {
    let mut best: Option<(usize, usize, usize)> = None;
    for x in (x0.saturating_sub(1)..x0 + 3).chain(x1.saturating_sub(3)..x1 + 3).filter(|&x| x < w) {
        let ink = |y: usize| bin[y * w + x] == 1;
        // la plica toca la cabeza un poco por encima (a la derecha) o por debajo (a la izquierda) de su centro
        let near = 0.5 * sp;
        let (mut y0, y1) = ((cy - near).max(0.0) as usize, ((cy + near) as usize).min(h - 1));
        // (en la misma columna puede haber antes una línea del pentagrama suelta)
        while y0 <= y1 {
            if !ink(y0) {
                y0 += 1;
                continue;
            }
            let (mut s, mut e) = (y0, y0);
            while let Some(y) = (1..=3).map(|d| s.wrapping_sub(d)).find(|&y| y < h && ink(y)) {
                s = y;
            }
            while let Some(y) = (1..=3).map(|d| e + d).find(|&y| y < h && ink(y)) {
                e = y;
            }
            if (e + 1 - s) as f32 >= 2.4 * sp && best.map_or(true, |(_, a, b)| e - s > b - a) {
                best = Some((x, s, e));
            }
            y0 = e + 1;
        }
    }
    best
}

/// Marca los pentagramas unidos al siguiente por una barra vertical continua que cruza el hueco entre ambos.
fn mark_joined(bin: &[u8], w: usize, h: usize, staves: &mut [Staff]) {
    for i in 0..staves.len().saturating_sub(1) {
        let (a, b) = (&staves[i], &staves[i + 1]);
        let y0 = (a.bottom + 0.5 * a.sp).ceil() as usize;
        let y1 = (b.top - 0.5 * b.sp).floor() as usize;
        if y1 <= y0 + 2 || y1 >= h {
            continue;
        }
        let mut xs: Vec<f32> = a.barlines.clone();
        xs.push(a.x0);
        let mut joined = false;
        for bx in xs {
            for dx in -2i32..=2 {
                let x = bx.round() as i32 + dx;
                if x < 0 || x as usize >= w {
                    continue;
                }
                let dark = (y0..=y1).filter(|&y| bin[y * w + x as usize] != 0).count();
                if dark as f32 >= 0.95 * (y1 - y0 + 1) as f32 {
                    joined = true;
                }
            }
            if joined {
                break;
            }
        }
        staves[i].joined = joined;
    }
}

// ---------------------------------------------------------------- pentagramas

fn find_staves(bin: &[u8], w: usize, h: usize, wavy: bool) -> Vec<Staff> {
    // filas con una línea horizontal larga
    let mut rows: Vec<(usize, usize, usize)> = Vec::new(); // (y, x_ini, x_fin) de la racha más larga
    let mut short_rows: Vec<(usize, usize, usize)> = Vec::new(); // lo mismo, las que no llegan a 0,3 del ancho
    // se toleran huecos de hasta 2 px (línea muy fina o anti-alias); en una foto poco nítida, más largos
    let holes = if wavy { (w / 550).max(2) } else { 2 };
    for y in 0..h {
        let row = &bin[y * w..(y + 1) * w];
        let (mut best, mut bs) = (0usize, 0usize);
        let (mut cur, mut cs) = (0usize, 0usize);
        let mut gap = 0usize;
        for (x, &v) in row.iter().enumerate() {
            if v == 1 {
                if cur == 0 {
                    cs = x;
                }
                cur += 1 + gap;
                gap = 0;
                if cur > best {
                    best = cur;
                    bs = cs;
                }
            } else if cur > 0 && gap < holes {
                gap += 1;
            } else {
                cur = 0;
                gap = 0;
            }
        }
        if best as f32 >= 0.3 * w as f32 {
            rows.push((y, bs, bs + best - 1));
        } else if best as f32 >= 0.06 * w as f32 {
            short_rows.push((y, bs, bs + best - 1));
        }
    }
    let mut staves = staves_from_rows(&rows);
    add_short_staves(&short_rows, &mut staves, wavy);
    if wavy {
        add_hidden_staves(bin, w, h, &mut staves);
    }
    staves
}

/// En una foto, un pentagrama pequeño, algo curvado o con las líneas a trozos no deja cinco filas seguidas y se perdía entero. Se
/// busca donde no se ha visto ninguno, sabiendo ya por sus vecinos qué espacio y qué márgenes tiene: se sigue a trozos cortos, de
/// dentro afuera, y en casi todos tienen que verse sus cinco líneas con blanco entre ellas.
fn add_hidden_staves(bin: &[u8], w: usize, h: usize, staves: &mut Vec<Staff>) {
    // (de alguno sólo se ha visto un trozo, y a veces corrido de línea: se queda si no aparece entero)
    let mut wide: Vec<f32> = staves.iter().map(|s| s.x1 - s.x0).collect();
    wide.sort_by(f32::total_cmp);
    let Some(&usual_wide) = wide.get(wide.len() / 2) else { return };
    let (whole, part): (Vec<Staff>, Vec<Staff>) = staves.drain(..).partition(|s| s.x1 - s.x0 >= 0.7 * usual_wide);
    *staves = whole;
    if staves.is_empty() {
        staves.extend(part);
        staves.sort_by(|a, b| a.top.total_cmp(&b.top));
        return;
    }
    let p = prefix_rows(bin, w, h);
    // los tres pentagramas más cercanos dicen el espacio y los márgenes
    let usual = |y: f32| -> (f32, f32, f32) {
        let mut near: Vec<&Staff> = staves.iter().collect();
        near.sort_by(|a, b| (a.top - y).abs().total_cmp(&(b.top - y).abs()));
        near.truncate(3);
        let mid = |f: fn(&Staff) -> f32| {
            let mut v: Vec<f32> = near.iter().map(|s| f(s)).collect();
            v.sort_by(f32::total_cmp);
            v[v.len() / 2]
        };
        (mid(|s| s.sp), mid(|s| s.x0), mid(|s| s.x1))
    };
    // en el trozo que empieza en x: (cuánto destacan las líneas, si se ven)
    let piece = |x: f32, len: f32, top: f32, sp: f32| -> (f32, bool) {
        let (a, b) = (x as isize, (x + len) as isize);
        let row = |y: f32| if y < 0.0 || y >= h as f32 { 0.0 } else { row_sum(&p, w, y as usize, a, b) as f32 / len };
        let on = [0, 1, 2, 3, 4].map(|k| row((top + k as f32 * sp).round()));
        let line = [0, 1, 2, 3, 4].map(|k| { let y = (top + k as f32 * sp).round(); row(y - 1.0).max(on[k]).max(row(y + 1.0)) });
        let gap = [0, 1, 2, 3].map(|k| row((top + (k as f32 + 0.5) * sp).round()));
        // (unas cabezas o una barra tapan algún espacio)
        let seen = line.iter().filter(|&&v| v >= 0.7).count() >= 4 && gap.iter().filter(|&&v| v <= 0.45).count() >= 2;
        (line.iter().chain(&on).sum::<f32>() / 2.0 - 1.25 * gap.iter().sum::<f32>(), seen)
    };
    let mut found: Vec<(f32, Staff)> = Vec::new();
    for y in 0..h {
        let y = y as f32;
        let (usual_sp, x0, x1) = usual(y);
        if usual_sp < 5.0 || y + 4.0 * usual_sp >= h as f32 || staves.iter().any(|s| y + 5.0 * usual_sp > s.top && y < s.bottom + s.sp) {
            continue;
        }
        let len = 2.5 * usual_sp;
        let n = ((x1 - x0) / len) as usize;
        if n < 12 {
            continue;
        }
        for sp in [0.94, 0.97, 1.0, 1.03, 1.06].map(|k| k * usual_sp) {
            let at = |k: usize| x0 + k as f32 * len;
            if (n / 2 - 3..n / 2 + 3).filter(|&k| piece(at(k), len, y, sp).1).count() < 4 {
                continue;
            }
            let mut walk: Vec<(f32, bool)> = vec![(0.0, true); n]; // (cuánto baja, si se ve)
            let mut total = 0.0;
            for right in [true, false] {
                let (mut off, mut speed) = (0f32, 0f32);
                let steps: Vec<usize> = if right { (n / 2..n).collect() } else { (0..n / 2).rev().collect() };
                for k in steps {
                    let guess = off + speed;
                    let (o, (v, seen)) = (-4..=4)
                        .map(|d| guess + d as f32 * 0.07 * sp)
                        .map(|o| (o, piece(at(k), len, y + o, sp)))
                        .max_by(|a, b| (a.1 .0 - (a.0 - guess).abs() / sp).total_cmp(&(b.1 .0 - (b.0 - guess).abs() / sp)))
                        .unwrap();
                    if seen {
                        speed = 0.5 * speed + 0.5 * (o - off);
                        off = o;
                        total += v;
                    } else {
                        off = guess;
                        speed *= 0.8;
                    }
                    walk[k] = (off, seen);
                }
            }
            if (walk.iter().filter(|p| p.1).count() as f32) < 0.65 * n as f32 {
                continue;
            }
            // (un trozo suelto que se va un par de píxeles no cuenta: se toma la mediana de los de alrededor)
            let middle = |v: &[(f32, bool)]| {
                let mut v: Vec<f32> = v.iter().map(|p| p.0).collect();
                v.sort_by(f32::total_cmp);
                v[v.len() / 2]
            };
            let level = middle(&walk[n / 3..n - n / 3]);
            // sólo vale hasta donde sigue a la misma altura: más allá, quien lo lee ya sigue sus líneas
            let flat = |k: &usize| (middle(&walk[k.saturating_sub(3)..(k + 4).min(n)]) - level).abs() <= 0.25 * sp;
            let first = (0..=n / 2).rev().take_while(flat).filter(|&k| walk[k].1).last().unwrap_or(n / 2);
            let last = (n / 2..n).take_while(flat).filter(|&k| walk[k].1).last().unwrap_or(n / 2);
            let y = y + level;
            found.push((total, Staff {
                top: y, bottom: y + 4.0 * sp, sp, x0: at(first).max(0.0), x1: (at(last) + len).min(w as f32 - 1.0),
                barlines: vec![], line_px: near_px(staves, y), clef: None, key: None, joined: false, repeats: vec![], voltas: vec![], meters: vec![],
                keys: vec![], clefs: vec![], slope: 0.0, bend: vec![], wavy: false, worn: false,
            }));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, s) in found {
        if staves.iter().all(|t| s.bottom + s.sp < t.top || s.top > t.bottom + s.sp) {
            staves.push(s);
        }
    }
    for s in part {
        if staves.iter().all(|t| s.bottom < t.top || s.top > t.bottom) {
            staves.push(s);
        }
    }
    staves.sort_by(|a, b| a.top.total_cmp(&b.top));
}

/// Grosor de las líneas del pentagrama más cercano.
fn near_px(staves: &[Staff], y: f32) -> f32 {
    staves.iter().min_by(|a, b| (a.top - y).abs().total_cmp(&(b.top - y).abs())).map_or(1.0, |s| s.line_px)
}

/// En una foto las puntas del pentagrama se tuercen y se quedan fuera de las filas en que se ha visto: se siguen sus líneas
/// hasta donde acaban, mientras haya al menos tres y suban o bajen poco a poco.
fn reach_ends(bin: &[u8], w: usize, h: usize, s: &mut Staff) {
    let far = (4.0 * s.sp) as usize;
    for right in [false, true] {
        let from = if right { s.x1 } else { s.x0 };
        let mut at: Vec<isize> = (0..5).map(|k| (s.top + k as f32 * s.sp).round() as isize).collect();
        let (mut last, mut gap) = (from, 0);
        for k in 1..=far {
            let x = if right { from + k as f32 } else { from - k as f32 };
            if x < 0.0 || x >= w as f32 || gap > 3 {
                break;
            }
            let ink = |y: isize| y >= 0 && y < h as isize && bin[y as usize * w + x as usize] == 1;
            let seen: Vec<Option<isize>> = at.iter().map(|&y| [0, -1, 1].into_iter().map(|d| y + d).find(|&y| ink(y))).collect();
            // (un trazo vertical también las cruza todas: entre línea y línea tiene que haber blanco)
            let open = at.windows(2).filter(|p| !ink((p[0] + p[1]) / 2)).count();
            if seen.iter().flatten().count() >= 3 {
                let moves: isize = seen.iter().zip(&at).filter_map(|(s, a)| s.map(|s| s - a)).sum();
                let step = if moves >= 3 { 1 } else if moves <= -3 { -1 } else { 0 };
                at.iter_mut().for_each(|y| *y += step);
                gap = 0;
                if open >= 3 || last == if right { x - 1.0 } else { x + 1.0 } {
                    last = x;
                }
            } else {
                gap += 1;
            }
        }
        if right { s.x1 = last } else { s.x0 = last }
    }
}

/// La última línea de una melodía suele quedarse corta (uno o dos compases) y no llega al largo mínimo. Se acepta si es
/// igual que los demás pentagramas de la página: mismo espacio, mismo margen izquierdo y sus 5 líneas igual de largas.
/// En una foto (`wavy`) el margen se va torciendo, el espacio cambia un poco y cada línea puede ocupar varias filas.
fn add_short_staves(rows: &[(usize, usize, usize)], staves: &mut Vec<Staff>, wavy: bool) {
    if staves.is_empty() {
        return;
    }
    let mut sps: Vec<f32> = staves.iter().map(|s| s.sp).collect();
    sps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let sp = sps[sps.len() / 2];
    let margin = |x: f32| staves.iter().any(|s| (x - s.x0).abs() <= 0.5 * sp);
    // (si sólo hay otra línea, la primera, y va sangrada porque lleva el nombre del instrumento, la última empieza antes)
    let indented = |y: f32, x: f32| staves.iter().all(|s| y > s.bottom && x < s.x0 && (s.x0 - staves[0].x0).abs() <= 0.5 * sp);
    let free: Vec<(usize, usize, usize)> = rows
        .iter()
        .copied()
        .filter(|r| staves.iter().all(|s| (r.0 as f32) < s.top - sp || r.0 as f32 > s.bottom + sp))
        .filter(|r| wavy || margin(r.1 as f32) || indented(r.0 as f32, r.1 as f32))
        .collect();
    let mut found = staves_from_rows(&free);
    found.retain(|n| {
        if wavy {
            let ends = |k: i32| {
                let y = n.top + k as f32 * n.sp;
                let own = || free.iter().filter(move |r| (r.0 as f32 - y).abs() <= 2.5);
                own().map(|r| r.1).min().zip(own().map(|r| r.2).max())
            };
            return (n.sp - sp).abs() <= 0.1 * sp
                && staves.iter().any(|s| (n.x0 - s.x0).abs() <= 2.0 * sp)
                && (0..5).all(|k| ends(k).is_some_and(|(a, b)| (a as f32 - n.x0).abs() <= 1.5 * sp && (b as f32 - n.x1).abs() <= 1.5 * sp));
        }
        (n.sp - sp).abs() <= 0.04 * sp
            && [0, 1, 2, 3, 4].iter().all(|&k| {
                let y = n.top + k as f32 * n.sp;
                free.iter().any(|r| (r.0 as f32 - y).abs() <= 1.5 && (r.2 as f32 - n.x1).abs() <= 0.5 * sp && (margin(r.1 as f32) || (r.1 as f32 - n.x0).abs() <= 0.3 * sp && n.x1 - n.x0 >= 8.0 * sp))
            })
    });
    staves.append(&mut found);
    staves.sort_by(|a, b| a.top.partial_cmp(&b.top).unwrap());
}

/// Pentagramas a partir de las filas con una racha horizontal larga: (y, x inicial, x final).
fn staves_from_rows(rows: &[(usize, usize, usize)]) -> Vec<Staff> {
    // agrupar filas consecutivas -> líneas
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let mut j = i;
        while j + 1 < rows.len() && rows[j + 1].0 - rows[j].0 <= 2 {
            j += 1;
        }
        groups.push((i, j));
        i = j + 1;
    }
    let mut thick: Vec<usize> = groups.iter().map(|&(i, j)| j - i + 1).collect();
    thick.sort_unstable();
    let typical = thick.get(thick.len() / 2).copied().unwrap_or(1) as f32;
    let mut lines: Vec<(f32, usize, usize, usize)> = Vec::new(); // (y medio, x0, x1, grosor)
    for (i, j) in groups {
        let len = |r: &(usize, usize, usize)| r.2 - r.1 + 1;
        // una barra larga (ocho corcheas de lado a lado) pegada a la línea la engorda y la desplaza: en los grupos
        // demasiado gruesos sólo cuentan las filas que llegan casi tan lejos como la más larga, que son las de la línea
        let min_len = if (j - i + 1) as f32 > 1.6 * typical {
            0.9 * rows[i..=j].iter().map(len).max().unwrap() as f32
        } else if (j - i + 1) as f32 > typical {
            // (o una ligadura casi plana que la roza)
            0.5 * rows[i..=j].iter().map(len).max().unwrap() as f32
        } else {
            0.0
        };
        let own: Vec<&(usize, usize, usize)> = rows[i..=j].iter().filter(|r| len(r) as f32 >= min_len).collect();
        let ym = own.iter().map(|r| r.0 as f32).sum::<f32>() / own.len() as f32;
        let x0 = own.iter().map(|r| r.1).min().unwrap();
        let x1 = own.iter().map(|r| r.2).max().unwrap();
        lines.push((ym, x0, x1, own.len()));
    }
    // secuencias de 5 líneas equidistantes
    let mut staves = Vec::new();
    let mut i = 0;
    while i + 5 <= lines.len() {
        let found = five_lines(&lines, i);
        // las barras largas a un espacio unas de otras por encima parecen las primeras líneas (las de cuatro fusas de la
        // otra mano): gana el pentagrama que empieza debajo, si todas son más cortas que las suyas
        let beam_first = found.is_some_and(|f| {
            let len = |k: usize| (lines[k].2 - lines[k].1 + 1) as f32;
            (i + 1..f[4]).any(|n| {
                five_lines(&lines, n).is_some_and(|g| {
                    let least = g.iter().map(|&k| len(k)).fold(f32::MAX, f32::min);
                    (i..n).all(|k| len(k) < 0.9 * least)
                })
            })
        });
        if let Some(five) = found.filter(|_| !beam_first) {
            let next = five[4] + 1;
            let lines: Vec<(f32, usize, usize, usize)> = five.iter().map(|&k| lines[k]).collect();
            let m = (lines[4].0 - lines[0].0) / 4.0;
            let x0 = lines.iter().map(|l| l.1).min().unwrap() as f32;
            let x1 = lines.iter().map(|l| l.2).max().unwrap() as f32;
            staves.push(Staff {
                top: lines[0].0,
                bottom: lines[4].0,
                sp: m,
                x0,
                x1,
                barlines: vec![],
                line_px: lines.iter().map(|l| l.3 as f32).sum::<f32>() / 5.0,
                clef: None,
                key: None,
                joined: false,
                repeats: vec![],
                voltas: vec![],
                meters: vec![],
                keys: vec![], clefs: vec![], slope: 0.0, bend: vec![], wavy: false, worn: false,
            });
            i = next;
        } else {
            i += 1;
        }
    }
    staves
}

/// Las 5 líneas equidistantes de un pentagrama que empieza en la línea `i`. Entre ellas puede colarse una barra larga
/// horizontal, que también pasa por línea: se salta si es claramente más corta que las líneas del pentagrama.
fn five_lines(lines: &[(f32, usize, usize, usize)], i: usize) -> Option<[usize; 5]> {
    let len = |k: usize| (lines[k].2 - lines[k].1 + 1) as f32;
    for second in i + 1..(i + 4).min(lines.len()) {
        let mut five = [i, second, 0, 0, 0];
        let gap = lines[second].0 - lines[i].0;
        let found = (2..5).all(|n| {
            let y = lines[five[n - 1]].0 + gap;
            let near = (five[n - 1] + 1..lines.len())
                .min_by(|&a, &b| (lines[a].0 - y).abs().partial_cmp(&(lines[b].0 - y).abs()).unwrap());
            five[n] = near.unwrap_or(0);
            near.is_some()
        });
        if !found {
            continue;
        }
        let d: Vec<f32> = five.windows(2).map(|p| lines[p[1]].0 - lines[p[0]].0).collect();
        let m = d.iter().sum::<f32>() / 4.0;
        if !(5.0..=80.0).contains(&m) || d.iter().any(|&v| v < 0.85 * m || v > 1.15 * m) {
            continue;
        }
        let shortest = five.iter().map(|&k| len(k)).fold(f32::MAX, f32::min);
        if (i..five[4]).all(|k| five.contains(&k) || len(k) < 0.9 * shortest) {
            return Some(five);
        }
    }
    None
}

// ------------------------------------------------------------------ morfología

fn prefix_rows(img: &[u8], w: usize, h: usize) -> Vec<u32> {
    let mut p = vec![0u32; (w + 1) * h];
    for y in 0..h {
        let mut acc = 0u32;
        for x in 0..w {
            acc += img[y * w + x] as u32;
            p[y * (w + 1) + x + 1] = acc;
        }
    }
    p
}

#[inline]
fn row_sum(p: &[u32], w: usize, y: usize, xa: isize, xb: isize) -> u32 {
    let a = xa.max(0) as usize;
    let b = (xb.min(w as isize - 1)) as usize + 1;
    p[y * (w + 1) + b] - p[y * (w + 1) + a]
}

/// Apertura (erosión + dilatación) con elemento estructurante elíptico kw × kh.
fn open_ellipse(bin: &[u8], w: usize, h: usize, kw: f32, kh: f32) -> Vec<u8> {
    let ry = kh / 2.0;
    let rx = kw / 2.0;
    let mut offs: Vec<(isize, isize)> = Vec::new(); // (dy, semiancho)
    let iry = ry.floor() as isize;
    for dy in -iry..=iry {
        let t = (dy as f32 / ry).abs();
        if t > 1.0 {
            continue;
        }
        let hw = (rx * (1.0 - t * t).sqrt()).floor() as isize;
        offs.push((dy, hw));
    }
    // erosión
    let p = prefix_rows(bin, w, h);
    let mut er = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            if bin[y * w + x] == 0 {
                continue;
            }
            let mut ok = true;
            for &(dy, hw) in &offs {
                let yy = y as isize + dy;
                if yy < 0 || yy >= h as isize {
                    ok = false;
                    break;
                }
                let xa = x as isize - hw;
                let xb = x as isize + hw;
                if xa < 0 || xb >= w as isize || row_sum(&p, w, yy as usize, xa, xb) != (2 * hw + 1) as u32 {
                    ok = false;
                    break;
                }
            }
            if ok {
                er[y * w + x] = 1;
            }
        }
    }
    // dilatación
    let pe = prefix_rows(&er, w, h);
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut hit = false;
            for &(dy, hw) in &offs {
                let yy = y as isize + dy;
                if yy < 0 || yy >= h as isize {
                    continue;
                }
                if row_sum(&pe, w, yy as usize, x as isize - hw, x as isize + hw) > 0 {
                    hit = true;
                    break;
                }
            }
            if hit {
                out[y * w + x] = 1;
            }
        }
    }
    out
}

// ---------------------------------------------------------------- componentes

#[derive(Clone, Copy)]
struct Comp {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    area: usize,
    sx: f32,
    sy: f32,
    /// cabeza hueca: la plica puede estar algo más lejos del hueco
    wide_scan: bool,
}

fn components(img: &[u8], w: usize, h: usize) -> Vec<Comp> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..w * h {
        if img[start] == 0 || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut c = Comp { x0: usize::MAX, y0: usize::MAX, x1: 0, y1: 0, area: 0, sx: 0.0, sy: 0.0, wide_scan: false };
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            c.x0 = c.x0.min(x);
            c.x1 = c.x1.max(x);
            c.y0 = c.y0.min(y);
            c.y1 = c.y1.max(y);
            c.area += 1;
            c.sx += x as f32;
            c.sy += y as f32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    if img[ni] == 1 && !seen[ni] {
                        seen[ni] = true;
                        stack.push(ni);
                    }
                }
            }
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------- plicas

/// ¿Tiene la cabeza una plica (racha vertical larga pegada a su borde)?
/// Acordes con notas contiguas (una segunda): sus cabezas no caben en la misma columna y van una a cada lado de la plica,
/// así que la apertura las devuelve como un solo bulto el doble de ancho que una cabeza. Se parte por la plica, y cada lado
/// en sus columnas de cabezas. También se parten las notas seguidas que se tocan (`run_of`), que se devuelven además aparte.
fn split_seconds(comps: Vec<Comp>, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> (Vec<Comp>, Vec<(usize, usize, f32)>) {
    let mut out = Vec::with_capacity(comps.len());
    let mut runs = Vec::new();
    for c in comps {
        if let Some(parts) = seconds_of(&c, opened, bin, w, h, sp) {
            out.extend(parts);
        } else if let Some(parts) = run_of(&c, opened, bin, w, h, sp) {
            runs.extend(parts.iter().map(|p| (p.x0, p.x1, p.sy / p.area as f32)));
            out.extend(parts);
        } else if let Some(p) = head_in_beam(&c, opened, bin, w, h, sp) {
            out.push(p);
        } else {
            out.push(c);
        }
    }
    (out, runs)
}

fn seconds_of(c: &Comp, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> Option<Vec<Comp>> {
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    if (1.9..=2.9).contains(&cw) && (0.75..1.25).contains(&ch) {
        return unison_of(c, opened, bin, w, h, sp);
    }
    if (1.9..=2.6).contains(&cw) && (1.1..1.9).contains(&ch) || (1.3..=2.1).contains(&cw) && (1.7..=2.5).contains(&ch) {
        if let Some(parts) = two_stems(c, opened, bin, w, h, sp) {
            return Some(parts);
        }
    }
    if !(2.0..=3.0).contains(&cw) || ch < 1.1 {
        return None;
    }
    // la plica pasa por el centro
    let mid = (c.x0 + c.x1) / 2;
    let m = (0.25 * sp) as usize;
    let cy = (c.y0 + c.y1) as f32 / 2.0;
    let (stem, _, _) = stem_run(bin, w, h, mid, mid, cy, sp).filter(|t| t.0.abs_diff(mid) <= m)?;
    let side = |xa: usize, xb: usize| -> Vec<Comp> {
        let mut v: Vec<Comp> = Vec::new();
        for y in c.y0..=c.y1 {
            // (la punta de la cabeza del otro lado puede asomar junto a la plica)
            let xs: Vec<usize> = (xa..=xb).filter(|&x| opened[y * w + x] == 1).collect();
            if (xs.len() as f32) < 0.3 * sp {
                continue;
            }
            let (a, b) = (xs[0], xs[xs.len() - 1]);
            let (sx, sy) = (xs.iter().sum::<usize>() as f32, (y * xs.len()) as f32);
            match v.last_mut() {
                Some(p) if p.y1 + 1 == y => {
                    (p.x0, p.x1, p.y1) = (p.x0.min(a), p.x1.max(b), y);
                    p.area += xs.len();
                    p.sx += sx;
                    p.sy += sy;
                }
                _ => v.push(Comp { x0: a, y0: y, x1: b, y1: y, area: xs.len(), sx, sy, wide_scan: false }),
            }
        }
        v.retain(|p| (p.y1 - p.y0 + 1) as f32 >= 0.7 * sp && (p.x1 - p.x0 + 1) as f32 >= 0.9 * sp);
        v
    };
    let (left, right) = (side(c.x0, stem), side(stem, c.x1));
    // tiene que haber una cabeza a cada lado a medio espacio de distancia; un trozo de barra es una franja
    let heads = |v: &[Comp]| -> Vec<f32> {
        v.iter()
            .flat_map(|p| {
                let (n, ys) = head_rows(opened, w, p, sp);
                (0..n).map(move |k| ys(k))
            })
            .collect()
    };
    let (hl, hr) = (heads(&left), heads(&right));
    // (o, en un acorde, la misma nota dos veces: un sol y un sol sostenido)
    let least = if hl.len().max(hr.len()) >= 2 { 0.0 } else { 0.3 * sp };
    if !hl.iter().any(|a| hr.iter().any(|b| (least..0.75 * sp).contains(&(a - b).abs()))) {
        return None;
    }
    // las barras casi pegadas de una pareja corta también dan un bulto así, pero la barra sigue más allá
    if ch < 2.0 {
        let beams = raw_beam_sides(bin, w, h, (c.x0, c.x1, cy, false), sp, 0);
        if beams.0 || beams.1 {
            return None;
        }
    }
    Some(left.into_iter().chain(right).collect())
}

/// Dos voces cruzadas a distancia de segunda o de tercera: la cabeza de arriba, a la izquierda, lleva su plica hacia abajo por
/// fuera, y la de abajo, a la derecha, hacia arriba.
fn two_stems(c: &Comp, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> Option<Vec<Comp>> {
    // (en una segunda cada cabeza ocupa un lado; en una tercera, la mitad de arriba o la de abajo)
    let third = (c.y1 - c.y0 + 1) as f32 >= 1.7 * sp;
    let (mx, my) = ((c.x0 + c.x1) / 2, (c.y0 + c.y1) / 2);
    let part = |first: bool| {
        let mut p = Comp { x0: usize::MAX, y0: usize::MAX, x1: 0, y1: 0, area: 0, sx: 0.0, sy: 0.0, wide_scan: false };
        for y in c.y0..=c.y1 {
            for x in (c.x0..=c.x1).filter(|&x| opened[y * w + x] == 1 && first == if third { y <= my } else { x <= mx }) {
                (p.x0, p.x1, p.y0, p.y1, p.area) = (p.x0.min(x), p.x1.max(x), p.y0.min(y), p.y1.max(y), p.area + 1);
                (p.sx, p.sy) = (p.sx + x as f32, p.sy + y as f32);
            }
        }
        p
    };
    let (a, b) = (part(true), part(false));
    let center = |p: &Comp| (p.sx / p.area.max(1) as f32, p.sy / p.area.max(1) as f32);
    let ((xa, ya), (xb, yb)) = (center(&a), center(&b));
    let apart = if third { 0.75 * sp..=1.25 * sp } else { 0.25 * sp..=0.75 * sp };
    if !apart.contains(&(yb - ya)) || xb - xa < 0.25 * sp {
        return None;
    }
    let stem = |x0: usize, cy: f32| (x0..=x0 + 1).filter(|&x| x < w).filter_map(|x| stem_run(bin, w, h, x, x, cy, sp)).max_by_key(|s| s.2 - s.1);
    let (down, up) = (stem(c.x0, ya)?, stem(c.x1 - 1, yb)?);
    let at = |x: usize, edge: usize| x.abs_diff(edge) as f32 <= 0.3 * sp;
    let ok = at(down.0, c.x0) && at(up.0, c.x1) && down.1 as f32 > ya - 0.8 * sp && up.2 as f32 <= yb + 0.8 * sp;
    ok.then(|| vec![a, b])
}

/// Cabeza de una voz metida por arriba o por abajo en la barra de la otra: la apertura deja, a un lado o a los dos, un trozo de barra
/// (más grueso donde lo toca una línea adicional). Se la conoce por su plica, que sale de ella hacia el otro lado de la barra.
fn head_in_beam(c: &Comp, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> Option<Comp> {
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    if !(1.6..=3.2).contains(&cw) || !(0.95..1.7).contains(&ch) {
        return None;
    }
    let wide = (1.25 * sp).round() as usize;
    let rows = |x: usize| (c.y0..=c.y1).filter(|&y| opened[y * w + x] == 1).collect::<Vec<_>>();
    let run = |x: usize, y: usize| runs_in(bin, w, x, 0, h - 1).into_iter().find(|r| r.0 <= y && r.1 >= y);
    (c.x0..=c.x1).find_map(|x| {
        [1i8, -1].iter().find_map(|&dir| {
            // (la plica hacia abajo sale del borde izquierdo; hacia arriba, del derecho)
            let (xa, xb) = if dir == -1 { (x, x + wide) } else { (x.checked_sub(wide)?, x) };
            if xa + 3 < c.x0 || xb > c.x1 + 3 || xb >= w {
                return None;
            }
            let third = wide / 3;
            let mid: Vec<Vec<usize>> = (xa + third..=xb - third).map(|q| rows(q.clamp(c.x0, c.x1))).collect();
            let tall = mid.iter().map(|v| v.len()).sum::<usize>() as f32 / mid.len() as f32;
            let (top, low) = (*mid.iter().flatten().min()?, *mid.iter().flatten().max()?);
            let edge = if dir == -1 { low } else { top } as f32;
            let mut cy = edge + dir as f32 * 0.5 * sp;
            // la plica: larga hacia su lado, y por el otro acaba en la barra
            let r = run(x, (cy - dir as f32 * 0.9 * sp).max(0.0) as usize)?;
            let (long, back) = if dir == -1 { (r.1 as f32 - cy, cy - r.0 as f32) } else { (cy - r.0 as f32, r.1 as f32 - cy) };
            if tall < 0.85 * sp || long < 2.2 * sp || back > 1.2 * sp {
                return None;
            }
            // lo que sobra a los lados es barra: más baja que la cabeza y pegada a su lado de fuera
            let rest: Vec<Vec<usize>> = (c.x0..=c.x1).filter(|&q| q + 1 < xa || q > xb + 1).map(rows).collect();
            let beam = rest.iter().all(|v| (v.len() as f32) < 0.85 * tall && v.iter().all(|&y| (cy - y as f32) * dir as f32 <= 0.1 * sp));
            // (o en el mismo centro de la barra, inclinada: asoma por arriba y por abajo, y la barra sigue más fina a cada lado)
            let (left, right) = ((c.x0..xa.saturating_sub(1)).count(), (xb + 2..=c.x1).count());
            let across = ch <= 1.15 && left.min(right) >= 1 && left + right >= 4 && tall >= 0.95 * sp && tall <= 1.15 * sp && rest.iter().all(|v| (v.len() as f32) < 0.72 * tall);
            if across && !beam {
                cy = (top + low) as f32 / 2.0;
            }
            if rest.len() < 2 || !beam && !across {
                return None;
            }
            let area = ((xb - xa) as f32 * 0.8 * sp) as usize;
            let ry = (0.5 * sp) as usize;
            Some(Comp { x0: xa, x1: xb, y0: (cy as usize).saturating_sub(ry), y1: cy as usize + ry, area, sx: (xa + xb) as f32 / 2.0 * area as f32, sy: cy * area as f32, wide_scan: false })
        })
    })
}

/// La plica propia de una cabeza fundida con la barra de la otra voz: (columna, principio, fin, sentido). Sale de su borde izquierdo
/// hacia abajo o del derecho hacia arriba, medida desde el óvalo, que el bulto es más ancho.
fn own_stem(clean: &[u8], bin: &[u8], w: usize, h: usize, (x0, x1, y, _): (usize, usize, f32, bool), sp: f32) -> Option<(usize, usize, usize, i8)> {
    let near = (0.25 * sp) as usize;
    [0.0, 0.25, -0.25].iter().find_map(|d| {
        let c = Comp { x0, x1, y0: 0, y1: 0, area: 1, sx: (x0 + x1) as f32 / 2.0, sy: y + d * sp, wide_scan: false };
        let c = typed_head(clean, w, h, &c, 1.06 * sp, (0.95, 0.75))?;
        let cy = c.sy / c.area as f32;
        let run = |x: usize, y: f32| runs_in(bin, w, x.min(w - 1), 0, h - 1).into_iter().find(|r| r.0 as f32 <= y && r.1 as f32 >= y);
        let down = (c.x0.saturating_sub(near)..=c.x0 + near).find_map(|x| run(x, cy + 0.9 * sp).filter(|r| r.1 as f32 >= cy + 2.0 * sp && r.0 as f32 >= cy - 0.8 * sp).map(|r| (x, r.0, r.1, -1)));
        down.or_else(|| (c.x1.saturating_sub(near)..=c.x1 + near).find_map(|x| run(x, cy - 0.9 * sp).filter(|r| r.0 as f32 <= cy - 2.0 * sp && r.1 as f32 <= cy + 0.8 * sp).map(|r| (x, r.0, r.1, 1))))
    })
}

/// Dos cabezas a la misma altura, una al lado de la otra: las dos voces dan la misma nota con distinta figura. Se tocan en
/// un cuello estrecho en el centro, y cada una tiene su plica; un trozo de barra es una franja sin cuello.
fn unison_of(c: &Comp, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> Option<Vec<Comp>> {
    let tall = |x: usize| (c.y0..=c.y1).filter(|&y| opened[y * w + x] == 1).count();
    let (mid, m) = ((c.x0 + c.x1) / 2, (0.25 * sp) as usize);
    let neck = (mid - m..=mid + m).min_by_key(|&x| (tall(x), x.abs_diff(mid)))?;
    let part = |xa: usize, xb: usize| -> Option<Comp> {
        let mut p = Comp { x0: xa, y0: usize::MAX, x1: xb, y1: 0, area: 0, sx: 0.0, sy: 0.0, wide_scan: false };
        for y in c.y0..=c.y1 {
            for x in (xa..=xb).filter(|&x| opened[y * w + x] == 1) {
                (p.y0, p.y1, p.area) = (p.y0.min(y), p.y1.max(y), p.area + 1);
                (p.sx, p.sy) = (p.sx + x as f32, p.sy + y as f32);
            }
        }
        let high = (xa..=xb).map(tall).max()? as f32;
        let ok = p.area as f32 >= 0.55 * sp * sp && (p.x1 - p.x0 + 1) as f32 >= 0.9 * sp && high >= 0.7 * sp && tall(neck) as f32 <= 0.75 * high;
        let cy = p.sy / p.area.max(1) as f32;
        (ok && has_stem(bin, w, h, &p, cy, sp)).then_some(p)
    };
    let (a, b) = (part(c.x0, neck)?, part(neck + 1, c.x1)?);
    let (ya, yb) = (a.sy / a.area as f32, b.sy / b.area as f32);
    let beams = raw_beam_sides(bin, w, h, (c.x0, c.x1, (ya + yb) / 2.0, false), sp, 0);
    ((ya - yb).abs() <= 0.25 * sp && !beams.0 && !beams.1).then(|| vec![a, b])
}

/// Notas seguidas por grados conjuntos y muy juntas («(A/B/c)» en una línea apretada): cada cabeza toca a la siguiente y la
/// apertura las devuelve como un solo bulto en escalera. Se parte por los cuellos: cada trozo tiene que medir lo que una
/// cabeza, abombarse en el centro (una barra inclinada es igual de gruesa en todas partes) y tener su plica.
fn run_of(c: &Comp, opened: &[u8], bin: &[u8], w: usize, h: usize, sp: f32) -> Option<Vec<Comp>> {
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
    if cw < 1.9 * sp || cw > 12.0 * sp || ch < 0.78 * sp {
        return None;
    }
    // sólo la tinta del bulto: en su caja caben también barras sueltas por encima o por debajo de la escalera
    let bw = c.x1 - c.x0 + 1;
    let mut own = vec![false; bw * (c.y1 - c.y0 + 1)];
    let at = |x: usize, y: usize| (y - c.y0) * bw + x - c.x0;
    for y0 in (c.y0..=c.y1).filter(|&y| opened[y * w + c.x0] == 1) {
        let (mut stack, mut seen) = (vec![(c.x0, y0)], vec![false; own.len()]);
        seen[at(c.x0, y0)] = true;
        let mut area = 1;
        while let Some((x, y)) = stack.pop() {
            for v in y.max(c.y0 + 1) - 1..=(y + 1).min(c.y1) {
                for u in x.max(c.x0 + 1) - 1..=(x + 1).min(c.x1) {
                    if opened[v * w + u] == 1 && !seen[at(u, v)] {
                        seen[at(u, v)] = true;
                        stack.push((u, v));
                        area += 1;
                    }
                }
            }
        }
        if area == c.area {
            own = seen;
            break;
        }
    }
    let ink = |x: usize, y: usize| own[at(x, y)];
    let tall = |x: usize| (c.y0..=c.y1).filter(|&y| ink(x, y)).count();
    let split = |cuts: &[usize], neck: f32| -> Option<Vec<Comp>> {
        let n = cuts.len() - 1;
        let mut slim = false;
        let mut parts: Vec<Comp> = Vec::new();
        for (k, t) in cuts.windows(2).enumerate() {
            let (xa, xb) = (t[0], t[1] - 1);
            // la altura se mide en el centro del trozo: en sus bordes asoma la punta de las cabezas vecinas
            let (pw, third) = (xb + 1 - xa, (xb + 1 - xa) / 3);
            let mut p = Comp { x0: xa, y0: usize::MAX, x1: xb, y1: 0, area: 0, sx: 0.0, sy: 0.0, wide_scan: false };
            let (mut core, mut core_y) = (0usize, 0usize);
            for y in c.y0..=c.y1 {
                for x in (xa..=xb).filter(|&x| ink(x, y)) {
                    (p.area, p.sx) = (p.area + 1, p.sx + x as f32);
                    if (xa + third..=xb - third).contains(&x) {
                        (p.y0, p.y1) = (p.y0.min(y), y);
                        (core, core_y) = (core + 1, core_y + y);
                    }
                }
            }
            let cy = core_y as f32 / core.max(1) as f32;
            p.sy = cy * p.area as f32;
            let high = core as f32 / (xb + 1 - xa - 2 * third) as f32;
            let necks = [(k > 0).then_some(xa), (k + 1 < n).then_some(xb + 1)];
            let ok = (0.95 * sp..=1.65 * sp).contains(&(pw as f32))
                && (0.85 * sp..1.4 * sp).contains(&high)
                && p.area as f32 >= 0.55 * sp * sp
                && necks.iter().flatten().all(|&x| x <= c.x1 && tall(x) as f32 <= neck * high)
                && has_stem(bin, w, h, &p, cy, sp);
            if !ok {
                return None;
            }
            slim |= necks.iter().flatten().any(|&x| tall(x) as f32 <= 0.88 * high);
            // (no menos de un espacio de ancho, lo mínimo que se pide a una cabeza)
            p.x1 = p.x1.max(p.x0 + sp.ceil() as usize - 1).min(w - 1);
            parts.push(p);
        }
        // en una pareja de barras fundidas ninguna frontera es más fina que el resto
        if !slim {
            return None;
        }
        // de una a la siguiente, la misma nota, un grado o dos: a más distancia ya no se tocan
        let y = |p: &Comp| p.sy / p.area as f32;
        parts.windows(2).all(|t| (y(&t[0]) - y(&t[1])).abs() < 1.2 * sp).then_some(parts)
    };
    // por las plicas, si se ven todas: cuando las cabezas se montan una en otra, el cuello no está en la frontera
    let stem = |x: usize| {
        let (ya, yb) = (c.y0.saturating_sub((3.5 * sp) as usize), (c.y1 + (3.5 * sp) as usize).min(h - 1));
        let (mut run, mut best) = (0usize, 0usize);
        for y in ya..=yb {
            run = if bin[y * w + x] == 1 { run + 1 } else { 0 };
            best = best.max(run);
        }
        best as f32 >= 2.4 * sp
    };
    let near = (0.6 * sp) as usize;
    let mut cuts = vec![c.x0];
    for x in (c.x0 + near..=c.x1.saturating_sub(near)).filter(|&x| stem(x)) {
        if x - cuts[cuts.len() - 1] > near {
            cuts.push(x);
        }
    }
    cuts.push(c.x1 + 1);
    if let Some(v) = (cuts.len() > 2).then(|| split(&cuts, 1.1)).flatten() {
        return Some(v);
    }
    // y si no, por los cuellos; primero, con el número de cabezas que las deja del ancho corriente
    let (least, most) = ((cw / (1.65 * sp)).ceil().max(2.0) as usize, (cw / (0.95 * sp)) as usize);
    let mut ns: Vec<usize> = (least..=most).collect();
    ns.sort_by_key(|&n| ((cw / n as f32 - 1.25 * sp).abs() * 100.0) as i32);
    let m = (0.3 * sp) as usize;
    ns.into_iter().find_map(|n| {
        let mut cuts = vec![c.x0];
        for k in 1..n {
            let x = c.x0 + (cw * k as f32 / n as f32) as usize;
            cuts.push((x - m..=x + m).min_by_key(|&q| (tall(q), q.abs_diff(x)))?);
        }
        cuts.push(c.x1 + 1);
        split(&cuts, 0.85)
    })
}

/// Cabezas apiladas que caben en un bulto y la altura de cada una.
fn head_rows(opened: &[u8], w: usize, c: &Comp, sp: f32) -> (usize, impl Fn(usize) -> f32) {
    let ch = (c.y1 - c.y0 + 1) as f32;
    let fit = (ch - 0.9 * sp) / sp;
    let mut n = if ch >= 1.7 * sp { (fit.round() as i32 + 1).max(2) as usize } else { 1 };
    // (en una edición antigua las cabezas son más altas y las líneas adicionales están más separadas: si el alto no aclara cuántas hay,
    // lo dicen las cinturas que quedan entre ellas)
    if n >= 2 && (fit - fit.round()).abs() > 0.3 {
        let width = |y: f32| (c.x0..=c.x1).filter(|&x| opened[(y.round() as usize).clamp(c.y0, c.y1) * w + x] == 1).count() as f32;
        let waists = |n: usize| {
            let (first, step) = (c.y0 as f32 + 0.5 * sp, (ch - 1.0 * sp) / (n - 1) as f32);
            let heads = (0..n).map(|k| width(first + step * k as f32)).sum::<f32>() / n as f32;
            heads - (1..n).map(|k| width(first + step * (k as f32 - 0.5))).sum::<f32>() / (n - 1) as f32
        };
        let other = if fit > fit.round() { n + 1 } else { n - 1 };
        if other >= 2 && waists(other) > waists(n) + 0.1 * sp {
            n = other;
        }
    }
    // (lo que sobra es de las dos cabezas de los extremos)
    let half = 0.45 * sp + if n >= 2 { (ch - (n as f32 - 0.1) * sp).clamp(0.0, 0.5 * sp) / 4.0 } else { 0.0 };
    let (first, last, cy) = (c.y0 as f32 + half, c.y1 as f32 - half, c.sy / c.area as f32);
    (n, move |k| if n == 1 { cy } else { first + (last - first) * k as f32 / (n - 1) as f32 })
}

fn has_stem(bin: &[u8], w: usize, h: usize, c: &Comp, cy: f32, sp: f32) -> bool {
    let need = (2.4 * sp) as usize;
    let reach = (4.5 * sp) as isize;
    let cols: Vec<usize> = (0..3)
        .map(|k| c.x0 + k)
        .chain((0..4).map(|k| c.x1.saturating_sub(k)))
        .chain(std::iter::once(c.x1 + 1))
        .chain(if c.wide_scan {
            (0..=((0.5 * sp) as usize)).flat_map(|k| [c.x0.saturating_sub(k), c.x1 + k]).collect::<Vec<_>>()
        } else {
            vec![]
        })
        .collect();
    for x in cols {
        if x >= w {
            continue;
        }
        let ya = (cy as isize - reach).max(0) as usize;
        let yb = ((cy as isize + reach) as usize).min(h - 1);
        // rachas verticales; se toleran huecos de 1–2 px (plicas finas con anti-alias)
        let (mut s, mut e, mut gap) = (0usize, 0usize, 0usize);
        let mut active = false;
        for y in ya..=yb + 1 {
            let dark = y <= yb && bin[y * w + x] == 1;
            if dark {
                if !active {
                    s = y;
                    active = true;
                }
                e = y;
                gap = 0;
            } else if active {
                gap += 1;
                if gap > 2 || y > yb {
                    let run = e + 1 - s;
                    if run >= need && (s as f32) <= cy + 0.75 * sp && (e as f32) >= cy - 0.75 * sp {
                        return true;
                    }
                    active = false;
                    gap = 0;
                }
            }
        }
    }
    !c.wide_scan && loose_stem(bin, w, h, c.x0, c.x1, cy, sp).is_some()
}

/// Plica muy corta que acaba en una barra: sale del borde de la cabeza (por la derecha hacia arriba, por la izquierda hacia
/// abajo), mide de 1,6 a 2,4 espacios y en la punta la cruza una barra, con blanco entre la barra y la cabeza.
fn short_beamed(bin: &[u8], w: usize, h: usize, c: &Comp, cy: f32, sp: f32) -> bool {
    let slack = (0.15 * sp) as usize;
    let side = (0.8 * sp) as usize;
    let thick = (0.35 * sp) as usize;
    let cy = cy as usize;
    let stem = |x: usize, up: bool| -> bool {
        let far = (3.0 * sp) as usize;
        let at = |k: usize| if up { cy.checked_sub(k) } else { Some(cy + k).filter(|&y| y < h) };
        let ink = |x: usize, k: usize| at(k).is_some_and(|y| bin[y * w + x] == 1);
        let len = (0..far).take_while(|&k| ink(x, k)).count();
        if !(1.6 * sp..2.6 * sp).contains(&(len as f32)) || x < side || x + side >= w {
            return false;
        }
        [x - side, x + side].iter().any(|&q| (len - thick..len).all(|k| ink(q, k))) && {
            // (fuera de la barra y de la cabeza, la plica va sola)
            let own = |k: usize| !ink(x - (0.3 * sp) as usize, k) && !ink(x + (0.3 * sp) as usize, k);
            ((0.7 * sp) as usize..len - thick).filter(|&k| own(k)).count() as f32 >= 0.2 * sp
        }
    };
    (c.x1.saturating_sub(slack)..=(c.x1 + slack).min(w - 1)).any(|x| stem(x, true)) || (c.x0.saturating_sub(slack)..=c.x0 + slack).any(|x| stem(x, false))
}

/// Plica hecha de trozos sueltos, algo corridos unos de otros (libros antiguos): por la derecha sube y por la izquierda baja.
fn broken_stem(bin: &[u8], w: usize, h: usize, c: &Comp, cy: f32, sp: f32, least: f32) -> bool {
    let ink = |x: usize, y: isize| y >= 0 && (y as usize) < h && (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|x| bin[y as usize * w + x] == 1);
    let stem = |x: usize, dir: isize| -> bool {
        let from = cy as isize + dir * (0.4 * sp) as isize;
        let (mut last, mut seen) = (0, 0);
        for k in 0..=(4.0 * sp) as isize {
            if ink(x, from + dir * k) {
                (last, seen) = (k, seen + 1);
            } else if (k - last) as f32 > 0.45 * sp {
                break;
            }
        }
        last as f32 >= least * sp && seen as f32 >= if least < 1.9 { 0.55 } else { 0.8 } * last as f32
    };
    let slack = (0.15 * sp) as usize;
    (c.x1.saturating_sub(slack)..=(c.x1 + slack).min(w - 1)).any(|x| stem(x, -1)) || (c.x0.saturating_sub(slack)..=c.x0 + slack).any(|x| stem(x, 1))
}

/// Plica partida en trozos de una cabeza de bordes `x0` y `x1`: su columna y sus filas, desde el centro de la cabeza a la punta.
fn split_stem(bin: &[u8], w: usize, h: usize, x0: usize, x1: usize, cy: f32, sp: f32) -> Option<(usize, usize, usize)> {
    let ink = |x: usize, y: isize| y >= 0 && (y as usize) < h && (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|x| bin[y as usize * w + x] == 1);
    let slack = (0.15 * sp) as usize;
    let mut best: Option<(isize, isize, usize, isize)> = None;
    for (edge, dir) in [(x1, -1isize), (x0, 1)] {
        for x in edge.saturating_sub(slack)..=(edge + slack).min(w - 1) {
            let from = cy as isize + dir * (0.4 * sp) as isize;
            let (mut last, mut seen, mut own) = (0, 0, 0);
            for k in 0..=(6.0 * sp) as isize {
                if ink(x, from + dir * k) {
                    (last, seen) = (k, seen + 1);
                    own += bin[(from + dir * k) as usize * w + x] as isize;
                } else if (k - last) as f32 > 0.45 * sp {
                    break;
                }
            }
            if last as f32 >= 1.1 * sp && seen as f32 >= 0.55 * last as f32 && best.map_or(true, |b| (seen, own) > (b.0, b.1)) {
                best = Some((seen, own, x, from + dir * last));
            }
        }
    }
    let (_, _, x, tip) = best?;
    Some((x, tip.min(cy as isize) as usize, tip.max(cy as isize) as usize))
}

/// Plica que no llega a tocar su cabeza (algunas fuentes de Finale dejan un pelo de blanco): por la derecha acaba a la altura
/// de la cabeza y sube, y por la izquierda empieza ahí y baja. Una barra de compás pasa de largo. Devuelve su columna.
fn loose_stem(bin: &[u8], w: usize, h: usize, x0: usize, x1: usize, cy: f32, sp: f32) -> Option<usize> {
    let far = (0.3 * sp).round() as usize;
    let need = 2.4 * sp;
    let ink = |x: usize, y: isize| y >= 0 && (y as usize) < h && bin[y as usize * w + x] == 1;
    // largo de la plica de la columna `x` en el sentido `dir`, con la punta cerca de la cabeza
    let stem = |x: usize, dir: isize| -> bool {
        // desde medio espacio más allá del centro, donde ya no puede haber plica, hacia la punta
        let start = cy as isize - dir * (0.55 * sp) as isize;
        let Some(a) = (0..=(1.1 * sp) as isize).map(|k| start + dir * k).find(|&y| ink(x, y) && ink(x, y + dir) && ink(x, y + 2 * dir) && ink(x, y + 3 * dir)) else { return false };
        // la punta tiene que estar suelta: si la tinta sigue hacia atrás es una barra u otra cosa
        if a == start && (1..=3).all(|k| ink(x, a - dir * k)) {
            return false;
        }
        let mut b = a;
        while let Some(y) = (1..=3).map(|d| b + dir * d).find(|&y| ink(x, y)) {
            b = y;
        }
        (b - a).unsigned_abs() as f32 >= need
    };
    (2..=far).map(|k| x1 + k).find(|&x| x < w && stem(x, -1)).or_else(|| (1..=far).filter(|&k| k <= x0).map(|k| x0 - k).find(|&x| stem(x, 1)))
}

// ------------------------------------------------------------- barras de compás

fn find_barlines(bin: &[u8], line: &[u8], w: usize, h: usize, s: &Staff, heads: &[(usize, usize, usize, usize)]) -> Vec<f32> {
    let ya = s.top.round() as usize + 1;
    let yb = (s.bottom.round() as usize).saturating_sub(1).min(h - 1);
    // la plica de una nota de la otra mano puede cruzar el pentagrama entero: acaba en una cabeza, fuera de él
    let long_stem = |x: usize| {
        let ink = |y: usize| bin[y * w + x] == 1 || line[y * w + x] == 1;
        let far = (9.0 * s.sp) as usize;
        let top = (ya.saturating_sub(far)..ya).rev().take_while(|&y| ink(y)).last().unwrap_or(ya);
        let end = (yb + 1..(yb + far).min(h)).take_while(|&y| ink(y)).last().unwrap_or(yb);
        heads.iter().any(|&(hx0, hy0, hx1, hy1)| {
            let cy = (hy0 + hy1) as f32 / 2.0;
            x + 3 >= hx0 && x <= hx1 + 3 && (cy < ya as f32 && (cy - top as f32).abs() < 1.2 * s.sp || cy > yb as f32 && (cy - end as f32).abs() < 1.2 * s.sp)
        })
    };
    // la plica de una blanca que se sale del pentagrama (los bajos de la guitarra, con otra plica hacia abajo) acaba en su cabeza,
    // que por el lado de fuera cierra todo su ancho: por debajo queda a la izquierda, y por encima a la derecha
    let half_stem = |x: usize| {
        let ink = |x: usize, y: usize| bin[y * w + x] == 1;
        let far = (6.0 * s.sp) as usize;
        let end = (yb + 1..(yb + far).min(h)).take_while(|&y| ink(x, y)).last().unwrap_or(yb);
        let top = (ya.saturating_sub(far)..ya).rev().take_while(|&y| ink(x, y)).last().unwrap_or(ya);
        let head = |y: usize, side: isize| {
            let (reach, near) = ((1.1 * s.sp) as isize, (0.2 * s.sp) as isize);
            let rows = y.saturating_sub((0.6 * s.sp) as usize)..=(y + (0.6 * s.sp) as usize).min(h - 1);
            // columnas con tinta más allá de la que deja una línea
            let filled = |d: isize| {
                let q = x as isize + d;
                q >= 0 && (q as usize) < w && rows.clone().filter(|&y| ink(q as usize, y)).count() as f32 >= 0.3 * s.sp
            };
            let count = |side: isize| (near..=reach).filter(|&d| filled(side * d)).count() as f32 / (reach - near + 1) as f32;
            count(side) >= 0.85 && count(-side) <= 0.3
        };
        end as f32 > s.bottom + 0.35 * s.sp && head(end, -1) || (top as f32) < s.top - 0.35 * s.sp && head(top, 1)
    };
    let mut cols: Vec<usize> = Vec::new();
    for x in (s.x0 as usize)..=(s.x1 as usize).min(w - 1) {
        // barra fina que cae entre dos columnas de píxeles (gris en ambas): se mira la columna y su vecina
        let full = (ya..=yb).all(|y| bin[y * w + x] == 1 || (x + 1 < w && bin[y * w + x + 1] == 1 && line[y * w + x] == 1))
            // (en una foto tiembla: en alguna fila puede pasar a la columna de al lado)
            || s.wavy && x > 0 && x + 1 < w && {
                let solid = (ya..=yb).filter(|&y| bin[y * w + x] == 1).count();
                solid as f32 >= 0.7 * (yb + 1 - ya) as f32 && (ya..=yb).filter(|&y| (x - 1..=x + 1).all(|x| line[y * w + x] == 0)).count() <= 1
            };
        if !full {
            continue;
        }
        // una plica larga sobre la línea inferior puede casi cubrir el pentagrama: se descarta
        // si el pixel está pegado a una cabeza de nota aceptada
        let m = 3usize;
        let near_head = heads.iter().any(|&(hx0, hy0, hx1, hy1)| {
            x + m >= hx0 && x <= hx1 + m && hy1 + (2.0 * s.sp) as usize >= ya && hy0 <= yb + (2.0 * s.sp) as usize
        }) || long_stem(x) || half_stem(x);
        if !near_head {
            cols.push(x);
        }
    }
    // agrupar columnas adyacentes
    let mut out = Vec::new();
    let mut i = 0;
    while i < cols.len() {
        let mut j = i;
        while j + 1 < cols.len() && cols[j + 1] - cols[j] <= 2 {
            j += 1;
        }
        out.push((cols[i] + cols[j]) as f32 / 2.0);
        i = j + 1;
    }
    out
}

// ----------------------------------------------------------------- alteraciones

/// ¿Hay una cabeza pequeña y maciza justo a la izquierda de `x1`, a la altura de la nota o un poco más abajo o más arriba?
fn small_head_before(bin: &[u8], w: usize, h: usize, x1: usize, cy: f32, sp: f32) -> bool {
    let (wide, side) = ((0.42 * sp).round() as usize, (0.55 * sp).round() as usize);
    let (xa, xb) = ((x1 as f32 - 1.3 * sp).max(0.0) as usize, x1.saturating_sub(wide + (0.15 * sp) as usize));
    let (ya, yb) = ((cy - 1.3 * sp).max(0.0) as usize, ((cy + 1.3 * sp) as usize).min(h - 1).saturating_sub(side));
    // (sus filas acaban en su plica; la de un ♯, en la punta de una de las barras)
    let to_stem = |x: usize, y: usize| {
        let e = (x..w).take_while(|&q| bin[y * w + q] == 1).last().unwrap_or(x);
        let tall = |q: usize| {
            let up = (0..=y).take_while(|&k| bin[(y - k) * w + q] == 1).count();
            let down = (y..h).take_while(|&k| bin[k * w + q] == 1).count();
            // (y no sigue por debajo de la cabeza, como el palo derecho de un ♯)
            up as f32 >= 1.6 * sp && down as f32 <= 0.95 * sp
        };
        (e - x) as f32 <= 1.6 * sp && (tall(e) || tall(e - 1))
    };
    let solid = |x: usize, y: usize, n: usize| y + n < h && (y..y + n).all(|q| bin[q * w + x..q * w + x + wide].iter().all(|&v| v == 1));
    // (un ♯ de trazo grueso tiene otra barra igual un espacio más arriba o más abajo)
    let twin = |x: usize, y: usize| {
        let (near, far, thick) = ((0.8 * sp) as usize, (1.5 * sp) as usize, (0.3 * sp).ceil() as usize);
        (x.saturating_sub(wide)..=(x + wide).min(xb)).any(|q| (near..=far).any(|k| solid(q, y + k, thick) || y >= k && solid(q, y - k, thick)))
    };
    (xa..=xb).any(|x| (ya..=yb).any(|y| solid(x, y, side) && (y..y + side).filter(|&q| to_stem(x, q)).count() * 3 >= side && !twin(x, y)))
}

/// Busca el signo de alteración a la izquierda de una cabeza. Los signos ♮ y ♯ tienen
/// dos plicas verticales; el ♭ una sola. Entre ♮ y ♯ se distingue porque en el becuadro
/// la plica derecha está desplazada hacia abajo respecto a la izquierda.
fn detect_accidental(
    bin: &[u8],
    clean: &[u8],
    w: usize,
    h: usize,
    head_x0: usize,
    cy: f32,
    st: &Staff,
    heads: &[(usize, usize, usize, usize)],
) -> Option<(String, f32)> {
    let sp = st.sp;
    let xb = head_x0 as isize - (0.15 * sp) as isize;
    let xa = head_x0 as isize - (1.55 * sp) as isize;
    if xa < 0 || xb <= xa {
        return None;
    }
    let ya = (cy - 2.5 * sp).max(0.0) as usize;
    let yb = ((cy + 2.1 * sp) as usize).min(h - 1);
    let need = (1.5 * sp) as usize;

    // barra gruesa (la de una repetición): varias columnas seguidas llenas de arriba abajo del pentagrama
    let full = |x: usize| x < w && (st.top as usize..=st.bottom as usize).all(|y| bin[y * w + x] == 1);
    let thick = |x: usize| full(x) && 1 + (1..w - x).take_while(|&k| full(x + k)).count() + (1..=x).take_while(|&k| full(x - k)).count() >= (0.3 * sp).ceil() as usize;

    // columnas con racha vertical larga (y su extensión)
    let mut stems: Vec<(usize, usize, usize)> = Vec::new(); // (x, y_ini, y_fin)
    for x in xa..=xb {
        let x = x as usize;
        if x >= w {
            continue;
        }
        // ignorar columnas de otras cabezas (y sus plicas) y de barras de compás
        if heads.iter().any(|&(a, b, c, d)| {
            x >= a && x <= c && (cy as usize) + (3.0 * sp) as usize >= b && (cy as usize) <= d + (3.0 * sp) as usize
        }) {
            // la propia cabeza queda fuera de la ventana; las ajenas se excluyen aquí
            if !(x >= head_x0) {
                continue;
            }
        }
        if st.barlines.iter().any(|&bx| (bx - x as f32).abs() <= 4.0) || thick(x) {
            continue;
        }
        let (mut best_len, mut best_s, mut best_e) = (0usize, 0usize, 0usize);
        let (mut run, mut rs) = (0usize, 0usize);
        for y in ya..=yb + 1 {
            let dark = y <= yb && bin[y * w + x] == 1;
            if dark {
                if run == 0 {
                    rs = y;
                }
                run += 1;
            } else {
                if run > best_len {
                    best_len = run;
                    best_s = rs;
                    best_e = y - 1;
                }
                run = 0;
            }
        }
        if best_len >= need {
            stems.push((x, best_s, best_e));
        }
    }
    // agrupar columnas adyacentes en plicas
    let mut groups: Vec<(usize, usize)> = Vec::new(); // (y_ini medio, y_fin medio) por plica
    let mut i = 0;
    while i < stems.len() {
        let mut j = i;
        while j + 1 < stems.len() && stems[j + 1].0 - stems[j].0 <= 1 {
            j += 1;
        }
        let ys: usize = stems[i..=j].iter().map(|t| t.1).sum::<usize>() / (j - i + 1);
        let ye: usize = stems[i..=j].iter().map(|t| t.2).sum::<usize>() / (j - i + 1);
        groups.push((ys, ye));
        i = j + 1;
    }
    // una nota de adorno también es un trazo largo, pero con su cabeza a la izquierda, al pie
    let foreign = |x: usize, foot: usize| {
        let (xa, xb) = (x.saturating_sub((0.65 * sp) as usize), x.saturating_sub((0.25 * sp) as usize));
        let limit = yb;
        let (ya, yb) = (foot.saturating_sub((0.3 * sp) as usize), (foot + (0.3 * sp) as usize).min(h - 1));
        let ink: usize = (ya..=yb).map(|y| clean[y * w + xa..=y * w + xb].iter().filter(|&&p| p == 1).count()).sum();
        // (o más abajo de lo que se mira: ningún signo de esta nota llega hasta ahí)
        foot + 1 >= limit || ink * 2 > (yb - ya + 1) * (xb - xa + 1)
    };
    // (la plica muy fina, cortada por una línea en una de sus dos columnas: vale la que llega más abajo)
    let foot = (0..stems.len()).take_while(|&k| k == 0 || stems[k].0 - stems[k - 1].0 <= 1).map(|k| stems[k].2).max();
    if let (Some(&(x, _, _)), Some(foot)) = (stems.first(), foot) {
        if foreign(x, foot) {
            // (pero puede ser la plica de la nota de antes, con el signo de ésta justo detrás)
            let starts: Vec<usize> = (0..stems.len()).filter(|&k| k == 0 || stems[k].0 - stems[k - 1].0 > 1).map(|k| stems[k].0).collect();
            if groups.len() == 3 && !(1..3).any(|k| foreign(starts[k], groups[k].1)) {
                groups.remove(0);
            } else {
                return flat_before(clean, w, h, head_x0, cy, x + 1, st).map(|c| ("b".into(), c));
            }
        }
    }
    match groups.len() {
        // un bemol algo más separado de su nota: el palo queda fuera de donde se mira
        0 => flat_before(clean, w, h, head_x0, cy, 0, st).map(|c| ("b".into(), c)),
        1 => {
            // bemol: una plica larga que acaba cerca de la cabeza
            let (_, e) = groups[0];
            let (sy, _) = groups[0];
            // a la derecha del pie está la panza; el corchete largo de la nota de antes acaba ahí sin nada a su derecha
            let x = stems[stems.len() - 1].0;
            let belly = (e.saturating_sub((0.9 * sp) as usize)..=e)
                .filter(|&y| (x + (0.2 * sp).ceil() as usize..(x + (0.6 * sp) as usize).min(head_x0.saturating_sub(1))).any(|q| clean[y * w + q] == 1))
                .count();
            // (el signo de arpegio ondula a los dos lados de su eje; el palo de un ♭ está solo)
            let side = |right: bool| {
                let d = (0.2 * sp).round() as usize;
                let q = if right { x + d } else { stems[0].0.saturating_sub(d) };
                (sy..=e).filter(|&y| clean[y * w + q] == 1).count() * 4 >= e + 1 - sy
            };
            let wavy = side(false) && side(true);
            if !wavy && (e as f32) >= cy - 0.2 * sp && (e as f32) <= cy + 1.3 * sp && belly as f32 >= 0.3 * sp {
                Some(("b".into(), (sy + e) as f32 / 2.0))
            } else {
                None
            }
        }
        2 => {
            let (t1, b1) = groups[0];
            let (t2, b2) = groups[1];
            let d = (0.5 * sp) as isize;
            let center = (t1 + b1 + t2 + b2) as f32 / 4.0;
            if t2 as isize - t1 as isize >= d && b2 as isize - b1 as isize >= d {
                Some(("n".into(), center))
            } else if t2 as f32 - t1 as f32 >= 0.8 * sp && b1 as f32 - b2 as f32 >= 0.3 * sp {
                // un ♭ manuscrito: el segundo trazo es la panza, más corta que el palo por arriba y por abajo
                Some(("b".into(), (t2 + b2) as f32 / 2.0))
            } else if (center - cy).abs() > 0.9 * sp {
                // los corchetes de una nota de adorno: un sostenido va centrado en su nota
                None
            } else if empty_poles(stems[..].iter().map(|t| t.0), clean, w, t1.max(t2), b1.min(b2), sp) {
                // (los dos palos de una cuadrada: entre ellos no hay travesaños)
                None
            } else {
                Some(("#".into(), center))
            }
        }
        _ => None,
    }
}

/// Bemol reconocido por su forma a la izquierda de una cabeza (hasta 1.9 sp): un palo que sube desde el pie de la
/// panza, la panza con su hueco a la derecha y nada a la derecha de la mitad de arriba. Devuelve la y central.
fn flat_before(clean: &[u8], w: usize, h: usize, head_x0: usize, cy: f32, from: usize, st: &Staff) -> Option<f32> {
    let sp = st.sp;
    let xa = from.max(head_x0.saturating_sub((1.9 * sp) as usize));
    let xb = head_x0.saturating_sub((0.7 * sp) as usize);
    let yc = (cy.round() as usize).min(h - 1);
    let ink = |x: usize, y: usize| x < w && y < h && clean[y * w + x] == 1;
    (xa..=xb).find_map(|x| {
        // (el palo puede tener un corte de 1–2 px donde se ha borrado una línea del pentagrama)
        let (mut a, mut b) = (yc, yc);
        while a > 3 && (1..=3).any(|k| ink(x, a - k)) {
            a -= 1;
        }
        while b + 3 < h && (1..=3).any(|k| ink(x, b + k)) {
            b += 1;
        }
        let (up, down) = (cy - a as f32, b as f32 - cy);
        if st.barlines.iter().any(|&bx| (bx - x as f32).abs() <= 4.0) {
            return None;
        }
        if up < 1.4 * sp || up > 2.6 * sp || down < 0.2 * sp || down > sp {
            return None;
        }
        // panza: a la altura de la nota, tinta - hueco - tinta hacia la derecha y antes de la cabeza
        let end = (x + (1.05 * sp) as usize).min(head_x0.saturating_sub(1));
        let bowl = (0..=(0.4 * sp) as usize).filter(|&k| {
            let y = yc.saturating_sub(k);
            let mut q = x;
            while q < end && ink(q, y) {
                q += 1;
            }
            let hole = q;
            while q < end && !ink(q, y) {
                q += 1;
            }
            // (la pared de la panza es fina: si sigue, es la cabeza de una nota)
            let wall = (q..w).take_while(|&c| ink(c, y)).count() as f32;
            // (ni la plica de la otra voz, que sigue recta hacia abajo o hacia arriba)
            let reach = (1.5 * sp) as usize;
            let post = (q..(q + (wall as usize).max(1)).min(w)).any(|c| runs_in(clean, w, c, y.saturating_sub(reach), (y + reach).min(h - 1)).iter().any(|&(a, b)| (b - a + 1) as f32 >= 1.4 * sp));
            // (ni un puntillo de la nota de antes, que es más bajo que la panza)
            let half = (0.5 * sp) as usize;
            let dot = !(q..(q + (wall as usize).max(1)).min(w)).any(|c| (yc.saturating_sub(half)..=yc + half).filter(|&y| ink(c, y)).count() as f32 >= 0.52 * sp);
            !dot && !post && hole - x <= (0.4 * sp) as usize && q < end && (q - hole) as f32 >= 0.15 * sp && (q - x) as f32 <= 0.85 * sp && wall <= 0.5 * sp
        });
        // (en varias filas: un resto de línea del pentagrama ocupa una o dos)
        let bowl = bowl.count() as f32 >= 0.2 * sp;
        // arriba solo está el palo
        let (ya, yb) = (a, (cy - 0.9 * sp) as usize);
        let above = |f: f32, g: f32| (x + (f * sp) as usize..=(x + (g * sp) as usize).min(head_x0.saturating_sub(1))).map(|c| (ya..yb).filter(|&y| ink(c, y)).count()).collect::<Vec<usize>>();
        let rows = yb.saturating_sub(ya).max(1);
        let near = above(0.35, 0.7);
        // (un poco más a la derecha, sólo cuenta un trazo largo: una barra de compás haría de pared de la panza)
        let clear = near.iter().sum::<usize>() * 10 <= rows * near.len() && above(0.7, 0.95).iter().all(|&n| n * 2 <= rows);
        // y es recto (el signo de arpegio ondula)
        let straight = (a..yc).filter(|&y| ink(x, y)).count() * 10 >= (yc - a) * 8;
        (straight && bowl && clear).then_some((a + b) as f32 / 2.0)
    })
}

// ------------------------------------------------------------------ cabezas huecas

struct Hollow {
    /// el hueco tiene forma de cuña o paralelogramo (ver wedge_shape): puede ser el hueco entre barras inclinadas
    wedge: bool,
    /// redonda entera entre dos líneas (ver whole_ring)
    ring: bool,
    /// blanca de letra manuscrita, reconocida entera por sus paredes (ver pen_half)
    pen: bool,
    cx: f32,
    cy: f32,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

/// ¿Es la blanca del medio de un acorde de terceras? Tiene otro hueco justo encima y otro justo debajo, y es un óvalo inclinado (el
/// blanco entre dos líneas junto a una plica es un rectángulo).
fn stacked(bin: &[u8], w: usize, h: usize, o: &Hollow, holes: &[(f32, f32)], sp: f32) -> bool {
    let ink = |dx: f32, dy: f32| {
        let (x, y) = ((o.cx + dx * sp).round().max(0.0) as usize, (o.cy + dy * sp).round().max(0.0) as usize);
        x < w && y < h && bin[y * w + x] == 1
    };
    let at = |d: f32| holes.iter().any(|p| (p.0 - o.cx).abs() <= 0.2 * sp && (0.85 * sp..=1.15 * sp).contains(&(d * (p.1 - o.cy))));
    // (los vecinos también son huecos, y entre uno y otro están sus bordes)
    let edges = [-1.0, 1.0].iter().all(|d| !ink(0.0, *d) && (4..=6).any(|k| ink(0.0, d * k as f32 * 0.1)));
    at(1.0) && at(-1.0) && edges && !ink(0.0, 0.0) && ink(-0.36, -0.32) && ink(0.36, 0.32) && !(ink(0.2, -0.2) && ink(-0.2, 0.2))
}

/// Dos voces en un pentagrama: en un compás con una nota de plica arriba y otra de plica abajo a la vez
/// (misma x, o desplazadas por una segunda), las de plica abajo pasan a la voz 1. Las redondas y los silencios
/// de ese compás van a la voz de arriba o de abajo según su altura.
fn assign_lanes(staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    for (si, s) in staves.iter().enumerate() {
        let sp = s.sp;
        let mut bars: Vec<f32> = s.barlines.clone();
        bars.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let bar_of = |x: f32| bars.iter().filter(|&&b| b < x).count();
        let idx: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].staff == si).collect();
        let mut two = std::collections::HashSet::new();
        for &i in &idx {
            if notes[i].dir != 1 {
                continue;
            }
            for &j in &idx {
                let (a, b) = (&notes[i], &notes[j]);
                if b.dir != -1 || bar_of(a.x) != bar_of(b.x) || a.step < b.step - 1 {
                    continue;
                }
                let dx = (a.x - b.x).abs();
                if dx < 0.5 * sp || (dx < 1.6 * sp && (a.step - b.step).abs() <= 1) {
                    two.insert(bar_of(a.x));
                }
            }
        }
        if two.is_empty() {
            continue;
        }
        for &i in &idx {
            if !two.contains(&bar_of(notes[i].x)) {
                continue;
            }
            notes[i].lane = match notes[i].dir {
                1 => 0,
                -1 => 1,
                _ => if notes[i].step >= 4 { 0 } else { 1 },
            };
        }
        let mid = (s.top + s.bottom) / 2.0;
        for r in rests.iter_mut().filter(|r| r.staff == si && two.contains(&bar_of(r.x))) {
            r.lane = if r.y < mid { 0 } else { 1 };
        }
    }
}

/// Distancia máxima (en espacios) de una cabeza al pentagrama: hasta 6 líneas adicionales.
const REACH: f32 = 11.0;

fn staff_of(staves: &[Staff], cx: f32, cy: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, s) in staves.iter().enumerate() {
        if cx < s.x0 || cx > s.x1 || cy < s.top - REACH * s.sp || cy > s.bottom + REACH * s.sp {
            continue;
        }
        let d = (cy - (s.top + s.bottom) / 2.0).abs();
        if best.map_or(true, |(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|b| b.0)
}

/// Quita las líneas del pentagrama donde no hay otra tinta por encima y por debajo.
/// Así el interior de una cabeza hueca que cae sobre una línea queda como un solo hueco.
fn remove_staff_lines(bin: &[u8], w: usize, h: usize, staves: &[Staff]) -> Vec<u8> {
    let mut out = remove_lines(bin, w, h, staves, false);
    for s in staves.iter().filter(|s| s.wavy) {
        wipe_crumbs(&mut out, w, h, s);
    }
    out
}

/// En una foto quedan restos sueltos de las líneas ya borradas: motas mucho más bajas que cualquier signo, junto a una línea.
fn wipe_crumbs(out: &mut [u8], w: usize, h: usize, s: &Staff) {
    let near = |y: usize| (0..5).any(|k| (s.top + k as f32 * s.sp - y as f32).abs() < 0.3 * s.sp);
    let ya = (s.top - s.sp).max(0.0) as usize;
    let yb = ((s.bottom + s.sp) as usize).min(h.saturating_sub(1));
    let (xa, xb) = (s.x0.max(0.0) as usize, (s.x1 as usize).min(w.saturating_sub(1)));
    let mut seen = vec![false; w * (yb + 1).saturating_sub(ya)];
    for y in (ya..=yb).filter(|&y| near(y)) {
        for x in xa..=xb {
            if out[y * w + x] == 0 || seen[(y - ya) * w + x] { continue; }
            seen[(y - ya) * w + x] = true;
            let mut piece = vec![(x, y)];
            let (mut i, mut y0, mut y1) = (0, y, y);
            while i < piece.len() {
                let (cx, cy) = piece[i];
                i += 1;
                y0 = y0.min(cy);
                y1 = y1.max(cy);
                for ny in cy.saturating_sub(1).max(ya)..=(cy + 1).min(yb) {
                    for nx in cx.saturating_sub(1)..=(cx + 1).min(w - 1) {
                        let k = (ny - ya) * w + nx;
                        if out[ny * w + nx] == 1 && !seen[k] {
                            seen[k] = true;
                            piece.push((nx, ny));
                        }
                    }
                }
            }
            if ((y1 - y0 + 1) as f32) < 0.24 * s.sp {
                for (cx, cy) in piece { out[cy * w + cx] = 0; }
            }
        }
    }
}

/// Con `thin`, en la fila de una línea adicional se conserva todo trazo más corto que ella: el contorno de una cabeza de
/// trazo muy fino mide ahí lo mismo que una línea.
fn remove_lines(bin: &[u8], w: usize, h: usize, staves: &[Staff], thin: bool) -> Vec<u8> {
    let mut out = bin.to_vec();
    for s in staves {
        // las 5 líneas del pentagrama y hasta 6 líneas adicionales por arriba y por abajo
        for k in -4i32..=8 {
            let ledger = !(0..=4).contains(&k);
            let tb = {
                let t = (((s.line_px - 1.0) / 2.0).ceil().max(0.0)) as isize;
                if ledger { t.max(1) } else { t }
            };
            let off = tb + 1;
            let mut yc = (s.top + k as f32 * s.sp).round() as isize;
            if !ledger {
                // en un PDF las líneas caen en píxeles enteros y no quedan a la misma distancia: la fila de verdad puede estar
                // a un píxel de la calculada, y entonces la línea no se borraría y uniría todo lo que cruza
                let ink = |y: isize| -> usize {
                    if y < tb || y + tb >= h as isize { return 0; }
                    (y - tb..=y + tb).map(|r| (s.x0.max(0.0) as usize..(s.x1 as usize).min(w)).filter(|&x| bin[r as usize * w + x] == 1).count()).sum()
                };
                let here = ink(yc);
                if let Some(best) = [yc - 1, yc + 1].into_iter().max_by_key(|&y| ink(y)) {
                    if ink(best) as f32 > 1.2 * here as f32 {
                        yc = best;
                    }
                }
            }
            // en una foto la línea no queda recta del todo: en cada tramo puede ir un píxel o dos más arriba o más abajo
            let drift: Vec<isize> = if ledger || !s.wavy { vec![] } else { line_drift(bin, w, h, s, yc, tb) };
            // LilyPond dibuja las líneas adicionales más gruesas que las del pentagrama (grosor de línea + 0.1 sp):
            // con el margen fijo no se borran y parten en dos el hueco de la blanca atravesada (Do4, La3, La5...).
            // Para las adicionales se busca el tramo oscuro vertical real que cruza la línea y se borra si es fino.
            // tope: grosor de línea + 0.1 sp + 1 px de antialias; una barra de corchea (~0.5 sp) no cabe
            let cap = ((s.line_px + 0.1 * s.sp + 1.0).round() as isize).min((0.4 * s.sp).round() as isize);
            let run_at = |x: usize| -> Option<(isize, isize)> {
                let dark = |y: isize| y >= 0 && y < h as isize && bin[y as usize * w + x] == 1;
                let ys = (yc - tb..=yc + tb).find(|&y| dark(y))?;
                let (mut r0, mut r1) = (ys, ys);
                while dark(r0 - 1) && r1 - r0 <= cap { r0 -= 1; }
                while dark(r1 + 1) && r1 - r0 <= cap { r1 += 1; }
                Some((r0, r1))
            };
            // grosor real de las adicionales de esta fila: el tramo más repetido (las cabezas y plicas dan tramos largos)
            let lmax = if ledger {
                let mut hist = vec![0usize; cap as usize + 2];
                for x in (s.x0.max(0.0) as usize)..(s.x1 as usize).min(w) {
                    if let Some((r0, r1)) = run_at(x) { if r1 - r0 + 1 <= cap { hist[(r1 - r0 + 1) as usize] += 1; } }
                }
                let (l0, n) = hist.iter().enumerate().max_by_key(|&(_, &n)| n).map(|(l, &n)| (l as isize, n)).unwrap();
                if n >= 6 { (l0.max(2 * tb + 1) + 1).min((0.4 * s.sp).round() as isize) } else { 0 }
            } else { 0 };
            let thick = ledger && lmax > 2 * tb + 2;
            // las filas de las adicionales de un pentagrama pasan también por el de al lado, y a media altura cortarían sus puntillos:
            // en su fila, una adicional ocupa al menos lo que una cabeza. (Un trazo fino y corto, como el del corchete de un tresillo, sí se borra.)
            let short: Vec<bool> = if ledger && yc >= 0 && yc < h as isize {
                // (el contorno fino puede ir por cualquiera de las filas de la línea)
                let m = if thin { tb } else { 0 };
                let row = |x: usize| (yc - m..=yc + m).any(|y| y >= 0 && y < h as isize && bin[y as usize * w + x] == 1);
                let mut v = vec![false; w];
                let mut x = 0;
                while x < w {
                    let a = x;
                    while x < w && row(x) { x += 1; }
                    let tall = |c: usize| {
                        let ink = |y: usize| y < h && bin[y * w + c] == 1;
                        let y0 = yc as usize;
                        let up = (1..=y0).take_while(|&k| ink(y0 - k)).count();
                        let down = (1..h).take_while(|&k| ink(y0 + k)).count();
                        (up + down + 1) as f32 >= 0.18 * s.sp
                    };
                    if x > a && if thin { ((x - a) as f32) < 1.1 * s.sp } else { ((x - a) as f32) < 0.6 * s.sp && tall((a + x) / 2) } { v[a..x].fill(true); }
                    x += 1;
                }
                // (el puntillo puede quedar justo encima o debajo de esa fila, y aun así dentro de la franja que se borra)
                for y in (yc - tb..=yc + tb).filter(|&y| y != yc && y >= 0 && y < h as isize) {
                    let ink = |x: usize, y: usize| x < w && y < h && bin[y * w + x] == 1;
                    let y = y as usize;
                    let mut x = 0;
                    while x < w {
                        let a = x;
                        while x < w && ink(x, y) { x += 1; }
                        let c = (a + x) / 2;
                        let tall = || (1..=y).take_while(|&k| ink(c, y - k)).count() + (1..h).take_while(|&k| ink(c, y + k)).count() + 1;
                        if x > a && (0.2 * s.sp..0.6 * s.sp).contains(&((x - a) as f32)) && (0.26 * s.sp..=0.6 * s.sp).contains(&(tall() as f32)) { v[a..x].fill(true); }
                        x += 1;
                    }
                }
                v
            } else { vec![false; w] };
            let runs: Vec<Option<(isize, isize)>> = if thick { (0..w).map(|x| run_at(x)).collect() } else { Vec::new() };
            for x in 0..w {
                if short[x] { continue; }
                if thick {
                    let Some((r0, r1)) = runs[x] else { continue };
                    // tramo demasiado largo: plica, cabeza rellena o trazo que pasa por aquí
                    if r1 - r0 + 1 > lmax || r0 < 1 || r1 + 1 >= h as isize - 1 { continue; }
                    // una línea es horizontal y acaba en seco: el mismo tramo (±1 px) se repite en las columnas vecinas
                    // y a cada lado termina en blanco o en un trazo largo (la cabeza que atraviesa). El vértice de una
                    // ligadura o el trazo de un corchete también cruzan la fila, pero van cambiando de altura poco a poco.
                    let same = |c: usize| matches!(runs[c], Some((a, b)) if b - a + 1 <= lmax && (a - r0).abs() <= 1 && (b - r1).abs() <= 1);
                    let stop = |c: usize| match runs[c] { None => true, Some((a, b)) => b - a + 1 > lmax };
                    let (mut l, mut r) = (x, x);
                    while l > 0 && same(l - 1) { l -= 1; }
                    while r + 1 < w && same(r + 1) { r += 1; }
                    if !(l > 0 && r + 1 < w && stop(l - 1) && stop(r + 1)) { continue; }
                    // (una barra inclinada tiene columnas un píxel más delgadas: al lado sigue el mismo trazo, algo más grueso)
                    let goes_on = |c: usize| matches!(runs[c], Some((a, b)) if (a - r0).abs() <= 1 && (b - r1).abs() <= 1);
                    if goes_on(l - 1) || goes_on(r + 1) { continue; }
                    // más larga que cualquier adicional, o entre dos plicas: es una barra fina que cae a esta altura
                    let between = runs[l - 1].is_some() && runs[r + 1].is_some();
                    if (r - l + 1) as f32 > if between { 1.5 } else { 2.6 } * s.sp { continue; }
                    let enclosed = |row: isize| {
                        let r = row as usize * w;
                        x >= 5 && x + 5 < w && (x - 4..x).any(|xx| bin[r + xx] == 1) && (x + 1..=x + 4).any(|xx| bin[r + xx] == 1)
                    };
                    // cabeza pegada a la adicional por un solo lado: se conserva (cierra su hueco); atravesada: se borra
                    if enclosed(r0 - 1) != enclosed(r1 + 1) { continue; }
                    for y in r0..=r1 { out[y as usize * w + x] = 0; }
                    continue;
                }
                let yc = yc + drift.get(x).copied().unwrap_or(0);
                // (y su grosor cambia de una columna a otra: se borra lo que haya, si no es más gordo que una línea)
                let run = if s.wavy && !ledger {
                    let dark = |y: isize| y >= 0 && y < h as isize && bin[y as usize * w + x] == 1;
                    (yc - tb..=yc + tb).find(|&y| dark(y)).map(|y| {
                        let (mut a, mut b) = (y, y);
                        while dark(a - 1) && b - a <= cap { a -= 1; }
                        while dark(b + 1) && b - a <= cap { b += 1; }
                        (a, b)
                    }).filter(|&(a, b)| b - a < cap)
                } else { None };
                let (ya, yb) = run.map_or((yc - off, yc + off), |(a, b)| (a - 1, b + 1));
                if ya < 0 || yb >= h as isize {
                    continue;
                }
                if bin[ya as usize * w + x] == 0 && bin[yb as usize * w + x] == 0 {
                    // un hueco corto de blanco rodeado de tinta (interior de una cabeza hueca pegada a la línea): la línea se conserva
                    let enclosed = |row: isize| {
                        let r = row as usize * w;
                        x >= 5 && x + 5 < w && (x - 4..x).any(|xx| bin[r + xx] == 1) && (x + 1..=x + 4).any(|xx| bin[r + xx] == 1)
                    };
                    // (al lado, la misma línea puede ir un píxel más arriba o más abajo: se mira una fila más allá)
                    let more = isize::from(run.is_some());
                    if (ya > more && enclosed(ya - more)) || (yb + more < h as isize && enclosed(yb + more)) {
                        continue;
                    }
                    let (a, b) = run.unwrap_or((yc - tb, yc + tb));
                    for y in a..=b {
                        out[y as usize * w + x] = 0;
                    }
                }
            }
        }
    }
    out
}

/// Desvío de la línea del pentagrama de la fila `yc` en cada columna: la fila de alrededor con más tinta en ese tramo.
fn line_drift(bin: &[u8], w: usize, h: usize, s: &Staff, yc: isize, tb: isize) -> Vec<isize> {
    const SIDE: usize = 12;
    let mut out = vec![0isize; w];
    if yc < tb + 3 || yc + tb + 3 >= h as isize {
        return out;
    }
    // tinta de las filas de la línea si va `d` más abajo, en las columnas de un tramo y sus dos vecinos
    let ink = |c: usize, d: isize| -> usize {
        let (a, b) = ((c.saturating_sub(1) * SIDE).max(s.x0.max(0.0) as usize), ((c + 2) * SIDE).min(s.x1 as usize).min(w));
        (yc + d - tb..=yc + d + tb).map(|y| (a..b).filter(|&x| bin[y as usize * w + x] == 1).count()).sum()
    };
    for c in 0..w.div_ceil(SIDE) {
        let here = ink(c, 0);
        let (d, most) = [-1isize, 1, -2, 2].into_iter().map(|d| (d, ink(c, d))).max_by_key(|&(d, n)| (n, -d.abs())).unwrap_or((0, 0));
        if most as f32 > 1.12 * here as f32 {
            out[c * SIDE..((c + 1) * SIDE).min(w)].fill(d);
        }
    }
    out
}

/// Pasadas de `hollow_pass`: sin líneas del pentagrama, con ellas (sólo óvalos) y las dos con el gris más claro como tinta
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Clean,
    Lines,
    Faint,
    FaintLines,
}

fn detect_hollow(bin: &[u8], faint: &[u8], stem_bin: &[u8], w: usize, h: usize, staves: &[Staff], sp: f32) -> Vec<Hollow> {
    let clean = remove_staff_lines(bin, w, h, staves);
    let bare = remove_lines(faint, w, h, staves, true);
    let passes = [(&clean[..], Pass::Clean), (bin, Pass::Lines), (&bare[..], Pass::Faint), (faint, Pass::FaintLines)];
    let mut found = in_parallel(&passes, |&(img, pass)| hollow_pass(img, stem_bin, w, h, staves, sp, pass)).into_iter();
    let mut pass = || found.next().unwrap_or_default();
    let mut out: Vec<Hollow> = pass().into_iter().filter(|hd| !between_beams(&clean, w, h, hd, sp) && !beam_wedge(&clean, w, h, hd, sp)).collect();
    // al borrar una línea adicional se abre el contorno justo donde toca la plica: esos cortes de uno o dos píxeles se cierran
    let crack = (0.15 * sp).round().max(2.0) as usize;
    let outside = |y: f32| !staves.iter().any(|s| (s.top - 0.3 * sp..=s.bottom + 0.3 * sp).contains(&y));
    let mut shut = clean.clone();
    let mut any = false;
    for y in (0..h).filter(|&y| outside(y as f32)) {
        let mut x = 1;
        while x < w {
            let len = (x..w).take_while(|&q| bin[y * w + q] == 1 && clean[y * w + q] == 0).count();
            if (1..=crack).contains(&len) && x + len < w && clean[y * w + x - 1] == 1 && clean[y * w + x + len] == 1 {
                shut[y * w + x..y * w + x + len].fill(1);
                any = true;
            }
            x += len + 1;
        }
    }
    if any {
        for hd in hollow_pass(&shut, stem_bin, w, h, staves, sp, Pass::Clean) {
            let known = out.iter().any(|o| (o.cx - hd.cx).abs() < 0.8 * sp && (o.cy - hd.cy).abs() < 0.8 * sp);
            if outside(hd.cy) && !known && !between_beams(&shut, w, h, &hd, sp) && !beam_wedge(&shut, w, h, &hd, sp) {
                out.push(hd);
            }
        }
    }
    let whole = out.len();
    // 2.ª pasada con las líneas del pentagrama intactas: recupera las blancas en un espacio pegadas a las dos líneas,
    // cuyo contorno se abre al borrar las líneas. Aquí la línea cierra también huecos que no son cabezas
    // (entre plicas, dentro de alteraciones), así que sólo se aceptan huecos con forma de óvalo.
    for hd in pass() {
        if !between_beams(&clean, w, h, &hd, sp) && !beam_wedge(&clean, w, h, &hd, sp) && !out.iter().any(|o| (o.cx - hd.cx).abs() < 0.8 * sp && (o.cy - hd.cy).abs() < 0.6 * sp) {
            out.push(hd);
        }
    }
    // 3.ª y 4.ª pasada: cabezas de trazo tan fino que su contorno se corta en gris muy claro (Harmony Assistant). Se cuenta
    // como tinta cualquier gris y sólo valen los óvalos enteros, sin las líneas del pentagrama o (en un espacio) con ellas
    let marks = components(&clean, w, h);
    for found in [pass(), pass()] {
        for hd in found {
            let tall = (hd.y1 - hd.y0) as f32 - 5.0;
            if tall < 0.7 * sp || staff_of(staves, hd.cx, hd.cy).is_some_and(|i| clef_loop(&marks, &hd, &staves[i])) || between_beams(&clean, w, h, &hd, sp) || beam_wedge(&clean, w, h, &hd, sp) {
                continue;
            }
            // (con una línea por medio, la 2.ª pasada pudo ver sólo una de las dos mitades, y queda medio espacio desplazada)
            let mut k = 0;
            out.retain(|o| {
                k += 1;
                k <= whole || (o.cx - hd.cx).abs() >= 0.6 * sp || !(0.15 * sp..0.6 * sp).contains(&(o.cy - hd.cy).abs()) || (o.y1 - o.y0) as f32 > (hd.y1 - hd.y0) as f32 - 0.25 * sp
            });
            if !out.iter().any(|o| (o.cx - hd.cx).abs() < 0.8 * sp && (o.cy - hd.cy).abs() < 0.6 * sp) {
                out.push(hd);
            }
        }
    }
    let clefs: Vec<Comp> = marks.iter().filter_map(|c| clef_box(&clean, w, &marks, c, &staves[staff_of(staves, (c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0)?])).collect();
    out.retain(|o| !clefs.iter().any(|c| o.cx > c.x0 as f32 && o.cx < c.x1 as f32 && o.cy > c.y0 as f32 && o.cy < c.y1 as f32));
    // (ni los de las cifras del compás que va justo delante de ella, una encima de la otra entre las cinco líneas)
    out.retain(|o| {
        !clefs.iter().any(|c| {
            let Some(s) = staff_of(staves, o.cx, o.cy).map(|i| &staves[i]).filter(|s| (c.y0 as f32) < s.bottom && c.y1 as f32 > s.top) else { return false };
            let left = (c.x0 as f32 - o.cx) / s.sp;
            if !(0.3..2.0).contains(&left) || !(s.top..s.bottom).contains(&o.cy) {
                return false;
            }
            // (ninguna plica entre las dos: las cifras ocupan justo el pentagrama)
            let (xa, xb) = ((o.cx - 1.1 * s.sp).max(0.0) as usize, c.x0);
            let rows = |a: f32, b: f32| (a.max(0.0) as usize..=(b as usize).min(h - 1)).filter(|&y| (xa..xb).any(|x| clean[y * w + x] == 1)).count() as f32;
            rows(s.top, s.bottom) > 0.85 * (s.bottom - s.top) && rows(s.top - 1.5 * s.sp, s.top - 0.4 * s.sp) < 1.0 && rows(s.bottom + 0.6 * s.sp, s.bottom + 1.5 * s.sp) < 1.0
        })
    });
    // (sólo importa donde se ha borrado una línea adicional: el hueco entre dos corchetes también queda fuera del pentagrama)
    let on_ledger = |o: &Hollow| {
        (o.y0.saturating_sub((0.3 * sp) as usize)..(o.y1 + (0.3 * sp) as usize).min(h))
            .filter(|&y| outside(y as f32))
            .any(|y| (o.x0..=o.x1).filter(|&x| bin[y * w + x] == 1 && clean[y * w + x] == 0).count() as f32 >= 0.3 * sp)
    };
    // (o sólo unos cortes, de los que se cierran, donde el borde es más fino)
    let cracked = |o: &Hollow| (o.y0..=o.y1.min(h - 1)).any(|y| (o.x0..=o.x1.min(w - 1)).filter(|&x| shut[y * w + x] == 1 && clean[y * w + x] == 0).count() >= 2);
    // (a la redonda entera, borrar las dos líneas que la tocan también le deja el borde mellado)
    let holes: Vec<(f32, f32)> = out.iter().map(|o| (o.cx, o.cy)).collect();
    // (y pegada a la cabeza o al bemol de al lado, lejos del compás del principio, cuyas cifras también tienen huecos)
    let beside = |o: &Hollow| staff_of(staves, o.cx, o.cy).is_some_and(|i| !outside(o.cy) && o.cx > staves[i].x0 + 12.0 * sp);
    let second = |o: &Hollow| (beside(o) || holes.iter().any(|p| (0.8 * sp..1.45 * sp).contains(&(p.0 - o.cx).abs()) && (0.3 * sp..0.7 * sp).contains(&(p.1 - o.cy).abs())), outside(o.cy) && staff_of(staves, o.cx, o.cy).is_some_and(|i| {
        let at = (o.cy - staves[i].top) / staves[i].sp;
        // (o, si está más cerca de otro pentagrama, se la ve salir por los dos lados)
        let dash = |x: f32| runs_in(bin, w, (x.max(0.0) as usize).min(w - 1), (o.cy - 0.3 * sp).max(0.0) as usize, ((o.cy + 0.3 * sp) as usize).min(h - 1)).iter().any(|r| (r.1 - r.0 + 1) as f32 <= 0.25 * sp);
        // (con su plica pegada: la «o» de un nombre cruzada por la línea de la nota de al lado no la tiene)
        let stem = ((o.cx - 0.95 * sp).max(0.0) as usize..=((o.cx + 0.95 * sp) as usize).min(w - 1)).any(|x| {
            runs_in(bin, w, x, (o.cy - 3.0 * sp).max(0.0) as usize, ((o.cy + 3.0 * sp) as usize).min(h - 1)).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 2.0 * sp && r.0 as f32 <= o.cy + 0.6 * sp && r.1 as f32 >= o.cy - 0.6 * sp)
        });
        stem && ((at - at.round()).abs() < 0.15 || dash(o.cx - 0.85 * sp) && dash(o.cx + 0.85 * sp))
    }));
    // (ni la del medio de un acorde de tres blancas apretadas, con otro hueco igual encima y otro debajo)
    out.retain(|o| (o.pen || stacked(bin, w, h, o, &holes, sp) || !ragged(&clean, w, h, o, sp, second(o)) || o.ring && !ragged(bin, w, h, o, sp, second(o)) || outside(o.cy) && on_ledger(o) && (!ragged(&shut, w, h, o, sp, second(o)) || !ragged(bin, w, h, o, sp, second(o))) || outside(o.cy) && cracked(o) && !ragged(&shut, w, h, o, sp, second(o))) && !twin_stems(&clean, w, h, o, sp));
    // (el rincón triangular que queda entre dos blancas de dos voces y la plica de una: mucho menor que los huecos de ellas)
    let sizes: Vec<(f32, f32, f32, f32)> = out.iter().map(|o| (o.cx, o.cy, (o.x1 - o.x0) as f32 - 5.0, (o.y1 - o.y0) as f32 - 5.0)).collect();
    out.retain(|o| {
        let (bw, bh) = ((o.x1 - o.x0) as f32 - 5.0, (o.y1 - o.y0) as f32 - 5.0);
        o.pen || bh > 0.55 * sp || sizes.iter().filter(|p| (p.0 - o.cx).abs() < 1.15 * sp && (p.1 - o.cy).abs() < sp && p.3 >= 1.5 * bh && p.2 >= 1.35 * bw).count() < if o.wedge { 1 } else { 2 }
    });
    // (el rincón que queda entre dos blancas manuscritas encajadas y la plica de una de ellas)
    let pens: Vec<(f32, f32)> = out.iter().filter(|o| o.pen).map(|o| (o.cx, o.cy)).collect();
    out.retain(|o| o.pen || !pens.iter().any(|p| (p.0 - o.cx).abs() < 1.05 * sp && (p.1 - o.cy).abs() < 0.45 * sp));
    // (ni los blancos de una clave de sol manuscrita, al principio del pentagrama)
    let clefs: Vec<&Comp> = marks.iter().filter(|c| staff_of(staves, (c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0).is_some_and(|i| opening_clef(&clean, w, c, &staves[i]))).collect();
    out.retain(|o| !clefs.iter().any(|c| o.cx > c.x0 as f32 && o.cx < (c.x1 as f32).min(c.x0 as f32 + 2.5 * sp) && o.cy > c.y0 as f32 && o.cy < c.y1 as f32));
    // (con una blanca o una redonda justo al lado, a la misma altura, el resto de línea que llega hasta ella no cuenta)
    let bars: Vec<bool> = out
        .iter()
        .map(|o| {
            let head = out.iter().any(|q| (q.cy - o.cy).abs() < 0.3 * sp && (0.7 * sp..1.7 * sp).contains(&(q.cx - o.cx).abs()));
            !o.pen && beside_bar(&clean, w, h, o, sp, if head { staff_of(staves, o.cx, o.cy).map_or(0, |i| staves[i].line_px as usize + 2) } else { 0 })
        })
        .collect();
    let mut k = bars.iter();
    out.retain(|_| !*k.next().unwrap());
    // (el rincón que queda entre la cabeza de una voz, la de la otra y la plica: es un triángulo pegado a un óvalo a su altura)
    // (en las tipografías de trazo gordo, donde el óvalo es estrecho)
    let ovals: Vec<(f32, f32)> = out.iter().filter(|o| !o.wedge && (o.x1 - o.x0) as f32 - 5.0 <= 0.65 * ((o.y1 - o.y0) as f32 - 5.0)).map(|o| (o.cx, o.cy)).collect();
    // (o entre el palo de un sostenido, que sigue por arriba y por abajo, y la blanca a su derecha)
    let heads: Vec<(f32, f32)> = out.iter().map(|o| (o.cx, o.cy)).collect();
    let pole = |o: &Hollow| {
        let (y, long) = (o.cy.round() as usize, (0.95 * sp) as usize);
        y > long && y + long < h && (o.x0.saturating_sub(1)..o.x0 + 6).any(|x| (y - long..=y + long).all(|y| bin[y * w + x] == 1))
    };
    out.retain(|o| !(o.wedge && heads.iter().any(|p| (0.65 * sp..1.05 * sp).contains(&(p.0 - o.cx)) && (p.1 - o.cy).abs() < 0.3 * sp) && pole(o)));
    out.retain(|o| !(o.wedge && ovals.iter().any(|p| (0.7 * sp..1.05 * sp).contains(&(p.0 - o.cx).abs()) && (p.1 - o.cy).abs() < 0.3 * sp)));
    out
}

/// ¿Es el blanco entre dos líneas del pentagrama, junto a una barra de compás o una plica? (En una foto, o en
/// letra pequeña, las líneas borrosas lo cierran.) Sin las líneas queda abierto por arriba y por abajo, y a un lado tiene un trazo recto que sigue hacia los dos.
/// `thin`: grosor de un resto de línea que no cuenta.
fn beside_bar(clean: &[u8], w: usize, h: usize, o: &Hollow, sp: f32, thin: usize) -> bool {
    let ink = |x: usize, y: usize| x < w && y < h && clean[y * w + x] == 1;
    let (cx, cy) = (o.cx.round() as usize, o.cy.round() as usize);
    let (tall, side) = ((0.8 * sp) as usize, (0.2 * sp) as usize);
    // lo más largo que hay de tinta seguida en esa columna
    let thick = |x: usize| {
        let (mut most, mut run) = (0, 0);
        for y in cy.saturating_sub(tall)..=cy + tall {
            run = if ink(x, y) { run + 1 } else { 0 };
            most = most.max(run);
        }
        most
    };
    let open = [cx.saturating_sub(side), cx, cx + side].iter().all(|&x| thick(x) <= thin);
    let reach = (1.1 * sp) as usize;
    let straight = |x: usize| {
        let run = (cy.saturating_sub(reach)..=cy + reach).filter(|&y| (x.saturating_sub(1)..=x + 1).any(|x| ink(x, y))).count();
        run + 1 >= 2 * reach
    };
    let wall = |right: bool| (1..(1.2 * sp) as usize).map(|k| if right { cx + k } else { cx.saturating_sub(k) }).find(|&x| ink(x, cy));
    open && [false, true].into_iter().any(|right| wall(right).is_some_and(straight))
}

/// ¿Es el hueco entre las plicas de dos notas de adorno, bajo sus barras? Lo cierran dos plicas que siguen hacia el mismo lado;
/// una cabeza tiene una sola, o dos (una por voz) hacia lados contrarios.
fn twin_stems(clean: &[u8], w: usize, h: usize, o: &Hollow, sp: f32) -> bool {
    let e = 3usize;
    let (x0, x1) = (o.x0 + e, o.x1.saturating_sub(e));
    // cuánto baja (o sube) sin cortes una columna desde el borde del hueco
    let long = |x: usize, down: bool, least: f32| {
        let from = if down { o.y1.saturating_sub(e) } else { o.y0 + e };
        // (una plica de un píxel se corta donde se ha borrado una línea del pentagrama)
        let cut = |d: &usize| {
            let y = if down { from + d } else { from.wrapping_sub(*d) };
            !(x < w && y < h && clean[y * w + x] == 1)
        };
        (0..(least * sp) as usize).filter(cut).count() as f32 <= 0.2 * sp
    };
    // el blanco entre dos barras de adorno es mucho más bajo que el de una cabeza
    let mut high: Vec<usize> = (x0..=x1).map(|x| (o.y0 + e..=o.y1.saturating_sub(e)).filter(|&y| clean[y * w + x] == 0).count()).collect();
    high.sort_unstable();
    let gap = high[high.len() / 2] as f32 / sp;
    if gap > 0.26 {
        return false;
    }
    // (con las barras muy juntas e inclinadas el hueco es un triángulo que no llega a una plica, y las plicas son más cortas)
    let (least, pad) = if gap <= 0.18 && (x1 - x0) as f32 >= 0.75 * sp { (1.0, 0.7) } else { (1.6, 0.25) };
    let pad = (pad * sp).ceil() as usize;
    // (las barras llegan hasta las plicas; entre una blanca y la plica de la nota de al lado hay blanco)
    let solid = |a: usize, b: usize| (o.y0 + e..=o.y1.saturating_sub(e)).any(|y| (a..=b).filter(|&x| x < x0 || x > x1).all(|x| x < w && clean[y * w + x] == 1));
    [true, false].iter().any(|&down| {
        (x0.saturating_sub(pad)..x0).any(|x| long(x, down, least) && solid(x, x0)) && (x1 + 1..=x1 + pad).any(|x| long(x, down, least) && solid(x1, x))
    })
}

/// ¿Es un hueco entre dos signos (un corchete y un silencio, una plica y un sostenido)? Desde el centro de una cabeza el
/// borde queda a parecida distancia en todas direcciones y tiene un grueso parecido; en estos huecos no.
fn ragged(clean: &[u8], w: usize, h: usize, o: &Hollow, sp: f32, (second, ledger): (bool, bool)) -> bool {
    let (bw, bh) = ((o.x1 - o.x0) as f32 / sp, (o.y1 - o.y0) as f32 / sp);
    let reach = (1.3 * sp) as usize;
    // en 16 direcciones: distancia al borde y grueso (None: no hay borde, o el trazo sigue)
    let rays: Vec<(Option<f32>, Option<f32>)> = (0..16)
        .map(|k| {
            let (sin, cos) = (k as f32 * std::f32::consts::PI / 8.0).sin_cos();
            let ink = |d: usize| {
                let (x, y) = ((o.cx + cos * d as f32).round() as usize, (o.cy - sin * d as f32).round() as usize);
                x < w && y < h && clean[y * w + x] == 1
            };
            let near = (1..reach).find(|&d| ink(d));
            let far = near.and_then(|n| (n..2 * reach).find(|&d| !ink(d)));
            (near.map(|d| d as f32 / sp), near.zip(far).map(|(n, f)| (f - n) as f32 / sp))
        })
        .collect();
    // (una o dos direcciones sin borde: el contorno de la blanca se abre un pelo donde toca la plica)
    let open = |r: &(Option<f32>, Option<f32>)| r.0.is_none_or(|d| d > 0.95);
    let gaps = rays.iter().filter(|r| open(r)).count();
    let edge: Vec<f32> = rays.iter().map(|r| r.0.unwrap_or(2.0)).collect();
    let known: Vec<f32> = if gaps <= 2 { rays.iter().filter(|r| !open(r)).filter_map(|r| r.0).collect() } else { edge.clone() };
    let mean = known.iter().sum::<f32>() / known.len() as f32;
    let spread = (known.iter().map(|e| (e - mean).powi(2)).sum::<f32>() / known.len() as f32).sqrt();
    let narrowest = (0..8).map(|k| edge[k] + edge[k + 8]).fold(f32::MAX, f32::min);
    let deep = rays.iter().filter(|r| r.1.is_none_or(|t| t > 0.89)).count();
    // (el óvalo estrecho y entero de una tipografía de trazo gordo, con otra cabeza pegada debajo o encima: en esa dirección el
    // trazo sigue por ella)
    let along = |k: usize| (2..=6).contains(&(k % 8));
    // (con otra blanca al lado, una segunda más allá, también hacia los lados, y por la línea adicional que la cruza, a lo largo de ella)
    let thick = deep > 0 && !(gaps == 0 && spread <= if second || ledger { 0.155 } else { 0.13 } && deep <= 3 + 2 * (second || ledger) as usize && bh >= 1.1 && (0..16).all(|k| second || ledger && k % 8 == 0 || along(k) || rays[k].1.is_some_and(|t| t <= 0.89)));
    // (una redonda de hueco ancho tiene gruesas las dos paredes, aunque a un lado le toque una alteración)
    let wall = |k: usize| rays[k].1.is_some_and(|t| t >= 0.42);
    let whole = wall(0) && wall(8) && gaps <= 2 && spread <= 0.21;
    !whole && (bh < 0.9 && spread > 0.21 || bw < 1.37 && narrowest > 0.72) || bw < 0.9 && thick
}

/// ¿Es el hueco de una letra («ritardando»)? Fuera del pentagrama, con otra letra pegada a cada lado.
fn in_word(comps: &[Comp], hd: &Hollow, s: &Staff) -> bool {
    let sp = s.sp;
    if hd.cy > s.top - 0.3 * sp && hd.cy < s.bottom + 0.3 * sp {
        return false;
    }
    let (x, y) = (hd.cx as usize, hd.cy as usize);
    let Some(own) = comps.iter().filter(|c| c.x0 <= x && c.x1 >= x && c.y0 <= y && c.y1 >= y).min_by_key(|c| c.area) else { return false };
    let letter = |c: &&Comp| {
        let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
        ch >= 0.6 * sp && ch <= 2.6 * sp && cw <= 2.6 * sp && (c.y1 as f32 - own.y1 as f32).abs() <= 0.25 * sp
    };
    let near = |gap: f32| gap > 0.0 && gap <= 0.45 * sp;
    letter(&own) && comps.iter().filter(letter).any(|c| near(own.x0 as f32 - c.x1 as f32)) && comps.iter().filter(letter).any(|c| near(c.x0 as f32 - own.x1 as f32))
}

/// Alteración entera: un componente suelto con forma de ♯, ♭ o ♮. `center` es la altura de la nota a la que se refiere.
struct Sign {
    x0: usize,
    x1: usize,
    center: f32,
    kind: &'static str,
    /// lleva fundido uno de sus dos paréntesis: el de abrir (1) o el de cerrar (-1); sólo vale si aparece el otro
    half: i8,
}

/// La página sin cabezas ni líneas adicionales: las alteraciones que las tocan quedan sueltas.
fn without_heads(clean: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], heads: &[(usize, usize, usize, usize)]) -> Vec<u8> {
    let mut img = clean.to_vec();
    for &(x0, y0, x1, y1) in heads {
        for y in y0.saturating_sub(1)..=(y1 + 1).min(h - 1) {
            img[y * w + x0.saturating_sub(2)..=y * w + (x1 + 2).min(w - 1)].fill(0);
        }
    }
    // la plica que baja por la izquierda de su cabeza queda a un pelo de la alteración, y una línea las une
    for n in notes {
        let sp = staves[n.staff].sp;
        let from = (n.y + 0.3 * sp) as usize;
        for x in (n.x - 0.75 * sp).max(0.0) as usize..=(n.x - 0.35 * sp).max(0.0) as usize {
            let run = (from..h).take_while(|&y| clean[y * w + x] == 1).count();
            if run as f32 >= 2.0 * sp {
                (from..from + run).for_each(|y| img[y * w + x] = 0);
            }
        }
    }
    for n in notes {
        let s = &staves[n.staff];
        let last = ((n.y - s.top) / s.sp * 2.0).round() as i32; // medios espacios desde la 1.ª línea
        let lines: Vec<i32> = if last < 0 { (last..0).filter(|k| k % 2 == 0).collect() } else { (9..=last).filter(|k| k % 2 == 0).collect() };
        let (xa, xb) = ((n.x - 1.6 * s.sp).max(0.0) as usize, ((n.x + 1.6 * s.sp) as usize).min(w - 1));
        for k in lines {
            let yl = s.top + k as f32 * s.sp / 2.0;
            let m = 0.2 * s.sp;
            let (ya, yb) = ((yl - m).max(0.0) as usize, ((yl + m) as usize + 1).min(h - 1));
            for x in xa..=xb {
                // el trazo de una alteración que cruza la línea sigue más allá
                let ink = |y: usize| clean[y * w + x] == 1;
                // (y el travesaño de un ♮ o un ♯ que cae en la línea es más grueso)
                if ya > 0 && yb + 1 < h && !ink(ya - 1) && !ink(yb + 1) && (ya..=yb).filter(|&y| ink(y)).count() as f32 <= (0.27 * s.sp).max(3.0) {
                    for y in ya..=yb {
                        img[y * w + x] = 0;
                    }
                }
            }
        }
    }
    img
}

fn find_signs(comps: &[Comp], clean: &[u8], w: usize, sp: f32) -> Vec<Sign> {
    in_parallel(comps, |c| signs_of(c, clean, w, sp)).into_iter().flatten().collect()
}

fn signs_of(c: &Comp, clean: &[u8], w: usize, sp: f32) -> Vec<Sign> {
    let mut out = Vec::new();
    sharps_on_beam(clean, w, c, sp, &mut out);
    if split_signs(clean, w, (c.x0, c.y0, c.x1, c.y1), sp, 0, &mut out) {
        return out;
    }
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    let had = out.len();
    if let Some(g) = trimmed_sharp(clean, w, c, sp).filter(|_| (0.9..=2.2).contains(&cw) && (3.3..=5.9).contains(&ch)) {
        out.push(g);
    } else if (0.7..=1.7).contains(&cw) && (3.2..=5.6).contains(&ch) {
        stepped_signs(clean, w, (c.x0, c.y0, c.x1, c.y1), sp, &mut out);
    } else if (0.8..=1.7).contains(&cw) && (5.6..=8.0).contains(&ch) {
        stacked_sharps(clean, w, (c.x0, c.y0, c.x1, c.y1), sp, &mut out);
    } else if cw > 2.5 && ch <= 8.0 {
        signs_on_slur(clean, w, c, sp, &mut out);
    }
    if (0.75..=14.0).contains(&cw) && (3.1..=16.0).contains(&ch) {
        let mut more = Vec::new();
        pen_signs(clean, w, c, sp, &mut more);
        more.retain(|g| !out[had..].iter().any(|o| o.x0 <= g.x1 && g.x0 <= o.x1 && (o.center - g.center).abs() < sp));
        out.extend(more);
    }
    out
}

/// Lo mismo para cada elemento, repartido entre los núcleos del procesador; los resultados salen en el orden de siempre.
fn in_parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(items.len());
    if cores <= 1 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(k) else { return mine };
                mine.push((k, f(item)));
            }
        };
        let hands: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|r| r.1).collect()
}

/// Signos altos de la letra manuscrita unidos entre sí, o a la nota de al lado, por un resto fino de la línea del pentagrama: se borra
/// todo lo que no llega al grosor de un trazo y se miran los trozos.
fn pen_signs(clean: &[u8], w: usize, c: &Comp, sp: f32, out: &mut Vec<Sign>) {
    let (pw, ph) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
    let mut img = vec![0u8; pw * ph];
    let thin = (0.17 * sp).round() as usize;
    for x in 0..pw {
        for (a, b) in runs_in(clean, w, c.x0 + x, c.y0, c.y1) {
            if b - a + 1 > thin {
                (a..=b).for_each(|y| img[(y - c.y0) * pw + x] = 1);
            }
        }
    }
    // (ni la barra del grupo, que toca la punta de los más altos)
    for y in 0..ph {
        for (a, b) in runs_in_row(&img, pw, y, 0, pw - 1) {
            if (b - a + 1) as f32 >= 1.5 * sp {
                img[y * pw + a..=y * pw + b].fill(0);
            }
        }
    }
    for p in components(&img, pw, ph) {
        let b = (p.x0, p.y0, p.x1, p.y1);
        if ((p.y1 - p.y0) as f32) < 3.0 * sp || (p.x1 - p.x0) as f32 >= 1.7 * sp {
            continue;
        }
        // (sin lo que asome de los trozos vecinos en la misma caja)
        let all = std::mem::take(&mut img);
        img = vec![0u8; pw * ph];
        let mut todo: Vec<usize> = Vec::new();
        // (la fila de arriba puede ser de dos trozos: vale el que mide lo que éste)
        for start in (p.x0..=p.x1).map(|x| p.y0 * pw + x).filter(|&i| all[i] == 1) {
            img.fill(0);
            todo.clear();
            todo.push(start);
            let mut low = 0;
            while let Some(i) = todo.pop() {
                if img[i] == 1 || all[i] == 0 {
                    continue;
                }
                img[i] = 1;
                let (x, y) = (i % pw, i / pw);
                low = low.max(y);
                for (dx, dy) in (-1i32..=1).flat_map(|dx| (-1i32..=1).map(move |dy| (dx, dy))) {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx >= p.x0 as i32 && nx <= p.x1 as i32 && ny >= p.y0 as i32 && ny <= p.y1 as i32 {
                        todo.push(ny as usize * pw + nx as usize);
                    }
                }
            }
            if low == p.y1 {
                break;
            }
        }
        let one = std::mem::replace(&mut img, all);
        if (5.6 * sp..=8.0 * sp).contains(&((p.y1 - p.y0 + 1) as f32)) {
            let mut two = Vec::new();
            stacked_sharps(&one, pw, b, sp, &mut two);
            out.extend(two.into_iter().map(|g| Sign { x0: g.x0 + c.x0, x1: g.x1 + c.x0, center: g.center + c.y0 as f32, ..g }));
            continue;
        }
        if (0.75 * sp..=1.15 * sp).contains(&((p.x1 - p.x0 + 1) as f32)) && ((p.y1 - p.y0 + 1) as f32) < 3.7 * sp {
            if let Some(g) = read_sign(&one, pw, b, sp).filter(|g| g.kind == "b") {
                out.push(Sign { x0: g.x0 + c.x0, x1: g.x1 + c.x0, center: g.center + c.y0 as f32, ..g });
                continue;
            }
        }
        // (de una barra inclinada pueden quedar unos píxeles en la punta o en el pie)
        let bits = (0.3 * sp) as usize;
        let cuts = (0..=bits).map(|k| (0, k)).chain((1..=bits).map(|k| (k, 0)));
        let found = cuts.filter(|k| (p.y1 - p.y0 - k.0 - k.1) as f32 > 3.6 * sp).filter_map(|k| trim(&one, pw, (p.x0, p.y0 + k.0, p.x1, p.y1 - k.1))).find_map(|b| {
            let kind = if tall_natural(&one, pw, b, sp) { "n" } else if leaning_sharp(&one, pw, b, sp) { "#" } else { return None };
            Some(Sign { x0: c.x0 + b.0, x1: c.x0 + b.2, center: c.y0 as f32 + (b.1 + b.3) as f32 / 2.0, kind, half: 0 })
        });
        out.extend(found);
    }
}

/// Dos signos de un acorde, uno encima del otro, que se rozan donde sus alturas se solapan (el palo derecho de un ♮ baja
/// junto al palo de un ♭): el corte hace un escalón.
fn stepped_signs(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32, out: &mut Vec<Sign>) {
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    let near = (1.3 * sp) as usize;
    let far = (1.3 * sp) as usize;
    if ph <= near * 2 {
        return;
    }
    // (un ♮ manuscrito entero no son dos signos; a la derecha puede llevar pegado el borde de su blanca)
    for x1 in [x1, x0 + sp as usize, x0 + (0.87 * sp) as usize] {
        if x1 < x0 + pw && tall_natural(clean, w, (x0, y0, x1, y1), sp) {
            out.push(Sign { x0, x1, center: (y0 + y1) as f32 / 2.0, kind: "n", half: 0 });
            return;
        }
    }
    let read = |keep: &dyn Fn(usize, usize) -> bool| -> Option<Sign> {
        let img: Vec<u8> = (0..pw * ph).map(|i| if keep(i % pw, i / pw) { clean[(y0 + i / pw) * w + x0 + i % pw] } else { 0 }).collect();
        let b = trim(&img, pw, (0, 0, pw - 1, ph - 1))?;
        // (el pie de un ♮ manuscrito también parece un ♭, muy bajo)
        let g = read_sign(&img, pw, b, sp).filter(|g| g.kind != "b" || (b.3 - b.1 + 1) as f32 >= 2.25 * sp)?;
        Some(Sign { x0: g.x0 + x0, x1: g.x1 + x0, center: g.center + y0 as f32, ..g })
    };
    for c in (2..pw.saturating_sub(1)).step_by(2) {
        for l in (near..ph - near).step_by(2) {
            for r in (l.saturating_sub(far).max(near)..(l + far).min(ph - near)).step_by(2) {
                let above = |x: usize, y: usize| y <= if x < c { l } else { r };
                // (sólo cortes que no parten ningún trazo largo)
                let cut = (0..pw).filter(|&x| { let y = if x < c { l } else { r }; clean[(y0 + y) * w + x0 + x] == 1 && clean[(y0 + y + 1) * w + x0 + x] == 1 }).count();
                if cut as f32 > 0.35 * sp {
                    continue;
                }
                let Some(p) = read(&above) else { continue };
                let Some(q) = read(&|x, y| !above(x, y)) else { continue };
                if q.center - p.center >= 0.9 * sp {
                    out.extend([p, q]);
                    return;
                }
            }
        }
    }
}

/// ¿Es un ♮ manuscrito entero? Mide unos 4,5 espacios de alto: arriba sólo está el palo izquierdo, abajo sólo el derecho y en medio, los
/// dos con sus travesaños.
fn tall_natural(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32) -> bool {
    let (pw, ph) = ((x1 - x0 + 1) as f32, y1 - y0 + 1);
    if !(0.75..=1.15).contains(&(pw / sp)) || !(4.2..4.8).contains(&(ph as f32 / sp)) {
        return false;
    }
    let xs = |y: usize| (x0..=x1).filter(|&x| clean[y * w + x] == 1).map(|x| x - x0).collect::<Vec<usize>>();
    let side = |y: usize, right: bool| {
        let v = xs(y);
        let mean = v.iter().sum::<usize>() as f32 / v.len().max(1) as f32 + 0.5;
        !v.is_empty() && v.len() as f32 <= 0.35 * sp && if right { mean > 0.5 * pw } else { mean < 0.4 * pw }
    };
    let end = (0.9 * sp) as usize;
    let count = |rows: std::ops::Range<usize>, right: bool| rows.filter(|&y| side(y0 + y, right)).count() as f32 >= 0.7 * end as f32;
    let full = (y0 + (1.3 * sp) as usize..=y1.saturating_sub((1.3 * sp) as usize)).filter(|&y| xs(y).len() as f32 >= 0.55 * pw).count();
    count(0..end, false) && count(ph - end..ph, true) && full as f32 >= 0.7 * sp
}

/// Un ♯ manuscrito al que se le ha pegado un resto de la línea del pentagrama o de una ligadura, por un lado, o el trozo de barra que
/// hay al pie: se mira sin ellos.
fn trimmed_sharp(clean: &[u8], w: usize, c: &Comp, sp: f32) -> Option<Sign> {
    let wide = |y: usize| runs_in_row(clean, w, y, c.x0, c.x1).iter().map(|r| r.1 - r.0 + 1).max().unwrap_or(0) as f32;
    // (la barra: hasta la última fila ancha, y por encima ya sólo está el palo)
    let foot = (0..=(0.9 * sp) as usize).filter(|&k| c.y1 >= c.y0 + k && wide(c.y1 - k) > 0.4 * sp).max().map_or(0, |k| k + 1);
    let y1 = c.y1.checked_sub(foot)?;
    for y0 in [0.0, 0.3, 0.6].map(|k| c.y0 + (k * sp) as usize) {
        if (y1 as f32 - y0 as f32) < 3.4 * sp {
            return None;
        }
        let col = |x: usize| (y0..=y1).filter(|&y| clean[y * w + x] == 1).count() as f32 >= 0.3 * sp;
        let (x0, last) = ((c.x0..=c.x1).find(|&x| col(x))?, (c.x0..=c.x1).rev().find(|&x| col(x))?);
        for x1 in [last, last.min(x0 + (1.15 * sp) as usize)] {
            if (x0, y0, x1, y1) != (c.x0, c.y0, c.x1, c.y1) && leaning_sharp(clean, w, (x0, y0, x1, y1), sp) {
                return Some(Sign { x0, x1, center: (y0 + y1) as f32 / 2.0, kind: "#", half: 0 });
            }
        }
    }
    None
}

/// Rachas de tinta de la fila `y` entre `xa` y `xb`: (inicio, fin).
fn runs_in_row(img: &[u8], w: usize, y: usize, xa: usize, xb: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for x in (xa..=xb).filter(|&x| img[y * w + x] == 1) {
        match out.last_mut() {
            Some(r) if r.1 + 1 == x => r.1 = x,
            _ => out.push((x, x)),
        }
    }
    out
}

/// Los ♯ altos de la letra manuscrita que tocan con el pie la barra de su grupo: se borra la barra y se miran los trozos.
fn sharps_on_beam(clean: &[u8], w: usize, c: &Comp, sp: f32, out: &mut Vec<Sign>) {
    let (pw, ph) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
    if (pw as f32) < 1.6 * sp || (ph as f32) < 3.8 * sp || ph as f32 > 9.0 * sp {
        return;
    }
    let mut img = vec![0u8; pw * ph];
    for y in 0..ph {
        let row = &clean[(c.y0 + y) * w + c.x0..=(c.y0 + y) * w + c.x1];
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] == 1 && (run.len() as f32) < 1.5 * sp {
                img[y * pw + x..y * pw + x + run.len()].fill(1);
            }
            x += run.len();
        }
    }
    for p in components(&img, pw, ph) {
        // (del borde inclinado de la barra pueden quedar unos píxeles en el pie)
        let sharp = (0..=(0.3 * sp) as usize).find(|&k| p.y1 > p.y0 + k && leaning_sharp(&img, pw, (p.x0, p.y0, p.x1, p.y1 - k), sp));
        if let Some(k) = sharp.filter(|&k| (p.y1 - p.y0 - k) as f32 >= 3.6 * sp) {
            out.push(Sign { x0: c.x0 + p.x0, x1: c.x0 + p.x1, center: (2 * c.y0 + p.y0 + p.y1 - k) as f32 / 2.0, kind: "#", half: 0 });
        }
    }
}

/// Los ♯ de una octava en letra manuscrita: son tan altos que el palo derecho del de abajo sube junto al izquierdo del de arriba.
fn stacked_sharps(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32, out: &mut Vec<Sign>) {
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    for tall in (3.5 * sp) as usize..=(4.4 * sp) as usize {
        if tall >= ph {
            return;
        }
        // la franja común: a la izquierda es del de arriba y a la derecha, del de abajo
        let from = ph - tall;
        let part = |upper: bool| -> Option<Sign> {
            let ink = |x: usize, y: usize| clean[(y0 + y) * w + x0 + x] == 1;
            let mut img = vec![0u8; pw * ph];
            for y in if upper { 0..tall } else { from..ph } {
                let mut xs: Vec<usize> = (0..pw).filter(|&x| ink(x, y)).collect();
                if (from..tall).contains(&y) {
                    // (y el derecho del de arriba baja un poco entre los dos: cuenta sólo el trazo de fuera)
                    if !upper { xs.reverse(); }
                    let outer = xs.iter().zip(xs.iter().skip(1)).take_while(|(a, b)| a.abs_diff(**b) == 1).count() + 1;
                    xs.truncate(outer);
                    xs.retain(|&x| (x < pw / 2) == upper);
                }
                for x in xs { img[y * pw + x] = 1; }
            }
            let b = trim(&img, pw, (0, 0, pw - 1, ph - 1))?;
            leaning_sharp(&img, pw, b, sp).then_some(Sign { x0: x0 + b.0, x1: x0 + b.2, center: y0 as f32 + (b.1 + b.3) as f32 / 2.0, kind: "#", half: 0 })
        };
        if let (Some(p), Some(q)) = (part(true), part(false)) {
            out.extend([p, q]);
            return;
        }
    }
}

/// Signos que toca o cruza una ligadura de expresión: se sigue su trazo de lado a lado del signo y se borra donde no hay
/// nada más.
fn signs_on_slur(clean: &[u8], w: usize, c: &Comp, sp: f32, out: &mut Vec<Sign>) {
    let runs: Vec<Vec<(usize, usize)>> = (c.x0..=c.x1).map(|x| runs_in(clean, w, x, c.y0, c.y1)).collect();
    let thin = 0.45 * sp;
    let slur = |k: usize| runs[k].len() == 1 && ((runs[k][0].1 - runs[k][0].0 + 1) as f32) < thin;
    let n = runs.len();
    let mut k = 0;
    while k < n {
        if slur(k) {
            k += 1;
            continue;
        }
        let a = k;
        while k < n && !slur(k) { k += 1; }
        let b = k - 1;
        let wide = (b - a + 1) as f32;
        // (el arranque de la ligadura puede ensanchar un poco el bulto)
        if !(0.5 * sp..=1.9 * sp).contains(&wide) {
            continue;
        }
        let (m, pw, ph) = (2, b - a + 5, c.y1 - c.y0 + 1);
        let mut img = vec![0u8; pw * ph];
        for q in a..=b {
            for &(p, r) in &runs[q] {
                (p..=r).for_each(|y| img[(y - c.y0) * pw + q - a + m] = 1);
            }
        }
        // la ligadura a los dos lados (o a uno solo, si acaba en el signo) y su inclinación
        let side = |at: Option<usize>, dir: isize| -> Option<(f32, f32, f32)> {
            let q = at?;
            let e = q.checked_add_signed(dir * 3).filter(|&e| e < n && slur(e))?;
            let mid = |q: usize| (runs[q][0].0 + runs[q][0].1) as f32 / 2.0;
            Some((mid(q), (mid(q) - mid(e)) / 3.0, (runs[q][0].1 - runs[q][0].0 + 1) as f32))
        };
        let (l, r) = (side(a.checked_sub(1).filter(|&q| slur(q)), -1), side(Some(b + 1).filter(|&q| q < n && slur(q)), 1));
        if l.is_none() && r.is_none() {
            continue;
        }
        for q in a..=b {
            let (dl, dr) = ((q + 1 - a) as f32, (b + 1 - q) as f32);
            let (y, t) = match (l, r) {
                (Some(l), Some(r)) => ((l.0 * dr + r.0 * dl) / (dl + dr), l.2.max(r.2)),
                (Some(l), None) => (l.0 + l.1 * dl, l.2),
                (None, Some(r)) => (r.0 + r.1 * dr, r.2),
                _ => continue,
            };
            for &(p, e) in &runs[q] {
                if (e - p + 1) as f32 <= t + 2.0 && ((p + e) as f32 / 2.0 - y).abs() <= 0.3 * sp + 1.0 {
                    (p..=e).for_each(|y| img[(y - c.y0) * pw + q - a + m] = 0);
                }
            }
        }
        // (lo que queda suelto no cuenta)
        let Some(big) = components(&img, pw, ph).into_iter().max_by_key(|c| c.area) else { continue };
        let mut found = Vec::new();
        if split_signs(&img, pw, (big.x0, big.y0, big.x1, big.y1), sp, 1, &mut found) {
            let (dx, dy) = (c.x0 + a, c.y0 as f32);
            out.extend(found.into_iter().map(|g| Sign { x0: g.x0 + dx - m, x1: g.x1 + dx - m, center: g.center + dy, ..g }));
        }
    }
}

/// El signo de una caja en la que asoman además restos de otra cosa (un trozo de plica, de línea): sólo su mancha mayor.
fn main_sign(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32) -> Option<Sign> {
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    if (pw as f32) < 0.5 * sp || (ph as f32) < 1.8 * sp {
        return None;
    }
    let img: Vec<u8> = (y0..=y1).flat_map(|y| clean[y * w + x0..=y * w + x1].iter().copied()).collect();
    let all = components(&img, pw, ph);
    let big = all.iter().max_by_key(|c| c.area)?;
    // (la caja puede rozar la mancha de al lado: casi toda la tinta tiene que ser suya)
    if all.len() < 2 || big.area * 10 < all.iter().map(|c| c.area).sum::<usize>() * 7 {
        return None;
    }
    let g = read_sign(&img, pw, (big.x0, big.y0, big.x1, big.y1), sp)?;
    Some(Sign { x0: g.x0 + x0, x1: g.x1 + x0, center: g.center + y0 as f32, ..g })
}

/// Signos de una mancha. Dos signos de un acorde que se rozan forman una sola: se busca el corte que deja un signo a cada lado.
fn split_signs(clean: &[u8], w: usize, b: (usize, usize, usize, usize), sp: f32, depth: usize, out: &mut Vec<Sign>) -> bool {
    if depth == 0 {
        if let Some(g) = bracketed_sign(clean, w, b, sp) {
            out.push(g);
            return true;
        }
        let apart = signs_in_brackets(clean, w, b, sp);
        if !apart.is_empty() {
            // (y lo que quede a un lado, el signo de otra nota)
            let (l, r) = apart.iter().fold((b.2, b.0), |(l, r), g| (l.min(g.x0), r.max(g.x1)));
            out.extend(apart);
            for (xa, xb) in [(b.0, l.saturating_sub(1)), (r + 1, b.2)] {
                if xb as f32 - xa as f32 >= 0.5 * sp {
                    if let Some(t) = trim(clean, w, (xa, b.1, xb, b.3)) {
                        split_signs(clean, w, t, sp, 1, out);
                    }
                }
            }
            return true;
        }
    }
    if let Some(g) = read_sign(clean, w, b, sp).or_else(|| if depth > 0 { main_sign(clean, w, b, sp) } else { None }) {
        out.push(g);
        return true;
    }
    let (x0, y0, x1, y1) = b;
    let (cw, ch) = ((x1 - x0 + 1) as f32 / sp, (y1 - y0 + 1) as f32 / sp);
    if depth == 2 || cw > 3.4 || !(1.8..=9.0).contains(&ch) || (cw < 1.5 && ch < 3.6) {
        return false;
    }
    let half = (0.5 * sp) as usize;
    let tall = (1.8 * sp) as usize;
    let sides = (x0 + half..(x1 + 1).saturating_sub(half)).map(|x| ((x0, y0, x, y1), (x + 1, y0, x1, y1)));
    let stacked = (y0 + tall..(y1 + 1).saturating_sub(tall)).map(|y| ((x0, y0, x1, y), (x0, y + 1, x1, y1)));
    for (p, q) in sides.chain(stacked) {
        let (Some(p), Some(q)) = (trim(clean, w, p), trim(clean, w, q)) else { continue };
        let mut both = Vec::new();
        // (medio ♯ o medio ♮ se parece a un ♭: el corte no puede atravesar su panza)
        let sliced = |g: &Sign| g.kind == "b" && g.x1 < x1 && (y0..=y1).filter(|&y| clean[y * w + g.x1] == 1 && clean[y * w + g.x1 + 1] == 1).count() >= 3;
        // (uno encima de otro, los dos están enteros: el pie de un ♮ manuscrito también parece un ♭, muy bajo)
        if q.1 > p.3 && ((p.3 - p.1 + 1).min(q.3 - q.1 + 1) as f32) < 2.25 * sp {
            continue;
        }
        if split_signs(clean, w, p, sp, 2, &mut both) && split_signs(clean, w, q, sp, depth + 1, &mut both) && !both.iter().any(sliced) {
            out.append(&mut both);
            return true;
        }
    }
    false
}

/// ¿Es un paréntesis? Un arco alto y estrecho: las puntas quedan a un lado y el centro al otro.
fn bracket_arc(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32, open: bool, traced: bool) -> bool {
    let (cw, ch) = ((x1 - x0 + 1) as f32 / sp, (y1 - y0 + 1) as f32 / sp);
    if !(0.25..=1.0).contains(&cw) || !(1.5..=3.4).contains(&ch) {
        return false;
    }
    // (sólo el trazo de fuera: por dentro puede asomar el signo. Se sigue desde el centro, porque en las puntas puede asomar otra cosa,
    // como la plica de la nota)
    let n = y1 - y0 + 1;
    let mut path: Vec<Option<f32>> = vec![None; n];
    let runs = |y: usize| runs_in_row(clean, w, y, x0, x1).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 <= 0.45 * sp).map(|r| (r.0 + r.1) as f32 / 2.0).collect::<Vec<f32>>();
    let start = |y: usize| if open { runs(y).into_iter().next() } else { runs(y).pop() };
    let Some(from) = (0..n / 5).flat_map(|k| [n / 2 + k, n / 2 - k]).find(|&k| start(y0 + k).is_some()) else { return false };
    for dir in [1isize, -1] {
        let mut last = start(y0 + from);
        let mut k = from as isize;
        while (0..n as isize).contains(&k) {
            let found = runs(y0 + k as usize).into_iter().filter(|x| last.is_some_and(|l| (x - l).abs() <= 0.18 * sp)).min_by(|a, b| (a - last.unwrap_or(*a)).abs().total_cmp(&(b - last.unwrap_or(*b)).abs()));
            path[k as usize] = found;
            last = found.or(last);
            k += dir;
        }
    }
    // (o fila a fila, si el trazo está cortado)
    let outer: Vec<Option<f32>> = (0..n)
        .map(|k| {
            let at = |x: usize| clean[(y0 + k) * w + if open { x0 + x } else { x1 - x }] == 1;
            let near = (0..=x1 - x0).find(|&x| at(x))?;
            let long = (near..=x1 - x0).take_while(|&x| at(x)).count();
            let mid = (near + near + long - 1) as f32 / 2.0;
            (long as f32 <= 0.45 * sp).then_some(if open { x0 as f32 + mid } else { x1 as f32 - mid })
        })
        .collect();
    let side = if open { 1.0 } else { -1.0 };
    [path, outer].iter().skip(!traced as usize).any(|path| {
        let at = |from: f32, to: f32| -> Option<f32> {
            let h = (n - 1) as f32;
            let v: Vec<f32> = ((from * h) as usize..=(to * h) as usize).filter_map(|k| path[k]).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
        };
        let (Some(top), Some(mid), Some(foot)) = (at(0.0, 0.12), at(0.35, 0.65), at(0.88, 1.0)) else { return false };
        side * (top - mid) >= 0.12 * sp && side * (foot - mid) >= 0.12 * sp
    })
}

/// Los signos entre paréntesis de una mancha en la que sólo los unen restos de las líneas del pentagrama: sin esos restos, cada uno
/// queda suelto entre sus dos arcos. También dos o tres de un acorde, uno encima de otro.
fn signs_in_brackets(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32) -> Vec<Sign> {
    let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
    if !(1.45..=3.6).contains(&(pw as f32 / sp)) || (ph as f32) < 2.0 * sp {
        return Vec::new();
    }
    let mut img: Vec<u8> = (y0..=y1).flat_map(|y| clean[y * w + x0..=y * w + x1].iter().copied()).collect();
    let thin = (0.16 * sp).max(1.0) as usize;
    for x in 0..pw {
        for r in runs_in(&img.clone(), pw, x, 0, ph - 1) {
            if r.1 - r.0 < thin {
                (r.0..=r.1).for_each(|y| img[y * pw + x] = 0);
            }
        }
    }
    let mut signs = bracketed_comps(&img, pw, &components(&img, pw, ph), sp);
    signs.iter_mut().for_each(|g| (g.x0, g.x1, g.center) = (g.x0 + x0, g.x1 + x0, g.center + y0 as f32));
    signs
}

/// Los signos sueltos que tienen a cada lado un arco, también suelto. La caja incluye los paréntesis.
fn bracketed_comps(img: &[u8], w: usize, comps: &[Comp], sp: f32) -> Vec<Sign> {
    let all: Vec<&Comp> = comps.iter().filter(|c| (c.y1 - c.y0) as f32 >= 1.4 * sp && (c.y1 - c.y0) as f32 <= 4.8 * sp && ((c.x1 - c.x0) as f32) < 1.5 * sp).collect();
    let arc = |c: &Comp, open: bool| {
        let pw = c.x1 - c.x0 + 1;
        let only: Vec<u8> = (c.y0..=c.y1).flat_map(|y| img[y * w + c.x0..=y * w + c.x1].iter().copied()).collect();
        bracket_arc(&only, pw, (0, 0, pw - 1, c.y1 - c.y0), sp, open, true)
    };
    let middle = |c: &Comp| (c.y0 + c.y1) as f32 / 2.0;
    all.iter()
        .filter_map(|c| {
            let near = |o: &&&Comp| (middle(o) - middle(c)).abs() <= 0.5 * sp && (o.x1 as f32) > c.x0 as f32 - 1.2 * sp && (o.x0 as f32) < c.x1 as f32 + 1.2 * sp;
            let open = all.iter().filter(near).find(|o| o.x0 < c.x0 && o.x1 as f32 <= c.x0 as f32 + 0.35 * sp && arc(o, true))?;
            let shut = all.iter().filter(near).find(|o| o.x1 > c.x1 && o.x0 as f32 >= c.x1 as f32 - 0.35 * sp && arc(o, false))?;
            let g = read_sign(img, w, (c.x0, c.y0, c.x1, c.y1), sp)?;
            Some(Sign { x0: open.x0, x1: shut.x1, half: 0, ..g })
        })
        .collect()
}

/// Signos entre paréntesis de trazo inclinado: al borrar las líneas del pentagrama se parten. Se vuelven a unir donde hay tinta justo
/// por encima y por debajo de la línea. Lo segundo son todos los signos que así quedan enteros, con paréntesis o sin ellos.
fn signs_across_lines(bin: &[u8], clean: &[u8], w: usize, h: usize, staves: &[Staff], sp: f32) -> (Vec<Sign>, Vec<Sign>) {
    let mut img = clean.to_vec();
    for s in staves {
        let half = ((s.line_px / 2.0).ceil() as usize + 1).min((0.25 * s.sp) as usize);
        let (xa, xb) = (s.x0.max(1.0) as usize, (s.x1 as usize).min(w - 2));
        for k in 0..5 {
            for x in xa..=xb {
                let yc = (s.top + k as f32 * s.sp + s.slope * (x as f32 - s.x0)).round() as usize;
                if yc < half + 2 || yc + half + 2 >= h {
                    continue;
                }
                let side = |y: usize| (x - 1..=x + 1).any(|q| clean[y * w + q] == 1);
                if side(yc - half - 1) && side(yc + half + 1) {
                    (yc - half..=yc + half).filter(|&y| bin[y * w + x] == 1).for_each(|y| img[y * w + x] = 1);
                }
            }
        }
    }
    let thin = (0.16 * sp).max(1.0) as usize;
    let whole = img.clone();
    for x in 0..w {
        for r in runs_in(&whole, w, x, 0, h - 1) {
            if r.1 - r.0 < thin {
                (r.0..=r.1).for_each(|y| img[y * w + x] = 0);
            }
        }
    }
    let comps = components(&img, w, h);
    let mut signs = bracketed_comps(&img, w, &comps, sp);
    // (o con uno de los dos paréntesis pegado al signo)
    let mut fused: Vec<Sign> = comps
        .iter()
        .filter(|c| (1.1..=2.7).contains(&((c.x1 - c.x0 + 1) as f32 / sp)) && (2.0..=4.7).contains(&((c.y1 - c.y0 + 1) as f32 / sp)))
        .filter_map(|c| bracketed_sign(&img, w, (c.x0, c.y0, c.x1, c.y1), sp))
        .collect();
    widen_to_brackets(&mut fused, &comps, &img, w, sp);
    signs.extend(fused.into_iter().filter(|g| g.half == 0));
    // (y el signo pegado a uno de ellos, el de otra nota del acorde)
    let next: Vec<Sign> = comps
        .iter()
        .filter(|c| signs.iter().any(|g| (c.x0 as f32 - g.x1 as f32).abs() <= 0.6 * sp && (g.center - (c.y0 + c.y1) as f32 / 2.0).abs() <= 2.5 * sp))
        .filter_map(|c| read_sign(&img, w, (c.x0, c.y0, c.x1, c.y1), sp))
        .collect();
    signs.extend(next);
    let whole = comps.iter().filter(|c| (c.y1 - c.y0) as f32 >= 1.8 * sp).filter_map(|c| {
        let g = read_sign(&img, w, (c.x0, c.y0, c.x1, c.y1), sp)?;
        // (más bajo es el silencio de semicorchea de una letra manuscrita)
        (g.kind != "#" || (c.y1 - c.y0 + 1) as f32 >= 2.65 * sp).then_some(g)
    }).collect();
    (signs, whole)
}

/// Signo y sus dos paréntesis fundidos en una mancha por una línea del pentagrama: la caja del signo, sin ellos.
fn bracketed_sign(clean: &[u8], w: usize, at: (usize, usize, usize, usize), sp: f32) -> Option<Sign> {
    // (si así sólo se reconoce uno de los dos paréntesis, y sin mirarlos aparte salen los dos, vale lo segundo)
    let best = bracketed_sign_with(clean, w, at, sp, true);
    if best.as_ref().is_some_and(|g| g.half == 0) {
        return best;
    }
    bracketed_sign_with(clean, w, at, sp, false).filter(|g| best.is_none() || g.half == 0).or(best)
}

/// `alone`: cada paréntesis se mira también él solo, sin lo demás que haya en su caja (la punta de una ligadura o de una plica).
fn bracketed_sign_with(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32, alone: bool) -> Option<Sign> {
    let cw = (x1 - x0 + 1) as f32 / sp;
    if !(1.1..=2.7).contains(&cw) {
        return None;
    }
    let widths = || (0.3 * sp) as usize..=(0.6 * sp) as usize;
    let edge = |a: usize, b: usize, open: bool| {
        let own = || {
            let pw = b - a + 1;
            let img: Vec<u8> = (y0..=y1).flat_map(|y| clean[y * w + a..=y * w + b].iter().copied()).collect();
            let all = components(&img, pw, y1 - y0 + 1);
            let c = all.iter().max_by_key(|c| c.y1 - c.y0)?;
            let mut only = vec![0u8; img.len()];
            (c.y0..=c.y1).for_each(|y| only[y * pw + c.x0..=y * pw + c.x1].copy_from_slice(&img[y * pw + c.x0..=y * pw + c.x1]));
            Some(bracket_arc(&only, pw, (c.x0, c.y0, c.x1, c.y1), sp, open, true))
        };
        trim(clean, w, (a, y0, b, y1)).is_some_and(|b| bracket_arc(clean, w, b, sp, open, alone)) || alone && own() == Some(true)
    };
    let (a, b) = (widths().find(|&k| edge(x0, x0 + k, true)), widths().find(|&k| edge(x1 - k, x1, false)));
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) if cw >= 1.45 => (a, b),
        // (sólo se ha fundido uno de los dos)
        (Some(a), None) if cw <= 2.1 => (a, 0),
        (None, Some(b)) if cw <= 2.1 => (0, b),
        _ => return None,
    };
    // (cuanto más se recorta menos queda del paréntesis, que baja más que un bemol)
    let cut = |c: usize, k: usize| if c > 0 { c + k } else { 0 };
    // (del paréntesis que no se ha fundido del todo pueden quedar las puntas)
    let mut g = (0..=(0.15 * sp) as usize).find_map(|tip| {
        let (la, rb) = (if a == 0 { tip } else { 0 }, if b == 0 { tip } else { 0 });
        (0..=(0.35 * sp) as usize).rev().find_map(|k| read_sign(clean, w, trim(clean, w, (x0 + cut(a, k) + la, y0, x1 - cut(b, k) - rb, y1))?, sp))
    })?;
    (g.x0, g.x1) = (x0, x1);
    g.half = if a > 0 && b > 0 { 0 } else if a > 0 { 1 } else { -1 };
    Some(g)
}

/// Un signo entre paréntesis ocupa también los paréntesis: así toca a su nota, y el de cerrar no se lee como un bemol.
fn widen_to_brackets(signs: &mut Vec<Sign>, comps: &[Comp], clean: &[u8], w: usize, sp: f32) {
    let arc = |c: &Comp, open: bool| bracket_arc(clean, w, (c.x0, c.y0, c.x1, c.y1), sp, open, true);
    for g in signs.iter_mut() {
        let near = |c: &&Comp| ((c.y0 + c.y1) as f32 / 2.0 - g.center).abs() <= 0.6 * sp;
        let close = |a: usize, b: usize| (-0.3 * sp..=0.5 * sp).contains(&(b as f32 - a as f32));
        let open = comps.iter().filter(near).find(|c| close(c.x1, g.x0) && arc(c, true)).map(|c| c.x0);
        let shut = comps.iter().filter(near).find(|c| close(g.x1, c.x0) && arc(c, false)).map(|c| c.x1);
        if let (Some(a), Some(b)) = (open.or((g.half == 1).then_some(g.x0)), shut.or((g.half == -1).then_some(g.x1))) {
            (g.x0, g.x1, g.half) = (a, b, 0);
        }
    }
    // (el corchete de una corchea y su plica se parecen a un ♭ con un paréntesis)
    signs.retain(|g| g.half == 0 || g.kind != "b");
}

/// Caja de la tinta que hay dentro de otra caja.
fn trim(img: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> Option<(usize, usize, usize, usize)> {
    let col = |x: usize| (y0..=y1).any(|y| img[y * w + x] == 1);
    let row = |y: usize| img[y * w + x0..=y * w + x1].contains(&1);
    Some(((x0..=x1).find(|&x| col(x))?, (y0..=y1).find(|&y| row(y))?, (x0..=x1).rev().find(|&x| col(x))?, (y0..=y1).rev().find(|&y| row(y))?))
}

/// Lee una mancha suelta como ♯, ♭ o ♮ por sus trazos verticales.
fn read_sign(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32) -> Option<Sign> {
    let (cw, ch) = ((x1 - x0 + 1) as f32 / sp, (y1 - y0 + 1) as f32 / sp);
    if !(0.5..=1.4).contains(&cw) || !(1.8..=4.7).contains(&ch) {
        return None;
    }
    // trazos verticales: (columna, inicio, fin), juntando las columnas seguidas
    let mut strokes: Vec<(usize, usize, usize, usize)> = Vec::new();
    for x in x0..=x1 {
        let (mut best, mut start, mut last) = ((0usize, 0usize), None, 0usize);
        for y in y0..=y1 {
            if clean[y * w + x] == 0 {
                continue;
            }
            // (se toleran huecos de 2 px: los deja una línea del pentagrama al borrarla)
            let s = match start {
                Some(s) if y - last <= 3 => s,
                _ => y,
            };
            (start, last) = (Some(s), y);
            if y + 1 - s > best.1.saturating_sub(best.0) {
                best = (s, y + 1);
            }
        }
        let len = best.1 - best.0;
        if (len as f32) < 1.3 * sp {
            continue;
        }
        match strokes.last_mut() {
            Some(t) if t.1 + 1 == x => {
                t.1 = x;
                (t.2, t.3) = (t.2.min(best.0), t.3.max(best.1));
            }
            _ => strokes.push((x, x, best.0, best.1)),
        }
    }
    if ch > 3.6 && leaning_sharp(clean, w, (x0, y0, x1, y1), sp) {
        return Some(Sign { x0, x1, center: (y0 + y1) as f32 / 2.0, kind: "#", half: 0 });
    }
    let thin = |t: &(usize, usize, usize, usize)| (t.1 - t.0 + 1) as f32 <= 0.4 * sp;
    let (top_y, bottom) = (y0 as f32, y1 as f32);
    // al pie de un ♯ sólo llegan sus trazos; si hay más tinta es la cabeza de una nota de adorno
    let foot = {
        let rows = y1 + 1 - (0.3 * sp) as usize..=y1;
        let ink: usize = rows.clone().map(|y| clean[y * w + x0..=y * w + x1].iter().filter(|&&p| p == 1).count()).sum();
        ink as f32 > 0.45 * (rows.count() * (x1 - x0 + 1)) as f32
    };
    // (la panza de un ♭ grande también es un trazo largo: empieza más abajo que el palo y acaba antes)
    if let [t, u] = strokes[..] {
        if u.2 as f32 - t.2 as f32 >= 0.8 * sp && t.3 as f32 - u.3 as f32 >= 0.3 * sp {
            strokes.pop();
        }
    }
    let (kind, center) = match strokes[..] {
        // ♭: un trazo a la izquierda y la panza abajo, a su derecha
        [t] if thin(&t) && cw >= 0.55 && (t.0 - x0) as f32 <= 0.2 * sp && (x1 - t.1) as f32 >= 0.35 * sp => {
            // (arriba puede quedar un resto de línea junto al palo: la panza se sigue desde abajo)
            let right = |y: usize| (t.1 + 1 + (0.25 * sp) as usize..=x1).any(|x| clean[y * w + x] == 1);
            let low = (y0..=y1).rev().find(|&y| right(y))?;
            let gap = (0.25 * sp) as usize + 1;
            let mut top = low;
            while let Some(k) = (1..=gap).find(|&k| top >= y0 + k && right(top - k)) { top -= k; }
            let top = top as f32;
            // la panza ocupa la mitad de abajo; un corchete o una cabeza de adorno no
            // (en una letra manuscrita es más grande y la panza baja en punta: el centro es el de la panza)
            let large = (1.6 * sp..=2.2 * sp).contains(&(bottom - top)) && bottom - top <= 0.68 * (bottom - top_y);
            if !(0.85 * sp..=1.6 * sp).contains(&(bottom - top)) && !large || bottom - (t.3 as f32) > 0.35 * sp || top - top_y < 0.7 * sp {
                return None;
            }
            ("b", if large { (top + bottom) / 2.0 } else { bottom - 0.55 * sp })
        }
        [a, b] if thin(&a) && thin(&b) && (0.3 * sp..=0.9 * sp).contains(&((b.0 - a.0) as f32)) => {
            let mid = (top_y + bottom) / 2.0;
            let (dt, db) = (b.2 as f32 - a.2 as f32, b.3 as f32 - a.3 as f32);
            // (un resto de línea o un paréntesis pueden alargar un palo por una punta)
            if dt.min(db) >= 0.5 * sp || dt.min(db) >= 0.42 * sp && dt.max(db) >= 0.6 * sp {
                // (el travesaño de abajo une los dos palos; el corchete de la nota de antes sólo toca su plica por arriba)
                let rows = a.3.saturating_sub((0.7 * sp) as usize).max(y0)..=(a.3 + (0.15 * sp) as usize).min(y1);
                let cross = (a.1 + 1..b.0).filter(|&x| rows.clone().any(|y| clean[y * w + x] == 1)).count();
                // (o el de arriba, si al otro se lo ha llevado una ligadura)
                let full = (b.2.max(y0)..=(b.2 + (0.6 * sp) as usize).min(y1)).any(|y| (a.1 + 1..b.0).all(|x| clean[y * w + x] == 1));
                // (el corchete grande de la letra manuscrita también, pero al final se dobla hacia dentro)
                let full = full && bottom + 1.0 - b.3 as f32 <= 0.2 * sp;
                if !full && cross * 10 < (b.0 - a.1).saturating_sub(1) * 7 {
                    return None;
                }
                ("n", mid)
            } else if dt.abs() <= 0.45 * sp && db.abs() <= 0.45 * sp && cw >= 0.75 && !foot {
                ("#", mid)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    // (así de altos sólo son los de una letra manuscrita: el ♯ ya se ha visto arriba y el ♮ tiene los palos muy escalonados)
    let whole = matches!(strokes[..], [a, b] if a.2 as f32 - top_y <= 0.15 * sp && bottom + 1.0 - b.3 as f32 <= 0.15 * sp);
    (ch <= 3.6 || kind == "n" && cw <= 1.0 && whole).then_some(Sign { x0, x1, center, kind, half: 0 })
}

/// ♯ de una letra manuscrita (MuseJazz): alto, con los dos palos inclinados y escalonados (el derecho, más arriba) y dos barras gruesas.
fn leaning_sharp(clean: &[u8], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), sp: f32) -> bool {
    let (cw, n) = (x1 - x0 + 1, y1 - y0 + 1);
    if !(0.85 * sp..=1.4 * sp).contains(&(cw as f32)) || (n as f32) < 3.3 * sp {
        return false;
    }
    let rows: Vec<Vec<(usize, usize)>> = (y0..=y1).map(|y| {
        let mut r: Vec<(usize, usize)> = Vec::new();
        for x in (x0..=x1).filter(|&x| clean[y * w + x] == 1) {
            match r.last_mut() {
                Some(q) if q.1 + 1 == x => q.1 = x,
                _ => r.push((x, x)),
            }
        }
        r
    }).collect();
    let mid = (x0 + x1) as f32 / 2.0;
    let thin = |q: &(usize, usize)| (q.1 - q.0 + 1) as f32 <= 0.3 * sp;
    let pole = |r: &Vec<(usize, usize)>, right: bool| r.len() == 1 && thin(&r[0]) && ((r[0].0 + r[0].1) as f32 / 2.0 > mid) == right;
    // arriba sólo el palo derecho y abajo, sólo el izquierdo
    let edge = (0.3 * sp) as usize;
    if rows[1..edge].iter().filter(|r| pole(r, true)).count() + 1 < edge - 1 || rows[n - edge..n - 1].iter().filter(|r| pole(r, false)).count() + 1 < edge - 1 {
        return false;
    }
    let ink = |r: &Vec<(usize, usize)>| r.iter().map(|q| q.1 - q.0 + 1).max().unwrap_or(0) * 2 >= cw;
    let bands = rows.chunk_by(|a, b| ink(a) == ink(b)).filter(|g| ink(&g[0]) && g.len() as f32 >= 0.25 * sp).count();
    let pair = rows.iter().filter(|r| r.len() == 2 && r.iter().all(thin)).count();
    bands == 2 && pair as f32 >= 0.5 * sp
}

/// ¿Está vacío el espacio entre los dos palos que forman las columnas `xs`, desde `ya` hasta `yb`?
fn empty_poles(xs: impl Iterator<Item = usize>, clean: &[u8], w: usize, ya: usize, yb: usize, sp: f32) -> bool {
    let xs: Vec<usize> = xs.collect();
    let Some(k) = (1..xs.len()).find(|&k| xs[k] - xs[k - 1] > 1) else { return false };
    let (a, b) = (xs[k - 1] + 1, xs[k]);
    let crossed = (ya..=yb).filter(|&y| (a..b).all(|x| clean[y * w + x] == 1)).count();
    // (muy juntos se tocarían aunque no hubiera nada: ahí no se sabe)
    // (los de un ♯ entre paréntesis asoman por fuera del primer palo)
    let left = xs[0].saturating_sub(2);
    let outer = (ya..=yb).filter(|&y| clean[y * w + left] == 1).count();
    b - a >= 2 && (crossed.max(outer) as f32) < 0.2 * sp
}

/// Nota de cada signo. El signo toca casi al acorde, o a otro signo que ya es de ese acorde.
fn sign_owners(
    signs: &[Sign],
    staves: &[Staff],
    header_ends: &[Option<usize>],
    notes: &[Note],
    edges: &[(usize, usize)],
    note_boxes: &[(usize, f32)],
) -> Vec<Option<usize>> {
    // borde izquierdo y pentagrama del acorde al que está unido cada signo
    let mut chord: Vec<Option<(usize, usize)>> = signs
        .iter()
        .map(|g| {
            (0..notes.len())
                .filter(|&i| {
                    let (st, x0) = (&staves[notes[i].staff], edges[i].0);
                    let gap = (x0 as f32 - g.x1 as f32) / st.sp;
                    let header = header_ends[notes[i].staff].map_or(false, |hx| g.x0 <= hx);
                    let barred = st.barlines.iter().any(|&b| b > g.x1 as f32 && b < x0 as f32);
                    (-0.2..=0.9).contains(&gap) && !header && !barred && (note_boxes[i].1 - g.center).abs() <= 3.5 * st.sp
                })
                .min_by(|&a, &b| (note_boxes[a].1 - g.center).abs().total_cmp(&(note_boxes[b].1 - g.center).abs()))
                .map(|i| (edges[i].0, notes[i].staff))
        })
        .collect();
    loop {
        let next = (0..signs.len()).find_map(|k| {
            let g = &signs[k];
            let to = chord[k].is_none().then(|| {
                (0..signs.len()).find_map(|j| {
                    let (x0, si) = chord[j]?;
                    let sp = staves[si].sp;
                    let gap = signs[j].x0 as f32 - g.x1 as f32;
                    (g.x0 < signs[j].x0 && (-0.6 * sp..=0.5 * sp).contains(&gap) && (signs[j].center - g.center).abs() <= 4.0 * sp).then_some((x0, si))
                })
            })??;
            Some((k, to))
        });
        match next {
            Some((k, to)) => chord[k] = Some(to),
            None => break,
        }
    }
    signs
        .iter()
        .zip(chord)
        .map(|(g, c)| {
            let (x0, si) = c?;
            let sp = staves[si].sp;
            let dy = |i: usize| (notes[i].y - g.center).abs();
            (0..notes.len())
                .filter(|&i| notes[i].staff == si && edges[i].0.abs_diff(x0) as f32 <= 1.4 * sp && edges[i].0 > g.x0 && dy(i) <= 0.4 * sp)
                .min_by(|&a, &b| dy(a).total_cmp(&dy(b)))
        })
        .collect()
}

/// ¿Es el hueco entre la plica y el corchete de una corchea que toca la barra de compás? Tiene la plica pegada a la
/// izquierda y, a la derecha, un trazo que cruza el pentagrama entero.
fn flag_at_barline(bin: &[u8], w: usize, h: usize, staves: &[Staff], hh: &Hollow, sp: f32) -> bool {
    let Some(s) = staff_of(staves, hh.cx, hh.cy).map(|i| &staves[i]) else { return false };
    let near = (0.35 * sp) as usize;
    // (la barra empieza y acaba en un pentagrama; la plica de un acorde, en cualquier sitio)
    let bar = |x: usize| {
        let (mut a, mut b) = (s.top as usize, s.top as usize);
        while a > 0 && bin[(a - 1) * w + x] == 1 { a -= 1; }
        while b + 1 < h && bin[(b + 1) * w + x] == 1 { b += 1; }
        [a, b].iter().all(|&y| staves.iter().any(|t| (y as f32 - t.top).abs().min((y as f32 - t.bottom).abs()) <= 0.25 * sp))
    };
    let full = |x: usize, y0: f32, y1: f32| x < w && (y0.max(0.0) as usize..=(y1 as usize).min(h - 1)).all(|y| bin[y * w + x] == 1);
    hh.cy > s.top
        && hh.cy < s.bottom
        // (el contorno de una blanca de verdad la separa más de la barra)
        && (hh.x1.saturating_sub(3)..hh.x1).any(|x| full(x, s.top, s.bottom) && bar(x))
        && (hh.x0.saturating_sub(near)..=hh.x0).any(|x| full(x, hh.cy, hh.cy + 1.5 * sp) || full(x, hh.cy - 1.5 * sp, hh.cy))
}

/// ¿Es la panza de la letra de un acorde («B♭», «D7») encima del pentagrama? A su izquierda sube un palo recto de la altura
/// de una mayúscula: más corto que una plica y más alto que el borde de una cabeza.
fn chord_letter(bin: &[u8], w: usize, h: usize, hh: &Hollow, s: &Staff) -> bool {
    let sp = s.sp;
    if hh.cy > s.top - 0.4 * sp {
        return false;
    }
    let (ya, yb) = ((hh.cy - 3.0 * sp).max(0.0) as usize, ((hh.cy + 3.0 * sp) as usize).min(h - 1));
    // (en la imagen entera: al borrar las líneas adicionales, la plica de una blanca queda en trozos de ese tamaño)
    let (row, hole) = (hh.cy.round() as usize, hh.x0 + 1);
    // (el palo es recto: el borde de dos redondas en tercera va en curva)
    let straight = |x: usize, a: usize, b: usize| {
        let edge = |y: usize| (0..x).take_while(|&k| bin[y * w + x - k] == 1).count();
        let (lo, hi) = (a + 1..b).map(edge).fold((usize::MAX, 0), |(lo, hi), e| (lo.min(e), hi.max(e)));
        hi <= lo + 1 && hi as f32 <= 0.4 * sp
    };
    (hh.x0.saturating_sub((0.3 * sp) as usize)..=hh.x0).any(|x| {
        // (sin blanco entre el palo y el hueco: el de un becuadro va aparte)
        (x..hole).all(|q| bin[row * w + q] == 1) && runs_in(bin, w, x, ya, yb).iter().any(|&(a, b)| (a as f32) < hh.cy && b as f32 > hh.cy && (1.5 * sp..=2.3 * sp).contains(&((b - a + 1) as f32)) && straight(x, a, b))
    })
}

/// ¿Es el lazo de arriba de una clave de sol? El trazo al que pertenece es mucho más alto que una nota con su plica.
fn clef_loop(comps: &[Comp], hh: &Hollow, s: &Staff) -> bool {
    let sp = s.sp;
    if hh.cy > s.top + 0.6 * sp {
        return false;
    }
    comps.iter().any(|c| {
        let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
        (1.8 * sp..=3.4 * sp).contains(&cw) && (c.y0 as f32) < s.top - 0.4 * sp && c.y1 as f32 > s.bottom + 0.5 * sp
            && c.x0 < hh.x0 && c.x1 as f32 > hh.cx && c.y0 as f32 <= hh.cy
            && hh.cy < c.y0 as f32 + 0.3 * ch
            && hh.cx > (c.x0 + c.x1) as f32 / 2.0
    })
}

/// La clave de sol del principio de un pentagrama, también con ligaduras o líneas adicionales que la tocan: sobresale por
/// arriba y por abajo, y a la altura de la 2.ª línea sus rizos cortan casi todas las filas al menos tres veces.
fn opening_clef(clean: &[u8], w: usize, c: &Comp, s: &Staff) -> bool {
    let sp = s.sp;
    let (up, down) = ((c.y0 as f32 - s.top) / sp, (c.y1 as f32 - s.top) / sp);
    // (una ligadura que la toca alarga el trazo por la derecha)
    let x1 = c.x1.min(c.x0 + (3.2 * sp) as usize);
    if !(2.0..=3.6).contains(&((x1 - c.x0 + 1) as f32 / sp)) || !(-0.5..=2.5).contains(&((c.x0 as f32 - s.x0) / sp)) || !(-4.3..=-0.4).contains(&up) || !(4.4..=6.6).contains(&down) {
        return false;
    }
    let rows: Vec<usize> = ((s.top + 2.3 * sp) as usize..=(s.top + 3.3 * sp) as usize).collect();
    let cuts = |y: usize| (c.x0..=x1).filter(|&x| clean[y * w + x] == 1 && (x == c.x0 || clean[y * w + x - 1] == 0)).count();
    // (el palo se inclina: ninguna columna lleva una plica)
    let stem = (c.x0..=x1).any(|x| runs_in(clean, w, x, c.y0, c.y1).iter().any(|&(a, b)| (b - a + 1) as f32 >= 0.55 * (c.y1 - c.y0) as f32));
    !stem && rows.iter().filter(|&&y| cuts(y) >= 3).count() * 10 >= rows.len() * 7
}

/// ¿Es una clave, también la pequeña de un cambio a mitad de línea?
fn clef_like(clean: &[u8], w: usize, comps: &[Comp], c: &Comp, s: &Staff) -> bool {
    clef_kind(clean, w, comps, c, s).is_some()
}

/// La clave que hay en una mancha: ella entera o, si toca la cifra del compás que va delante, lo que queda a la derecha del corte.
fn clef_box(clean: &[u8], w: usize, comps: &[Comp], c: &Comp, s: &Staff) -> Option<Comp> {
    let cut = |x0: usize| -> Option<Comp> {
        let ys: Vec<usize> = (c.y0..=c.y1).filter(|&y| (x0..=c.x1).any(|x| clean[y * w + x] == 1)).collect();
        Some(Comp { x0, y0: *ys.first()?, x1: c.x1, y1: *ys.last()?, area: c.area, sx: c.sx, sy: c.sy, wide_scan: c.wide_scan })
    };
    if clef_like(clean, w, comps, c, s) {
        return cut(c.x0);
    }
    let sp = s.sp;
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    if !(3.2..=5.5).contains(&cw) || !(5.0..=9.0).contains(&ch) {
        return None;
    }
    (c.x0 + (1.2 * sp) as usize..=c.x1 - (1.7 * sp) as usize)
        .filter(|&x| (c.y0..=c.y1).filter(|&y| clean[y * w + x] == 1 && clean[y * w + x - 1] == 1).count() as f32 <= 0.95 * sp)
        .find_map(|x| cut(x).filter(|d| clef_like(clean, w, comps, d, s)))
}

/// Clave de sol o de fa, también la pequeña de un cambio a mitad de línea. Va siempre a la misma altura y no tiene plica.
fn clef_kind(clean: &[u8], w: usize, comps: &[Comp], c: &Comp, s: &Staff) -> Option<&'static str> {
    let sp = s.sp;
    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    let (up, down) = ((c.y0 as f32 - s.top) / sp, (c.y1 as f32 - s.top) / sp);
    let stem = |least: f32| (c.x0..=c.x1).any(|x| runs_in(clean, w, x, c.y0, c.y1).iter().any(|&(a, b)| (b - a + 1) as f32 >= least * sp));
    // (la de la letra manuscrita es más esbelta y más alta)
    let slim = (7.4..=9.0).contains(&ch) && (2.85..=4.0).contains(&(ch / cw));
    if (1.5..=3.4).contains(&cw) && ((2.2..=3.4).contains(&(ch / cw)) || slim) && ch >= 4.2 {
        // (dos notas de dos voces unidas acaban, por arriba o por abajo, en una plica sola y recta; una clave, en un rizo)
        let bare = |ya: usize, yb: usize| {
            let ends: Vec<(usize, usize)> = (ya..=yb).filter_map(|y| {
                let mut xs = (c.x0..=c.x1).filter(|&x| clean[y * w + x] == 1);
                xs.next().map(|a| (a, xs.last().unwrap_or(a)))
            }).collect();
            let (a, b) = ends.iter().fold((usize::MAX, 0), |m, e| (m.0.min(e.0), m.1.max(e.1)));
            !ends.is_empty() && (b - a + 1) as f32 <= 0.3 * sp
        };
        let end = (0.9 * sp) as usize;
        if bare(c.y0, c.y0 + end) || bare(c.y1 - end, c.y1) {
            return None;
        }
        // (su palo puede medir algo más que el límite, pero entonces se tienen que ver los rizos a la altura de la 2.ª línea:
        // una fila los corta al menos tres veces, y dos notas de dos voces unidas, no)
        let curls = |y: usize| (c.x0..=c.x1).filter(|&x| clean[y * w + x] == 1 && (x == c.x0 || clean[y * w + x - 1] == 0)).count() >= 3;
        let around = |a: f32, b: f32| (s.bottom - a * sp) as usize..=(s.bottom - b * sp) as usize;
        let looped = || around(1.6, 0.4).filter(|&y| curls(y)).count() as f32 >= 0.3 * sp;
        // (dos cabezas con su signo pegado: la plica de la voz de arriba es el borde derecho; el de una clave es una curva)
        let edge = (c.x1 - (0.2 * sp) as usize..=c.x1).any(|x| runs_in(clean, w, x, c.y0, c.y1).iter().any(|&(a, b)| (b - a + 1) as f32 >= 2.4 * sp));
        return (!edge && (if slim { -3.0 } else { -2.2 }..=0.6).contains(&up) && (4.4..=if slim { 6.5 } else { 6.2 }).contains(&down) && (!stem(2.4) || !stem(0.52 * ch) && looped())).then_some("treble");
    }
    if !(1.4..=3.2).contains(&cw) || !(2.0..=3.8).contains(&ch) || !(-0.3..=0.5).contains(&up) || stem(2.4) {
        return None;
    }
    // la de fa acaba en punta a la izquierda y lleva dos puntos, uno a cada lado de su línea
    let row = c.y1 - (0.15 * sp) as usize;
    let foot: Vec<usize> = (c.x0..=c.x1).filter(|&x| clean[row * w + x] == 1).collect();
    (foot.last().is_some_and(|&x| ((x - c.x0) as f32) < 0.6 * (c.x1 - c.x0) as f32) && bass_dots(comps, s, (c.x1 as f32 - 0.3 * sp, c.x1 as f32 + sp)).is_some()).then_some("bass")
}

/// Los dos puntos de una clave de fa, uno encima del otro y a los lados de la 4.ª línea, que empiezan entre las columnas
/// `xa` y `xb` (en algunas tipografías, encima de la barriga de la clave): su primera y su última columna.
fn bass_dots(comps: &[Comp], s: &Staff, span: (f32, f32)) -> Option<(usize, usize)> {
    dots_around(comps, s, span, 1.0)
}

/// Lo mismo a los lados de la línea que está `line` espacios por debajo de la de arriba (2: la clave de fa en 3.ª).
fn dots_around(comps: &[Comp], s: &Staff, (xa, xb): (f32, f32), line: f32) -> Option<(usize, usize)> {
    let sp = s.sp;
    let dots = |rel: std::ops::Range<f32>| {
        comps.iter().filter(move |d| {
            let (dw, dh) = ((d.x1 - d.x0 + 1) as f32 / sp, (d.y1 - d.y0 + 1) as f32 / sp);
            dw < 0.7 && dh < 0.7 && d.x0 as f32 > xa && (d.x0 as f32) < xb && rel.contains(&(((d.y0 + d.y1) as f32 / 2.0 - s.top) / sp))
        })
    };
    let low: Vec<&Comp> = dots(line + 0.05..line + 0.8).collect();
    dots(line - 0.8..line - 0.05).find_map(|a| low.iter().find(|b| a.x0.abs_diff(b.x0) as f32 <= 0.3 * sp).map(|b| (a.x0.min(b.x0), a.x1.max(b.x1))))
}

/// Clave de do que empieza entre las columnas `xa` y `xb`: (nombre, primera y última columna). Es un palo grueso y otro fino de
/// la misma altura, con dos rizos iguales a la derecha, uno a cada lado de la línea del do: la 3.ª (viola), la 4.ª (tenor) o las demás, de la música antigua.
fn c_clef(bin: &[u8], clean: &[u8], w: usize, h: usize, s: &Staff, (xa, xb): (usize, usize)) -> Option<(&'static str, usize, usize)> {
    let sp = s.sp;
    let (ya, yb) = ((s.top - 2.4 * sp).max(0.0) as usize, ((s.bottom + 2.4 * sp) as usize).min(h - 1));
    // el trozo de tinta más alto de una columna, si es un palo
    let pole = |x: usize| runs_in(bin, w, x, ya, yb).into_iter().max_by_key(|r| r.1 - r.0).filter(|r| (2.4..=4.6).contains(&((r.1 - r.0) as f32 / sp)));
    let alike = |a: (usize, usize), b: (usize, usize)| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) as f32 <= 0.25 * sp;
    // (lo que se mira a la derecha del palo grueso tiene que caber en la página)
    let xb = xb.min(w.saturating_sub((4.5 * sp) as usize + 8));
    let mut x = xa;
    while x < xb {
        let (x0, Some(p)) = (x, pole(x)) else { x += 1; continue };
        while x < xb && pole(x).is_some_and(|q| alike(p, q)) {
            x += 1;
        }
        let tall = (p.1 - p.0) as f32;
        if !(0.08..=0.2).contains(&((x - x0) as f32 / tall)) {
            continue;
        }
        let p = pole(x0 + (x - x0) / 2).unwrap_or(p);
        let middle = ((p.0 + p.1) as f32 / 2.0 - s.top) / sp;
        let kind = if (middle - 2.0).abs() <= 0.2 { "alto" } else if (middle - 1.0).abs() <= 0.2 { "tenor" } else if (middle - 3.0).abs() <= 0.2 { "mezzo" } else if (middle - 4.0).abs() <= 0.2 { "soprano" } else if middle.abs() <= 0.2 { "baritone" } else { continue };
        // el palo fino, después de un hueco
        let Some(t0) = (x + 1..x + (0.13 * tall) as usize + 2).find(|&t| pole(t).is_some_and(|q| alike(p, q))) else { continue };
        let Some(t1) = (t0..t0 + (0.12 * tall) as usize + 2).find(|&t| !pole(t).is_some_and(|q| alike(p, q))) else { continue };
        // el pico que une los rizos sale del palo fino, a media altura: detrás de la barra que abre una repetición hay un hueco,
        // y luego sus dos puntos y, a veces, las cifras del compás
        let (ma, mb) = ((s.top + (middle - 0.35) * sp) as usize, (s.top + (middle + 0.35) * sp) as usize);
        if (t1..=t1 + ((0.2 * sp) as usize).max(2)).any(|x| (ma..=mb).all(|y| clean[y * w + x] == 0)) {
            continue;
        }
        // los rizos: ocupan arriba y abajo lo mismo, y no salen del alto de los palos
        let end = t1 + (0.55 * tall) as usize;
        let ink = |x: usize, y: usize| y < h && clean[y * w + x] == 1;
        let half = (p.1 - p.0) / 2;
        let (mut both, mut any, mut low) = (0usize, 0usize, 0usize);
        for d in 1..=half {
            for x in t1 + (0.05 * tall) as usize..=t1 + (0.36 * tall) as usize {
                // (el eje puede caer entre dos filas, y quitar las líneas muerde un poco: vale con un píxel de más o de menos)
                let (a, b) = ((p.0 + half - d).max(1), p.0 + half + d);
                let near = |y: usize| (y - 1..=y + 1).any(|y| ink(x, y));
                let (i, j) = (ink(x, a), ink(x, b));
                any += (i || j) as usize;
                let pair = i && near(b) || j && near(a);
                both += pair as usize;
                low += (pair && 4 * d > 3 * half) as usize;
            }
        }
        if any as f32 >= 0.06 * tall * tall && 4 * both >= 3 * any && low as f32 >= 0.006 * tall * tall {
            let x1 = (t1..=end).filter(|&x| (p.0..=p.1).any(|y| ink(x, y))).max().unwrap_or(t1);
            return Some((kind, x0, x1));
        }
    }
    None
}

/// Cambios de clave a mitad de línea: (x donde acaba la clave, su nombre). Valen para lo que va a su derecha.
fn clef_changes(bin: &[u8], clean: &[u8], w: usize, h: usize, comps: &[Comp], s: &Staff) -> Vec<(f32, String)> {
    let sp = s.sp;
    let from = (s.x0 + 3.5 * sp).max(0.0) as usize;
    let to = (s.x1.max(0.0) as usize).min(w - 1);
    let mut found: Vec<(usize, &'static str)> = comps
        .iter()
        .filter(|c| c.x0 >= from && c.x1 <= to && (c.y0 as f32) < s.bottom && c.y1 as f32 > s.top)
        .filter_map(|c| clef_kind(clean, w, comps, c, s).map(|k| (c.x1, k)))
        .collect();
    let mut x = from;
    while let Some((k, _, x1)) = c_clef(bin, clean, w, h, s, (x, to)) {
        found.push((x1, k));
        x = x1 + 1;
    }
    found.sort();
    let mut now = s.clef.as_deref();
    let mut out = Vec::new();
    for (x, k) in found {
        if now != Some(k) {
            out.push((x as f32, k.to_string()));
            now = Some(k);
        }
    }
    out
}

/// Clave en vigor en el punto `x` de un pentagrama.
fn clef_at(s: &Staff, x: f32) -> Option<&str> {
    s.clefs.iter().rev().find(|c| c.0 < x).map(|c| c.1.as_str()).or(s.clef.as_deref())
}

/// Altura de cada signo de la armadura, en espacios desde la línea de arriba.
fn key_line(clef: Option<&str>, sharp: bool, k: usize) -> f32 {
    const SHARPS: [f32; 7] = [0.0, 1.5, -0.5, 1.0, 2.5, 0.5, 2.0];
    const FLATS: [f32; 7] = [2.0, 0.5, 2.5, 1.0, 3.0, 1.5, 3.5];
    // (en la de do en 4.ª los sostenidos empiezan abajo, para no salirse del pentagrama)
    const TENOR: [f32; 7] = [3.0, 1.0, 2.5, 0.5, 2.0, 0.0, 1.5];
    // (en las demás de do, cada una con su dibujo para que quepan en el pentagrama)
    const SOPRANO: [[f32; 7]; 2] = [[1.0, 3.0, 1.5, 3.5, 2.0, 4.0, 2.5], [2.5, 4.0, 2.0, 3.5, 1.5, 3.0, 1.0]];
    const MEZZO: [[f32; 7]; 2] = [[3.5, 2.0, 4.0, 2.5, 1.0, 3.0, 1.5], [1.5, 3.0, 1.0, 2.5, 0.5, 2.0, 0.0]];
    const BARITONE: [[f32; 7]; 2] = [[0.5, 2.5, 1.0, 3.0, 1.5, 3.5, 2.0], [2.0, 3.5, 1.5, 3.0, 1.0, 2.5, 0.5]];
    let down = match clef {
        Some("soprano") => return SOPRANO[sharp as usize][k],
        Some("mezzo") => return MEZZO[sharp as usize][k],
        Some("baritone") => return BARITONE[sharp as usize][k],
        Some("bass") => 1.0,
        Some("alto") => 0.5,
        Some("tenor") if sharp => return TENOR[k],
        Some("tenor") => -0.5,
        _ => 0.0,
    };
    down + if sharp { SHARPS[k] } else { FLATS[k] }
}

/// ¿Es una de las paredes del hueco el signo de arpegio? Es un trazo estrecho y alto que ondula, y la otra pared es de otro signo.
fn beside_arpeggio(comps: &[Comp], clean: &[u8], w: usize, hh: &Hollow, sp: f32) -> bool {
    comps.iter().any(|c| {
        let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
        let side = c.x0 <= hh.x1 + 1 && c.x1 + 1 >= hh.x1 && c.x0 as f32 > hh.cx || c.x0 <= hh.x0 + 1 && c.x1 + 1 >= hh.x0 && (c.x1 as f32) < hh.cx;
        if !side || !(0.4..=1.0).contains(&cw) || ch < 1.8 || c.y0 as f32 > hh.cy || (c.y1 as f32) < hh.cy {
            return false;
        }
        // el centro del trazo, fila a fila: cuántas veces cambia de sentido
        let (mut turns, mut dir, mut far) = (0, 0, None::<f32>);
        // (ninguna fila va de lado a lado, como en la plica de una blanca con el borde de su cabeza)
        let mut widest = 0;
        for y in c.y0..=c.y1 {
            let xs: Vec<usize> = (c.x0..=c.x1).filter(|&x| clean[y * w + x] == 1).collect();
            let (Some(a), Some(b)) = (xs.first(), xs.last()) else { continue };
            let x = (a + b) as f32 / 2.0;
            widest = widest.max(b - a + 1);
            let Some(f) = far else { far = Some(x); continue };
            let step = x - f;
            if step.abs() >= 0.15 * sp && step.signum() as i32 != dir {
                (turns, dir, far) = (turns + 1, step.signum() as i32, Some(x));
            } else if step * dir as f32 > 0.0 {
                far = Some(x);
            }
        }
        turns >= 6 && ch / turns as f32 <= 0.75 && widest as f32 <= 0.85 * (c.x1 - c.x0 + 1) as f32
    })
}

/// ¿El hueco queda entre un ♯ o un ♮ y la cabeza hueca que lleva, cerrado por una ligadura? Su pared izquierda es el palo del
/// signo, y al lado, a la misma altura, está la cabeza. `all`: (x, y, cuña) de todos los huecos.
fn after_sign(bin: &[u8], w: usize, h: usize, hh: &Hollow, all: &[(f32, f32, bool)], sp: f32) -> bool {
    let head = |o: &(f32, f32, bool)| !o.2 && (0.75 * sp..=1.7 * sp).contains(&(o.0 - hh.cx)) && (o.1 - hh.cy).abs() < 0.3 * sp;
    // (dos cabezas a la misma altura no caben tan juntas)
    let close = |o: &(f32, f32, bool)| (0.7 * sp..=0.92 * sp).contains(&(o.0 - hh.cx)) && (o.1 - hh.cy).abs() < 0.2 * sp;
    if !(hh.wedge && all.iter().any(head)) && !all.iter().any(close) {
        return false;
    }
    let y = (hh.cy.round() as usize).min(h - 1);
    let long = |x: usize| {
        let runs = runs_in(bin, w, x, (hh.cy - 3.0 * sp).max(0.0) as usize, ((hh.cy + 3.0 * sp) as usize).min(h - 1));
        runs.iter().any(|r| r.0 <= y && r.1 >= y && (1.6 * sp..=2.95 * sp).contains(&((r.1 - r.0 + 1) as f32)))
    };
    let wall = hh.x0 + 3;
    let near = |a: f32, b: f32| (wall.saturating_sub((b * sp) as usize)..=wall.saturating_sub((a * sp) as usize)).any(long);
    // (o es el palo de la izquierda, y el otro cruza el hueco)
    let across = near(0.0, 0.25) && ((wall as f32 + 0.3 * sp) as usize..=(wall as f32 + 0.7 * sp) as usize).any(long);
    across || near(0.0, 0.25) && near(0.35, 0.85)
}

/// ¿El hueco queda entre los dos palos de un ♯ o de un ♮, cerrado por una ligadura? Son finos, largos y están más juntos que los bordes de una cabeza.
fn between_poles(bin: &[u8], w: usize, h: usize, hh: &Hollow, sp: f32) -> bool {
    let (cx, cy) = (hh.cx.round() as usize, hh.cy.round() as usize);
    let reach = (0.6 * sp) as usize;
    if cx < 2 * reach + 4 || cx + 2 * reach + 4 >= w || cy >= h {
        return false;
    }
    let ink = |x: usize, y: usize| bin[y * w + x] == 1;
    let (Some(l), Some(r)) = ((1..=reach).map(|k| cx - k).find(|&x| ink(x, cy)), (1..=reach).map(|k| cx + k).find(|&x| ink(x, cy))) else { return false };
    let long = |x: usize| {
        let up = (0..=cy).take_while(|&k| ink(x, cy - k)).count();
        let down = (cy..h).take_while(|&y| ink(x, y)).count();
        (1.6 * sp..=2.95 * sp).contains(&((up + down) as f32))
    };
    let thin = (0.3 * sp).ceil() as usize;
    let left = (0..thin).any(|k| long(l - k)) && !(0..=thin).all(|k| ink(l - k, cy));
    let right = (0..thin).any(|k| long(r + k)) && !(0..=thin).all(|k| ink(r + k, cy));
    // (y rectos: las paredes de una cabeza son más gruesas y se curvan)
    let band = (0.4 * sp) as usize;
    let straight = |x: usize| {
        (cy.saturating_sub(band)..=(cy + band).min(h - 1)).filter(|&y| {
            let wide = (0..=2 * thin).take_while(|&k| ink(x + k, y)).count() + (1..=2 * thin).take_while(|&k| ink(x - k, y)).count();
            (1..=(0.25 * sp).ceil() as usize).contains(&wide)
        }).count() as f32 >= 0.4 * sp
    };
    !ink(cx, cy) && left && right && straight(l) && straight(r) && (0.25 * sp..=0.75 * sp).contains(&((r - l) as f32))
}

/// ¿Nacen de la plica dos corchetes, iguales y a un espacio? Como `three_flags`, y más allá del segundo no hay otro.
fn two_flags(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32) -> bool {
    let long = (2.3 * sp).min((cy - tip as f32).abs() - 0.9 * sp).max(0.0) as usize;
    let far = (0.45 * sp) as usize + 1;
    if col < far + 1 || col + far + 2 >= w || (if up { tip + long >= h } else { tip < long }) {
        return false;
    }
    let (a, b) = if up { (tip, tip + long) } else { (tip - long, tip) };
    // (los dos bajan a la par hacia la cabeza)
    let mids: Vec<(f32, f32)> = (3..=far).filter_map(|k| {
        let mut v: Vec<(usize, usize)> = runs_in(dark, w, col + k, a, b).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.2 * sp).collect();
        if !up {
            v.reverse();
        }
        let ok = v.len() == 2 && v.iter().all(|r| (r.1 - r.0 + 1) as f32 <= 0.72 * sp);
        let mid = |r: (usize, usize)| ((r.0 + r.1) as f32 / 2.0 - tip as f32).abs();
        ok.then(|| (mid(v[0]), mid(v[1]))).filter(|m| (0.7 * sp..=1.2 * sp).contains(&(m.1 - m.0)) && m.0 <= 1.3 * sp)
    }).collect();
    let bare = (3..=far).all(|k| runs_in(dark, w, col - k, a, b).iter().all(|r| ((r.1 - r.0 + 1) as f32) < 0.25 * sp));
    let falls = mids.first().zip(mids.last()).is_some_and(|(p, q)| q.0 - p.0 >= 0.1 * sp && q.1 - p.1 >= 0.1 * sp);
    mids.len() * 2 > far - 2 && falls && bare
}

/// ¿Nacen de la plica tres corchetes seguidos, iguales y a la misma distancia? Al otro lado de la plica no hay nada.
fn three_flags(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32) -> bool {
    // (sin llegar a la cabeza)
    let long = (2.9 * sp).min((cy - tip as f32).abs() - 0.75 * sp).max(0.0) as usize;
    let far = (0.45 * sp) as usize + 1;
    if col < far + 1 || col + far + 2 >= w || (if up { tip + long >= h } else { tip < long }) {
        return false;
    }
    let (a, b) = if up { (tip, tip + long) } else { (tip - long, tip) };
    let three = |x: usize| {
        let v: Vec<(usize, usize)> = runs_in(dark, w, x, a, b).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.2 * sp).collect();
        v.len() == 3 && v.iter().all(|r| (r.1 - r.0 + 1) as f32 <= 0.6 * sp) && v.windows(2).all(|p| (0.55 * sp..=1.1 * sp).contains(&((p[1].0 - p[0].0) as f32)))
            && (v[2].0 - v[1].0).abs_diff(v[1].0 - v[0].0) as f32 <= 0.3 * sp
    };
    let seen = (3..=far).filter(|&k| three(col + k)).count();
    // (ni la raya de un redoble, que la cruza)
    let more = (0.5 * sp) as usize;
    let (c, d) = if up { (a, (b + more).min(h - 1)) } else { (a.saturating_sub(more), b) };
    let bare = (3..=far).all(|k| runs_in(dark, w, col - k, c, d).iter().all(|r| ((r.1 - r.0 + 1) as f32) < 0.25 * sp));
    seen * 2 >= far - 2 && bare
}

/// ¿El hueco queda entre el palo de un bemol y la ligadura que lo cruza? El palo sube hasta la ligadura y acaba poco más abajo, al pie
/// de la panza: la plica de una blanca es bastante más larga.
fn above_belly(bin: &[u8], w: usize, h: usize, hh: &Hollow, sp: f32) -> bool {
    if ((hh.x1 - hh.x0) as f32) < 1.2 * sp {
        return false;
    }
    let near = (0.15 * sp) as usize + 1;
    (hh.x0.saturating_sub(near)..=(hh.x0 + near).min(w - 1)).any(|x| {
        runs_in(bin, w, x, hh.y0.saturating_sub((1.5 * sp) as usize), (hh.y1 + (3.0 * sp) as usize).min(h - 1)).iter().any(|&(a, b)| {
            let (up, down) = (hh.cy - a as f32, b as f32 - hh.cy);
            (0.3 * sp..=1.7 * sp).contains(&up) && (1.3 * sp..=2.0 * sp).contains(&down) && {
                // (abajo, la panza: la fila del final del palo se ensancha hacia la derecha, y más arriba hay un blanco)
                let wide = |y: usize| (x..w).take_while(|&q| bin[y * w + q] == 1).count() as f32;
                let foot = (b.saturating_sub((0.35 * sp) as usize)..=b).map(wide).fold(0.0, f32::max);
                let bare = (hh.y0..=hh.y1).filter(|&y| wide(y) <= 0.25 * sp).count();
                (0.25 * sp..=1.0 * sp).contains(&foot) && bare as f32 >= 0.7 * sp
            }
        })
    })
}

/// ¿El hueco es la panza de un bemol? Su palo sube por la izquierda y acaba al pie de la panza; la plica de una
/// blanca hacia arriba va por la derecha, y la de la izquierda baja.
fn flat_like(bin: &[u8], w: usize, h: usize, hh: &Hollow, sp: f32) -> bool {
    // racha vertical de la columna x que pasa por la altura del hueco: (principio, final)
    let run = |x: usize| -> Option<(f32, f32)> {
        let yc = (hh.cy.round() as usize).min(h - 1);
        if x >= w || bin[yc * w + x] == 0 {
            return None;
        }
        let (mut a, mut b) = (yc, yc);
        while a > 0 && bin[(a - 1) * w + x] == 1 {
            a -= 1;
        }
        while b + 1 < h && bin[(b + 1) * w + x] == 1 {
            b += 1;
        }
        Some((a as f32, b as f32))
    };
    // (los bordes del hueco pueden llevar un margen: se mira un poco a cada lado)
    let near = (0.25 * sp) as usize;
    // (cada columna por separado: la plica de la nota de antes puede estar pegada al palo)
    let stick = (hh.x0.saturating_sub(near)..=hh.x0 + near).find(|&x| run(x).is_some_and(|(a, b)| hh.cy - a >= 1.5 * sp && hh.cy - a <= 2.9 * sp && b >= hh.cy && b <= hh.cy + 0.95 * sp));
    let Some(sx) = stick else { return false };
    // (la panza, con el palo, es más estrecha que una cabeza)
    // (en varias filas: una puede caer en una línea del pentagrama, que alargaría la tinta)
    let edge = |y: usize| {
        let mut e = hh.x1;
        while e > sx && bin[y * w + e] == 0 {
            e -= 1;
        }
        while e + 1 < w && bin[y * w + e + 1] == 1 {
            e += 1;
        }
        e
    };
    let mut edges: Vec<usize> = ((hh.cy - 0.3 * sp) as usize..=((hh.cy + 0.2 * sp) as usize).min(h - 1)).map(edge).collect();
    edges.sort();
    let edge = edges[edges.len() / 2];
    let narrow = (edge - sx + 1) as f32 <= 1.05 * sp;
    // (la que baja por la derecha es la de la blanca siguiente, pegada al bemol)
    let right = (hh.x1.saturating_sub(near)..=hh.x1 + 2 * near).filter_map(run).any(|(a, b)| b - a >= 1.8 * sp && hh.cy - a >= 1.1 * sp);
    narrow && !right
}

/// Un sostenido abierto morfológicamente parece una cabeza con plica, pero tiene dos trazos verticales,
/// uno a cada lado, que sobresalen por arriba y por abajo del bloque central.
fn sharp_like(bin: &[u8], w: usize, h: usize, c: &Comp, cy: f32, sp: f32, wavy: bool) -> bool {
    let yc = (cy.round() as usize).min(h - 1);
    // la racha vertical (tolera huecos de 1 px) que pasa por (x, yc) es larga
    let both = |x: usize| -> bool {
        let ok = |y: usize| bin[y * w + x] == 1;
        if !ok(yc) { return false; }
        let mut a = yc;
        while a > 1 && (ok(a - 1) || ok(a - 2)) { a -= 1; }
        let mut b = yc;
        while b + 2 < h && (ok(b + 1) || ok(b + 2)) { b += 1; }
        b - a + 1 >= (1.8 * sp) as usize
    };
    let span = c.x1 - c.x0 + 1;
    let third = (span / 3).max(1);
    // (a un hueco estrecho se le buscan un poco más adentro)
    let rim = if (c.x1 - c.x0) as f32 <= 1.2 * sp { third.max((0.45 * sp) as usize) } else { third };
    let left = (c.x0.saturating_sub(2)..c.x0 + rim).filter(|&x| x < w).any(both);
    let right = (c.x1 + 1 - rim..=(c.x1 + 2).min(w - 1)).any(both);
    // Una blanca con dos plicas (las dos voces al unísono) tiene a la izquierda un palo que sólo baja y a la derecha
    // otro que sólo sube: en un sostenido suben y bajan los dos, y en un becuadro es al revés.
    let reach = |x: usize| -> (usize, usize) {
        let ok = |y: usize| bin[y * w + x] == 1;
        let Some(m) = (0..(0.5 * sp) as usize).flat_map(|d| [yc + d, yc - d.min(yc)]).find(|&y| y + 2 < h && ok(y)) else { return (0, 0) };
        let (mut a, mut b) = (m, m);
        if wavy {
            // en una foto la plica tiembla: se sigue aunque pase a la columna de al lado
            let near = |at: usize, y: usize| [at, at.wrapping_sub(1), at + 1].into_iter().find(|&k| k < w && k.abs_diff(x) <= 2 && bin[y * w + k] == 1);
            let mut at = x;
            while let Some(k) = (a > 1).then(|| near(at, a - 1).or_else(|| near(at, a - 2))).flatten() { at = k; a -= 1; }
            at = x;
            while let Some(k) = (b + 2 < h).then(|| near(at, b + 1).or_else(|| near(at, b + 2))).flatten() { at = k; b += 1; }
        } else {
            while a > 1 && (ok(a - 1) || ok(a - 2)) { a -= 1; }
            while b + 2 < h && (ok(b + 1) || ok(b + 2)) { b += 1; }
        }
        (yc.saturating_sub(a), b.saturating_sub(yc))
    };
    let far = |it: std::ops::Range<usize>| it.filter(|&x| x < w).map(reach).fold((0, 0), |m, r| (m.0.max(r.0), m.1.max(r.1)));
    let (l, r) = (far(c.x0.saturating_sub(2)..c.x0 + third), far(c.x1 + 1 - third..c.x1 + 3));
    let (long, short) = ((2.2 * sp) as usize, (0.8 * sp) as usize);
    // (dos blancas a distancia de tercera se tocan, y un palo de cada una sigue por el borde de la otra)
    // (y ahí acaba: el palo que sigue más allá es la plica de un grupo, y el hueco está debajo de su barra)
    let edge = (1.65 * sp) as usize;
    let unison = l.1 >= long && r.0 >= long && l.0.min(r.1) <= short && l.0.max(r.1) <= edge;
    // Las paredes de una redonda son mucho más gruesas que los palos de un sostenido, y dos a distancia de tercera se
    // tocan: juntas parecen dos trazos largos. Se mira a la altura del centro (el 8 de un compás es más estrecho).
    let mid = (c.x0 + c.x1) / 2;
    let row = |y: usize| -> (usize, usize) {
        let ink = |x: usize| x < w && bin[y * w + x] == 1;
        let wall = |at: &dyn Fn(usize) -> usize| (0..sp as usize).find(|&k| ink(at(k))).map_or((0, 0), |k| (k, (k..k + 2 * sp as usize).take_while(|&k| ink(at(k))).count()));
        let (l, r) = (wall(&|k| mid.saturating_sub(k)), wall(&|k| mid + k));
        (l.1.min(r.1), l.0 + l.1 + r.0 + r.1)
    };
    let m = (0.2 * sp) as usize;
    let rows: Vec<(usize, usize)> = (yc.saturating_sub(m)..=(yc + m).min(h - 1)).map(row).collect();
    // (entre dos barras rectas el centro cae en la propia barra)
    let open = (yc.saturating_sub(m)..=(yc + m).min(h - 1)).any(|y| bin[y * w + mid] == 0);
    // (si es bien ancha basta con las filas de los extremos: en las de en medio puede haber una línea del pentagrama)
    let walls = |r: &(usize, usize), wide: f32| r.0 as f32 >= 0.26 * sp && r.1 as f32 >= wide * sp;
    let ends = [rows[0], rows[rows.len() - 1]].iter().all(|r| walls(r, 1.58) && r.1 as f32 <= 1.85 * sp);
    let whole = open && (ends || rows.iter().all(|r| walls(r, 1.52)));
    // (la plica propia de una blanca sale de su borde hacia un solo lado, y al otro lado la de la otra voz sigue hacia el
    // contrario; los palos de un sostenido siguen los dos por arriba y por abajo, y los de un grupo, los dos hacia el mismo)
    let past = (0.8 * sp) as usize;
    // (una plica es fina: el borde de un rótulo negro, no)
    let thin = |xs: std::ops::Range<usize>, y: usize| {
        let ink = |x: usize| x < w && y < h && bin[y * w + x] == 1;
        xs.filter(|&x| ink(x)).any(|x| ((0..w).take_while(|&k| ink(x + k)).count() + (1..=x).take_while(|&k| ink(x - k)).count()) as f32 <= 0.35 * sp)
    };
    let tip = (1.7 * sp) as usize;
    let end = if wavy { 0.8 } else { 0.6 } * sp;
    let own = r.0 >= long && r.1 as f32 <= end && l.1 >= past && thin(c.x1 + 1 - third..c.x1 + 3, yc.saturating_sub(tip))
        || l.1 >= long && l.0 as f32 <= end && r.0 >= past && thin(c.x0.saturating_sub(2)..c.x0 + third, yc + tip);
    // (la blanca pegada a la redonda de la otra voz: su plica va hacia un lado, y por el otro borde no hay nada hacia ahí)
    let lone = l.1 >= long && r.1 <= short && l.0.max(r.0) <= edge || r.0 >= long && l.0 <= short && l.1.max(r.1) <= edge;
    // (dos blancas encajadas a distancia de tercera, de trazo gordo: por un lado sólo se sigue hacia la otra, hasta su borde, y por
    // el otro, además, la plica propia; el palo izquierdo de un sostenido sube y el derecho baja)
    let most = (1.75 * sp) as usize;
    let stem = |d: usize| d >= long || d <= short;
    let pair = l.0 <= short && l.1.max(r.1) <= most && stem(r.0) || r.1 <= short && r.0.max(l.0) <= most && stem(l.1);
    // (con plica por fuerza: los anillos del 6 y el 8 de un compás no la tienen)
    let beyond = (0.45 * sp) as usize;
    let pair = pair && (far(c.x1 + 1 - third..c.x1 + beyond).0 >= long || far(c.x0.saturating_sub(beyond)..c.x0 + third).1 >= long);
    left && right && !unison && !whole && !own && !lone && !pair
}

/// Signos «=» de la página: dos rayas cortas, finas, igual de anchas y una encima de otra. Devuelve (x0, x1, y central).
fn find_equals(comps: &[Comp], sp: f32) -> Vec<(f32, f32, f32)> {
    let dash: Vec<&Comp> = comps
        .iter()
        .filter(|c| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
            cw >= 0.5 * sp && cw <= 1.9 * sp && ch <= 0.4 * sp && cw >= 2.5 * ch
        })
        .collect();
    let mid = |c: &Comp| (c.y0 + c.y1) as f32 / 2.0;
    let mut out = Vec::new();
    for a in &dash {
        for b in &dash {
            let gap = mid(b) - mid(a);
            // dos líneas adicionales distan 1 espacio: las rayas de un «=» están más juntas
            if gap >= 0.2 * sp && gap <= 0.8 * sp && a.x0.abs_diff(b.x0) as f32 <= 0.2 * sp && a.x1.abs_diff(b.x1) as f32 <= 0.2 * sp {
                out.push((a.x0.min(b.x0) as f32, a.x1.max(b.x1) as f32, (mid(a) + mid(b)) / 2.0));
            }
        }
    }
    out
}

/// ¿Es la cabeza (x0, x1, y central) la figura de una indicación de tempo («♩ = 85») o de una equivalencia («♩ = ♪»)?
/// Está fuera del pentagrama, a la altura de un «=», y entre los dos no hay otra cabeza (de `heads`).
fn tempo_figure(equals: &[(f32, f32, f32)], x0: usize, x1: usize, cy: f32, s: &Staff, heads: &[(usize, usize, f32, bool)]) -> bool {
    let sp = s.sp;
    let outside = |y: f32| y < s.top - 0.6 * sp || y > s.bottom + 0.6 * sp;
    let (x0, x1) = (x0 as f32, x1 as f32);
    outside(cy)
        && equals.iter().any(|&(ea, eb, ey)| {
            // a la izquierda cabe un puntillo entre la figura y el «=»
            let (a, b) = if x1 < ea { (x1, ea) } else { (eb, x0) };
            let reach = if x1 < ea { 3.5 } else { 2.0 };
            outside(ey)
                && (ey - cy).abs() <= 1.0 * sp
                && b > a
                && b - a <= reach * sp
                && !heads.iter().any(|o| o.0 as f32 > a && (o.1 as f32) < b && (o.2 - ey).abs() <= 1.0 * sp)
        })
}

/// Indicación de compás: una cifra (o dos, «12») en la mitad de arriba del pentagrama y otra justo debajo en la de abajo,
/// cada una de unos 2 espacios de alto. Devuelve (x0, x1) de cada una.
fn find_meters(clean: &[u8], w: usize, comps: &[Comp], s: &Staff) -> Vec<(f32, f32)> {
    let sp = s.sp;
    let mid = s.top + 2.0 * sp;
    // (el compás que avisa del cambio al final de una línea puede sobresalir un poco del pentagrama)
    let right = s.x1 + 0.6 * sp;
    // trozos dentro del pentagrama (las cifras pueden partirse al borrar las líneas)
    let mut boxes: Vec<(f32, f32, f32, f32)> = comps
        .iter()
        .filter(|c| {
            let (x0, x1, y0, y1) = (c.x0 as f32, c.x1 as f32, c.y0 as f32, c.y1 as f32);
            x0 > s.x0 && x1 < right && y0 >= s.top - 0.4 * sp && y1 <= s.bottom + 0.4 * sp && x1 - x0 < 2.0 * sp && y1 - y0 < 2.6 * sp
        })
        .map(|c| (c.x0 as f32, c.y0 as f32, c.x1 as f32, c.y1 as f32))
        .collect();
    // une trozos que se tocan o casi (sin cruzar la línea central)
    let g = 0.25 * sp;
    loop {
        let mut merged = false;
        'o: for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                let same_half = ((a.1 + a.3) / 2.0 < mid) == ((b.1 + b.3) / 2.0 < mid);
                if same_half && b.0 <= a.2 + g && a.0 <= b.2 + g && b.1 <= a.3 + g && a.1 <= b.3 + g {
                    boxes[i] = (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
                    boxes.remove(j);
                    merged = true;
                    break 'o;
                }
            }
        }
        if !merged {
            break;
        }
    }
    let digit = |b: &(f32, f32, f32, f32), y0: f32, y1: f32| {
        let (bw, bh) = (b.2 - b.0, b.3 - b.1);
        let least = if y0 < mid { 0.45 } else { 0.7 }; // el «1» de «1/4» es más estrecho
        (b.1 - y0).abs() < 0.45 * sp && (b.3 - y1).abs() < 0.45 * sp && bh >= 1.5 * sp && bw >= least * sp && bw <= 2.6 * sp
    };
    let tops: Vec<&(f32, f32, f32, f32)> = boxes.iter().filter(|b| digit(b, s.top, mid)).collect();
    let bots: Vec<&(f32, f32, f32, f32)> = boxes.iter().filter(|b| digit(b, mid, s.bottom)).collect();
    let mut out = Vec::new();
    // las dos cifras unidas por la línea central (no se borra donde tiene tinta encima y debajo)
    for c in comps {
        let (x0, x1, y0, y1) = (c.x0 as f32, c.x1 as f32, c.y0 as f32, c.y1 as f32);
        let bw = x1 - x0;
        // (lo barato primero: casi nada tiene ese sitio y ese tamaño)
        if x0 <= s.x0 || x1 >= right || (y0 - s.top).abs() >= 0.75 * sp || (y1 - s.bottom).abs() >= 0.75 * sp || bw < 0.7 * sp || bw > 3.0 * sp {
            continue;
        }
        // (en la letra manuscrita las cifras son más altas que el pentagrama)
        // (dos corcheas unidas, tan altas como dos cifras, tienen dos plicas finas y separadas)
        let long: Vec<bool> = (c.x0..=c.x1).map(|x| runs_in(clean, w, x, c.y0, c.y1).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 1.8 * sp)).collect();
        let mut at = 0;
        let mut thin = Vec::new();
        for g in long.chunk_by(|a, b| a == b) {
            if g[0] && g.len() as f32 <= 0.22 * sp {
                thin.push(at);
            }
            at += g.len();
        }
        let stems = thin.len() == 2 && (thin[1] - thin[0]) as f32 >= 0.8 * sp;
        let tall = y1 - y0 > 4.3 * sp && bw >= 1.3 * sp && !stems;
        let near = |d: f32| d.abs() < if tall { 0.75 } else { 0.45 } * sp;
        if x0 > s.x0 && x1 < right && near(y0 - s.top) && near(y1 - s.bottom) && bw >= 0.7 * sp && bw <= 3.0 * sp && (c.area as f32) < 0.75 * bw * (y1 - y0) && digit_like(clean, w, c.x0, c.x1, c.y0, c.y1, if tall { 1.25 * sp } else { sp }) && !leaning_sharp(clean, w, (c.x0, c.y0, c.x1, c.y1), sp) {
            out.push((x0, x1));
        }
    }
    // las dos cifras unidas, con la punta de una de ellas suelta (al borrar la 2.ª o la 4.ª línea se corta el arco del «2»)
    for c in comps {
        let (x0, x1, y0, y1) = (c.x0 as f32, c.x1 as f32, c.y0 as f32, c.y1 as f32);
        let whole = |a: f32, b: f32| (a - b).abs() < 0.45 * sp;
        let cut_top = whole(y1, s.bottom) && y0 > s.top + 0.45 * sp && y0 < s.top + 1.3 * sp;
        let cut_bottom = whole(y0, s.top) && y1 < s.bottom - 0.45 * sp && y1 > s.bottom - 1.3 * sp;
        if !(cut_top || cut_bottom) || x0 <= s.x0 || x1 >= right || x1 - x0 < 0.9 * sp || x1 - x0 > 3.0 * sp {
            continue;
        }
        let tip = comps.iter().any(|t| {
            let (ta, tb) = (t.y0 as f32, t.y1 as f32);
            t.x0 as f32 >= x0 - 0.2 * sp && t.x1 as f32 <= x1 + 0.2 * sp && (t.x1 - t.x0) as f32 >= 0.4 * sp
                && if cut_top { whole(ta, s.top) && tb < y0 + 0.2 * sp } else { whole(tb, s.bottom) && ta > y1 - 0.2 * sp }
        });
        if tip && digit_like(clean, w, c.x0, c.x1, y0.min(s.top) as usize, y1.max(s.bottom) as usize, sp) {
            out.push((x0, x1));
        }
    }
    for t in &tops {
        let tc = (t.0 + t.2) / 2.0;
        if let Some(b) = bots.iter().find(|b| ((b.0 + b.2) / 2.0 - tc).abs() < 0.7 * sp
            && digit_like(clean, w, t.0.min(b.0) as usize, t.2.max(b.2) as usize, t.1 as usize, b.3 as usize, sp)) {
            out.push((t.0.min(b.0), t.2.max(b.2)));
        }
    }
    // (una ligadura larga que cruza las cifras de un cambio de compás las une a todo lo que toca: se mira el trozo sin ella, y sólo
    // justo detrás de una barra de compás)
    let (ya, yb) = ((s.top - 0.4 * sp).max(0.0) as usize, ((s.bottom + 0.4 * sp) as usize).min(clean.len() / w - 1));
    for c in comps.iter().filter(|c| (c.x1 - c.x0) as f32 > 3.0 * sp && c.y1 as f32 > s.top && (c.y0 as f32) < s.bottom) {
        let (xa, xb) = (c.x0.max(s.x0 as usize + 1), c.x1.min(right as usize));
        let bold: Vec<bool> = (xa..=xb.max(xa)).map(|x| runs_in(clean, w, x, ya, yb).iter().any(|r| (r.1 - r.0 + 1) as f32 > 0.36 * sp)).collect();
        let mut at = xa;
        for g in bold.chunk_by(|a, b| a == b) {
            let (x0, x1) = (at, at + g.len() - 1);
            at += g.len();
            if !g[0] || !(1.0 * sp..=2.6 * sp).contains(&(g.len() as f32)) || !s.barlines.iter().any(|b| (0.3 * sp..2.2 * sp).contains(&(x0 as f32 - b))) {
                continue;
            }
            let rows: Vec<usize> = (ya..=yb).filter(|&y| (x0..=x1).any(|x| clean[y * w + x] == 1)).collect();
            let (Some(&y0), Some(&y1)) = (rows.first(), rows.last()) else { continue };
            let whole = rows.len() as f32 >= 0.93 * (y1 - y0 + 1) as f32 && (y0 as f32 - s.top).abs() < 0.45 * sp && (y1 as f32 - s.bottom).abs() < 0.45 * sp;
            // (un acorde tiene una plica fina; el palo de un 4 o de un 1 es más grueso)
            let long: Vec<bool> = (x0.saturating_sub(3)..=x1 + 3).map(|x| runs_in(clean, w, x, y0.saturating_sub(sp as usize), y1).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 1.5 * sp)).collect();
            let stem = long.chunk_by(|a, b| a == b).any(|g| g[0] && g.len() as f32 <= 0.24 * sp);
            if whole && !stem && digit_like(clean, w, x0, x1, y0, y1, sp) && !leaning_sharp(clean, w, (x0, y0, x1, y1), sp) {
                out.push((x0 as f32, x1 as f32));
            }
        }
    }
    // compasillo «C» y partido «¢»
    for c in comps {
        if (c.x0 as f32) > s.x0 + 2.5 * sp && (c.x1 as f32) < s.x1 && c_like(clean, w, c, mid, sp) {
            out.push((c.x0 as f32, c.x1 as f32));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out.dedup_by(|a, b| a.0 <= b.1 && b.0 <= a.1);
    out
}

/// Signo de compasillo «C» (o partido «¢», con su raya vertical): arco grueso a la izquierda,
/// abierto a la derecha en el centro, de unos 2 espacios de alto y centrado en la 3.ª línea.
fn c_like(clean: &[u8], w: usize, c: &Comp, mid: f32, sp: f32) -> bool {
    let (bw, bh) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
    // (un silencio de negra también se abre a la derecha, pero es más estrecho)
    if bw < 1.3 * sp || bw > 2.2 * sp || bh < 1.6 * sp || bh > 3.8 * sp {
        return false;
    }
    // (una nota con la plica hacia abajo y el arranque de su ligadura: la plica sale recta de su borde izquierdo)
    if (c.x0..=c.x0 + ((0.2 * sp) as usize).max(1)).any(|x| runs_in(clean, w, x, c.y0, c.y1).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 2.2 * sp)) {
        return false;
    }
    let row = |y: usize| -> Vec<usize> { (c.x0..=c.x1).filter(|&x| clean[y * w + x] == 1).collect() };
    // cuerpo del arco: filas con tinta a lo ancho (sin la raya fina del «¢»)
    let body: Vec<usize> = (c.y0..=c.y1).filter(|&y| { let r = row(y); r.last().map_or(false, |&l| (l - r[0] + 1) as f32 >= 0.3 * bw) }).collect();
    let (Some(&by0), Some(&by1)) = (body.first(), body.last()) else { return false };
    let bh2 = (by1 - by0 + 1) as f32;
    if bh2 < 1.6 * sp || bh2 > 2.5 * sp || ((by0 + by1) as f32 / 2.0 - mid).abs() > 0.4 * sp {
        return false;
    }
    let ym = (by0 + by1) / 2;
    let q = ((0.2 * sp) as usize).max(1);
    let open_x = c.x0 as f32 + 0.7 * bw;
    // cerca del centro (arriba a la derecha está el gancho, y la 3.ª línea puede dejar un resto): al menos dos filas
    // con tinta sólo a la izquierda, abiertas a la derecha
    let open = (ym.saturating_sub(q)..=ym + 2 * q)
        .filter(|&y| { let r = row(y); !r.is_empty() && r[0] as f32 <= c.x0 as f32 + 0.25 * bw && r.iter().all(|&x| (x as f32) < open_x) })
        .count();
    if open < 2 {
        return false;
    }
    // lado izquierdo grueso y continuo (un silencio de negra, en zigzag, no lo tiene)
    let xl = c.x0 + ((0.35 * bw) as usize).max(1);
    let left_run = (c.x0..=xl).map(|x| {
        let (mut run, mut best) = (0usize, 0usize);
        for y in by0..=by1 { if clean[y * w + x] == 1 { run += 1; best = best.max(run); } else { run = 0; } }
        best
    }).max().unwrap_or(0);
    if (left_run as f32) < 0.5 * bh2 {
        return false;
    }
    // arriba y abajo: el arco llega hasta la derecha
    let reach = |a: usize, b: usize| (a..=b).any(|y| row(y).last().map_or(false, |&l| l as f32 >= c.x0 as f32 + 0.75 * bw));
    let e = (0.5 * sp) as usize;
    reach(by0, by0 + e) && reach(by1 - e, by1)
}

/// ¿Hay en la caja un trazo vertical largo y fino, como una plica o una barra?
fn thin_stem(clean: &[u8], w: usize, (x0, x1): (usize, usize), (y0, y1): (usize, usize), sp: f32) -> bool {
    for x in x0..=x1 {
        let (mut run, mut best) = (0usize, 0usize);
        for y in y0..=y1 {
            if clean[y * w + x] == 1 { run += 1; best = best.max(run); } else { run = 0; }
        }
        if best as f32 > 2.6 * sp {
            // el lado izquierdo de un «6» y el del «8» de debajo se tocan y suman ~3 espacios, pero son trazos gruesos:
            // en una plica la tinta es estrecha en casi toda su altura
            let width = |y: usize| -> usize {
                let a = (0..x).rev().take_while(|&k| clean[y * w + k] == 1).count();
                let b = (x + 1..w).take_while(|&k| clean[y * w + k] == 1).count();
                a + b + 1
            };
            let ink: Vec<usize> = (y0..=y1).filter(|&y| clean[y * w + x] == 1).collect();
            let mut wide: Vec<usize> = ink.iter().map(|&y| width(y)).collect();
            wide.sort();
            if (wide[(ink.len() * 3 / 10).min(ink.len() - 1)] as f32) < 0.27 * sp {
                return true;
            }
            // más alto que una cifra: el palo de un «4» encima de otro (gruesos, con el pie y la punta más anchos), la plica
            // de una corchea (fina en la mitad de las filas) o una barra gruesa, igual de ancha en toda su altura
            if best as f32 > 3.2 * sp && ((wide[ink.len() / 2] as f32) < 0.4 * sp || wide[ink.len() * 9 / 10] <= wide[ink.len() / 10] + 1) {
                return true;
            }
        }
    }
    false
}

/// Un «4» manuscrito encima de otro: el palo del primero sigue en el del segundo y parece una plica, pero lo cruzan, en cada mitad, el
/// trazo de la cifra y su pie, y arriba no hay nada.
fn two_fours(clean: &[u8], w: usize, (x0, x1): (usize, usize), (y0, y1): (usize, usize)) -> bool {
    // (los dos miden unos 4,5 espacios)
    let sp = (y1 - y0 + 1) as f32 / 4.55;
    (x0 + (x1 - x0) / 2..=x1).any(|x| {
        // tramos de filas anchas junto al palo: (centro, alto), en espacios desde arriba
        let wide = |y: usize| runs_in_row(clean, w, y, x0, x1).iter().any(|r| r.0 <= x && r.1 >= x && (r.1 - r.0 + 1) as f32 >= 0.52 * sp);
        let (mut bands, mut y) = (Vec::new(), 0.0);
        for g in (y0..=y1).map(wide).collect::<Vec<_>>().chunk_by(|a, b| a == b) {
            if g[0] && g.len() as f32 >= 0.1 * sp {
                bands.push(((y + g.len() as f32 / 2.0) / sp, g.len() as f32 / sp));
            }
            y += g.len() as f32;
        }
        let tall = (y1 - y0 + 1) as f32 / sp;
        let filled = (y0..=y1).filter(|&y| clean[y * w + x] == 1).count() as f32 >= 0.9 * (y1 - y0 + 1) as f32;
        filled && bands.len() == 4 && bands.iter().all(|b| b.1 < 0.85) && bands[0].0 > 0.9
            && (bands[1].0 - tall / 2.0).abs() < 0.4 && bands[3].0 > tall - 0.6 && (bands[2].0 - bands[0].0 - tall / 2.0).abs() < 0.4
    })
}

/// ¿Es el blanco (cx, cy) el del «4» manuscrito de abajo de un compás? A su derecha baja el palo, desde el pie de la cifra de arriba, en
/// la tercera línea, hasta su propio pie, en la quinta; el otro trazo lo cruza por debajo del blanco. Devuelve los bordes de la cifra.
fn pen_four(bin: &[u8], w: usize, h: usize, cx: f32, cy: f32, s: &Staff) -> Option<(f32, f32)> {
    let sp = s.sp;
    let mid = s.top + 2.0 * sp;
    if !(mid + 0.5 * sp..mid + 1.6 * sp).contains(&cy) || s.bottom + 0.7 * sp >= h as f32 || cx + 2.0 * sp >= w as f32 || cx < 2.0 * sp {
        return None;
    }
    let (left, right) = ((cx - 1.5 * sp) as usize, (cx + 1.6 * sp) as usize);
    // tinta de una fila que toca la columna `x`, a cada lado (las del pentagrama siguen de largo)
    let reach = |x: usize, y: usize| runs_in_row(bin, w, y, left, right).into_iter().find(|r| r.0 <= x && r.1 >= x).map(|r| ((x - r.0) as f32 / sp, (r.1 - x) as f32 / sp));
    let rows = |a: f32, b: f32| a.round() as usize..=b.round() as usize;
    (cx as usize..=(cx + 0.7 * sp) as usize).find_map(|x| {
        let pole = rows(mid + 0.4 * sp, s.bottom).all(|y| bin[y * w + x] == 1);
        // un pie: dos filas o más de medio espacio de ancho, a los dos lados del palo
        let foot = |line: f32| rows(line - 0.35 * sp, line + 0.5 * sp).filter(|&y| reach(x, y).is_some_and(|r| (0.1..0.95).contains(&r.0) && (0.15..0.75).contains(&r.1) && r.0 + r.1 >= 0.42)).count() >= 2;
        let end = rows(s.bottom + 0.55 * sp, s.bottom + 0.7 * sp).all(|y| bin[y * w + x] == 0);
        let cross = rows(cy + 0.2 * sp, s.bottom - 0.3 * sp).filter(|&y| reach(x, y).is_some_and(|r| (0.3..1.2).contains(&r.0) && (0.15..0.8).contains(&r.1))).count() >= 2;
        // (y el palo va solo entre sus cruces: a los lados del borde de una cabeza está el resto de ella)
        let alone = |a: f32, b: f32| rows(a, b).any(|y| reach(x, y).is_some_and(|r| r.0 + r.1 <= 0.3));
        let pole = pole && alone(mid + 0.3 * sp, mid + 0.6 * sp) && alone(s.bottom - 0.5 * sp, s.bottom - 0.1 * sp);
        (pole && end && cross && foot(mid) && foot(s.bottom)).then(|| (x as f32 - 1.0 * sp, x as f32 + 0.6 * sp))
    })
}

/// Dos cifras apiladas: sin trazos verticales largos y finos (plicas, barras) y con tinta a lo ancho en la mayoría de filas de cada mitad.
fn digit_like(clean: &[u8], w: usize, x0: usize, x1: usize, y0: usize, y1: usize, sp: f32) -> bool {
    if thin_stem(clean, w, (x0, x1), (y0, y1), sp) && !two_fours(clean, w, (x0, x1), (y0, y1)) {
        return false;
    }
    let bw = (x1 - x0 + 1) as f32;
    let ym = (y0 + y1) / 2;
    let m = (0.15 * sp) as usize;
    // un «1» arriba («1/4»): un solo trazo vertical grueso y centrado sobre la cifra de abajo
    let one = || {
        let rows: Vec<(usize, usize)> = (y0 + m..ym.saturating_sub(m))
            .filter_map(|y| {
                let mut best: Option<(usize, usize)> = None;
                let mut x = x0;
                while x <= x1 {
                    let a = x;
                    while x <= x1 && clean[y * w + x] == 1 { x += 1; }
                    if x > a && best.map_or(true, |(p, q)| x - a > q + 1 - p) { best = Some((a, x - 1)); }
                    x += 1;
                }
                best
            })
            .collect();
        let mid = (x0 + x1) as f32 / 2.0;
        let bar = rows.iter().filter(|&&(a, b)| (0.25 * sp..=0.75 * sp).contains(&((b - a + 1) as f32)) && ((a + b) as f32 / 2.0 - mid).abs() <= 0.35 * sp).count();
        bar as f32 >= 0.75 * (ym.saturating_sub(2 * m) - y0) as f32
    };
    let wide_frac = |ya: usize, yb: usize| -> f32 {
        let rows = (ya..yb).filter(|&y| {
            let xs: Vec<usize> = (x0..=x1).filter(|&x| clean[y * w + x] == 1).collect();
            xs.last().map_or(0.0, |&l| (l - xs[0] + 1) as f32) >= 0.4 * bw
        }).count();
        rows as f32 / (yb - ya).max(1) as f32
    };
    (wide_frac(y0 + m, ym.saturating_sub(m)) >= 0.56 || one()) && wide_frac(ym + m, y1.saturating_sub(m)) >= 0.52 // (el pie del «4» es estrecho)
}

/// Hueco entre dos barras de semicorchea (cerrado por las plicas): por encima y por debajo hay una franja de tinta
/// que se prolonga mucho más allá del hueco, cosa que no pasa con el contorno de una cabeza.
fn between_beams(clean: &[u8], w: usize, h: usize, hd: &Hollow, sp: f32) -> bool {
    let (e, cxi) = (3usize, hd.cx.round() as usize);
    let (x0, x1) = (hd.x0 + e, hd.x1.saturating_sub(e));
    let reach = (1.0 * sp) as usize;
    // (el hueco estrecho y alto de una cabeza de trazo gordo: entre dos barras hay mucho menos blanco)
    let (bw, bh) = ((hd.x1 - hd.x0) as f32 - 5.0, (hd.y1 - hd.y0) as f32 - 5.0);
    if !hd.wedge && bh >= 0.75 * sp && bw <= 0.65 * bh && bw >= 0.4 * sp {
        return false;
    }
    // (tiene su plica: del borde izquierdo hacia abajo o del derecho hacia arriba, y sólo hacia ese lado)
    let stemmed = {
        let (m, from) = ((0.45 * sp) as usize, hd.cy as usize);
        let run = |x: usize, up: bool| (1..(4.5 * sp) as usize).take_while(|&k| if up { k <= from && clean[(from - k) * w + x] == 1 } else { from + k < h && clean[(from + k) * w + x] == 1 }).count() as f32;
        let own = |x: usize, up: bool| x < w && run(x, up) >= 1.8 * sp && run(x, !up) <= sp;
        (x0.saturating_sub(m)..=x0).any(|x| own(x, false)) || (x1..=x1 + m).any(|x| own(x, true))
    };
    let long_run = |y: usize| -> bool {
        if y >= h { return false; }
        let row = &clean[y * w..(y + 1) * w];
        // tramo oscuro que contiene alguna columna del hueco
        (x0..=x1).filter(|&x| row[x] == 1).any(|x| {
            let mut l = x;
            while l > 0 && row[l - 1] == 1 { l -= 1; }
            let mut r = x;
            while r + 1 < w && row[r + 1] == 1 { r += 1; }
            // (con el grueso de una barra: las ligaduras de una cabeza ligada por los dos lados son finas)
            let bar = |q: usize| {
                let up = (0..=y).rev().take_while(|&v| clean[v * w + q] == 1).count();
                (up + (y + 1..h).take_while(|&v| clean[v * w + q] == 1).count()) as f32 >= 0.28 * sp
            };
            l + reach <= x0 && (!stemmed || bar(x0 - reach)) || r >= x1 + reach && (!stemmed || bar(x1 + reach))
        })
    };
    let _ = cxi;
    let ya = hd.y0 + e;
    let yb = hd.y1.saturating_sub(e);
    let above = (1..=4).any(|d| ya >= d && long_run(ya - d));
    let below = (1..=4).any(|d| long_run(yb + d));
    // (entre dos barras se ve blanco también a los lados; si es tinta de arriba abajo es la cabeza maciza de la otra voz)
    let solid = |x: usize| x < w && (ya..=yb).all(|y| clean[y * w + x] == 1);
    // (una barra inclinada también tapa el lado del hueco, pero es más delgada que una cabeza)
    let thick = |x: usize| runs_in(clean, w, x, ya.saturating_sub(sp as usize), (yb + sp as usize).min(h - 1)).iter().any(|&(a, b)| a <= ya && b >= yb && (0.7 * sp..=1.3 * sp).contains(&((b - a + 1) as f32)));
    let head = |at: &dyn Fn(usize) -> usize| ((0.6 * sp) as usize..=(0.9 * sp) as usize).all(|d| solid(at(d))) && thick(at((0.75 * sp) as usize));
    // (la línea del pentagrama que no se pudo borrar entre una blanca y su sostenido también es una franja larga)
    above && below && !head(&|d| x1 + d) && !head(&|d| x0.saturating_sub(d)) && !tied_half(clean, w, h, hd, sp, 1.8) && !beside_sign(clean, w, h, hd, sp)
}

/// Blanca pegada a su ♯ o su ♮, a la izquierda: sus travesaños parecen barras, pero los cruzan dos palos casi juntos (las plicas
/// de dos notas están más separadas) y a la derecha de la cabeza no sigue nada.
fn beside_sign(clean: &[u8], w: usize, h: usize, hd: &Hollow, sp: f32) -> bool {
    let e = 3usize;
    let (x0, x1, y0, y1) = (hd.x0 + e, hd.x1.saturating_sub(e), hd.y0 + e, hd.y1.saturating_sub(e));
    let far = (1.7 * sp) as usize;
    if x0 <= far || x1 + far >= w {
        return false;
    }
    let row = |y: usize| (x1..=x1 + far).filter(|&x| y < h && clean[y * w + x] == 1).fold((0usize, usize::MAX), |(n, last), x| if last == usize::MAX || x == last + 1 { (n + 1, x) } else { (n, last) }).0;
    if (y0.saturating_sub(4)..=y1 + 4).any(|y| row(y) as f32 > 0.8 * sp) {
        return false;
    }
    let (ya, yb) = (y0.saturating_sub((1.5 * sp) as usize), (y1 + (1.5 * sp) as usize).min(h - 1));
    let pole = |x: usize| runs_in(clean, w, x, ya, yb).iter().any(|&(a, b)| (b - a + 1) as f32 >= 1.8 * sp && a <= y1 && b >= y0);
    let cols: Vec<usize> = (x0 - far..=x0 - (0.3 * sp) as usize).filter(|&x| pole(x)).collect();
    cols.windows(2).any(|c| (0.2 * sp..=0.7 * sp).contains(&((c[1] - c[0]) as f32)))
}

/// Blanca a la que llega una ligadura: por el lado de la ligadura parece que sigue una barra, pero por el otro el contorno acaba
/// enseguida en blanco, y la plica sale de la cabeza hacia un solo lado (abajo por la izquierda o arriba por la derecha).
fn tied_half(clean: &[u8], w: usize, h: usize, hd: &Hollow, sp: f32, back: f32) -> bool {
    let e = 3usize;
    let (x0, x1, y0, y1) = (hd.x0 + e, hd.x1.saturating_sub(e), hd.y0 + e, hd.y1.saturating_sub(e));
    let dark = |x: usize, y: usize| x < w && y < h && clean[y * w + x] == 1;
    let (near, far, pad) = ((0.5 * sp).round() as usize, (0.9 * sp).round() as usize, (0.3 * sp) as usize);
    let blank = |xs: std::ops::RangeInclusive<usize>| xs.into_iter().all(|x| (y0.saturating_sub(pad)..=y1 + pad).all(|y| !dark(x, y)));
    // cuánto sigue la tinta de una columna desde el centro (tolera la línea del pentagrama borrada)
    let cy = hd.cy.round() as i64;
    let run = |x: usize, dir: i64| -> f32 {
        let (mut y, mut gap) = (cy, 0);
        let mut last = cy;
        while y >= 0 && gap <= 3 {
            if dark(x, y as usize) { (last, gap) = (y, 0) } else { gap += 1 }
            y += dir;
        }
        (last - cy).abs() as f32
    };
    let stem = |xs: std::ops::RangeInclusive<usize>, dir: i64| xs.into_iter().any(|x| run(x, dir) >= 2.2 * sp && run(x, -dir) <= back * sp);
    blank(x1 + near..=x1 + far) && stem(x0.saturating_sub(near)..=x0, 1) || x0 > far && blank(x0 - far..=x0 - near) && stem(x1..=x1 + near, -1)
}

/// Hueco con forma de cuña cuyo borde de arriba o de abajo es una barra (quizá inclinada) que sigue más de 1.5 sp
/// más allá del hueco: el hueco entre dos barras inclinadas de semicorcheas, o entre una barra y una línea o una plica
/// (frecuente bajo los grupos de gaita). El contorno de una blanca acaba a menos de medio espacio del hueco.
fn beam_wedge(clean: &[u8], w: usize, h: usize, hd: &Hollow, sp: f32) -> bool {
    if !hd.wedge {
        return false;
    }
    // el hueco entre una barra y el trozo de otra (el de una semicorchea suelta): las dos son igual de gruesas de lado a lado,
    // y sus bordes de fuera, rectos
    let cuts: Vec<[f32; 4]> = [0.35, 0.47, 0.59, 0.71, 0.83].iter().filter_map(|q| {
        let x = (hd.x0 as f32 + q * (hd.x1 - hd.x0) as f32) as usize;
        let runs = runs_in(clean, w, x.min(w - 1), (hd.cy - 1.4 * sp).max(0.0) as usize, ((hd.cy + 1.4 * sp) as usize).min(h - 1));
        let k = runs.iter().filter(|r| ((r.0 + r.1) as f32) < 2.0 * hd.cy).count();
        let (a, b) = (runs.get(k.checked_sub(1)?)?, runs.get(k)?);
        Some([a.0 as f32, a.1 as f32 + 1.0, b.0 as f32, b.1 as f32 + 1.0])
    }).collect();
    let bands = cuts.len() == 5 && {
        let even = |v: Vec<f32>| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min) <= 0.13 * sp;
        let slope = (cuts[4][0] - cuts[0][0]) / 4.0;
        let straight = |e: usize| even(cuts.iter().enumerate().map(|(i, c)| c[e] - slope * i as f32).collect());
        cuts.iter().all(|c| (0.36 * sp..=0.8 * sp).contains(&(c[1] - c[0])) && (0.36 * sp..=0.8 * sp).contains(&(c[3] - c[2]))) && straight(0) && straight(3)
            && cuts.iter().all(|c| (c[1] - c[0] - c[3] + c[2]).abs() <= 0.16 * sp)
    };
    if bands {
        return true;
    }
    if tied_half(clean, w, h, hd, sp, 0.75) {
        return false;
    }
    let dark = |x: usize, y: usize| x < w && y < h && clean[y * w + x] == 1;
    let cx = hd.cx.round() as usize;
    let reach = (1.5 * sp) as usize;
    // borde: primer píxel oscuro encima (dir = -1) o debajo (dir = 1) del centro del hueco
    let edge = |dir: i64| -> bool {
        let mut y = hd.cy.round() as i64;
        let lim = (0.8 * sp) as i64;
        let mut k = 0;
        while k < lim && !(y >= 0 && dark(cx, y as usize)) { y += dir; k += 1; }
        if k >= lim || y < 0 { return false; }
        let y0 = y;
        let jump = (0.35 * sp) as i64;
        let half = (hd.x1 - hd.x0) / 2;
        let cap = (2.0 * sp) as usize + 2 * half;
        // grosor de la banda oscura que pasa por (x, y)
        let thick = |x: usize, y: i64| -> usize {
            let (mut a, mut b) = (y, y);
            while a > 0 && dark(x, (a - 1) as usize) { a -= 1; }
            while dark(x, (b + 1) as usize) { b += 1; }
            (b - a + 1) as usize
        };
        // sigue la banda oscura columna a columna, con pendiente de hasta 2 píxeles por columna; al principio
        // tolera hacia fuera del hueco un salto algo mayor (resto de línea del pentagrama pegado a la barra).
        // ¿Es una barra? Más allá del hueco sigue al menos `reach` columnas, gruesa (no una ligadura) y recta
        // (no el contorno de otra cabeza).
        let beam = |step: i64| -> bool {
            let (mut x, mut cur, mut n) = (cx as i64, y0, 0usize);
            let mut path: Vec<(f32, f32, usize)> = Vec::new();
            loop {
                x += step;
                if x < 0 || x >= w as i64 || n > cap { break; }
                let j = if n <= half || (thick((x - step) as usize, cur) as f32) < 0.25 * sp { jump } else { 0 };
                let (a, b) = if dir < 0 { (-2 - j, 2) } else { (-2, 2 + j) };
                let best = (a..=b).filter(|d| { let yy = cur + d; yy >= 0 && dark(x as usize, yy as usize) }).min_by_key(|d| d.abs());
                match best { Some(d) => { cur += d; n += 1; } None => break }
                if n > half { path.push((x as f32, cur as f32, thick(x as usize, cur))); }
            }
            if path.len() < reach { return false; }
            // grosor de barra (ni una ligadura ni una mancha de cabezas y plicas) en casi toda la banda
            let good = path.iter().filter(|p| (p.2 as f32) >= 0.3 * sp && (p.2 as f32) <= 0.8 * sp).count();
            if (good as f32) < 0.7 * path.len() as f32 { return false; }
            let path: Vec<(f32, f32, usize)> = path.into_iter().filter(|p| (p.2 as f32) >= 0.3 * sp && (p.2 as f32) <= 0.8 * sp).collect();
            let k = path.len() as f32;
            let (mx, my) = (path.iter().map(|p| p.0).sum::<f32>() / k, path.iter().map(|p| p.1).sum::<f32>() / k);
            let sxy: f32 = path.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
            let sxx: f32 = path.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
            let sl = sxy / sxx.max(1.0);
            path.iter().all(|p| (p.1 - my - sl * (p.0 - mx)).abs() <= 2.5)
        };
        beam(1) || beam(-1)
    };
    edge(-1) || edge(1)
}

/// Forma de óvalo: anchura de cada fila del hueco y bordes izquierdo/derecho curvos (no rectos como entre dos plicas).
fn oval_shape(pix: &[usize], w: usize, by0: usize, by1: usize, sp: f32, bulge: f32) -> bool {
    let n = by1 - by0 + 1;
    let mut lo = vec![usize::MAX; n];
    let mut hi = vec![0usize; n];
    for &p in pix {
        let (x, y) = (p % w, p / w);
        let r = y - by0;
        lo[r] = lo[r].min(x);
        hi[r] = hi[r].max(x);
    }
    let rows: Vec<usize> = (0..n).filter(|&r| lo[r] != usize::MAX).collect();
    if rows.len() < 4 {
        return false;
    }
    let wid = |r: usize| (hi[r] - lo[r] + 1) as f32;
    let k = (rows.len() / 4).max(1);
    let edge = (rows[..k].iter().map(|&r| wid(r)).sum::<f32>() + rows[rows.len() - k..].iter().map(|&r| wid(r)).sum::<f32>()) / (2 * k) as f32;
    let mid = rows[k..rows.len() - k].iter().map(|&r| wid(r)).fold(0f32, f32::max);
    let lrange = rows.iter().map(|&r| lo[r]).max().unwrap() - rows.iter().map(|&r| lo[r]).min().unwrap();
    let rrange = rows.iter().map(|&r| hi[r]).max().unwrap() - rows.iter().map(|&r| hi[r]).min().unwrap();
    mid >= bulge * edge && lrange as f32 >= 0.15 * sp && rrange as f32 >= 0.15 * sp
}

/// ¿El borde izquierdo del hueco es una barra de compás? Es recto en todas sus filas y sigue por arriba y por abajo; el de una cabeza se
/// curva. A la derecha tiene una cabeza maciza.
fn beside_barline(img: &[u8], w: usize, h: usize, pix: &[usize], (y0, y1): (usize, usize), s: &Staff) -> bool {
    let sp = s.sp;
    let side = |y: usize| pix.iter().filter(|&&p| p / w == y).map(|&p| p % w).fold((usize::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
    let rows: Vec<(usize, usize)> = (y0..=y1).map(side).filter(|r| r.0 != usize::MAX).collect();
    let Some(lo) = rows.iter().map(|r| r.0).min() else { return false };
    // (la primera fila y la última pueden tener restos de las dos líneas)
    let along = rows.iter().filter(|r| r.0 - lo <= (0.12 * sp).ceil() as usize).count() as f32;
    if ((y1 - y0 + 1) as f32) < 0.5 * sp || lo < 2 || along < 0.8 * rows.len() as f32 {
        return false;
    }
    // (la barra va de la primera línea a la última y es fina; la cabeza ocupa casi un espacio y medio)
    // (en una foto puede ir algo inclinada: basta con lo que tiene cerca)
    let (top, foot) = ((s.top + 0.3 * sp).max(y0 as f32 - 1.5 * sp) as usize, ((s.bottom - 0.3 * sp).min(y1 as f32 + 1.5 * sp) as usize).min(h - 1));
    if foot < top + (1.8 * sp) as usize {
        return false;
    }
    let bar = (lo.saturating_sub((0.3 * sp) as usize)..lo).any(|x| (top..=foot).filter(|&y| img[y * w + x] == 1).count() as f32 >= 0.95 * (foot - top + 1) as f32)
        && (0..=(0.5 * sp) as usize).any(|k| lo > k + 1 && (y0..=y1).filter(|&y| img[y * w + lo - 1 - k] == 0).count() as f32 >= 0.7 * (y1 - y0 + 1) as f32);
    let mid = (y0 + y1) / 2;
    let right = side(mid).1;
    let head = (right + 1..w).take_while(|&x| img[mid * w + x] == 1).count() as f32;
    bar && head >= 0.95 * sp
}

/// Blanca de una letra manuscrita (MuseJazz): el hueco es estrecho y alto, inclinado, y por fuera las paredes, gruesas, dibujan
/// el óvalo de una cabeza. Las esquinas que no tocan la plica (arriba a la izquierda, abajo a la derecha) son redondas.
fn pen_half(img: &[u8], w: usize, pix: &[usize], (y0, y1): (usize, usize), sp: f32) -> bool {
    if !(0.6 * sp..=0.95 * sp).contains(&((y1 - y0 + 1) as f32)) {
        return false;
    }
    let far = sp as usize;
    // (borde izquierdo del hueco, derecho, pared izquierda, pared derecha)
    let rows: Vec<(f32, f32, f32, f32)> = (y0..=y1).filter_map(|y| {
        let (a, b) = pix.iter().filter(|&&p| p / w == y).map(|&p| p % w).fold((usize::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
        if a == usize::MAX || a <= far || b + far >= w {
            return None;
        }
        let wall = |at: &dyn Fn(usize) -> usize| (1..=far).take_while(|&k| img[y * w + at(k)] == 1).count() as f32;
        Some((a as f32, b as f32, wall(&|k| a - k), wall(&|k| b + k)))
    }).collect();
    let n = rows.len();
    if n < 6 {
        return false;
    }
    let (left, right) = (|r: (f32, f32, f32, f32)| r.0 - r.2, |r: (f32, f32, f32, f32)| r.1 + r.3);
    // (los restos de una línea estrechan la fila de en medio: vale la más ancha de las tres del centro)
    let (t, b) = (rows[1], rows[n - 2]);
    let m = if n >= 9 && rows[n / 2].1 - rows[n / 2].0 < 0.25 * sp { rows[n / 2 - 1..=n / 2 + 1].iter().copied().max_by(|p, q| (p.1 - p.0).total_cmp(&(q.1 - q.0))).unwrap_or(rows[n / 2]) } else { rows[n / 2] };
    // (otra blanca pegada no cuenta como pared)
    let wide = m.1 - m.0 - 1.0 + m.2.min(0.6 * sp) + m.3.min(0.6 * sp);
    // (en una foto el hueco se redondea y lo que se inclina es el contorno)
    // (entre una cabeza maciza y un becuadro la pared es la cabeza entera, mucho más gorda)
    let outer = [t, b].iter().all(|r| r.2.max(r.3) <= 0.85 * sp) && left(t) + right(t) - left(b) - right(b) >= 0.4 * sp && left(t) > left(b) && right(t) > right(b);
    let leans = t.0 >= b.0 && t.1 >= b.1 && (t.0 + t.1 - b.0 - b.1 >= 0.12 * sp || outer && t.0 + t.1 > b.0 + b.1);
    // (la cabeza de percusión en forma de paralelogramo tiene los dos lados rectos)
    let round = (left(t) + left(b)) / 2.0 - left(m) >= 0.1 * sp || right(m) - (right(t) + right(b)) / 2.0 >= 0.1 * sp;
    // (dos cabezas encajadas a distancia de tercera se tapan las esquinas: se ve en el hueco, más ancho por el medio)
    let hole = |r: (f32, f32, f32, f32)| r.1 - r.0;
    let round = round || hole(m) - hole(t) >= 0.1 * sp && hole(m) - hole(b) >= 0.1 * sp;
    // (o un poco por cada lado)
    let round = round || hole(m) >= hole(t).max(hole(b)) && left(t) + left(b) - 2.0 * left(m) + 2.0 * right(m) - right(t) - right(b) >= 0.2 * sp;
    // (y con su plica en uno de los dos bordes: ni el 4 de un compás ni una clave la tienen)
    let side = (0.35 * sp) as usize;
    let mid = (y0 + y1) / 2;
    let stem = || [left(m).max(0.0) as usize, right(m) as usize].into_iter().any(|e| {
        (e.saturating_sub(side)..=(e + side).min(w - 1)).any(|x| {
            (mid.saturating_sub(side)..=mid + side).filter(|&y| y * w + x < img.len() && img[y * w + x] == 1).any(|y| {
                let up = (1..=y).take_while(|&k| img[(y - k) * w + x] == 1).count();
                let down = (1..).take_while(|&k| (y + k) * w + x < img.len() && img[(y + k) * w + x] == 1).count();
                // (la plica asoma sola y fina; en el 8 de un compás, los bordes de los dos anillos y la cifra de arriba son gruesos)
                let thin = |y: usize| (1..=x).take_while(|&k| img[y * w + x - k] == 1).count() + (1..w - x).take_while(|&k| img[y * w + x + k] == 1).count() < (0.35 * sp) as usize;
                (up + down + 1) as f32 >= 2.3 * sp && (y - up..=y + down).filter(|&y| thin(y)).count() as f32 >= 0.7 * sp
            })
        })
    });
    // (en un sostenido, los dos palos siguen por arriba y por abajo)
    let long = |e: f32, up: bool| {
        let e = e.max(0.0) as usize;
        (e.saturating_sub(side)..=(e + side).min(w - 1)).any(|x| {
            (1..=(1.15 * sp) as usize).all(|k| if up { mid >= k && img[(mid - k) * w + x] == 1 } else { (mid + k) * w + x < img.len() && img[(mid + k) * w + x] == 1 })
        })
    };
    let poles = || long(left(m) + m.2 / 2.0, true) && long(left(m) + m.2 / 2.0, false) && long(right(m) - m.3 / 2.0, true) && long(right(m) - m.3 / 2.0, false);
    // (y el hueco no se ensancha hacia una punta, como el que queda entre un sostenido y la plica de su nota)
    let even = hole(t).max(hole(b)) <= hole(m) + 0.1 * sp;
    // (el trazo de la pluma es grueso por todo el borde; entre un sostenido y una plica hay dos palos finos)
    let even = even && (t.2 + t.3).min(b.2 + b.3) >= 0.6 * sp;
    // (con otra blanca una tercera más arriba o más abajo, la esquina de ese lado la tapa ella)
    let mate = |up: bool| {
        let x = ((m.0 + m.1) / 2.0) as usize;
        let ink = |k: usize| -> Option<bool> { img.get(if up { y0.checked_sub(k)? } else { y1 + k } * w + x).map(|&p| p == 1) };
        let rim = (1..=far).take_while(|&k| ink(k) == Some(true)).count();
        let blank = (rim + 1..=rim + far).take_while(|&k| ink(k) == Some(false)).count();
        (0.15 * sp..=0.65 * sp).contains(&(rim as f32)) && (0.4 * sp..=0.9 * sp).contains(&(blank as f32))
    };
    let (high, low) = (left(t) - left(m) >= 0.12 * sp, right(m) - right(b).min(right(rows[n - 1])) >= 0.12 * sp);
    let corners = high && right(m) - right(b) >= 0.12 * sp || high && mate(false) || low && mate(true);
    // (y su propio borde se ve poco: basta con que el hueco sea más ancho por el medio)
    let round = round || (mate(true) || mate(false)) && hole(m) > hole(t).min(hole(b)) && hole(m) >= hole(t).max(hole(b));
    leans && round && even && m.2 >= 0.32 * sp && m.3 >= 0.32 * sp && (1.05 * sp..=1.55 * sp).contains(&wide) && corners && stem() && !poles()
}

/// Hueco entre los palos de dos sostenidos vecinos: los dos lados son rectos y finos. Los de una cabeza se curvan.
fn straight_sides(img: &[u8], w: usize, pix: &[usize], (y0, y1): (usize, usize), sp: f32) -> bool {
    let edges: Vec<(usize, usize, usize)> = (y0..=y1).map(|y| {
        let (a, b) = pix.iter().filter(|&&p| p / w == y).map(|&p| p % w).fold((usize::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
        (y, a, b)
    }).collect();
    let thin = |y: usize, x: usize, right: bool| (1..=sp as usize).take_while(|&k| if right { x + k < w && img[y * w + x + k] == 1 } else { k <= x && img[y * w + x - k] == 1 }).count() as f32 <= 0.25 * sp;
    let side = |right: bool| {
        let at = |e: &(usize, usize, usize)| if right { e.2 } else { e.1 };
        edges.iter().map(|q| edges.iter().filter(|e| at(e) == at(q) && thin(e.0, at(e), right)).count()).max().unwrap_or(0)
    };
    let n = y1 + 1 - y0;
    n as f32 >= 0.5 * sp && side(false) * 20 >= n * 11 && side(true) * 20 >= n * 11
}

/// La cabeza hueca es de redonda: más ancha que la de una blanca y con las dos paredes gruesas a la altura del centro.
fn wide_whole(img: &[u8], w: usize, cx: f32, cy: f32, sp: f32) -> bool {
    let (x, far) = (cx as usize, (1.2 * sp) as usize);
    if x < far || x + far >= w {
        return false;
    }
    let row = |y: usize, least: f32| -> bool {
        let side = |right: bool| {
            let ink = |k: usize| img[y * w + if right { x + k } else { x - k }] == 1;
            let hole = (0..far).take_while(|&k| !ink(k)).count();
            (hole as f32, (hole..far).take_while(|&k| ink(k)).count() as f32)
        };
        let (l, r) = (side(false), side(true));
        l.0 >= 1.0 && r.0 >= 1.0 && l.1 >= 0.3 * sp && r.1 >= 0.3 * sp && (least * sp..=2.1 * sp).contains(&(l.0 + l.1 + r.0 + r.1 - 1.0))
    };
    // (el hueco inclinado de la blanca deja la pared fina a un lado arriba y al otro abajo)
    [(-0.25f32, 1.4), (-0.12, 1.5), (0.0, 1.55), (0.12, 1.5), (0.25, 1.4)].iter().all(|&(d, least)| row((cy + d * sp).round() as usize, least))
}

/// Redonda en un espacio, pegada a las dos líneas: paredes gruesas a los dos lados del hueco y, por fuera, el contorno de un
/// óvalo del ancho de una redonda.
fn whole_ring(img: &[u8], w: usize, pix: &[usize], (y0, y1): (usize, usize), s: &Staff) -> bool {
    let sp = s.sp;
    if ((y1 - y0 + 1) as f32) < 0.6 * sp {
        return false;
    }
    // (borde izquierdo, borde derecho, pared más fina) de una fila
    let row = |y: usize| -> Option<(f32, f32, f32)> {
        let xs = pix.iter().filter(|&&p| p / w == y).map(|&p| p % w);
        let (a, b) = xs.fold((usize::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
        let far = (1.2 * sp) as usize;
        if a == usize::MAX || a <= far || b + far >= w {
            return None;
        }
        let l = (1..far).take_while(|&k| img[y * w + a - k] == 1).count();
        let r = (1..far).take_while(|&k| img[y * w + b + k] == 1).count();
        Some(((a - l) as f32, (b + r) as f32, l.min(r) as f32))
    };
    let rows: Vec<(f32, f32, f32)> = (y0..=y1).filter_map(row).collect();
    if rows.len() < 6 {
        return false;
    }
    let n = rows.len();
    let mid = &rows[n * 2 / 5..=n * 3 / 5];
    let wide = |r: &(f32, f32, f32)| r.1 - r.0 + 1.0;
    let full = mid.iter().all(|r| r.2 >= 0.28 * sp && (1.5 * sp..=2.1 * sp).contains(&wide(r))) && mid.iter().any(|r| wide(r) >= 1.6 * sp);
    // hacia arriba y hacia abajo se estrecha por los dos lados
    let (m, a, b) = (mid[0], rows[0], rows[n - 1]);
    let round = |e: (f32, f32, f32)| e.0 - m.0 >= 0.06 * sp && m.1 - e.1 >= 0.06 * sp;
    // (el 2 de un compás es más estrecho y no es simétrico de arriba abajo)
    let (u, d) = (rows[n / 5], rows[n - 1 - n / 5]);
    let even = (u.0 - d.0).abs() <= 0.14 * sp && (u.1 - d.1).abs() <= 0.14 * sp;
    if full && even && round(a) && round(b) {
        return true;
    }
    // (la de letra manuscrita va inclinada: arriba se mete por la izquierda y abajo por la derecha, y el hueco se estrecha hacia los dos lados)
    let gap = |i: usize| pix.iter().filter(|&&p| p / w == y0 + i).count() as f32;
    let centre = rows[n / 2];
    let slanted = a.0 - centre.0 >= 0.12 * sp && centre.1 - b.1 >= 0.12 * sp && a.1 >= b.1 && a.0 >= b.0 && gap(n / 2) - gap(0) >= 0.2 * sp && gap(n / 2) - gap(n - 1) >= 0.2 * sp;
    if slanted && (0.68 * sp..=0.9 * sp).contains(&((y1 - y0 + 1) as f32)) && mid.iter().all(|r| r.2 >= 0.42 * sp && (1.6 * sp..=2.0 * sp).contains(&wide(r))) {
        return true;
    }
    // (o con una ligadura, una línea adicional u otra cabeza que toca su borde: en esas filas vale el otro lado, y el hueco va
    // inclinado, más a la izquierda por arriba)
    let c = {
        let mut m: Vec<f32> = rows.iter().map(|r| (r.0 + r.1) / 2.0).collect();
        m.sort_by(f32::total_cmp);
        m[m.len() / 2]
    };
    let half: Vec<f32> = rows.iter().map(|r| (c - r.0).min(r.1 - c)).collect();
    let uneven = rows.iter().filter(|r| ((c - r.0) - (r.1 - c)).abs() > 0.16 * sp).count();
    let hole = |y: usize| {
        let (n, sum) = pix.iter().filter(|&&p| p / w == y).fold((0, 0), |(n, sum), &p| (n + 1, sum + p % w));
        sum as f32 / (n as f32).max(1.0)
    };
    ((y1 - y0 + 1) as f32) >= 0.75 * sp && uneven * 3 <= n && gap(n / 2) > gap(0) && gap(n / 2) > gap(n - 1) && hole(y1) - hole(y0) >= 0.15 * sp
        && (n * 2 / 5..=n * 3 / 5).all(|i| rows[i].2 >= 0.4 * sp && (1.5 * sp..=2.1 * sp).contains(&(2.0 * half[i] + 1.0)))
        && (half[n / 5] - half[n - 1 - n / 5]).abs() <= 0.14 * sp && half[n / 2] - half[0] >= 0.06 * sp && half[n / 2] - half[n - 1] >= 0.06 * sp
}

/// Cuña: hueco triangular entre una barra inclinada, una plica y una línea (o la otra barra). Su fila más ancha
/// está en un extremo y la del otro extremo es estrecha; en una cabeza (óvalo) la más ancha está hacia el centro.
fn wedge_shape(pix: &[usize], w: usize, by0: usize, by1: usize) -> bool {
    let n = by1 - by0 + 1;
    let mut lo = vec![usize::MAX; n];
    let mut hi = vec![0usize; n];
    for &p in pix {
        let (x, y) = (p % w, p / w);
        lo[y - by0] = lo[y - by0].min(x);
        hi[y - by0] = hi[y - by0].max(x);
    }
    let wid: Vec<f32> = (0..n).filter(|&r| lo[r] != usize::MAX).map(|r| (hi[r] - lo[r] + 1) as f32).collect();
    let m = wid.len();
    if m < 4 { return false; }
    let k = (m / 4).max(1);
    let (top, bot) = (wid[..k].iter().sum::<f32>() / k as f32, wid[m - k..].iter().sum::<f32>() / k as f32);
    let mx = wid.iter().cloned().fold(0f32, f32::max);
    let mid = wid[k..m - k].iter().cloned().fold(0f32, f32::max);
    // la más ancha en un extremo, el otro extremo estrecho
    let _ = mid;
    let rows: Vec<usize> = (0..n).filter(|&r| lo[r] != usize::MAX).collect();
    let rng = |v: &dyn Fn(usize) -> usize| rows.iter().map(|&r| v(r)).max().unwrap() - rows.iter().map(|&r| v(r)).min().unwrap();
    let (lr, rr) = (rng(&|r| lo[r]), rng(&|r| hi[r]));
    // un lado recto (una plica) y el otro inclinado (una barra)
    let stem_side = m >= 5 && lr.min(rr) == 0 && lr.max(rr) >= 3;
    // paralelogramo inclinado (hueco entre dos barras paralelas): los dos bordes se desplazan en el mismo sentido
    let mono = |v: &dyn Fn(usize) -> usize, s: i64| rows.windows(2).all(|p| s * (v(p[1]) as i64 - v(p[0]) as i64) >= -1);
    let (f, l) = (rows[0], rows[m - 1]);
    let (dl, dr) = (lo[l] as i64 - lo[f] as i64, hi[l] as i64 - hi[f] as i64);
    let sheared = m >= 4 && dl.abs() >= 3 && dr.abs() >= 3 && dl.signum() == dr.signum()
        && mono(&|r| lo[r], dl.signum()) && mono(&|r| hi[r], dl.signum());
    let stem_side = stem_side || sheared;
    stem_side || ((top.max(bot) >= 0.85 * mx) && top.min(bot) <= 0.45 * mx)
}

/// La otra mitad del hueco de una cabeza que tiene una línea en medio: justo al otro lado de esa línea, otro hueco cerrado y
/// de anchura parecida, y entre los dos miden lo que el hueco de una cabeza. Devuelve (área, suma x, suma y, caja).
fn other_half(clean: &[u8], w: usize, h: usize, pix: &[usize], (bx0, by0, bx1, by1): (usize, usize, usize, usize), staves: &[Staff], s: &Staff, tallest: f32) -> Option<(Vec<usize>, f32, f32, (usize, usize, usize, usize))> {
    let sp = s.sp;
    if (by1 - by0 + 1) as f32 > 0.5 * sp {
        return None;
    }
    let thick = (s.line_px.ceil() as usize + 2).min(h);
    for down in [true, false] {
        let edge = if down { by1 } else { by0 };
        let y_line = edge as f32 + if down { 1.0 } else { -1.0 } * (0.5 * s.line_px + 0.5);
        // (una línea adicional a media distancia de dos pentagramas puede ser del otro)
        let off = |s: &Staff| ((y_line - s.top) / s.sp - ((y_line - s.top) / s.sp).round()).abs();
        // (en una foto la línea adicional queda algo corrida: entonces sólo vale en diagonal, porque entre dos barras hay otro blanco igual)
        let on_line = |s: &&Staff| off(s) <= if s.wavy { 0.3 } else { 0.17 };
        let near = |s: &&Staff| staff_of(std::slice::from_ref(*s), bx0 as f32, y_line).is_some();
        let Some(s) = Some(s).filter(on_line).or_else(|| staves.iter().filter(near).find(on_line)) else { continue };
        // píxeles blancos al otro lado de la línea en las columnas del hueco (alguno puede caer ya fuera de la cabeza)
        let starts = pix.iter().filter(|&&p| (p / w).abs_diff(edge) <= 1).filter_map(|&p| {
            let (x, y) = (p % w, p / w);
            let at = |d: usize| if down { y + d } else { y.wrapping_sub(d) };
            let d = (1..=thick + 1).find(|&d| at(d) < h && clean[at(d) * w + x] == 1)?;
            let e = (d + 1..=d + thick).find(|&e| at(e) < h && clean[at(e) * w + x] == 0)?;
            Some(at(e) * w + x)
        });
        // (en una foto, el trazo se come las puntas y las dos mitades ya no comparten ninguna columna: la de abajo empieza algo más a la
        // izquierda)
        let near_side = pix.iter().filter(|&&p| (p / w).abs_diff(edge) <= 1).flat_map(|&p| {
            let (x, y) = (p % w, p / w);
            (1..=(0.5 * sp) as usize).filter_map(move |k| {
                let x = if down { x.checked_sub(k)? } else { x + k };
                let at = |d: usize| if down { y + d } else { y.wrapping_sub(d) };
                let d = (1..=thick + 1).find(|&d| x < w && at(d) < h && clean[at(d) * w + x] == 1)?;
                let e = (d + 1..=d + thick).find(|&e| at(e) < h && clean[at(e) * w + x] == 0)?;
                (d..e).all(|q| clean[at(q) * w + x] == 1).then_some(at(e) * w + x)
            })
        });
        let starts = starts.chain(near_side);
        // (en una foto la línea sale más gorda y se come las puntas de las dos mitades, que ya no comparten columna: la de
        // abajo se busca algo más a la izquierda y la de arriba, algo más a la derecha)
        let aside = pix.iter().filter(|&&p| s.wavy && (p / w).abs_diff(edge) <= 1).flat_map(|&p| {
            let (x, y) = (p % w, p / w);
            let side = (0.4 * sp) as usize;
            (1..=side).filter_map(move |k| {
                let x = if down { x.checked_sub(k)? } else { x + k };
                let y = (1..=2 * thick).map(|d| if down { y + d } else { y.wrapping_sub(d) }).skip_while(|&y| y < h && x < w && clean[y * w + x] == 0).find(|&y| y >= h || x >= w || clean[y * w + x] == 0)?;
                (y < h && x < w).then_some(y * w + x)
            })
        });
        let limit = (0.6 * sp * sp) as usize;
        let mut seen = std::collections::HashSet::new();
        for start in starts.chain(aside) {
            if !seen.insert(start) {
                continue;
            }
            let mut stack = vec![start];
            let mut cells = Vec::new();
            let (mut n, mut sx, mut sy, mut b) = (0usize, 0f32, 0f32, (usize::MAX, usize::MAX, 0usize, 0usize));
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w);
                cells.push(i);
                (n, sx, sy) = (n + 1, sx + x as f32, sy + y as f32);
                b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                if n > limit || x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
                    n = usize::MAX;
                    break;
                }
                for k in [i - 1, i + 1, i - w, i + w] {
                    if clean[k] == 0 && seen.insert(k) {
                        stack.push(k);
                    }
                }
            }
            let (tall, wide) = ((by1.max(b.3) - by0.min(b.1) + 1) as f32, (bx1.max(b.2) - bx0.min(b.0) + 1) as f32);
            // (el hueco va inclinado: la mitad de abajo queda más a la izquierda)
            let shared = bx1.min(b.2) as f32 - bx0.max(b.0) as f32;
            // (en una línea adicional puede quedar tan inclinado que sólo comparten una columna: la de arriba está entera a la derecha)
            let (up, low) = if down { ((bx0, bx1), (b.0, b.2)) } else { ((b.0, b.2), (bx0, bx1)) };
            let ledger = y_line < s.top - 0.5 * sp || y_line > s.bottom + 0.5 * sp;
            // (la rendija entre un silencio y un paréntesis es alta y muy fina; la mitad de un hueco, no)
            let stout = (b.2 - b.0 + 1) as f32 >= 0.42 * (b.3 - b.1 + 1) as f32 && (bx1 - bx0 + 1) as f32 >= 0.42 * (by1 - by0 + 1) as f32;
            let apart = shared < 0.0 && shared >= -0.25 * sp && (0.65 * sp..=0.95 * sp).contains(&tall) && wide <= 1.15 * sp && (n as f32) < 0.2 * sp * sp && (pix.len() as f32) < 0.2 * sp * sp && stout;
            let leaning = (ledger && shared >= 0.0 || apart) && up.0 as f32 >= low.0 as f32 + 0.35 * sp && up.1 as f32 >= low.1 as f32 + 0.35 * sp && wide >= 0.8 * sp;
            // (sin columnas en común: dos mitades parecidas, en diagonal, con sólo la línea entre sus centros)
            let split = || {
                let (n, m) = (n as f32, pix.len() as f32);
                let (ca, cb) = ((sx / n, sy / n), (pix.iter().map(|p| p % w).sum::<usize>() as f32 / m, pix.iter().map(|p| p / w).sum::<usize>() as f32 / m));
                let steps = 24;
                let path: Vec<bool> = (0..=steps).map(|k| k as f32 / steps as f32).map(|t| clean[(ca.1 + (cb.1 - ca.1) * t).round() as usize * w + (ca.0 + (cb.0 - ca.0) * t).round() as usize] == 1).collect();
                let runs = path.windows(2).filter(|p| !p[0] && p[1]).count();
                s.wavy && shared >= -0.35 * sp && n.min(m) >= 0.45 * n.max(m) && n.min(m) >= 0.04 * sp * sp && tall >= 0.55 * sp && (0.8 * sp..=1.25 * sp).contains(&wide)
                    && up.0 as f32 >= low.0 as f32 + 0.3 * sp && up.1 as f32 >= low.1 as f32 + 0.3 * sp && (1..=2).contains(&runs)
            };
            if n <= limit && n as f32 >= 0.04 * sp * sp && tall <= tallest * sp && wide <= 1.4 * sp && ((shared >= 0.12 * sp || leaning) && off(s) <= 0.17 || split()) {
                return Some((cells, sx, sy, b));
            }
        }
    }
    None
}

fn hollow_pass(clean: &[u8], stem_bin: &[u8], w: usize, h: usize, staves: &[Staff], sp: f32, pass: Pass) -> Vec<Hollow> {
    let strict = pass != Pass::Clean;
    // (esas cabezas de trazo fino llevan el hueco más estrecho e inclinado)
    let (min_ring, bulge, tallest): (f32, f32, f32) = match pass {
        Pass::Faint => (0.45, 1.15, 1.08),
        Pass::FaintLines => (0.60, 1.15, 1.0),
        _ => (0.60, 1.35, 0.9),
    };
    // el blanco ya recorrido: con el número del pentagrama, o DONE si el hueco cabía entero en su banda (uno cortado por el
    // borde de la banda puede ser la cabeza de una nota del pentagrama siguiente)
    const DONE: u16 = u16::MAX;
    let mut seen = vec![0u16; w * h];
    let mut out = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for (mark, s) in (1u16..).zip(staves) {
        let ya = (s.top - REACH * s.sp).max(0.0) as usize;
        let yb = ((s.bottom + REACH * s.sp) as usize).min(h - 1);
        let xa = s.x0 as usize;
        let xb = (s.x1 as usize).min(w - 1);
        for y0 in ya..=yb {
            for x0 in xa..=xb {
                let i0 = y0 * w + x0;
                if clean[i0] == 1 || seen[i0] == mark || seen[i0] == DONE {
                    continue;
                }
                // componente blanca (agujero candidato) dentro de la banda del pentagrama
                seen[i0] = mark;
                stack.push(i0);
                let (mut bx0, mut by0, mut bx1, mut by1) = (usize::MAX, usize::MAX, 0usize, 0usize);
                let (mut area, mut sx, mut sy) = (0usize, 0f32, 0f32);
                let mut pix: Vec<usize> = Vec::new();
                let mut touches_edge = false;
                while let Some(i) = stack.pop() {
                    let (x, y) = (i % w, i / w);
                    if x <= xa || x >= xb || y <= ya || y >= yb {
                        touches_edge = true;
                    }
                    bx0 = bx0.min(x);
                    bx1 = bx1.max(x);
                    by0 = by0.min(y);
                    by1 = by1.max(y);
                    area += 1;
                    sx += x as f32;
                    sy += y as f32;
                    if !touches_edge && area <= 4000 {
                        pix.push(i);
                    }
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx < xa as i32 || ny < ya as i32 || nx > xb as i32 || ny > yb as i32 {
                            continue;
                        }
                        let ni = ny as usize * w + nx as usize;
                        if clean[ni] == 0 && seen[ni] != mark && seen[ni] != DONE {
                            seen[ni] = mark;
                            stack.push(ni);
                        }
                    }
                }
                if touches_edge {
                    continue;
                }
                // (cada hueco lo mira el pentagrama más cercano, que es cuyas líneas pueden partirlo)
                let (hx, hy) = (sx / area as f32, sy / area as f32);
                let far = |q: &Staff| (q.top - hy).max(hy - q.bottom).max(0.0);
                if staves.iter().any(|q| hx >= q.x0 && hx <= q.x1 && far(q) < far(s)) {
                    continue;
                }
                pix.iter().for_each(|&i| seen[i] = DONE);
                let bw = (bx1 - bx0 + 1) as f32;
                let bh = (by1 - by0 + 1) as f32;
                // (el hueco de una redonda grande es algo más alto)
                let tall_whole = || pass == Pass::Lines && bh <= 1.02 * sp && pix.len() == area && whole_ring(clean, w, &pix, (by0, by1), s);
                // (y el de una blanca de trazo gordo, estrecho e inclinado, también)
                let tall_half = || matches!(pass, Pass::Lines | Pass::Clean) && bh <= sp && bw <= 0.65 * bh && pix.len() == area && hy > s.top - sp && hy < s.bottom + 0.8 * sp && oval_shape(&pix, w, by0, by1, sp, bulge);
                // (la mitad de un hueco manuscrito partido por la línea mide poco más de un cuarto de espacio en una foto)
                let narrow = bw < 0.3 * sp && !(bw >= 0.2 * sp && bh <= 0.5 * sp && pix.len() == area && other_half(clean, w, h, &pix, (bx0, by0, bx1, by1), staves, s, tallest.max(0.95)).is_some_and(|o| o.0.len() + area >= (0.12 * sp * sp) as usize && (o.3.2 - o.3.0 + 1) as f32 >= 0.2 * sp));
                if narrow || bw > 1.3 * sp || bh < if s.wavy { 0.15 } else { 0.2 } * sp || bh > tallest * sp && !tall_whole() && !tall_half() {
                    continue;
                }
                let pen_ring = || matches!(pass, Pass::Lines | Pass::Clean) && pix.len() == area && pen_half(clean, w, &pix, (by0, by1), sp);
                // la mitad de un hueco partido por una línea puede ser muy pequeña: entonces cuenta con la otra mitad
                let half = if pix.len() == area { other_half(clean, w, h, &pix, (bx0, by0, bx1, by1), staves, s, tallest.max(0.95)) } else { None };
                // (el de una tipografía de trazo gordo; fuera del pentagrama también es así el de una «p»)
                // (inclinado: más a la derecha por arriba que por abajo; el de un sostenido va derecho)
                let leans = || {
                    let mean = |top: bool| {
                        let (n, sum) = pix.iter().filter(|&&p| ((p / w) as f32) < hy - 0.15 * sp && top || (p / w) as f32 > hy + 0.15 * sp && !top).fold((0, 0.0), |(n, sum), &p| (n + 1, sum + (p % w) as f32));
                        sum / (n as f32).max(1.0)
                    };
                    mean(true) - mean(false) >= 0.06 * sp
                };
                let slim = if bw < 0.55 * bh && hy > s.top - sp && hy < s.bottom + 0.8 * sp && leans() { 0.52 } else { 0.55 };
                let whole_area = area + half.as_ref().map_or(0, |o| o.0.len());
                // (las dos en diagonal, o las dos estrechas y una sobre otra, las de una redonda: los blancos entre las barras de unos
                // adornos son anchos y van uno encima del otro)
                let small_pair = s.wavy && half.as_ref().is_some_and(|(_, _, _, b)| {
                    let shift = |p: usize, q: usize| if by0 < b.1 { p as f32 - q as f32 } else { q as f32 - p as f32 };
                    shift(bx0, b.0).min(shift(bx1, b.2)) >= 0.25 * sp || bw.max((b.2 - b.0 + 1) as f32) <= 0.5 * sp
                });
                if bh < 0.2 * sp && !small_pair {
                    continue;
                }
                let (least, least_half) = if small_pair { (0.09, 0.04) } else { (0.13, 0.06) };
                if (whole_area as f32) < least * sp * sp || (area as f32) < least_half * sp * sp || (area as f32) / (bw * bh) < 0.28 || bw / bh < slim && !pen_ring() && !(slim < 0.55 && bw >= 0.5 * bh && pix.len() == area && oval_shape(&pix, w, by0, by1, sp, bulge)) {
                    continue;
                }
                let wedge = pix.len() == area && wedge_shape(&pix, w, by0, by1);
                // (la línea adicional que cruza una blanca ligada: el óvalo lo forman las dos mitades)
                let split_oval = || half.as_ref().is_some_and(|(cells, _, _, b)| {
                    let both: Vec<usize> = pix.iter().chain(cells).copied().collect();
                    oval_shape(&both, w, by0.min(b.1), by1.max(b.3), sp, bulge)
                });
                let thick_ring = || pass == Pass::Lines && pix.len() == area && whole_ring(clean, w, &pix, (by0, by1), s);
                // (el blanco entre una ligadura y la plica de un adorno, cerrado por la línea de arriba o la de abajo, es un
                // triángulo: lo más ancho es la fila que toca esa línea; una cabeza se estrecha hacia las dos)
                if matches!(pass, Pass::Lines) && half.is_none() && bh >= 0.7 * sp {
                    let width = |y: usize| {
                        let (a, b) = pix.iter().filter(|&&p| p / w == y).fold((usize::MAX, 0), |(a, b), &p| (a.min(p % w), b.max(p % w)));
                        if a == usize::MAX { 0 } else { b - a + 1 }
                    };
                    let most = (by0..=by1).map(width).max().unwrap_or(0) as f32;
                    let (top, foot) = (width(by0) as f32, width(by1) as f32);
                    if top.max(foot) >= 0.93 * most && top.min(foot) <= 0.6 * most {
                        continue;
                    }
                }
                if strict && !thick_ring() && !pen_ring() && ((area as f32) / (bw * bh) > 0.85 || pix.len() != area || !oval_shape(&pix, w, by0, by1, sp, bulge) && !split_oval()) {
                    continue;
                }
                if strict && pix.len() == area && straight_sides(clean, w, &pix, (by0, by1), sp) {
                    continue;
                }
                // (ni el blanco entre una barra de compás y la cabeza que va pegada a ella, cerrado arriba y abajo por dos líneas)
                if strict && pix.len() == area && beside_barline(clean, w, h, &pix, (by0, by1), s) {
                    continue;
                }
                // (las dos paredes iguales y gruesas son las de una redonda)
                // (en alguna fila: en la del centro puede quedar un resto de la línea)
                let wall_rows = |most: f32| ((hy as usize).saturating_sub(2)..=(hy as usize + 2).min(by1)).filter(|&y| {
                    let xs = || pix.iter().filter(|&&p| p / w == y).map(|p| p % w);
                    let (Some(a), Some(b)) = (xs().min(), xs().max()) else { return false };
                    let l = (1..=a).take_while(|&k| clean[y * w + a - k] == 1).count() as f32;
                    let r = (b + 1..w).take_while(|&x| clean[y * w + x] == 1).count() as f32;
                    l.min(r) >= 0.5 * sp && (l - r).abs() <= 0.15 * sp && (1.6 * sp..=most * sp).contains(&(l + r + (b - a + 1) as f32))
                }).count();
                let walls = || pix.len() == area && wall_rows(2.1) >= 1;
                // (en una foto las paredes engordan: entonces, en casi todas las filas)
                // (y con forma de óvalo: el blanco de un silencio no la tiene; ni los palos de una cuadrada a los lados)
                let wide_walls = || s.wavy && pix.len() == area && wall_rows(2.2) >= 4 && oval_shape(&pix, w, by0, by1, sp, 1.2) && {
                    let (row, reach) = (hy as usize * w, (1.35 * sp) as usize);
                    let free = |a: usize, b: usize| b < w && (a..=b).all(|x| clean[row + x] == 0);
                    let c = hx as usize;
                    c > reach && free(c - reach, c - (1.15 * sp) as usize) && free(c + (1.15 * sp) as usize, c + reach)
                };
                // entre dos líneas del pentagrama, el hueco de una cabeza va inclinado: arriba a la derecha, abajo a la izquierda
                // (los de plicas, barras y becuadros tienen los lados verticales)
                // (el de una redonda va derecho o inclinado hacia el otro lado)
                if pass == Pass::FaintLines && !wide_walls() {
                    let side = |y: usize| pix.iter().filter(|&&p| p / w == y).map(|&p| p % w).fold((usize::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
                    let (t, b) = (side(by0), side(by1));
                    if (t.0 as f32) < b.0 as f32 + 0.1 * sp || (t.1 as f32) < b.1 as f32 + 0.2 * sp {
                        continue;
                    }
                }
                // anillo oscuro alrededor del hueco
                let mut ring = 0usize;
                let mut dark = 0usize;
                let mut inhole = std::collections::HashSet::with_capacity(pix.len());
                for &p in &pix {
                    inhole.insert(p);
                }
                let r = 3isize;
                let mut seen_ring = std::collections::HashSet::new();
                for &p in &pix {
                    let (x, y) = ((p % w) as isize, (p / w) as isize);
                    for dy in -r..=r {
                        for dx in -r..=r {
                            let (nx, ny) = (x + dx, y + dy);
                            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                                continue;
                            }
                            let ni = ny as usize * w + nx as usize;
                            if inhole.contains(&ni) || !seen_ring.insert(ni) {
                                continue;
                            }
                            ring += 1;
                            if clean[ni] == 1 {
                                dark += 1;
                            }
                        }
                    }
                }
                if ring == 0 || (dark as f32) / (ring as f32) < min_ring {
                    continue;
                }
                // cabeza en «x» (percusión) pegada a un trémolo: el hueco es el ángulo de arriba del aspa, y por debajo del cruce
                // sus brazos se vuelven a abrir
                if strict && half.is_some() && (dark as f32) < 0.66 * ring as f32 {
                    let bottom = half.as_ref().map_or(by1, |o| by1.max(o.3.3));
                    let mid = (bx0 + bx1) / 2;
                    let (near, far) = ((0.15 * sp).ceil() as usize, (0.7 * sp) as usize);
                    let open = |y: usize| {
                        let on = |xa: usize, xb: usize| (xa..=xb).any(|x| x < w && clean[y * w + x] == 1);
                        clean[y * w + mid] == 0 && on(mid.saturating_sub(far), mid.saturating_sub(near)) && on(mid + near, mid + far)
                    };
                    let rows = bottom + (0.4 * sp) as usize..=(bottom + (0.6 * sp).ceil() as usize).min(h - 1);
                    if rows.filter(|&y| open(y)).count() >= 2 {
                        continue;
                    }
                }
                let cx = sx / area as f32;
                let cy = sy / area as f32;
                let e = 3usize;
                let hd = Hollow {
                    wedge,
                    ring: thick_ring() || walls(),
                    pen: pen_ring(),
                    cx,
                    cy,
                    x0: bx0.saturating_sub(e),
                    y0: by0.saturating_sub(e),
                    x1: bx1 + e,
                    y1: by1 + e,
                };
                // blancas: con plica; redondas: sin plica (el hueco es una elipse achatada)
                let comp = Comp { x0: hd.x0, y0: hd.y0, x1: hd.x1, y1: hd.y1, area, sx, sy, wide_scan: true };
                let aspect = bw / bh;
                // redonda: sin plica, pero el cuerpo oscuro que rodea al hueco mide 1.2–2 sp de ancho
                // (o el hueco es ya por sí solo un óvalo entero del ancho de una cabeza, con las paredes más finas)
                let round = bw >= 1.1 * sp && bh >= 0.65 * sp && pix.len() == area && oval_shape(&pix, w, by0, by1, sp, 1.35);
                let body = |row: usize| {
                    let mut l = 0usize;
                    while bx0 > l + 1 && clean[row * w + bx0 - 1 - l] == 1 && l < (2.0 * sp) as usize {
                        l += 1;
                    }
                    let mut r = 0usize;
                    while bx1 + 1 + r < w && clean[row * w + bx1 + 1 + r] == 1 && r < (2.0 * sp) as usize {
                        r += 1;
                    }
                    // (la misma nota en la otra voz, con cabeza maciza, puede ir pegada a un lado: esa pared es la de la otra)
                    let (thin, thick) = (l.min(r) as f32, l.max(r) as f32);
                    // (la barra que cierra un hueco entre barras es más delgada que una cabeza)
                    let head = |x: usize| {
                        let near = (1.3 * sp) as usize;
                        runs_in(clean, w, x, row.saturating_sub(near), (row + near).min(h - 1)).iter().any(|&(a, b)| a <= row && b >= row && (0.75 * sp..=1.3 * sp).contains(&((b - a + 1) as f32)))
                    };
                    let middle = if l > r { bx0 - 1 - l / 2 } else { (bx1 + 1 + r / 2).min(w - 1) };
                    // (y el otro lado es su propio borde, con la plica hacia un solo lado: un palo que lo atraviesa es de otra nota)
                    let rim = if l > r { bx1 + 1..=(bx1 + r).min(w - 1) } else { bx0 - l..=bx0 - 1 };
                    let far = (0.7 * sp) as usize;
                    let through = rim.clone().any(|x| runs_in(clean, w, x, row.saturating_sub(2 * far), (row + 2 * far).min(h - 1)).iter().any(|&(a, b)| a + far <= row && b >= row + far));
                    if thin <= 0.45 * sp && (1.0 * sp..=2.1 * sp).contains(&thick) && head(middle) && !through && pix.len() == area && oval_shape(&pix, w, by0, by1, sp, 1.35) {
                        (l, r) = (l.min(r), l.min(r));
                    }
                    // (dos redondas pegadas, una de cada voz: la pared del medio es la de las dos)
                    if thin > 0.25 * sp && thick > 1.5 * thin && thick <= 2.6 * thin && (l + r) as f32 + bw > 2.0 * sp {
                        (l, r) = (l.min(r), l.min(r));
                    }
                    // (dos blancas del mismo acorde, una a cada lado de la plica: la pared llega hasta la plica, lo que sigue es la otra)
                    let stem_at = |x: usize| runs_in(stem_bin, w, x, row.saturating_sub((3.0 * sp) as usize), (row + (3.0 * sp) as usize).min(h - 1)).iter().any(|&(a, b)| a <= row + far && b + far >= row && (b - a + 1) as f32 >= 2.4 * sp);
                    if l.max(r) as f32 > 0.6 * sp && l.min(r) as f32 <= 0.6 * sp && pix.len() == area && oval_shape(&pix, w, by0, by1, sp, 1.35) {
                        let reach = (0.5 * sp) as usize;
                        if l > r {
                            if let Some(x) = (bx0.saturating_sub(reach)..bx0).rev().find(|&x| stem_at(x)) {
                                l = bx0 - x;
                            }
                        } else if let Some(x) = (bx1 + 1..=(bx1 + reach).min(w - 1)).find(|&x| stem_at(x)) {
                            r = x - bx1;
                        }
                    }
                    let span = (l + r) as f32 + bw;
                    (span, l as f32 > 0.25 * sp && r as f32 > 0.25 * sp || round && l as f32 > 0.12 * sp && r as f32 > 0.12 * sp)
                };
                // (la panza de una clave de sol pequeña mide lo mismo que una redonda ancha, pero no es un óvalo; ni el hueco entre dos corchetes)
                let fits = |span: f32| span >= 1.0 * sp && (span <= 2.0 * sp || span <= 2.05 * sp && (cy < s.top - 0.8 * sp || cy > s.bottom + 0.8 * sp || pix.len() == area && oval_shape(&pix, w, by0, by1, sp, 1.35)) || span <= 2.1 * sp && bw >= 0.65 * sp && thick_ring() || strict && span <= 2.2 * sp && wide_walls()
                    // (el desenfoque de una foto engorda las paredes)
                    || s.wavy && span <= 2.2 * sp && pix.len() == area && oval_shape(&pix, w, by0, by1, sp, 1.35));
                let mut whole = body(cy.round() as usize);
                if !fits(whole.0) {
                    // el centro cae en una línea del pentagrama que no se ha podido borrar entre la cabeza y el signo de al
                    // lado (un bemol): se mide en la fila del hueco más cercana que quede fuera de la línea
                    let on_line = |y: usize| {
                        let k = (y as f32 - s.top) / s.sp;
                        (k - k.round()).abs() * s.sp <= 0.5 * s.line_px + 1.0
                    };
                    if on_line(cy.round() as usize) {
                        if let Some(y) = (by0..=by1).filter(|&y| !on_line(y)).min_by_key(|&y| y.abs_diff(cy.round() as usize)) {
                            whole = body(y);
                        }
                    }
                }
                let _ = aspect;
                let _ = &comp;
                let (span, thick) = whole;
                let span_ok = fits(span);
                let stem = has_stem(stem_bin, w, h, &comp, cy, sp);
                // (el ángulo de una línea en zigzag de un trino, cerrado por la línea del pentagrama, es un triángulo sin plica)
                // (y uno tan grande no cabe en una cabeza: es el blanco entre un silencio, el ♯ de la nota y las líneas)
                let vast = pix.len() == area && area as f32 > 0.75 * sp * sp && !oval_shape(&pix, w, by0, by1, sp, 1.35);
                if wedge && vast && !walls() && !wide_walls() && !thick_ring() && !pen_ring() {
                    continue;
                }
                if strict && wedge && !stem && half.is_none() && !walls() && !wide_walls() && !thick_ring() {
                    continue;
                }
                if span_ok && (stem || thick) {
                    // una línea del pentagrama (o adicional) que cruza la cabeza parte el hueco en dos: la altura es la de la
                    // cabeza entera, no la de la mitad que se ha visto
                    if let Some((cells, sx2, sy2, b)) = half {
                        let n = (area + cells.len()) as f32;
                        out.push(Hollow { wedge: false, ring: false, pen: false, cx: (sx + sx2) / n, cy: (sy + sy2) / n, x0: hd.x0.min(b.0.saturating_sub(e)), y0: hd.y0.min(b.1.saturating_sub(e)), x1: hd.x1.max(b.2 + e), y1: hd.y1.max(b.3 + e) });
                        continue;
                    }
                    out.push(hd);
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ clave y armadura

/// Reconoce la clave (Sol, Fa en 4.ª, Do en 3.ª o en 4.ª) y la armadura al comienzo de un pentagrama.
/// `first_x`: x de la primera nota del pentagrama (infinito si no hay ninguna).
fn detect_clef_key(bin: &[u8], clean: &[u8], w: usize, h: usize, comps: &[Comp], st: &Staff, first_x: f32) -> (Option<String>, Option<i32>) {
    let sp = st.sp;
    let ya = ((st.top - 3.6 * sp).max(0.0)) as usize;
    let yb = (((st.bottom + 3.6 * sp) as usize).min(h - 1)).max(ya);
    let xa = st.x0.max(0.0) as usize;
    let xmax = if first_x.is_finite() { first_x - 0.4 * sp } else { st.x0 + 12.0 * sp };
    let next = if first_x.is_finite() { (first_x - 0.6 * sp) as usize } else { usize::MAX };
    let xe = (xmax.min(st.x1).min(st.x0 + 14.0 * sp) as usize).min(w - 1);
    if xe <= xa + (3.0 * sp) as usize {
        return (None, None);
    }
    // La línea que une los pentagramas va pegada al borde, y la punta de su corchete puede llegar hasta la clave: se
    // empieza donde, dentro del pentagrama, acaba la línea
    let inside = |x: usize| (st.top as usize..=(st.bottom as usize).min(h - 1)).filter(|&y| clean[y * w + x] == 1).count() as f32;
    let start = xa;
    let line = (xa..(xa + (0.5 * sp) as usize).min(xe)).find(|&x| inside(x) >= 3.5 * sp);
    let xa = line.and_then(|l| (l..(l + (0.9 * sp) as usize).min(xe)).find(|&x| inside(x) == 0.0)).unwrap_or(xa);
    let cut = xa > start;
    // columnas con tinta -> grupos separados por huecos
    let groups = ink_groups(clean, w, (xa, xe), (ya, yb), ((0.12 * sp) as usize).max(2));
    // alto de tinta de cada grupo
    let rows = |(a, b): (usize, usize)| -> (usize, usize) {
        let mut y0 = usize::MAX;
        let mut y1 = 0;
        for y in ya..=yb {
            if (a..=b).any(|x| clean[y * w + x] == 1) {
                y0 = y0.min(y);
                y1 = y;
            }
        }
        (y0, y1)
    };
    // grupos útiles: se descartan barras finas (barra de sistema) y puntos sueltos
    let mut useful: Vec<(usize, usize)> = groups.into_iter().filter(|&(a, b)| {
        let width = (b - a + 1) as f32;
        let (y0, y1) = rows((a, b));
        let height = (y1.saturating_sub(y0) + 1) as f32;
        !(width < 0.45 * sp && height > 3.0 * sp) && !(height < 1.7 * sp)
    }).collect();
    // Tesitura dibujada antes de la clave (la nota más aguda y la más grave unidas, a veces con su alteración): son
    // grupos estrechos, y la clave de sol viene justo detrás
    let wide = |g: &(usize, usize)| (g.1 - g.0 + 1) as f32 / sp;
    if let Some(k) = useful.iter().position(|g| wide(g) >= 1.8).filter(|&k| k > 0) {
        let (y0, y1) = rows(useful[k]);
        let treble = y1.saturating_sub(y0) as f32 >= 5.8 * sp && y0 as f32 <= st.top - 0.8 * sp && y1 as f32 >= st.bottom + 0.5 * sp;
        // (y lo que va delante de una clave de fa puede ser el corchete que une los pentagramas, más alto que ellos)
        let (b0, b1) = rows(useful[0]);
        let bass = b1.saturating_sub(b0) as f32 >= 5.0 * sp && (2.4..=3.9).contains(&(y1.saturating_sub(y0) as f32 / sp)) && (y0 as f32 - st.top).abs() <= 0.4 * sp;
        if (treble || bass) && useful[k].0 as f32 - st.x0 <= 8.0 * sp {
            useful.drain(..k);
        }
    }
    // Clave de do: sus dos palos pueden ser grupos aparte
    if let Some((k, _, x1)) = c_clef(bin, clean, w, h, st, (xa, (xa + (4.0 * sp) as usize).min(xe))) {
        let groups: Vec<_> = useful.into_iter().filter(|g| g.0 > x1).collect();
        let (key, _, _) = read_key(bin, clean, w, st, (ya, yb), Some(k), &groups, x1, next, None);
        return (Some(k.to_string()), Some(key));
    }
    // En un escaneo manda el dibujo de la clave; si se parece casi igual a las dos, las reglas de abajo
    let drawn = if st.wavy && !st.worn { clef::opening(bin, w, h, (st.x0, st.top, sp), None).filter(|c| c.1 >= 0.3) } else { None };
    let by_drawing = |(kind, _, _, end): (&'static str, f32, f32, f32)| {
        let end = end.max(0.0) as usize;
        let after: Vec<_> = useful.iter().copied().filter(|g| g.1 as f32 > end as f32 + 0.2 * sp).map(|g| (g.0.max(end.saturating_sub((0.3 * sp) as usize)), g.1)).collect();
        let (key, _, _) = read_key(bin, clean, w, st, (ya, yb), Some(kind), &after, end, next, None);
        (Some(kind.to_string()), Some(key))
    };
    if let Some(c) = drawn.filter(|c| c.2 >= 0.05) {
        return by_drawing(c);
    }
    let read = clef_by_rules(bin, clean, w, comps, st, useful.clone(), (ya, yb), next, cut);
    if read.0.is_none() { drawn.map_or(read, by_drawing) } else { read }
}

/// La clave y la armadura por la forma y la altura de los grupos de tinta `useful` del comienzo de la línea.
#[allow(clippy::too_many_arguments)]
fn clef_by_rules(bin: &[u8], clean: &[u8], w: usize, comps: &[Comp], st: &Staff, useful: Vec<(usize, usize)>, (ya, yb): (usize, usize), next: usize, cut: bool) -> (Option<String>, Option<i32>) {
    let sp = st.sp;
    let rows = |(a, b): (usize, usize)| -> (usize, usize) {
        let inked = |y: &usize| (a..=b).any(|x| clean[y * w + x] == 1);
        ((ya..=yb).find(inked).unwrap_or(usize::MAX), (ya..=yb).rev().find(inked).unwrap_or(0))
    };
    let mut it = useful.into_iter();
    let Some(cg) = it.next() else { return (None, None) };
    // (sin su borde izquierdo si se ha quitado la línea: ahí puede quedar la punta del corchete)
    let (cy0, cy1) = rows((if cut { cg.0 + (cg.1 - cg.0) / 4 } else { cg.0 }, cg.1));
    let ch = ((cy1 - cy0 + 1) as f32) / sp;
    let mut groups: Vec<_> = it.collect();
    let mut end = cg.1;
    // (los dos puntos de la clave de fa bastan: el número del compás o lo que haya entre dos pentagramas puede alargar su
    // columna, y en un escaneo puede salir partida)
    let dots = bass_dots(comps, st, (cg.0 as f32 + 0.8 * sp, cg.0 as f32 + 3.2 * sp)).filter(|_| ch >= 1.5);
    // (la de fa en 3.ª de los bajos antiguos: el mismo dibujo una línea más abajo, y se lee igual que la de do en 5.ª)
    let third = || {
        let low = (2.4..=3.9).contains(&ch) && (cg.1 - cg.0 + 1) as f32 >= 1.0 * sp && (0.6..=1.6).contains(&((cy0 as f32 - st.top) / sp));
        dots_around(comps, st, (cg.0 as f32 + 0.8 * sp, cg.0 as f32 + 3.2 * sp), 2.0).filter(|_| low)
    };
    let clef = if let (None, Some((_, x1))) = (dots, third()) {
        groups.retain(|g| g.0 > x1);
        end = end.max(x1);
        Some("baritone".to_string())
    } else if let Some((_, x1)) = dots {
        groups.retain(|g| g.0 > x1);
        end = end.max(x1);
        Some("bass".to_string())
    } else if ch >= 5.2 {
        Some("treble".to_string())
    } else if (2.4..=3.9).contains(&ch) && (cg.1 - cg.0 + 1) as f32 >= 1.0 * sp {
        Some("bass".to_string())
    } else {
        None
    };
    if clef.is_none() {
        return (None, None);
    }

    let (key, _, _) = read_key(bin, clean, w, st, (ya, yb), clef.as_deref(), &groups, end, next, None);
    (clef, Some(key))
}

/// Las armaduras de un escaneo, por el dibujo de sus signos: la misma para todos los pentagramas de un sistema. Lo que han leído las reglas
/// de `read_key`, que casi nunca se inventan un signo pero se dejan muchos, cuenta como un voto.
fn keys_by_drawing(bin: &[u8], bin_line: &[u8], w: usize, h: usize, staves: &mut [Staff]) {
    if !staves.iter().any(|s| s.wavy && !s.worn) {
        return;
    }
    let mut joined = staves.to_vec();
    mark_joined(bin_line, w, h, &mut joined);
    let mut a = 0;
    while a < staves.len() {
        let b = (a..staves.len()).find(|&i| !joined[i].joined).unwrap_or(staves.len() - 1);
        let seen: Vec<[f32; 15]> = (a..=b)
            .filter_map(|i| {
                let s = &staves[i];
                let kind = s.clef.as_deref().filter(|k| matches!(*k, "treble" | "bass"))?;
                let (_, _, _, end) = clef::opening(bin, w, h, (s.x0, s.top, s.sp), Some(kind)).filter(|c| c.1 >= 0.3)?;
                let mut like = clef::keys(bin, w, h, (s.x0, s.top, s.sp), end, &|sharp, k| key_line(Some(kind), sharp, k));
                if let Some(k) = s.key.filter(|&k| k != 0 && k.abs() <= 7) {
                    like[(k + 7) as usize] += 0.3;
                }
                Some(like)
            })
            .collect();
        let sum = |k: usize| seen.iter().map(|s| s[k]).sum::<f32>();
        if let Some(k) = (0..15).filter(|_| !seen.is_empty()).max_by(|&p, &q| sum(p).total_cmp(&sum(q))) {
            // (una clave de do lleva la misma armadura)
            staves[a..=b].iter_mut().filter(|s| s.clef.is_some()).for_each(|s| s.key = Some(k as i32 - 7));
        }
        a = b + 1;
    }
}

/// Signos de una armadura, de izquierda a derecha, en los grupos de tinta que siguen a `prev_end`: (armadura, becuadros, x final).
/// Con `old`, la armadura anterior, valen también los becuadros que la quitan. Un signo pegado a la nota siguiente, que
/// empieza en `next`, es una alteración suya y no cuenta.
#[allow(clippy::too_many_arguments)]
fn read_key(bin: &[u8], clean: &[u8], w: usize, st: &Staff, (ya, yb): (usize, usize), clef: Option<&str>, groups: &[(usize, usize)], mut prev_end: usize, next: usize, old: Option<i32>) -> (i32, i32, usize) {
    let sp = st.sp;
    // armadura: plicas verticales (≥1.3 sp) agrupadas por columnas. Dos plicas muy juntas son un
    // sostenido; una plica aislada y larga (≥2.2 sp) es un bemol. Una plica corta aislada
    // (el «4» de un compás) o un grupo sin plicas cierran la armadura.
    let need = (1.3 * sp) as usize;
    let flat_need = (2.0 * sp) as usize;
    let mut sharp_kind: Option<bool> = None;
    let mut n = 0i32;
    let mut naturals = 0i32;
    let mut end = prev_end;
    'outer: for &g in groups {
        let gap_px = g.0 as f32 - prev_end as f32;
        let max_gap = if n + naturals == 0 { 2.0 * sp } else { 0.9 * sp };
        // (los signos pueden tocarse y formar un solo grupo; cada uno se comprueba después por su sitio)
        // (siete sostenidos juntos pasan de 7,5; a mitad de línea, algo tan ancho puede ser un silencio de varios compases)
        let widest = if old.is_none() { 8.5 } else { 7.5 };
        if gap_px > max_gap || (g.1 - g.0 + 1) as f32 > widest * sp {
            break;
        }
        prev_end = g.1;
        let mut cl: Vec<(f32, usize)> = Vec::new(); // (x, longitud máxima)
        let mut cur: Option<(usize, usize, usize)> = None; // (x inicial, x final, mejor)
        for x in g.0..=g.1 + 1 {
            let mut run = 0;
            let mut best = 0;
            if x <= g.1 {
                for y in ya..=yb {
                    if bin[y * w + x] == 1 {
                        run += 1;
                        best = best.max(run);
                    } else {
                        run = 0;
                    }
                }
            }
            if best >= need {
                cur = Some(match cur {
                    Some((a, _, b0)) => (a, x, b0.max(best)),
                    None => (x, x, best),
                });
            } else if let Some((a, e, b0)) = cur.take() {
                cl.push(((a + e) as f32 / 2.0, b0));
            }
        }
        // compás (cifras apiladas que ocupan justo el pentagrama; encima puede haber texto, que no cuenta)
        let row = |y: usize| (g.0..=g.1).any(|x| clean[y * w + x] == 1);
        let (mut gy0, mut gy1) = ((st.top + 0.5 * sp) as usize, (st.bottom - 0.5 * sp) as usize);
        if row(gy0) && row(gy1) {
            while gy0 > ya && row(gy0 - 1) {
                gy0 -= 1;
            }
            while gy1 < yb && row(gy1 + 1) {
                gy1 += 1;
            }
            if (gy0 as f32 - st.top).abs() < 0.3 * sp && (gy1 as f32 - st.bottom).abs() < 0.3 * sp {
                break;
            }
        }
        if cl.is_empty() {
            break;
        }
        let mut i = 0;
        while i < cl.len() {
            let pair = i + 1 < cl.len() && cl[i + 1].0 - cl[i].0 < 0.65 * sp;
            let sharp = if pair {
                true
            } else if cl[i].1 >= flat_need {
                false
            } else {
                break 'outer;
            };
            {
                // cada signo va siempre en su sitio (si no, es un adorno, una nota u otra cosa): altura desde la línea de
                // arriba (key_line)
                // (se mide en sus propios palos: el signo siguiente puede meterse encima de sus bordes)
                let run = |x: usize| {
                    let (mut best, mut s) = ((0usize, 0usize), None);
                    for y in ya..=yb + 1 {
                        match (y <= yb && bin[y * w + x] == 1, s) {
                            (true, None) => s = Some(y),
                            (false, Some(a)) => {
                                if y - a > best.1 - best.0 {
                                    best = (a, y);
                                }
                                s = None;
                            }
                            _ => {}
                        }
                    }
                    best
                };
                // (el palo mide 2–3 px y su borde puede estar cortado: la mejor de las dos columnas del centro)
                let stick = |x: f32| [run(x.floor() as usize), run(x.ceil() as usize)].into_iter().max_by_key(|r| r.1 - r.0).unwrap_or((0, 0));
                let s0 = stick(cl[i].0);
                let s1 = if pair { stick(cl[i + 1].0) } else { s0 };
                let center = (s0.0 + s0.1 + s1.0 + s1.1) as f32 / 4.0;
                // becuadro que quita un signo de la armadura anterior: su palo izquierdo sube y el derecho baja
                let lean = (s1.0 + s1.1) as f32 / 2.0 - (s0.0 + s0.1) as f32 / 2.0;
                if let (true, Some(old)) = (pair && lean >= 0.35 * sp, old) {
                    let own = |k: usize| (center - st.top - key_line(clef, old > 0, k) * sp).abs() <= 0.5 * sp;
                    if naturals >= old.abs() || !(0..old.unsigned_abs() as usize).any(own) {
                        if i > 0 {
                            (n, naturals) = (0, 0);
                        }
                        break 'outer;
                    }
                    // (el último de tres o más, los de la armadura entera, puede quedar algo más cerca)
                    let last = naturals >= 2 && naturals + 1 == old.abs();
                    if (next as f32) < cl[i + 1].0 + if last { 0.65 } else { 0.8 } * sp {
                        if gap_px < 0.45 * sp {
                            (n, naturals) = (0, 0); // varias alteraciones en columnas, las de un acorde
                        }
                        break 'outer;
                    }
                    naturals += 1;
                    i += 2;
                    // (sin la ligadura que toca el último)
                    end = if last { g.1.min((cl[i - 1].0 + 0.2 * sp) as usize) } else { g.1 };
                    continue;
                }
                // (el palo del bemol sube desde la panza: su centro queda más arriba)
                let line = key_line(clef, sharp, n as usize) - if sharp { 0.0 } else { 0.55 };
                let place = st.top + line * sp;
                // el bemol lleva la panza pegada al palo, por la derecha y abajo; los dos palos del sostenido miden casi lo mismo
                let shape = if sharp {
                    [s0, s1].iter().all(|s| (1.6 * sp..=3.6 * sp).contains(&((s.1 - s.0) as f32)))
                } else {
                    let bowl = |a: f32, b: f32| {
                        let (y0, y1) = ((s0.1 as f32 - a * sp).max(0.0) as usize, (s0.1 as f32 - b * sp).max(0.0) as usize);
                        let (x0, x1) = ((cl[i].0 + 0.25 * sp) as usize, ((cl[i].0 + 0.75 * sp) as usize).min(w - 1));
                        (y0..=y1).map(|y| (x0..=x1).filter(|&x| clean[y * w + x] == 1).count()).sum::<usize>() as f32 / ((y1 + 1 - y0) * (x1 + 1 - x0)) as f32
                    };
                    (s0.1 - s0.0) as f32 <= 3.4 * sp && bowl(1.25, 0.2) >= if n == 0 { 0.25 } else { 0.18 } && bowl(2.1, 1.6) <= 0.35
                };
                if !shape || (center - place).abs() > 0.6 * sp {
                    if old.is_some() && i > 0 {
                        (n, naturals) = (0, 0); // pegado a otro que no está en su sitio: las alteraciones de un acorde
                    }
                    break 'outer;
                }
            }
            match sharp_kind {
                None => sharp_kind = Some(sharp),
                Some(k) if k != sharp => break 'outer,
                _ => {}
            }
            if (next as f32) < if pair { cl[i + 1].0 + 0.8 * sp } else { cl[i].0 + 1.3 * sp } {
                if old.is_some() && gap_px < 0.45 * sp {
                    (n, naturals) = (0, 0);
                }
                break 'outer;
            }
            n += 1;
            end = g.1;
            i += if pair { 2 } else { 1 };
            if n >= 7 {
                break 'outer;
            }
        }
    }
    (if sharp_kind == Some(false) { -n } else { n }, naturals, end)
}

/// Cambios de armadura a mitad de línea: van justo detrás de una barra de compás y separados de la nota siguiente (los signos
/// pegados a una nota son alteraciones suyas). `heads`: borde izquierdo de cada cabeza del pentagrama; `key`: la armadura del comienzo.
fn key_changes(bin: &[u8], clean: &[u8], w: usize, h: usize, st: &Staff, heads: &[usize], bracketed: &[Sign], key: i32) -> Vec<(f32, i32)> {
    let sp = st.sp;
    let ya = (st.top - 2.0 * sp).max(0.0) as usize;
    let yb = ((st.bottom + 1.5 * sp) as usize).min(h - 1);
    let mut now = key;
    let mut out = Vec::new();
    for &b in &st.barlines {
        let Some(next) = heads.iter().copied().filter(|&x| x as f32 > b).min() else { break };
        if b < st.x0 + 3.0 * sp {
            continue;
        }
        // (una armadura no va entre paréntesis)
        if bracketed.iter().any(|g| g.x0 as f32 > b && g.x1 < next + (0.5 * sp) as usize && g.center > st.top - 2.0 * sp && g.center < st.bottom + 2.0 * sp) {
            continue;
        }
        // (detrás de los signos puede venir otra barra, la que abre una repetición)
        let bar = st.barlines.iter().copied().filter(|&c| c > b + 0.8 * sp && c < next as f32).fold(f32::MAX, f32::min);
        let (stop, next) = if bar < f32::MAX { ((bar - 0.35 * sp) as usize, usize::MAX) } else { (next.saturating_sub(1), next) };
        // (desde donde acaba la barra, que puede ser doble o gruesa)
        let full = |x: usize| (st.top as usize..=st.bottom as usize).filter(|&y| bin[y * w + x] == 1).count() as f32 >= 0.9 * (st.bottom - st.top);
        let from = (b as usize..(b + 0.8 * sp) as usize).filter(|&x| x < w && full(x)).max().unwrap_or(b as usize);
        let mut groups = ink_groups(clean, w, (from + 2, stop), (ya, yb), ((0.12 * sp) as usize).max(2));
        // (sin motas ni restos de líneas y ligaduras, más bajos que cualquier signo)
        let tall = |&(a, b): &(usize, usize)| (ya..=yb).filter(|&y| (a..=b).any(|x| clean[y * w + x] == 1)).count() as f32 >= 1.7 * sp;
        groups.retain(tall);
        let (k, naturals, end) = read_key(bin, clean, w, st, (ya, yb), clef_at(st, from as f32), &groups, from, next, Some(now));
        // (sólo con becuadros se quita la armadura entera: uno suelto es la alteración de una nota)
        if k == 0 && (naturals == 0 || naturals < now.abs()) {
            continue;
        }
        // (pegado a la nota que sigue, también es suyo: detrás de una armadura hay más sitio)
        if next < usize::MAX && (next as f32 - end as f32) < if naturals >= 3 && naturals == now.abs() { 0.45 } else { 0.6 } * sp {
            continue;
        }
        // (pegado a una nota de adorno, el signo es suyo)
        if groups.iter().any(|g| g.0 > end && ((g.0 - end) as f32) < 0.35 * sp) {
            continue;
        }
        if k != now {
            out.push((end as f32, k));
            now = k;
        }
    }
    out
}

/// Grupos de columnas con tinta entre `xa` y `xe`, separados por más de `gap` columnas vacías.
fn ink_groups(clean: &[u8], w: usize, (xa, xe): (usize, usize), (ya, yb): (usize, usize), gap: usize) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for x in (xa..=xe.min(w - 1)).filter(|&x| (ya..=yb).any(|y| clean[y * w + x] == 1)) {
        match groups.last_mut() {
            Some(g) if x - g.1 <= gap + 1 => g.1 = x,
            _ => groups.push((x, x)),
        }
    }
    groups
}

/// Entre dos pentagramas, una cabeza es del que le llega con sus líneas adicionales, aunque el otro (`near`) esté más cerca.
fn by_ledgers(bin: &[u8], bin_line: &[u8], w: usize, h: usize, staves: &[Staff], near: usize, cx: f32, cy: f32) -> usize {
    let reaches = |i: usize| {
        let s = &staves[i];
        has_ledger(bin, bin_line, w, h, s, ((s.bottom - cy) / (s.sp / 2.0)).round() as i32, cx)
    };
    let in_reach = |s: &Staff| cx >= s.x0 && cx <= s.x1 && cy >= s.top - REACH * s.sp && cy <= s.bottom + REACH * s.sp;
    if reaches(near) {
        return near;
    }
    (0..staves.len()).find(|&i| i != near && in_reach(&staves[i]) && reaches(i)).unwrap_or(near)
}

/// Una nota fuera del pentagrama necesita una línea adicional entre ella y el pentagrama
/// (o atravesándola). Descarta óvalos sueltos como los de las dinámicas p / pp.
fn has_ledger(bin: &[u8], bin_line: &[u8], w: usize, h: usize, st: &Staff, step: i32, cx: f32) -> bool {
    let line_step = if step <= -2 {
        if step % 2 == 0 { step } else { step + 1 }
    } else if step >= 10 {
        if step % 2 == 0 { step } else { step - 1 }
    } else {
        return true;
    };
    // (en una edición antigua no van a la misma distancia que las del pentagrama: se cuentan)
    if step_by_ledgers(bin_line, w, h, st, cx, st.bottom - step as f32 * st.sp / 2.0).is_some() {
        return true;
    }
    // todas las líneas adicionales entre el pentagrama y la nota (no sólo la más cercana a ella): un texto
    // suelto encima del pentagrama (p. ej. el instrumento, "gaita galega") puede tener un trazo largo a la altura
    // de la última, pero no las de en medio
    let dir = if line_step < 0 { -2 } else { 2 };
    let mut ls = if line_step < 0 { -2 } else { 10 };
    loop {
        // (en gris claro, casi entera: el borde difuminado de una letra también da un trazo corto)
        if !ledger_at(bin, w, h, st, ls, cx, 1.1) && !ledger_at(bin_line, w, h, st, ls, cx, 1.6) {
            return false;
        }
        if ls == line_step {
            return true;
        }
        ls += dir;
    }
}

/// Altura de una nota de una edición escaneada, lejos del pentagrama, contando las líneas adicionales que se ven a su lado: el grabador
/// las ponía a mano, a menudo más separadas que las del pentagrama. None si no se ven todas.
fn step_by_ledgers(bin: &[u8], w: usize, h: usize, s: &Staff, cx: f32, cy: f32) -> Option<i32> {
    let sp = s.sp;
    let up = cy < s.top;
    let away = if up { s.top - cy } else { cy - s.bottom };
    if !s.wavy || away < 1.2 * sp {
        return None;
    }
    let edge = if up { s.top } else { s.bottom };
    // (alturas, desde el borde del pentagrama, de las líneas que asoman por un lado de la cabeza)
    let side = |sign: f32| -> Option<i32> {
        let cols: Vec<usize> = [0.8f32, 0.88, 0.96].iter().map(|k| cx + sign * k * sp).filter(|x| *x >= 0.0 && *x < w as f32).map(|x| x.round() as usize).filter(|&x| x < w).collect();
        let dark = |d: isize| {
            let y = edge as isize + if up { -d } else { d };
            y >= 0 && y < h as isize && cols.iter().filter(|&&x| bin[y as usize * w + x] == 1).count() >= 2
        };
        let far = (away + 1.4 * sp) as isize;
        let mut lines: Vec<f32> = Vec::new();
        let mut d = -(0.3 * sp) as isize;
        while d <= far {
            if !dark(d) {
                d += 1;
                continue;
            }
            let end = (d..=far + 1).find(|&q| !dark(q)).unwrap_or(far + 1);
            if (end - d) as f32 > 0.45 * sp {
                return None; // hay otra cosa: una cabeza, una barra
            }
            lines.push((d + end - 1) as f32 / 2.0);
            d = end;
        }
        // de la del pentagrama a la nota, todas seguidas
        if lines.first().is_none_or(|l| l.abs() > 0.3 * sp) || lines.windows(2).any(|p| p[1] <= away + 0.5 * sp && !(0.8 * sp..=1.35 * sp).contains(&(p[1] - p[0]))) {
            return None;
        }
        let below = lines.iter().rposition(|&l| l <= away + 0.28 * sp)?;
        let gap = away - lines[below];
        let next = lines.get(below + 1).map_or(sp, |l| l - lines[below]);
        let rest = if gap <= 0.28 * next { 0 } else if gap <= if lines.len() > below + 1 { 0.75 } else { 0.95 } * next { 1 } else { return None };
        Some(2 * below as i32 + rest)
    };
    let (l, r) = (side(-1.0), side(1.0));
    let k = match (l, r) {
        (Some(a), Some(b)) if a != b => return None,
        (a, b) => a.or(b)?,
    };
    let step = if up { 8 + k } else { -k };
    // (nunca lejos de lo que dice la distancia)
    let plain = ((s.bottom - cy) / (sp / 2.0)).round() as i32;
    ((step - plain).abs() <= 1).then_some(step)
}

/// ¿Hay un trazo horizontal de línea adicional a la altura del paso `line_step`, alrededor de `cx`?
fn ledger_at(bin: &[u8], w: usize, h: usize, st: &Staff, line_step: i32, cx: f32, least: f32) -> bool {
    let y = st.bottom - line_step as f32 * st.sp / 2.0;
    let half = (0.9 * st.sp) as isize;
    let x0 = (cx as isize - half).max(0) as usize;
    let x1 = ((cx as isize + half) as usize).min(w - 1);
    for dy in -1isize..=1 {
        let yy = y as isize + dy;
        if yy < 0 || yy >= h as isize {
            continue;
        }
        let mut run = 0usize;
        let mut best = 0usize;
        for x in x0..=x1 {
            if bin[yy as usize * w + x] == 1 {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        if best as f32 >= least * st.sp {
            return true;
        }
    }
    false
}

/// x donde termina el encabezado del pentagrama (clave, armadura y compás), o None.
/// `heads`: cabezas ya vistas; las `filled` primeras son macizas (las huecas pueden ser cifras de un compás).
fn header_end(clean: &[u8], w: usize, h: usize, st: &Staff, heads: &[(f32, f32)], filled: usize) -> Option<usize> {
    // una casilla («1.») o una ligadura que empieza encima de la clave la une a lo que sigue: se mira otra vez sin esa franja
    header_end_in(clean, w, h, st, heads, filled, (3.6, 3.6))
        .or_else(|| header_end_in(clean, w, h, st, heads, filled, (1.3, 3.6)))
        // (o la casilla de la línea siguiente, casi pegada al pie de la clave)
        .or_else(|| header_end_in(clean, w, h, st, heads, filled, (3.6, 1.8)))
}

fn header_end_in(clean: &[u8], w: usize, h: usize, st: &Staff, heads: &[(f32, f32)], filled: usize, (above, below): (f32, f32)) -> Option<usize> {
    let sp = st.sp;
    let ya = ((st.top - above * sp).max(0.0)) as usize;
    let yb = (((st.bottom + below * sp) as usize).min(h - 1)).max(ya);
    let xa = st.x0.max(0.0) as usize;
    let xe = ((st.x0 + 14.0 * sp) as usize).min(st.x1 as usize).min(w - 1);
    let ink = |x: usize| (ya..=yb).any(|y| clean[y * w + x] == 1);
    let gap = ((0.12 * sp) as usize).max(2);
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut x = xa;
    while x <= xe {
        if ink(x) {
            let s0 = x;
            let mut e = x;
            let mut miss = 0;
            while x <= xe && miss <= gap {
                if ink(x) {
                    e = x;
                    miss = 0;
                } else {
                    miss += 1;
                }
                x += 1;
            }
            groups.push((s0, e));
        } else {
            x += 1;
        }
    }
    // solo se mira la franja del pentagrama (±0.5 sp): texto o dinámicas fuera no cuentan
    let ya = ((st.top - 0.5 * sp).max(0.0)) as usize;
    let yb = (((st.bottom + 0.5 * sp) as usize).min(h - 1)).max(ya);
    let rows = |(a, b): (usize, usize)| -> (usize, usize) {
        let mut y0 = usize::MAX;
        let mut y1 = 0;
        for y in ya..=yb {
            if (a..=b).any(|x| clean[y * w + x] == 1) {
                y0 = y0.min(y);
                y1 = y;
            }
        }
        (y0, y1)
    };
    // una mota, o un resto de una línea en una foto, tampoco
    let speck = |g: (usize, usize)| {
        let (y0, y1) = rows(g);
        ((g.1 - g.0 + 1) as f32) < 0.3 * sp && y0 != usize::MAX && ((y1 - y0 + 1) as f32) < 0.3 * sp
    };
    let it = groups.into_iter().filter(|&g| !speck(g)).filter(|&(a, b)| (b - a + 1) as f32 >= 0.45 * sp || rows((a, b)).1.saturating_sub(rows((a, b)).0) as f32 <= 3.0 * sp);
    // la «C» del compás de una foto se parte al borrar las líneas que rozan sus arcos: sus dos lados miden y se centran igual
    let half_c = |g: (usize, usize)| {
        let (y0, y1) = rows(g);
        y0 != usize::MAX
            && (1.0..=2.5).contains(&((y1 - y0 + 1) as f32 / sp))
            && ((y0 + y1) as f32 / 2.0 - (st.top + st.bottom) / 2.0).abs() < 0.3 * sp
    };
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for g in it {
        match joined.last_mut() {
            Some(l) if st.wavy && g.0 - l.1 < (0.8 * sp) as usize && (1.2..=2.5).contains(&((g.1 - l.0 + 1) as f32 / sp)) && half_c(*l) && half_c(g) => l.1 = g.1,
            _ => joined.push(g),
        }
    }
    let mut it = joined.into_iter();
    // restos de 1–2 px (extremo de las líneas del pentagrama) antes de la clave no cuentan
    let mut clef = it.by_ref().find(|&(a, b)| (b - a + 1) as f32 >= 0.3 * sp)?;
    // (en una foto, el corchete del sistema y la barra que lo acompaña pueden quedar dentro del pentagrama: la clave empieza detrás)
    if st.wavy {
        let (top, low) = (st.top.max(0.0) as usize, (st.bottom as usize).min(h - 1));
        let full = |x: usize| (top..=low).filter(|&y| clean[y * w + x] == 1).count() * 10 >= (low + 1 - top) * 9;
        if let Some(c) = (clef.0..=clef.1.min(clef.0 + (1.4 * sp) as usize)).rev().find(|&x| full(x)) {
            if ((clef.1 - c) as f32) < 0.6 * sp {
                let next = it.clone().next().filter(|g| (1.5..=4.0).contains(&((g.1 - g.0 + 1) as f32 / sp)) && (g.0 - c) as f32 <= 2.0 * sp);
                if let Some(g) = next {
                    it.next();
                    clef = g;
                }
            } else {
                clef.0 = c + 1;
            }
        }
    }
    // demasiado estrecho para ser una clave, o tan ancho que se ha unido a otras cosas (corchete de casilla, ligadura)
    if ((clef.1 - clef.0 + 1) as f32) < 0.8 * sp || ((clef.1 - clef.0 + 1) as f32) > 4.0 * sp {
        return None;
    }
    let mut end = clef.1;
    let mut prev = clef.1;
    for g in it {
        if g.0 as f32 - prev as f32 > 2.0 * sp {
            break;
        }
        let (y0, y1) = rows(g);
        if y0 == usize::MAX {
            break; // sin tinta en la franja del pentagrama
        }
        let height = (y1 - y0 + 1) as f32 / sp;
        let width = (g.1 - g.0 + 1) as f32 / sp;
        let head_in = |hs: &[(f32, f32)]| hs.iter().any(|&(x, y)| x >= g.0 as f32 && x <= g.1 as f32 + 0.6 * sp && y > st.top - 4.0 * sp && y < st.bottom + 4.0 * sp);
        // una nota del 4.º espacio con la plica hacia abajo hasta la 1.ª línea ocupa todo el pentagrama, como un
        // compás: con una cabeza maciza dentro es la primera nota (gaita: tras un grupo de adornos tomado por armadura)
        let time_sig = height >= 3.4 && (y0 as f32 - st.top).abs() < 0.4 * sp && (y1 as f32 - st.bottom).abs() < 0.4 * sp && width < 2.2;
        // (una blanca en el primer espacio también lo ocupa entero, pero lleva plica y las cifras no)
        let stem = || thin_stem(clean, w, (g.0, g.1), (st.top as usize, st.bottom as usize), sp);
        if time_sig && !head_in(&heads[..filled.min(heads.len())]) && !(head_in(heads) && stem()) {
            end = g.1;
            break;
        }
        // armadura: alteraciones sueltas o pegadas (dos sostenidos juntos forman un solo grupo más ancho)
        // un grupo ancho (alteraciones pegadas) sólo es armadura si no contiene ninguna cabeza de nota
        // (con margen a la derecha: en gaita la primera nota lleva delante un adorno pequeño casi pegado a su cabeza,
        // y ese adorno no es una alteración de la armadura)
        let has_head = head_in(heads);
        // el compás «C» de una foto se puede cerrar y parecer una sola cabeza hueca, pero mide dos espacios centrados y no lleva plica
        let inside = heads.iter().filter(|&&(x, y)| x >= g.0 as f32 && x <= g.1 as f32 && y > st.top && y < st.bottom).count();
        let centred = ((y0 + y1) as f32 / 2.0 - (st.top + st.bottom) / 2.0).abs() < 0.25 * sp;
        if has_head && inside <= 1 && !head_in(&heads[..filled.min(heads.len())]) && (1.75..=2.5).contains(&height) && (1.2..=2.5).contains(&width) && centred && !stem() {
            end = g.1;
            break;
        }
        if has_head {
            break; // primera nota
        }
        if (1.7..=4.6).contains(&height) && width < 8.0 {
            end = g.1;
            prev = g.1;
            continue;
        }
        break;
    }
    Some(end)
}

/// La plica acaba en su barra de fuera. Si más allá hay otra barra y la plica no llena el blanco que las separa, esa barra es
/// de otro pentagrama que queda casi pegado.
fn own_tip(dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32) -> (usize, usize) {
    let d = ((0.4 * sp).round() as usize).max(2);
    if col < d || col + d >= w {
        return (s, e);
    }
    let ink = |x: usize, y: usize| y < h && dark[y * w + x] == 1;
    let thick = (0.35 * sp).round() as usize;
    let len = if up { cy as usize - s.min(cy as usize) } else { e.saturating_sub(cy as usize) };
    let at = |k: usize| if up { (cy as usize).saturating_sub(k) } else { cy as usize + k };
    // columnas de la plica, medidas lejos de la cabeza y de la punta (al ampliar la letra pequeña sale más ancha)
    let mid = at((1.2 * sp) as usize);
    let wide = (0.15 * sp) as usize;
    let from = (1..=wide).take_while(|&j| col > j && ink(col - j, mid)).last().map_or(col - 1, |j| col - j);
    let to = (1..=wide).take_while(|&j| ink(col + j, mid)).last().map_or(col + 1, |j| col + j);
    for k in (1.5 * sp) as usize..len {
        // un blanco en la plica y a los dos lados, con una barra justo antes y otra justo después
        if (from..=to).any(|x| ink(x, at(k))) {
            continue;
        }
        let bar = |x: usize| (1..=thick).all(|j| ink(x, at(k - j)));
        let next = |x: usize| (1..=4).any(|g| (0..thick).all(|j| ink(x, at(k + g + j))));
        // (o un picado en forma de cuña, casi pegado a la barra: más allá del blanco no hay nada a los lados)
        let wedge = || (k..=len).all(|q| !ink(col - d, at(q)) && !ink(col + d, at(q)));
        // (o una ligadura larga que pasa casi rozando la punta: sigue a los dos lados, y en la punta no llega ninguna barra)
        let far = (1.6 * sp) as usize;
        let slur = || !bar(col - d) && col > far && col + far < w && [col - far, col - d, col + d, col + far].iter().all(|&x| (1..=4).any(|g| ink(x, at(k + g)) && ink(x, at(k + g + 1))))
            && (1..=(0.7 * sp) as usize).any(|g| !ink(col - d, at(k + 4 + g)) && !ink(col + d, at(k + 4 + g)));
        // (la barra de fuera de dos, con una plica borrosa entre ellas, no es una ligadura: es gruesa)
        if !ink(col - d, at(k)) && !ink(col + d, at(k)) && !next(col - d) && !next(col + d) && slur() {
            return if up { (at(k - 1), e) } else { (s, at(k - 1)) };
        }
        // (o la cifra de un tresillo, casi pegada a la barra: tras el blanco no hay nada que siga hacia los lados)
        let far = (1.4 * sp) as usize;
        let digit = || (1..=2).all(|g| !(from..=to).any(|x| ink(x, at(k + g)))) && col > far && (3..=(1.3 * sp) as usize).all(|g| !ink(col - far, at(k + g)) && !ink(col + far, at(k + g)));
        if (bar(col - d) || bar(col + d)) && digit() {
            return if up { (at(k - 1), e) } else { (s, at(k - 1)) };
        }
        // (o un grupeto u otro adorno suelto, casi encima de una punta sin barras: entre dos franjas en blanco)
        let side = (1.6 * sp) as usize;
        let empty = |k: usize| (col.saturating_sub(side)..=(col + side).min(w - 1)).all(|x| !ink(x, at(k)));
        let mark = || {
            let tall = (0.8 * sp) as usize..=(1.6 * sp) as usize;
            !bar(col - d) && !bar(col + d) && empty(k) && empty(k + 1) && tall.clone().any(|g| empty(k + g)) && (1..=(0.4 * sp) as usize).any(|g| !empty(k + g))
        };
        if mark() {
            return if up { (at(k - 1), e) } else { (s, at(k - 1)) };
        }
        if (bar(col - d) || bar(col + d)) && (next(col - d) || next(col + d) || wedge()) && !ink(col - d, at(k)) && !ink(col + d, at(k)) {
            return if up { (at(k - 1), e) } else { (s, at(k - 1)) };
        }
    }
    (s, e)
}


// ---------------------------------------------------------------- ritmo

/// Busca la plica de una cabeza (columnas de sus bordes) y cuenta las barras o corchetes de su extremo.
/// Devuelve (tiene plica, nº de barras).
/// `want`: 0 = la plica que haya; 1 / -1 = sólo una plica hacia arriba / abajo.
/// `hollow`: la cabeza es hueca y su caja, la del hueco.
/// `thin`: grabado de cabezas pequeñas, que también lleva las barras más finas.
/// 2 / -2 = la plica va hacia arriba / abajo aunque por el otro lado sea más larga (cruza las demás cabezas del acorde).
fn stem_and_beams(bin: &[u8], dark: &[u8], w: usize, h: usize, x0: usize, x1: usize, cy: f32, sp: f32, want: i8, hollow: bool, thin: bool, heads: &[(f32, f32, usize, bool)]) -> (bool, u8, i8) {
    let need = (2.4 * sp) as usize;
    let reach = (8.0 * sp) as isize;
    let ya = (cy as isize - reach).max(0) as usize;
    let yb = ((cy as isize + reach) as usize).min(h - 1);
    // (columna, inicio, fin) de la racha vertical más larga que atraviesa la cabeza
    let mut best: Option<(usize, usize, usize)> = None;
    let mut proper: Option<(usize, usize, usize)> = None;
    // (la mejor hacia abajo y la mejor hacia arriba)
    let mut sides: [Option<(usize, usize, usize)>; 2] = [None, None];
    let mut cols: Vec<usize> = (0..3).map(|k| x0 + k).chain((0..4).map(|k| x1.saturating_sub(k))).chain([x1 + 1, x1 + 2]).collect();
    if hollow {
        // (x0, x1) sale del hueco de la cabeza: con un contorno grueso, la plica queda más afuera. Se sigue la tinta de la
        // cabeza hacia ese lado, por debajo de su centro a la izquierda y por encima a la derecha.
        let m = (0.35 * sp) as usize;
        let q = (0.45 * sp) as usize;
        let cy = cy as usize;
        for y in cy..=(cy + q).min(h - 1) {
            cols.extend((1..=m).take_while(|&k| k < x0 && dark[y * w + x0 - k] == 1).map(|k| x0 - k));
        }
        for y in cy.saturating_sub(q)..=cy {
            cols.extend((1..=m).take_while(|&k| x1 + k < w && dark[y * w + x1 + k] == 1).map(|k| x1 + k));
        }
        cols.sort();
        cols.dedup();
    }
    // (la plica que no toca la cabeza, sólo si no hay otra)
    let loose = if hollow { None } else { loose_stem(bin, w, h, x0, x1, cy, sp) };
    let near = cols.len();
    cols.extend(loose);
    // (con una línea adicional o una cabeza mellada, el borde queda algo más allá de la plica)
    if !hollow {
        cols.extend((3..=(0.25 * sp) as usize).flat_map(|k| [x0 + k, x1.saturating_sub(k)]));
    }
    // la barra gruesa de una repetición, pegada a la cabeza: mucho más ancha que una plica e igual de ancha en casi toda su
    // altura (los corchetes de una plica ensanchan unas filas más que otras)
    let thick = |x: usize, s: usize, e: usize| {
        let most = (1.2 * sp) as usize;
        let mut rows: Vec<(usize, usize)> = (s..=e)
            .filter(|&y| (y as f32 - cy).abs() > 0.8 * sp)
            .map(|y| {
                let on = |q: &usize| bin[y * w + *q] == 1;
                ((x.saturating_sub(most)..x).rev().take_while(on).count(), (x..w.min(x + most)).take_while(on).count())
            })
            .collect();
        rows.sort();
        let Some(&(a, b)) = rows.get(rows.len() / 2) else { return false };
        let same = rows.iter().filter(|r| r.0.abs_diff(a) <= 1 && r.1.abs_diff(b) <= 1).count();
        (a + b) as f32 >= (0.35 * sp).max(4.0) && (a + b) as f32 <= 0.9 * sp && same * 10 >= rows.len() * 8
    };
    // (una plica de la segunda voz de un dúo puede no llegar a dos espacios: sólo si no hay otra y acaba en su barra)
    let tiny = |c: &Comp| !hollow && short_beamed(bin, w, h, c, cy, sp);
    let short = tiny(&Comp { x0, y0: 0, x1, y1: 0, area: 1, sx: 0.0, sy: 0.0, wide_scan: false });
    let all = cols.len();
    for (k, x) in cols.iter().chain(cols.iter().take(if short { all } else { 0 })).copied().enumerate() {
        if x >= w || k >= near && best.is_some() {
            continue;
        }
        let need = if k >= all { (1.6 * sp) as usize } else { need };
        let (mut s, mut e, mut gap, mut active) = (0usize, 0usize, 0usize, false);
        for y in ya..=yb + 1 {
            let dark = y <= yb && bin[y * w + x] == 1;
            if dark {
                if !active {
                    s = y;
                    active = true;
                }
                e = y;
                gap = 0;
            } else if active {
                gap += 1;
                if gap > 2 || y > yb {
                    let run = e + 1 - s;
                    let up_dir = if want.abs() == 2 { want } else if (cy - s as f32) > (e as f32 - cy) { 1 } else { -1 };
                    if run >= need && (s as f32) <= cy + 0.75 * sp && (e as f32) >= cy - 0.75 * sp && (want == 0 || want == up_dir) && (hollow || (run as f32) < 3.8 * sp || !thick(x, s, e)) {
                        if best.map_or(true, |(_, bs, be)| run > be + 1 - bs) {
                            best = Some((x, s, e));
                        }
                        // plica «propia»: hacia arriba por la derecha o hacia abajo por la izquierda. A dos voces, la
                        // plica de la nota vecina (una segunda más allá) puede rozar el borde equivocado y ser más larga.
                        let up_run = up_dir > 0;
                        if (x > x0 + 2) == up_run && proper.map_or(true, |(_, bs, be)| run > be + 1 - bs) {
                            proper = Some((x, s, e));
                        }
                        let side = &mut sides[up_run as usize];
                        if (x > x0 + 2) == up_run && side.map_or(true, |(_, bs, be)| run > be + 1 - bs) {
                            *side = Some((x, s, e));
                        }
                    }
                    active = false;
                    gap = 0;
                }
            }
        }
    }
    // (la plica hacia abajo puede quedar justo fuera de la caja de la cabeza, que se mide sin sus bordes finos)
    if sides[0].is_none() && !hollow && !heads.is_empty() {
        sides[0] = (1..=2).filter_map(|k| x0.checked_sub(k)).find_map(|x| {
            runs_in(bin, w, x, ya, yb).into_iter().find(|r| r.1 + 1 - r.0 >= need && (cy - r.0 as f32).abs() <= 0.6 * sp).map(|r| (x, r.0, r.1))
        });
    }
    // dos voces casi pegadas en la misma columna: la plica de la otra pasa por el borde de esta cabeza, y ésta tiene la suya al otro lado
    if let (Some(down), Some(up), false, 0) = (sides[0], sides[1], hollow, want) {
        let cx = (x0 + x1) as f32 / 2.0;
        let of_other = |x: usize, below: bool| heads.iter().any(|q| q.2.abs_diff(x) <= ((0.25 * sp) as usize).max(2) && (q.0 - cx).abs() < 0.5 * sp && (0.7 * sp..2.2 * sp).contains(&(if below { q.1 - cy } else { cy - q.1 })));
        if of_other(down.0, true) && !of_other(up.0, true) && !of_other(up.0, false) && up.2 as f32 <= cy + 0.6 * sp {
            proper = Some(up);
        } else if of_other(up.0, false) && !of_other(down.0, false) && !of_other(down.0, true) && down.1 as f32 >= cy - 0.6 * sp {
            proper = Some(down);
        }
    }
    let Some((col, s, e)) = proper.or(best) else { return (false, 0, 0) };
    let up = if want.abs() == 2 { want > 0 } else { (cy - s as f32) > (e as f32 - cy) };
    // (el borde de una plica fina puede tener un mordisco de unos píxeles entre dos barras: sigue por la columna de al lado)
    let (mut s, mut e) = (s, e);
    // (las que cruzan de un pentagrama a otro pasan de lo que se ha mirado: se siguen hasta la punta)
    let more = (5.0 * sp) as usize;
    if up && s <= ya + 1 {
        s -= (1..=more.min(s)).take_while(|&k| bin[(s - k) * w + col] == 1).count();
    } else if !up && e + 1 >= yb {
        e += (1..=more.min(h - 1 - e)).take_while(|&k| bin[(e + k) * w + col] == 1).count();
    }
    let side_ink = |y: usize| (col > 0 && dark[y * w + col - 1] == 1) || (col + 1 < w && dark[y * w + col + 1] == 1);
    let bite = (0.3 * sp) as usize;
    if up {
        while let Some(k) = (1..=bite).take_while(|&k| s > k && side_ink(s - k)).find(|&k| dark[(s - k - 1) * w + col] == 1) {
            s -= k + 1;
            while s > 0 && dark[(s - 1) * w + col] == 1 { s -= 1; }
        }
    } else {
        while let Some(k) = (1..=bite).take_while(|&k| e + k + 1 < h && side_ink(e + k)).find(|&k| dark[(e + k + 1) * w + col] == 1) {
            e += k + 1;
            while e + 1 < h && dark[(e + 1) * w + col] == 1 { e += 1; }
        }
    }
    // (en una foto, el borde de la plica se borra mucho antes de llegar a la barra, y la columna de al lado sigue hasta ella)
    let beside = [col.checked_sub(1), Some(col + 1)].into_iter().flatten().filter_map(|q| {
        let on = |k: isize, x: usize| {
            let y = if up { s as isize - k } else { e as isize + k };
            (0..h as isize).contains(&y) && x < w && dark[y as usize * w + x] == 1
        };
        if e - s < (2.0 * sp) as usize || !(-(sp as isize)..=0).all(|k| on(k, q)) {
            return None;
        }
        let far = (1..=(1.7 * sp) as isize).take_while(|&k| on(k, q)).last().filter(|&k| k as f32 > 0.3 * sp)?;
        // (acaba en la barra, que sale hacia un lado)
        let m = (0.4 * sp).round() as usize;
        let beam = [q.checked_sub(m), Some(q + m)].into_iter().flatten().any(|x| {
            let ink = (far - sp as isize..=far + 2).filter(|&k| on(k, x)).count() as f32;
            (0.3 * sp..=0.9 * sp).contains(&ink) && (far - 2..=far).any(|k| on(k, x))
        });
        beam.then_some((far as usize, q))
    }).max();
    let col = match beside.filter(|_| !hollow) {
        Some((far, q)) => {
            if up { s -= far } else { e += far }
            q
        }
        None => col,
    };
    let (s, e) = own_tip(dark, w, h, col, (s, e), up, cy, sp);
    // (en un grabado antiguo la plica puede acabar en la barra de dentro, sin cruzar el hueco: la de fuera, igual de gruesa y paralela,
    // sigue a los dos lados)
    let (s, e) = {
        let (gap, reach) = ((0.4 * sp) as usize, (1.4 * sp) as usize);
        // hueco y grosor de lo que hay más allá de la punta en la columna `x`, contando desde la barra de dentro
        let beyond = |x: usize| -> Option<(usize, usize, usize)> {
            let on = |k: isize| {
                let y = if up { s as isize - k } else { e as isize + k };
                (0..h as isize).contains(&y) && dark[y as usize * w + x] == 1
            };
            let mid = -((0.25 * sp) as isize);
            let from = mid + (0..reach as isize).take_while(|&k| on(mid + k)).last()?;
            let inner = (0..reach as isize).take_while(|&k| on(from - k)).count();
            let blank = (1..=gap as isize + 1).take_while(|&k| !on(from + k)).count();
            let outer = (1..=reach as isize).take_while(|&k| on(from + blank as isize + k)).count();
            (blank >= 1 && blank <= gap).then_some((inner, blank, outer))
        };
        let m = (0.6 * sp).round() as usize;
        let bar = |t: usize| (0.35 * sp..=0.95 * sp).contains(&(t as f32));
        let far = [col.checked_sub(2 * m), col.checked_sub(m), Some(col + m), Some(col + 2 * m)];
        let there = !hollow && far.into_iter().all(|x| x.filter(|&x| x < w).and_then(beyond).is_some_and(|(i, _, o)| bar(i) && bar(o)));
        match beyond(col).filter(|t| there && bar(t.2)) {
            Some((_, blank, outer)) if up => (s.saturating_sub(blank + outer), e),
            Some((_, blank, outer)) => (s, (e + blank + outer).min(h - 1)),
            None => (s, e),
        }
    };
    let win = if e - s < need { (0.8 * sp) as usize } else { (1.6 * sp) as usize };
    // Ventana de búsqueda desde la punta de la plica. Los corchetes sueltos de una semicorchea con plica corta
    // (gaita, LilyPond) y la 2.ª/3.ª barra de un grupo pueden quedar a más de 1,6 espacios de la punta: se mira
    // hasta 2,3 espacios, sin acercarse a menos de 0,7 espacios del centro de la cabeza.
    let win2 = (2.3 * sp) as usize;
    let (wa, wb) = if up {
        (s, (s + win2).min((cy - 0.7 * sp) as usize).max(s + win).min(h - 1))
    } else {
        (e.saturating_sub(win2).max((cy + 0.7 * sp) as usize).min(e.saturating_sub(win)), e)
    };
    let mut most = 0u8;
    // grosor de las barras de cada columna mirada: (lado, posición en `per`, grosores)
    let mut seen_bars: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    let mut pers: Vec<Vec<u8>> = Vec::new();
    // trazos finos y sueltos que cruzan lejos de la punta de la plica: (lado, altura)
    let across: std::cell::RefCell<Vec<(isize, usize)>> = Default::default();
    for side in [-1isize, 1] {
        let mut per: Vec<u8> = Vec::new();
        for dxf in [0.4f32, 0.55, 0.7] {
            let x = col as isize + side * (dxf * sp).round() as isize;
            if x < 0 || x as usize >= w {
                continue;
            }
            let x = x as usize;
            let min_t = (if thin { 0.2 } else { 0.3 } * sp).round() as usize;
            // Una barra o un corchete sale de la plica: desde la racha se llega a la plica por tinta seguida sin
            // alejarse más de 1,5 espacios. El puntillo de la nota anterior, junto a una plica hacia abajo, queda suelto.
            let attached = |y0: usize, y1: usize| -> bool {
                let m = (1.5 * sp).ceil() as usize;
                let (bx0, bx1) = (x.min(col).saturating_sub(m), (x.max(col) + m).min(w - 1));
                let (by0, by1) = (y0.saturating_sub(m), (y1 + m).min(h - 1));
                let bw = bx1 + 1 - bx0;
                let mut seen = vec![false; bw * (by1 + 1 - by0)];
                let mut stack: Vec<(usize, usize)> = (y0..=y1.min(h - 1)).filter(|&y| dark[y * w + x] == 1).map(|y| (x, y)).collect();
                while let Some((px, py)) = stack.pop() {
                    let k = (py - by0) * bw + px - bx0;
                    if seen[k] {
                        continue;
                    }
                    seen[k] = true;
                    if px.abs_diff(col) <= 1 {
                        return true;
                    }
                    for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                        let (nx, ny) = (px as isize + dx, py as isize + dy);
                        if nx < bx0 as isize || nx > bx1 as isize || ny < by0 as isize || ny > by1 as isize {
                            continue;
                        }
                        let (nx, ny) = (nx as usize, ny as usize);
                        if dark[ny * w + nx] == 1 && !seen[(ny - by0) * bw + nx - bx0] {
                            stack.push((nx, ny));
                        }
                    }
                }
                false
            };
            // A la izquierda de la plica sólo hay barras, y una barra llega a ella recta y con su grosor. El trocito de la nota
            // vecina se queda corto, un sostenido está suelto y la ligadura de un adorno llega afinándose.
            let reaches = |y0: usize, y1: usize| -> bool {
                let thick = ((0.2 * sp).round() as usize).max(2);
                let (mut a, mut b) = (y0, y1);
                // (el corchete de la nota anterior cae mucho más inclinado que una barra)
                let far = 1.1 * col.saturating_sub(x) as f32 + 1.0;
                // (en un libro viejo la barra puede tener una raja de un píxel, casi siempre junto a la plica)
                let mut crack = false;
                let falls = |p: usize, q: usize| {
                    let (top, foot) = (p as f32 - y0 as f32, q as f32 - y1 as f32);
                    top.min(foot) > far || top.max(foot) < -far
                };
                for cx in x + 1..col.saturating_sub(1) {
                    let ink = |y: usize| dark[y * w + cx] == 1;
                    // racha de esta columna que más comparte con la de la anterior (y no la ligadura, muy empinada, que se separa)
                    let own = |p: usize, q: usize| ((q.min(b) + 1).saturating_sub(p.max(a)), q - p);
                    let mut next: Option<(usize, usize)> = None;
                    let mut y = a.saturating_sub(1);
                    while y <= (b + 1).min(h - 1) {
                        if ink(y) {
                            let (mut p, mut q) = (y, y);
                            while p > 0 && ink(p - 1) { p -= 1; }
                            while q + 1 < h && ink(q + 1) { q += 1; }
                            if next.map_or(true, |(u, v)| own(p, q) > own(u, v)) { next = Some((p, q)); }
                            y = q;
                        }
                        y += 1;
                    }
                    match next {
                        Some((p, q)) if q + 1 - p >= thick && !falls(p, q) => {
                            crack = false;
                            // (sin saltar por el palo de un becuadro a la barra que toca)
                            (a, b) = (p.max(a.saturating_sub(2)), q.min(b + 2))
                        }
                        _ if !crack && sp >= 16.0 => crack = true,
                        _ => return false,
                    }
                }
                true
            };
            // quita de los extremos de una racha (inicio, largo) los trozos de grosor menor que una barra, sueltos por 1 px
            let trim_line = |rs: usize, len: usize| -> (usize, usize) {
                let ink = |y: usize| dark[y * w + x] == 1;
                let (mut a, mut b) = (rs, rs + len);
                if let Some(g) = (a..b).find(|&y| !ink(y)) {
                    if g - a < min_t { a = g + 1; }
                }
                if let Some(g) = (a..b).rev().find(|&y| !ink(y)) {
                    if b - g - 1 < min_t { b = g; }
                }
                (a, b.max(a) - a)
            };
            // (barras o corchetes, racha más larga)
            let count = |wa: usize, wb: usize| -> (u8, usize, Vec<usize>) {
            let mut bars: Vec<usize> = Vec::new();
            let mut runs = 0u8;
            let mut first = usize::MAX;
            let mut longest = 0usize;
            let mut len = 0usize;
            let mut gap = 0usize;
            let mut rs = 0usize;
            for y in wa..=wb + 1 {
                let ink = y <= wb && dark[y * w + x] == 1;
                if ink {
                    if len == 0 {
                        (rs, gap) = (y, 0);
                    }
                    len += 1 + gap;
                    gap = 0;
                } else {
                    gap += 1;
                    if gap > 1 || y > wb {
                        // una línea del pentagrama a 1 px de la barra se une a la racha: su grosor no cuenta
                        let (rs, bar) = trim_line(rs, len);
                        // (a dos voces, la segunda barra puede acabar encima de la cabeza de la otra voz: se quita el trozo que tapa
                        // la cabeza y lo que queda es una barra si mide lo mismo que la primera)
                        let clip = || {
                            let &first = bars.first().filter(|_| side == -1 && bars.len() == 1 && bar as f32 > 0.8 * sp)?;
                            let (hx, hy) = heads.iter().filter(|q| q.2 != usize::MAX && q.2.abs_diff(col) > 3).map(|q| (q.0, q.1)).find(|&(hx, hy)| {
                                let y = if up { rs + bar } else { rs } as f32;
                                (hx - x as f32).abs() <= 0.6 * sp && if up { hy > rs as f32 && hy - y < 0.6 * sp } else { hy < (rs + bar) as f32 && y - hy < 0.6 * sp }
                            })?;
                            let half = 0.52 * sp * (1.0 - ((hx - x as f32) / (0.72 * sp)).powi(2)).max(0.0).sqrt();
                            let left = if up { hy - half - rs as f32 } else { (rs + bar) as f32 - hy - half };
                            let same = (0.7 * first as f32 - 0.5..=1.35 * (first as f32).max(0.5 * sp) + 0.5).contains(&left);
                            same.then(|| (if up { rs } else { (hy + half) as usize }, left as usize))
                        };
                        // (o la única barra, en la punta de la plica, toca la cabeza de la otra voz: vale el trozo que sobresale de ella)
                        let merged = || {
                            let end = rs + bar - 1;
                            if !bars.is_empty() || !(1.0 * sp..1.65 * sp).contains(&(bar as f32)) || (if up { rs.abs_diff(s) } else { end.abs_diff(e) }) as f32 > 0.35 * sp {
                                return None;
                            }
                            let inner = if up { end as f32 } else { rs as f32 };
                            let &(hx, hy, ..) = heads.iter().find(|q| q.2 != usize::MAX && q.2.abs_diff(col) > 3 && !q.3 && (q.0 - x as f32).abs() <= 0.6 * sp && (0.0..0.65 * sp).contains(&if up { inner - q.1 } else { q.1 - inner }))?;
                            let half = 0.52 * sp * (1.0 - ((hx - x as f32) / (0.72 * sp)).powi(2)).max(0.0).sqrt();
                            let left = if up { hy - half - rs as f32 } else { end as f32 + 1.0 - hy - half };
                            (0.35 * sp..=0.65 * sp).contains(&left).then(|| (if up { rs } else { (hy + half) as usize }, left as usize))
                        };
                        let joined = merged();
                        let (rs, bar) = joined.unwrap_or((rs, bar));
                        let clipped = clip();
                        let (rs, bar) = clipped.unwrap_or((rs, bar));
                        // (la barra puede sobresalir de la punta de la plica: ese trozo también es grosor suyo)
                        let ink = |y: usize| dark[y * w + x] == 1;
                        let over = if up && rs == wa {
                            (1..=sp as usize).take_while(|&k| k <= rs && ink(rs - k)).count()
                        } else if !up && bar > 0 && rs + bar - 1 == wb {
                            (1..=sp as usize).take_while(|&k| wb + k < h && ink(wb + k)).count()
                        } else {
                            0
                        };
                        let whole = bar >= min_t.max(2) || bar >= 2 && bar * 4 >= min_t * 3 && (0.4 * sp..=0.7 * sp).contains(&((bar + over) as f32))
                            // (la barra muy inclinada de un tipo suelto apenas asoma en la ventana: tan gruesa como la primera)
                            || bar >= 1 && over >= 1 && bars.first().is_some_and(|f| f.abs_diff(bar + over) <= 2) && (0.4 * sp..=0.7 * sp).contains(&((bar + over) as f32));
                        // (la ventana puede cortar la cabeza de otra voz: se mide entera)
                        let above = if rs == wa { (1..=sp as usize).take_while(|&k| k <= rs && ink(rs - k)).count() } else { 0 };
                        let below = if rs + bar == wb + 1 { (1..=sp as usize).take_while(|&k| wb + k < h && ink(wb + k)).count() } else { 0 };
                        let mid = rs as f32 + (bar + below) as f32 / 2.0 - above as f32 / 2.0;
                        // (si se funde con la propia cabeza, el trozo cae entero dentro de ella; la redonda es más ancha)
                        let inside = |hx: f32, hy: f32, reach: f32| (hx - x as f32).abs() <= reach * sp && (rs as f32 - hy).abs() <= 0.65 * sp && ((rs + bar) as f32 - hy).abs() <= 0.65 * sp;
                        let head = heads.iter().any(|&(hx, hy, stem, open)| if stem == usize::MAX {
                            inside(hx, hy, 1.2)
                        } else {
                            stem.abs_diff(col) > 3 && ((open || above.max(below) as f32 > 0.9 * sp) && inside(hx, hy, 0.9) || (bar + above + below) as f32 <= 1.2 * sp && (hx - x as f32).abs() <= 0.9 * sp && (hy - mid).abs() <= 0.35 * sp)
                        });
                        // (a la izquierda, una barra entera, tan gruesa como la primera, que llega a la plica no es la cabeza de al lado)
                        let twin = || side == -1 && above + below == 0 && bars.first().is_some_and(|f| bar.abs_diff(*f) <= 1) && (bar as f32) < 0.65 * sp && reaches(rs, rs + bar - 1);
                        // (el travesaño de un sostenido, a la izquierda: llega a la altura de la cabeza, y una barra no)
                        let level = side == -1 && if up { below >= 3 && (rs + bar + below) as f32 > cy - 0.3 * sp } else { above >= 3 && ((rs - above) as f32) < cy + 0.3 * sp };
                        if whole && !level && (!head || twin()) && attached(rs, rs + bar - 1) && (side == 1 || clipped.is_some() || joined.is_some() || reaches(rs, rs + bar - 1)) {
                            longest = longest.max(bar);
                            // (la cabeza tapa parte de la recortada: vale lo que mide la primera)
                            bars.push(if clipped.is_some() { bars[0] } else { bar });
                            first = first.min(if up { rs.saturating_sub(s) } else { e.saturating_sub(rs + bar - 1) });
                            // dos barras casi pegadas se funden en una sola racha gruesa (abcm2ps: dos barras gruesas
                            // con 1 px de hueco miden ~1,5 espacios; tres barras miden 2 o más)
                            // si llena la ventana es una plica vecina o una cabeza, salvo que sean tres barras: acaba poco después
                            // y empieza en la punta de la plica
                            let three_beams = || {
                                let (mut p, mut q) = (rs, rs + bar - 1);
                                while p > 0 && dark[(p - 1) * w + x] == 1 { p -= 1; }
                                while q + 1 < h && dark[(q + 1) * w + x] == 1 { q += 1; }
                                let off = if up { p.abs_diff(s) } else { q.abs_diff(e) };
                                bar as f32 >= 1.65 * sp && (q + 1 - p) as f32 <= 2.6 * sp && off as f32 <= 0.4 * sp
                            };
                            // (una barra gruesa apoyada en una línea del pentagrama tampoco llega a dos: la línea sigue a los lados)
                            let on_line = |y: usize| {
                                let m = (1.6 * sp) as usize;
                                x >= m && x + m < w && (x - m..=x + m).all(|q| bin[y * w + q] == 1)
                            };
                            let edge = (0..bar).take_while(|&k| on_line(rs + k)).count().max((0..bar).take_while(|&k| on_line(rs + bar - 1 - k)).count());
                            let solid = (0..bar).all(|k| dark[(rs + k) * w + x] == 1);
                            let bar = if solid && (bar as f32) < 1.25 * sp && edge as f32 <= 0.3 * sp { bar - edge } else { bar };
                            // (con la plica corta, la ventana llega a la propia cabeza)
                            let own = if up { rs as f32 >= cy - 0.65 * sp && rs + bar > wb } else { (rs + bar) as f32 <= cy + 0.65 * sp && rs == wa };
                            runs += if own || len + 1 >= wb - wa && !three_beams() { 0 } else if bar as f32 >= 1.65 * sp { 3 } else if bar as f32 >= 0.89 * sp { 2 } else { 1 };
                        }
                        len = 0;
                        gap = 0;
                    }
                }
            }
            // (la primera barra está en la punta de la plica: un trazo fino más adentro es la ligadura que llega a la cabeza)
            if bars.len() == 1 && first as f32 > 1.1 * sp && (longest as f32) < 0.45 * sp {
                across.borrow_mut().push((side, first));
            }
            // (ni es barra el silencio de la otra voz que toca la plica)
            if side == -1 && first != usize::MAX && first as f32 > 0.9 * sp && ((longest as f32) < 0.42 * sp || bars.len() == 1 && (longest as f32) < 0.6 * sp) {
                return (0, 0, Vec::new());
            }
            (runs, longest, bars)
            };
            let (mut runs, _, mut bars) = count(wa, wb);
            // (la barra de dos notas muy juntas puede ir tan inclinada que a este lado cae más allá de la punta de la plica)
            // (y no hay ahí la cabeza de otra voz)
            let busy = || { let tip = if up { s } else { e } as f32; let past = (0.6 * sp) as usize; dark[if up { s.saturating_sub(past) } else { (e + past).min(h - 1) } * w + col] == 1 || heads.iter().any(|q| (q.0 - x as f32).abs() <= 1.7 * sp && (q.1 - tip).abs() <= 1.1 * sp) };
            if runs == 0 && !hollow && !thin && !busy() {
                let d = (0.8 * x.abs_diff(col) as f32).round() as usize;
                let far = if up { count(wa.saturating_sub(d), wb) } else { count(wa, (wb + d).min(h - 1)) };
                // (el trozo de semicorchea de la otra nota, que se junta con la barra, no llega hasta esta plica)
                let q = if side == -1 { col - 2 } else { col + 2 };
                let tip = if up { runs_in(dark, w, q, s.saturating_sub(d), s + d) } else { runs_in(dark, w, q, e.saturating_sub(d), (e + d).min(h - 1)) };
                let bar = |t: usize| (0.38 * sp..=0.7 * sp).contains(&(t as f32));
                let alone = || side == -1 && far.0 == 2 && tip.len() == 1 && bar(tip[0].1 - tip[0].0 + 1);
                if !tip.is_empty() && far.2.len() == 1 && (far.0 == 1 && bar(far.2[0]) || alone()) {
                    (runs, bars) = (1, if far.0 == 1 { far.2 } else { vec![tip[0].1 - tip[0].0 + 1] });
                }
            }
            // (una ligadura entre las dos plicas, casi pegada a la barra: la mitad de gruesa, una segunda barra mide lo mismo)
            // (a la derecha pueden ser corchetes, y el segundo es más fino: la barra sigue más allá)
            let beam = || {
                let (far, tip) = (col + (1.6 * sp) as usize, if up { s } else { e });
                far < w && runs_in(dark, w, far, tip.saturating_sub((1.2 * sp) as usize), (tip + (1.2 * sp) as usize).min(h - 1)).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.45 * sp)
            };
            if let (2, &[a, b], true) = (runs, &bars[..], side == -1 || beam()) {
                // (la barra inclinada sobresale de la punta de la plica: ese trozo también es suyo)
                let ink = |y: usize| dark[y * w + x] == 1;
                let over = if up { (1..=(sp as usize).min(s)).take_while(|&k| ink(s) && ink(s - k)).count() } else { (1..=(sp as usize).min(h - 1 - e)).take_while(|&k| ink(e) && ink(e + k)).count() };
                let (outer, inner) = if up { (a + over, b) } else { (b + over, a) };
                if outer as f32 >= 0.45 * sp && (inner as f32) < 0.5 * sp && inner as f32 <= 0.6 * outer as f32 {
                    runs = 1;
                    bars = vec![outer];
                }
            }
            // (dos barras fundidas miden al menos el doble que la primera: con menos es una sola, con la ligadura que pasa rozándola)
            if let (3, &[a, b], false) = (runs, &bars[..], thin) {
                let (y, outer, inner) = if up { (s, a, b) } else { (e, b, a) };
                let over = (1..=(0.5 * sp) as usize).take_while(|&k| (if up { y.checked_sub(k) } else { Some(y + k) }).is_some_and(|q| q < h && dark[y * w + x] == 1 && dark[q * w + x] == 1)).count();
                // (en una edición antigua cada barra puede medir casi un espacio)
                let one = (outer + over) as f32;
                if (0.4 * sp..=0.65 * sp).contains(&one) && inner < 2 * (outer + over) - 1 || (0.65 * sp..=1.15 * sp).contains(&one) && (0.65 * one..=1.35 * one).contains(&(inner as f32)) {
                    runs = 2;
                }
            }
            seen_bars.push((pers.len(), per.len(), bars));
            // (el tercer corchete también sale de la plica: el rabo de uno largo vuelve hacia la cabeza por fuera)
            let rooted = |(mut a, mut b): (usize, usize)| {
                (col + 2..x).rev().all(|q| {
                    let next = runs_in(dark, w, q, a.saturating_sub(2), (b + 2).min(h - 1));
                    let hit = next.first().zip(next.last()).map(|(f, l)| (f.0, l.1));
                    (a, b) = hit.unwrap_or((a, b));
                    hit.is_some()
                })
            };
            // fusas con plica corta (gaita, abcm2ps: corcheas con puntillo y fusa sueltas): los tres corchetes ocupan
            // casi toda la plica y el más cercano a la cabeza queda fuera de la ventana. Se amplía hasta 3 espacios
            // desde la punta, sin acercarse a menos de 0,55 espacios del centro de la cabeza. Sólo a la derecha de la
            // plica, donde van los corchetes: a la izquierda la ventana mayor alcanza plicas y barras de la nota anterior.
            if runs == 2 && side == 1 {
                let win4 = (3.35 * sp) as usize;
                let (xa, xb) = if up {
                    (s, (s + win4).min((cy - 0.55 * sp) as usize).min(h - 1))
                } else {
                    (e.saturating_sub(win4).max((cy + 0.55 * sp) as usize), e)
                };
                // tres corchetes finos: una racha gruesa es una cabeza de otra voz o dos barras fundidas
                let (r4, l4, _) = count(xa, xb);
                let third = || {
                    let mut it = runs_in(dark, w, x, xa, xb).into_iter().filter(|&(a, b)| b + 1 - a >= min_t.max(2));
                    if up { it.last() } else { it.next() }
                };
                // (a la misma distancia que los otros dos: más allá es la ligadura de la cabeza)
                let even = || {
                    let mut at: Vec<f32> = runs_in(dark, w, x, xa, xb).into_iter().filter(|&(a, b)| b + 1 - a >= min_t.max(2)).map(|(a, b)| (a + b) as f32 / 2.0).collect();
                    if !up {
                        at.reverse();
                    }
                    at.len() != 3 || (at[2] - at[1]).abs() <= 1.4 * (at[1] - at[0]).abs()
                };
                // (el hueco entre dos corchetes manuscritos se toma por una cabeza, y el tercero no se cuenta: los tres son iguales)
                let alike = || {
                    let r = runs_in(dark, w, x, xa, xb).into_iter().filter(|r| r.1 + 1 - r.0 >= min_t.max(2)).collect::<Vec<_>>();
                    let [a, b, c] = r[..] else { return false };
                    let long = |r: (usize, usize)| (r.1 - r.0 + 1) as f32;
                    let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
                    let (least, most) = (long(a).min(long(b)).min(long(c)), long(a).max(long(b)).max(long(c)));
                    let (p, q) = (mid(b) - mid(a), mid(c) - mid(b));
                    least >= 0.45 * sp && most <= 0.9 * sp && most - least <= 0.2 * sp && (p - q).abs() <= 0.2 * sp && (0.7 * sp..=1.15 * sp).contains(&p)
                };
                if (xa, xb) != (wa, wb) && (r4 == 3 && even() || r4 == 2 && alike()) && (l4 as f32) < 0.9 * sp && third().is_some_and(rooted) {
                    runs = 3;
                }
            }
            // fusas: la 3.ª barra puede quedar fuera de la ventana; cuenta si va pegada a la 2.ª
            if runs == 2 {
                let tip = if up { s } else { e };
                // (lo ya contado llega hasta donde llega la ventana)
                let win = win.max(wb - wa);
                let at = |d: usize| -> bool {
                    let y = if up { tip + d } else { tip.wrapping_sub(d) };
                    (if up { y < h } else { d <= tip }) && dark[y * w + x] == 1
                };
                let mut last = None;
                for d in 0..=win { if at(d) { last = Some(d); } }
                if let Some(le) = last {
                    if le + 2 < win {
                        let win3 = (2.4 * sp) as usize;
                        let mut d = le + 1;
                        while d <= win3 && !at(d) { d += 1; }
                        let st = d;
                        while d <= win3 + 1 && at(d) { d += 1; }
                        let l = d - st;
                        if st <= win3 && (st - le) as f32 <= 0.45 * sp && l >= min_t.max(2) && (l as f32) < 0.9 * sp && d <= win3 && (side == 0 || rooted(if up { (tip + st, tip + d - 1) } else { (tip + 1 - d, tip - st) })) {
                            runs = 3;
                        }
                    }
                }
            }
            // (un corchete o una barra nacen en la plica: la ligadura que baja a su lado no la toca)
            if (runs, side) == (1, 1) && !hollow && !thin {
                let mut own = runs_in(dark, w, x, wa, wb).into_iter().filter(|&(a, b)| b + 1 - a >= min_t.max(2)).peekable();
                let slack = (0.3 * sp) as usize;
                let (top, foot) = (s.saturating_sub(slack), (e + slack).min(h - 1));
                let born = |(mut a, mut b): (usize, usize)| {
                    (col + 2..x).rev().all(|q| {
                        let next = runs_in(dark, w, q, a.saturating_sub(2).max(top), (b + 2).min(foot));
                        let hit = next.first().zip(next.last()).map(|(f, l)| (f.0, l.1));
                        (a, b) = hit.unwrap_or((a, b));
                        hit.is_some()
                    })
                };
                if own.peek().is_some() && !own.any(born) {
                    runs = 0;
                }
            }
            per.push(runs.min(3));
        }
        pers.push(per);
    }
    // Una ligadura larga que cruza la plica se ve a los dos lados casi a la misma altura; una barra está en la punta, y un
    // corchete, sólo a la derecha.
    let across = across.into_inner();
    let side_of = |side: isize| across.iter().filter(move |c| c.0 == side).map(|c| c.1);
    let level = side_of(-1).all(|a| side_of(1).all(|b| a.abs_diff(b) as f32 <= 0.45 * sp));
    if side_of(-1).count() >= 2 && side_of(1).count() >= 2 && level && pers.iter().flatten().all(|&n| n <= 1) {
        pers.clear();
    }
    // Dos barras pueden verse separadas en unas columnas y fundidas en otras (una línea del pentagrama llena el hueco entre
    // ellas): donde están fundidas se cuentan por el grosor que tienen sueltas.
    let apart: Vec<usize> = seen_bars.iter().filter(|b| b.2.len() >= 2).flat_map(|b| b.2.iter().copied()).collect();
    if !apart.is_empty() && !pers.is_empty() && !thin {
        let one = apart.iter().sum::<usize>() as f32 / apart.len() as f32;
        for (side, at, bars) in &seen_bars {
            if let ([bar], 1..) = (&bars[..], pers[*side][*at]) {
                let times = *bar as f32 / one;
                let was = pers[*side][*at];
                if was == 1 && times >= 1.9 && *bar as f32 >= 0.8 * sp || was == 3 && times <= 2.4 && (*bar as f32) < 1.9 * sp {
                    pers[*side][*at] = 2;
                }
            }
        }
    }
    // (el silencio que va pegado a la última nota de un grupo: junto a la plica sólo hay una barra, y al otro lado también)
    if !thin && matches!(&pers[..], [l, r] if l[..] == [1, 1, 1] && matches!(r[..], [1, _, 2 | 3])) {
        let near = |side: usize| seen_bars.iter().find(|b| (b.0, b.1) == (side, 0)).and_then(|b| if let [t] = b.2[..] { Some(t as f32) } else { None });
        if near(0).zip(near(1)).is_some_and(|(l, r)| l.max(r) <= 0.7 * sp && (l - r).abs() <= 0.2 * sp) {
            pers[1] = vec![1; 3];
        }
    }
    // (una ligadura que pasa pegada a dos barras, por el lado de la cabeza, parece la tercera: es más fina, y al otro lado son dos)
    if !thin && matches!(&pers[..], [l, r] if [l, r].iter().any(|p| p[..] == [2, 2, 2]) && [l, r].iter().any(|p| p[..] == [3, 3, 3])) {
        let side = (pers[1][0] == 3) as usize;
        let slur = seen_bars.iter().filter(|b| b.0 == side).all(|b| match b.2[..] {
            [a, m, c] => { let (far, near) = if up { (c, a.min(m)) } else { (a, c.min(m)) }; far + 2 <= near && far as f32 <= 0.75 * near as f32 }
            _ => false,
        });
        if slur {
            pers[side] = vec![2; 3];
        }
    }
    // Una barra o un corchete sale de la plica: lo que no se ve en la columna más cercana es la cabeza o el signo de al lado
    for per in pers.iter_mut().filter(|p| p.len() == 3 && p[0] == 0) {
        per.clear();
    }
    for mut per in pers {
        per.sort();
        if !per.is_empty() {
            most = most.max(per[per.len() / 2]);
        }
    }
    if most == 1 && !hollow && !thin && blot_at_tip(dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 0;
    }
    // (un corchete y una barra nacen en la punta de la plica: si allí no hay nada, lo que la cruza más adentro es la ligadura
    // de un adorno, que llega a la cabeza)
    if most == 1 && !hollow && !thin && bare_tip(dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 0;
    }
    if most == 1 && !hollow && !thin && arc_past_tip(dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 0;
    }
    if most == 1 && !hollow && !thin && slur_across(bin, dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 0;
    }
    if most >= 1 && !up && !hollow && !thin && arc_before(dark, w, h, col, e, sp, most) {
        most -= 1;
    }
    if most == 2 && !hollow && !thin && slur_by_beam(dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 1;
    }
    if most == 2 && !hollow && !thin && steep_slur(dark, w, h, col, if up { s } else { e }, up, sp) {
        most = 1;
    }
    // (y las barras que siguen por fuera cuando la plica sólo llega a la de dentro)
    if (1..3).contains(&most) && !hollow && !thin {
        let tip = if up { s } else { e };
        let beyond = outer_beams(dark, w, h, col, tip, up, sp);
        // (una línea del pentagrama pegada a la barra la hace parecer dos: por dentro de la punta no hay tinta para tantas)
        let d = (0.6 * sp).round() as usize;
        let thick = |x: usize| (0..(1.6 * sp) as usize).filter(|&k| dark[if up { tip + k } else { tip - k } * w + x] == 1).count() as f32;
        if beyond > 0 && most == 2 && thick(col - d) + thick(col + d) < 1.5 * sp {
            most = 1;
        }
        most = (most + beyond).min(3);
    }
    if !hollow {
        // (con ninguna contada también se mira: dos o tres rayas cruzadas parecen luego un corchete)
        // (con las rayas pegadas a la barra del grupo, los trazos de la plica no dicen cuántas barras hay: se cuentan más allá)
        let merged = struck_group(dark, w, h, col, (s, e), up, cy, sp).filter(|_| most >= 1 && !thin);
        let struck = merged.is_none() && tremolo(dark, w, h, col, (s, e), up, cy, sp, if most == 0 { 2 } else { most });
        if let Some(beams) = merged {
            most = beams;
        } else if struck {
            most = 0;
        } else if let Some(flags) = struck_flag(dark, w, h, col, (s, e), up, cy, sp).filter(|_| most >= 1) {
            most = flags;
        } else if most >= 2 && struck_beam(dark, w, h, col, (s, e), up, cy, sp) {
            most = 1;
        } else if most >= 2 && slashed_beam(dark, w, h, col, if up { s } else { e }, up, cy, sp) {
            most -= 1;
        } else if most < 2 {
            most = most.max(thin_flags(bin, dark, w, h, col, (s, e), up, cy, sp));
        }
        // (dos corchetes de una nota suelta, el segundo pegado a una línea)
        if most == 1 && !struck && !thin && two_flags(dark, w, h, col, if up { s } else { e }, up, cy, sp) {
            most = 2;
        }
        // (tres corchetes de una nota suelta, el último sobre una línea del pentagrama)
        if most == 2 && three_flags(dark, w, h, col, if up { s } else { e }, up, cy, sp) {
            most = 3;
        }
        let tip = if up { s } else { e };
        if (most == 1 || most == 2) && (stub_beam(dark, w, h, col, tip, up, cy, sp, most as usize, 0.8) || most == 1 && stub_beam(dark, w, h, col, tip, up, cy, sp, 1, 1.5)) {
            most += 1;
        }
        if most == 1 && !thin && steep_pair(dark, w, h, col, tip, up, sp) {
            most = 2;
        }
        if most >= 2 && !thin && hung_flat(dark, w, h, col, tip, up, cy, sp, most) {
            most -= 1;
        }
        if (3..=4).contains(&most) && !thin && pen_flags(dark, w, h, col, tip, up, sp) {
            most = 2;
        }
        if most == 2 && lone_flag(dark, w, h, col, tip, up, sp) {
            most = 1;
        }
        // (el contorno de la blanca de otra voz, al pie de la plica, también se curva)
        let other = heads.iter().any(|&(hx, hy, _, open)| open && (hx - col as f32).abs() <= 1.3 * sp && (hy - tip as f32).abs() <= 1.3 * sp);
        if most == 0 && !struck && !other && curved_flag(dark, w, h, col, tip, up, sp) {
            most = 1;
        }
        if most == 0 && !struck && steep_beam(dark, w, h, col, if up { s } else { e }, up, sp, thin) {
            most = 1;
        }
    }
    // (semifusas: una barra más, a la misma distancia que las otras)
    if most == 3 && !hollow && !thin && fourth_beam(dark, w, h, col, if up { s } else { e }, up, cy, sp) {
        most = 4;
    }
    (true, most, if up { 1 } else { -1 })
}

/// ¿La segunda barra es una ligadura que pasa junto a la primera? En todas las columnas de un lado hay dos trazos, y uno es bastante más
/// fino que el otro.
fn slur_by_beam(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (out, inn) = ((0.8 * sp) as usize, (1.7 * sp) as usize);
    let (ya, yb) = if up { (tip.saturating_sub(out), (tip + inn).min(h - 1)) } else { (tip.saturating_sub(inn), (tip + out).min(h - 1)) };
    // (la plica de un libro viejo puede pasar de la barra de fuera hasta la línea siguiente, y la ventana corta entonces la de dentro: cada
    // trazo se mide entero)
    let whole = |x: usize, r: (usize, usize)| {
        let most = (0.8 * sp) as usize;
        let more = if up {
            if r.1 == yb { (1..=most).take_while(|&k| yb + k < h && dark[(yb + k) * w + x] == 1).count() } else { 0 }
        } else if r.0 == ya {
            (1..=most.min(ya)).take_while(|&k| dark[(ya - k) * w + x] == 1).count()
        } else {
            0
        };
        (r.1 - r.0 + 1 + more) as f32
    };
    let thick = |x: usize| -> Vec<f32> { runs_in(dark, w, x, ya, yb).into_iter().map(|r| whole(x, r)).filter(|&t| t >= 2.0).collect() };
    let side = |right: bool| {
        let ks = (0.4 * sp).round() as usize..=(1.05 * sp).round() as usize;
        let at = |k: usize| if right { Some(col + k).filter(|&x| x < w) } else { col.checked_sub(k) };
        // (a la derecha pueden ser dos corchetes: una barra sigue igual de gruesa más allá)
        let beam = || at((1.5 * sp) as usize).is_some_and(|x| thick(x).iter().any(|t| (0.42 * sp..=0.7 * sp).contains(t)));
        ks.clone().all(|k| {
            at(k).is_some_and(|x| {
                let t = thick(x);
                let (a, b) = (t.iter().copied().fold(0.0, f32::max), t.iter().copied().fold(f32::MAX, f32::min));
                t.len() == 2 && (0.42 * sp..=0.7 * sp).contains(&a) && b <= 0.75 * a && b <= 0.365 * sp
            })
        }) && (!right || beam())
    };
    // (si a un lado hay dos del mismo grueso, son dos barras)
    let two = |right: bool| {
        let n = [0.55f32, 0.8].iter().filter(|d| {
            let d = (**d * sp).round() as usize;
            let x = if right { (col + d).min(w - 1) } else { col.saturating_sub(d) };
            let t = thick(x);
            t.iter().filter(|&&q| q >= 0.4 * sp).count() >= 2 || t.iter().any(|&q| q > 0.75 * sp)
        });
        n.count() > 0
    };
    !two(false) && !two(true) && (side(false) || side(true))
}

/// ¿Lo que cruza la plica cerca de su punta es una ligadura larga? Se ve a los dos lados, seguida y con un tercio de espacio de grueso
/// como mucho; una barra es más gruesa, y un corchete sólo está a la derecha.
#[allow(clippy::too_many_arguments)]
fn slur_across(bin: &[u8], dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (out, inn) = ((1.0 * sp) as usize, (1.7 * sp) as usize);
    let (ya, yb) = if up { (tip.saturating_sub(out), (tip + inn).min(h - 1)) } else { (tip.saturating_sub(inn), (tip + out).min(h - 1)) };
    let side = |right: bool| -> Option<(f32, usize, usize)> {
        let mut at: Option<(f32, f32)> = None;
        let (mut slim, mut all) = (0, 0);
        for k in (0.4 * sp).round() as usize..=(1.05 * sp).round() as usize {
            let x = if right { col + k } else { col.checked_sub(k)? };
            if x >= w {
                return None;
            }
            let mut runs: Vec<(usize, usize)> = Vec::new();
            // (la línea del pentagrama puede quedar suelta a un píxel)
            let mut most = 0.0f32;
            for q in runs_in(dark, w, x, ya, yb) {
                most = most.max((q.1 - q.0 + 1) as f32);
                match runs.last_mut() {
                    Some(l) if q.0 - l.1 <= 2 => l.1 = q.1,
                    _ => runs.push(q),
                }
            }
            runs.retain(|r| r.1 > r.0);
            // (sobre una línea del pentagrama parece más gruesa, pero no en todas partes)
            if most > 0.46 * sp {
                return None;
            }
            slim += (most <= 0.365 * sp) as usize;
            all += 1;
            let mid = |r: &(usize, usize)| (r.0 + r.1) as f32 / 2.0;
            let next = match at {
                None => *runs.first().filter(|_| runs.len() == 1)?,
                Some((_, y)) => *runs.iter().find(|r| (mid(r) - y).abs() <= 2.0)?,
            };
            at = Some((at.map_or(mid(&next), |a| a.0), mid(&next)));
        }
        at.map(|a| (a.0, slim, all))
    };
    match (side(false), side(true)) {
        (Some(a), Some(b)) => {
            // (la plica asoma por fuera de ella; la de una barra acaba en su borde)
            let past = if up { a.0.min(b.0) - tip as f32 } else { tip as f32 - a.0.max(b.0) };
            (a.0 - b.0).abs() <= 0.5 * sp && (2 * (a.1 + b.1) >= a.2 + b.2 || past >= 0.55 * sp)
        }
        // (a un lado se ha borrado con la línea del pentagrama que tapa)
        (Some(a), None) | (None, Some(a)) if a.1 == a.2 => {
            let right = side(false).is_some();
            [0.45f32, 0.6].iter().all(|d| {
                let d = (d * sp).round() as usize;
                let x = if right { (col + d).min(w - 1) } else { col.saturating_sub(d) };
                runs_in(dark, w, x, ya, yb).is_empty() && runs_in(bin, w, x, ya, yb).iter().any(|r| r.0 as f32 <= a.0 + 0.2 * sp && r.1 as f32 >= a.0 - 0.2 * sp && ((r.1 - r.0 + 1) as f32) < 0.46 * sp)
            })
        }
        _ => false,
    }
}

/// ¿Hay cuatro barras en la punta de la plica? Medio espacio a un lado o al otro se cortan cuatro tramos del grueso de una barra,
/// a distancias iguales y sin llegar a la cabeza.
#[allow(clippy::too_many_arguments)]
fn fourth_beam(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32) -> bool {
    let room = (cy - tip as f32).abs() - 0.4 * sp;
    if room < 2.6 * sp {
        return false;
    }
    let four = |x: usize| -> bool {
        if x >= w {
            return false;
        }
        // (centro y grueso de cada tramo, desde un espacio por fuera de la punta: la barra va inclinada)
        let from = (1.0 * sp) as isize;
        let ink = |k: isize| {
            let y = if up { tip as isize + k } else { tip as isize - k };
            y >= 0 && (y as usize) < h && dark[y as usize * w + x] == 1
        };
        let mut runs: Vec<(isize, isize)> = Vec::new();
        for k in -from..=(room.min(4.2 * sp)) as isize {
            if ink(k) {
                match runs.last_mut() {
                    Some(r) if r.1 + 1 == k => r.1 = k,
                    _ => runs.push((k, k)),
                }
            }
        }
        runs.retain(|r| (r.1 - r.0 + 1) as f32 >= 0.2 * sp);
        let Some(first) = runs.iter().position(|r| (r.1 as f32) > -0.15 * sp) else { return false };
        let four = &runs[first.min(runs.len())..];
        if four.len() < 4 || four[0].0 as f32 > 0.7 * sp {
            return false;
        }
        let (thick, mid) = (|r: &(isize, isize)| (r.1 - r.0 + 1) as f32, |r: &(isize, isize)| (r.0 + r.1) as f32 / 2.0);
        let one = thick(&four[1]);
        let steps: Vec<f32> = (0..3).map(|k| mid(&four[k + 1]) - mid(&four[k])).collect();
        let step = (steps[0] + steps[1] + steps[2]) / 3.0;
        four[..4].iter().all(|r| thick(r) <= 0.75 * sp && (thick(r) - one).abs() <= 0.12 * sp)
            && (0.5 * sp..=1.05 * sp).contains(&step)
            && steps.iter().all(|s| (s - step).abs() <= 0.15 * sp)
    };
    [0.45f32, 0.65].iter().any(|d| {
        let d = (d * sp).round() as usize;
        four(col.saturating_sub(d)) || four(col + d)
    })
}

/// Barras que pasan por fuera de la punta de la plica. La principal es siempre la de fuera, así que quien llega a la de dentro
/// las lleva todas, aunque su plica no las toque (verovio, y muchas ediciones antiguas, cortan las plicas de en medio).
fn outer_beams(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> u8 {
    let d = (0.6 * sp).round() as usize;
    if col < d || col + d >= w {
        return 0;
    }
    // altura a `k` píxeles hacia fuera de la punta
    let at = |k: usize| if up { tip.checked_sub(k) } else { Some(tip + k).filter(|&y| y < h) };
    // (hueco, grosor) de la primera mancha que hay hacia fuera en una columna, desde `from`
    let band = |x: usize, from: usize| -> Option<(usize, usize)> {
        let ink = |k: usize| at(k).is_some_and(|y| dark[y * w + x] == 1);
        let a = (from..from + (0.75 * sp) as usize).find(|&k| ink(k))?;
        let b = (a..a + (1.2 * sp) as usize).find(|&k| !ink(k))?;
        Some((a, b - a))
    };
    let mut from = 1;
    let mut n = 0;
    while n < 2 {
        // el hueco se ve en la propia plica y la barra sigue a los dos lados, con el mismo grosor y en línea recta
        let Some((mut a, mut t)) = band(col, from) else { break };
        let clear = a > from;
        // (una línea del pentagrama cruza el hueco)
        if t as f32 <= 0.15 * sp + 1.0 {
            let Some(next) = band(col, a + t) else { break };
            (a, t) = next;
        }
        if !clear || (a - from) as f32 > 0.5 * sp || !(0.36 * sp..=0.75 * sp).contains(&(t as f32)) {
            break;
        }
        let side = |x: usize| {
            // (inclinada, la de dentro asoma por un lado: se mira la racha que queda a la altura que toca)
            let mut k = 1;
            while let Some((b, u)) = band(x, k) {
                if b.abs_diff(a) as f32 <= 0.35 * sp && u.abs_diff(t) as f32 <= 0.2 * sp {
                    return Some(b as f32 - a as f32);
                }
                k = b + u;
                if k > a + sp as usize {
                    break;
                }
            }
            None
        };
        let (Some(l), Some(r)) = (side(col - d), side(col + d)) else { break };
        if (l + r).abs() > 0.15 * sp + 1.0 {
            break;
        }
        // (más fina que la de dentro: una ligadura pegada a una línea del pentagrama)
        let inner = [col - d, col + d].map(|x| {
            let ink = |k: usize| tip.checked_add_signed(if up { k as isize - from as isize } else { from as isize - k as isize }).is_some_and(|y| y < h && dark[y * w + x] == 1);
            let first = (0..from + sp as usize).find(|&k| ink(k)).unwrap_or(0);
            (first..first + 2 * sp as usize).take_while(|&k| ink(k)).count()
        });
        if (t as f32) < 0.74 * inner[0].min(inner[1]) as f32 {
            break;
        }
        // (la de la otra mano pasa igual de cerca, pero ninguna plica del grupo llega a ella)
        let Some((p, q)) = at(from).zip(at(a - 1)) else { break };
        if ![true, false].iter().any(|&right| bridged(dark, w, h, col, (p.min(q), p.max(q)), right, sp)) {
            break;
        }
        // (con dos voces enredadas, la barra de la otra acaba antes que la de dentro; la principal nunca es más corta)
        let tilt = (r - l) / (2.0 * d as f32);
        let length = |out: f32, right: bool| {
            let dark_at = |k: usize| {
                let x = if right { col + k } else { col.wrapping_sub(k) };
                let y = out + if right { tilt } else { -tilt } * k as f32;
                let y = if up { tip as f32 - y } else { tip as f32 + y };
                x < w && y >= 0.0 && (y as usize) < h && dark[y as usize * w + x] == 1
            };
            (0..(16.0 * sp) as usize).take_while(|&k| dark_at(k) || dark_at(k + 1)).count() as f32
        };
        let (inner, outer) = (from as f32 - 1.0 - 0.2 * sp, a as f32 + t as f32 / 2.0);
        if [true, false].iter().any(|&right| length(inner, right) > length(outer, right) + 0.5 * sp) {
            break;
        }
        n += 1;
        from = a + t;
    }
    n
}

/// ¿Cruza una plica el hueco blanco entre dos barras (filas `gap` en la columna `col`)? Se sigue el hueco hacia un lado.
fn bridged(dark: &[u8], w: usize, h: usize, col: usize, gap: (usize, usize), right: bool, sp: f32) -> bool {
    let most = (0.8 * sp) as usize;
    let mut mid = (gap.0 + gap.1) / 2;
    let half = (gap.1 - gap.0) / 2 + 1;
    for k in 1..=(16.0 * sp) as usize {
        let x = if right { col + k } else { col.wrapping_sub(k) };
        if x >= w {
            return false;
        }
        let ink = |y: usize| y < h && dark[y * w + x] == 1;
        if ink(mid) {
            // (una línea del pentagrama cruza el hueco sin llenarlo)
            if (mid.saturating_sub(half)..=mid + half).all(ink) {
                return true;
            }
            continue;
        }
        let above = (1..=most).take_while(|&d| d <= mid && !ink(mid - d)).count();
        let below = (1..=most).take_while(|&d| !ink(mid + d)).count();
        if above + below >= most {
            return false;
        }
        if above + below + 2 >= half {
            mid = mid + (below + 1) / 2 - (above + 1) / 2;
        }
    }
    false
}

/// Una barra en la punta de la plica y, más adentro, la ligadura de un adorno que la cruza: es fina a la izquierda y a la
/// derecha sube o baja mucho más deprisa que una barra.
fn steep_slur(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (d1, d2, len) = ((0.4 * sp).round() as usize, (0.55 * sp).round() as usize, (2.4 * sp) as usize);
    if col < d2 + 1 || col + d2 + 1 >= w {
        return false;
    }
    let (ya, yb) = if up { (tip.saturating_sub((0.3 * sp) as usize), (tip + len).min(h - 1)) } else { (tip.saturating_sub(len), (tip + (0.3 * sp) as usize).min(h - 1)) };
    // (centro y grosor de lo que hay en esa columna, desde la punta)
    let marks = |x: usize, least: f32| {
        let mut r: Vec<(f32, f32)> = runs_in(dark, w, x, ya, yb).iter().map(|r| ((r.0 + r.1) as f32 / 2.0, (r.1 - r.0 + 1) as f32)).filter(|r| r.1 >= least * sp).collect();
        if !up {
            r.reverse();
        }
        r
    };
    let (near, far, left) = (marks(col + d1, 0.18), marks(col + d2, 0.18), marks(col - d1, 0.0));
    let (Some(a), Some(b), Some(p), Some(q)) = (near.first(), far.first(), near.get(1), far.get(1)) else { return false };
    let slope = ((q.0 - p.0) - (b.0 - a.0)).abs() / (d2 - d1).max(1) as f32;
    slope >= 1.1 && left.iter().any(|m| m.1 <= 0.5 * sp && (m.0 - p.0).abs() <= 1.2 * sp && (m.0 - p.0).abs() >= 0.2 * sp && (m.0 - a.0).abs() > 0.4 * sp)
}

/// La ligadura de un adorno que acaba por la izquierda en una plica hacia abajo: un arco corto y fino que sube hacia ella, sin
/// nada enfrente. Una barra es paralela a la de la punta, y el trocito de una semicorchea también.
fn arc_before(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, sp: f32, most: u8) -> bool {
    let (d1, d2, len) = ((0.25 * sp).round().max(2.0) as usize, (0.6 * sp).round() as usize, (2.6 * sp) as usize);
    let reach = (2.2 * sp) as usize;
    if col < reach + 1 || col + d2 + 1 >= w || d2 <= d1 {
        return false;
    }
    let (ya, yb) = (tip.saturating_sub(len), (tip + (0.3 * sp) as usize).min(h - 1));
    let runs = |x: usize| runs_in(dark, w, x, ya, yb);
    let mid = |r: &(usize, usize)| (r.0 + r.1) as f32 / 2.0;
    let size = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32;
    let (near, far) = (runs(col - d1), runs(col - d2));
    // (el trazo de más arriba, el que está más cerca de la cabeza)
    let Some(p) = near.iter().find(|r| size(r) >= 0.12 * sp) else { return false };
    let Some(q) = far.iter().filter(|r| size(r) >= 0.12 * sp).min_by(|a, b| (mid(a) - mid(p)).abs().total_cmp(&(mid(b) - mid(p)).abs())) else { return false };
    if size(p) > 0.5 * sp || size(q) > 0.5 * sp || runs(col + d1).iter().any(|r| (mid(r) - mid(p)).abs() <= 0.6 * sp) {
        return false;
    }
    // un solo trazo de un lado al otro: no el resto de una línea del pentagrama junto al trocito de barra de una semicorchea
    let mut at = *p;
    for x in (col - d2..col - d1).rev() {
        let Some(r) = runs(x).into_iter().filter(|r| r.0 <= at.1 + 1 && r.1 + 1 >= at.0).max_by_key(|r| r.1 - r.0) else { return false };
        at = r;
    }
    if at != *q {
        return false;
    }
    // (la barra de la punta, si la hay)
    let bar = |v: &[(usize, usize)]| v.iter().rev().find(|r| size(r) >= 0.28 * sp).copied();
    let tilt = if most >= 2 { bar(&near).zip(bar(&far)).map_or(0.0, |(a, b)| mid(&b) - mid(&a)) } else { 0.0 };
    if (mid(q) - mid(p) - tilt) / ((d2 - d1) as f32) < 0.5 {
        return false;
    }
    // (y se ha contado: hay más barras o corchetes de los que se ven sin él, a un lado o al otro)
    let marks = |x: usize| runs(x).iter().filter(|r| size(r) >= 0.28 * sp && r.1 as f32 >= mid(p) - 0.3 * sp).map(|r| if size(r) >= 0.89 * sp { 2 } else { 1 }).sum::<usize>();
    let before = far.iter().filter(|r| *r != q && size(r) >= 0.28 * sp).map(|r| if size(r) >= 0.89 * sp { 2 } else { 1 }).sum::<usize>();
    if most as usize <= before.max((col + d1..=col + d2).map(marks).max().unwrap_or(0)) {
        return false;
    }
    // el arco se acaba enseguida
    let mut at = *q;
    for x in (col - reach..col - d2).rev() {
        let Some(r) = runs_in(dark, w, x, at.0.saturating_sub(2), (at.1 + 2).min(h - 1)).into_iter().max_by_key(|r| r.1 - r.0) else { return true };
        if size(&r) > 0.6 * sp {
            return false;
        }
        at = r;
    }
    false
}

/// Una ligadura que empieza pegada a la plica y sigue más allá de su punta: un trazo fino y casi vertical a la derecha. Un
/// corchete y una barra nacen en la punta, y más allá no hay nada.
fn arc_past_tip(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (from, to) = (col + ((0.15 * sp).round() as usize).max(2), col + (2.2 * sp) as usize);
    if to >= w {
        return false;
    }
    let (inner, outer) = ((0.6 * sp) as isize, (0.7 * sp) as isize);
    // (el corchete grueso de la letra manuscrita tapa la punta: la plica sigue hasta donde él nace)
    let on = |k: isize| {
        let y = if up { tip as isize - k } else { tip as isize + k };
        y >= 0 && (y as usize) < h && (col.saturating_sub(1)..=col + 1).any(|x| dark[y as usize * w + x] == 1)
    };
    if ((0.3 * sp) as isize..=outer).any(on) {
        return false;
    }
    // (y a la izquierda no llega ninguna barra)
    let (ya, yb) = (tip.saturating_sub((1.2 * sp) as usize), (tip + (1.2 * sp) as usize).min(h - 1));
    if [0.3, 0.5, 0.7].iter().any(|&k| {
        let d = (k * sp) as usize;
        d <= col && runs_in(dark, w, col - d, ya, yb).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 0.3 * sp)
    }) {
        return false;
    }
    let mut at: Option<(usize, usize)> = None;
    let mut gap = 0;
    for k in -inner..=outer {
        let y = if up { tip as isize - k } else { tip as isize + k };
        if y < 0 || y as usize >= h {
            return false;
        }
        let row = y as usize * w;
        // (el primer trazo a la derecha de la plica)
        let Some(a) = (from..=to).find(|&x| dark[row + x] == 1) else {
            gap += 1;
            if gap > (0.2 * sp) as usize {
                return false;
            }
            continue;
        };
        gap = 0;
        let b = (a..w).take_while(|&x| dark[row + x] == 1).last().unwrap_or(a);
        // (una barra de compás cercana no empieza junto a la plica)
        if at.is_none() && (a - col) as f32 > 0.75 * sp {
            return false;
        }
        if (b - a + 1) as f32 > 0.9 * sp || at.is_some_and(|p| a > p.1 + 2 || b + 2 < p.0) {
            return false;
        }
        at = Some((a, b));
    }
    at.is_some()
}

/// ¿Está sola la plica en su punta, sin tinta a ningún lado durante más de un espacio, y la cruza más adentro un trazo fino?
fn bare_tip(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (near, far, free) = (((0.15 * sp).round() as usize).max(2), (0.6 * sp) as usize, (0.95 * sp) as usize);
    if col < far + 1 || col + far + 1 >= w {
        return false;
    }
    // (la punta puede haberse alargado hasta la línea del pentagrama con un hilo de un píxel: la plica empieza donde tiene su grueso)
    let at = |k: usize| if up { tip + k } else { tip.saturating_sub(k) };
    let wide = |k: usize| (col - 2..=col + 2).filter(|&x| at(k) < h && dark[at(k) * w + x] == 1).count();
    let skip = if wide((1.3 * sp) as usize) >= 2 { (0..(0.7 * sp) as usize).take_while(|&k| wide(k) <= 1).count() } else { 0 };
    let tip = at(skip);
    let (ya, yb) = if up { (tip.saturating_sub(free / 2), tip + free) } else { (tip.saturating_sub(free), tip + free / 2) };
    // (una línea del pentagrama mal borrada no cuenta)
    let clear = |x: usize| runs_in(dark, w, x, ya, yb.min(h - 1)).iter().all(|r| (r.1 - r.0 + 1) as f32 <= 0.15 * sp);
    (near..=far).all(|k| clear(col + k) && clear(col - k))
}

/// ¿Lo que hay junto a la punta de la plica es el arranque de una ligadura o un punto (de repetición, de picado) que la roza?
/// Un corchete baja enseguida hacia la cabeza y una barra es gruesa y llega a otra plica; esto es fino y no baja.
fn blot_at_tip(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (near, far) = ((0.4 * sp).round() as usize, (1.6 * sp) as usize);
    if col < far || col + far >= w {
        return false;
    }
    let (ya, yb) = if up { (tip.saturating_sub((0.6 * sp) as usize), tip + (1.8 * sp) as usize) } else { (tip.saturating_sub((1.8 * sp) as usize), tip + (0.6 * sp) as usize) };
    let yb = yb.min(h - 1);
    let long = |r: &(usize, usize)| r.1 + 1 - r.0;
    // (a la izquierda de la plica no puede haber nada)
    if runs_in(dark, w, col - near, ya, yb).iter().any(|r| long(r) as f32 >= 0.3 * sp) {
        return false;
    }
    let first: Vec<(usize, usize)> = runs_in(dark, w, col + near, ya, yb).into_iter().filter(|r| long(r) as f32 >= 0.2 * sp).collect();
    let toward = |r: (usize, usize)| if up { (r.0 + r.1) as f32 / 2.0 } else { -((r.0 + r.1) as f32) / 2.0 };
    // (los dos puntos de una repetición son dos)
    !first.is_empty() && first.into_iter().all(|start| {
        let (mut at, mut most, mut even) = (start, long(&start), 0usize);
        for k in near + 1..=far {
            let Some(r) = runs_in(dark, w, col + k, at.0.saturating_sub(1), (at.1 + 1).min(h - 1)).into_iter().max_by_key(long) else { break };
            // (entera, no sólo el trozo que toca a la columna anterior)
            let (mut a, mut b) = r;
            while a > 0 && dark[(a - 1) * w + col + k] == 1 && b - a < sp as usize { a -= 1; }
            while b + 1 < h && dark[(b + 1) * w + col + k] == 1 && b - a < sp as usize { b += 1; }
            at = (a, b);
            most = most.max(long(&at));
            even += (long(&at).abs_diff(long(&start)) <= 1) as usize;
            if toward(at) > toward(start) + 0.15 * sp {
                return false;
            }
        }
        if most as f32 >= 0.52 * sp {
            return false;
        }
        // el corchete recto de algunos programas es un trozo de barra: igual de grueso de punta a punta
        // y sale justo de la punta de la plica (una ligadura sale de más adentro). Un punto se redondea.
        let edge = if up { start.0 } else { start.1 };
        if edge.abs_diff(tip) as f32 <= 0.2 * sp && long(&start) as f32 >= 0.3 * sp && even as f32 >= 0.4 * sp {
            return false;
        }
        // si sigue, la ligadura engorda, y una barra fina es siempre igual de gruesa y acaba en la plica de otra nota
        if long(&start) as f32 > 0.36 * sp || most <= long(&start) {
            return runs_in(dark, w, col + far, at.0.saturating_sub(1), (at.1 + 1).min(h - 1)).is_empty();
        }
        for x in col + far + 1..(col + (20.0 * sp) as usize).min(w) {
            let Some((mut a, mut b)) = runs_in(dark, w, x, at.0.saturating_sub(1), (at.1 + 1).min(h - 1)).into_iter().max_by_key(long) else { return true };
            while a > 0 && dark[(a - 1) * w + x] == 1 && b - a < (2.0 * sp) as usize { a -= 1; }
            while b + 1 < h && dark[(b + 1) * w + x] == 1 && b - a < (2.0 * sp) as usize { b += 1; }
            if b - a >= (1.6 * sp) as usize {
                return false;
            }
            at = (a, b);
        }
        false
    })
}

/// Corchete de una sola corchea que nace grueso en la punta de la plica y enseguida se afina y se vuelve hacia la cabeza (la
/// letra de Finale): a medio espacio de la plica ya es más fino que una barra. Se sigue columna a columna desde la punta.
fn curved_flag(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let reach = (0.75 * sp).round() as usize;
    if col + reach >= w {
        return false;
    }
    // distancia a la punta, creciendo hacia la cabeza
    let runs = |x: usize, far: usize| -> Vec<(usize, usize)> {
        let ink = |d: usize| if up { tip + d < h && dark[(tip + d) * w + x] == 1 } else { d <= tip && dark[(tip - d) * w + x] == 1 };
        let mut out: Vec<(usize, usize)> = Vec::new();
        for d in (0..=far).filter(|&d| ink(d)) {
            match out.last_mut() {
                Some(r) if r.1 + 1 == d => r.1 = d,
                _ => out.push((d, d)),
            }
        }
        out
    };
    let long = |r: &(usize, usize)| r.1 - r.0;
    let from = ((0.25 * sp).round() as usize).max(2);
    let Some(first) = runs(col + from, (1.6 * sp) as usize).into_iter().max_by_key(long) else { return false };
    if ((first.1 - first.0 + 1) as f32) < 0.35 * sp || first.0 as f32 > 0.9 * sp {
        return false;
    }
    let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
    let mut at = first;
    for k in from + 1..=reach {
        let next = runs(col + k, (2.6 * sp) as usize).into_iter().filter(|r| r.0 <= at.1 + 1 && r.1 + 1 >= at.0).max_by_key(long);
        match next {
            // siempre hacia la cabeza y sin engordar
            Some(r) if mid(r) >= mid(at) - 1.0 && long(&r) <= long(&at) + 2 => at = r,
            _ => return false,
        }
    }
    mid(at) - mid(first) >= 0.5 * sp && long(&at) < first.1 - first.0
}

/// Última barra partida muy corta (abcjs: un cuadradito de medio espacio junto a la plica), después de las `most` que ya se han
/// contado: igual de gruesa que ellas, pegada a la plica por un lado y cortada a plomo por el otro, antes de `long_to` espacios.
/// Puede ir hacia donde no hay barras.
fn stub_beam(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32, most: usize, long_to: f32) -> bool {
    let (over, reach) = ((0.4 * sp) as usize, (long_to * sp) as usize);
    if col < reach + 2 || col + reach + 2 >= w {
        return false;
    }
    let far = ((most as f32 + 0.9) * sp).min((cy - tip as f32).abs() - 0.7 * sp).max(0.0) as usize;
    let (ya, yb) = if up { (tip.saturating_sub(over), (tip + far).min(h - 1)) } else { (tip.saturating_sub(far), (tip + over).min(h - 1)) };
    let long = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32;
    // trazos gruesos de una columna, desde la punta de la plica hacia la cabeza
    let runs = |side: isize, k: usize| -> Vec<(usize, usize)> {
        let x = (col as isize + side * k as isize) as usize;
        let mut r: Vec<(usize, usize)> = runs_in(dark, w, x, ya, yb).into_iter().filter(|r| long(r) >= 0.28 * sp).collect();
        if !up {
            r.reverse();
        }
        r
    };
    let (from, to) = (((0.2 * sp).round() as usize).max(2), (0.4 * sp).round() as usize);
    let long_enough = |r: &(usize, usize)| long(r) >= 0.33 * sp;
    [-1isize, 1].into_iter().any(|side| {
        let Some(&stub) = runs(side, from).last() else { return false };
        if !(0.33 * sp..=0.72 * sp).contains(&long(&stub)) || !(from + 1..=to).all(|k| runs(side, k).last().is_some_and(|b| b.0.abs_diff(stub.0).max(b.1.abs_diff(stub.1)) <= 1 + (k - from).max(1))) {
            return false;
        }
        // (la larga nace en esta plica, y la barra de fuera sigue más allá: ni la barra partida de la nota de al lado ni un corchete)
        let far_bar = || {
            let long = (1.35 * sp) as usize;
            let x = |k: usize| (col as isize + side * k as isize).max(0) as usize;
            let mut at = match runs(side, from)[..] { [a, ..] => a, _ => return false };
            x(long) + 1 < w && x(long) > 0 && (from + 1..=long).all(|k| {
                let next = runs_in(dark, w, x(k), ya.saturating_sub(long), (yb + long).min(h - 1)).into_iter().filter(|r| r.0 <= at.1 && r.1 >= at.0).max_by_key(|r| r.1 - r.0);
                at = next.unwrap_or((0, 0));
                next.is_some_and(|r| long_enough(&r))
            })
        };
        let born = || (1..from).all(|k| runs(side, k).iter().any(|r| r.0 <= stub.1 && r.1 >= stub.0));
        if long_to > 1.0 && !(born() && far_bar()) {
            return false;
        }
        // (si asoma por los dos lados es la raya de un trémolo, no una barra)
        if runs(-side, from).iter().any(|r| r.0 <= stub.1 && r.1 >= stub.0 && (long(r) - long(&stub)).abs() <= 0.2 * sp) {
            return false;
        }
        // acaba de golpe (con las barras inclinadas, a otra altura)
        let (mut k, mut at) = (to, runs(side, to)[runs(side, to).len() - 1]);
        while k <= reach {
            let x = (col as isize + side * (k as isize + 1)) as usize;
            let Some(r) = runs_in(dark, w, x, ya, yb).into_iter().filter(|r| r.0 <= at.1 && r.1 >= at.0).max_by_key(|r| r.1 - r.0) else { break };
            (k, at) = (k + 1, r);
        }
        if k > reach || long(&at) < 0.6 * long(&stub) {
            return false;
        }
        // las barras de verdad siguen por este lado o por el otro
        let Some(beams) = [runs(side, reach + 1), runs(side, k + 2), runs(-side, to)].into_iter().find(|r| r.len() == most && r.iter().all(|b| (long(b) - long(&stub)).abs() <= 0.25 * sp)) else { return false };
        // (con la barra muy inclinada, a la altura que tiene junto a la plica)
        let here = runs(side, from);
        let last = if here.len() == most + 1 { here[most - 1] } else { beams[most - 1] };
        let gap = if up { stub.0 as f32 - last.1 as f32 } else { last.0 as f32 - stub.1 as f32 } - 1.0;
        (0.05 * sp..=0.7 * sp).contains(&gap) && beams.iter().all(|b| (long(b) - long(&stub)).abs() <= 0.25 * sp)
    })
}

/// Corchete ancho de una letra manuscrita (MuseJazz): junto a la plica es tan grueso como dos barras fundidas, pero es una sola
/// cuña que baja enseguida hacia la cabeza, y no hay otro corchete debajo.
fn lone_flag(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (over, far) = ((0.3 * sp) as usize, (2.4 * sp) as usize);
    let (ya, yb) = if up { (tip.saturating_sub(over), tip + far) } else { (tip.saturating_sub(far), tip + over) };
    let yb = yb.min(h - 1);
    let (near, reach) = (((0.2 * sp).round() as usize).max(2), (0.85 * sp).round() as usize);
    // (lo más fino son líneas del pentagrama)
    let runs = |x: usize| -> Vec<(usize, usize)> { runs_in(dark, w, x, ya, yb).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.32 * sp).collect() };
    // (a la izquierda no hay barras; sí puede empezar ya la cabeza de arriba del acorde)
    let beam = |r: &(usize, usize)| (if up { r.0 as f32 - tip as f32 } else { tip as f32 - r.1 as f32 }) < 1.05 * sp;
    if col < reach || col + reach >= w || runs(col - near).iter().any(beam) {
        return false;
    }
    // (dos barras fundidas por la foto siguen hasta la nota de al lado; un corchete se acaba antes)
    let carries_on = || ((1.05 * sp) as usize..=(1.5 * sp) as usize).all(|d| col + d < w && runs(col + d).iter().any(beam));
    let mut seen = Vec::new();
    for x in col + near..=col + reach {
        // (ni el arranque de una ligadura, por fuera de la punta)
        let v: Vec<(usize, usize)> = runs(x).into_iter().filter(|r| if up { r.1 as f32 > tip as f32 + 0.25 * sp } else { (r.0 as f32) < tip as f32 - 0.25 * sp }).collect();
        // (en una foto, la primera columna aún coge trozos de la plica desenfocada, y la última, el final del propio corchete)
        let (a, b) = match v[..] {
            [r] => r,
            [r, ..] if up && x == col + near && !carries_on() => r,
            [r, q] if up && x == col + reach && q.0 as f32 - tip as f32 >= 1.85 * sp => r,
            _ => return false,
        };
        seen.push(((b - a + 1) as f32, if up { a - ya } else { yb - b } as f32));
    }
    let (first, last) = (seen[0], seen[seen.len() - 1]);
    // (hacia la punta baja más empinado, y con una línea del pentagrama pegada parece más grueso)
    let steep = seen.len() * 6 / 10;
    first.0 >= 0.8 * sp && seen.iter().enumerate().all(|(k, r)| r.0 <= if k >= steep { 1.8 } else { 1.5 } * first.0) && last.1 - first.1 >= 0.45 * sp
}

/// Los dos corchetes anchos de una semicorchea manuscrita (MuseJazz): cada uno es tan grueso como dos barras fundidas. Son dos cuñas
/// seguidas a la derecha de la plica que bajan enseguida hacia la cabeza y se acaban pronto.
fn pen_flags(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (over, len) = ((0.3 * sp) as usize, (3.4 * sp) as usize);
    let (ya, yb) = if up { (tip.saturating_sub(over), (tip + len).min(h - 1)) } else { (tip.saturating_sub(len), (tip + over).min(h - 1)) };
    // (desde la punta: dónde empieza cada mancha y cuánto mide, en espacios)
    let runs = |x: usize| -> Vec<(f32, f32)> {
        let mut v: Vec<(f32, f32)> = runs_in(dark, w, x, ya, yb).iter().map(|r| (if up { r.0 as f32 - tip as f32 } else { tip as f32 - r.1 as f32 } / sp, (r.1 - r.0 + 1) as f32 / sp)).filter(|r| r.1 >= 0.3).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    };
    let at = |k: f32| (k * sp).round() as usize;
    if col < at(0.6) || col + at(1.6) >= w || (at(0.25)..=at(0.6)).any(|d| runs(col - d).iter().any(|r| r.0 < 1.6)) {
        return false;
    }
    // (separadas o, en una foto, fundidas en una)
    let two = |d: usize| match runs(col + d)[..] {
        // (el tercero de una fusa sería igual de grueso)
        [_, _, c, ..] if c.0 < 2.8 && c.1 >= 0.6 => false,
        [a, b, ..] => a.0 < 0.75 && (0.7..=1.45).contains(&a.1) && (0.7..=1.45).contains(&b.1) && b.0 - a.0 - a.1 <= 0.35,
        [a] => a.0 < 0.75 && (1.8..=2.5).contains(&a.1),
        _ => false,
    };
    let near: Vec<usize> = (at(0.25)..=at(0.55)).collect();
    let top = |d: usize| runs(col + d).first().map(|r| r.0);
    let falls = top(at(0.2)).zip(top(at(0.85))).is_some_and(|(a, b)| b - a >= 0.4);
    // (detrás hay un hueco; el silencio que sigue puede estar muy cerca)
    let ends = (at(1.05)..=at(1.5)).any(|d| !runs(col + d).iter().any(|r| r.0 < 1.0));
    near.iter().filter(|&&d| two(d)).count() * 10 >= near.len() * 7 && falls && ends
}

/// El palo de un ♭ manuscrito colgado de las barras, justo a la derecha de la plica, se cuenta como otra barra: es una racha larga y
/// fina, y entre la plica y él sólo están las barras.
#[allow(clippy::too_many_arguments)]
fn hung_flat(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32, most: u8) -> bool {
    let far = (1.1 * sp) as usize;
    if !up || col + far >= w {
        return false;
    }
    let ya = tip.saturating_sub((0.4 * sp) as usize);
    let yb = ((cy + 0.3 * sp) as usize).min(h - 1);
    let runs = |x: usize| -> Vec<f32> { runs_in(dark, w, x, ya, yb).into_iter().map(|r| (r.1 - r.0 + 1) as f32).filter(|&l| l >= 0.3 * sp).collect() };
    let bars = |x: usize| { let v = runs(x); (v.len() + 1 == most as usize && v.iter().all(|&l| l <= 0.85 * sp)).then_some(()) };
    // (la columna de entre la plica y el palo)
    let before = ((0.2 * sp) as usize).max(3);
    let Some(pole) = (before..=far).find(|&k| runs(col + k).iter().any(|&l| l >= 2.2 * sp)) else { return false };
    // (a la izquierda tampoco están todas)
    let left = runs_in(dark, w, col.saturating_sub(before), ya, (cy - 0.8 * sp).max(ya as f32) as usize).iter().filter(|r| (0.3 * sp..=0.85 * sp).contains(&((r.1 - r.0 + 1) as f32))).count();
    left < most as usize && pole > before && (before..pole.saturating_sub(1).max(before + 1)).all(|k| bars(col + k).is_some())
        && (pole..=pole + (0.35 * sp) as usize).any(|k| col + k < w && !runs(col + k).iter().any(|&l| l >= 2.2 * sp))
}

/// Dos barras muy inclinadas en una plica del extremo del grupo: a medio espacio de ella la de fuera ya queda más allá de la
/// punta. Las dos, rectas y paralelas, prolongadas hasta la plica, dan en la punta y a una barra de distancia de ella.
fn steep_pair(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32) -> bool {
    let (near, far) = ((0.35 * sp).round() as usize, (1.1 * sp).round() as usize);
    if col < far || col + far >= w {
        return false;
    }
    let (ya, yb) = (tip.saturating_sub((2.2 * sp) as usize), (tip + (2.2 * sp) as usize).min(h - 1));
    [-1isize, 1].into_iter().any(|side| {
        // (centros, hacia dentro de la punta, de las dos manchas de una columna)
        let two = |k: usize| -> Option<(f32, f32)> {
            let x = (col as isize + side * k as isize) as usize;
            let mut runs: Vec<(usize, usize)> = runs_in(dark, w, x, ya, yb).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.25 * sp).collect();
            if !up {
                runs.reverse();
            }
            // (más adentro ya puede empezar la cabeza de la nota de al lado; una tercera barra estaría más cerca)
            let (&a, &b) = (runs.first()?, runs.get(1)?);
            if runs.get(2).is_some_and(|c| (c.0 + c.1).abs_diff(b.0 + b.1) as f32 / 2.0 < 1.05 * sp) {
                return None;
            }
            let thick = |r: (usize, usize)| (0.38 * sp..=0.78 * sp).contains(&((r.1 - r.0 + 1) as f32));
            let mid = |r: (usize, usize)| if up { (r.0 + r.1) as f32 / 2.0 - tip as f32 } else { tip as f32 - (r.0 + r.1) as f32 / 2.0 };
            (thick(a) && thick(b)).then(|| (mid(a), mid(b)))
        };
        let (Some(p), Some(q)) = (two(near), two(far)) else { return false };
        if !(near..=far).all(|k| two(k).is_some()) {
            return false;
        }
        let run = (far - near) as f32;
        let (s1, s2) = ((q.0 - p.0) / run, (q.1 - p.1) / run);
        let (at1, at2) = (p.0 - s1 * near as f32, p.1 - s2 * near as f32);
        // (la segunda llega a la plica: el trozo de barra de la nota de al lado se queda antes)
        let joined = (1..near).all(|k| {
            let d = at2 + s2 * k as f32;
            let y = if up { tip as f32 + d } else { tip as f32 - d };
            y >= 0.0 && (y as usize) < h && dark[y as usize * w + (col as isize + side * k as isize) as usize] == 1
        });
        joined && s1 <= -0.35 && (s1 - s2).abs() <= 0.15 && (-0.1 * sp..=0.55 * sp).contains(&at1) && (0.6 * sp..=1.05 * sp).contains(&(at2 - at1))
    })
}

/// Barra muy inclinada que en esta plica está en su extremo más bajo (o más alto, si va hacia abajo): a medio espacio de la
/// plica ya queda más allá de la punta. Se sigue desde la punta, columna a columna, mientras tenga el grosor de una barra.
fn steep_beam(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, sp: f32, thin: bool) -> bool {
    let least = if thin { 0.2 } else { 0.33 } * sp;
    let reach = (1.3 * sp) as usize;
    [-1isize, 1].into_iter().any(|side| {
        let mut last: Option<(usize, usize)> = None;
        let first = tip;
        for k in 3..=reach {
            let x = col as isize + side * k as isize;
            if x < 0 || x as usize >= w {
                return false;
            }
            let ink = |y: usize| y < h && dark[y * w + x as usize] == 1;
            let near = (0.25 * sp) as usize;
            let (ya, yb) = last.unwrap_or((tip.saturating_sub(near), tip + near));
            // racha más larga que toca la de la columna anterior
            let mut best: Option<(usize, usize)> = None;
            let mut y = ya;
            while y <= yb {
                if ink(y) {
                    let (mut a, mut b) = (y, y);
                    while a > 0 && ink(a - 1) { a -= 1 }
                    while ink(b + 1) { b += 1 }
                    if best.map_or(true, |(p, q)| b - a > q - p) {
                        best = Some((a, b));
                    }
                    y = b;
                }
                y += 1;
            }
            match best {
                Some((a, b)) if (least..=0.95 * sp).contains(&((b - a + 1) as f32)) => last = Some((a, b)),
                _ => return false,
            }
        }
        // se aleja más allá de la punta, con pendiente
        last.is_some_and(|(a, b)| if up { (a as f32) < first as f32 - 0.25 * sp } else { b as f32 > first as f32 + 0.25 * sp })
    })
}

/// Rachas verticales de tinta de la columna `x` entre `ya` e `yb`: (inicio, fin).
fn runs_in(img: &[u8], w: usize, x: usize, ya: usize, yb: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for y in ya..=yb {
        if img[y * w + x] == 1 {
            match out.last_mut() {
                Some(r) if r.1 + 1 == y => r.1 = y,
                _ => out.push((y, y)),
            }
        }
    }
    out
}

/// Trémolo o redoble: una, dos o tres rayas cortas que cruzan la plica y sobresalen lo mismo por los dos lados, lejos de la punta.
/// No son barras: una barra llega a la plica de otra nota y sale de la punta.
#[allow(clippy::too_many_arguments)]
fn tremolo(dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32, most: u8) -> bool {
    let near = (0.4 * sp).round() as usize;
    if col < (2.0 * sp) as usize || col + (2.0 * sp) as usize >= w {
        return false;
    }
    let (ya, yb) = if up { (s.saturating_sub((0.5 * sp) as usize), (cy - 0.6 * sp).max(0.0) as usize) } else { ((cy + 0.6 * sp) as usize, (e + (0.5 * sp) as usize).min(h - 1)) };
    // rayas de un lado: (centro, columnas que mide desde la plica)
    let side = |right: bool| -> Vec<(f32, f32)> {
        let at = |d: usize| if right { col + d } else { col - d };
        runs_in(dark, w, at(near), ya, yb)
            .into_iter()
            .filter(|r| (0.2 * sp..0.9 * sp).contains(&((r.1 - r.0 + 1) as f32)))
            .map(|r| {
                let (mut a, mut b, mut d) = (r.0, r.1, near);
                while d < (1.9 * sp) as usize {
                    let next = runs_in(dark, w, at(d + 1), a.saturating_sub(1), (b + 1).min(h - 1));
                    let Some(n) = next.iter().max_by_key(|n| n.1 - n.0) else { break };
                    (a, b, d) = (n.0, n.1, d + 1);
                }
                ((r.0 + r.1) as f32 / 2.0, d as f32)
            })
            .collect()
    };
    let (left, right) = (side(false), side(true));
    // (una raya sola con más corchetes es otra cosa: se cuentan como están)
    if left.is_empty() || left.len() != right.len() || left.len() == 1 && most != 1 {
        return false;
    }
    let short = |d: f32| (0.4 * sp..=1.35 * sp).contains(&d);
    let tip = if up { s } else { e } as f32;
    // (una sola raya podría ser un trozo de barra: tiene que quedar más lejos de la punta)
    // (menos en una plica corta, si asoma exactamente igual por los dos lados, muy poco y subiendo hacia la derecha)
    let even = |l: &(f32, f32), r: &(f32, f32)| l.1.max(r.1) <= 0.95 * sp && (l.1 - r.1).abs() <= 0.2 * sp && (0.12 * sp..=0.6 * sp).contains(&(l.0 - r.0)) && (cy - tip).abs() < 4.6 * sp;
    let clear = if left.len() == 1 && even(&left[0], &right[0]) { 0.0 } else if left.len() == 1 { 0.8 * sp } else { 0.3 * sp };
    left.iter().zip(&right).all(|(l, r)| short(l.1) && short(r.1) && (l.1 - r.1).abs() <= 0.5 * sp && (l.0 - r.0).abs() <= 0.6 * sp && ((l.0 + r.0) / 2.0 - tip).abs() >= clear)
}

/// Redoble en la plica de una nota suelta con corchetes: las rayas asoman por los dos lados, lejos de la punta, y los corchetes, sólo por
/// la derecha y desde la punta. Devuelve cuántos corchetes hay.
#[allow(clippy::too_many_arguments)]
fn struck_flag(dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32) -> Option<u8> {
    let far = (1.1 * sp) as usize;
    if col < far + 1 || col + far + 1 >= w {
        return None;
    }
    let (ya, yb) = if up { (s.saturating_sub(2), (cy - 0.7 * sp).max(0.0) as usize) } else { ((cy + 0.7 * sp) as usize, (e + 2).min(h - 1)) };
    let tip = if up { s } else { e } as f32;
    let rows = |x: usize| -> Vec<(usize, usize)> { runs_in(dark, w, x, ya, yb).into_iter().filter(|r| r.1 > r.0 + 1).collect() };
    let mid = |r: &(usize, usize)| (r.0 + r.1) as f32 / 2.0;
    let left = rows(col - (0.3 * sp).round() as usize);
    let bar = |r: &(usize, usize)| (0.3 * sp..=0.75 * sp).contains(&((r.1 - r.0 + 1) as f32)) && (mid(r) - tip).abs() >= 1.1 * sp;
    if !(1..=3).contains(&left.len()) || !left.iter().all(bar) || !rows(col - far).is_empty() {
        return None;
    }
    // (pegado a la plica cada corchete es un trazo aparte)
    let right = rows(col + (0.2 * sp).round().max(2.0) as usize);
    let (bars, flags): (Vec<(usize, usize)>, Vec<(usize, usize)>) = right.iter().copied().partition(|r| left.iter().any(|l| (mid(l) - mid(r)).abs() <= 0.45 * sp));
    let first = flags.iter().map(|r| if up { r.0 as f32 - tip } else { tip - r.1 as f32 }.abs()).fold(f32::MAX, f32::min);
    (bars.len() == left.len() && (1..=2).contains(&flags.len()) && first <= 0.9 * sp && flags.iter().all(|r| (mid(r) - tip).abs() <= 1.9 * sp)).then_some(flags.len() as u8)
}

/// Redoble de dos o tres rayas en la plica de una corchea con barra: por el lado sin barra sólo asoman las rayas, y por el otro, además
/// de la barra, que sigue, las mismas rayas cortas.
#[allow(clippy::too_many_arguments)]
fn struck_beam(dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32) -> bool {
    let (near, far) = ((0.4 * sp).round() as usize, (1.3 * sp) as usize);
    if col < far + 1 || col + far + 1 >= w {
        return false;
    }
    let (ya, yb) = if up { (s.saturating_sub((0.5 * sp) as usize), (cy - 0.6 * sp).max(0.0) as usize) } else { ((cy + 0.6 * sp) as usize, (e + (0.5 * sp) as usize).min(h - 1)) };
    let rows = |x: usize| -> Vec<f32> { runs_in(dark, w, x, ya, yb).into_iter().filter(|r| (0.2 * sp..1.0 * sp).contains(&((r.1 - r.0 + 1) as f32))).map(|r| (r.0 + r.1) as f32 / 2.0).collect() };
    let even = |v: &[f32]| v.windows(2).all(|p| (0.55 * sp..1.25 * sp).contains(&(p[1] - p[0])));
    [true, false].into_iter().any(|open| {
        // `open`: el lado de la plica al que no llega la barra
        // (a la izquierda si `open`)
        let side = |d: usize, free: bool| rows(if free == open { col - d } else { col + d });
        let (free, held) = (side(near, true), side(near, false));
        (2..=3).contains(&free.len()) && even(&free) && held.len() >= free.len() && side(far, true).is_empty() && side(far, false).len() == 1
            // (inclinadas hacia arriba a la derecha: a la izquierda quedan más abajo que a la derecha)
            && free.iter().filter(|&&y| held.iter().any(|&q| (0.1 * sp..=0.7 * sp).contains(&(if open { y - q } else { q - y })))).count() + 1 >= free.len()
    })
}

/// Redoble en la plica de la primera o la última nota de un grupo, con la primera raya pegada a la barra: por el lado de fuera asoman dos o
/// tres rayas iguales, que siguen al otro lado, más arriba a la derecha. Devuelve las barras que hay pasadas las rayas.
#[allow(clippy::too_many_arguments)]
fn struck_group(dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32) -> Option<u8> {
    let (near, far) = ((0.4 * sp).round() as usize, (1.35 * sp) as usize);
    if col < far + 1 || col + far + 1 >= w {
        return None;
    }
    let slack = (0.4 * sp) as usize;
    let (ya, yb) = if up { (s.saturating_sub(slack), (cy - 0.6 * sp).max(0.0) as usize) } else { ((cy + 0.6 * sp) as usize, (e + slack).min(h - 1)) };
    let tip = if up { s } else { e } as f32;
    let rows = |x: usize| -> Vec<(usize, usize)> { runs_in(dark, w, x, ya, yb).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.22 * sp).collect() };
    let mid = |r: &(usize, usize)| (r.0 + r.1) as f32 / 2.0;
    let bar = |r: &(usize, usize)| (0.35 * sp..=0.8 * sp).contains(&((r.1 - r.0 + 1) as f32));
    [true, false].into_iter().find_map(|left| {
        let at = |d: usize, free: bool| if free == left { col - d } else { col + d };
        let free = rows(at(near, true));
        let even = free.windows(2).all(|p| (0.6 * sp..1.1 * sp).contains(&(mid(&p[1]) - mid(&p[0]))));
        if !(2..=3).contains(&free.len()) || !free.iter().all(bar) || !even || !rows(at(far, true)).is_empty() {
            return None;
        }
        // (cada raya sigue al otro lado de la plica, más arriba a la derecha)
        let cross = free.iter().all(|r| {
            let y = mid(r) + if left { -0.35 } else { 0.35 } * sp;
            y >= 0.0 && dark[(y.round() as usize).min(h - 1) * w + at(near, false)] == 1
        });
        let beams = rows(at(far, false));
        let first = beams.iter().map(|r| (mid(r) - tip).abs()).fold(f32::MAX, f32::min);
        // (las barras acaban en la punta de la plica, y la primera raya de fuera queda más adentro)
        let inner = free.iter().all(|r| (mid(r) - tip).abs() >= 0.7 * sp);
        ((1..=2).contains(&beams.len()) && beams.iter().all(bar) && first <= 0.6 * sp && cross && inner).then_some(beams.len() as u8)
    })
}

/// Raya de trémolo en la plica de una nota que ya va con barra: cruza la plica, inclinada y corta por los dos lados, más adentro
/// que la barra. Una segunda barra partida sólo asoma por un lado.
fn slashed_beam(dark: &[u8], w: usize, h: usize, col: usize, tip: usize, up: bool, cy: f32, sp: f32) -> bool {
    let (near, far) = ((0.35 * sp).round() as usize, (1.3 * sp) as usize);
    if col < far + 1 || col + far + 1 >= w {
        return false;
    }
    let (ya, yb) = if up { (tip + (0.7 * sp) as usize, (cy - 0.6 * sp).max(0.0) as usize) } else { ((cy + 0.6 * sp) as usize, tip.saturating_sub((0.7 * sp) as usize)) };
    if yb <= ya {
        return false;
    }
    // (centro junto a la plica, alcance, centro al final)
    let side = |right: bool| -> Vec<(f32, f32, f32)> {
        let at = |d: usize| if right { col + d } else { col - d };
        let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
        runs_in(dark, w, at(near), ya, yb.min(h - 1)).into_iter().filter(|r| (0.3 * sp..0.9 * sp).contains(&((r.1 - r.0 + 1) as f32))).map(|r| {
            let (mut last, mut d) = (r, near);
            while d <= far {
                let Some(n) = runs_in(dark, w, at(d + 1), last.0.saturating_sub(1), (last.1 + 1).min(h - 1)).into_iter().max_by_key(|n| n.1 - n.0) else { break };
                (last, d) = (n, d + 1);
            }
            (mid(r), d as f32, mid(last))
        }).collect()
    };
    let short = |d: f32| (0.45 * sp..=1.2 * sp).contains(&d);
    let right = side(true);
    side(false).iter().any(|l| short(l.1) && right.iter().any(|r| short(r.1) && (l.1 - r.1).abs() <= 0.45 * sp && (0.1 * sp..=0.6 * sp).contains(&(l.0 - r.0)) && l.2 >= l.0 && r.2 <= r.0))
}

/// Corchetes finos (MuseScore, Sibelius): sólo son gruesos pegados a la plica y siguen como un trazo de 2 píxeles hacia la
/// cabeza, así que a medio espacio de la plica ya no miden lo que una barra. Cuenta las cuñas pegadas a la derecha de la
/// plica de las que sale un trazo que avanza hacia la cabeza.
#[allow(clippy::too_many_arguments)]
fn thin_flags(bin: &[u8], dark: &[u8], w: usize, h: usize, col: usize, (s, e): (usize, usize), up: bool, cy: f32, sp: f32) -> u8 {
    // borde derecho de la plica: el más repetido entre sus filas
    let mut ends = std::collections::HashMap::<usize, usize>::new();
    for y in s..=e {
        let mut x = col;
        while x + 1 < w && bin[y * w + x + 1] == 1 && x - col < sp as usize {
            x += 1;
        }
        *ends.entry(x).or_default() += 1;
    }
    let Some(edge) = ends.iter().max_by_key(|(x, n)| (**n, std::cmp::Reverse(**x))).map(|(x, _)| *x) else { return 0 };
    let wide = (1.5 * sp) as usize;
    if (edge - col) as f32 > 0.35 * sp || edge + wide >= w {
        return 0;
    }
    let (ya, yb) = if up { (s, (cy - 0.8 * sp).max(0.0) as usize) } else { ((cy + 0.8 * sp) as usize, e) };
    if yb <= ya {
        return 0;
    }
    // cuñas a 2 píxeles de la plica (una línea del pentagrama borrada puede partirlas)
    let mut wedges: Vec<(usize, usize)> = Vec::new();
    for r in runs_in(dark, w, edge + 2, ya, yb) {
        match wedges.last_mut() {
            // (dos corchetes gruesos casi se tocan: juntos ya no son una cuña)
            Some(l) if r.0 - l.1 <= 3 && ((r.1 - l.0 + 1) as f32) < 1.3 * sp => l.1 = r.1,
            _ => wedges.push(r),
        }
    }
    wedges.retain(|r| (0.28 * sp..1.3 * sp).contains(&((r.1 - r.0 + 1) as f32)));
    let tip = if up { s } else { e };
    let toward = |y: usize| if up { y as f32 - tip as f32 } else { tip as f32 - y as f32 };
    // la primera sale de la punta
    let first = wedges.iter().map(|r| if up { toward(r.0) } else { toward(r.1) }).fold(f32::MAX, f32::min);
    if first > 0.9 * sp {
        return 0;
    }
    // la segunda, a menos de 1,3 espacios de la primera (más allá puede ser la cabeza de otra voz)
    wedges.retain(|r| (if up { toward(r.0) } else { toward(r.1) }) <= first + 1.3 * sp);
    // tinta que no es de una línea del pentagrama ni de una barra (en gris claro también: el trazo es muy fino)
    let ink = |x: usize, y: usize| {
        let lim = wide + 2;
        // (sobre una línea gruesa vale lo que queda al borrarla)
        [(bin, lim), (dark, (0.75 * sp) as usize)].iter().any(|&(img, lim)| {
            let at = |q: usize| img[y * w + q] == 1;
            at(x) && (1..=lim).take_while(|&d| x + d < w && at(x + d)).count() + (1..=lim).take_while(|&d| d <= x && at(x - d)).count() < lim
        })
    };
    let good = wedges
        .iter()
        .filter(|r| {
            // trazo que sale de la cuña, sin volver a la plica
            let mut seen = std::collections::HashSet::new();
            let mut stack: Vec<(usize, usize)> = (r.0..=r.1).map(|y| (edge + 2, y)).filter(|&(x, y)| ink(x, y)).collect();
            let start = if up { toward(r.0) } else { toward(r.1) };
            let (mut far, mut out) = (0f32, 0usize);
            while let Some((x, y)) = stack.pop() {
                if !seen.insert((x, y)) {
                    continue;
                }
                if x == edge + wide {
                    // (a doble tamaño, una hilera de un píxel es el borde de una línea del pentagrama)
                    let alone = |q: Option<usize>| q.is_none_or(|q| q >= h || !ink(x, q));
                    if sp >= 16.0 && alone(y.checked_sub(1)) && alone(Some(y + 1)) {
                        continue;
                    }
                    return false; // una barra o una ligadura
                }
                far = far.max(toward(y) - start);
                out = out.max(x - edge);
                // (con el salto que deja una línea borrada)
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1), (0, 2), (0, -2), (0, 3), (0, -3), (0, 4), (0, -4)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx > edge as i32 && ny >= s as i32 && ny <= e as i32 && (ny as usize) < h && ink(nx as usize, ny as usize) {
                        stack.push((nx as usize, ny as usize));
                    }
                }
            }
            far >= 1.2 * sp && out as f32 >= 0.4 * sp
        })
        .count();
    // (dos corchetes hacia arriba no se cruzan y ya se cuentan bien por su grosor)
    good.min(if up { 1 } else { 2 }) as u8
}

/// ¿Es `blob` un trozo de barra y no una cabeza? `head` y `blob` son (x0, x1, y central, hueca) y `dir` la plica de `head`.
/// Lo es si una misma plica sale de `head`, llega a `blob` y acaba ahí (la de un acorde sigue más allá de la última
/// cabeza), y de `blob` sale una barra hacia un lado que `head` no tiene o la plica de otra de las cabezas `heads`.
/// `packed`: `blob` tiene otra cabeza pegada al lado.
fn beam_blob(bin: &[u8], clean: &[u8], w: usize, h: usize, head: (usize, usize, f32, bool), blob: (usize, usize, f32, bool), heads: &[(usize, usize, f32, bool)], dir: i8, sp: f32, packed: bool) -> bool {
    let len = (blob.2 - head.2) * -(dir as f32);
    if dir == 0 || len < 1.8 * sp || len > 6.0 * sp {
        return false;
    }
    let (ca, cb) = (head.0.max(blob.0).saturating_sub(3), (head.1.min(blob.1) + 3).min(w - 1));
    let (ya, yb) = (head.2.min(blob.2) as usize, (head.2.max(blob.2) as usize).min(h - 1));
    // racha vertical oscura desde `y` alejándose de la otra cabeza
    let beyond = |x: usize, y: usize, down: bool| -> f32 {
        let mut n = 0usize;
        while n < (3.0 * sp) as usize && (if down { y + n + 1 < h } else { y > n }) && bin[(if down { y + n + 1 } else { y - n - 1 }) * w + x] == 1 {
            n += 1;
        }
        n as f32
    };
    let solid = |x: usize, ya: usize, yb: usize| -> bool {
        let mut gap = 0;
        (ya..=yb).all(|y| {
            gap = if bin[y * w + x] == 1 { 0 } else { gap + 1 };
            gap <= 2
        })
    };
    let Some(c) = (ca..=cb).find(|&x| solid(x, ya, yb) && beyond(x, blob.2 as usize, dir < 0) <= 1.7 * sp && beyond(x, head.2 as usize, dir > 0) <= 1.2 * sp) else {
        return false;
    };
    if beyond(c, blob.2 as usize, dir < 0) <= 1.2 * sp && beam_beside(clean, w, h, blob, sp) && !beam_beside(clean, w, h, head, sp) {
        return true;
    }
    // la barra puede ir casi toda por encima de una línea del pentagrama, que al borrarse se la lleva: se mira sin borrarla
    let (l, r) = raw_beam_sides(bin, w, h, blob, sp, dir);
    let (hl, hr) = raw_beam_sides(bin, w, h, head, sp, 0);
    if !packed && (l || r) && !hl && !hr {
        return true;
    }
    // dos notas muy juntas: el bulto ocupa toda la barra y de su otro extremo sale, hacia el mismo lado, la plica de la
    // nota vecina, que llega hasta la cabeza de ésta. (Con dos voces en octavas de la nota de abajo sale también una
    // plica junto a la de arriba, pero es la suya y no acaba en una tercera cabeza.)
    let away = |o: &(usize, usize, f32, bool)| (blob.2 - o.2) * -(dir as f32);
    heads.iter().filter(|o| (o.0, o.1) != (head.0, head.1) && away(o) >= 1.8 * sp && away(o) <= 6.0 * sp).any(|o| {
        let (oa, ob) = (blob.2.min(o.2) as usize, (blob.2.max(o.2) as usize).min(h - 1));
        (blob.0.max(o.0).saturating_sub(3)..=(blob.1.min(o.1) + 3).min(w - 1))
            .any(|x| x.abs_diff(c) as f32 >= 1.0 * sp && solid(x, oa, ob) && beyond(x, o.2 as usize, dir > 0) <= 1.2 * sp)
    })
}

/// ¿Lo que hay en (cx, cy) es un trozo de barra que va de una plica a otra? Desde ahí la tinta llega a las dos con el grueso de
/// una barra; una cabeza se afina hacia el lado que no tiene plica.
fn stem_to_stem(clean: &[u8], w: usize, h: usize, cx: f32, cy: f32, sp: f32) -> bool {
    let (x0, y0) = (cx.round() as usize, cy.round() as usize);
    let around = (0.4 * sp) as usize;
    if x0 >= w || y0 + around >= h || y0 < around {
        return false;
    }
    let long = |r: &(usize, usize)| r.1 + 1 - r.0;
    let whole = |x: usize, (mut a, mut b): (usize, usize)| {
        while a > 0 && clean[(a - 1) * w + x] == 1 { a -= 1; }
        while b + 1 < h && clean[(b + 1) * w + x] == 1 { b += 1; }
        (a, b)
    };
    let Some(start) = runs_in(clean, w, x0, y0 - around, y0 + around).into_iter().max_by_key(long).map(|r| whole(x0, r)) else { return false };
    // columnas hasta la plica
    let side = |right: bool| -> Option<usize> {
        let mut at = start;
        for k in 1..=(4.0 * sp) as usize {
            let x = if right { x0 + k } else { x0.checked_sub(k)? };
            if x >= w {
                return None;
            }
            at = whole(x, runs_in(clean, w, x, at.0.saturating_sub(1), (at.1 + 1).min(h - 1)).into_iter().max_by_key(long)?);
            let thick = long(&at) as f32;
            if thick >= 1.4 * sp {
                return Some(k);
            }
            if thick < 0.3 * sp || thick > 0.95 * sp {
                return None;
            }
        }
        None
    };
    long(&start) as f32 <= 0.95 * sp && side(true).zip(side(false)).is_some_and(|(r, l)| (r + l) as f32 >= 1.7 * sp)
}

/// ¿Sale una barra de la cabeza (o bulto) `b` hacia la izquierda o la derecha? Se sigue la tinta columna a columna
/// hasta 1,2 espacios más allá de su borde y debe tener siempre grosor de barra (0,3 a 2,2 espacios: una o dos, con el resto de una línea).
fn beam_beside(clean: &[u8], w: usize, h: usize, b: (usize, usize, f32, bool), sp: f32) -> bool {
    let (ya, yb) = ((b.2 - 1.1 * sp).max(0.0) as usize, ((b.2 + 1.1 * sp) as usize).min(h - 1));
    let n = (1.2 * sp).round() as usize;
    let side = |right: bool| -> bool {
        (1..=n).all(|k| {
            let x = if right { b.1 + k } else { b.0.wrapping_sub(k) };
            if x >= w {
                return false;
            }
            let (mut run, mut longest) = (0usize, 0usize);
            for y in ya..=yb {
                run = if clean[y * w + x] == 1 { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            longest as f32 >= 0.3 * sp && longest as f32 <= 2.2 * sp
        })
    };
    side(true) || side(false)
}

/// Como `beam_beside`, pero en la imagen con las líneas del pentagrama, que solas no llegan al grosor de una barra. La barra
/// puede ser corta si acaba en la plica de la nota vecina, que con `dir` ha de ir hacia el mismo lado que la de una cabeza
/// con esa plica (la de un adorno pegado va al revés). Devuelve (izquierda, derecha).
fn raw_beam_sides(bin: &[u8], w: usize, h: usize, b: (usize, usize, f32, bool), sp: f32, dir: i8) -> (bool, bool) {
    let (ya, yb) = ((b.2 - 1.1 * sp).max(0.0) as usize, ((b.2 + 1.1 * sp) as usize).min(h - 1));
    let side = |right: bool| -> bool {
        for k in 2..=(1.2 * sp).round() as usize {
            let x = if right { b.1 + k } else { b.0.wrapping_sub(k) };
            if x >= w {
                return false;
            }
            let (mut run, mut longest) = (0usize, 0usize);
            for y in ya..=yb {
                run = if bin[y * w + x] == 1 { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            if longest as f32 >= 1.0 * sp && k as f32 >= 0.4 * sp {
                let line = |side: f32| {
                    let at = |d: f32| (b.2 + side * d * sp).clamp(0.0, (h - 1) as f32) as usize;
                    (at(0.9).min(at(1.5))..=at(0.9).max(at(1.5))).all(|y| bin[y * w + x] == 1)
                };
                return dir == 0 || line(dir as f32) || !line(-dir as f32);
            }
            if (longest as f32) < 0.42 * sp {
                return false;
            }
        }
        true
    };
    (side(false), side(true))
}

/// Puntillos (0, 1 o 2) a la derecha de una cabeza o de un silencio que acaba en `x1`. No valen los que están tras una
/// barra de compás, los dos puntos de una repetición, los restos de una línea del pentagrama ni los que descarta `not_dot`.
/// Con `glued` se busca también el puntillo pegado a una ligadura o, si es `Some(true)`, al corchete de la nota.
#[allow(clippy::too_many_arguments)]
fn count_dots(clean: &[u8], bin: &[u8], w: usize, h: usize, x1: usize, cy: f32, s: &Staff, glued: Option<(bool, bool, bool)>, not_dot: &dyn Fn(&Comp) -> bool) -> (u8, f32) {
    let sp = s.sp;
    let ya = (cy - 0.8 * sp).max(0.0) as usize;
    let yb = ((cy + 0.45 * sp) as usize).min(h - 1);
    let bar = s.barlines.iter().copied().filter(|&b| b > x1 as f32).fold(f32::MAX, f32::min);
    let bad = |d: &Comp| d.x0 as f32 > bar || line_scrap(bin, w, d, sp) || repeat_dot(clean, bin, w, h, d, s) || cut_slur(clean, w, h, d, s) || rest_ball(clean, w, h, d, sp) || not_dot(d);
    let xa = x1 + (0.35 * sp) as usize;
    let xb = (x1 as f32 + 1.45 * sp) as usize;
    // (fuera del pentagrama de un libro viejo el puntillo puede ir a la altura de una línea adicional, y se borra con ella)
    let ball = |d: &Comp| {
        let (dw, dh) = (d.x1 - d.x0 + 1, d.y1 - d.y0 + 1);
        dw.abs_diff(dh) <= 2 && dw.min(dh) as f32 >= 0.3 * sp
    };
    let raw = |d: &Comp| d.x0 as f32 > bar || !ball(d) || not_dot(d);
    let outside = s.worn && (cy < s.top - 0.3 * sp || cy > s.bottom + 0.3 * sp);
    if let Some(d) = twin_dots(clean, w, h, (xa, xb), (ya, yb), sp).filter(|d| !bad(d)) {
        return (2, (d.y0 + d.y1) as f32 / 2.0);
    }
    let first = find_dot(clean, w, h, xa, xb, ya, yb, sp, &bad)
        .or_else(|| if outside { find_dot(bin, w, h, xa, xb, ya, yb, sp, &raw) } else { None })
        .or_else(|| find_glued_dot(clean, w, h, x1, xb, cy, s, glued?, &bad));
    let Some(first) = first else { return (0, 0.0) };
    let at = (first.y0 + first.y1) as f32 / 2.0;
    // segundo puntillo: a la derecha del primero
    let xa2 = first.x1 + (0.2 * sp) as usize;
    let xb2 = first.x1 + (1.1 * sp) as usize;
    // (el de una blanca también puede estar pegado a la ligadura: el mismo disco cabe al lado, a su altura, pero no en medio ni más allá)
    let glued_mate = || {
        let (cx, r) = ((first.x0 + first.x1) as f32 / 2.0, 0.19 * sp);
        let fits = |x: f32, y: f32| {
            let ri = r.ceil() as i32;
            (-ri..=ri).flat_map(|a| (-ri..=ri).map(move |b| (a, b))).filter(|&(a, b)| (a * a + b * b) as f32 <= r * r).all(|(a, b)| {
                let (px, py) = (x.round() as i32 + a, y.round() as i32 + b);
                px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h && clean[py as usize * w + px as usize] == 1
            })
        };
        let near = |x: f32| [-1.0, 0.0, 1.0].iter().any(|d| fits(x, at + d));
        let Some(c) = (0..=(0.35 * sp) as i32).map(|k| cx + 0.4 * sp + k as f32).find(|&x| near(x)) else { return false };
        // (ni es la parte gruesa de un silencio, que sigue por arriba o por abajo)
        let tall = runs_in(clean, w, (c.round() as usize).min(w - 1), (at - sp).max(0.0) as usize, ((at + sp) as usize).min(h - 1)).iter().any(|r| (r.0 as f32) < at + 1.0 && r.1 as f32 > at - 1.0 && (r.1 - r.0 + 1) as f32 > 0.6 * sp);
        r >= 2.0 && c < bar && !tall && (1..(c - cx) as i32).any(|k| !near(cx + k as f32)) && (-2..=2).all(|k| !fits(c + 0.45 * sp, at + k as f32))
    };
    (if find_dot(clean, w, h, xa2, xb2, ya, yb, sp, &bad).is_some() || glued.is_some_and(|g| g.1) && glued_mate() { 2 } else { 1 }, at)
}

/// Los dos puntillos de una nota, que se tocan: dos bolas iguales a la misma altura, con un cuello en el centro.
fn twin_dots(clean: &[u8], w: usize, h: usize, (xa, xb): (usize, usize), (ya, yb): (usize, usize), sp: f32) -> Option<Comp> {
    let (long, high) = ((1.25 * sp) as usize, (0.62 * sp) as usize);
    (ya..=yb.min(h - 1)).flat_map(|y| (xa..=xb.min(w - 1)).map(move |x| (x, y))).filter(|&(x, y)| clean[y * w + x] == 1).find_map(|at| {
        let mut seen = std::collections::HashSet::from([at]);
        let mut stack = vec![at];
        let (mut x0, mut x1, mut y0, mut y1) = (at.0, at.0, at.1, at.1);
        while let Some((x, y)) = stack.pop() {
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            if x1 - x0 >= long || y1 - y0 >= high {
                return None;
            }
            for q in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if q.0 < w && q.1 < h && clean[q.1 * w + q.0] == 1 && seen.insert(q) {
                    stack.push(q);
                }
            }
        }
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        let tall = |x: usize| (y0..=y1).filter(|&y| seen.contains(&(x, y))).count();
        let half = |a: usize, b: usize| (a..=b).map(tall).max().unwrap_or(0);
        let mid = (x0 + x1) / 2;
        let neck = tall(mid).min(tall(mid + 1 - cw % 2));
        let (l, r) = (half(x0, mid - 1), half(mid + 1, x1));
        // (los de la letra manuscrita son rombos inclinados que se tocan de lado a lado: sólo queda una muesca en el centro)
        let row = |y: usize| { let xs = (x0..=x1).filter(|&x| seen.contains(&(x, y))); (xs.clone().min().unwrap_or(x0), xs.max().unwrap_or(x1)) };
        let (top, foot) = (row(y0), row(y1));
        // (o ni eso, y entonces se conocen por el tamaño)
        let pair = cw as f32 >= 1.0 * sp && (2.0..=2.5).contains(&(cw as f32 / ch as f32)) && ch as f32 >= 0.42 * sp;
        let lean = if pair { top.0 > foot.0 && top.1 > foot.1 && top.0 + top.1 >= foot.0 + foot.1 + 3 } else { top.0 >= foot.0 + 2 && top.1 >= foot.1 + 2 };
        let slanted = lean && (pair || (mid.saturating_sub(2)..=mid + 2).any(|x| tall(x) < ch)) && [mid.saturating_sub(4), mid + 3].iter().all(|&x| tall(x) + 2 * pair as usize >= ch);
        ((1.8..=2.6).contains(&(cw as f32 / ch as f32)) && ch as f32 >= 0.3 * sp && l.min(r) + 1 >= ch && (2 * neck <= ch || slanted))
            .then(|| Comp { x0, y0, x1, y1, area: seen.len(), sx: 0.0, sy: 0.0, wide_scan: false })
    })
}

/// Puntillo pegado por la izquierda a una plica (la que hay junto a la columna `edge`), a la altura `y`.
fn dot_on_stem(clean: &[u8], w: usize, h: usize, edge: usize, y: f32, sp: f32) -> bool {
    let m = (0.45 * sp) as usize;
    let (ya, yb) = ((y - 0.6 * sp).max(0.0) as usize, ((y + 0.6 * sp) as usize).min(h - 1));
    let run = |x: usize| runs_in(clean, w, x, ya, yb).into_iter().max_by_key(|r| r.1 - r.0).map(|r| (r.0, r.1, (r.1 - r.0 + 1) as f32));
    // la última columna de la plica
    let Some(stem) = (edge.saturating_sub(3)..=edge + (0.45 * sp) as usize).rev().find(|&x| x + 2 * m < w && run(x).is_some_and(|r| r.2 >= 1.1 * sp)) else { return false };
    let cols: Vec<_> = (stem + 1..=stem + 2 * m).map_while(run).collect();
    let tall = cols.iter().map(|r| r.2).fold(0.0, f32::max);
    let (wide, top, foot) = (cols.len() as f32, cols.iter().map(|r| r.0).min().unwrap_or(0) as f32, cols.iter().map(|r| r.1).max().unwrap_or(0) as f32);
    (0.25 * sp..=0.55 * sp).contains(&wide) && (0.25 * sp..=0.55 * sp).contains(&tall) && foot - top <= 0.55 * sp && ((top + foot) / 2.0 - y).abs() <= 0.25 * sp
}

/// Bola de un silencio de corchea separada de su palo al binarizar: a su derecha empieza un trazo fino que baja inclinado
/// hacia la izquierda. Una plica o una barra de compás son verticales.
fn rest_ball(clean: &[u8], w: usize, h: usize, d: &Comp, sp: f32) -> bool {
    let (xa, xb) = (d.x0, ((d.x1 as f32 + 0.9 * sp) as usize).min(w - 1));
    let (ya, yb) = (d.y1 + (0.2 * sp) as usize, d.y1 + (1.4 * sp) as usize);
    if yb >= h {
        return false;
    }
    // extremo derecho del trazo en cada fila (las de una línea del pentagrama borrada pueden faltar)
    let ends: Vec<(usize, usize)> = (ya..=yb)
        .filter_map(|y| {
            let right = (xa..=xb).rev().find(|&x| clean[y * w + x] == 1)?;
            // (entero, también lo que sigue a la derecha: el borde de una cabeza no es un trazo fino)
            let width = (0..=right).rev().take_while(|&x| clean[y * w + x] == 1).count() + (right + 1..w).take_while(|&x| clean[y * w + x] == 1).count();
            Some((right, width))
        })
        .collect();
    let thin = ends.iter().filter(|e| e.1 as f32 <= 0.35 * sp).count();
    if thin * 10 < (yb + 1 - ya) * 8 {
        return false;
    }
    // (en las dos mitades: en una cabeza con la plica hacia abajo sólo se mete la primera fila)
    let (top, mid, foot) = (ends[0].0, ends[ends.len() / 2].0, ends[ends.len() - 1].0);
    let slant = top as f32 - foot as f32;
    top > mid && mid > foot && (0.2 * sp..=0.8 * sp).contains(&slant) && ends.windows(2).all(|p| p[1].0 <= p[0].0 + 1)
}

/// Resto de una línea del pentagrama mal borrada (entre dos plicas, junto a una barra...): es más bajo que un puntillo y en
/// `bin`, la imagen sin borrar líneas, sigue a los dos lados.
fn line_scrap(bin: &[u8], w: usize, d: &Comp, sp: f32) -> bool {
    (d.y1 - d.y0 + 1) as f32 <= 0.36 * sp
        && d.x0 > 0
        && d.x1 + 1 < w
        && (d.y0..=d.y1).all(|y| bin[y * w + d.x0 - 1] == 1 && bin[y * w + d.x1 + 1] == 1)
}

/// Arranque de una ligadura cortado al borrar la línea del pentagrama que cruza: el trozo suelto llega hasta la línea y el
/// trazo sigue al otro lado. Un puntillo está en el centro de un espacio y no toca ninguna línea.
fn cut_slur(clean: &[u8], w: usize, h: usize, d: &Comp, s: &Staff) -> bool {
    let half = 0.5 * s.line_px;
    let from_mid = (((d.y0 + d.y1) as f32 / 2.0 - s.top) / s.sp).rem_euclid(1.0) - 0.5;
    if from_mid.abs() < 0.13 {
        return false; // centrado en un espacio, como un puntillo
    }
    if from_mid.abs() > 0.36 {
        return true; // encima de una línea nunca hay un puntillo
    }
    let (dw, dh) = (d.x1 - d.x0 + 1, d.y1 - d.y0 + 1);
    // (entero y redondo, con las filas de los extremos más cortas que la de en medio: a una ligadura cortada le queda un lado recto)
    let row = |y: usize| (d.x0..=d.x1).filter(|&x| clean[y * w + x] == 1).count();
    let col = |x: usize| (d.y0..=d.y1).filter(|&y| clean[y * w + x] == 1).count();
    let (least, short) = (dw.min(dh), |n: usize| n * 4 <= dw.min(dh) * 3);
    if from_mid.abs() < 0.3 && dw.abs_diff(dh) <= 1 && least >= 7 && least as f32 >= 0.36 * s.sp && [row(d.y0), row(d.y1), col(d.x0), col(d.x1)].into_iter().all(short) && row((d.y0 + d.y1) / 2) == dw {
        return false;
    }
    // (en un libro viejo los puntillos no van tan centrados: vale una bola llena)
    if s.worn && dw.abs_diff(dh) <= 2 && dw.min(dh) as f32 >= 0.3 * s.sp {
        let ink = (d.y0..=d.y1).flat_map(|y| (d.x0..=d.x1).map(move |x| y * w + x)).filter(|&i| clean[i] == 1).count();
        if ink * 100 >= 68 * dw * dh {
            return false;
        }
    }
    // (también las líneas adicionales, que se borran a la altura que les toca aunque ahí sólo pase la ligadura)
    (-4i32..=8).any(|k| {
        let line = s.top + k as f32 * s.sp;
        // (toca la franja de la línea: un puntillo, en medio del espacio, no llega)
        if d.y0 as f32 <= line + half && d.y1 as f32 >= line - half {
            return true;
        }
        // primera fila al otro lado de la línea
        let (gap, down) = if line > d.y1 as f32 { (line - half - d.y1 as f32, true) } else if line < d.y0 as f32 { (d.y0 as f32 - line - half, false) } else { return false };
        if gap > 2.0 {
            return false;
        }
        let far = |j: usize| if down { (line + half).ceil() as usize + j } else { ((line - half).floor() as usize).saturating_sub(j) };
        let (xa, xb) = (d.x0 as f32 - 0.1 * s.sp, d.x1 as f32 + 0.8 * s.sp);
        (1..4).any(|j| far(j) < h && (xa as usize..=(xb as usize).min(w - 1)).filter(|&x| clean[far(j) * w + x] == 1).count() >= 2)
    })
}

/// ¿Es uno de los dos puntos de una repetición? Los dos están en los espacios centrales, uno encima del otro.
fn repeat_dot(clean: &[u8], bin: &[u8], w: usize, h: usize, d: &Comp, s: &Staff) -> bool {
    let (cx, cy) = ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0);
    let (y1, y2) = (s.top + 1.5 * s.sp, s.top + 2.5 * s.sp);
    let mate = if (cy - y1).abs() < 0.3 * s.sp {
        y2
    } else if (cy - y2).abs() < 0.3 * s.sp {
        y1
    } else {
        return false;
    };
    let near = |v: f32, m: f32| ((v - m * s.sp).max(0.0) as usize, (v + m * s.sp) as usize);
    // (en un libro viejo los dos puntos no van a plomo, y la barra puede ser fina)
    if s.worn && s.barlines.iter().any(|&b| b > d.x1 as f32 && b < d.x1 as f32 + 2.0 * s.sp) {
        let ((xa, xb), (ya, yb)) = (near(cx, 0.25), near(mate, 0.25));
        if find_dot(clean, w, h, xa, xb, ya, yb.min(h - 1), s.sp, &|o| ((o.x0 + o.x1) as f32 / 2.0 - cx).abs() > 0.3 * s.sp).is_some() {
            return true;
        }
    }
    let ((xa, xb), (ya, yb)) = (near(cx, 0.12), near(mate, 0.12));
    let twin = find_dot(clean, w, h, xa, xb, ya, yb.min(h - 1), s.sp, &|o| ((o.x0 + o.x1) as f32 / 2.0 - cx).abs() > 0.15 * s.sp || (o.y1 - o.y0).abs_diff(d.y1 - d.y0) > 2);
    if twin.is_none() {
        // el otro punto puede ir pegado al corchete de la última nota: basta con que su redondel esté lleno
        let closing = s.barlines.iter().any(|&b| b > d.x1 as f32 && b < d.x1 as f32 + 0.9 * s.sp);
        let dy = (mate - cy).signum() * s.sp;
        let slack = (0.15 * s.sp) as i32;
        let dot: Vec<(usize, usize)> = (d.y0..=d.y1).flat_map(|y| (d.x0..=d.x1).map(move |x| (x, y))).filter(|&(x, y)| clean[y * w + x] == 1).collect();
        let filled = |ox: i32, oy: i32| {
            let on = |&&(x, y): &&(usize, usize)| {
                let (tx, ty) = (x as i32 + ox, y as i32 + dy.round() as i32 + oy);
                tx >= 0 && ty >= 0 && (tx as usize) < w && (ty as usize) < h && clean[ty as usize * w + tx as usize] == 1
            };
            dot.iter().filter(on).count() * 10 >= dot.len() * 9
        };
        return closing && repeat_near(s, d.x1) && (-slack..=slack).any(|oy| (-1..=1).any(|ox| filled(ox, oy)));
    }
    // la barra gruesa que cierra la repetición, aunque no se haya reconocido como barra de compás
    let full = |x: usize| (s.top as usize..=s.bottom as usize).filter(|&y| bin[y * w + x] == 1).count() as f32 >= 0.97 * (s.bottom - s.top);
    let (xa, xb) = (d.x1 + 1, ((d.x1 as f32 + 2.4 * s.sp) as usize).min(w - 1));
    repeat_near(s, d.x1) || (xa..=xb).filter(|&x| full(x)).count() as f32 >= 0.4 * s.sp
}

/// Puntillo pegado a otro trazo fino (el arranque de una ligadura o la punta de un corchete): la única parte gruesa de la
/// mancha, redonda y en el centro de un espacio. `(flag, hollow, quarter)`: la nota lleva corchete, o es una blanca, o una negra. No lo son la cabeza de un adorno, una alteración ni la bola de un silencio.
#[allow(clippy::too_many_arguments)]
fn find_glued_dot(clean: &[u8], w: usize, h: usize, x1: usize, xb: usize, cy: f32, s: &Staff, (flag, hollow, quarter): (bool, bool, bool), bad: &dyn Fn(&Comp) -> bool) -> Option<Comp> {
    // (el de una negra se busca primero entero: si no, el arranque de la ligadura puede pasar por él)
    if quarter && !flag && !hollow {
        if let Some(d) = find_glued_dot(clean, w, h, x1, xb, cy, s, (flag, hollow, false), bad) {
            return Some(d);
        }
    }
    let sp = s.sp;
    // espacio de la nota o, si está en una línea, el de encima
    let k = ((cy - s.top) / (0.5 * sp)).round() as i32;
    let yc = (s.top + (if k.rem_euclid(2) == 1 { k } else { k - 1 }) as f32 * 0.5 * sp).round() as i32;
    let ink = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && clean[y as usize * w + x as usize] == 1;
    let r = 0.19 * sp;
    let ri = r.ceil() as i32;
    let disc: Vec<(i32, i32)> = (-ri..=ri).flat_map(|a| (-ri..=ri).map(move |b| (a, b))).filter(|&(a, b)| (a * a + b * b) as f32 <= r * r).collect();
    // (en el puntillo de 5 píxeles de una negra o de una nota con corchete puede faltar uno del borde; en el de una blanca, dos)
    let miss = if r >= 3.0 { 0 } else if hollow || quarter && r < 2.5 { 2 } else { (flag || quarter) as usize };
    let slack = (0.15 * sp).round() as i32;
    let start = (x1 as f32 + if hollow { 0.28 } else { 0.35 } * sp + r) as i32;
    // la parte gruesa: todos los centros donde cabe el disco, seguidos desde el primero
    let lim = (0.35 * sp) as i32;
    let core = |miss: usize| -> Option<Option<(i32, i32, [i32; 4])>> {
        let fits = |x: i32, y: i32| ink(x, y) && disc.iter().filter(|&&(a, b)| !ink(x + a, y + b)).count() <= miss;
        let (x, y) = (start..=xb as i32).flat_map(|x| (-slack..=slack).map(move |d| (x, yc + d))).find(|&(x, y)| fits(x, y))?;
        let mut seen = std::collections::HashSet::from([(x, y)]);
        let mut stack = vec![(x, y)];
        let (mut a0, mut a1, mut b0, mut b1) = (x, x, y, y);
        while let Some((px, py)) = stack.pop() {
            (a0, a1, b0, b1) = (a0.min(px), a1.max(px), b0.min(py), b1.max(py));
            if a1 - a0 > lim || b1 - b0 > lim {
                return Some(None);
            }
            for q in [(px - 1, py), (px + 1, py), (px, py - 1), (px, py + 1)] {
                if fits(q.0, q.1) && seen.insert(q) {
                    stack.push(q);
                }
            }
        }
        Some(Some((x, y, [a0, a1, b0, b1])))
    };
    // (el de una blanca, pegado a su ligadura: con menos holgura, el disco ya no cabe a lo largo de ella)
    let (x, y, [a0, a1, b0, b1]) = core(miss)?.or_else(|| if hollow && r < 3.0 { core(0).flatten() } else { None })?;
    let ri = r as i32;
    if (a1 - a0).max(b1 - b0) + 2 * ri + 1 > (0.62 * sp).round() as i32 {
        return None;
    }

    // (dos ligaduras de un acorde que nacen juntas también hacen un bulto: se abren enseguida, una encima de la otra)
    let forked = |k: f32| {
        let q = (a1 + ri) as f32 + k * sp;
        let runs = runs_in(clean, w, (q as usize).min(w - 1), (y as f32 - 0.8 * sp).max(0.0) as usize, ((y as f32 + 0.5 * sp) as usize).min(h - 1));
        runs.iter().filter(|r| (r.1 - r.0 + 1) as f32 <= 0.3 * sp).count() == 2 && runs.len() == 2
    };
    if (flag || quarter && !hollow) && [0.8, 0.95, 1.1].iter().all(|&k| forked(k)) {
        return None;
    }

    // (ni lo es el cruce del corchete con el arranque de la ligadura: salen de él cuatro trazos finos)
    let crossing = || {
        let (px, py) = ((a0 + a1) as f32 / 2.0, (b0 + b1) as f32 / 2.0);
        let thin = |k: f32| {
            let q = ((px + k * sp).max(0.0) as usize).min(w - 1);
            let runs = runs_in(clean, w, q, (py - 0.6 * sp).max(0.0) as usize, ((py + 0.6 * sp) as usize).min(h - 1));
            runs.iter().any(|r| (r.1 - r.0 + 1) as f32 <= 0.3 * sp && (r.0 as f32 - 0.4 * sp..=r.1 as f32 + 0.4 * sp).contains(&py))
        };
        let row = |k: f32| {
            let n = (-(0.35 * sp) as i32..=(0.35 * sp) as i32).filter(|&d| ink(px as i32 + d, (py + k * sp) as i32)).count() as f32;
            n >= 1.0 && n <= 0.45 * sp
        };
        [-0.5, -0.4, 0.45, 0.7, 0.95].iter().all(|&k| thin(k)) && [-0.6, -0.45, 0.45, 0.6].iter().all(|&k| row(k))
    };
    if flag && crossing() {
        return None;
    }

    // el trazo al que está pegado: el corchete (llega a la nota sin pasar a la derecha del puntillo) o una ligadura (ancha
    // y sin ningún trazo vertical junto al puntillo). Una alteración no cumple ninguna de las dos.
    let reach = |right: i32| {
        let mut seen = std::collections::HashSet::from([(x, y)]);
        let mut stack = vec![(x, y)];
        let (mut left, mut far, mut tip) = (x, x, y);
        let (mut top, mut foot) = (y, y);
        while let Some((px, py)) = stack.pop() {
            if px > far {
                tip = py;
            }
            (left, far) = (left.min(px), far.max(px));
            (top, foot) = (top.min(py), foot.max(py));
            if far - x > (1.7 * sp) as i32 {
                break;
            }
            for q in [(px - 1, py), (px + 1, py), (px, py - 1), (px, py + 1)] {
                if q.0 >= x1 as i32 && q.0 <= right && ink(q.0, q.1) && seen.insert(q) {
                    stack.push(q);
                }
            }
        }
        // (en una blanca, el puntillo con sólo el arranque de su ligadura, cortada en la línea del pentagrama que cruza)
        let line = ((tip as f32 - s.top) / sp).round() * sp + s.top;
        // (y sale por la derecha del puntillo: a la izquierda de la panza de un bemol está su palo)
        let cut = left >= a0 - ri - (0.5 * sp) as i32 && far - x > (0.5 * sp) as i32 && (tip as f32 - line).abs() <= 0.5 * s.line_px + 2.0;
        let stub = (hollow || cut) && left > x1 as i32 + 1;
        // (la ligadura corta que va de una negra a la siguiente, pegada a ella)
        let short = quarter && left > x1 as i32 + 1 && left < a0 - ri && far - x > (1.3 * sp) as i32 && ((foot - top) as f32) < 0.9 * sp;
        (left <= x1 as i32 + 1, far - x > (1.7 * sp) as i32 || stub || short)
    };
    let touches = reach(a1 + ri + 1).0;
    let upright = |from: i32| {
        (from..=a1 + ri + 2).any(|q| {
            // (con huecos: al borrar una línea del pentagrama se corta el trazo que la cruza)
            let m = (0.9 * sp) as i32;
            (-m..=m).filter(|&k| ink(q, y + k)).count() as f32 > 1.05 * sp
        })
    };
    if flag && touches {
        // el corchete baja por la izquierda; un trazo vertical a la derecha es la plica de un adorno o el palo de un becuadro
        // y un trazo que sigue a la derecha de la parte gruesa, la bola de un silencio
        // (y baja a su derecha; la ligadura que arranca en un puntillo, no)
        let (right, foot) = (a1 + ri, y + (0.95 * sp) as i32);
        let tail = (b0 - ri..=b1 + ri).any(|v| (1..=(0.35 * sp).ceil() as i32).all(|k| ink(right + k, v)))
            && (right..=right + (0.9 * sp) as i32).any(|q| ink(q, foot));
        // (el palo de un bemol, en el otro lado, es recto; el corchete se curva)
        let straight = (x1 as i32 + 3..a0).any(|q| (0..(1.4 * sp) as i32).all(|k| ink(q, y - k)));
        if tail || straight || upright(a1 + ri) {
            return None;
        }
    } else {
        // (una ligadura cortada al borrar la línea que cruza ya no es ancha, pero llega hasta la nota)
        if upright(a0 - ri - 2) || !touches && !reach(w as i32).1 {
            return None;
        }
        // en medio de una ligadura gruesa el disco cabe casi igual un poco antes y un poco después; un puntillo sobresale de ella
        let (cx, cy) = ((a0 + a1) / 2, (b0 + b1) / 2);
        let far = (0.6 * sp).round() as i32;
        let nearly = |q: (i32, i32)| disc.iter().filter(|&&(a, b)| ink(q.0 + a, q.1 + b)).count() * 10 >= disc.len() * 8;
        let along: Vec<(i32, i32)> = (-far..=far).flat_map(|d| [(d, -far), (d, far), (-far, d), (far, d)]).filter(|&(a, b)| nearly((cx + a, cy + b))).collect();
        if along.iter().any(|p| along.iter().any(|q| p.0 * q.0 + p.1 * q.1 < -far * far)) {
            return None;
        }
    }
    let d = Comp { x0: (a0 - ri) as usize, y0: (b0 - ri) as usize, x1: (a1 + ri) as usize, y1: (b1 + ri) as usize, area: 0, sx: 0.0, sy: 0.0, wide_scan: false };
    if bad(&d) { None } else { Some(d) }
}

/// Busca un punto (mancha redonda y pequeña) en la ventana, saltándose los que descarta `bad`; devuelve su caja.
#[allow(clippy::too_many_arguments)]
fn find_dot(clean: &[u8], w: usize, h: usize, xa: usize, xb: usize, ya: usize, yb: usize, sp: f32, bad: &dyn Fn(&Comp) -> bool) -> Option<Comp> {
    for y in ya..=yb {
        for x in xa..=xb.min(w - 1) {
            if clean[y * w + x] != 1 {
                continue;
            }
            // componente conexa limitada alrededor del píxel
            let lim = (1.6 * sp) as isize;
            let (mut minx, mut maxx, mut miny, mut maxy) = (x, x, y, y);
            let mut stack = vec![(x, y)];
            let mut seen = std::collections::HashSet::new();
            seen.insert((x, y));
            let mut count = 0usize;
            let mut spill = false;
            while let Some((px, py)) = stack.pop() {
                count += 1;
                minx = minx.min(px);
                maxx = maxx.max(px);
                miny = miny.min(py);
                maxy = maxy.max(py);
                if (maxx - minx) as isize > lim || (maxy - miny) as isize > lim {
                    spill = true;
                    break;
                }
                for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                    let nx = px as isize + dx;
                    let ny = py as isize + dy;
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h {
                        continue;
                    }
                    let k = (nx as usize, ny as usize);
                    if clean[k.1 * w + k.0] == 1 && seen.insert(k) {
                        stack.push(k);
                    }
                }
            }
            if spill {
                continue;
            }
            // (al ruido de una foto le cuelgan hilos de uno o dos píxeles, restos de la línea de al lado: si no vale como está, sin ellos)
            // (y a la tercera, sin hilos algo más gruesos, si lo que queda es el trazo inclinado de la letra manuscrita)
            let first = (minx, maxx, miny, maxy, seen.clone());
            for pass in 0..3 {
                let (bare, thick) = (pass > 0, pass == 2);
                if thick {
                    (minx, maxx, miny, maxy, seen) = first.clone();
                }
                if bare {
                    let wide_row = |y: usize| {
                        if !thick {
                            return (minx..=maxx).filter(|&x| seen.contains(&(x, y))).count() > 2;
                        }
                        let (mut run, mut most) = (0, 0);
                        for x in minx..=maxx {
                            run = if seen.contains(&(x, y)) { run + 1 } else { 0 };
                            most = most.max(run);
                        }
                        most as f32 > 0.3 * sp
                    };
                    let ends = (miny..=maxy).find(|&y| wide_row(y)).zip((miny..=maxy).rev().find(|&y| wide_row(y)));
                    let Some((a, b)) = ends.filter(|&(a, b)| maxx - minx >= 6 && (a > miny || b < maxy) && b >= a + 4 && (a - miny + maxy - b) as f32 <= if thick { 0.75 } else { 0.4 } * sp && (a..=b).all(wide_row)) else { continue };
                    seen.retain(|q| q.1 >= a && q.1 <= b);
                    (miny, maxy, count) = (a, b, seen.len());
                    minx = seen.iter().map(|q| q.0).min().unwrap_or(minx);
                    maxx = seen.iter().map(|q| q.0).max().unwrap_or(maxx);
                }
                let bw = (maxx - minx + 1) as f32;
                let bh = (maxy - miny + 1) as f32;
                let fill = count as f32 / (bw * bh);
                // (un puntillo de 5 píxeles es un rombo: llena la mitad de su caja y deja vacías las cuatro esquinas)
                let rhomb = bw <= 5.0 && bw == bh && [(minx, miny), (maxx, miny), (minx, maxy), (maxx, maxy)].iter().all(|q| !seen.contains(q));
                // (sin los hilos, la punta de una ligadura llena poco su caja)
                let least = if rhomb { 0.5 } else if bare { 0.66 } else { 0.55 };
                // (el puntillo de una letra manuscrita es un trazo inclinado: su caja es más ancha que él)
                // (en una foto engorda por los cuatro lados, pero sus bordes siguen inclinados)
                let edge = |y: usize| {
                    let xs = (minx..=maxx).filter(|&x| seen.contains(&(x, y)));
                    (xs.clone().min().unwrap_or(minx) as f32, xs.max().unwrap_or(maxx) as f32)
                };
                let slanted = || {
                    let (up, low, ends) = (edge(miny + 1), edge(maxy - 1), (edge(miny), edge(maxy)));
                    let falls = |a: (f32, f32), b: (f32, f32)| a.0 >= b.0 + 1.0 && a.1 >= b.1 + 1.0 && a.0 + a.1 >= b.0 + b.1 + 3.0;
                    fill <= 0.88 && bh >= 5.0 && bw >= bh - 1.0 && count as f32 / bh <= 0.62 * sp && (falls(up, low) || falls(ends.0, ends.1))
                };
                let slanted = slanted();
                let wide = if slanted { if bh >= 0.5 * sp { 0.81 } else { 0.75 } } else if fill <= 0.85 && count as f32 / bh <= 0.55 * sp { 0.75 } else { 0.6 };
                let high = if slanted { 0.71 } else { 0.6 };
                // (una ligadura muy corta es más ancha que alta, y tiene el borde de dentro hundido por el medio)
                let arc = bw >= 1.7 * bh && [miny, maxy].iter().any(|&y| {
                    let third = (maxx - minx) / 3;
                    let on = |a: usize, b: usize| (a..=b).any(|x| clean[y * w + x] == 1);
                    on(minx, minx + third) && on(maxx - third, maxx) && !on((minx + maxx) / 2, (minx + maxx).div_ceil(2))
                });
                // (la punta de una ligadura que asoma entre dos cabezas es más alta que ancha)
                let tip = bh >= 6.0 && bw <= 0.55 * bh;
                if !arc && !tip && bw >= 0.18 * sp && bw <= wide * sp && bh >= 0.18 * sp && bh <= high * sp && (fill >= least || bare && slanted && fill >= 0.55) && (!thick || slanted && fill >= 0.7 && bh >= 0.45 * sp) {
                    let d = Comp { x0: minx, y0: miny, x1: maxx, y1: maxy, area: count, sx: 0.0, sy: 0.0, wide_scan: false };
                    if !bad(&d) {
                        return Some(d);
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- silencios

/// Rasgos de la silueta que distinguen un silencio de una alteración o de una cifra.
struct RestShape {
    /// Zigzag del silencio de negra: el borde izquierdo va a la derecha, vuelve, va otra vez y vuelve.
    zigzag: bool,
    /// Trazo vertical largo en el borde izquierdo: el de un ♮ o un ♭.
    side_stroke: bool,
    /// Silencio de corchea o semicorchea: bola a la izquierda separada del trazo, que baja fino e inclinado.
    hook: bool,
    /// El pie es ancho o tiene dos trazos, como el de un 2, un 3, un 6, un 8 o una clave de fa.
    wide_foot: bool,
    /// de la mitad para abajo sólo hay un trazo fino
    tail: bool,
    /// en zigzag, aunque alguna esquina esté redondeada
    bends: bool,
    /// bolas a la izquierda del trazo, una debajo de otra: 1 en el de corchea, 2 en el de semicorchea y 3 en el de fusa
    balls: usize,
    /// lo que se mete el borde derecho hacia la izquierda de arriba abajo, en espacios
    lean: f32,
}

impl RestShape {
    /// `rows` son las filas del componente sin los trocitos de línea del pentagrama de arriba y de abajo.
    fn of(clean: &[u8], w: usize, c: &Comp, rows: (usize, usize), sp: f32) -> RestShape {
        // dentro de su caja puede asomar tinta ajena (el corchete de la nota de antes): sólo cuenta la del componente
        let (bw, bh) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
        let mut own: Vec<bool> = (0..bw * bh).map(|k| clean[(c.y0 + k / bw) * w + c.x0 + k % bw] == 1).collect();
        if own.iter().filter(|&&o| o).count() > c.area {
            let mut left = own.clone();
            let mut best: Vec<usize> = Vec::new();
            for k in 0..bw * bh {
                let (mut piece, mut next) = (Vec::new(), vec![k]);
                while let Some(q) = next.pop() {
                    if !std::mem::replace(&mut left[q], false) {
                        continue;
                    }
                    piece.push(q);
                    let (x, y) = (q % bw, q / bw);
                    for b in y.saturating_sub(1)..=(y + 1).min(bh - 1) {
                        next.extend((x.saturating_sub(1)..=(x + 1).min(bw - 1)).map(|a| b * bw + a).filter(|&r| left[r]));
                    }
                }
                if piece.len() > best.len() {
                    best = piece;
                }
            }
            // (en un escaneo el propio silencio puede ir partido en trozos: entonces se deja todo)
            if best.len() * 10 >= c.area * 9 {
                own.fill(false);
                best.iter().for_each(|&q| own[q] = true);
            }
        }
        let ink = |x: usize, y: usize| own[(y - c.y0) * bw + x - c.x0];
        // tramos de tinta (desde, hasta) de cada fila
        let runs: Vec<Vec<(usize, usize)>> = (rows.0..=rows.1)
            .map(|y| {
                let mut v: Vec<(usize, usize)> = Vec::new();
                for x in (c.x0..=c.x1).filter(|&x| ink(x, y)) {
                    match v.last_mut() {
                        Some(r) if r.1 + 1 == x => r.1 = x,
                        _ => v.push((x, x)),
                    }
                }
                v
            })
            .collect();
        let n = runs.len();
        let split = runs.iter().filter(|r| r.len() > 1).count();
        // cambios de sentido del borde izquierdo, sin contar los de menos de 0,15 espacios
        let step = (0.15 * sp).max(2.0) as i32;
        let (mut turns, mut dir, mut far) = (0, 0i32, c.x0 as i32);
        for (k, r) in runs.iter().filter(|r| !r.is_empty()).enumerate() {
            let x = r[0].0 as i32;
            if k == 0 || (x - far) * dir > 0 {
                far = x;
            } else if (x - far).abs() >= step {
                dir = (x - far).signum();
                far = x;
                turns += 1;
            }
        }
        let (mut side, mut run) = (0usize, 0usize);
        for y in c.y0..=c.y1 {
            run = if ink(c.x0, y) || ink(c.x0 + 1, y) { run + 1 } else { 0 };
            side = side.max(run);
        }
        let foot = &runs[n - (n * 3 / 10).max(1)..];
        let wide = foot.iter().filter(|r| r.len() > 1 || r.iter().any(|q| (q.1 - q.0 + 1) as f32 > 0.42 * sp)).count();
        let ball = runs[..n / 2].iter().filter(|r| r.len() > 1 && (r[0].1 - r[0].0 + 1) as f32 >= 0.3 * sp).count();
        let balled: Vec<bool> = runs.iter().map(|r| r.len() > 1 && (r[0].1 - r[0].0 + 1) as f32 >= 0.3 * sp).collect();
        let balls = balled.chunk_by(|a, b| a == b).filter(|q| q[0] && q.len() >= 2).count();
        let right = |k: usize| runs[k].last().map_or(0.0, |r| r.1 as f32);
        RestShape {
            zigzag: turns >= 4 && split * 10 <= n,
            side_stroke: side as f32 >= 1.3 * sp,
            hook: ball >= 2 && wide == 0 && right(n / 2) - right(n - 1) >= 0.2 * sp,
            wide_foot: wide >= 2,
            tail: runs[n / 2..].iter().all(|r| r.len() <= 1 && r.iter().all(|q| (q.1 - q.0 + 1) as f32 <= 0.42 * sp)),
            bends: turns >= 3 && split * 10 <= 3 * n,
            balls,
            lean: (right(n / 6) - right(n * 5 / 6)) / sp,
        }
    }
}

/// Silencio de negra pegado al corchete de la nota de antes: van en un solo componente. Se corta por la derecha del corchete y
/// se queda el trozo si tiene la forma de zigzag (el corte puede llevarse un poco de la punta de abajo).
fn rests_on_flags(comps: &[Comp], clean: &[u8], w: usize, staves: &[Staff], notes: &[Note]) -> Vec<Comp> {
    let mut out = Vec::new();
    for n in notes.iter().filter(|n| n.dir == 1 && n.beams >= 1) {
        let s = &staves[n.staff];
        let sp = s.sp;
        let inside = |c: &&Comp| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
            (1.6 * sp..=4.2 * sp).contains(&cw) && (2.6 * sp..=6.0 * sp).contains(&ch) && (n.x + 0.6 * sp - c.x0 as f32).abs() < 1.5 * sp && c.x1 as f32 >= n.x + 2.1 * sp && c.y0 as f32 <= n.y && c.y1 as f32 >= n.y - 2.5 * sp
        };
        // (si llega hasta la nota siguiente, lo que toca el corchete es su plica)
        let reaches = |c: &Comp| notes.iter().any(|m| m.staff == n.staff && m.x > n.x + 0.8 * sp && m.x <= c.x1 as f32 + 0.5 * sp);
        for c in comps.iter().filter(inside).filter(|c| !reaches(c)) {
            let from = (n.x + 1.0 * sp).max(c.x0 as f32) as usize;
            let cut = (from..c.x1.saturating_sub((0.6 * sp) as usize)).find_map(|x0| {
                let ink: Vec<usize> = (c.y0..=c.y1).filter(|&y| (x0..=c.x1).any(|x| clean[y * w + x] == 1)).collect();
                let (y0, y1) = (*ink.first()?, *ink.last()?);
                let area = (y0..=y1).map(|y| (x0..=c.x1).filter(|&x| clean[y * w + x] == 1).count()).sum();
                let d = Comp { x0, y0, x1: c.x1, y1, area, sx: 0.0, sy: 0.0, wide_scan: false };
                let hsp = (y1 - y0 + 1) as f32 / sp;
                let middle = ((y0 + y1) as f32 / 2.0 - (s.top + s.bottom) / 2.0).abs() < 0.8 * sp && (x0 + c.x1) as f32 / 2.0 >= n.x + 1.6 * sp;
                ((2.4..=3.3).contains(&hsp) && middle && RestShape::of(clean, w, &d, (y0, y1), sp).zigzag).then_some(d)
            });
            out.extend(cut);
        }
    }
    out
}

fn detect_rests(
    comps: &[Comp],
    clean: &[u8],
    bin: &[u8],
    w: usize,
    h: usize,
    staves: &[Staff],
    head_boxes: &[(usize, usize, usize, usize)],
    header_ends: &[Option<usize>],
    notes: &[Note],
) -> Vec<Rest> {
    let mut out = Vec::new();
    let glued = rests_on_flags(comps, clean, w, staves, notes);
    for c in comps.iter().chain(&glued) {
        let cw = (c.x1 - c.x0 + 1) as f32;
        let ch = (c.y1 - c.y0 + 1) as f32;
        let cx = (c.x0 + c.x1) as f32 / 2.0;
        let cy = (c.y0 + c.y1) as f32 / 2.0;
        // pentagrama que lo contiene, o el más cercano: a dos voces, los silencios de una pueden ir fuera de las líneas
        let away = |s: &Staff| (s.top - cy).max(cy - s.bottom) / s.sp;
        let Some(si) = (0..staves.len())
            .filter(|&i| c.x0 as f32 >= staves[i].x0 && c.x1 as f32 <= staves[i].x1 && away(&staves[i]) <= 4.0)
            .min_by(|&a, &b| away(&staves[a]).total_cmp(&away(&staves[b])))
        else {
            continue;
        };
        let outside = away(&staves[si]) > 0.3;
        let s = &staves[si];
        let sp = s.sp;
        let in_header = (c.x0 as f32) <= header_ends[si].map_or(s.x0 + 4.0 * sp, |hx| hx as f32 + 0.3 * sp);
        if in_header && (c.x0 as f32) < s.x0 + 2.8 * sp {
            continue;
        }
        let (wsp, hsp) = (cw / sp, ch / sp);
        let fill = c.area as f32 / (cw * ch);
        // alto sin los trocitos de línea del pentagrama que se quedan pegados arriba y abajo al borrar las líneas
        let on_line = |y: usize| (0..5).any(|k| ((y as f32) - (s.top + k as f32 * sp)).abs() <= 0.5 * s.line_px + 1.0);
        let (mut ty0, mut ty1) = (c.y0, c.y1);
        while ty0 < ty1 && on_line(ty0) {
            ty0 += 1;
        }
        while ty1 > ty0 && on_line(ty1) {
            ty1 -= 1;
        }
        let hsp_t = (ty1 - ty0 + 1) as f32 / sp;
        let mut plain = false;
        let kind = if (0.8..=1.8).contains(&wsp) && (0.25..=0.8).contains(&hsp) && fill >= 0.7 {
            // redonda: cuelga de la 2.ª línea; blanca: se apoya en la 3.ª
            let rel = (cy - s.top) / sp;
            if (0.9..=1.55).contains(&rel) {
                "whole"
            } else if (1.55..=2.15).contains(&rel) {
                "half"
            } else {
                // a dos voces va en otra línea: la redonda cuelga de ella y la blanca se apoya
                let off = |y: f32| ((y - s.top) / sp - ((y - s.top) / sp).round()) * sp;
                let edge = 0.5 * s.line_px + 0.12 * sp;
                let (up, down) = (off(c.y0 as f32), off(c.y1 as f32));
                let hangs = up.abs() <= edge + 1.0 && down.abs() > edge + 1.0;
                let sits = down.abs() <= edge + 1.0 && up.abs() > edge + 1.0;
                if !(-3.0..=7.0).contains(&rel) || !(0.35..=0.75).contains(&hsp) || fill < 0.8 || !(1.0..=1.9).contains(&wsp) || hangs == sits {
                    continue;
                }
                plain = true;
                if hangs { "whole" } else { "half" }
            }
        } else if (0.6..=1.9).contains(&wsp) && (2.2..=3.6).contains(&hsp) && fill < 0.6 {
            if wsp >= 1.25 {
                "sixteenth"
            } else if hsp_t < 1.9 {
                // corchea de abcm2ps: sólo pasa de 2,2 espacios por los trocitos de línea pegados arriba y abajo
                "eighth"
            } else {
                "quarter"
            }
        } else if (0.9..=2.2).contains(&wsp) && (3.0..=4.6).contains(&hsp) && fill < 0.6 {
            "thirtysecond"
        } else if (0.6..=1.5).contains(&wsp) && (1.3..2.2).contains(&hsp) && fill < 0.65 {
            "eighth"
        } else {
            continue;
        };
        // la panza de una ligadura que toca una línea también parece un ladrillo, pero apenas asoma de ella
        if matches!(kind, "whole" | "half") {
            let line = s.top + ((cy - s.top) / sp).round() * sp;
            let shows = (c.y1 as f32 - line).max(line - c.y0 as f32) - 0.5 * s.line_px;
            if shows < 0.2 * sp {
                continue;
            }
        }
        let shape = RestShape::of(clean, w, c, (ty0, ty1), sp);
        // el de semicorchea de LilyPond es tan estrecho como uno de negra, pero lleva dos bolas y el pie es un trazo fino
        let kind = if kind == "quarter" && shape.hook && !shape.zigzag { "sixteenth" } else { kind };
        // (el de fusa mide como muchas otras cosas: tiene que verse el trazo con sus tres bolas)
        if kind == "thirtysecond" && !(shape.balls == 3 && !shape.wide_foot && shape.lean >= 0.3) {
            continue;
        }
        // un ♮ o un ♭ (los de un cambio de armadura no tienen nota al lado) o una cifra (la de un compás o un tresillo)
        if match kind {
            "quarter" => shape.side_stroke,
            "eighth" => shape.wide_foot,
            _ => false,
        } {
            continue;
        }
        // Un adorno con la plica tachada (Sibelius) mide como un silencio de semicorchea y el corchete parece su bola, pero abajo
        // tiene la cabeza; el pie de un silencio es sólo el trazo.
        if matches!(kind, "eighth" | "sixteenth" | "thirtysecond") {
            // (el trozo de una línea del pentagrama pegado al pie también es ancho, pero sólo ocupa una o dos filas)
            let wide = |y: &usize| {
                let longest = (c.x0..=c.x1).fold((0usize, 0usize), |(run, best), x| if clean[*y * w + x] == 1 { (run + 1, best.max(run + 1)) } else { (0, best) }).1;
                longest as f32 > 0.5 * sp
            };
            if (ty1 - (3 * (ty1 - ty0)) / 10..=ty1).filter(wide).count() as f32 >= 0.3 * sp {
                continue;
            }
        }
        // con la forma inconfundible de un silencio da igual lo que tenga cerca: la cabeza siguiente o el corchete de la anterior
        let sure = match kind {
            "quarter" => shape.zigzag,
            "eighth" | "sixteenth" => shape.hook,
            "thirtysecond" => true,
            _ => false,
        };
        // fuera de las líneas o pegado a la clave o al compás sólo vale lo que no puede ser otra cosa
        if outside || in_header {
            let gap = (0.4 * sp) as usize;
            let ink = |xa: usize, xb: usize| (xa..=xb.min(w - 1)).any(|x| (c.y0..=c.y1).any(|y| clean[y * w + x] == 1));
            let alone = c.x0 > gap && !ink(c.x0 - gap, c.x0 - 1) && !ink(c.x1 + 1, c.x1 + gap);
            let clear = match kind {
                "quarter" => sure || shape.bends && alone,
                "eighth" => sure && shape.tail && alone,
                _ => sure || plain && alone && !in_header,
            };
            if !clear {
                continue;
            }
        }
        // una clave de fa a mitad de línea se parece a un silencio de semicorchea o de negra, pero lleva dos puntos a la derecha
        let clef_dots = comps.iter().filter(|d| {
            let (dw, dh) = ((d.x1 - d.x0 + 1) as f32 / sp, (d.y1 - d.y0 + 1) as f32 / sp);
            (0.15..=0.6).contains(&dw) && (0.15..=0.6).contains(&dh) && d.x0 > c.x1 && ((d.x0 - c.x1) as f32) < 0.7 * sp && d.y0 >= c.y0 && d.y1 < c.y1
        });
        if matches!(kind, "quarter" | "sixteenth") && clef_dots.count() >= 2 {
            continue;
        }
        // se descartan las cabezas, plicas, barras y alteraciones pegadas a una cabeza
        let near_head = head_boxes.iter().any(|&(x0, y0, x1, y1)| {
            (c.x1 + (0.6 * sp) as usize) >= x0 && c.x0 <= x1 + (0.3 * sp) as usize && c.y1 + (0.5 * sp) as usize >= y0 && c.y0 <= y1 + (0.5 * sp) as usize
        });
        if near_head && !sure {
            continue;
        }
        // las letras de un texto tienen otras letras pegadas; un silencio está aislado
        // (un bloque macizo de blanca o de redonda no es una letra: puede tener muy cerca la barra de compás)
        let block = matches!(kind, "whole" | "half") && fill >= 0.9 && (1.2..=1.7).contains(&wsp);
        let gap = (if block { 0.15 } else { 0.4 } * sp) as usize;
        let (ya, yb) = if block { (ty0, ty1) } else { (c.y0, c.y1) };
        let ink_in = |xa: usize, xb: usize| (xa..=xb.min(w - 1)).any(|x| (ya..=yb).any(|y| clean[y * w + x] == 1));
        if !sure && ((c.x0 > gap && ink_in(c.x0 - gap, c.x0 - 1)) || ink_in(c.x1 + 1, c.x1 + gap)) {
            continue;
        }
        // las alteraciones (♭ ♯ ♮) tienen un trazo vertical largo; el zigzag de un silencio no
        let longest_in = |xa: usize, xb: usize| {
            let run = |x: usize| (c.y0..=c.y1).fold((0usize, 0usize), |(run, best), y| if clean[y * w + x] == 1 { (run + 1, best.max(run + 1)) } else { (0, best) }).1;
            (xa..=xb).map(run).max().unwrap_or(0)
        };
        let longest = longest_in(c.x0, c.x1);
        // (dos notas de adorno unidas por sus barras también hacen zigzag, pero acaban a la derecha en una plica recta)
        if kind == "quarter" && longest_in(c.x1.saturating_sub((0.2 * sp) as usize), c.x1) as f32 >= 2.0 * sp {
            continue;
        }
        if !sure && matches!(kind, "quarter" | "sixteenth" | "eighth") {
            // ...pero sólo es alteración si tiene una nota justo a la derecha (algunos silencios de negra tienen un trazo casi vertical)
            let acc_like = notes.iter().any(|n| n.staff == si && n.x > c.x1 as f32 && n.x - (c.x1 as f32) < 2.0 * sp && (n.y - cy).abs() < 2.0 * sp);
            if longest as f32 >= 2.25 * sp || (longest as f32 >= 1.7 * sp && acc_like) {
                continue;
            }
            // una alteración pequeña (la de una nota de adorno de gaita) mide como un silencio de corchea, pero su trazo
            // vertical recorre casi toda la altura; el del silencio de corchea va inclinado
            if kind == "eighth" && longest as f32 >= 0.7 * ch {
                continue;
            }
        }
        // no es un silencio si hay una nota con la cabeza dentro de su caja
        if notes.iter().any(|n| n.staff == si && n.x >= c.x0 as f32 - 0.3 * sp && n.x <= c.x1 as f32 + 0.3 * sp && n.y >= c.y0 as f32 - 0.3 * sp && n.y <= c.y1 as f32 + 0.3 * sp) {
            continue;
        }
        // (el picado de la nota que sigue no es un puntillo del silencio)
        let staccato = |d: &Comp| {
            let (dx, dy) = ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0);
            notes.iter().any(|n| (n.x - dx).abs() < 0.25 * sp && (0.7..1.8).contains(&((n.y - dy).abs() / sp)))
        };
        let (dots, _) = count_dots(clean, bin, w, h, c.x1, cy - 0.2 * sp, &staves[si], None, &staccato);
        out.push(Rest { staff: si, x: cx, y: cy, kind: kind.to_string(), dots, tuplet: 0, lane: 0 });
    }
    out.sort_by(|a, b| a.staff.cmp(&b.staff).then(a.x.partial_cmp(&b.x).unwrap()));
    out
}


// ---------------------------------------------------------------- ligaduras

/// Ligaduras de unión: un arco entre dos notas de la misma altura. Marca la primera como `tied`.
fn detect_ties(comps: &[Comp], clean: &[u8], w: usize, staves: &[Staff], notes: &mut [Note]) {
    for c in comps {
        let cw = (c.x1 - c.x0 + 1) as f32;
        let ch = (c.y1 - c.y0 + 1) as f32;
        let cy = (c.y0 + c.y1) as f32 / 2.0;
        let Some(si) = staves.iter().position(|s| (c.x0 as f32) >= s.x0 - 1.0 && (c.x1 as f32) <= s.x1 + 1.0 && cy >= s.top - 3.0 * s.sp && cy <= s.bottom + 3.0 * s.sp) else {
            continue;
        };
        let sp = staves[si].sp;
        if cw < 1.5 * sp || cw > 14.0 * sp || ch < 0.2 * sp || ch > 1.5 * sp {
            continue;
        }
        if (c.area as f32) / (cw * ch) > 0.6 {
            continue;
        }
        // curvatura: altura media de la tinta en los extremos frente a la del centro
        let col_y = |x0: usize, x1: usize| -> Option<f32> {
            let (mut sum, mut n) = (0.0f32, 0u32);
            for x in x0..=x1.min(w - 1) {
                for y in c.y0..=c.y1 {
                    if clean[y * w + x] == 1 {
                        sum += y as f32;
                        n += 1;
                    }
                }
            }
            if n == 0 { None } else { Some(sum / n as f32) }
        };
        let k = ((0.12 * cw) as usize).max(2);
        let (Some(l), Some(r), Some(m)) = (col_y(c.x0, c.x0 + k), col_y(c.x1.saturating_sub(k), c.x1), col_y((c.x0 + c.x1) / 2 - k / 2, (c.x0 + c.x1) / 2 + k / 2)) else {
            continue;
        };
        if (m - (l + r) / 2.0).abs() < 0.15 * sp {
            continue; // recto: una barra, no una ligadura
        }
        // notas de los extremos
        let a = notes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.staff == si && (n.x - c.x0 as f32).abs() < 2.2 * sp && n.x < c.x0 as f32 + 0.6 * sp && (n.y - cy).abs() < 2.2 * sp)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let b = notes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.staff == si && (n.x - c.x1 as f32).abs() < 1.6 * sp && n.x > c.x1 as f32 - 0.6 * sp && (n.y - cy).abs() < 2.2 * sp)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for &i in &a {
            if b.iter().any(|&j| notes[j].step == notes[i].step && notes[j].x > notes[i].x + sp) {
                notes[i].tied = true;
            }
        }
    }
}

// ---------------------------------------------------------------- tresillos

/// ¿Parece un «3»? Se compara una rejilla de 7×5 celdas con el patrón de esa cifra.
fn digit_grid(clean: &[u8], w: usize, c: &Comp) -> [[bool; 5]; 7] {
    let cw = c.x1 - c.x0 + 1;
    let ch = c.y1 - c.y0 + 1;
    let mut g = [[false; 5]; 7];
    for r in 0..7 {
        for q in 0..5 {
            let (ya, yb) = (c.y0 + r * ch / 7, c.y0 + ((r + 1) * ch / 7).max(r * ch / 7 + 1) - 1);
            let (xa, xb) = (c.x0 + q * cw / 5, c.x0 + ((q + 1) * cw / 5).max(q * cw / 5 + 1) - 1);
            let mut ink = 0;
            let mut tot = 0;
            for y in ya..=yb.min(c.y1) {
                for x in xa..=xb.min(c.x1) {
                    tot += 1;
                    if clean[y * w + x] == 1 {
                        ink += 1;
                    }
                }
            }
            g[r][q] = tot > 0 && ink * 4 >= tot; // al menos un 25 % de tinta
        }
    }
    g
}

/// ¿Hay blanco encerrado (el ojo de un 6) en la mitad de abajo de la caja? Un punto con un trazo al lado no lo tiene.
fn has_hole(img: &[u8], w: usize, c: &Comp) -> bool {
    let (x0, x1, y1) = (c.x0, c.x1, c.y1);
    let y0 = c.y0 + (c.y1 - c.y0) * 2 / 5;
    let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut out = vec![false; bw * bh]; // blanco que llega al borde
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for y in 0..bh {
        for x in 0..bw {
            if (x == 0 || y == 0 || x == bw - 1 || y == bh - 1) && img[(y0 + y) * w + x0 + x] == 0 {
                out[y * bw + x] = true;
                stack.push((x, y));
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if !out[ny * bw + nx] && img[(y0 + ny) * w + x0 + nx] == 0 {
                out[ny * bw + nx] = true;
                stack.push((nx, ny));
            }
        }
    }
    (0..bh).any(|y| (0..bw).any(|x| !out[y * bw + x] && img[(y0 + y) * w + x0 + x] == 0))
}

/// ¿Tiene la mancha el perfil izquierdo de un «3»? Visto desde la izquierda, un «3» tiene dos entrantes, uno arriba y otro
/// abajo, separados por el brazo del centro y cerrados por sus dos ganchos. No los tienen un «4» o un «2» (digitaciones,
/// casillas), un «1», un puntillo con un resto de línea, el extremo de una ligadura ni las letras de un matiz («sf», «fz»).
/// Se mira en `bin`, la imagen sin borrar líneas, saltándose las filas donde una línea del pentagrama atraviesa la cifra
/// (al borrarla se va también el brazo del centro, que suele quedar pegado a ella).
fn three_like(bin: &[u8], w: usize, c: &Comp) -> bool {
    let (la, lb) = (c.x0.saturating_sub(3), (c.x1 + 3).min(w - 1));
    let cw = (c.x1 - c.x0 + 1) as f32;
    // blanco a la izquierda de la cifra en cada fila, y si justo encima de la fila había una línea
    let (mut left, mut under_line) = (Vec::<f32>::new(), Vec::<bool>::new());
    let mut line = false;
    for y in c.y0..=c.y1 {
        if (la..=lb).all(|x| bin[y * w + x] == 1) {
            line = true;
            continue;
        }
        left.push((c.x0..=c.x1).position(|x| bin[y * w + x] == 1).map_or(cw, |k| k as f32));
        under_line.push(line);
        line = false;
    }
    let n = left.len();
    if n < 8 {
        return false;
    }
    let at = |f: f32| ((f * n as f32) as usize).min(n - 1);
    // fila más metida de un entrante (la primera) y gancho que lo cierra por fuera
    let deepest = |a: usize, b: usize| (a..b).fold(a, |m, y| if left[y] > left[m] { y } else { m });
    let nearest = |a: usize, b: usize| (a..b).map(|y| left[y]).fold(cw, f32::min);
    let need = (0.06 * cw).max(1.0);
    (at(0.32)..=at(0.62)).any(|arm| {
        let (up, down) = (deepest(at(0.12), arm), deepest(arm + 1, at(0.88) + 1));
        // con la línea justo encima del brazo no se ve el entrante de arriba: basta con el de abajo
        (under_line[arm] || left[up] - left[arm] >= need && left[up] - nearest(0, up) >= need)
            && left[down] - left[arm] >= need
            && left[down] - nearest(down + 1, n) >= 0.25 * cw
    })
}

/// Reconoce la cifra de un grupo especial: 3, 5 o 6 (None si no lo parece).
fn tuplet_digit(clean: &[u8], bin: &[u8], w: usize, c: &Comp) -> Option<u8> {
    let g = digit_grid(clean, w, c);
    let row_any = |r: usize, a: usize, b: usize| (a..=b).any(|q| g[r][q]);
    let top = row_any(0, 0, 4);
    let bottom = row_any(6, 0, 4);
    let mid = row_any(3, 1, 3);
    let right_up = row_any(1, 3, 4) || row_any(2, 3, 4);
    let right_down = row_any(4, 3, 4) || row_any(5, 3, 4);
    let left_up = row_any(1, 0, 1) || row_any(2, 0, 1);
    let left_down = row_any(4, 0, 1) || row_any(5, 0, 1);
    let left_mid_empty = !g[3][0] && !g[2][0];
    // la curva de abajo del 3 llega a la mitad izquierda; un 4 (digitación) sólo tiene ahí su palo derecho
    let bottom_left = row_any(6, 0, 2) || row_any(5, 0, 1);
    if top && bottom && mid && right_up && right_down && left_mid_empty && bottom_left && three_like(bin, w, c) {
        return Some(3);
    }
    // 5: barra arriba, trazo a la izquierda arriba, nada arriba a la derecha salvo la barra, panza abajo
    let top_bar = (0..5).filter(|&q| g[0][q]).count() >= 3;
    // (abajo, la panza vuelve hacia la izquierda; el extremo de una ligadura pegado a una línea acaba a la derecha)
    if top_bar && row_any(6, 0, 2) && mid && left_up && right_down && !right_up && !left_down {
        return Some(5);
    }
    // 6: curva arriba, trazo izquierdo continuo, panza abajo cerrada
    let left_full = left_up && left_down && (g[3][0] || g[3][1]);
    if top && bottom && mid && left_full && right_down && !(g[1][4] && g[2][4]) && has_hole(clean, w, c) {
        // (el 5 en cursiva acaba en una bola que casi cierra la panza)
        return if italic_digit_within(bin, w, c, 30) == Some(5) { Some(5) } else { Some(6) };
    }
    None
}

/// Lee la cifra de grupo de la mancha `c` de `clean` y devuelve también su caja completa.
fn read_tuplet_digit(clean: &[u8], bin: &[u8], w: usize, c: &Comp, max: f32) -> (Option<u8>, Comp) {
    // fuera del pentagrama el borrado de líneas adicionales puede comerse un trazo fino de la cifra
    // (la cola de un «3» en cursiva de abcm2ps): se rehace con la imagen sin borrar si sigue siendo pequeña
    let (digit, full) = match regrow(clean, bin, w, c, max, &|_| false) {
        Some(r) => (tuplet_digit(bin, bin, w, &r), r),
        None => (tuplet_digit(clean, bin, w, c), *c),
    };
    if digit.is_some() {
        return (digit, full);
    }
    // un «3» apoyado en una línea del pentagrama pierde el pie al borrarla: se rehace sin pasar por las filas de la línea
    let h = bin.len() / w;
    let m = max as usize;
    let (xa, xb, top) = (c.x0.saturating_sub(m), (c.x1 + m).min(w - 1), c.y0.saturating_sub(m));
    let on_line: Vec<bool> = (top..=(c.y1 + m).min(h - 1)).map(|y| (xa..=xb).all(|x| bin[y * w + x] == 1)).collect();
    if on_line.contains(&true) {
        if let Some(r) = regrow(clean, bin, w, c, max, &|y| y >= top && on_line.get(y - top) == Some(&true)) {
            if tuplet_digit(bin, bin, w, &r) == Some(3) {
                return (Some(3), r);
            }
            // la línea atraviesa la cifra: se mira también quitando sus filas
            let (pw, x0) = (r.x1 - r.x0 + 9, r.x0.saturating_sub(4));
            let mut p = vec![0u8; pw * 4];
            for y in (r.y0..=r.y1).filter(|&y| on_line.get(y - top) != Some(&true)) {
                p.extend((x0..x0 + pw).map(|x| if x >= r.x0 && x <= r.x1 { bin[y * w + x] } else { 0 }));
            }
            let ph = p.len() / pw;
            p.extend(vec![0u8; pw * 4]);
            let q = Comp { x0: r.x0 - x0, x1: r.x1 - x0, y0: 4, y1: ph.max(5) - 1, ..r };
            if tuplet_digit(&p, &p, pw, &q) == Some(3) {
                return (Some(3), r);
            }
        }
    }
    (None, full)
}

/// Componente de `bin` (imagen sin borrar líneas) que contiene la tinta de `c` en `clean`, sin pasar por las filas
/// `blocked`; None si no gana nada o crece más de `max` px (se ha pegado a una línea, plica o barra).
fn regrow(clean: &[u8], bin: &[u8], w: usize, c: &Comp, max: f32, blocked: &dyn Fn(usize) -> bool) -> Option<Comp> {
    let h = bin.len() / w;
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<usize> = Vec::new();
    for y in c.y0..=c.y1 {
        for x in c.x0..=c.x1 {
            if clean[y * w + x] == 1 && bin[y * w + x] == 1 && !blocked(y) && seen.insert(y * w + x) {
                stack.push(y * w + x);
            }
        }
    }
    let mut r = *c;
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        r.x0 = r.x0.min(x);
        r.x1 = r.x1.max(x);
        r.y0 = r.y0.min(y);
        r.y1 = r.y1.max(y);
        if (r.x1 - r.x0 + 1) as f32 > max || (r.y1 - r.y0 + 1) as f32 > max || seen.len() > 4000 {
            return None;
        }
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let ni = ny as usize * w + nx as usize;
                if bin[ni] == 1 && !blocked(ny as usize) && seen.insert(ni) {
                    stack.push(ni);
                }
            }
        }
    }
    // misma caja y misma tinta (una línea borrada puede haberse llevado un trazo del interior, como el brazo de un «3»)
    if (r.x0, r.y0, r.x1, r.y1) == (c.x0, c.y0, c.x1, c.y1) && seen.len() <= c.area {
        return None;
    }
    r.area = seen.len();
    Some(r)
}

/// ¿Es un «3» al que una línea o una ligadura le tapa el pie? Lo que asoma es el gancho de arriba, el entrante, el brazo
/// del centro y el trazo de la derecha, que baja hasta el borde. `rows` son las filas a la vista, sin las tapadas.
fn three_top(rows: &[&[u8]], sp: f32) -> bool {
    let ink = |r: &[u8]| (r.iter().position(|&p| p == 1), r.iter().rposition(|&p| p == 1));
    let spans: Vec<(usize, usize)> = rows.iter().filter_map(|r| ink(r).0.zip(ink(r).1)).collect();
    let n = spans.len();
    if n < 8 || n != rows.len() {
        return false;
    }
    let (x0, x1) = (spans.iter().map(|s| s.0).min().unwrap(), spans.iter().map(|s| s.1).max().unwrap());
    let cw = x1 - x0 + 1;
    if !(0.65..=1.4).contains(&(n as f32 / sp)) || !(0.4..=1.0).contains(&(cw as f32 / sp)) {
        return false;
    }
    let left: Vec<usize> = spans.iter().map(|s| s.0 - x0).collect();
    let need = (cw / 5).max(2);
    // el brazo queda hacia la mitad de lo que se ve; por debajo sólo hay un trazo fino que se separa hacia la derecha
    (n * 3 / 10..=n * 7 / 10).any(|arm| {
        let deep = (1..arm).fold(0, |m, y| if left[y] > left[m] { y } else { m });
        let hook = left[..=deep].iter().min().unwrap();
        left[deep] >= left[arm] + need
            && left[deep] >= hook + need
            && spans[..arm].iter().any(|s| s.1 + 1 >= x1)
            && arm + 5 <= n
            && (arm + 2..n).all(|y| left[y] >= left[arm] + need && spans[y].1 - spans[y].0 < cw / 2 + 1)
    })
}

/// Un «3» con el pie tapado por una línea del pentagrama o una ligadura (o borrado con ella): devuelve su caja visible.
fn covered_three(clean: &[u8], bin: &[u8], w: usize, c: &Comp, sp: f32) -> Option<Comp> {
    let h = bin.len() / w;
    // la primera fila tapada de la parte de abajo cierra la cifra; el ancho se mide por encima
    let from = c.y0 + (0.65 * sp) as usize;
    let seen = |x: usize| (c.y0..from.min(c.y1)).any(|y| clean[y * w + x] == 1);
    let (xa, xb) = ((c.x0..=c.x1).find(|&x| seen(x))?, (c.x0..=c.x1).rev().find(|&x| seen(x))?);
    let covered = |y: usize| (xa.saturating_sub(1)..=(xb + 1).min(w - 1)).all(|x| bin[y * w + x] == 1);
    let end = (from..=(c.y1 + 4).min(h - 1)).find(|&y| covered(y))?;
    let y1 = c.y1.min(end - 1);
    let rows: Vec<&[u8]> = (c.y0..=y1).filter(|&y| !covered(y)).map(|y| &clean[y * w + c.x0..=y * w + c.x1]).collect();
    if !three_top(&rows, sp) {
        return None;
    }
    let cols: Vec<usize> = (c.x0..=c.x1).filter(|&x| (c.y0..=y1).any(|y| !covered(y) && clean[y * w + x] == 1)).collect();
    Some(Comp { x0: cols[0], x1: *cols.last().unwrap(), y1, ..*c })
}

/// Cifras «3» pegadas a una ligadura de expresión: en `clean` forman una sola mancha ancha. Se sigue el trazo de la
/// ligadura a los dos lados de la cifra, se borra entre medias y se mira si lo que queda es un «3».
fn threes_on_slurs(comps: &[Comp], clean: &[u8], w: usize, sp: f32) -> Vec<Comp> {
    let mut out = Vec::new();
    let thin = (0.4 * sp).round() as usize;
    for c in comps {
        let (cw, ch) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
        // (más corto es el arquito que une dos vocales en la letra de la canción, con una de ellas)
        if (cw as f32) < 2.5 * sp || (ch as f32) < 0.8 * sp || ch as f32 > 8.0 * sp {
            continue;
        }
        // sólo la tinta de esta mancha, con un margen
        let (pw, ph, m) = (cw + 8, ch + 8, 4);
        let mut img = vec![0u8; pw * ph];
        let Some(seed) = (c.x0..=c.x1).find(|&x| clean[c.y0 * w + x] == 1) else { continue };
        let mut stack = vec![(seed, c.y0)];
        img[m * pw + seed - c.x0 + m] = 1;
        while let Some((x, y)) = stack.pop() {
            for ny in y.saturating_sub(1).max(c.y0)..=(y + 1).min(c.y1) {
                for nx in x.saturating_sub(1).max(c.x0)..=(x + 1).min(c.x1) {
                    let i = (ny - c.y0 + m) * pw + nx - c.x0 + m;
                    if clean[ny * w + nx] == 1 && img[i] == 0 {
                        img[i] = 1;
                        stack.push((nx, ny));
                    }
                }
            }
        }
        // tramos verticales de tinta de cada columna
        let runs: Vec<Vec<(usize, usize)>> = (0..pw)
            .map(|x| {
                let mut v: Vec<(usize, usize)> = Vec::new();
                for y in 0..ph {
                    if img[y * pw + x] == 1 {
                        match v.last_mut() {
                            Some(r) if r.1 + 1 == y => r.1 = y,
                            _ => v.push((y, y)),
                        }
                    }
                }
                v
            })
            .collect();
        let slur = |x: usize| runs[x].len() == 1 && runs[x][0].1 - runs[x][0].0 < thin;
        let mut x = m;
        while x < pw - m {
            if slur(x) {
                x += 1;
                continue;
            }
            // bulto entre dos tramos de ligadura
            let a = x;
            let mut b = x;
            while x < pw - m && x <= b + 5 {
                if !slur(x) {
                    b = x;
                }
                x += 1;
            }
            x = b + 1;
            let bw = (b - a + 1) as f32;
            if a < m + 4 || b + 4 >= pw - m || bw < 0.3 * sp || bw > 1.6 * sp || !(1..=4).all(|k| slur(a - k) && slur(b + k)) {
                continue;
            }
            // la cifra se apoya en una fila llena de lado a lado: sin esa fila queda suelta
            {
                let (qa, qb) = (a - 4, b + 4);
                let full = |y: usize| (qa..=qb).all(|q| img[y * pw + q] == 1);
                let mut p = vec![0u8; pw * ph];
                let mut k = Comp { x0: pw, y0: ph, x1: 0, y1: 0, area: 0, ..*c };
                let top = (0..ph).find(|&y| (a..=b).any(|q| img[y * pw + q] == 1)).unwrap_or(0);
                let mut stack: Vec<(usize, usize)> = (a..=b).filter(|&q| img[top * pw + q] == 1).map(|q| (q, top)).collect();
                while let Some((x, y)) = stack.pop() {
                    if x < qa || x > qb || y >= ph || img[y * pw + x] == 0 || p[y * pw + x] == 1 || full(y) {
                        continue;
                    }
                    p[y * pw + x] = 1;
                    k = Comp { x0: k.x0.min(x), x1: k.x1.max(x), y0: k.y0.min(y), y1: k.y1.max(y), area: k.area + 1, ..k };
                    for ny in y.saturating_sub(1)..=y + 1 {
                        for nx in x - 1..=x + 1 {
                            stack.push((nx, ny));
                        }
                    }
                }
                // (dos ligaduras que se cruzan se le parecen, pero no tienen el gancho de abajo)
                let hook = || (k.y1.saturating_sub(3)..=k.y1).any(|y| (k.x0..k.x1).any(|q| p[y * pw + q] == 1 && p[y * pw + q + 1] == 1));
                if k.area > 0 && ((k.y1 - k.y0 + 1) as f32) < 1.6 * sp && hook() && tuplet_digit(&p, &p, pw, &k) == Some(3) {
                    out.push(Comp { x0: k.x0 + c.x0 - m, x1: k.x1 + c.x0 - m, y0: k.y0 + c.y0 - m, y1: k.y1 + c.y0 - m, ..k });
                    continue;
                }
            }
            let (l, r) = (runs[a - 3][0], runs[b + 3][0]);
            for trim in [false, true] {
                let mut p = img.clone();
                let mut keep = Comp { x0: pw, y0: ph, x1: 0, y1: 0, area: 0, ..*c };
                let mut band_bottom = 0;
                for q in a - 2..=b + 2 {
                    let t = (q + 3 - a) as f32 / (b + 6 - a) as f32;
                    let lerp = |u: usize, v: usize| (u as f32 + (v as f32 - u as f32) * t).round() as usize;
                    let (y0, y1) = (lerp(l.0, r.0), lerp(l.1, r.1));
                    band_bottom = band_bottom.max(y1);
                    for &(ra, rb) in &runs[q] {
                        if rb + 1 < y0 || ra > y1 + 1 {
                            continue;
                        }
                        if rb - ra <= y1 - y0 + 2 {
                            (ra..=rb).for_each(|y| p[y * pw + q] = 0);
                        } else if trim {
                            (ra.max(y0.saturating_sub(1))..=rb).for_each(|y| p[y * pw + q] = 0);
                        }
                    }
                    for y in 0..ph {
                        if p[y * pw + q] == 1 {
                            keep.x0 = keep.x0.min(q);
                            keep.x1 = keep.x1.max(q);
                            keep.y0 = keep.y0.min(y);
                            keep.y1 = keep.y1.max(y);
                            keep.area += 1;
                        }
                    }
                }
                if keep.area == 0 {
                    continue;
                }
                // fuera del bulto no queda nada: la ligadura no debe parecer una línea que atraviesa la cifra
                for y in 0..ph {
                    for q in (0..a - 2).chain(b + 3..pw) {
                        p[y * pw + q] = 0;
                    }
                }
                let h = (keep.y1 - keep.y0 + 1) as f32;
                let three = if trim {
                    keep.y1 + 3 >= l.0.min(r.0) && keep.y1 <= band_bottom && three_top(&(keep.y0..=keep.y1).map(|y| &p[y * pw + keep.x0..=y * pw + keep.x1]).collect::<Vec<_>>(), sp)
                } else {
                    (0.7..=1.6).contains(&(h / sp)) && tuplet_digit(&p, &p, pw, &keep) == Some(3)
                };
                if three {
                    out.push(Comp { x0: keep.x0 + c.x0 - m, x1: keep.x1 + c.x0 - m, y0: keep.y0 + c.y0 - m, y1: keep.y1 + c.y0 - m, ..keep });
                    break;
                }
            }
        }
    }
    out
}

/// «3» que una ligadura cruza o roza, en una página donde hay otros limpios: son el mismo dibujo, así que se busca esa
/// tinta exacta con algo más encima. Sólo dentro de una mancha grande: una cifra suelta ya se lee por su forma.
fn covered_twins(cands: &[(Comp, Option<u8>)], comps: &[Comp], bin: &[u8], w: usize, staves: &[Staff], notes: &[Note], sp: f32) -> Vec<Comp> {
    let h = bin.len() / w;
    let overlap = |a: &Comp, b: &Comp| {
        let (x0, x1, y0, y1) = (a.x0.max(b.x0), a.x1.min(b.x1), a.y0.max(b.y0), a.y1.min(b.y1));
        if x0 > x1 || y0 > y1 { 0.0 } else { ((x1 - x0 + 1) * (y1 - y0 + 1)) as f32 / ((b.x1 - b.x0 + 1) * (b.y1 - b.y0 + 1)) as f32 }
    };
    // (dentro del pentagrama se le parecen los silencios y los corchetes cruzados por una línea)
    let in_staff = |y0: usize, ch: usize| {
        let mid = (y0 + ch / 2) as f32;
        staves.iter().any(|s| mid > s.top && mid < s.bottom + 0.3 * s.sp)
    };
    // ¿va la cifra sobre la plica de en medio de tres notas seguidas con las mismas barras?
    let centered = |cx: f32, cy: f32| {
        notes.iter().any(|n| {
            let tip = n.x + n.dir as f32 * 0.55 * sp;
            let off = (n.y - cy) * n.dir as f32 / sp;
            if n.beams == 0 || (tip - cx).abs() > 0.5 * sp || !(3.0..9.0).contains(&off) {
                return false;
            }
            let side = |d: f32| {
                let near = notes.iter().filter(|o| o.staff == n.staff && (o.x - n.x) * d > 0.6 * sp).min_by(|a, b| (a.x - n.x).abs().total_cmp(&(b.x - n.x).abs()));
                near.filter(|o| o.beams == n.beams && o.dir == n.dir && (o.x - n.x).abs() < 5.0 * sp).map(|o| (o.x - n.x).abs())
            };
            matches!((side(-1.0), side(1.0)), (Some(a), Some(b)) if a < 1.7 * b && b < 1.7 * a)
        })
    };
    // dos modelos por tamaño (el borde cambia según dónde caiga la cifra)
    let mut models: Vec<&Comp> = Vec::new();
    for (c, d) in cands {
        let size = |c: &Comp| (c.x1 - c.x0, c.y1 - c.y0);
        let (cw, ch) = size(c);
        let fits = (0.7..=1.6).contains(&((ch + 1) as f32 / sp)) && (0.4..=1.35).contains(&((cw + 1) as f32 / sp));
        if *d == Some(3) && fits && !in_staff(c.y0, ch + 1) && models.len() < 4 && clear_three(bin, w, c) && models.iter().filter(|m| size(m).0.abs_diff(cw) + size(m).1.abs_diff(ch) <= 2).count() < 2 {
            models.push(c);
        }
    }
    let large = |c: &Comp| (c.x1 - c.x0 + 1).max(c.y1 - c.y0 + 1) as f32 > 1.6 * sp;
    let (big, little): (Vec<&Comp>, Vec<&Comp>) = comps.iter().partition(|c| large(c));
    let mut hits: Vec<(f32, Comp)> = Vec::new();
    for m in models {
        let (mw, mh) = (m.x1 - m.x0 + 1, m.y1 - m.y0 + 1);
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < mw && (y as usize) < mh && bin[(m.y0 + y as usize) * w + m.x0 + x as usize] == 1;
        // tinta del modelo, y blanco que no la toca (el borde puede variar un píxel)
        let (mut ink, mut blank) = (Vec::new(), Vec::new());
        for y in 0..mh as i32 {
            for x in 0..mw as i32 {
                let at = y as usize * w + x as usize;
                if on(x, y) {
                    ink.push(at);
                } else if ![(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|d| on(x + d.0, y + d.1)) {
                    blank.push(at);
                }
            }
        }
        if ink.len() < 30 || blank.len() < 20 {
            continue;
        }
        let probes: Vec<usize> = (0..12).map(|k| ink[k * (ink.len() - 1) / 11]).collect();
        for y in 0..h.saturating_sub(mh) {
            if in_staff(y, mh) {
                continue;
            }
            for x in 0..w.saturating_sub(mw) {
                let at = y * w + x;
                let mut miss = 0;
                if probes.iter().any(|p| { miss += (bin[at + p] == 0) as usize; miss > 5 }) {
                    continue;
                }
                let own = ink.iter().filter(|&&p| bin[at + p] == 1).count() as f32 / ink.len() as f32;
                let extra = blank.iter().filter(|&&p| bin[at + p] == 1).count() as f32 / blank.len() as f32;
                // (justo en medio de tres notas de barra, donde va la cifra, basta con que se parezca un poco menos)
                let due = own >= 0.8 && extra <= 0.2 && centered(x as f32 + mw as f32 / 2.0, y as f32 + mh as f32 / 2.0);
                if !due && (own < 0.77 || own < 0.88 && extra > 0.02 || own - extra < 0.66) {
                    continue;
                }
                let c = Comp { x0: x, y0: y, x1: x + mw - 1, y1: y + mh - 1, area: ink.len(), ..*m };
                // (una cifra suelta parecida, un 8, es toda la tinta que hay ahí)
                let all = (c.y0..=c.y1).map(|y| (c.x0..=c.x1).filter(|x| bin[y * w + x] == 1).count()).sum::<usize>();
                // (la ligadura muy fina se corta a veces dentro de la cifra: entonces la mancha sólo tiene un trozo de ella)
                let mut near = little.iter().filter(|o| overlap(o, &c) > 0.6).peekable();
                let inside = near.peek().is_some() || big.iter().any(|o| overlap(o, &c) > if own >= 0.88 || due { 0.45 } else { 0.9 } && (o.x1 - o.x0 + 1) as f32 > 2.5 * sp);
                // (los corchetes de una nota de adorno también se parecen a un 3, pero cuelgan de su plica)
                let reach = (0.4 * sp) as usize;
                let stem = (c.x0.saturating_sub(2)..=(c.x1 + 2).min(w - 1)).any(|x| (c.y0..=(c.y1 + reach).min(h - 1)).all(|y| bin[y * w + x] == 1) || (c.y0.saturating_sub(reach)..=c.y1).all(|y| bin[y * w + x] == 1));
                // (suelta y casi idéntica: el suavizado del borde la partió en dos trozos y no se leyó)
                let frame = |g: usize| {
                    let (x0, x1, y0, y1) = (c.x0.saturating_sub(g), (c.x1 + g).min(w - 1), c.y0.saturating_sub(g), (c.y1 + g).min(h - 1));
                    (x0..=x1).all(|x| bin[y0 * w + x] == 0 && bin[y1 * w + x] == 0) && (y0..=y1).all(|y| bin[y * w + x0] == 0 && bin[y * w + x1] == 0)
                };
                let lone = extra <= 0.02 && frame(2) && frame(3);
                if (lone || (own >= 0.88 || due) && inside && !stem && curve_beside(bin, w, &c, sp) && !near.any(|o| o.area * 10 > all * 9)) && !cands.iter().any(|(o, d)| d.is_some() && overlap(o, &c) > 0.3) {
                    hits.push((own - 0.5 * extra, c));
                }
            }
        }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Comp> = Vec::new();
    for (_, c) in hits {
        if !out.iter().any(|o| overlap(o, &c) > 0.0) {
            out.push(c);
        }
    }
    out
}

/// ¿Sigue hacia un lado de la cifra la línea fina que la cruza o la roza (una ligadura, un regulador)? Las letras no la tienen.
fn curve_beside(bin: &[u8], w: usize, c: &Comp, sp: f32) -> bool {
    let h = bin.len() / w;
    let (thin, long) = ((0.4 * sp).ceil() as usize, (1.2 * sp) as usize);
    let ink = |x: usize, y: usize| x < w && y < h && bin[y * w + x] == 1;
    // tramo vertical de tinta que pasa por (x, y), si es fino
    let run = |x: usize, y: usize| {
        let a = (0..=thin).take_while(|&k| y >= k && ink(x, y - k)).count();
        let b = (0..=thin).take_while(|&k| ink(x, y + k)).count();
        (a > 0 && a + b - 1 <= thin).then(|| y + 1 - a..=y + b - 1)
    };
    [false, true].iter().any(|&right| {
        let at = |k: usize| if right { c.x1 + k } else { c.x0.wrapping_sub(k) };
        (c.y0.saturating_sub(2)..=c.y1 + 2).filter(|&y| ink(at(2), y)).any(|y0| {
            let mut y = y0;
            (2..2 + long).all(|k| {
                let Some(r) = (y.saturating_sub(1)..=y + 1).find_map(|q| run(at(k), q)) else { return false };
                y = (r.start() + r.end()) / 2;
                true
            })
        })
    })
}

/// Duración escrita, en negras, sin contar grupos especiales.
/// Trémolo entre dos notas: dos o tres trazos gruesos y paralelos, sueltos entre las dos plicas. Cada nota se escribe con el valor
/// de las dos juntas, así que suena la mitad.
fn tremolo_pairs(comps: &[Comp], clean: &[u8], w: usize, staves: &[Staff], notes: &mut [Note]) {
    for (si, s) in staves.iter().enumerate() {
        let sp = s.sp;
        let strokes: Vec<&Comp> = comps
            .iter()
            .filter(|c| {
                let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
                let thick = |x: usize| runs_in(clean, w, x, c.y0, c.y1).iter().map(|r| r.1 - r.0 + 1).max().unwrap_or(0) as f32;
                (1.0 * sp..=9.0 * sp).contains(&cw)
                    && (0.35 * sp..=2.2 * sp).contains(&ch)
                    && c.y1 as f32 > s.top - 4.0 * sp
                    && (c.y0 as f32) < s.bottom + 4.0 * sp
                    && (1..=9).all(|k| (0.34 * sp..=0.68 * sp).contains(&thick(c.x0 + (c.x1 - c.x0) * k / 10)))
            })
            .collect();
        // (dentro del pentagrama, un resto de una línea puede unir los trazos en una sola mancha)
        let joined = comps.iter().filter(|c| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
            if !(1.2 * sp..=9.0 * sp).contains(&cw) || !(1.0 * sp..=4.2 * sp).contains(&ch) || (c.y1 as f32) < s.top - 1.0 * sp || c.y0 as f32 > s.bottom + 1.0 * sp {
                return false;
            }
            let bars = |k: usize| runs_in(clean, w, c.x0 + (c.x1 - c.x0) * k / 10, c.y0, c.y1);
            let two = |k: &usize| {
                let v = bars(*k);
                (2..=3).contains(&v.len()) && v.iter().all(|r| (0.3 * sp..=0.68 * sp).contains(&((r.1 - r.0 + 1) as f32))) && v.windows(2).all(|p| (0.6 * sp..=1.1 * sp).contains(&((p[1].0 - p[0].0) as f32)))
            };
            (1..=9).filter(two).count() >= 5 && (1..=9).all(|k| bars(k).iter().map(|r| r.1 - r.0 + 1).sum::<usize>() as f32 <= 2.1 * sp)
        });
        for (a, whole) in strokes.iter().map(|c| (*c, false)).chain(joined.map(|c| (c, true))) {
            let (xa, xb) = (a.x0 as f32, a.x1 as f32);
            let pair = |b: &Comp| a.x0.abs_diff(b.x0) as f32 <= 0.25 * sp && a.x1.abs_diff(b.x1) as f32 <= 0.25 * sp;
            // (el de más arriba, con otro justo debajo)
            // (o dos más abajo, si una línea del pentagrama se ha comido el del medio)
            let near = |b: &Comp, up: bool| {
                let gap = if up { a.y0 as f32 - b.y0 as f32 } else { b.y0 as f32 - a.y0 as f32 } / sp;
                pair(b) && ((0.6..=1.1).contains(&gap) || (1.35..=1.9).contains(&gap))
            };
            if !whole && strokes.iter().any(|b| near(b, true)) {
                continue;
            }
            let single = !whole && !strokes.iter().any(|b| near(b, false));
            let y = (a.y0 + a.y1) as f32 / 2.0;
            // (la plica va hacia los trazos, o la nota no tiene)
            let fits = |n: &Note| n.staff == si && (n.y - y).abs() <= 7.0 * sp && (!n.stem || n.dir == 0 || (n.dir == 1) == (n.y > y));
            // (un trazo corto empieza ya debajo de la cabeza, si la plica baja por su izquierda)
            let near_head = 0.3 * sp;
            let left = notes.iter().filter(|n| fits(n) && n.x < xa + near_head && xa - n.x <= 3.6 * sp).map(|n| n.x).max_by(f32::total_cmp);
            let right = notes.iter().filter(|n| fits(n) && n.x > xb - 1.0 * sp && n.x - xb <= 3.6 * sp).map(|n| n.x).min_by(f32::total_cmp);
            let (Some(l), Some(r)) = (left, right) else { continue };
            let side = |x: f32| (0..notes.len()).filter(|&i| fits(&notes[i]) && (notes[i].x - x).abs() < 1.3 * sp).collect::<Vec<_>>();
            let (l, r) = (side(l), side(r));
            let kind = |i: usize| (notes[i].hollow, notes[i].stem, notes[i].beams, notes[i].dots);
            let same = l.iter().chain(&r).all(|&i| kind(i) == kind(l[0]) && notes[i].tuplet == 0) && !l.iter().any(|i| r.contains(i));
            // (nada en medio)
            let clear = !notes.iter().any(|n| fits(n) && n.x >= xa + near_head && n.x < xb - 1.0 * sp);
            // Un trazo solo (o con el otro tapado por una ligadura): entre dos blancas, a la altura de las plicas y a la misma distancia de las dos
            let half = |i: usize| notes[i].hollow && notes[i].stem && notes[i].dir != 0;
            let stem = |v: &[usize]| v.iter().map(|&i| notes[i].x + 0.55 * sp * notes[i].dir as f32).sum::<f32>() / v.len() as f32;
            let sloped = |c: &Comp| {
                let top = |x: usize| (c.y0..=c.y1).find(|&y| clean[y * w + x] == 1).unwrap_or(c.y0);
                top(c.x0 + 2).abs_diff(top(c.x1 - 2)) as f32 >= 0.15 * sp
            };
            let alone = || {
                let (dl, dr) = (xa - stem(&l), stem(&r) - xb);
                half(l[0]) && (xb - xa >= 1.8 * sp || sloped(a)) && dl.min(dr) >= 0.35 * sp && (dl - dr).abs() <= 0.5 * sp && l.iter().chain(&r).any(|&i| ((notes[i].y - y).abs() - 2.9 * sp).abs() <= 1.4 * sp)
            };
            if same && clear && notes[l[0]].beams == 0 && (!single || alone()) {
                l.into_iter().chain(r).for_each(|i| notes[i].tuplet = 21);
            }
        }
    }
}

fn note_value(n: &Note) -> f32 {
    let base = if n.hollow { if n.stem { 2.0 } else { 4.0 } } else { 0.5f32.powi(n.beams as i32) };
    base * [1.0, 1.5, 1.75][(n.dots as usize).min(2)]
}

fn rest_value(r: &Rest) -> f32 {
    let base = match r.kind.as_str() {
        "whole" => 4.0,
        "half" => 2.0,
        "eighth" => 0.5,
        "sixteenth" => 0.25,
        "thirtysecond" => 0.125,
        _ => 1.0,
    };
    base * [1.0, 1.5, 1.75][(r.dots as usize).min(2)]
}

/// Un «3» sin corchete justo sobre la plica de una negra o una blanca con puntillo es de esa sola nota (un tresillo que ocupa ella
/// entera), si con las demás figuras del compás sale así lo que duran los otros.
fn lone_dotted(cands: &[(Comp, Option<u8>)], staves: &[Staff], notes: &mut [Note], rests: &[Rest]) {
    let over: Vec<usize> = cands
        .iter()
        .filter(|(_, d)| *d == Some(3))
        .filter_map(|(c, _)| {
            let (cx, cy) = ((c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0);
            (0..notes.len()).find(|&i| {
                let (n, sp) = (&notes[i], staves[notes[i].staff].sp);
                let up = (n.y - cy) * n.dir as f32;
                n.dots == 1 && n.beams == 0 && n.stem && n.tuplet == 0 && (n.x + 0.55 * sp * n.dir as f32 - cx).abs() <= 0.45 * sp && (3.0 * sp..5.8 * sp).contains(&up)
            })
        })
        .collect();
    if over.is_empty() {
        return;
    }
    let factor = |t: u8| if t == 3 { 2.0 / 3.0 } else { 1.0 };
    // (cuánto suma el compás de un pentagrama con una sola voz)
    let sum = |notes: &[Note], si: usize, x: f32| -> Option<i32> {
        let from = staves[si].barlines.iter().copied().filter(|&b| b < x).fold(f32::MIN, f32::max);
        let to = staves[si].barlines.iter().copied().filter(|&b| b > x).fold(f32::MAX, f32::min);
        let mut own: Vec<&Note> = notes.iter().filter(|n| n.staff == si && n.x > from && n.x < to).collect();
        own.sort_by(|a, b| a.x.total_cmp(&b.x));
        own.dedup_by(|b, a| b.x - a.x < 0.5 * staves[si].sp);
        let quiet: f32 = rests.iter().filter(|r| r.staff == si && r.x > from && r.x < to).map(|r| rest_value(r) * factor(r.tuplet)).sum();
        (!own.is_empty()).then(|| length_key(quiet + own.iter().map(|n| note_value(n) * factor(n.tuplet)).sum::<f32>()))
    };
    for i in over {
        let (si, x) = (notes[i].staff, notes[i].x);
        let mut count: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
        for p in staves[si].barlines.windows(2) {
            if let Some(k) = sum(notes, si, (p[0] + p[1]) / 2.0) {
                *count.entry(k).or_default() += 1;
            }
        }
        let Some((usual, _)) = count.into_iter().max_by_key(|&(_, n)| n) else { continue };
        let mates: Vec<usize> = (0..notes.len()).filter(|&j| notes[j].staff == si && (notes[j].x - x).abs() < 0.3 * staves[si].sp && notes[j].dots == 1 && notes[j].dir == notes[i].dir).collect();
        mates.iter().for_each(|&j| notes[j].tuplet = 3);
        if sum(notes, si, x) != Some(usual) {
            mates.iter().for_each(|&j| notes[j].tuplet = 0);
        }
    }
}

/// Los dos ganchos del corchete de una nota sola, uno a cada lado de la cifra y casi pegados a ella. Dice si miran hacia abajo.
fn hooks_beside(bin: &[u8], w: usize, c: &Comp, sp: f32) -> Option<bool> {
    let h = bin.len() / w;
    let (cx, cy) = ((c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0);
    let reach = (0.85 * sp) as usize;
    if c.x0 < reach + 4 || c.x1 + reach + 4 >= w {
        return None;
    }
    let (ya, yb) = ((cy - 1.6 * sp).max(0.0) as usize, ((cy + 1.6 * sp) as usize).min(h - 1));
    let hook = |x: usize| -> Option<(usize, usize, bool)> {
        let (a, b) = runs_in(bin, w, x, ya, yb).into_iter().find(|&(a, b)| (0.4 * sp..=1.3 * sp).contains(&((b - a + 1) as f32)) && a as f32 <= cy + 0.4 * sp && b as f32 >= cy - 0.4 * sp)?;
        let down = (a as f32 - cy).abs() < (b as f32 - cy).abs();
        ((if down { a } else { b }) as f32 - cy).abs().le(&(0.4 * sp)).then_some((a, b, down))
    };
    // (el de más afuera: un trazo fino con blanco por fuera)
    let clear = |x: usize, (a, b, _): (usize, usize, bool)| (a..=b).filter(|&y| bin[y * w + x] == 1).count() * 4 <= b - a + 1;
    let (x0, l) = (c.x0 - reach..c.x0).find_map(|x| hook(x).filter(|&q| clear(x - 3, q)).map(|q| (x, q)))?;
    let (x1, r) = (c.x1 + 1..=c.x1 + reach).rev().find_map(|x| hook(x).filter(|&q| clear(x + 3, q)).map(|q| (x, q)))?;
    let even = l.0.abs_diff(r.0) as f32 <= 0.25 * sp && l.1.abs_diff(r.1) as f32 <= 0.25 * sp && ((x0 + x1) as f32 / 2.0 - cx).abs() <= 0.3 * sp;
    (l.2 == r.2 && even).then_some(l.2)
}

/// Corchete de una cifra de grupo: raya horizontal que sale a los dos lados de la cifra, a media altura.
/// Devuelve dónde empieza, dónde acaba y si los ganchos miran hacia abajo (las notas están de ese lado).
fn tuplet_bracket(bin: &[u8], w: usize, c: &Comp, sp: f32) -> Option<(f32, f32, bool)> {
    let h = bin.len() / w;
    let ink = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && bin[y as usize * w + x as usize] == 1;
    let (cy, ch) = ((c.y0 + c.y1) as i32 / 2, (c.y1 - c.y0 + 1) as i32);
    let side = |dir: i32| -> Option<(i32, bool)> {
        let from = if dir < 0 { c.x0 as i32 - 1 } else { c.x1 as i32 + 1 };
        for y0 in cy - ch / 3..=cy + ch / 3 {
            let Some(start) = (1..=(1.2 * sp) as i32).map(|k| from + dir * k).find(|&x| ink(x, y0)) else { continue };
            // se sigue la raya (puede ir inclinada) mientras sea fina; acaba en el gancho
            let (mut x, mut y) = (start, y0);
            let mut end = None;
            loop {
                let (mut a, mut b) = (y, y);
                while ink(x, a - 1) && y - a <= sp as i32 { a -= 1 }
                while ink(x, b + 1) && b - y <= sp as i32 { b += 1 }
                if (b - a + 1) as f32 > 0.4 * sp {
                    // el gancho sale hacia un solo lado, es corto y detrás no sigue la raya (una línea o una barra sí)
                    let one_way = (y - a).min(b - y) as f32 <= 0.3 * sp && (b - a) as f32 <= 1.5 * sp;
                    let stops = (1..=(0.5 * sp) as i32).any(|k| !ink(x + dir * k, y));
                    end = Some((x, b - y > y - a)).filter(|_| one_way && stops);
                    break;
                }
                match [y, y - 1, y + 1].into_iter().find(|&q| ink(x + dir, q)) {
                    Some(q) => { x += dir; y = q }
                    None => break,
                }
            }
            if let Some(e) = end {
                if (e.0 - start).abs() as f32 >= 0.4 * sp {
                    return Some(e);
                }
            }
        }
        None
    };
    let (l, r) = (side(-1)?, side(1)?);
    (l.1 == r.1).then_some((l.0 as f32, r.0 as f32, l.1))
}

/// Lo que dura una nota sin contar tresillos, en fusas de puntillo (la redonda, 256).
fn drawn_length(n: &Note) -> u32 {
    let base = if n.hollow { if n.stem { 128 } else { 256 } } else { 64 >> n.beams.min(4) };
    base + if n.dots >= 1 { base / 2 } else { 0 } + if n.dots >= 2 { base / 4 } else { 0 }
}

/// Lo que suman en su compás las notas con la plica en el sentido `dir`, y lo que quitaría un tresillo en las tres
/// barradas iguales centradas en `cx` (0 si no las hay).
fn facing_voice(notes: &[Note], s: &Staff, si: usize, cx: f32, dir: i8) -> Option<(u32, u32)> {
    let from = s.barlines.iter().copied().filter(|&b| b < cx).fold(s.x0, f32::max);
    let to = s.barlines.iter().copied().filter(|&b| b > cx).fold(s.x1, f32::min);
    let mut own: Vec<&Note> = notes.iter().filter(|n| n.staff == si && n.stem && n.dir == dir && n.x > from && n.x < to).collect();
    own.sort_by(|a, b| a.x.total_cmp(&b.x));
    own.dedup_by(|a, b| (a.x - b.x).abs() < 0.5 * s.sp);
    let trio = own.windows(3).filter(|g| g[0].beams >= 1 && g.iter().all(|n| n.beams == g[0].beams && n.dots == 0)).find(|g| (g[1].x - cx).abs() < 0.9 * s.sp);
    (!own.is_empty()).then(|| (own.iter().map(|n| drawn_length(n)).sum(), trio.map_or(0, |g| drawn_length(g[0]))))
}

/// La suma más repetida de las voces de los compases de la página.
fn usual_sum(notes: &[Note], staves: &[Staff]) -> u32 {
    let mut count: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    for (si, s) in staves.iter().enumerate() {
        for bar in s.barlines.windows(2) {
            for dir in [1, -1] {
                if let Some((sum, _)) = facing_voice(notes, s, si, (bar[0] + bar[1]) / 2.0, dir) {
                    *count.entry(sum).or_default() += 1;
                }
            }
        }
    }
    count.into_iter().max_by_key(|&(_, n)| n).map_or(0, |(sum, _)| sum)
}

/// Cifras «3» sobre o bajo un grupo: las tres notas (o silencios) más cercanas a su centro pasan a ser un tresillo.
fn detect_tuplets(comps_all: &[Comp], clean: &[u8], bin: &[u8], w: usize, staves: &[Staff], notes: &mut [Note], rests: &mut Vec<Rest>) {
    // las cifras pueden salir partidas en trozos: se unen los trozos pequeños muy próximos
    let sp0 = staves.first().map_or(12.0, |s| s.sp);
    // (sin los trozos anchos y bajos: un tramo de ligadura de expresión pegado a la cifra la haría demasiado ancha)
    let small: Vec<&Comp> = comps_all
        .iter()
        .filter(|c| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
            cw <= 1.6 * sp0 && ch <= 1.6 * sp0 && !(cw >= 1.3 * sp0 && ch <= 0.8 * sp0)
        })
        .collect();
    let pad = (0.3 * sp0) as usize;
    let mut parent: Vec<usize> = (0..small.len()).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        let mut r = i;
        while p[r] != r {
            r = p[r];
        }
        let mut j = i;
        while p[j] != r {
            let n = p[j];
            p[j] = r;
            j = n;
        }
        r
    }
    let mut idx: Vec<usize> = (0..small.len()).collect();
    idx.sort_by_key(|&i| small[i].x0);
    for (a, &i) in idx.iter().enumerate() {
        for &j in idx[a + 1..].iter() {
            if small[j].x0 > small[i].x1 + pad {
                break;
            }
            let (ci, cj) = (small[i], small[j]);
            if cj.y0 <= ci.y1 + pad && ci.y0 <= cj.y1 + pad {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                if ri != rj {
                    parent[ri] = rj;
                }
            }
        }
    }
    // (ordenado: con un HashMap el modelo de «3» de covered_twins cambiaba en cada lectura de la misma página)
    let mut merged: std::collections::BTreeMap<usize, Comp> = std::collections::BTreeMap::new();
    for i in 0..small.len() {
        let r = find(&mut parent, i);
        let c = small[i];
        merged
            .entry(r)
            .and_modify(|m| {
                m.x0 = m.x0.min(c.x0);
                m.y0 = m.y0.min(c.y0);
                m.x1 = m.x1.max(c.x1);
                m.y1 = m.y1.max(c.y1);
                m.area += c.area;
            })
            .or_insert(Comp { x0: c.x0, y0: c.y0, x1: c.x1, y1: c.y1, area: c.area, sx: 0.0, sy: 0.0, wide_scan: false });
    }
    let on_line = |c: &Comp| staves.iter().any(|s| (0..5).any(|k| { let y = s.top + k as f32 * s.sp; y > c.y0 as f32 && y < c.y1 as f32 }));
    let mut cands: Vec<(Comp, Option<u8>)> = merged
        .into_values()
        .map(|c0| {
            let (digit, c) = read_tuplet_digit(clean, bin, w, &c0, 1.6 * sp0);
            match covered_three(clean, bin, w, &c0, sp0) {
                Some(r) if digit.is_none() => (r, Some(3)),
                // un «3» entero que cruza una línea y se queda sin una de sus entradas
                _ if digit.is_none() && on_line(&c) && italic_digit_within(clean, w, &c, 24) == Some(3) => (c, Some(3)),
                // (fuera de las líneas no le falta nada: el dibujo tiene que ser casi igual)
                _ if digit.is_none() && [clean, bin].iter().any(|img| clear_three(img, w, &c)) => (c, Some(3)),
                _ if digit.is_none() => (c, clear_five_six(clean, w, &c)),
                _ => (c, digit),
            }
        })
        .collect();
    // un «3» con corchete que se ha unido a lo que tiene al lado (la letra de la canción, un trozo del corchete): se mira él solo
    let alone: Vec<(Comp, Option<u8>)> = small
        .iter()
        .filter(|c| {
            let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp0, (c.y1 - c.y0 + 1) as f32 / sp0);
            (0.4..=1.35).contains(&cw)
                && (0.7..=1.6).contains(&ch)
                && !cands.iter().any(|(o, d)| d.is_some() && o.x0 <= c.x1 && o.x1 >= c.x0 && o.y0 <= c.y1 && o.y1 >= c.y0)
                && (tuplet_digit(clean, bin, w, c) == Some(3) || clear_three(clean, w, c) || italic_digit_within(clean, w, c, 34) == Some(3))
                // (el corchete, centrado y más ancho que las letras de una palabra en cursiva)
                && tuplet_bracket(bin, w, c, sp0).is_some_and(|(l, r, _)| r - l >= 3.0 * sp0 && ((l + r) - (c.x0 + c.x1) as f32).abs() <= 1.2 * sp0)
        })
        .map(|c| (**c, Some(3)))
        .collect();
    cands.extend(alone);
    cands.extend(threes_on_slurs(comps_all, clean, w, sp0).into_iter().map(|c| (c, Some(3))));
    // (la raya del corchete y la ligadura, si son muy finas, faltan en la página limpia)
    let mut crossed = threes_in_brackets(clean, bin, w, sp0);
    // (fuera de los pentagramas: dentro, sus líneas parecen las rayas)
    let free = |c: &Comp| !staves.iter().any(|s| c.y1 as f32 > s.top - 0.3 * s.sp && (c.y0 as f32) < s.bottom + 0.3 * s.sp && c.x1 as f32 > s.x0 && (c.x0 as f32) < s.x1);
    for c in threes_in_brackets(bin, bin, w, sp0) {
        if free(&c) && !crossed.iter().any(|o| o.x0 <= c.x1 && o.x1 >= c.x0 && o.y0 <= c.y1 && o.y1 >= c.y0) {
            crossed.push(c);
        }
    }
    let crossed: Vec<Comp> = crossed
        .into_iter()
        .filter(|c| !cands.iter().any(|(o, d)| d.is_some() && o.x0 <= c.x1 && o.x1 >= c.x0 && o.y0 <= c.y1 && o.y1 >= c.y0))
        .collect();
    cands.extend(crossed.into_iter().map(|c| (c, Some(3))));
    let twins = covered_twins(&cands, comps_all, bin, w, staves, notes, sp0);
    cands.extend(twins.into_iter().map(|c| (c, Some(3))));
    // orden fijo: si dos cifras se disputan una nota gana la última, y se
    // dejan para el final los «3», mucho más frecuentes que los demás grupos
    cands.sort_by_key(|(c, digit)| (*digit == Some(3), c.x0, c.y0));
    let comps: &[Comp] = comps_all;
    // digitación de la página: cifras sueltas que no son un «3», cada una encima o debajo de su nota (centro y alto)
    let fingers: Vec<(f32, f32, f32)> = cands
        .iter()
        .filter(|(_, d)| *d != Some(3))
        // (ni las letras de una palabra: la «a» de la letra de una canción se parece a un 6)
        .filter(|(o, _)| {
            !comps_all.iter().any(|q| {
                let gap = q.x0.saturating_sub(o.x1).max(o.x0.saturating_sub(q.x1)) as f32;
                let level = (q.y1 as f32 - o.y1 as f32).abs() < 0.2 * sp0 && (0.7..2.2).contains(&((q.y1 - q.y0 + 1) as f32 / sp0));
                level && gap >= 1.0 && gap < 0.45 * sp0 && ((q.x1 - q.x0 + 1) as f32) < 2.0 * sp0
            })
        })
        .map(|(o, _)| ((o.x0 + o.x1) as f32 / 2.0, (o.y0 + o.y1) as f32 / 2.0, (o.y1 - o.y0 + 1) as f32, (o.x1 - o.x0 + 1) as f32))
        .filter(|&(ox, oy, oh, ow)| {
            (0.35..1.1).contains(&(ow / sp0))
                && (0.8..1.6).contains(&(oh / sp0))
                && notes.iter().any(|n| (n.x - ox).abs() < 0.5 * sp0 && (0.9 * sp0..6.0 * sp0).contains(&(n.y - oy).abs()))
                && !cands.iter().any(|(q, _)| {
                    let (qx, qy) = ((q.x0 + q.x1) as f32 / 2.0, (q.y0 + q.y1) as f32 / 2.0);
                    qx != ox && (qx - ox).abs() < 1.2 * sp0 && (qy - oy).abs() < 0.5 * oh
                })
        })
        .map(|(ox, oy, oh, _)| (ox, oy, oh))
        .collect();
    // El «3» de un grupo repartido entre las dos manos puede estar en cualquiera de los dos pentagramas, lejos de la barra: lo dice
    // que caiga en el centro. Y el que va en cursiva pegado al centro de una barra de tres es suyo, tenga lo que tenga al lado
    let mut used: Vec<(usize, usize)> = Vec::new();
    for si in 0..staves.len() {
        let (sp, h) = (staves[si].sp, bin.len() / w);
        let last = if staves[si].joined && si + 1 < staves.len() { si + 1 } else { si };
        let three = |c: &Comp| {
            let (cw, ch, cy) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp, (c.y0 + c.y1) as f32 / 2.0);
            (0.4..=1.5).contains(&cw) && (0.7..=1.6).contains(&ch) && cy > staves[si].top - 8.0 * sp && cy < staves[last].bottom + 8.0 * sp
        };
        let threes: Vec<&Comp> = cands.iter().filter(|(c, d)| *d == Some(3) && three(c)).map(|(c, _)| c).collect();
        if threes.is_empty() {
            continue;
        }
        for (a, b, _, all, cross, tip) in beamed_threes(bin, w, h, staves, notes, si) {
            if !cross && (all.iter().any(|&i| notes[i].tuplet != 0) || !fingers.is_empty()) {
                continue;
            }
            let off = |c: &Comp| ((c.x0 + c.x1) as f32 - (a + b)).abs() / 2.0;
            let own = |c: &Comp| {
                let cy = (c.y0 + c.y1) as f32 / 2.0;
                if cross {
                    return off(c) <= 0.15 * (b - a).max(4.0 * sp) && cy > staves[si].top - 3.0 * sp && cy < staves[last].bottom + 3.0 * sp;
                }
                let dir = notes[all[0]].dir as f32;
                off(c) <= 0.4 * sp && all.iter().all(|&i| notes[i].dir as f32 == dir) && (0.6 * sp..=2.4 * sp).contains(&((tip - cy) * dir)) && [clean, bin].iter().any(|img| clear_three(img, w, c))
            };
            let Some(c) = threes.iter().filter(|c| own(c) && !used.contains(&(c.x0, c.y0))).min_by(|c, d| off(c).total_cmp(&off(d))) else { continue };
            used.push((c.x0, c.y0));
            all.into_iter().for_each(|i| notes[i].tuplet = 3);
        }
    }
    // Un grupo de una sola nota: la cifra entre los dos ganchos de un corchete sin sitio para la raya
    let mut single: Vec<Comp> = Vec::new();
    for c in &small {
        let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp0, (c.y1 - c.y0 + 1) as f32 / sp0);
        if !(0.4..=1.35).contains(&cw) || !(0.7..=1.6).contains(&ch) {
            continue;
        }
        let Some(down) = hooks_beside(bin, w, c, sp0) else { continue };
        // (un palo, como el de una «d», no llega a medio espacio de ancho)
        let clear = cw >= 0.5 && (tuplet_digit(clean, bin, w, c) == Some(3) || clear_three(bin, w, c));
        let four = italic_digit(bin, w, c) == Some(4);
        // (la cifra puede salir partida: con los trozos que hay justo encima o debajo)
        let mut whole = **c;
        for o in comps_all.iter().filter(|o| ((o.y1 - o.y0) as f32) < 1.6 * sp0 && o.x0 as f32 >= c.x0 as f32 - 0.45 * sp0 && o.x1 as f32 <= c.x1 as f32 + 0.4 * sp0 && o.y0 as f32 <= c.y1 as f32 + 0.35 * sp0 && o.y1 as f32 >= c.y0 as f32 - 0.35 * sp0) {
            whole = Comp { x0: whole.x0.min(o.x0), x1: whole.x1.max(o.x1), y0: whole.y0.min(o.y0), y1: whole.y1.max(o.y1), area: whole.area + if o.y0 == c.y0 { 0 } else { o.area }, ..whole };
        }
        // (y con el pie, si se ha borrado de la página limpia)
        let m = |k: f32| (k * sp0) as usize;
        if let Some((x0, y0, x1, y1)) = trim(bin, w, (whole.x0.saturating_sub(m(0.4)), whole.y0.saturating_sub(m(0.2)), (whole.x1 + m(0.2)).min(w - 1), (whole.y1 + m(0.3)).min(bin.len() / w - 1))) {
            if ((y1 - y0 + 1) as f32) <= 1.6 * sp0 {
                whole = Comp { x0, y0, x1, y1, ..whole };
            }
        }
        let c = if clear || four { *c } else { &whole };
        // (las letras de una palabra tienen más letras a los lados)
        let word = small.iter().any(|o| {
            let gap = (c.x0 as f32 - o.x1 as f32).max(o.x0 as f32 - c.x1 as f32) / sp0;
            (0.25..1.9).contains(&gap) && (o.x1 - o.x0 + 1) as f32 > 0.35 * sp0 && ((o.y0 + o.y1) as f32 - (c.y0 + c.y1) as f32).abs() < 1.2 * sp0
        });
        let mut lax = false;
        let n = if clear {
            3
        } else if !word && !four && [clean, bin].iter().any(|img| italic_digit_within(img, w, c, 40) == Some(3)) {
            // (rota o borrosa sólo vale sobre una figura con puntillo, que es la que llena ella sola un tresillo)
            lax = true;
            3
        } else if four && !word {
            4
        } else {
            continue;
        };
        let (cx, cy) = ((c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0);
        let far = |n: &Note| if down { n.y - cy } else { cy - n.y };
        let near = |n: &Note| (n.x - cx).abs() <= 0.95 * sp0 && (0.8 * sp0..9.0 * sp0).contains(&far(n));
        let Some(first) = notes.iter().filter(|n| near(n)).min_by(|a, b| far(a).total_cmp(&far(b))).cloned() else { continue };
        if lax && first.dots == 0 {
            continue;
        }
        // (la nota tiene su plica hacia ese lado o es la única; las demás del acorde van con ella)
        for m in notes.iter_mut().filter(|m| near(m) && m.staff == first.staff && m.dir == first.dir && m.tuplet == 0 && note_value(m) == note_value(&first)) {
            m.tuplet = n;
        }
        single.push(*c);
    }
    let taken = |c: &Comp| single.iter().any(|o| o.x0 <= c.x1 && o.x1 >= c.x0 && o.y0 <= c.y1 && o.y1 >= c.y0);
    let usual = std::cell::OnceCell::new();
    for (c, digit) in cands.iter().filter(|(c, _)| !used.contains(&(c.x0, c.y0)) && !taken(c)) {
        let cw = (c.x1 - c.x0 + 1) as f32;
        let ch = (c.y1 - c.y0 + 1) as f32;
        let cx = (c.x0 + c.x1) as f32 / 2.0;
        let cy = (c.y0 + c.y1) as f32 / 2.0;
        let bracket = tuplet_bracket(bin, w, c, sp0);
        // el número de un título («Mazurka 3»): a su izquierda, a un espacio y en el mismo renglón, hay una palabra
        if *digit == Some(3) && bracket.is_none() {
            let mut left = c.x0;
            let mut letters = 0;
            while let Some(q) = comps_all.iter().find(|q| {
                let tall = (q.y1 - q.y0 + 1) as f32;
                q.x1 < left && (left - q.x1) as f32 <= if letters == 0 { 1.1 } else { 0.35 } * sp0 && (q.y1 as f32 - c.y1 as f32).abs() <= 0.15 * sp0 && (0.55 * ch..=1.7 * ch).contains(&tall) && ((q.x1 - q.x0 + 1) as f32) < 2.0 * ch
            }) {
                left = q.x0;
                letters += 1;
            }
            if letters >= 3 {
                continue;
            }
        }
        // pentagramas a los que puede pertenecer: el del lado de los ganchos del corchete y, si no, el más cercano
        let mut near: Vec<(bool, f32, usize)> = (0..staves.len())
            .filter(|&i| {
                let s = &staves[i];
                // (el de debajo, más lejos: un grupo de notas agudas lleva el «3» muy por encima)
                let above = if *digit == Some(3) { 11.0 } else { 6.0 };
                cx >= s.x0 && cx <= s.x1 && (cy > s.top - above * s.sp && cy < s.bottom + 6.0 * s.sp)
            })
            .map(|i| {
                let (dt, db) = ((cy - staves[i].top).abs(), (cy - staves[i].bottom).abs());
                (bracket.is_some_and(|b| if b.2 { cy > staves[i].bottom } else { cy < staves[i].top }), dt.min(db), i)
            })
            .collect();
        near.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
        let Some(&(_, reach, mut si)) = near.first() else { continue };
        // (con los ganchos del corchete hacia él, vale desde más lejos; el de menos ancho son las letras de al lado de una «J»)
        if reach >= if bracket.is_some_and(|b| b.2 == (cy < staves[si].top) && b.1 - b.0 >= 5.0 * staves[si].sp) { 9.0 } else { 6.0 } * staves[si].sp {
            continue;
        }
        // a media distancia de dos pentagramas (sistema de piano), es del que tiene más cerca una nota, plica o barra
        if let (None, Some(&(_, d1, other))) = (bracket, near.get(1)) {
            let step = d1 - near[0].1;
            // (más lejos, sólo si tiene pegada una barra del otro: un grupo de notas agudas la lleva muy por encima de su pentagrama)
            let distant = step >= 3.0 * sp0;
            if (!distant || *digit == Some(3) && step < 9.0 * sp0 && cy < staves[other].top) && (cy < staves[si].top) != (cy < staves[other].top) {
                let h = bin.len() / w;
                // (tinta de grosor de barra: no cuentan las líneas ni la ligadura que rodea la cifra)
                let thick = (0.4 * sp0).ceil() as usize;
                let near_step = step < 0.8 * sp0;
                // (si queda claramente más cerca de un pentagrama, sólo cuenta una barra pegada a la cifra por el otro lado)
                let row = |y: usize| {
                    let solid = |x: usize| (y..y + thick).all(|q| bin[q * w + x] == 1);
                    y + thick < h && if near_step { (c.x0..=c.x1).any(solid) } else { (c.x0..=c.x1).filter(|&x| solid(x)).count() * 4 >= (c.x1 - c.x0 + 1) * 3 }
                };
                let far = (4.0 * sp0) as usize;
                let up = (1..far).find(|&k| k + thick < c.y0 && row(c.y0 - thick - k)).unwrap_or(far);
                let down = (1..far).find(|&k| row(c.y1 + k)).unwrap_or(far);
                let clear = if near_step { 0.5 } else { 1.0 };
                if up.abs_diff(down) as f32 > clear * sp0 && (near_step || up.min(down) as f32 <= 2.0 * sp0) {
                    let below = down < up;
                    if !distant || up.min(down) as f32 <= sp0 {
                        si = if (cy < staves[si].top) == below { si } else { other };
                    }
                }
            }
        }
        // la voz de ese lado ya llena su compás y a la del otro pentagrama le sobra justo lo que quita el tresillo
        if let (Some(3), None, Some(&(_, d1, second))) = (digit, bracket, near.get(1)) {
            let other = if si == second { near[0].2 } else { second };
            if d1 < 6.0 * sp0 && (cy < staves[si].top) != (cy < staves[other].top) {
                let sum = |k: usize| facing_voice(notes, &staves[k], k, cx, if cy < staves[k].top { 1 } else { -1 });
                if let (Some((own, _)), Some((theirs, third))) = (sum(si), sum(other)) {
                    let full = *usual.get_or_init(|| usual_sum(notes, staves));
                    if third > 0 && own == full && theirs == full + third {
                        si = other;
                    }
                }
            }
        }
        let sp = staves[si].sp;
        // una cabeza de nota hueca (blanca/redonda) no es una cifra
        if notes.iter().any(|n| (n.x - cx).abs() < 0.9 * sp && (n.y - cy).abs() < 0.9 * sp) {
            continue;
        }
        // pegado a una cabeza: extremo de una ligadura o de una alteración, no una cifra de grupo
        if notes.iter().any(|n| n.staff == si && (n.x - cx).abs() < 0.85 * sp + cw / 2.0 && (n.y - cy).abs() < 0.7 * sp + ch / 2.0) {
            continue;
        }
        // (dentro del pentagrama, el arranque de la ligadura de un adorno se parece a un 5)
        if *digit == Some(5) && bracket.is_none() && cy > staves[si].top && cy < staves[si].bottom {
            continue;
        }
        // cifras de la cabecera (clave de octava «8», compás): no hay ninguna nota antes
        let first_x = notes.iter().filter(|n| n.staff == si).map(|n| n.x).fold(f32::MAX, f32::min);
        if cx < first_x - 0.2 * sp {
            continue;
        }
        // dos cifras apiladas (6 sobre 8): indicación de compás; fuera del pentagrama puede ser un «3» con un acorde debajo
        let stack = if cy > staves[si].top && cy < staves[si].bottom { 1.5 } else { 0.5 };
        // (con corchete a los lados no hay duda)
        if bracket.is_none() && cands.iter().any(|(o, _)| {
            let ocx = (o.x0 + o.x1) as f32 / 2.0;
            let (oy0, oy1) = (o.y0 as f32, o.y1 as f32);
            (ocx - cx).abs() < 0.7 * sp && ((oy0 > c.y1 as f32 && oy0 - (c.y1 as f32) < stack * sp) || (c.y0 as f32 > oy1 && (c.y0 as f32) - oy1 < stack * sp)) && (o.y1 - o.y0 + 1) as f32 <= 1.6 * sp && (o.x1 - o.x0 + 1) as f32 <= 2.4 * sp // (más ancho es una palabra)
        }) {
            continue;
        }
        if !(0.7..=1.6).contains(&(ch / sp)) || !(0.4..=if *digit == Some(3) { 1.5 } else { 1.2 }).contains(&(cw / sp)) || cw / ch < 0.42 || *digit == Some(6) && cw / ch > if bracket.is_some() { 0.92 } else { 0.82 } {
            // (una «e» o una «a» sueltas de la letra se parecen a un 6, pero son más anchas)
            continue;
        }
        // digitación (guitarra): la cifra va justo a la izquierda de su nota, a la misma altura, sin ninguna nota encima ni debajo
        let fingering = |n: &Note| {
            let reach = if n.acc.is_some() { 3.2 } else { 1.9 };
            n.staff == si && n.x > cx && n.x - cx < reach * sp && (n.y - cy).abs() < 0.45 * sp
        };
        // (o la letra de un dedo, «a», que se parece a un 6, justo a la derecha)
        let finger = |n: &Note| n.staff == si && !n.hollow && n.x < cx && cx - n.x < 2.0 * sp && (n.y - cy).abs() < 0.6 * sp;
        if bracket.is_none() && *digit == Some(6) && notes.iter().any(finger) {
            continue;
        }
        if bracket.is_none() && notes.iter().any(fingering) && !notes.iter().any(|n| n.staff == si && (n.x - cx).abs() < 0.6 * sp) {
            continue;
        }
        // digitación de varias notas seguidas («1 3 2» encima de una barra): cada cifra, del mismo tamaño, sobre su nota
        // (un 3 en cursiva es de tresillo aunque lleve una digitación al lado)
        let over = |x: f32| notes.iter().any(|n| n.staff == si && (n.x - x).abs() < 0.5 * sp);
        let mate = |(o, d): &(Comp, Option<u8>)| {
            let (ox, oy, oh, ow) = ((o.x0 + o.x1) as f32 / 2.0, (o.y0 + o.y1) as f32 / 2.0, (o.y1 - o.y0 + 1) as f32, (o.x1 - o.x0 + 1) as f32);
            let dx = (ox - cx).abs();
            *d != Some(3) && (oh / ch - 1.0).abs() < 0.13 && (0.35..1.1).contains(&(ow / sp)) && (1.2 * sp..4.5 * sp).contains(&dx) && (oy - cy).abs() < 0.3 * sp + 0.35 * dx && (cy < staves[si].top) == (oy < staves[si].top) && over(ox)
        };
        if bracket.is_none() && *digit == Some(3) && ![clean, bin].iter().any(|img| clear_three(img, w, c)) && over(cx) && cands.iter().any(mate) {
            continue;
        }
        // en una página con digitación, el «3» recto (el de un tresillo va en cursiva) que cae sobre una nota es otro dedo,
        // salvo que haya pocos y vaya en medio de tres notas barradas sin otros dedos al lado
        if bracket.is_none() && *digit == Some(3) && over(cx) && upright(clean, w, c) {
            let alike = |f: &&(f32, f32, f32)| (f.2 / ch - 1.0).abs() < 0.16;
            let beside = fingers.iter().filter(alike).any(|f| (f.0 - cx).abs() < 6.0 * sp && (f.1 - cy).abs() < 2.5 * sp);
            let middle = || {
                let mut own: Vec<&Note> = notes.iter().filter(|n| n.staff == si && n.beams >= 1 && (n.x - cx).abs() < 5.0 * sp).collect();
                own.sort_by(|a, b| a.x.total_cmp(&b.x));
                own.dedup_by(|a, b| (a.x - b.x).abs() < 0.5 * sp);
                own.windows(3).any(|g| (g[1].x - cx).abs() < 0.5 * sp && ((g[0].x + g[2].x) / 2.0 - cx).abs() < 0.8 * sp)
            };
            let count = fingers.iter().filter(alike).count();
            if count >= 8 || count >= 4 && (beside || !middle()) {
                continue;
            }
        }
        // el número de cuerda de la guitarra va metido en un círculo
        let circle = |o: &Comp| {
            let (ow, oh) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32);
            o.x0 < c.x0 && o.x1 > c.x1 && o.y0 < c.y0 && o.y1 > c.y1 && ow.max(oh) <= 3.2 * sp && ow.min(oh) >= 0.85 * ow.max(oh)
        };
        if comps.iter().any(circle) {
            continue;
        }
        // una «b» de «b_II» (cejilla) o de cualquier palabra parece un 6: lleva letras pegadas a la derecha
        let letter = |o: &&Comp| {
            let gap = o.x0 as f32 - c.x1 as f32;
            gap > 0.0 && gap < 0.45 * sp && (o.y1 as f32 - c.y1 as f32).abs() < 0.45 * sp && (o.x1 - o.x0 + 1) as f32 >= 0.3 * sp
        };
        if bracket.is_none() && *digit != Some(3) && comps.iter().any(|o| letter(&o)) {
            continue;
        }
        // un punto justo a la derecha indica una numeración («1.», «2.») y no un tresillo
        let dot_right = comps.iter().any(|o| o.x0 > c.x1 && (o.x0 as f32) < c.x1 as f32 + 0.5 * sp && ((o.x1 - o.x0 + 1) as f32) < 0.4 * sp && ((o.y1 - o.y0 + 1) as f32) < 0.4 * sp && o.y0 as f32 > cy && (o.y1 as f32) < c.y1 as f32 + 0.3 * sp);
        if dot_right {
            continue;
        }
        // texto: otra letra pegada (cifras con corchete tienen solo un trazo fino al lado)
        let neighbour_text = comps.iter().any(|o| {
            let oh = (o.y1 - o.y0 + 1) as f32;
            let ow = (o.x1 - o.x0 + 1) as f32;
            !(o.x0 >= c.x0 && o.x1 <= c.x1 && o.y0 >= c.y0 && o.y1 <= c.y1)
                && oh >= 0.5 * sp
                // (una «m» es más ancha: la «b» de «amb» se parece a un 6)
                && ow <= if *digit == Some(6) { 2.0 } else { 1.6 } * sp
                && o.y1 as f32 >= c.y0 as f32 - 0.3 * sp
                && o.y0 as f32 <= c.y1 as f32 + 0.3 * sp
                // una letra cubre la franja central de la cifra; un trozo de ligadura sólo roza su borde
                && o.y1 as f32 >= c.y0 as f32 + 0.3 * ch
                && o.y0 as f32 <= c.y1 as f32 - 0.3 * ch
                && ((o.x1 as f32 >= c.x0 as f32 - 0.5 * sp && o.x1 < c.x0) || (o.x0 as f32 <= c.x1 as f32 + 0.5 * sp && o.x0 > c.x1))
        });
        // (o una sílaba de la letra: a su lado, en el mismo renglón, hay una palabra entera con las letras unidas, o dos letras seguidas)
        let line = |a: (usize, usize), o: &Comp, reach: f32| {
            let (ow, oh) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32);
            let gap = (o.x0 as f32 - a.1 as f32).max(a.0 as f32 - o.x1 as f32);
            ow >= 0.4 * sp && (0.6 * sp..1.9 * sp).contains(&oh) && (0.0..reach * sp).contains(&gap) && o.y1.abs_diff(c.y1) as f32 <= 0.12 * sp && o.area as f32 >= 0.25 * ow * oh
        };
        let neighbour_text = neighbour_text || (cy < staves[si].top || cy > staves[si].bottom) && comps.iter().filter(|o| line((c.x0, c.x1), o, 0.75)).any(|o| {
            // (una ligadura corta también es ancha, pero en el centro está vacía por arriba o por abajo)
            let (third, high) = ((o.x1 - o.x0) / 3, (o.y1 - o.y0) / 3);
            let core = |ya: usize, yb: usize| (ya..=yb).any(|y| (o.x0 + third..=o.x1 - third).any(|x| bin[y * w + x] == 1));
            (o.x1 - o.x0 + 1) as f32 > 1.6 * sp && core(o.y0, o.y0 + high) && core(o.y1 - high, o.y1) || comps.iter().any(|q| (q.x0 > o.x1) == (o.x0 > c.x1) && (q.x1 < o.x0) == (o.x1 < c.x0) && line((o.x0, o.x1), q, 0.5))
        });
        // (o el número de un acorde, «Em6»: va arriba, pegado a la última de dos letras que se apoyan en el mismo renglón)
        let superscript = || {
            let letter = |o: &Comp| (0.5 * sp..=2.2 * sp).contains(&((o.y1 - o.y0 + 1) as f32)) && (0.3 * sp..=2.0 * sp).contains(&((o.x1 - o.x0 + 1) as f32));
            let left_of = |o: &Comp, x: usize| o.x1 < x && ((x - o.x1) as f32) < 0.45 * sp;
            comps.iter().filter(|o| letter(o) && left_of(o, c.x0) && o.y1 as f32 > c.y1 as f32 + 0.4 * sp && (o.y0 as f32) < c.y1 as f32 + 0.4 * sp).any(|o| {
                comps.iter().any(|p| letter(p) && left_of(p, o.x0) && p.y1.abs_diff(o.y1) as f32 <= 0.12 * sp)
            })
        };
        // (el «3» colgado del centro de una barra, con la letra de la canción pegada pero más abajo, sí es la cifra del grupo)
        let hung = || {
            let runs = runs_in(bin, w, cx as usize, c.y0.saturating_sub((1.6 * sp) as usize), c.y0.saturating_sub(1));
            let beam = runs.iter().any(|r| (0.35 * sp..0.8 * sp).contains(&((r.1 - r.0 + 1) as f32)) && {
                let y = (r.0 + r.1) / 2;
                let reach = (1.2 * sp) as usize;
                (c.x0.saturating_sub(reach)..c.x0).chain(c.x1..(c.x1 + reach).min(w)).all(|x| (y.saturating_sub(reach / 3)..y + reach / 3).any(|y| bin[y * w + x] == 1))
            });
            let mate = |a: f32, b: f32| notes.iter().any(|n| n.staff == si && n.dir == -1 && n.beams >= 1 && (a * sp..b * sp).contains(&(n.x - cx)));
            *digit == Some(3) && cy > staves[si].bottom && beam && mate(-0.2, 1.0) && mate(-5.0, -0.9) && mate(1.4, 6.0)
                && comps.iter().all(|o| {
                    let gap = (o.x0 as f32 - c.x1 as f32).max(c.x0 as f32 - o.x1 as f32);
                    !(0.0..0.5 * sp).contains(&gap) || o.y1 < c.y0 || o.y0 > c.y1 || ((o.y1 - o.y0 + 1) as f32) < 0.5 * sp || o.y1 as f32 > c.y1 as f32 + 0.7 * sp
                })
        };
        // (o una sílaba suelta tras el arquito que une dos vocales, «ta‿a»: el arquito va justo por debajo del renglón)
        let elided = comps.iter().any(|o| {
            let (ow, oh) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32);
            let gap = (o.x0 as f32 - c.x1 as f32).max(c.x0 as f32 - o.x1 as f32);
            cy > staves[si].bottom && (0.7 * sp..1.9 * sp).contains(&ow) && oh <= 0.4 * sp && gap.abs() <= 0.35 * sp && o.y1 >= c.y1 && o.y0 as f32 > c.y1 as f32 - 0.55 * sp && o.y0 as f32 <= c.y1 as f32 + 0.3 * sp
        });
        // (el arquito fino se queda en sus dos puntas: una bajo la vocal de antes, en el mismo renglón)
        let elided = elided || cy > staves[si].bottom && comps.iter().any(|p| {
            let gap = c.x0 as f32 - p.x1 as f32;
            (0.6 * sp..1.7 * sp).contains(&((p.y1 - p.y0 + 1) as f32)) && (0.6 * sp..1.8 * sp).contains(&gap) && c.y1.abs_diff(p.y1) as f32 <= 0.35 * sp
                && comps.iter().any(|o| o.x0 + 3 >= p.x1 && o.x0 as f32 <= p.x1 as f32 + 0.3 * sp && o.x1 < c.x0 && o.y0 >= p.y1 && o.y0 as f32 <= p.y1 as f32 + 0.35 * sp && ((o.y1 - o.y0) as f32) < 0.35 * sp)
        });
        if (neighbour_text || elided || superscript()) && bracket.is_none() && !hung() {
            continue;
        }
        // dosillos y cuatrillos (los de un compás compuesto) sólo con su corchete: sin él, un 2 o un 4 es casi siempre una digitación
        let bracketed = || bracket.and_then(|_| [bin, clean].iter().find_map(|img| italic_digit(img, w, c).filter(|d| matches!(d, 2 | 4 | 5 | 6))));
        // (o un «4» en cursiva centrado en cuatro negras que llenan ellas solas un compás de tres)
        let four_in_bar = || {
            let s = &staves[si];
            if bracket.is_some() || cy > s.top && cy < s.bottom || ![bin, clean].iter().any(|img| italic_digit(img, w, c) == Some(4)) {
                return None;
            }
            let from = s.barlines.iter().copied().filter(|&b| b < cx).fold(s.x0, f32::max);
            let to = s.barlines.iter().copied().filter(|&b| b > cx).fold(s.x1, f32::min);
            let inside = |x: f32| x > from && x < to;
            let mut own: Vec<&Note> = notes.iter().filter(|n| n.staff == si && inside(n.x)).collect();
            own.sort_by(|a, b| a.x.total_cmp(&b.x));
            let quarters = own.iter().all(|n| n.stem && !n.hollow && n.beams == 0 && n.dots == 0) && !rests.iter().any(|r| r.staff == si && inside(r.x));
            own.dedup_by(|a, b| (a.x - b.x).abs() < 0.5 * sp);
            let centred = own.len() == 4 && ((own[0].x + own[3].x) / 2.0 - cx).abs() < 1.3 * sp;
            (quarters && centred && *usual.get_or_init(|| usual_sum(notes, staves)) == 3 * drawn_length(own[0])).then_some(4)
        };
        let Some(n) = digit.or_else(bracketed).or_else(four_in_bar) else { continue };
        let even = digit.is_none();
        let n = n as usize;
        // (el «3» que una línea atraviesa pudo leerse también como un silencio de corchea: va en el centro de tres notas
        // barradas iguales, junto a la de en medio)
        if n == 3 && rests.iter().any(|r| r.staff == si && (r.x - cx).abs() < 0.4 * sp && (r.y - cy).abs() < 0.4 * sp) {
            let mut near: Vec<&Note> = notes.iter().filter(|n| n.staff == si).collect();
            near.sort_by(|a, b| a.x.total_cmp(&b.x));
            let trio = |g: &[&Note]| {
                let mate = |n: &Note| n.beams >= 1 && n.beams == g[0].beams && n.dir == g[0].dir;
                g.iter().all(|n| mate(n)) && ((g[0].x + g[2].x) / 2.0 - cx).abs() < 0.8 * sp && (g[1].x - cx).abs() < 0.8 * sp && g[2].x - g[0].x > 2.0 * sp
            };
            if near.windows(3).any(trio) {
                rests.retain(|r| r.staff != si || (r.x - cx).abs() > 0.4 * sp || (r.y - cy).abs() > 0.4 * sp);
            }
        }
        // elementos del pentagrama ordenados por x (acordes agrupados)
        let mut items: Vec<(f32, Vec<usize>, Vec<usize>)> = Vec::new();
        let mut order: Vec<(f32, bool, usize)> = notes.iter().enumerate().filter(|(_, n)| n.staff == si).map(|(i, n)| (n.x, true, i)).collect();
        order.extend(rests.iter().enumerate().filter(|(_, r)| r.staff == si).map(|(i, r)| (r.x, false, i)));
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (x, is_note, i) in order {
            match items.last_mut() {
                Some(last) if (x - last.0).abs() < 0.5 * sp || is_note && last.1.iter().any(|&j| chord_mate(notes, j, i, sp)) => {
                    if is_note { last.1.push(i) } else { last.2.push(i) }
                }
                _ => items.push((x, if is_note { vec![i] } else { vec![] }, if is_note { vec![] } else { vec![i] })),
            }
        }
        if items.len() < n {
            continue;
        }
        // ventana de n elementos más centrada bajo la cifra; se prefieren las de figuras iguales
        // (un tresillo suele ser de notas del mismo valor) y sin barra de compás en medio
        let beams_of = |it: &(f32, Vec<usize>, Vec<usize>)| -> i32 {
            if let Some(&i) = it.1.first() { if notes[i].hollow { -1 } else { notes[i].beams as i32 } } else { -2 }
        };
        let bars = &staves[si].barlines;
        let mut best = (f32::MAX, 0usize, f32::MAX);
        for k in 0..=items.len() - n {
            let d = (cx - (items[k].0 + items[k + n - 1].0) / 2.0).abs();
            if d > 1.3 * sp {
                continue;
            }
            if bars.iter().any(|&b| b > items[k].0 && b < items[k + n - 1].0) {
                continue;
            }
            let b0 = beams_of(&items[k]);
            let same = (k..k + n).all(|j| beams_of(&items[j]) == b0);
            let score = d + if same { 0.0 } else { 0.8 * sp };
            if score < best.2 {
                best = (d, k, score);
            }
        }
        // ¿suman las figuras tres iguales (negra y corchea; corchea con puntillo, semicorchea y corchea)?
        let adds = |parts: f32, r: std::ops::Range<usize>| {
            let sum: f32 = items[r]
                .iter()
                .map(|it| match (it.1.first(), it.2.first()) {
                    // (a la vez que un silencio puede sonar una nota más larga de la otra voz)
                    (Some(&i), Some(&r)) => note_value(&notes[i]).min(rest_value(&rests[r])),
                    (Some(&i), _) => note_value(&notes[i]),
                    (_, Some(&i)) => rest_value(&rests[i]),
                    _ => 0.0,
                })
                .sum();
            let unit = (sum / parts).log2();
            (unit - unit.round()).abs() < 1e-3
        };
        let adds_three = |g: std::ops::Range<usize>| adds(3.0, g);
        let mut span = best.1..best.1 + n;
        // con corchete, el grupo es lo que abarca, aunque la cifra no quede centrada (corchea con puntillo, semicorchea y
        // corchea) o no sean tantas figuras como dice la cifra (blanca y negra)
        let mut found = best.0 <= 1.3 * sp;
        if let Some((bl, br, _)) = bracket {
            let inside: Vec<usize> = (0..items.len()).filter(|&k| items[k].0 > bl - 0.5 * sp && items[k].0 < br + 0.7 * sp).collect();
            // con otro número de figuras, tienen que sumar tres iguales
            // (o más: negra y cuatro corcheas, dos corcheas y dos negras...)
            if inside.len() == n || n == 3 && (2..=8).contains(&inside.len()) && adds_three(inside[0]..inside[0] + inside.len()) || n == 4 && (2..=6).contains(&inside.len()) && adds(4.0, inside[0]..inside[0] + inside.len()) {
                (span, found) = (inside[0]..inside[0] + inside.len(), true);
            } else {
                // (o sólo las de la voz de ese lado: la otra tiene a la vez sus notas largas y sus silencios)
                let dir = if notes.iter().filter(|q| q.staff == si && q.x > bl && q.x < br).all(|q| q.y > cy) { 1 } else { -1 };
                let mut own: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].staff == si && notes[i].dir == dir && notes[i].x > bl - 0.5 * sp && notes[i].x < br + 0.7 * sp).collect();
                own.sort_by(|&a, &b| notes[a].x.total_cmp(&notes[b].x));
                let columns = 1 + own.windows(2).filter(|p| notes[p[1]].x - notes[p[0]].x > 0.5 * sp).count();
                // (un cuatrillo con figuras distintas: las de esa voz suman cuatro iguales)
                let mixed = || {
                    let first = |k: usize| k == 0 || notes[own[k]].x - notes[own[k - 1]].x > 0.5 * sp;
                    let sum: f32 = (0..own.len()).filter(|&k| first(k)).map(|k| note_value(&notes[own[k]])).sum();
                    let unit = (sum / 4.0).log2();
                    n == 4 && (2..=6).contains(&columns) && (unit - unit.round()).abs() < 1e-3
                };
                if n >= 4 && !own.is_empty() && (columns == n && own.iter().all(|&i| note_value(&notes[i]) == note_value(&notes[own[0]])) || mixed()) {
                    own.into_iter().for_each(|i| notes[i].tuplet = n as u8);
                    continue;
                }
                if even {
                    continue;
                }
            }
        }
        // dos notas iguales de la misma barra bajo un corchete que empieza o acaba mucho antes que ellas: falta el silencio, tapado
        // por la otra voz
        if let (3, Some((bl, br, _))) = (n, bracket) {
            let dir = if notes.iter().filter(|q| q.staff == si && q.beams > 0 && q.x > bl + 1.5 * sp && q.x < br).all(|q| q.y > cy) { 1 } else { -1 };
            let own: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].staff == si && notes[i].dir == dir && notes[i].x > bl - 0.5 * sp && notes[i].x < br + 0.7 * sp).collect();
            let (first, last) = own.iter().map(|&i| notes[i].x).fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)));
            let step = last - first;
            let two = step > sp && own.iter().all(|&i| {
                let q = &notes[i];
                (q.x - first).min(last - q.x) <= 0.5 * sp && q.beams >= 1 && q.dots == 0 && q.tuplet == 0 && q.beams == notes[own[0]].beams
            });
            let (before, after) = (first - bl, br - last);
            // (la nota que falta puede ser la suya, con la plica hacia el otro lado)
            let third = || (0..notes.len()).any(|i| !own.contains(&i) && notes[i].staff == si && notes[i].x > bl - 0.5 * sp && notes[i].x < br + 0.7 * sp && !notes[i].hollow && notes[i].beams == notes[own[0]].beams);
            let silent = rests.iter().any(|r| r.staff == si && r.x > bl - 0.5 * sp && r.x < br + 0.7 * sp);
            let hole = |gap: f32, other: f32| (0.7 * step..=1.8 * step).contains(&gap) && gap >= 2.0 * sp && other <= 1.3 * sp;
            if two && !silent && !third() && (hole(before, after) || hole(after, before)) {
                own.into_iter().for_each(|i| notes[i].tuplet = 3);
                continue;
            }
        }
        // un «3» sin corchete justo en medio de una corchea y una negra, o de una negra y una corchea, cuando con la figura de al lado no
        // sale un tresillo
        if n == 3 && bracket.is_none() && !(found && adds_three(span.clone())) {
            let value = |k: usize| match (&items[k].1[..], &items[k].2[..]) {
                ([i, more @ ..], []) if more.iter().all(|&j| note_value(&notes[j]) == note_value(&notes[*i])) => note_value(&notes[*i]),
                ([], [r]) => rest_value(&rests[*r]),
                _ => 0.0,
            };
            let two = (0..items.len() - 1).find(|&k| {
                let (a, b) = (value(k), value(k + 1));
                (cx - (items[k].0 + items[k + 1].0) / 2.0).abs() <= 0.6 * sp
                    && a > 0.0 && b > 0.0 && (a == 2.0 * b || b == 2.0 * a) && a.max(b) <= 1.0
                    && !(items[k].1.is_empty() && items[k + 1].1.is_empty())
                    && !bars.iter().any(|&b| b > items[k].0 && b < items[k + 1].0)
            });
            if let Some(k) = two {
                (span, found) = (k..k + 2, true);
            }
        }
        // un seisillo de corchea y cuatro semicorcheas son cinco notas: las que une la barra, y no la de al lado
        if n == 6 && bracket.is_none() && found {
            let beamed = |k: usize| items[k].2.is_empty() && beams_of(&items[k]) >= 1;
            let mut own = span.clone();
            while !own.is_empty() && !beamed(own.start) { own.start += 1; }
            while !own.is_empty() && !beamed(own.end - 1) { own.end -= 1; }
            let value = |k: usize| items[k].1.first().map_or(0.0, |&i| note_value(&notes[i]));
            let least = own.clone().map(value).fold(f32::MAX, f32::min);
            if (4..6).contains(&own.len()) && own.clone().all(beamed) && (own.clone().map(value).sum::<f32>() - 6.0 * least).abs() < 1e-3 {
                span = own;
            }
        }
        // con dos voces, la cifra es de la que tiene las plicas hacia su lado; la otra sólo es también tresillo si dura lo mismo
        if n == 3 {
            let y = {
                let ys: Vec<f32> = items[span.clone()].iter().flat_map(|it| &it.1).map(|&i| notes[i].y).collect();
                ys.iter().sum::<f32>() / ys.len().max(1) as f32
            };
            if let Some(own) = voice_triplet(notes, rests, si, cx, if cy < y { 1 } else { -1 }, bracket.map(|b| (b.0, b.1)), bars, sp) {
                own.iter().for_each(|&i| notes[i].tuplet = 3);
                continue;
            }
        }
        if !found {
            continue;
        }
        // un «3» suelto, lejos del pentagrama y sobre figuras que no suman un tresillo es un número (de movimiento, de compás)
        let away = (staves[si].top - cy).max(cy - staves[si].bottom);
        if n == 3 && bracket.is_none() && away > 3.0 * sp && !adds_three(span.clone()) {
            continue;
        }
        // (una nota sola entre dos silencios lleva corchete: sin él, la cifra es del grupo del pentagrama de al lado)
        if n == 3 && bracket.is_none() && items[span.clone()].iter().filter(|it| !it.1.is_empty()).count() < 2 {
            continue;
        }
        let ys: Vec<f32> = items[span.clone()].iter().flat_map(|it| &it.1).map(|&i| notes[i].y).collect();
        let up = if cy < ys.iter().sum::<f32>() / ys.len().max(1) as f32 { 1 } else { -1 };
        // (las figuras de la voz de ese lado: una nota de la otra, mucho más larga, no es de un tresillo de dos o tres notas cortas)
        let own: Vec<f32> = items[span.clone()].iter().flat_map(|it| &it.1).filter(|&&i| notes[i].dir == up).map(|&i| note_value(&notes[i])).collect();
        let least = own.iter().copied().fold(f32::MAX, f32::min);
        for it in &items[span] {
            let rest = it.2.iter().map(|&i| rest_value(&rests[i])).fold(f32::MAX, f32::min);
            for &i in &it.1 {
                // (la nota de la otra voz que cae en la misma columna, con otra figura, no es del grupo)
                let other = n != 3 && notes[i].dir == -up && it.1.iter().any(|&j| notes[j].dir == up && note_value(&notes[j]) != note_value(&notes[i]));
                let long = n == 3 && notes[i].dir == -up && own.len() >= 2 && note_value(&notes[i]) >= 3.9 * least;
                if !other && !long && (n != 3 || note_value(&notes[i]) < 1.9 * rest) {
                    notes[i].tuplet = n as u8;
                }
            }
            for &i in &it.2 {
                rests[i].tuplet = n as u8;
            }
        }
    }
    if fingers.is_empty() {
        lone_dotted(&cands, staves, notes, rests);
    }
}

/// ¿Son dos notas del mismo acorde a distancia de segunda, una a cada lado de la plica? La de la derecha es la más alta.
fn chord_second(notes: &[Note], a: usize, b: usize, sp: f32) -> bool {
    let (l, r) = if notes[a].x < notes[b].x { (&notes[a], &notes[b]) } else { (&notes[b], &notes[a]) };
    let same = |n: &Note| n.staff == l.staff && n.dir == l.dir && n.beams == l.beams && n.hollow == l.hollow;
    let touching = |dx: f32, most: f32| (0.85 * sp..=most * sp).contains(&dx);
    // (en una carrera de notas pegadas sigue otra igual de cerca, por un lado o por el otro)
    let run = || notes.iter().any(|n| same(n) && (touching(n.x - r.x, 1.7) || touching(l.x - n.x, 1.7)));
    l.dir != 0 && same(r) && r.step == l.step + 1 && touching(r.x - l.x, 1.3) && !run()
}

/// ¿Es `i` del acorde de `j`, la cabeza apartada a la izquierda de la plica? Forman una segunda, o la forma otra cabeza de la
/// columna de `i` (en un acorde de tres o más notas).
fn chord_mate(notes: &[Note], j: usize, i: usize, sp: f32) -> bool {
    let n = &notes[i];
    let column = |m: &Note| m.staff == n.staff && m.dir == n.dir && m.beams == n.beams && m.hollow == n.hollow && (m.x - n.x).abs() < 0.3 * sp;
    chord_second(notes, j, i, sp) || (0.85 * sp..=1.3 * sp).contains(&(n.x - notes[j].x)) && (0..notes.len()).any(|k| k != i && column(&notes[k]) && chord_second(notes, j, k, sp))
}

/// Notas del tresillo de la voz de plicas `dir` que tiene la cifra (en `cx`) cuando a la vez suena otra voz con otro ritmo.
/// `None` si no hay otra voz o las dos hacen el mismo grupo: entonces la cifra vale para todo lo que tiene debajo.
fn voice_triplet(notes: &[Note], rests: &[Rest], si: usize, cx: f32, dir: i8, bracket: Option<(f32, f32)>, bars: &[f32], sp: f32) -> Option<Vec<usize>> {
    let chords = |d: i8| -> Vec<(f32, Vec<usize>)> {
        let mut own: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].staff == si && notes[i].dir == d).collect();
        own.sort_by(|&a, &b| notes[a].x.total_cmp(&notes[b].x));
        let mut out: Vec<(f32, Vec<usize>)> = Vec::new();
        for i in own {
            match out.last_mut() {
                Some(c) if notes[i].x - c.0 < 0.5 * sp || c.1.iter().any(|&j| chord_mate(notes, j, i, sp)) => c.1.push(i),
                _ => out.push((notes[i].x, vec![i])),
            }
        }
        out
    };
    let own = chords(dir);
    let silent = |a: f32, b: f32| !rests.iter().any(|r| r.staff == si && r.x > a && r.x < b);
    let equal = own
        .windows(3)
        .filter(|g| {
            let (a, b) = (g[0].0, g[2].0);
            let centred = match bracket {
                Some((l, r)) => a > l - 0.5 * sp && b < r + 0.7 * sp && a < l + 1.5 * sp && b > r - 1.8 * sp,
                None => (cx - (a + b) / 2.0).abs() <= 0.9 * sp,
            };
            let value = |c: &(f32, Vec<usize>)| note_value(&notes[c.1[0]]);
            centred
                && value(&g[0]) == value(&g[1])
                && value(&g[1]) == value(&g[2])
                && !bars.iter().any(|&x| x > a && x < b)
                && silent(a, b)
        })
        .min_by(|p, q| (cx - (p[0].0 + p[2].0) / 2.0).abs().total_cmp(&(cx - (q[0].0 + q[2].0) / 2.0).abs()));
    // (o, con corchete, las figuras de esa voz que abarca, si suman tres iguales: corchea y negra)
    let uneven = || {
        let (l, r) = bracket?;
        let from = own.partition_point(|c| c.0 <= l - 0.5 * sp);
        let g = &own[from..own.partition_point(|c| c.0 < r + 0.7 * sp).max(from)];
        let unit = (g.iter().map(|c| note_value(&notes[c.1[0]])).sum::<f32>() / 3.0).log2();
        ((2..=6).contains(&g.len()) && (unit - unit.round()).abs() < 1e-3 && silent(l - 0.5 * sp, r + 0.7 * sp)).then_some(g)
    };
    let group = match equal {
        Some(g) => g,
        None => uneven()?,
    };
    let (a, b) = (group[0].0 - sp, group[group.len() - 1].0 + sp);
    let value = |c: &(f32, Vec<usize>)| note_value(&notes[c.1[0]]);
    let other: Vec<(f32, Vec<usize>)> = chords(-dir).into_iter().filter(|c| c.0 > a && c.0 < b).collect();
    let whole: f32 = group.iter().map(value).sum();
    // las dos voces van a la vez, nota contra nota: el tresillo es de las dos (aunque sus cabezas no queden en la misma columna)
    if other.len() == group.len() && other.iter().zip(group).all(|(o, g)| value(o) == value(g)) {
        return Some(group.iter().chain(&other).flat_map(|c| c.1.clone()).collect());
    }
    if other.is_empty() || (other.iter().map(value).sum::<f32>() - whole).abs() < 1e-3 {
        return None;
    }
    Some(group.iter().flat_map(|c| c.1.clone()).collect())
}

/// Un acorde, una nota suelta o un silencio de una voz de un compás.
#[derive(Clone)]
struct Slot {
    x: f32,
    /// duración escrita, ya con el grupo especial que tenga marcado
    value: f32,
    tuplet: u8,
    notes: Vec<usize>,
    rests: Vec<usize>,
    /// barrada con la figura anterior
    joined: bool,
}

/// Las cifras del 2 al 9 en cursiva (tres tipos de letra), en 14 filas de 10 bits: así van impresas las de los grupos.
#[rustfmt::skip]
const DIGITS: [(u8, [u16; 14]); 31] = [
    (2, [0x07c, 0x043, 0x003, 0x003, 0x003, 0x002, 0x006, 0x00c, 0x008, 0x030, 0x040, 0x080, 0x3fc, 0x3fe]),
    (3, [0x07c, 0x043, 0x083, 0x003, 0x003, 0x006, 0x038, 0x00c, 0x006, 0x002, 0x002, 0x206, 0x204, 0x3f8]),
    (4, [0x003, 0x006, 0x00e, 0x016, 0x036, 0x026, 0x046, 0x084, 0x104, 0x3ff, 0x3ff, 0x00c, 0x008, 0x008]),
    (5, [0x07f, 0x0fe, 0x080, 0x080, 0x080, 0x080, 0x0fc, 0x006, 0x006, 0x002, 0x006, 0x206, 0x20c, 0x3f8]),
    (6, [0x01f, 0x061, 0x0c1, 0x180, 0x180, 0x100, 0x3fc, 0x306, 0x306, 0x306, 0x306, 0x306, 0x18c, 0x0f8]),
    (7, [0x1ff, 0x1fe, 0x102, 0x004, 0x00c, 0x008, 0x010, 0x030, 0x020, 0x040, 0x0c0, 0x080, 0x100, 0x300]),
    (8, [0x03e, 0x043, 0x0c3, 0x0c3, 0x0c3, 0x0c6, 0x07c, 0x086, 0x106, 0x306, 0x306, 0x306, 0x30c, 0x0f8]),
    (9, [0x07c, 0x0c6, 0x183, 0x183, 0x183, 0x183, 0x183, 0x0ff, 0x003, 0x006, 0x006, 0x20c, 0x218, 0x3f0]),
    (2, [0x03c, 0x046, 0x083, 0x0c3, 0x0e3, 0x047, 0x006, 0x00c, 0x018, 0x020, 0x042, 0x082, 0x1fc, 0x3fc]),
    (3, [0x03c, 0x043, 0x0c3, 0x0e3, 0x003, 0x006, 0x03c, 0x00c, 0x006, 0x106, 0x386, 0x30e, 0x30c, 0x1f0]),
    (4, [0x001, 0x003, 0x006, 0x00e, 0x016, 0x026, 0x044, 0x08c, 0x10c, 0x3ff, 0x01c, 0x018, 0x018, 0x07e]),
    (5, [0x033, 0x07e, 0x040, 0x040, 0x000, 0x0f8, 0x08c, 0x186, 0x006, 0x006, 0x386, 0x30c, 0x318, 0x1f0]),
    (6, [0x01e, 0x023, 0x043, 0x0c3, 0x180, 0x190, 0x3fc, 0x386, 0x306, 0x306, 0x306, 0x30c, 0x10c, 0x0f0]),
    (7, [0x0ff, 0x1fe, 0x102, 0x204, 0x008, 0x008, 0x010, 0x030, 0x060, 0x060, 0x0c0, 0x0c0, 0x1c0, 0x180]),
    (8, [0x03c, 0x063, 0x041, 0x0c1, 0x0c3, 0x0e6, 0x07c, 0x0fc, 0x18e, 0x306, 0x306, 0x306, 0x30c, 0x0f8]),
    (9, [0x03c, 0x066, 0x0c3, 0x083, 0x183, 0x183, 0x187, 0x0ef, 0x076, 0x006, 0x10c, 0x38c, 0x318, 0x1e0]),
    (2, [0x03c, 0x04e, 0x0c7, 0x0c7, 0x0e7, 0x0e7, 0x00e, 0x01c, 0x038, 0x060, 0x0c2, 0x1fe, 0x1fc, 0x3fc]),
    (3, [0x03c, 0x046, 0x0e7, 0x0e7, 0x047, 0x00e, 0x078, 0x00c, 0x00e, 0x18e, 0x38e, 0x38e, 0x31c, 0x0f0]),
    (4, [0x003, 0x007, 0x00e, 0x01e, 0x03e, 0x06e, 0x04c, 0x09c, 0x11c, 0x3ff, 0x03c, 0x018, 0x038, 0x0fe]),
    (5, [0x073, 0x07f, 0x07e, 0x040, 0x080, 0x0f8, 0x09c, 0x10e, 0x00e, 0x18e, 0x38e, 0x39c, 0x318, 0x1f0]),
    (6, [0x01e, 0x077, 0x0e7, 0x0c7, 0x1c0, 0x1d8, 0x3fc, 0x3ce, 0x38e, 0x38e, 0x38e, 0x38c, 0x19c, 0x0f0]),
    (7, [0x0ff, 0x1ff, 0x1fe, 0x104, 0x20c, 0x008, 0x018, 0x030, 0x030, 0x070, 0x0e0, 0x0e0, 0x0e0, 0x0c0]),
    (8, [0x03c, 0x067, 0x0c3, 0x0c3, 0x0e3, 0x0f6, 0x07c, 0x0fe, 0x19e, 0x30e, 0x306, 0x306, 0x38c, 0x0f8]),
    (9, [0x03c, 0x066, 0x0e7, 0x1c7, 0x1c7, 0x1c7, 0x1c7, 0x0ff, 0x06e, 0x00e, 0x18c, 0x39c, 0x3b8, 0x1e0]),
    // el «3» de techo plano de Harmony Assistant
    (3, [0x0c3, 0x0ff, 0x1fe, 0x186, 0x00c, 0x008, 0x010, 0x0d8, 0x1cc, 0x3cc, 0x3cc, 0x39c, 0x318, 0x1f0]),
    // el «5» y el «6» muy negros de MuseScore
    (5, [0x03f, 0x03f, 0x03e, 0x060, 0x078, 0x07c, 0x03e, 0x01e, 0x00e, 0x00e, 0x00e, 0x00c, 0x388, 0x1f0]),
    (6, [0x01c, 0x023, 0x067, 0x0c7, 0x0c7, 0x1c0, 0x1dc, 0x3fe, 0x3c7, 0x387, 0x386, 0x38e, 0x18c, 0x0f8]),
    // (la Times en cursiva de los grupos de MuseScore, pequeña)
    (3, [0x01e, 0x03f, 0x023, 0x003, 0x007, 0x01e, 0x07c, 0x01e, 0x00e, 0x00e, 0x00e, 0x00e, 0x38c, 0x3f8]),
    (6, [0x003, 0x00c, 0x038, 0x070, 0x0e0, 0x0fe, 0x1c7, 0x183, 0x381, 0x303, 0x303, 0x303, 0x107, 0x1de]),
    (6, [0x001, 0x004, 0x000, 0x060, 0x060, 0x0fc, 0x1ce, 0x186, 0x186, 0x386, 0x386, 0x186, 0x18c, 0x028]),
    (6, [0x001, 0x00e, 0x038, 0x070, 0x0e0, 0x1f8, 0x38e, 0x386, 0x307, 0x306, 0x30e, 0x30e, 0x108, 0x160]),
];

/// ¿Es un «3» recto, y no en cursiva? En cursiva, la barriga de arriba queda más a la derecha que la de abajo.
fn upright(img: &[u8], w: usize, c: &Comp) -> bool {
    let rows = digit_rows(img, w, c);
    let edge = |r: std::ops::Range<usize>| rows[r].iter().map(|v| v.trailing_zeros()).min().unwrap_or(0);
    edge(8..13) <= edge(1..6)
}

/// ¿Es un «3» en cursiva sin duda? Cerca de uno de los dibujos del 3 y lejos de las demás cifras.
fn clear_three(img: &[u8], w: usize, c: &Comp) -> bool {
    let rows = digit_rows(img, w, c);
    let nearest = |three: bool| DIGITS.iter().filter(|(d, _)| (*d == 3) == three).map(|(_, t)| grid_gap(t, &rows)).min().unwrap_or(u32::MAX);
    let own = nearest(true);
    own <= 26 && nearest(false) >= own + 12
}

/// Un «5» o un «6» en cursiva sin duda, igual que en `clear_three`.
fn clear_five_six(img: &[u8], w: usize, c: &Comp) -> Option<u8> {
    let rows = digit_rows(img, w, c);
    let nearest = |keep: &dyn Fn(u8) -> bool| DIGITS.iter().filter(|(d, _)| keep(*d)).map(|(_, t)| grid_gap(t, &rows)).min().unwrap_or(u32::MAX);
    [5, 6].into_iter().find(|&d| {
        let own = nearest(&|q| q == d);
        let other = nearest(&|q| q != d);
        // (el 6 de trazo fino pierde algún píxel al binarizar, pero sigue muy lejos de las demás)
        own <= 18 && other >= own + 8 || d == 6 && own <= 26 && other >= own + 14
    })
}

fn grid_gap(a: &[u16; 14], b: &[u16; 14]) -> u32 {
    a.iter().zip(b).map(|(a, b)| (a ^ b).count_ones()).sum()
}

/// Cifra que más se parece al dibujo de la caja, si se parece lo bastante.
fn italic_digit(img: &[u8], w: usize, c: &Comp) -> Option<u8> {
    italic_digit_within(img, w, c, 38)
}

fn italic_digit_within(img: &[u8], w: usize, c: &Comp, max: u32) -> Option<u8> {
    let rows = digit_rows(img, w, c);
    DIGITS.iter().map(|(d, t)| (grid_gap(t, &rows), *d)).min().filter(|&(n, _)| n <= max).map(|(_, d)| d)
}

/// Rejilla de 14 filas por 10 columnas de una cifra.
fn digit_rows(img: &[u8], w: usize, c: &Comp) -> [u16; 14] {
    let (cw, ch) = (c.x1 - c.x0 + 1, c.y1 - c.y0 + 1);
    let mut rows = [0u16; 14];
    for (r, row) in rows.iter_mut().enumerate() {
        let (ya, yb) = (c.y0 + r * ch / 14, c.y0 + ((r + 1) * ch / 14).max(r * ch / 14 + 1));
        for q in 0..10 {
            let (xa, xb) = (c.x0 + q * cw / 10, c.x0 + ((q + 1) * cw / 10).max(q * cw / 10 + 1));
            let ink = (ya..yb).flat_map(|y| (xa..xb).map(move |x| (x, y))).filter(|&(x, y)| img[y * w + x] == 1).count();
            *row = *row * 2 + (2 * ink >= (yb - ya) * (xb - xa)) as u16;
        }
    }
    rows
}

/// Grupos de 2 a 5, de 7 y de 9 notas unidas por una barra, con su cifra al otro lado de la barra, en el centro. Una cifra
/// suelta también puede ser una digitación o un número de compás: sólo vale si es justo el número de notas que une la barra.
fn beamed_groups(comps: &[Comp], clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &[Rest]) {
    let mut hits: Vec<(Vec<usize>, u8)> = Vec::new();
    for ((si, _, _), slots) in bar_slots(bin, w, h, staves, notes, rests) {
        let sp = staves[si].sp;
        // la cifra centrada sobre unas figuras que comparten barra
        let digit = |group: &[Slot]| -> Option<u8> {
            // puntas de las plicas de los extremos
            let tip = |s: &Slot| {
                let i = s.notes.iter().copied().find(|&i| notes[i].dir != 0 && notes[i].beams >= 1)?;
                let (x, ya, yb) = voice_stem(bin, w, h, &notes[i], sp)?;
                Some((x as f32, if notes[i].dir > 0 { ya } else { yb } as f32, notes[i].dir > 0))
            };
            let (first, last) = (group.first()?, group.last()?);
            let (l, r) = (tip(first)?, tip(last)?);
            if l.2 != r.2 {
                return None;
            }
            let (mid, edge) = ((l.0 + r.0) / 2.0, (l.1 + r.1) / 2.0);
            // la cifra, que puede salir en trozos, entre la barra y 4 espacios más allá
            let (ya, yb) = if l.2 { (edge - 4.0 * sp, edge) } else { (edge, edge + 4.0 * sp) };
            let parts: Vec<&Comp> = comps
                .iter()
                .filter(|c| {
                    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
                    c.x0 as f32 >= mid - 1.1 * sp && c.x1 as f32 <= mid + 1.1 * sp && c.y0 as f32 >= ya && c.y1 as f32 <= yb && cw <= 1.3 * sp && ch <= 1.7 * sp
                })
                .collect();
            let join = |f: Comp, c: &Comp| Comp { x0: f.x0.min(c.x0), y0: f.y0.min(c.y0), x1: f.x1.max(c.x1), y1: f.y1.max(c.y1), area: f.area + c.area, ..f };
            let read = |c: Comp| -> Option<(Comp, u8)> {
                let grown = regrow(clean, bin, w, &c, 1.8 * sp, &|_| false);
                let (c, img) = grown.map_or((c, clean), |g| (g, bin));
                let (cw, ch) = ((c.x1 - c.x0 + 1) as f32, (c.y1 - c.y0 + 1) as f32);
                // el centro del grupo está entre el de las plicas y el de las cabezas (la digitación va encima de una sola nota)
                let cx = (c.x0 + c.x1) as f32 / 2.0;
                let heads = (first.x + last.x) / 2.0;
                if cx < mid.min(heads) - 0.4 * sp || cx > mid.max(heads) + 0.4 * sp || !(0.7 * sp..=1.7 * sp).contains(&ch) || !(0.4..=1.1).contains(&(cw / ch)) {
                    return None;
                }
                // (si es justo el número de notas del grupo, y las de un tresillo son iguales, basta con que se parezca algo menos)
                let d = italic_digit(img, w, &c).or_else(|| italic_digit_within(img, w, &c, 46).filter(|&d| d as usize == group.len() && (d >= 4 || group.iter().all(|s| s.value == first.value))))?;
                // (una corchea y dos semicorcheas también son un dosillo)
                let pair_and_one = group.len() == 3 && (first.value - 2.0 * last.value).abs() < 1e-3 && group[1].value == last.value;
                // (un 2 suelto, sin corchete, es raro, y a la «P» de «Ped.», más alta, se le parece)
                if d == 2 && italic_digit_within(img, w, &c, if group.len() == 2 && ch >= 1.2 * sp { 42 } else if pair_and_one && (1.2 * sp..=1.5 * sp).contains(&ch) { 36 } else { 26 }) != Some(2) && tuplet_bracket(bin, w, &c, sp).is_none() {
                    return None;
                }
                Some((c, d))
            };
            // todos los trozos juntos o, si encima asoma el pie de un texto, el mayor o el más pegado a la barra
            let whole = parts.iter().fold(None, |f: Option<Comp>, c| Some(f.map_or(**c, |f| join(f, c))));
            // (con un adorno delante, LilyPond centra la cifra contándolo a él: queda más a la izquierda, y tiene que verse clara)
            let shifted = || {
                let heads = (first.x + last.x) / 2.0;
                let spot = |c: &&Comp| {
                    let (cw, ch, cx) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp, (c.x0 + c.x1) as f32 / 2.0);
                    (0.4..=1.3).contains(&cw) && (0.7..=1.7).contains(&ch) && c.y0 as f32 >= ya && c.y1 as f32 <= yb && cx < mid.min(heads) && cx > mid.min(heads) - 0.9 * sp
                };
                let n = group.len();
                (n >= 4).then_some(())?;
                // (un «3» al que el borrado de líneas le quita un trazo se parece a un 4: se mira también en la página sin borrar)
                let alike = |c: &&Comp| [clean, bin].iter().all(|img| italic_digit_within(img, w, c, 46) == Some(n as u8)) && !clear_three(bin, w, c);
                comps.iter().filter(spot).find(alike).map(|c| (*c, n as u8))
            };
            let (c, d) = whole.and_then(read).or_else(|| read(**parts.iter().max_by_key(|c| c.area)?)).or_else(|| read(**parts.iter().max_by_key(|c| if l.2 { c.y1 } else { h - c.y0 })?)).or_else(shifted)?;
            // (lejos de la barra, sólo si lleva corchete: allí empieza la letra de la canción)
            // (con la barra inclinada, la cifra guarda la distancia desde la plica más larga)
            // (o si es sin duda el número de notas de un grupo de cuatro o más: con notas graves o un adorno delante queda más alta)
            let sure = || d >= 4 && d as usize == group.len() && [clean, bin].iter().any(|img| italic_digit_within(img, w, &c, 30) == Some(d));
            let far = 3.0 * sp + if d as usize == group.len() { ((l.1 - r.1).abs() / 2.0).min(0.6 * sp) } else { 0.0 };
            if (if l.2 { edge - c.y0 as f32 } else { c.y1 as f32 - edge }) > far && !sure() && tuplet_bracket(bin, w, &c, sp).is_none() {
                return None;
            }
            let ch = (c.y1 - c.y0 + 1) as f32;
            // con otra letra o cifra al lado es texto: un tempo («= 120»), un título, la letra de la canción. Si es justo el
            // número de notas de un grupo largo, sólo si va pegada («D.S. al Coda» puede acabar cerca del «7»)
            let reach = if d >= 4 && d as usize == group.len() { 0.4 } else { 1.3 };
            // (la «s» de «sf» se parece a un 3, y la «f», en cursiva y más alta, se le echa encima)
            let slanted = |o: &Comp| {
                (d == 3 || d == 8) && o.x0 > c.x0 + (c.x1 - c.x0) / 4 && o.x0 <= c.x1 && o.x1 as f32 > c.x1 as f32 + 0.4 * sp && o.y0 < c.y0 && o.y1 > c.y1
            };
            let text = comps.iter().any(|o| {
                let (ow, oh) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32);
                let gap = (o.x0 as f32 - c.x1 as f32).max(c.x0 as f32 - o.x1 as f32);
                // (los dos trazos finos del corchete, a los lados de la cifra, no son texto)
                slanted(o) || o.area as f32 >= 0.22 * ow * oh && gap > 0.0 && gap <= reach * sp && (0.4 * sp..=2.5 * sp).contains(&oh) && ow <= 2.0 * sp && o.y1 as f32 >= c.y0 as f32 + 0.4 * ch && o.y0 as f32 <= c.y1 as f32 - 0.4 * ch
            });
            // (el número de cuerda de la guitarra va metido en un círculo)
            let circle = comps.iter().any(|o| {
                let (ow, oh) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32);
                o.x0 < c.x0 && o.x1 > c.x1 && o.y0 < c.y0 && o.y1 > c.y1 && ow.max(oh) <= 3.2 * sp && ow.min(oh) >= 0.85 * ow.max(oh)
            });
            // (un «3» recto con otra cifra igual de alta encima de una de las otras notas: son dedos)
            let finger = |o: &Comp| {
                let (ow, oh, ox) = ((o.x1 - o.x0 + 1) as f32, (o.y1 - o.y0 + 1) as f32, (o.x0 + o.x1) as f32 / 2.0);
                (0.35 * sp..1.1 * sp).contains(&ow) && (oh / ch - 1.0).abs() < 0.16
                    && ((o.y0 + o.y1) as f32 - (c.y0 + c.y1) as f32).abs() < 4.0 * sp
                    && (ox - first.x).abs().min((ox - last.x).abs()) < 0.5 * sp
            };
            let fingers = || d == 3 && upright(bin, w, &c) && tuplet_bracket(bin, w, &c, sp).is_none() && comps.iter().any(|o| finger(o));
            if text || circle || fingers() { None } else { Some(d) }
        };
        let all = |g: &[Slot]| g.iter().flat_map(|s| s.notes.iter().copied()).collect::<Vec<usize>>();
        let mut a = 0;
        while a < slots.len() {
            let b = (a + 1..slots.len()).find(|&k| !slots[k].joined).unwrap_or(slots.len());
            let group = &slots[a..b];
            a = b;
            let n = group.len();
            // dos grupos iguales bajo la misma barra, cada uno con su cifra
            if matches!(n, 8 | 10 | 14) && group.iter().all(|s| s.tuplet == 0) {
                let half = n / 2;
                if group.chunks(half).all(|g| digit(g) == Some(half as u8)) {
                    hits.push((all(group), half as u8));
                    continue;
                }
            }
            // tres iguales que comparten además la segunda barra, seguidas o precedidas de otra más larga: la cifra va en el centro de las tres
            if (4..=8).contains(&n) && group.iter().all(|s| s.tuplet == 0) {
                let v = |s: &Slot| s.notes.first().map_or(0.0, |&i| note_value(&notes[i]));
                let threes: Vec<&[Slot]> = group.chunk_by(|a, b| v(a) == v(b)).collect();
                let runs: Vec<&[Slot]> = threes
                    .iter()
                    .enumerate()
                    .filter(|&(k, g)| g.len() == 3 && [k.checked_sub(1), Some(k + 1)].iter().flatten().filter_map(|&q| threes.get(q)).all(|o| v(&o[0]) >= 2.0 * v(&g[0])))
                    .map(|(_, g)| *g)
                    .filter(|g| digit(g) == Some(3))
                    .collect();
                if !runs.is_empty() {
                    hits.extend(runs.iter().map(|g| (all(g), 3)));
                    continue;
                }
            }
            // quince iguales en el tiempo de doce («15»): es lo mismo que cinco en el de cuatro
            if n == 15 && group.iter().all(|s| s.tuplet == 0 && s.value == group[0].value) && fifteen(comps, clean, w, (group[0].x + group[14].x) / 2.0, &staves[si], group.iter().flat_map(|s| &s.notes).map(|&i| notes[i].y)) {
                hits.push((all(group), 5));
                continue;
            }
            if !matches!(n, 2..=9) {
                continue;
            }
            let written = |s: &Slot| s.notes.first().map_or(0.0, |&i| note_value(&notes[i]));
            let equal = group.iter().all(|s| written(s) == written(&group[0]));
            // (un «3» que cruza una ligadura, en el centro de tres notas)
            let cut_three = |three: &[Slot]| {
                let ends = [&three[0], &three[2]].map(|s| s.notes.iter().find_map(|&i| voice_stem(bin, w, h, &notes[i], sp).map(|t| (t.0 as f32, if notes[i].dir > 0 { t.1 } else { t.2 } as f32, notes[i].dir))));
                let [Some(l), Some(r)] = ends else { return false };
                l.2 == r.2 && l.2 != 0 && crossed_three(comps, clean, w, h, ((l.0 + r.0) / 2.0, (l.1 + r.1) / 2.0), l.2 > 0, sp)
            };
            if matches!(n, 6 | 9) && equal && group.iter().all(|s| matches!(s.tuplet, 0 | 3)) && group.iter().any(|s| s.tuplet == 3) {
                let bare = group.chunks(3).filter(|c| c.iter().all(|s| s.tuplet == 0)).collect::<Vec<_>>();
                let cut: Vec<usize> = bare.into_iter().filter(|c| cut_three(c)).flat_map(|c| all(c)).collect();
                if !cut.is_empty() {
                    hits.push((cut, 3));
                    continue;
                }
            }
            if group.iter().any(|s| s.tuplet != 0) {
                // la cifra se leyó como un «3» de tres de las notas, pero va en el centro de todas: un «3» para seis iguales
                // (dos tresillos seguidos), o un «4» o un «5» que cruza una línea
                // (o de dos corcheas y dos semicorcheas, que suman tres iguales)
                let thirds = (group.iter().map(written).sum::<f32>() / 3.0).log2();
                if !equal && (4..=6).contains(&n) && (thirds - thirds.round()).abs() < 1e-3 && group.iter().all(|s| matches!(s.tuplet, 0 | 3)) && group.iter().any(|s| s.tuplet == 0) && digit(group) == Some(3) {
                    hits.push((all(group), 3));
                    continue;
                }
                if equal && group.iter().all(|s| matches!(s.tuplet, 0 | 3)) && group.iter().any(|s| s.tuplet == 0) {
                    match (n, digit(group)) {
                        (3 | 6, Some(3)) => hits.push((all(group), 3)),
                        (4 | 5, Some(d)) if d as usize == n => hits.push((all(group), d)),
                        _ => {}
                    }
                }
                continue;
            }
            // (la de un grupo de 5, 6 o 7 iguales también puede ir por el lado de las cabezas)
            let under = || {
                let sp = staves[si].sp;
                let mid = (group[0].x + group[n - 1].x) / 2.0;
                let ns = || group.iter().flat_map(|s| &s.notes).map(|&i| &notes[i]);
                let dir = ns().next().map_or(0, |n| n.dir);
                if !(5..=7).contains(&n) || !equal || dir == 0 || !ns().all(|n| n.dir == dir) {
                    return None;
                }
                let edge = if dir > 0 { ns().map(|n| n.y).fold(f32::MIN, f32::max) } else { ns().map(|n| n.y).fold(f32::MAX, f32::min) };
                // (o más lejos, pasadas las barras de la otra voz, que usa las mismas cabezas: junto al pentagrama)
                let level = |cy: f32, from: f32| {
                    let off = (cy - edge) * dir as f32 / sp;
                    (from..5.0 + 1.0 - from).contains(&off) || (5.0..9.0).contains(&off) && (staves[si].top - cy).max(cy - staves[si].bottom) < 3.0 * sp
                };
                let read = |c: &&Comp| {
                    let (cw, ch) = ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
                    let (cx, cy) = ((c.x0 + c.x1) as f32 / 2.0, (c.y0 + c.y1) as f32 / 2.0);
                    (cx - mid).abs() < 0.5 * sp && level(cy, 1.0) && (cy < staves[si].top || cy > staves[si].bottom) && (0.5..=1.3).contains(&cw) && (0.9..=1.7).contains(&ch)
                        && [clean, bin].iter().any(|img| italic_digit(img, w, c) == Some(n as u8))
                };
                let beside = |c: &Comp| {
                    comps.iter().any(|o| {
                        let (oh, gap) = ((o.y1 - o.y0 + 1) as f32 / sp, (o.x0 as f32 - c.x1 as f32).max(c.x0 as f32 - o.x1 as f32) / sp);
                        (0.4..3.0).contains(&oh) && ((o.x1 - o.x0 + 1) as f32) < 3.0 * sp && gap > 0.0 && gap < 1.3 && o.y1 >= c.y0 && o.y0 <= c.y1
                    })
                };
                // (puede salir en dos trozos)
                let mut parts = comps.iter().filter(|c| {
                    c.x0 as f32 > mid - 1.1 * sp && (c.x1 as f32) < mid + 1.1 * sp && level((c.y0 + c.y1) as f32 / 2.0, 0.8) && ((c.y1 - c.y0 + 1) as f32) < 1.7 * sp
                });
                let first = *parts.next()?;
                let whole = parts.fold(first, |f, c| Comp { x0: f.x0.min(c.x0), y0: f.y0.min(c.y0), x1: f.x1.max(c.x1), y1: f.y1.max(c.y1), area: f.area + c.area, ..f });
                let found = [whole].iter().chain(comps).filter(read).any(|c| !beside(c));
                found.then_some(n as u8)
            };
            let crossed = || (n == 3 && equal && cut_three(group)).then_some(3);
            let Some(d) = digit(group).or_else(under).or_else(crossed) else { continue };
            // con otro número de notas, un dosillo o un cuatrillo tienen que sumar tantas iguales (dos semicorcheas y corchea)
            let unit = (group.iter().map(|s| s.value).sum::<f32>() / d as f32).log2();
            let split = matches!(d, 2 | 4) && n > d as usize && n <= 2 * d as usize && !equal && (unit - unit.round()).abs() < 1e-3;
            if d as usize == n && n != 8 && (n != 6 || digit(group).is_none()) || split {
                hits.push((all(group), d));
            }
        }
    }
    for (group, n) in hits {
        for i in group {
            notes[i].tuplet = n;
        }
    }
}

/// ¿Hay un «15» centrado en `mid`, por encima o por debajo de unas notas a esas alturas?
fn fifteen(comps: &[Comp], clean: &[u8], w: usize, mid: f32, s: &Staff, ys: impl Iterator<Item = f32>) -> bool {
    let sp = s.sp;
    let (top, low) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
    let size = |c: &Comp| ((c.x1 - c.x0 + 1) as f32 / sp, (c.y1 - c.y0 + 1) as f32 / sp);
    comps.iter().filter(|c| (c.x0 as f32 - mid).abs() < 1.4 * sp && (0.8..=1.7).contains(&size(c).1) && (0.5..=1.3).contains(&size(c).0)).any(|five| {
        let cy = (five.y0 + five.y1) as f32 / 2.0;
        let near = cy > top - 9.0 * sp && cy < top - 1.5 * sp || cy < low + 9.0 * sp && cy > low + 1.5 * sp;
        near && italic_digit(clean, w, five) == Some(5)
            && comps.iter().any(|one| {
                let ((ow, oh), gap) = (size(one), five.x0 as f32 - one.x1 as f32);
                ow <= 0.95 && ow < 0.72 * oh && (oh - size(five).1).abs() < 0.3 && one.x0 < five.x0 && gap > -0.3 * sp && gap < 0.5 * sp && one.y0.abs_diff(five.y0) as f32 <= 0.3 * sp
                    && ((one.x0 + five.x1) as f32 / 2.0 - mid).abs() < 1.2 * sp
            })
    })
}

/// Tresillos sin su «3»: en piano y en partituras largas la cifra sólo se escribe en los primeros grupos y se sobrentiende
/// en los siguientes. Después de uno con cifra, un grupo barrado de tres (o seis) figuras iguales en un
/// compás al que le sobra tiempo es tresillo cuando así el compás cuadra justo.
fn implied_tuplets(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    let triple = |t: u8| t == 3 || t == 6;
    let mut system = vec![0; staves.len()];
    for i in 1..staves.len() {
        system[i] = system[i - 1] + !staves[i - 1].joined as usize;
    }
    // figuras que llevan cifra de tresillo (o seisillo), en negras, y dónde aparece la primera (sistema, x): la cifra se
    // calla después de haberla escrito, nunca antes
    let mut marked: Vec<(f32, (usize, f32))> = Vec::new();
    // (un cambio de compás borra lo sobrentendido: al pasar a 6/8 las corcheas van de tres en tres sin ser tresillos)
    let mut changes: Vec<(usize, f32)> = staves.iter().enumerate().flat_map(|(i, s)| s.meters.iter().map(move |m| (i, m.1))).map(|(i, x)| (system[i], x)).collect();
    changes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let section = |at: (usize, f32)| changes.iter().filter(|&&c| c < at).count();
    // (figura, tramo y dónde está cada cifra: después de un cambio de compás tampoco se calla antes de haberla escrito)
    let mut sections: Vec<(f32, usize, (usize, f32))> = Vec::new();
    for n in notes.iter().filter(|n| triple(n.tuplet)) {
        let at = (system[n.staff], n.x);
        sections.push((note_value(n), section(at), at));
    }
    for n in notes.iter().filter(|n| triple(n.tuplet)) {
        let (v, at) = (note_value(n), (system[n.staff], n.x));
        match marked.iter_mut().find(|m| (m.0 - v).abs() < 1e-3) {
            Some(m) if at < m.1 => m.1 = at,
            Some(_) => {}
            None => marked.push((v, at)),
        }
    }
    if marked.is_empty() && system.windows(2).all(|p| p[0] != p[1]) {
        return;
    }
    let bars = bar_slots(bin, w, h, staves, notes, rests);
    for (v, at) in unwritten_triplets(&bars, &system) {
        sections.push((v, section(at), at));
        match marked.iter_mut().find(|m| (m.0 - v).abs() < 1e-3) {
            Some(m) => m.1 = if at < m.1 { at } else { m.1 },
            None => marked.push((v, at)),
        }
    }
    let whole_page = marked.is_empty() && triple_page(bin, w, h, staves, notes, &bars);
    if whole_page {
        marked.push((0.5, (0, 0.0)));
        sections.extend((0..=changes.len()).map(|k| (0.5, k, (0, 0.0))));
    }
    if marked.is_empty() {
        return;
    }
    let groups: Vec<Vec<std::ops::Range<usize>>> = bars
        .iter()
        .map(|((si, _, _), slots)| {
            // (en un sistema de varios pentagramas la primera cifra puede no haberse leído: ahí basta con que haya alguna)
            let several = system.iter().filter(|&&q| q == system[*si]).count() > 1;
            let seen = |v: f32, x: f32| marked.iter().any(|m| (m.0 - v).abs() < 1e-3 && (several || (system[*si], x) >= m.1))
                && sections.iter().any(|s| (s.0 - v).abs() < 1e-3 && s.1 == section((system[*si], x)) && (several || (system[*si], x) >= s.2));
            triplet_groups(slots, &seen)
        })
        .collect();
    let total = |slots: &[Slot]| slots.iter().map(|s| s.value).sum::<f32>();
    // lo que dura un compás: la suma más repetida. Un compás con grupos de tres vota a medias por cada lectura
    let mut votes: std::collections::BTreeMap<i32, f32> = std::collections::BTreeMap::new();
    let mut parts = vec![votes.clone(); changes.len() + 1];
    let part_of = |b: &Bar| section((system[b.0 .0], b.1.first().map_or(0.0, |s| s.x)));
    let key = length_key;
    for (bar, gs) in bars.iter().zip(&groups) {
        let slots = &bar.1;
        let sum = total(slots);
        let own = &mut parts[part_of(bar)];
        if gs.is_empty() {
            *votes.entry(key(sum)).or_default() += 1.0;
            *own.entry(key(sum)).or_default() += 1.0;
        } else {
            let (mut less, mut end) = (0.0, 0);
            // (una nota con puntillo suelta no dice nada del compás)
            for g in gs.iter().filter(|g| g.len() > 1 && starts_after(g, &mut end)) {
                less += total(&slots[g.clone()]) / 3.0;
            }
            *votes.entry(key(sum)).or_default() += 0.5;
            *votes.entry(key(sum - less)).or_default() += 0.5;
            *own.entry(key(sum)).or_default() += 0.5;
            *own.entry(key(sum - less)).or_default() += 0.5;
        }
    }
    let Some(voted) = votes.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(&k, _)| k) else { return };
    let usual = if whole_page { length_key(4.0) } else { voted };
    // (y entre dos cambios de compás, la suya, si al menos dos compases la dicen: una entrada en 6/8 antes de un pasodoble en 2/4)
    let lengths: Vec<i32> = parts.iter().map(|v| v.iter().max_by(|a, b| a.1.total_cmp(b.1)).filter(|v| !whole_page && *v.1 >= 2.0).map_or(usual, |v| *v.0)).collect();
    let mut hits: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
    for (bi, ((_, slots), gs)) in bars.iter().zip(&groups).enumerate() {
        // un compás partido por una repetición no dura lo de siempre: vale lo que dura en otro pentagrama del sistema, si
        // así son tresillos todas sus figuras
        let (si, bar, _) = bars[bi].0;
        let short = || {
            let covered = gs.iter().map(|g| g.len()).sum::<usize>() == slots.len();
            let other = |b: &&Bar| system[b.0 .0] == system[si] && b.0 .0 != si && b.0 .1 == bar;
            let want = bars.iter().filter(other).map(|b| key(total(&b.1))).collect::<Vec<_>>();
            let (&first, own) = (want.first()?, key(total(slots)));
            (covered && first % 48 == 0 && first * 3 == own * 2 && want.iter().all(|&k| k == first)).then_some(first)
        };
        let sum = key(total(slots));
        let usual = lengths[part_of(&bars[bi])];
        // (si el compás de al lado suma lo mismo y no tiene grupos de tres, es que ha cambiado el compás)
        let changed = bars.iter().zip(&groups).any(|(b, q)| b.0 .0 == si && b.0 .2 == bars[bi].0 .2 && b.0 .1.abs_diff(bar) == 1 && q.is_empty() && key(total(&b.1)) == sum);
        if sum > usual && changed {
            continue;
        }
        let want = if sum > usual { usual } else if let (true, Some(k)) = (sum < usual, short()) { k } else { continue };
        if let Some(chosen) = fit_triplets(slots, gs, want, &key) {
            hits.extend(chosen.into_iter().map(|g| (bi, g)));
        }
    }
    // (no lo es un grupo que va nota a nota con las mismas figuras de la otra voz del pentagrama, si las de ésta no lo son)
    let paired = |(bi, g): &(usize, std::ops::Range<usize>)| {
        let ((si, bar, voice), slots) = &bars[*bi];
        let sp = staves[*si].sp;
        bars.iter().enumerate().any(|(bj, b)| {
            let twin = |s: &Slot| {
                b.1.iter().position(|o| (o.x - s.x).abs() < 0.35 * sp && !o.notes.is_empty() && !o.notes.iter().any(|n| s.notes.contains(n)) && o.tuplet == 0 && (o.value - s.value).abs() < 1e-3)
            };
            let loose = |k: usize| !groups[bj].iter().any(|q| q.contains(&k));
            b.0 .0 == *si && b.0 .1 == *bar && b.0 .2 != *voice && (g.start..g.end.min(slots.len() - 1)).any(|c| matches!((twin(&slots[c]), twin(&slots[c + 1])), (Some(m), Some(n)) if n == m + 1 && (loose(m) || loose(n))))
        })
    };
    let wrong: Vec<bool> = hits.iter().map(paired).collect();
    // (o todo el compás de esa voz, o nada)
    let spoiled: Vec<usize> = hits.iter().zip(&wrong).filter(|q| *q.1).map(|q| q.0 .0).collect();
    hits.retain(|q| !spoiled.contains(&q.0));
    // (y si la otra voz lleva a la vez un grupo igual, también lo es, aunque a su compás le falte algo)
    let mut twins: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
    for (bi, g) in hits.iter().filter(|q| q.1.len() >= 3) {
        let ((si, bar, voice), slots) = &bars[*bi];
        let sp = staves[*si].sp;
        for (bj, b) in bars.iter().enumerate().filter(|(_, b)| b.0 .0 == *si && b.0 .1 == *bar && b.0 .2 != *voice) {
            for q in groups[bj].iter().filter(|q| q.len() == g.len() && !hits.iter().any(|o| o.0 == bj && o.1.start < q.end && q.start < o.1.end)) {
                if slots[g.clone()].iter().zip(&b.1[(*q).clone()]).all(|(s, o)| (s.x - o.x).abs() < 0.8 * sp && !s.notes.is_empty() && !o.notes.is_empty() && (s.value - o.value).abs() < 1e-3) {
                    twins.push((bj, q.clone()));
                }
            }
        }
    }
    hits.extend(twins);
    // Arpegios que pasan de una mano a otra bajo la misma barra, con la melodía encima
    let seen = |v: f32, at: (usize, f32)| marked.iter().any(|m| (m.0 - v).abs() < 1e-3 && at >= m.1) && sections.iter().any(|s| (s.0 - v).abs() < 1e-3 && s.1 == section(at) && at >= s.2);
    let crossed = crossed_triplets(bin, w, h, staves, notes, &system, usual, &seen);
    for i in crossed {
        notes[i].tuplet = 3;
    }
    let mut mark = |s: &Slot| {
        // (la blanca de otra voz que empieza a la vez no es del tresillo)
        for &i in s.notes.iter().filter(|&&i| !notes[i].hollow || s.notes.iter().all(|&j| notes[j].hollow)).collect::<Vec<_>>() {
            notes[i].tuplet = 3;
        }
        for &i in &s.rests {
            rests[i].tuplet = 3;
        }
    };
    for (bi, g) in &hits {
        bars[*bi].1[g.clone()].iter().for_each(&mut mark);
    }
    // Donde la suma no sirve (dos voces sin separar, una figura mal leída) manda la vertical: un grupo barrado con todas sus
    // notas a la vez que las de tresillos de otro pentagrama del sistema es también de tresillos
    let known: Vec<(usize, usize, f32, f32)> = bars
        .iter()
        .enumerate()
        .flat_map(|(bi, ((si, _, _), slots))| slots.iter().enumerate().map(move |(k, s)| (bi, *si, k, s)))
        .filter(|(bi, _, k, s)| triple(s.tuplet) || hits.iter().any(|(b, g)| b == bi && g.contains(k)))
        .map(|(_, si, _, s)| (system[si], si, s.x, if triple(s.tuplet) { s.value * 1.5 } else { s.value }))
        .collect();
    for (bi, ((si, _, _), slots)) in bars.iter().enumerate() {
        let sp = staves[*si].sp;
        let at_once = |s: &Slot| known.iter().any(|k| k.0 == system[*si] && k.1 != *si && (k.2 - s.x).abs() < 0.35 * sp && (k.3 - s.value).abs() < 1e-3);
        let mut a = 0;
        while a < slots.len() {
            let b = (a + 1..slots.len()).find(|&k| !slots[k].joined).unwrap_or(slots.len());
            let done = |k: usize| slots[k].tuplet != 0 || hits.iter().any(|(q, g)| *q == bi && g.contains(&k));
            if b - a >= 2 && (a..b).all(|k| !done(k) && at_once(&slots[k])) {
                slots[a..b].iter().for_each(&mut mark);
                if a > 0 && !done(a - 1) && !slots[a - 1].rests.is_empty() && at_once(&slots[a - 1]) {
                    mark(&slots[a - 1]);
                }
            }
            a = b;
        }
    }
}

/// Grupos de un compás que pueden ser tresillos: barrados enteros, sin cifra, que suman tres figuras iguales; también dos (o
/// cinco) notas barradas con un silencio o una nota suelta igual al lado. `seen` dice si se admite esa figura en ese sitio.
fn triplet_groups(slots: &[Slot], seen: &dyn Fn(f32, f32) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut a = 0;
    while a < slots.len() {
        let b = (a + 1..slots.len()).find(|&k| !slots[k].joined).unwrap_or(slots.len());
        let sum: f32 = slots[a..b].iter().map(|s| s.value).sum();
        let least = slots[a..b].iter().map(|s| s.value).fold(f32::MAX, f32::min);
        if b - a >= 3 && slots[a..b].iter().all(|s| s.tuplet == 0) && is_triple(sum) && seen(least, slots[a].x) {
            out.push(a..b);
        }
        // tres figuras iguales al principio o al final de una barra que une también otras más largas (tres semicorcheas y corchea)
        if b - a >= 4 && slots[a..b].iter().all(|s| s.tuplet == 0) && !is_triple(sum) {
            for g in [a..a + 3, b - 3..b] {
                let more = sum - 3.0 * least;
                let own = slots[g.clone()].iter().all(|s| (s.value - least).abs() < 1e-3);
                let others = slots[a..b].iter().enumerate().all(|(k, s)| g.contains(&(a + k)) || s.value > 1.5 * least);
                if own && others && (more / (2.0 * least)).fract() < 1e-3 && seen(least, slots[g.start].x) {
                    out.push(g);
                }
            }
        }
        if matches!(b - a, 2 | 5) && a > 0 && !slots[a - 1].joined && equal_with_lone(&slots[a - 1], &slots[a..b]) && seen(slots[a].value, slots[a - 1].x) {
            out.push(a - 1..b);
        }
        if matches!(b - a, 2 | 5) && b < slots.len() && !slots.get(b + 1).is_some_and(|s| s.joined) && equal_with_lone(&slots[b], &slots[a..b]) && seen(slots[a].value, slots[a].x) {
            out.push(a..b + 1);
        }
        a = b;
    }
    // entre tresillos, una nota con puntillo puede valer por un grupo entero (con un trémolo, sus tres figuras)
    if !out.is_empty() {
        for (k, s) in slots.iter().enumerate() {
            let alone = !s.joined && !slots.get(k + 1).is_some_and(|n| n.joined) && !s.notes.is_empty();
            if alone && s.tuplet == 0 && seen(s.value / 3.0, s.x) && !out.iter().any(|g| g.contains(&k)) {
                out.push(k..k + 1);
            }
        }
    }
    out
}

/// Duración en 1/48 de negra, para comparar sumas de tresillos sin errores de redondeo.
fn length_key(v: f32) -> i32 {
    (v * 48.0).round() as i32
}

type Bar = ((usize, usize, u8), Vec<Slot>);

/// Compases sin grupos de tres y con notas (el silencio de redonda vale en cualquier compás).
fn plain_bars(bars: &[Bar], groups: &[Vec<std::ops::Range<usize>>]) -> Vec<usize> {
    (0..bars.len()).filter(|&i| groups[i].is_empty() && bars[i].1.iter().any(|s| !s.notes.is_empty())).collect()
}

/// Lo que dura un compás según esos compases: la suma más repetida, si sale al menos tres veces.
fn plain_length(bars: &[Bar], plain: &[usize]) -> Option<i32> {
    let mut votes: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
    for &i in plain {
        *votes.entry(length_key(bars[i].1.iter().map(|s| s.value).sum::<f32>())).or_default() += 1;
    }
    votes.into_iter().max_by_key(|v| v.1).filter(|v| v.1 >= 3).map(|v| v.0)
}

/// Un compás con las mismas figuras barradas, grupo a grupo, que otro de antes hecho entero de tresillos con su cifra dura lo mismo,
/// así que también son tresillos (arpegios de guitarra: el bajo comparte cabeza o plica con ellos y la suma del compás no sirve).
fn bars_like_marked(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &[Rest]) {
    if !notes.iter().any(|n| n.tuplet == 3) {
        return;
    }
    // grupos barrados de cada compás, en orden: (x, notas, valor de cada figura)
    type Group = (f32, Vec<usize>, Vec<i32>);
    let mut groups: std::collections::BTreeMap<(usize, usize), Vec<Group>> = std::collections::BTreeMap::new();
    let mut loose = std::collections::BTreeSet::new();
    for ((si, bar, _), slots) in bar_slots(bin, w, h, staves, notes, rests) {
        let own = groups.entry((si, bar)).or_default();
        if slots.iter().any(|s| !s.rests.is_empty() || !s.notes.iter().any(|&i| notes[i].hollow || notes[i].beams > 0)) {
            loose.insert((si, bar));
        }
        for (k, s) in slots.iter().enumerate() {
            let beamed: Vec<usize> = s.notes.iter().copied().filter(|&i| notes[i].beams > 0 && !notes[i].hollow).collect();
            let Some(&first) = beamed.first() else { continue };
            let one = Note { tuplet: 0, ..notes[first].clone() };
            let value = length_key(note_value(&one));
            match own.last_mut() {
                Some(g) if k > 0 && s.joined => {
                    g.1.extend(beamed);
                    g.2.push(value);
                }
                _ => own.push((s.x, beamed, vec![value])),
            }
        }
    }
    // (con otras figuras sueltas o silencios la cuenta es otra: sólo se admiten los bajos blancos)
    groups.retain(|k, _| !loose.contains(k));
    groups.values_mut().for_each(|g| g.sort_by(|a, b| a.0.total_cmp(&b.0)));
    let shape = |g: &[Group]| g.iter().map(|g| g.2.clone()).collect::<Vec<_>>();
    let whole = |g: &[Group]| g.len() >= 2 && g.iter().all(|g| matches!(g.2.len(), 2 | 3) && g.2.iter().all(|v| *v == g.2[0])) && g.iter().any(|g| g.2.len() == 3);
    let meter = |from: (usize, f32), to: (usize, f32)| staves.iter().enumerate().any(|(i, s)| s.meters.iter().any(|m| (i, m.1) > from && (i, m.1) < to));
    let mut last: Option<((usize, f32), Vec<Vec<i32>>)> = None;
    let mut hits = Vec::new();
    for (&(si, _), own) in groups.iter().filter(|(_, g)| whole(g)) {
        let at = (si, own[0].0);
        if own.iter().all(|g| g.1.iter().all(|&i| notes[i].tuplet == 3)) {
            last = Some((at, shape(own)));
        } else if own.iter().all(|g| g.1.iter().all(|&i| notes[i].tuplet == 0)) {
            if last.as_ref().is_some_and(|(from, s)| *s == shape(own) && !meter(*from, at)) {
                hits.extend(own.iter().flat_map(|g| g.1.iter().copied()));
            }
        }
    }
    // con otra voz de figuras más largas basta con que los grupos de las más cortas sean los mismos: de tres en tres, y tres o más.
    // (la primera cabeza de un grupo puede ser también del bajo, y leída con la barra del bajo parecer más larga, unida o suelta)
    let core = |g: &[Group]| -> Option<(i32, usize, Vec<usize>, Vec<(usize, usize)>)> {
        let least = *g.iter().flat_map(|g| &g.2).min()?;
        let short = |g: &Group| g.2.iter().filter(|&&v| v == least).count();
        let (mut count, mut clean, mut members, mut shared) = (0, 0, Vec::new(), Vec::new());
        for (k, own) in g.iter().enumerate().filter(|(_, g)| short(g) > 0) {
            let first = match (own.2.len(), short(own)) {
                (3, 3) => {
                    clean += 1;
                    None
                }
                (3, 2) if own.2[0] == 2 * least => Some(&own.1),
                (2, 2) if k > 0 && g[k - 1].2 == [2 * least] => Some(&g[k - 1].1),
                _ => return None,
            };
            if let Some(&i) = first.and_then(|f| f.first()) {
                members.push(i);
                shared.push((i, *own.1.last()?));
            }
            members.extend(own.1.iter().copied());
            count += 1;
        }
        (count >= 3 && 2 * clean > count).then_some((least, count, members, shared))
    };
    let mut last: Option<((usize, f32), i32, usize)> = None;
    let mut same: Vec<(usize, usize)> = Vec::new();
    for (&(si, _), own) in &groups {
        let Some((value, count, members, shared)) = core(own) else { continue };
        let at = (si, own[0].0);
        if members.iter().all(|&i| notes[i].tuplet == 3) {
            last = Some((at, value, count));
        } else if last.is_some_and(|(from, v, n)| (v, n) == (value, count) && !meter(from, at)) {
            hits.extend(members);
            same.extend(shared);
        }
    }
    for (i, j) in same {
        notes[i].beams = notes[j].beams;
        notes[i].dots = 0;
    }
    hits.into_iter().for_each(|i| notes[i].tuplet = 3);
}

/// ¿Son tresillos todas las corcheas de una página sin ningún «3»? El compás es C (cuatro negras) y casi todos suman seis, en
/// grupos de tres corcheas (el final de la segunda sonata de Chopin).
fn triple_page(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], bars: &[Bar]) -> bool {
    let full = |slots: &[Slot]| {
        let equal = slots.iter().all(|s| s.tuplet == 0 && s.rests.is_empty() && (s.value - 0.5).abs() < 1e-3);
        slots.len() == 12 && equal && slots.iter().enumerate().all(|(k, s)| s.joined == (k % 3 != 0))
    };
    let count = bars.iter().filter(|b| full(&b.1)).count();
    let first = |si: usize| notes.iter().filter(|n| n.staff == si).map(|n| n.x).fold(f32::MAX, f32::min);
    // (sin más compás que el del principio)
    if count < 6 || count * 10 < bars.len() * 6 || staves.iter().enumerate().any(|(i, s)| s.meters.iter().any(|m| m.1 > first(i) || i > 1)) {
        return false;
    }
    (0..staves.len().min(2)).any(|si| first(si) < f32::MAX && common_time(bin, w, h, &staves[si], first(si)))
}

/// ¿Hay una C de compás (cortada o no) justo antes de la primera nota, que empieza en `x`?
fn common_time(bin: &[u8], w: usize, h: usize, s: &Staff, x: f32) -> bool {
    let sp = s.sp;
    let mid = (s.top + s.bottom) / 2.0;
    let (xa, xb) = ((x - 7.0 * sp).max(s.x0) as usize, ((x - 0.9 * sp).max(0.0) as usize).min(w - 1));
    if xb <= xa {
        return false;
    }
    let runs = |dy: f32| -> Vec<(usize, usize)> {
        let y = ((mid + dy * sp).round() as usize).min(h - 1);
        let mut out: Vec<(usize, usize)> = Vec::new();
        for q in (xa..=xb).filter(|&q| bin[y * w + q] == 1) {
            match out.last_mut() {
                Some(r) if r.1 + 1 == q => r.1 = q,
                _ => out.push((q, q)),
            }
        }
        out
    };
    let wide = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32 / sp;
    // a los dos lados de la línea del medio, la panza; por debajo no hay nada a su derecha (o sólo el palo que la corta y la
    // punta del remate)
    let (up, low) = (runs(-0.2), runs(0.2));
    let (top, foot) = (runs(-0.7), runs(0.72));
    up.iter().filter(|r| (0.25..=0.7).contains(&wide(r))).any(|r| {
        let reach = |q: &&(usize, usize)| q.0 > r.1 && (q.0 as f32) < r.0 as f32 + 1.7 * sp;
        let bare = |rows: &[(usize, usize)]| rows.iter().filter(reach).all(|q| wide(q) <= 0.22) && rows.iter().filter(reach).count() <= 2;
        let same = low.iter().any(|q| q.0.abs_diff(r.0) as f32 <= 0.15 * sp && (0.25..=0.7).contains(&wide(q)));
        // arriba y abajo sigue la curva, y a la derecha está el remate
        let arm = |rows: &[(usize, usize)]| rows.iter().any(|q| (q.1 as f32 - r.0 as f32) > 0.8 * sp && (q.1 as f32 - r.0 as f32) < 2.0 * sp) && rows.iter().any(|q| q.0.abs_diff(r.0) as f32 <= 0.5 * sp);
        // y por encima y por debajo de la C no hay más (una cifra llega hasta la primera línea)
        let empty = |rows: &[(usize, usize)]| rows.iter().filter(|q| q.1 > r.0 && (q.0 as f32) < r.0 as f32 + 1.7 * sp).all(|q| wide(q) <= 0.22);
        same && bare(&low) && arm(&top) && arm(&foot) && empty(&runs(-1.5)) && empty(&runs(1.5))
    })
}

/// Tres notas iguales bajo una barra: columna de la primera plica y de la última, lo que vale cada una, las notas, si están
/// repartidas entre los dos pentagramas y la punta de la plica del medio.
type BeamedThree = (f32, f32, f32, Vec<usize>, bool, f32);

/// Los grupos de tres notas iguales bajo una barra de los pentagramas `si` y `si + 1`.
fn beamed_threes(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], si: usize) -> Vec<BeamedThree> {
    let sp = staves[si].sp;
    // plicas con barra de los dos pentagramas: (columna, punta), sus notas
    let mut stems: Vec<((usize, usize), Vec<usize>)> = Vec::new();
    for (i, n) in notes.iter().enumerate().filter(|(_, n)| (n.staff == si || n.staff == si + 1) && n.stem && !n.hollow && n.beams >= 1 && n.dir != 0) {
        let half = 0.65 * sp;
        let Some((c, a, b)) = stem_run(bin, w, h, (n.x - half).max(0.0) as usize, (n.x + half) as usize, n.y, sp) else { continue };
        let tip = (c, if n.dir > 0 { a } else { b });
        match stems.iter_mut().find(|s| s.0 .0.abs_diff(c) <= 3 && s.0 .1.abs_diff(tip.1) as f32 <= 0.5 * sp) {
            Some(s) => s.1.push(i),
            None => stems.push((tip, vec![i])),
        }
    }
    stems.sort_by_key(|s| s.0);
    // grupos: cada plica con la siguiente a la que la une una barra
    let mut next: Vec<Option<usize>> = vec![None; stems.len()];
    let mut has_prev = vec![false; stems.len()];
    for a in 0..stems.len() {
        for b in a + 1..stems.len() {
            let gap = stems[b].0 .0 as f32 - stems[a].0 .0 as f32;
            if gap > 8.0 * sp {
                break;
            }
            if gap > 0.7 * sp && !has_prev[b] && beam_between(bin, w, h, stems[a].0, stems[b].0, sp) {
                next[a] = Some(b);
                has_prev[b] = true;
                break;
            }
        }
    }
    // (cada grupo: sus plicas, si son tres iguales)
    let mut groups: Vec<BeamedThree> = Vec::new();
    for a in (0..stems.len()).filter(|&a| !has_prev[a]) {
        let mut own = vec![a];
        while let Some(b) = next[own[own.len() - 1]] {
            own.push(b);
        }
        let all: Vec<usize> = own.iter().flat_map(|&k| stems[k].1.iter().copied()).collect();
        let v = note_value(&notes[all[0]]);
        if own.len() == 3 && all.iter().all(|&i| (note_value(&notes[i]) - v).abs() < 1e-3 && matches!(notes[i].tuplet, 0 | 3)) {
            let cross = all.iter().any(|&i| notes[i].staff == si) && all.iter().any(|&i| notes[i].staff != si);
            groups.push((stems[own[0]].0 .0 as f32, stems[own[2]].0 .0 as f32, v, all, cross, stems[own[1]].0 .1 as f32));
        }
    }
    groups
}

/// Tresillos ya sobrentendidos cuyas tres notas comparten barra pero están en los dos pentagramas de un piano: los grupos de
/// tres del compás, uno detrás de otro, lo llenan justo si son tresillos. Devuelve sus notas.
#[allow(clippy::too_many_arguments)]
fn crossed_triplets(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], system: &[usize], usual: i32, seen: &dyn Fn(f32, (usize, f32)) -> bool) -> Vec<usize> {
    let mut out = Vec::new();
    for si in (0..staves.len().saturating_sub(1)).filter(|&i| staves[i].joined) {
        let sp = staves[si].sp;
        let groups = beamed_threes(bin, w, h, staves, notes, si);
        let mut bars: Vec<f32> = staves[si].barlines.clone();
        bars.push(f32::MAX);
        bars.sort_by(f32::total_cmp);
        let mut from = f32::MIN;
        for to in bars {
            let own: Vec<&BeamedThree> = groups.iter().filter(|g| g.0 > from && g.0 < to).collect();
            from = to;
            let Some(first) = own.first() else { continue };
            // (uno detrás de otro, sin huecos: la distancia entre grupos es como la que hay dentro de ellos)
            let chain = own.windows(2).all(|p| p[1].0 > p[0].1 && (p[1].0 - p[0].1) < 2.5 * ((p[0].1 - p[0].0) / 2.0).max(2.0 * sp));
            let total = own.iter().map(|g| 2.0 * g.2).sum::<f32>();
            if own.iter().any(|g| g.4) && chain && own.iter().all(|g| (g.2 - first.2).abs() < 1e-3) && length_key(total) == usual && seen(first.2, (system[si], first.0)) {
                out.extend(own.iter().flat_map(|g| g.3.iter().copied()));
            }
        }
    }
    out
}

/// Dos voces que hacen el mismo grupo a la vez (dos gaitas) y el número sale una sola vez: vale para las dos.
fn twin_tuplets(staves: &[Staff], notes: &mut [Note]) {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut order: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].tuplet != 0 && notes[i].dir != 0 && notes[i].beams > 0).collect();
    order.sort_by(|&a, &b| (notes[a].staff, notes[a].dir, notes[a].tuplet).cmp(&(notes[b].staff, notes[b].dir, notes[b].tuplet)).then(notes[a].x.total_cmp(&notes[b].x)));
    for i in order {
        let next = |q: usize| {
            let (a, b) = (&notes[q], &notes[i]);
            // (seguidas en su voz)
            a.staff == b.staff && a.dir == b.dir && a.tuplet == b.tuplet && a.beams == b.beams && b.x - a.x < 6.0 * staves[a.staff].sp && !notes.iter().any(|n| n.staff == a.staff && n.dir == a.dir && n.x > a.x + 1.0 && n.x < b.x - 1.0)
        };
        match groups.last_mut() {
            Some(g) if next(g[g.len() - 1]) => g.push(i),
            _ => groups.push(vec![i]),
        }
    }
    for g in groups.into_iter().filter(|g| g.len() >= 3) {
        let mate = |&i: &usize| {
            let a = &notes[i];
            (0..notes.len()).find(|&j| {
                let b = &notes[j];
                b.staff == a.staff && b.dir == -a.dir && b.tuplet == 0 && b.beams == a.beams && b.dots == a.dots && (b.x - a.x).abs() < 0.5 * staves[a.staff].sp
            })
        };
        let Some(mates) = g.iter().map(mate).collect::<Option<Vec<usize>>>() else { continue };
        let (from, to, n) = (notes[mates[0]].x, notes[mates[mates.len() - 1]].x, &notes[mates[0]]);
        if (0..notes.len()).any(|j| !mates.contains(&j) && notes[j].staff == n.staff && notes[j].dir == n.dir && notes[j].x > from + 1.0 && notes[j].x < to - 1.0) {
            continue;
        }
        let code = notes[g[0]].tuplet;
        mates.into_iter().for_each(|j| notes[j].tuplet = code);
    }
}

/// Un «4» sobre cuatro figuras que ya valen lo que falta (en 2/4, cuatro semicorcheas y una negra) no cambia nada: es un
/// cuatrillo de cuatro en el tiempo de cuatro. Se quita si sin él el compás cuadra justo y con él no.
fn needless_fours(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    if !notes.iter().any(|n| n.tuplet == 4) {
        return;
    }
    let bars = bar_slots(bin, w, h, staves, notes, rests);
    let four = |s: &Slot| s.tuplet == 4;
    let plain: Vec<usize> = (0..bars.len()).filter(|&i| !bars[i].1.iter().any(four) && bars[i].1.iter().any(|s| !s.notes.is_empty())).collect();
    let Some(usual) = plain_length(&bars, &plain) else { return };
    for (_, slots) in bars.iter().filter(|b| b.1.iter().any(four)) {
        let sum = |one: f32| length_key(slots.iter().map(|s| if four(s) { s.value * one } else { s.value }).sum::<f32>());
        if sum(1.0) != usual && sum(4.0 / 3.0) == usual {
            for s in slots.iter().filter(|s| four(s)) {
                s.notes.iter().for_each(|&i| notes[i].tuplet = 0);
                s.rests.iter().for_each(|&i| rests[i].tuplet = 0);
            }
        }
    }
}

/// Marchas procesionales gallegas en 6/8: tres semicorcheas con su «3» y una corchea llenan ellas solas una parte de negra con
/// puntillo, y también la llenan cuatro o cinco semicorcheas con su cifra. Son grupos que alargan las figuras en vez de acortarlas:
/// 3 en el tiempo de 4 (34), 4 en el de 6 (46), 5 en el de 6 (56). Sólo se admiten si los compases sin cifras de la página se ponen
/// de acuerdo en lo que dura uno, y los que las llevan salen justos así y no con el valor corriente.
fn stretched_groups(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    if !notes.iter().any(|n| n.beams >= 2 && matches!(n.tuplet, 3 | 4 | 5)) {
        return;
    }
    let bars = bar_slots(bin, w, h, staves, notes, rests);
    let plain: Vec<usize> = (0..bars.len()).filter(|&i| bars[i].1.iter().all(|s| s.tuplet == 0) && bars[i].1.iter().any(|s| !s.notes.is_empty())).collect();
    let sum = |slots: &[Slot], f: &dyn Fn(u8) -> f32| length_key(slots.iter().map(|s| s.value * f(s.tuplet)).sum::<f32>());
    let Some(usual) = plain_length(&bars, &plain) else { return };
    let agree = plain.iter().filter(|&&i| sum(&bars[i].1, &|_| 1.0) == usual).count();
    if usual % length_key(1.5) != 0 || agree * 10 < plain.len() * 6 {
        return;
    }
    // (semicorcheas, y las del «3» unidas por la barra a la figura más larga que completa la parte)
    let short = |s: &Slot| s.rests.is_empty() && s.notes.iter().all(|&i| notes[i].beams >= 2);
    let trio = |slots: &[Slot], k: usize| {
        let own = |s: &Slot| s.tuplet == 3 && short(s);
        let more = |j: usize| slots.get(j).is_some_and(own);
        let a = (0..=k).rev().take_while(|&j| own(&slots[j])).last();
        a.is_some_and(|a| {
            let first = a + (k - a) / 3 * 3;
            (first..first + 3).all(more) && slots.get(first + 3).is_some_and(|s| s.joined && s.tuplet == 0 && s.value > 1.5 * slots[first].value)
        })
    };
    let fits = |slots: &[Slot]| -> bool {
        let odd = |s: &Slot| s.tuplet != 0;
        let ready = |(k, s): (usize, &Slot)| !odd(s) || matches!(s.tuplet, 4 | 5) && short(s) || trio(slots, k);
        if !slots.iter().any(odd) || !slots.iter().enumerate().all(ready) || sum(slots, &|_| 1.0) == usual {
            return false;
        }
        sum(slots, &|t| match t { 3 | 4 => 2.0, 5 => 1.5, _ => 1.0 }) == usual
    };
    let hits: Vec<usize> = (0..bars.len()).filter(|&i| fits(&bars[i].1)).collect();
    let regular = bars.iter().filter(|b| b.1.iter().any(|s| s.tuplet != 0) && sum(&b.1, &|_| 1.0) == usual).count();
    if hits.len() < 2 || regular * 2 > hits.len() {
        return;
    }
    for i in hits {
        for s in bars[i].1.iter().filter(|s| s.tuplet != 0) {
            let code = match s.tuplet { 3 => 34, 4 => 46, _ => 56 };
            s.notes.iter().for_each(|&i| notes[i].tuplet = code);
            s.rests.iter().for_each(|&i| rests[i].tuplet = code);
        }
    }
}

/// En compases de tres (6/8, 9/8...) un grupo de 5 ocupa el tiempo de 3 figuras o el de 6 y uno de 7 el de 6. Se apuntan como 53, 56
/// y 76 cuando con 5:4 o 7:4 no sale lo que dura el compás y así sale justo.
fn compound_groups(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    let odd = |s: &Slot| s.tuplet == 5 || s.tuplet == 7;
    if !notes.iter().any(|n| n.tuplet == 5 || n.tuplet == 7) {
        return;
    }
    let bars = bar_slots(bin, w, h, staves, notes, rests);
    let plain: Vec<usize> = (0..bars.len()).filter(|&i| !bars[i].1.iter().any(odd) && bars[i].1.iter().any(|s| !s.notes.is_empty())).collect();
    let Some(usual) = plain_length(&bars, &plain) else { return };
    let sum = |slots: &[Slot], five: f32, seven: f32| {
        length_key(slots.iter().map(|s| s.value * match s.tuplet { 5 => five, 7 => seven, _ => 1.0 }).sum::<f32>())
    };
    for (_, slots) in bars.iter().filter(|b| b.1.iter().any(odd)) {
        if sum(slots, 1.0, 1.0) == usual {
            continue;
        }
        let Some(&(five, _)) = [(53, 0.75), (56, 1.5)].iter().find(|f| sum(slots, f.1, 1.5) == usual) else { continue };
        for s in slots.iter().filter(|s| odd(s)) {
            let code = if s.tuplet == 5 { five } else { 76 };
            s.notes.iter().for_each(|&i| notes[i].tuplet = code);
            s.rests.iter().for_each(|&i| rests[i].tuplet = code);
        }
    }
}

/// En una foto o un escaneo, la corchea suelta de una edición antigua se leía como negra: su corchete es una raya fina que nace en la
/// punta de la plica y baja casi en paralelo a ella. Todas las notas de esa plica pasan a corcheas.
fn slim_flags(clean: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    let found: Vec<(usize, i8, f32, f32)> = notes
        .iter()
        .filter(|n| staves[n.staff].wavy && n.beams == 0 && !n.hollow && n.stem && n.dir != 0 && slim_flag(clean, w, h, n.x, n.y, n.dir > 0, staves[n.staff].sp, false))
        .map(|n| (n.staff, n.dir, n.x, n.y))
        .collect();
    for (staff, dir, x, y) in found {
        let sp = staves[staff].sp;
        for n in notes.iter_mut().filter(|n| n.staff == staff && n.dir == dir && n.beams == 0 && !n.hollow && (n.x - x).abs() < 0.5 * sp && (n.y - y).abs() < 4.5 * sp) {
            n.beams = 1;
        }
    }
    // (y la semicorchea suelta, con dos rayas, como corchea)
    let found: Vec<(usize, i8, f32, f32)> = notes
        .iter()
        .filter(|n| {
            // (de un acorde, la nota más cercana a la punta)
            let sp = staves[n.staff].sp;
            !notes.iter().any(|q| q.staff == n.staff && q.dir == n.dir && (q.x - n.x).abs() < 0.5 * sp && (0.3 * sp..4.5 * sp).contains(&((n.y - q.y) * n.dir as f32)))
        })
        .filter(|n| staves[n.staff].wavy && n.beams == 1 && !n.hollow && n.stem && n.dir != 0 && slim_flag(clean, w, h, n.x, n.y, n.dir > 0, staves[n.staff].sp, true))
        .map(|n| (n.staff, n.dir, n.x, n.y))
        .collect();
    for (staff, dir, x, y) in found {
        let sp = staves[staff].sp;
        for n in notes.iter_mut().filter(|n| n.staff == staff && n.dir == dir && n.beams == 1 && !n.hollow && (n.x - x).abs() < 0.5 * sp && (n.y - y).abs() < 4.5 * sp) {
            n.beams = 2;
        }
    }
}

/// ¿Salen de la plica dos corchetes? A la derecha de la plica, y sólo a la derecha, se ven dos rayas a un espacio una de otra que bajan
/// a la par hacia la cabeza y nacen de la plica. `stem` es el borde derecho de la plica a cada distancia de la cabeza.
fn second_flag(clean: &[u8], w: usize, h: usize, (cy, up, sp): (f32, bool, f32), stem: &[usize]) -> bool {
    let tip = stem.len() - 1;
    let from = (tip as f32 - 3.0 * sp).max(0.9 * sp) as usize;
    // rayas a `d` del borde de la plica, de la punta a la cabeza: (distancia a la punta, grueso)
    let strokes = |d: isize| -> Vec<(f32, f32)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for k in 0..=tip - from.min(tip) {
            let t = tip - k;
            let y = if up { cy as isize - t as isize } else { cy as isize + t as isize };
            let x = stem[t] as isize + d;
            if y < 0 || y >= h as isize || x < 0 || x >= w as isize || clean[y as usize * w + x as usize] == 0 {
                continue;
            }
            match out.last_mut() {
                Some(r) if k - r.1 <= 2 => r.1 = k,
                _ => out.push((k, k)),
            }
        }
        out.into_iter().map(|r| ((r.0 + r.1) as f32 / 2.0, (r.1 - r.0 + 1) as f32)).filter(|r| r.1 >= 0.14 * sp).collect()
    };
    let cols: Vec<isize> = ((0.3 * sp) as isize..=(0.7 * sp) as isize).collect();
    let pairs: Vec<(f32, f32)> = cols
        .iter()
        .filter_map(|&d| match strokes(d)[..] {
            [a, b] if a.1.max(b.1) <= 0.95 * sp && (0.6 * sp..=1.4 * sp).contains(&(b.0 - a.0)) && a.0 <= 1.7 * sp => Some((a.0, b.0)),
            _ => None,
        })
        .collect();
    let left = (4..=(0.6 * sp) as isize).map(|d| -d - (0.2 * sp) as isize).filter(|&d| strokes(d).iter().any(|r| r.0 <= 1.9 * sp && r.1 >= 0.25 * sp)).count();
    let falls = pairs.first().zip(pairs.last()).is_some_and(|(p, q)| q.0 - p.0 >= 0.12 * sp && q.1 - p.1 >= 0.12 * sp);
    // (junto a la plica también son dos: la raya de un solo corchete, cortada por una línea borrada, allí es una)
    let born = pairs.first().is_some_and(|p| {
        [0.12f32, 0.18].iter().all(|q| {
            let v = strokes(((q * sp).round() as isize).max(2));
            v.iter().any(|r| (r.0 - p.1).abs() <= 0.6 * sp && r.0 <= p.1 + 0.15 * sp && v.iter().any(|a| r.0 - a.0 >= 0.5 * sp))
        })
    });
    pairs.len() * 10 >= cols.len() * 6 && falls && left == 0 && born
}

/// En fotos y escaneos, el modelo de `heads` repasa cada acorde, grado a grado: pone las cabezas que faltan, con la plica y las barras de
/// la más cercana, y quita las que no lo son.
fn mend_chords(clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut Vec<Note>) {
    let mut gone: Vec<usize> = Vec::new();
    let mut new: Vec<Note> = Vec::new();
    for (i, s) in staves.iter().enumerate().filter(|(_, s)| s.wavy && !s.worn) {
        let sp = s.sp;
        let mut order: Vec<usize> = (0..notes.len()).filter(|&k| notes[k].staff == i).collect();
        order.sort_by(|&a, &b| notes[a].x.total_cmp(&notes[b].x));
        let mut columns: Vec<Vec<usize>> = Vec::new();
        for k in order {
            let near = |c: &Vec<usize>| {
                let d = notes[k].x - notes[c[0]].x;
                d <= 0.75 * sp || d < 1.35 * sp && c.iter().any(|&q| (notes[q].step - notes[k].step).abs() == 1)
            };
            match columns.last_mut() {
                Some(c) if near(c) => c.push(k),
                _ => columns.push(vec![k]),
            }
        }
        for c in columns {
            let xs: Vec<f32> = c.iter().map(|&k| notes[k].x).collect();
            let m = xs.len();
            let x = (xs[(m - 1) / 2] + xs[m / 2]) / 2.0;
            let (low, high) = (c.iter().map(|&k| notes[k].step).min().unwrap_or(0), c.iter().map(|&k| notes[k].step).max().unwrap_or(0));
            for step in low - 8..=high + 8 {
                let y = s.bottom - step as f32 * sp / 2.0;
                let have: Vec<usize> = c.iter().copied().filter(|&k| notes[k].step == step).collect();
                // (sin tinta en medio no hay cabeza que buscar)
                if have.is_empty() {
                    let (xa, xb) = ((x - 0.5 * sp).max(0.0) as usize, ((x + 0.5 * sp) as usize).min(w - 1));
                    let (ya, yb) = ((y - 0.45 * sp).max(0.0) as usize, (y + 0.45 * sp).max(0.0) as usize);
                    let ink: usize = (ya..=yb).filter(|&y| y < h).map(|y| (xa..=xb).filter(|&x| clean[y * w + x] == 1).count()).sum();
                    if (ink as f32) < 0.2 * sp * sp {
                        continue;
                    }
                }
                let [none, solid, open] = heads::look(clean, bin, w, h, (x, y, step), sp);
                if have.is_empty() && solid.max(open) >= SURE && !on_beam(clean, w, h, x, y, sp) && !notes.iter().any(|n| n.staff != i && (n.x - x).abs() < sp && (n.y - y).abs() < 0.45 * sp) {
                    let hollow = open > solid;
                    // (como la más cercana de su misma clase)
                    let Some(&like) = c.iter().min_by_key(|&&k| (notes[k].step - step).abs() + if notes[k].hollow == hollow { 0 } else { 40 }) else { continue };
                    let from = &notes[like];
                    let beams = if hollow { 0 } else { from.beams };
                    new.push(Note { y, step, acc: None, hollow, beams, tied: false, ..from.clone() });
                } else if !have.is_empty() && none >= SURE {
                    gone.extend(have);
                }
            }
        }
    }
    gone.sort();
    for k in gone.into_iter().rev() {
        notes.remove(k);
    }
    notes.extend(new);
    notes.sort_by_key(|n| n.staff);
}

/// En fotos y escaneos, el modelo de `heads` recorre los huecos entre acordes por si las reglas han pasado por alto alguno entero.
fn missing_heads(clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], header_ends: &[Option<usize>], notes: &mut Vec<Note>) {
    let mut new: Vec<Note> = Vec::new();
    for (i, s) in staves.iter().enumerate().filter(|(_, s)| s.wavy && !s.worn) {
        let sp = s.sp;
        let mut taken: Vec<f32> = notes.iter().filter(|n| n.staff == i).map(|n| n.x).collect();
        taken.sort_by(f32::total_cmp);
        // (ni en los signos de la armadura ni en los dos puntos de la última barra)
        let header = header_ends[i].map_or(0.0, |x| x as f32).max(s.x0 + (3.0 + s.key.unwrap_or(0).unsigned_abs() as f32) * sp);
        let from = header + 0.6 * sp;
        let end = s.barlines.last().filter(|&&b| b > s.x1 - 4.0 * sp).map_or(s.x1, |b| b - 0.4 * sp) - 0.5 * sp;
        let in_key = |x: f32| s.keys.iter().any(|&(to, n)| (to - (n.unsigned_abs().max(1) as f32 + 0.5) * sp..=to + 0.2 * sp).contains(&x));
        let mine = |x: f32, y: f32| staff_of(staves, x, y) == Some(i) && !notes.iter().any(|n| (n.x - x).abs() < sp && (n.y - y).abs() < 0.45 * sp);
        let free = |x: f32| taken.iter().all(|t| (t - x).abs() >= 1.3 * sp) && !in_key(x) && !s.meters.iter().any(|m| (m.0 - 0.3 * sp..=m.1 + 0.3 * sp).contains(&x));
        // en la columna `x`, lo que ve en cada grado con tinta suficiente
        let seen = |x: f32, least: f32| -> Vec<(i32, bool, f32)> {
            let (xa, xb) = ((x - 0.5 * sp).max(0.0) as usize, ((x + 0.5 * sp) as usize).min(w - 1));
            (-9..=17)
                .filter_map(|step| {
                    let y = s.bottom - step as f32 * sp / 2.0;
                    if y < sp || y + sp >= h as f32 {
                        return None;
                    }
                    let (ya, yb) = ((y - 0.45 * sp) as usize, (y + 0.45 * sp) as usize);
                    let ink: usize = (ya..=yb).map(|y| (xa..=xb).filter(|&x| clean[y * w + x] == 1).count()).sum();
                    if (ink as f32) < 0.35 * sp * sp {
                        return None;
                    }
                    let [_, solid, open] = heads::look(clean, bin, w, h, (x, y, step), sp);
                    (solid.max(open) >= least && mine(x, y) && !on_beam(clean, w, h, x, y, sp)).then_some((step, open > solid, solid.max(open)))
                })
                .collect()
        };
        let score = |v: &[(i32, bool, f32)]| v.iter().map(|q| q.2).sum::<f32>();
        let stride = 0.35 * sp;
        let mut x = from;
        while x < end {
            if !free(x) || score(&seen(x, 0.6)) == 0.0 {
                x += stride;
                continue;
            }
            // la mejor columna de alrededor
            let best = (0..8).map(|k| x + (k as f32 - 1.0) * 0.17 * sp).filter(|&x| free(x)).map(|x| (x, score(&seen(x, 0.6)))).max_by(|a, b| a.1.total_cmp(&b.1));
            let Some((at, _)) = best else { x += stride; continue };
            for (step, hollow, _) in seen(at, 0.95) {
                let y = s.bottom - step as f32 * sp / 2.0;
                let half = if hollow { 0.35 } else { 0.55 } * sp;
                let (stem, beams, dir) = stem_and_beams(bin, clean, w, h, (at - half) as usize, (at + half) as usize, y, sp, 0, hollow, false, &[]);
                // (junto a la clave, un hueco sin plica es la C del compás)
                let stem = stem || hollow && beside_stem(clean, w, h, at, y, sp);
                if stem || hollow && at > from + 3.0 * sp && (-2..=10).contains(&step) {
                    new.push(Note { staff: i, x: at, y, step, acc: None, hollow, stem, beams: if hollow { 0 } else { beams }, dots: 0, tied: false, tuplet: 0, dir, lane: 0 });
                }
            }
            x = at + 1.3 * sp;
        }
    }
    notes.extend(new);
    notes.sort_by_key(|n| n.staff);
}

/// ¿Hay a un lado de la cabeza un trazo vertical de dos espacios o más, que la plica buscada desde el hueco no encontró?
fn beside_stem(clean: &[u8], w: usize, h: usize, x: f32, y: f32, sp: f32) -> bool {
    let run = |x: usize, up: bool| {
        let y = y as usize;
        let ink = |y: usize| y < h && (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|x| clean[y * w + x] == 1);
        // (las líneas borradas la cortan)
        let (mut far, mut gap) = (0, 0);
        for k in 0..(3.0 * sp) as usize {
            let at = if up { y.checked_sub(k) } else { Some(y + k) };
            if at.is_some_and(ink) {
                far = k;
                gap = 0;
            } else {
                gap += 1;
                if gap as f32 > 0.35 * sp {
                    break;
                }
            }
        }
        far as f32 >= 2.0 * sp
    };
    let (a, b) = ((0.45 * sp) as usize, (0.9 * sp) as usize);
    (a..=b).any(|d| run((x as usize + d).min(w - 1), true) || run((x as usize).saturating_sub(d), false))
}

/// ¿Es una barra lo que hay en (`x`, `y`)? La tinta sigue a los lados mucho más que una cabeza, y más que las dos de una segunda.
fn on_beam(clean: &[u8], w: usize, h: usize, x: f32, y: f32, sp: f32) -> bool {
    let far = (1.7 * sp) as usize;
    [-0.2f32, 0.0, 0.2].iter().all(|d| {
        let (row, col) = ((y + d * sp).max(0.0) as usize, x as usize);
        if row >= h || col >= w {
            return false;
        }
        let ink = |x: usize| clean[row * w + x] == 1;
        let right = (col..w.min(col + far)).take_while(|&x| ink(x)).count();
        let left = (0..col).rev().take(far).take_while(|&x| ink(x)).count();
        (right + left) as f32 >= 2.5 * sp || right.max(left) >= far - 1
    })
}

/// Con qué seguridad manda el modelo de `heads` sobre las reglas.
const SURE: f32 = 0.9;

/// En fotos y escaneos, un modelo mira cada mancha suelta del tamaño de un silencio y corrige a las reglas cuando está seguro.
fn recount_rests(comps: &[Comp], clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], rests: &mut Vec<Rest>) {
    type Area = (f32, f32, f32, f32);
    let mut spots: Vec<Vec<Area>> = vec![vec![]; staves.len()];
    for c in comps {
        let (x0, y0, x1, y1) = (c.x0 as f32, c.y0 as f32, c.x1 as f32, c.y1 as f32);
        let away = |s: &Staff| (s.top - (y0 + y1) / 2.0).max((y0 + y1) / 2.0 - s.bottom) / s.sp;
        let near = (0..staves.len()).filter(|&i| x0 >= staves[i].x0 && x1 <= staves[i].x1).min_by(|&a, &b| away(&staves[a]).total_cmp(&away(&staves[b])));
        let Some(i) = near.filter(|&i| staves[i].wavy && !staves[i].worn && away(&staves[i]) <= 5.0) else { continue };
        let sp = staves[i].sp;
        if x1 - x0 <= 2.4 * sp && y1 - y0 <= 4.8 * sp && (x1 - x0 + 1.0) * (y1 - y0 + 1.0) >= 0.04 * sp * sp {
            spots[i].push((x0, y0, x1, y1));
        }
    }
    for (i, mut list) in spots.into_iter().enumerate() {
        let (s, sp) = (&staves[i], staves[i].sp);
        // los trozos en que lo cortan las líneas borradas, uno debajo de otro, son el mismo
        list.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        let mut k = 0;
        while k < list.len() {
            let c = list[k];
            let same = |b: &Area| {
                c.2.min(b.2) - c.0.max(b.0) + 1.0 >= 0.5 * (c.2 - c.0 + 1.0).min(b.2 - b.0 + 1.0)
                    && (-0.5 * sp..=0.35 * sp).contains(&(b.1 - c.3))
                    && c.3.max(b.3) - c.1 <= 4.0 * sp
                    && c.2.max(b.2) - c.0.min(b.0) <= 2.4 * sp
            };
            match (k + 1..list.len()).find(|&j| same(&list[j])) {
                Some(j) => {
                    let b = list.remove(j);
                    list[k] = (c.0.min(b.0), c.1, c.2.max(b.2), c.3.max(b.3));
                }
                None => k += 1,
            }
        }
        for (x0, y0, x1, y1) in list {
            let (cw, ch) = (x1 - x0 + 1.0, y1 - y0 + 1.0);
            let inside = |x: f32, y: f32, m: f32| x >= x0 - m * sp && x <= x1 + m * sp && y >= y0 - m * sp && y <= y1 + m * sp;
            if cw < 0.4 * sp || ch < 0.25 * sp || ch <= 1.1 * sp && cw <= 0.7 * sp || notes.iter().any(|n| inside(n.x, n.y, 0.2)) {
                continue;
            }
            let (x, y) = ((x0 + x1 + 1.0) / 2.0, (y0 + y1 + 1.0) / 2.0);
            let sees = heads::rest(clean, bin, w, h, (x, y, ((s.bottom - y) / (sp / 2.0)).round() as i32), sp);
            let kind = (0..7).max_by(|&a, &b| sees[a].total_cmp(&sees[b])).unwrap();
            if sees[kind] < 0.9 && (sees[0] > 0.1 || sees[kind] < 0.5) {
                continue;
            }
            let old = rests.iter().position(|r| r.staff == i && inside(r.x, r.y, 0.2));
            let name = ["", "whole", "half", "quarter", "eighth", "sixteenth", "thirtysecond"][kind];
            match old {
                Some(j) if kind == 0 => {
                    rests.remove(j);
                }
                Some(j) if rests[j].kind != "thirtysecond" => rests[j].kind = name.to_string(),
                None if kind > 0 => {
                    let staccato = |d: &Comp| {
                        let (dx, dy) = ((d.x0 + d.x1) as f32 / 2.0, (d.y0 + d.y1) as f32 / 2.0);
                        notes.iter().any(|n| (n.x - dx).abs() < 0.25 * sp && (0.7..1.8).contains(&((n.y - dy).abs() / sp)))
                    };
                    let (dots, _) = count_dots(clean, bin, w, h, x1 as usize, y - 0.2 * sp, s, None, &staccato);
                    rests.push(Rest { staff: i, x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0, kind: name.to_string(), dots, tuplet: 0, lane: 0 });
                }
                _ => {}
            }
        }
    }
    rests.sort_by(|a, b| a.staff.cmp(&b.staff).then(a.x.total_cmp(&b.x)));
}

/// En fotos y escaneos, un modelo corrige los puntillos que ven las reglas cuando está seguro (los dobles no los toca).
fn recount_dots(clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    for n in notes.iter_mut() {
        let s = &staves[n.staff];
        if !s.wavy || s.worn || n.dots > 1 {
            continue;
        }
        let p = heads::dots(clean, bin, w, h, (n.x, s.bottom - n.step as f32 * s.sp / 2.0, n.step), s.sp);
        if p[1 - n.dots as usize] >= 0.85 {
            n.dots = 1 - n.dots;
        }
    }
}

/// En fotos y escaneos, el modelo de `flags` corrige las barras y los corchetes que cuentan las reglas cuando está seguro.
fn recount_beams(clean: &[u8], bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    let mut fixes: Vec<(usize, u8)> = Vec::new();
    for (i, n) in notes.iter().enumerate() {
        let s = &staves[n.staff];
        if !s.wavy || s.worn || n.hollow || !n.stem || n.dir == 0 {
            continue;
        }
        let (sp, up) = (s.sp, n.dir > 0);
        // (de un acorde, la nota más cercana a la punta)
        if notes.iter().any(|q| q.staff == n.staff && q.dir == n.dir && (q.x - n.x).abs() < 0.5 * sp && (0.3 * sp..4.5 * sp).contains(&((n.y - q.y) * n.dir as f32))) {
            continue;
        }
        let (_, stem) = stem_track(clean, w, h, n.x, n.y, up, sp);
        if stem.len() < 2 {
            continue;
        }
        let long = stem.len() as f32;
        let tip = if up { n.y - long } else { n.y + long };
        let at = stem[(stem.len() - 1).min((2.0 * sp) as usize)] as f32;
        let (beams, sure) = flags::count(&flags::patch(clean, bin, w, h, (at, tip, up), n.y, sp));
        if sure >= 0.9 && beams != n.beams.min(3) {
            fixes.push((i, beams));
        }
    }
    for (i, beams) in fixes {
        let (staff, dir, x, y, was) = (notes[i].staff, notes[i].dir, notes[i].x, notes[i].y, notes[i].beams);
        let sp = staves[staff].sp;
        for n in notes.iter_mut().filter(|n| n.staff == staff && n.dir == dir && n.beams == was && !n.hollow && (n.x - x).abs() < 0.5 * sp && (n.y - y).abs() < 6.0 * sp) {
            n.beams = beams;
        }
    }
}

/// La plica de la nota (`cx`, `cy`) en una foto o un escaneo, aunque esté cortada: desde qué distancia de la cabeza se ve sola y su borde
/// derecho a cada distancia, hasta la punta.
fn stem_track(clean: &[u8], w: usize, h: usize, cx: f32, cy: f32, up: bool, sp: f32) -> (usize, Vec<usize>) {
    // fila a la distancia `t` del centro de la cabeza, hacia la punta
    let row = |t: usize| if up { (cy as usize).checked_sub(t) } else { Some(cy as usize + t).filter(|&y| y < h) };
    let (xa, xb) = ((cx - 1.2 * sp).max(0.0) as usize, ((cx + 2.9 * sp) as usize).min(w - 1));
    let runs = |t: usize| row(t).map_or(vec![], |y| runs_in_row(clean, w, y, xa, xb));
    let wide = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32;
    let hold = (0.75 * sp) as usize;
    // la plica: (borde derecho en cada fila)
    let side = if up { cx + 0.3 * sp..=cx + 0.9 * sp } else { cx - 0.9 * sp..=cx - 0.3 * sp };
    let from = (0.9 * sp) as usize;
    let Some((t0, first)) = (from..from + sp as usize).find_map(|t| runs(t).into_iter().find(|r| wide(r) <= 0.42 * sp && side.contains(&((r.0 + r.1) as f32 / 2.0))).map(|r| (t, r))) else { return (0, vec![]) };
    // (el grueso de la plica sola: donde se le pega la raya no cuenta)
    let mut widths: Vec<usize> = (t0..t0 + (0.8 * sp) as usize).filter_map(|t| runs(t).into_iter().find(|r| r.0 <= first.1 + 1 && r.1 + 1 >= first.0)).map(|r| r.1 - r.0).collect();
    widths.sort();
    let slim = widths[widths.len() / 2];
    let mut stem = vec![first.1; t0 + 1];
    let (mut at, mut lost) = (first, 0);
    for t in t0 + 1..(8.0 * sp) as usize {
        let next = runs(t).into_iter().find(|r| r.0 <= at.1 + 1 && r.1 + 1 >= at.0);
        match next {
            Some(r) => {
                // (tras un corte grande tiene que seguir otro buen trozo: no es el puntillo de un calderón ni la letra de encima)
                if lost > hold / 2 && (1..(0.7 * sp) as usize).filter(|k| runs(t + k).iter().any(|q| q.0 <= r.1 + 1 && q.1 + 1 >= r.0)).count() < (0.55 * sp) as usize { break; }
                lost = 0;
                // (donde se ensancha es que le llega la raya o una línea del pentagrama)
                if wide(&r) <= 0.42 * sp { at = r; }
            }
            None => lost += 1,
        }
        if lost > (1.3 * sp) as usize { break; }
        stem.push(at.1.min(at.0 + slim + 1));
    }
    stem.truncate(stem.len() - lost);
    (t0, stem)
}

/// Se sigue la raya de fila en fila hacia la punta de la plica: se le va acercando poco a poco hasta tocarla. Una barra llega de
/// golpe, y la plica de la nota de al lado no se acerca.
fn slim_flag(clean: &[u8], w: usize, h: usize, cx: f32, cy: f32, up: bool, sp: f32, second: bool) -> bool {
    let (t0, stem) = stem_track(clean, w, h, cx, cy, up, sp);
    if (stem.len() as f32) < 2.2 * sp {
        return false;
    }
    let row = |t: usize| if up { (cy as usize).checked_sub(t) } else { Some(cy as usize + t).filter(|&y| y < h) };
    let (xa, xb) = ((cx - 1.2 * sp).max(0.0) as usize, ((cx + 2.9 * sp) as usize).min(w - 1));
    let runs = |t: usize| row(t).map_or(vec![], |y| runs_in_row(clean, w, y, xa, xb));
    let wide = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32;
    let hold = (0.75 * sp) as usize;
    if second {
        // (la letra de la canción puede tocar la punta y alargarla)
        let short = stem.len().min((3.8 * sp) as usize);
        return second_flag(clean, w, h, (cy, up, sp), &stem) || short < stem.len() && second_flag(clean, w, h, (cy, up, sp), &stem[..short]);
    }
    // la raya, desde cada sitio donde se ve separada de la plica
    let gap = |r: &(usize, usize), t: usize| r.0 as f32 - stem[t] as f32;
    let seed = |t: usize| runs(t).into_iter().find(|r| (0.4 * sp..=1.4 * sp).contains(&gap(r, t)) && (0.08 * sp..=0.5 * sp).contains(&wide(r)));
    let mut t = t0;
    while t < stem.len() {
        let Some(start) = seed(t) else { t += 1; continue };
        let (mut at, mut lost, mut last, mut slow, mut widest) = (start, 0, t, 0, gap(&start, t));
        for u in t + 1..stem.len() {
            // (una línea borrada deja un salto)
            let slack = 1 + lost.min((0.3 * sp) as usize);
            let next = runs(u).into_iter().filter(|r| r.0 <= at.1 + slack && r.1 + slack >= at.0).min_by_key(|r| r.0.abs_diff(at.0));
            let Some(r) = next else {
                lost += 1;
                if lost > hold { break; }
                continue;
            };
            lost = 0;
            let g = gap(&r, u);
            if r.1 as f32 > stem[u] as f32 + 1.9 * sp || g > 1.4 * sp {
                break;
            }
            if g <= 0.12 * sp {
                if (last - t) as f32 >= 1.0 * sp && slow as f32 >= 0.1 * sp && widest >= 0.5 * sp {
                    return true;
                }
                break;
            }
            if wide(&r) > 0.95 * sp {
                break;
            }
            widest = widest.max(g);
            slow += (g <= 0.75 * widest) as usize;
            (at, last) = (r, u);
        }
        t = last + 1;
    }
    false
}

/// En una foto, el corchete de una corchea pegada a la nota siguiente, con su plica, parece el ♮ de ésta. Entre las dos no caben el
/// corchete y un becuadro.
fn drop_flag_naturals(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note]) {
    let flagged = |p: &Note, sp: f32| -> Option<f32> {
        let y0 = p.y as usize;
        // (la plica: la columna de la derecha de la cabeza con más tinta seguida hacia arriba)
        let (len, x) = ((p.x + 0.35 * sp) as usize..=((p.x + 0.8 * sp) as usize).min(w - 1))
            .map(|x| ((0..y0.min(h - 1)).rev().take_while(|&y| bin[y * w + x] == 1).count(), x))
            .max_by_key(|q| q.0)?;
        let tip = y0.checked_sub(len)?;
        // (un corchete se acaba pronto; una barra sigue)
        let far = x + (1.2 * sp) as usize;
        let free = far < w && (tip.saturating_sub((0.3 * sp) as usize)..tip + sp as usize).filter(|&y| y < h && bin[y * w + far] == 1).count() as f32 <= 0.3 * sp;
        (len as f32 >= 2.2 * sp && free).then_some(x as f32)
    };
    // (un becuadro tiene dos palos rectos; el corchete se curva)
    let strokes = |from: f32, n: &Note, sp: f32| {
        let (ya, yb) = ((n.y - 1.5 * sp).max(0.0) as usize, ((n.y + 1.5 * sp) as usize).min(h - 1));
        let tall: Vec<usize> = (from as usize..(n.x - 0.62 * sp).max(from) as usize).filter(|&x| runs_in(bin, w, x, ya, yb).iter().any(|r| (r.1 - r.0 + 1) as f32 >= 1.15 * sp)).collect();
        tall.iter().any(|&a| tall.iter().any(|&b| b as f32 - a as f32 >= 0.35 * sp))
    };
    let drop: Vec<usize> = (0..notes.len())
        .filter(|&i| {
            let n = &notes[i];
            let s = &staves[n.staff];
            s.wavy && n.acc.as_deref() == Some("n") && notes.iter().any(|p| {
                p.staff == n.staff && p.dir == 1 && p.beams >= 1 && !p.hollow && (1.2..3.0).contains(&((n.x - p.x) / s.sp)) && (p.y - n.y).abs() < 3.0 * s.sp
                    && flagged(p, s.sp).is_some_and(|x| n.x - 0.6 * s.sp - x < 1.5 * s.sp && !strokes(x + 0.25 * s.sp, n, s.sp))
            })
        })
        .collect();
    for i in drop {
        notes[i].acc = None;
    }
}

/// Dos voces que nunca coinciden en la vertical (una blanca abajo; arriba, silencio y corcheas) se leían como una sola y el
/// compás salía largo. Se separan por el sentido de las plicas si así cada una llena justo el compás.
fn split_voices(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &mut [Note], rests: &mut [Rest]) {
    let bars = bar_slots(bin, w, h, staves, notes, rests);
    let any = |_: f32, _: f32| true;
    let groups: Vec<_> = bars.iter().map(|(_, slots)| triplet_groups(slots, &any)).collect();
    let Some(usual) = plain_length(&bars, &plain_bars(&bars, &groups)) else { return };
    let fits = |slots: &[Slot], gs: &[std::ops::Range<usize>]| {
        length_key(slots.iter().map(|s| s.value).sum::<f32>()) == usual || fit_triplets(slots, gs, usual, &length_key).is_some()
    };
    let mut tried: Vec<(usize, usize)> = Vec::new();
    let before: Vec<u8> = notes.iter().map(|n| n.lane).collect();
    for (((si, bar, lane), slots), gs) in bars.iter().zip(&groups) {
        let dir = |d: i8| slots.iter().flat_map(|s| &s.notes).any(|&i| notes[i].dir == d);
        let long = length_key(slots.iter().map(|s| s.value).sum::<f32>()) > usual;
        let one_staff = slots.iter().flat_map(|s| &s.notes).all(|&i| notes[i].staff == *si);
        if *lane == 0 && long && one_staff && dir(1) && dir(-1) && !dir(0) && !bars.iter().any(|b| b.0 == (*si, *bar, 1)) && !fits(slots, gs) {
            tried.push((*si, *bar));
        }
    }
    if tried.is_empty() {
        return;
    }
    let mut moved: Vec<((usize, usize), Vec<usize>, Vec<usize>)> = Vec::new();
    for (key, slots) in bars.iter().filter(|b| b.0 .2 == 0 && tried.contains(&(b.0 .0, b.0 .1))) {
        let mid = (staves[key.0].top + staves[key.0].bottom) / 2.0;
        let ns: Vec<usize> = slots.iter().flat_map(|s| s.notes.clone()).filter(|&i| notes[i].dir == -1).collect();
        let rs: Vec<usize> = slots.iter().flat_map(|s| s.rests.clone()).filter(|&i| rests[i].y >= mid).collect();
        ns.iter().for_each(|&i| notes[i].lane = 1);
        rs.iter().for_each(|&i| rests[i].lane = 1);
        moved.push(((key.0, key.1), ns, rs));
    }
    let after = bar_slots(bin, w, h, staves, notes, rests);
    for (at, ns, rs) in moved {
        let voice = |l: u8| after.iter().find(|b| b.0 == (at.0, at.1, l)).map(|b| &b.1).filter(|v| fits(v, &triplet_groups(v, &any)));
        // (las dos empiezan con el compás: si una va detrás de la otra son dos compases seguidos sin su barra)
        let good = matches!((voice(0), voice(1)), (Some(a), Some(b)) if (a[0].x - b[0].x).abs() < 2.0 * staves[at.0].sp);
        if !good {
            ns.iter().for_each(|&i| notes[i].lane = before[i]);
            rs.iter().for_each(|&i| rests[i].lane = 0);
        }
    }
}

/// Tresillos que no llevan cifra en ningún sitio: se sobrentienden porque otro pentagrama del sistema marca lo que dura el
/// compás. Devuelve las figuras que van así (en negras) y dónde empiezan; hacen falta dos compases que lo confirmen.
fn unwritten_triplets(bars: &[Bar], system: &[usize]) -> Vec<(f32, (usize, f32))> {
    let sum = |slots: &[Slot]| length_key(slots.iter().map(|s| s.value).sum::<f32>());
    let groups: Vec<_> = bars.iter().map(|(_, slots)| triplet_groups(slots, &|_, _| true)).collect();
    let plain = plain_bars(bars, &groups);
    let Some(usual) = plain_length(bars, &plain) else { return local_triplets(bars, system, &groups, &plain) };
    // (figura, compás, dónde empieza)
    let mut proof: Vec<(f32, usize, (usize, f32))> = Vec::new();
    for (i, ((si, bar, _), slots)) in bars.iter().enumerate() {
        let other = plain.iter().any(|&j| {
            let (sj, bj, _) = bars[j].0;
            sj != *si && system[sj] == system[*si] && bj == *bar && sum(&bars[j].1) == usual
        });
        if !other || sum(slots) <= usual {
            continue;
        }
        let fit = fit_triplets(slots, &groups[i], usual, &length_key).unwrap_or_default();
        if fit.iter().map(|g| g.len()).sum::<usize>() < slots.len() {
            continue; // sólo convence el compás hecho entero de grupos de tres
        }
        for g in fit {
            let least = slots[g.clone()].iter().map(|s| s.value).fold(f32::MAX, f32::min);
            proof.push((least, i, (system[*si], slots[g.start].x)));
        }
    }
    let mut out: Vec<(f32, (usize, f32))> = Vec::new();
    for &(v, first, at) in &proof {
        if out.iter().any(|o| (o.0 - v).abs() < 1e-3) {
            continue;
        }
        let same = || proof.iter().filter(|p| (p.0 - v).abs() < 1e-3);
        if same().any(|p| p.1 != first) {
            out.push((v, same().fold(at, |a, p| if p.2 < a { p.2 } else { a })));
        }
    }
    out
}

/// Lo mismo en una página con tan pocos compases que no se sabe lo que duran: vale si todo compás hecho entero de grupos de tres dura
/// justo vez y media lo que otro pentagrama del sistema, y ningún otro compás dura tanto (en 12/8 con un puntillo perdido, sí).
fn local_triplets(bars: &[Bar], system: &[usize], groups: &[Vec<std::ops::Range<usize>>], plain: &[usize]) -> Vec<(f32, (usize, f32))> {
    let sum = |i: usize| length_key(bars[i].1.iter().map(|s| s.value).sum::<f32>());
    let mut out: Vec<(f32, (usize, f32), usize)> = Vec::new();
    for (i, ((si, bar, _), slots)) in bars.iter().enumerate() {
        let own = sum(i);
        if groups[i].iter().map(|g| g.len()).sum::<usize>() != slots.len() {
            continue;
        }
        let beside: Vec<i32> = plain.iter().filter(|&&j| bars[j].0 .0 != *si && system[bars[j].0 .0] == system[*si] && bars[j].0 .1 == *bar).map(|&j| sum(j)).collect();
        if beside.is_empty() || beside.iter().any(|&k| k % 48 != 0 || k * 3 != own * 2) || plain.iter().any(|&j| sum(j) == own) {
            return vec![];
        }
        let least = slots.iter().map(|s| s.value).fold(f32::MAX, f32::min);
        match out.iter_mut().find(|o| (o.0 - least).abs() < 1e-3) {
            Some(o) => o.2 += groups[i].len(),
            None => out.push((least, (system[*si], slots[0].x), groups[i].len())),
        }
    }
    out.into_iter().filter(|o| o.2 >= 4).map(|o| (o.0, o.1)).collect()
}

/// ¿Empieza el grupo donde acabó el anterior o después? Si es así, apunta dónde acaba.
fn starts_after(g: &std::ops::Range<usize>, end: &mut usize) -> bool {
    let free = g.start >= *end;
    if free {
        *end = g.end;
    }
    free
}

/// ¿Forman el silencio (o la nota suelta) y las dos (o cinco) notas barradas de su lado tres (o seis) figuras iguales?
fn equal_with_lone(lone: &Slot, pair: &[Slot]) -> bool {
    // (una nota mucho más lejos del grupo que las del grupo entre sí no es suya: entre medias falta algo)
    let (first, last) = (pair[0].x, pair[pair.len() - 1].x);
    let gap = if lone.x < first { first - lone.x } else { lone.x - last };
    let even = lone.notes.is_empty() || gap <= 1.8 * (last - first) / (pair.len() - 1) as f32;
    even && lone.tuplet == 0
        && pair.iter().all(|s| s.tuplet == 0 && (s.value - lone.value).abs() < 1e-3)
}

/// ¿Es tres veces una figura simple (3 corcheas, 6 semicorcheas…)?
fn is_triple(sum: f32) -> bool {
    let unit = (sum / 3.0).log2();
    sum > 0.0 && (unit - unit.round()).abs() < 1e-3
}

/// Grupos que hay que leer como tresillos para que el compás dure `want`. Cada uno ha de empezar en su parte del compás.
/// Si hay varias maneras se prefiere la que convierte más grupos; None si no hay ninguna.
fn fit_triplets(slots: &[Slot], groups: &[std::ops::Range<usize>], want: i32, key: &dyn Fn(f32) -> i32) -> Option<Vec<std::ops::Range<usize>>> {
    if groups.is_empty() || groups.len() > 12 {
        return None;
    }
    let mut best: Option<Vec<std::ops::Range<usize>>> = None;
    for mask in 1u32..1 << groups.len() {
        if best.as_ref().is_some_and(|b| b.len() as u32 >= mask.count_ones()) {
            continue;
        }
        let (mut t, mut k, mut ok, mut used) = (0.0f32, 0, true, 0);
        while k < slots.len() && ok {
            match groups.iter().enumerate().find(|(g, r)| r.start == k && mask >> g & 1 == 1) {
                Some((_, r)) => {
                    let len = slots[r.clone()].iter().map(|s| s.value).sum::<f32>() * 2.0 / 3.0;
                    let part = len.min(1.0);
                    ok = (t / part - (t / part).round()).abs() < 1e-2;
                    t += len;
                    k = r.end;
                    used += 1;
                }
                None => {
                    t += slots[k].value;
                    k += 1;
                }
            }
        }
        // (dos grupos que se pisan no valen a la vez)
        if ok && used == mask.count_ones() && key(t) == want {
            best = Some(groups.iter().enumerate().filter(|(g, _)| mask >> g & 1 == 1).map(|(_, r)| r.clone()).collect());
        }
    }
    best
}

/// Figuras de cada voz de cada compás, en orden: ((pentagrama, compás, voz), figuras).
fn bar_slots(bin: &[u8], w: usize, h: usize, staves: &[Staff], notes: &[Note], rests: &[Rest]) -> Vec<Bar> {
    let bar_of = |si: usize, x: f32| {
        let mut n = 0;
        let mut last = f32::MIN;
        let mut bars = staves[si].barlines.clone();
        bars.sort_by(f32::total_cmp);
        // (una barra doble cuenta una vez)
        for b in bars.into_iter().filter(|&b| b < x) {
            if b - last > 1.2 * staves[si].sp {
                n += 1;
            }
            last = b;
        }
        n
    };
    // plica de cada nota: las cabezas de un acorde la comparten, aunque una segunda quede al otro lado
    let stems: Vec<Option<(usize, usize, usize)>> = notes
        .iter()
        .map(|n| {
            if n.stem { voice_stem(bin, w, h, n, staves[n.staff].sp) } else { None }
        })
        .collect();
    let same_stem = |i: usize, j: usize| matches!((stems[i], stems[j]), (Some(a), Some(b)) if a.0.abs_diff(b.0) <= 3 && notes[i].dir == notes[j].dir);
    // (en una edición antigua, la plica metida entre las dos cabezas de una segunda no siempre se sigue desde las dos: la de la derecha es
    // la de arriba, y están más juntas que dos notas seguidas)
    let second = |i: usize, j: usize| {
        let (a, b) = (&notes[j], &notes[i]);
        b.step == a.step + 1 && a.dir == b.dir && a.dir != 0 && a.beams == b.beams && a.hollow == b.hollow && b.x - a.x < 1.12 * staves[a.staff].sp
    };
    let mut out: std::collections::BTreeMap<(usize, usize, u8), Vec<Slot>> = std::collections::BTreeMap::new();
    let mut order: Vec<(f32, bool, usize)> = notes.iter().enumerate().map(|(i, n)| (n.x, true, i)).collect();
    order.extend(rests.iter().enumerate().map(|(i, r)| (r.x, false, i)));
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let part = |t: u8| match t { 2 => 1.5, 3 | 6 => 2.0 / 3.0, 4 => 0.75, 5 => 0.8, 7 => 4.0 / 7.0, 9 => 8.0 / 9.0, 34 => 4.0 / 3.0, 46 => 1.5, 53 => 0.6, 56 => 1.2, 21 => 0.5, 76 => 6.0 / 7.0, _ => 1.0 };
    for (x, is_note, i) in order {
        let (si, lane, tuplet) = if is_note { (notes[i].staff, notes[i].lane, notes[i].tuplet) } else { (rests[i].staff, rests[i].lane, rests[i].tuplet) };
        let value = part(tuplet) * if is_note { note_value(&notes[i]) } else { rest_value(&rests[i]) };
        let slots = out.entry((si, bar_of(si, x), lane)).or_default();
        match slots.last_mut() {
            Some(last) if is_note && !last.notes.is_empty() && (x - last.x < 0.5 * staves[si].sp || x - last.x < 1.5 * staves[si].sp && last.notes.iter().any(|&j| same_stem(i, j) || second(i, j))) => {
                last.notes.push(i);
                last.value = last.value.min(value);
            }
            // (el mismo silencio, impreso una vez para cada voz)
            Some(last) if !is_note && last.notes.is_empty() && x - last.x < 0.5 * staves[si].sp && (last.value - value).abs() < 1e-3 => last.rests.push(i),
            _ => slots.push(Slot { x, value, tuplet, notes: if is_note { vec![i] } else { vec![] }, rests: if is_note { vec![] } else { vec![i] }, joined: false }),
        }
    }
    // punta de la plica de una figura con barra, y si la plica va hacia arriba
    let tip = |s: &Slot| -> Option<((usize, usize), bool)> {
        // (la blanca que es también la primera nota de un grupo tiene la plica en la barra)
        let &i = s.notes.iter().find(|&&i| !notes[i].hollow && notes[i].beams >= 1 && notes[i].dir != 0).or_else(|| s.notes.iter().find(|&&i| notes[i].hollow && notes[i].stem && notes[i].dir != 0))?;
        stems[i].map(|(c, a, b)| ((c, if notes[i].dir > 0 { a } else { b }), s.notes.iter().any(|&i| notes[i].dir > 0)))
    };
    let beamed = |p: &Slot, q: &Slot, sp: f32| -> bool {
        let (Some((a, a_up)), Some((b, b_up))) = (tip(p), tip(q)) else { return false };
        // (una articulación pegada a la punta de una plica la alarga: se prueba también algo más adentro)
        let inward = |t: (usize, usize), up: bool, d: usize| (t.0, if up { t.1 + d } else { t.1.saturating_sub(d) });
        beam_between(bin, w, h, a, b, sp)
            || (1..=3).any(|q| {
                let d = (q as f32 * 0.5 * sp) as usize;
                beam_between(bin, w, h, inward(a, a_up, d), b, sp) || beam_between(bin, w, h, a, inward(b, b_up, d), sp)
            })
    };
    let join = |slots: &mut [Slot], sp: f32| {
        for k in 1..slots.len() {
            slots[k].joined = beamed(&slots[k - 1], &slots[k], sp);
        }
    };
    for ((si, _, _), slots) in out.iter_mut() {
        join(slots, staves[*si].sp);
    }
    // Una voz que salta de una mano a la otra bajo la misma barra (arpegios de piano): los dos pentagramas forman una sola línea
    let keys: Vec<(usize, usize, u8)> = out.keys().copied().collect();
    for &(si, bar, lane) in keys.iter().filter(|k| staves[k.0].joined && k.0 + 1 < staves.len()) {
        for low in [0, 1].map(|l| (si + 1, bar, l)) {
            let (Some(a), Some(b)) = (out.get(&(si, bar, lane)), out.get(&low)) else { continue };
            let sp = staves[si].sp;
            let crosses = a.iter().any(|p| b.iter().any(|q| (p.x - q.x).abs() < 8.0 * sp && if p.x < q.x { beamed(p, q, sp) } else { beamed(q, p, sp) }));
            if !crosses {
                continue;
            }
            // (las blancas y los silencios que coinciden con una nota son de otra voz)
            let mut line: Vec<Slot> = a.iter().chain(b).filter(|s| !s.notes.iter().any(|&i| notes[i].hollow)).cloned().collect();
            line.sort_by(|p, q| p.x.total_cmp(&q.x));
            let at: Vec<f32> = line.iter().filter(|s| s.rests.is_empty()).map(|s| s.x).collect();
            line.retain(|s| s.rests.is_empty() || !at.iter().any(|x| (x - s.x).abs() < 1.2 * sp));
            if line.windows(2).any(|p| p[1].x - p[0].x < 0.5 * sp) {
                continue; // suenan a la vez: son dos voces
            }
            join(&mut line, sp);
            out.remove(&low);
            out.insert((si, bar, lane), line);
            break;
        }
    }
    out.into_iter().collect()
}

/// ¿Hay un «3» en cursiva en el centro de una barra, cruzado por una ligadura? Está toda la tinta de la cifra, y la que sobra es la de un
/// solo trazo fino que sale de ella por los dos lados.
fn crossed_three(comps: &[Comp], clean: &[u8], w: usize, h: usize, (mid, edge): (f32, f32), above: bool, sp: f32) -> bool {
    let (ya, yb) = if above { (edge - 3.2 * sp, edge - 0.2 * sp) } else { (edge + 0.2 * sp, edge + 3.2 * sp) };
    // (la ligadura: una mancha ancha que pasa por ahí)
    let slur = comps.iter().any(|c| (c.x1 - c.x0) as f32 >= 3.0 * sp && (c.x0 as f32) < mid && c.x1 as f32 > mid && (c.y0 as f32) < yb && c.y1 as f32 > ya);
    if !slur || ya < 0.0 || yb >= h as f32 || mid < 2.0 * sp || mid + 2.0 * sp >= w as f32 {
        return false;
    }
    // (y que pase por la cifra: una barra con sus plicas también es ancha, y debajo puede ir la letra de la canción, con más letras en el
    // mismo renglón)
    // (y si la cifra es una mancha suelta, no la cruza nada: es una letra, como la «D» de un acorde)
    let loose = |t: &Comp| {
        let (tw, slack) = (t.x1 - t.x0, (0.2 * sp) as usize);
        comps.iter().any(|c| c.x0 <= t.x0 + slack && c.x1 + slack >= t.x1 && c.y0 <= t.y0 + slack && c.y1 + slack >= t.y1 && c.x1 - c.x0 <= tw + (0.7 * sp) as usize && ((c.y1 - c.y0) as f32) < 1.9 * sp)
    };
    let through = |t: &Comp| {
        !loose(t) && comps.iter().any(|c| (c.x1 - c.x0) as f32 >= 3.0 * sp && c.x0 < t.x1 && c.x1 > t.x0 && c.y0 <= t.y1 && c.y1 >= t.y0)
            || !loose(t) && comps.iter().filter(|c| {
                let ch = (c.y1 - c.y0 + 1) as f32;
                (0.6 * sp..1.9 * sp).contains(&ch) && (c.x1 - c.x0 + 1) as f32 >= 0.4 * sp && c.y1.abs_diff(t.y1) as f32 <= 0.2 * sp && (c.x0 as f32 - t.x1 as f32).max(t.x0 as f32 - c.x1 as f32) < 7.0 * sp && (c.x0 > t.x1 || c.x1 < t.x0)
            }).count() < 3
    };
    [0.45, 0.25].iter().any(|&k| crossed_three_at(clean, w, h, (mid, k * sp), (ya, yb), sp).is_some_and(|t| through(&t)))
}

/// Caja del «3» cruzado por un trazo fino, con el centro a menos de `reach` de `mid` y entero entre las alturas `ya` e `yb`
/// (con el sitio más seguro, el del corchete, se pide menos parecido).
fn crossed_three_at(clean: &[u8], w: usize, h: usize, (mid, reach): (f32, f32), (ya, yb): (f32, f32), sp: f32) -> Option<Comp> {
    let ink = |x: usize, y: usize| clean[y * w + x] == 1;
    let sizes: Vec<(usize, usize)> = [1.25f32, 1.35, 1.45].iter().flat_map(|&a| [0.62f32, 0.7, 0.78].map(|b| ((a * b * sp).round() as usize, (a * sp).round() as usize))).collect();
    sizes.iter().find_map(|&(cw, ch)| {
        let xs = (mid - reach - cw as f32 / 2.0) as usize..=(mid + reach - cw as f32 / 2.0) as usize;
        xs.into_iter().find_map(|x0| {
            (ya as usize..=(yb as usize).saturating_sub(ch)).find_map(|y0| {
                // el marco de la caja, un poco más afuera, sólo lo cruza el trazo: dos veces y con poca tinta
                let m = (0.2 * sp).round() as usize;
                let (a, b, t, u) = (x0 - m, x0 + cw - 1 + m, y0.saturating_sub(m), (y0 + ch - 1 + m).min(h - 1));
                let ring = (a..b).map(|x| ink(x, t)).chain((t..u).map(|y| ink(b, y))).chain((a + 1..=b).rev().map(|x| ink(x, u))).chain((t + 1..=u).rev().map(|y| ink(a, y)));
                // (lo primero, porque descarta casi todos los sitios y cuesta menos que comparar los dibujos)
                let (mut cuts, mut inked, mut was) = (0, 0, ink(a, t + 1));
                for q in ring {
                    cuts += (q && !was) as usize;
                    inked += q as usize;
                    was = q;
                    if cuts > 2 || inked as f32 > 0.9 * sp {
                        return None;
                    }
                }
                if cuts != 2 && !(cuts == 1 && reach < 0.3 * sp) {
                    return None;
                }
                let c = Comp { x0, x1: x0 + cw - 1, y0, y1: y0 + ch - 1, area: 1, sx: 0.0, sy: 0.0, wide_scan: false };
                let rows = digit_rows(clean, w, &c);
                let gap = |t: &[u16; 14]| t.iter().zip(&rows).fold((0, 0), |(m, e), (t, r)| (m + (t & !r).count_ones(), e + (r & !t).count_ones()));
                let near = DIGITS.iter().filter(|(d, _)| *d == 3).map(|(_, t)| gap(t)).filter(|g| (g.0 <= 9 && g.1 <= 34) || (reach < 0.3 * sp && 2 * g.0 + g.1 <= 42)).min_by_key(|g| 2 * g.0 + g.1);
                let own = near?;
                // (y a ninguna otra cifra se parece más)
                if DIGITS.iter().filter(|(d, _)| *d != 3).any(|(_, t)| { let g = gap(t); 2 * g.0 + g.1 <= 2 * own.0 + own.1 + 8 }) {
                    return None;
                }
                Some(c)
            })
        })
    })
}

/// Los «3» con corchete a los que cruza una ligadura que además toca el corchete: se buscan por el hueco que deja la raya en medio.
fn threes_in_brackets(clean: &[u8], bin: &[u8], w: usize, sp: f32) -> Vec<Comp> {
    let h = clean.len() / w;
    let mut out: Vec<Comp> = Vec::new();
    for y in (1.5 * sp) as usize..h.saturating_sub((1.5 * sp) as usize) {
        let row = &clean[y * w..(y + 1) * w];
        let (mut x, mut last) = (0, None::<usize>);
        while x < w {
            if row[x] == 0 {
                x += 1;
                continue;
            }
            let end = (x..w).find(|&q| row[q] == 0).unwrap_or(w) - 1;
            if (end - x) as f32 >= 1.0 * sp {
                if let Some(e) = last.filter(|&e| (1.1 * sp..=2.6 * sp).contains(&((x - e) as f32))) {
                    let mid = (e + x) as f32 / 2.0;
                    let seen = out.iter().any(|c| (c.x0 as f32) < mid && c.x1 as f32 > mid && c.y0 < y && c.y1 > y);
                    let found = if seen || mid < 2.0 * sp || mid + 2.0 * sp >= w as f32 { None } else { crossed_three_at(clean, w, h, (mid, 0.25 * sp), (y as f32 - 0.95 * sp, y as f32 + 0.95 * sp), sp) };
                    out.extend(found.filter(|c| tuplet_bracket(bin, w, c, sp).is_some_and(|(l, r, _)| r - l >= 3.0 * sp && ((l + r) / 2.0 - mid).abs() <= 1.2 * sp)));
                }
                last = Some(end);
            }
            x = end + 1;
        }
    }
    out
}

/// ♯ a la izquierda de una nota (que empieza en la columna `edge`), a su altura, aunque sus palos toquen una ligadura o una barra: dos
/// palos finos, y dos franjas que se ven igual a la izquierda de los dos, entre ellos y a su derecha.
fn tied_sharp(clean: &[u8], w: usize, h: usize, edge: usize, y: f32, sp: f32) -> Option<Sign> {
    let (xa, xb) = (edge.checked_sub((2.2 * sp) as usize)?, edge.saturating_sub(1));
    let (ya, yb) = ((y - 1.35 * sp).max(0.0) as usize, ((y + 1.35 * sp) as usize).min(h - 1));
    // (centro de las dos franjas de una columna)
    let bars = |x: usize| -> Option<(f32, f32)> {
        let v: Vec<(usize, usize)> = runs_in(clean, w, x, ya, yb).into_iter().filter(|r| (r.1 - r.0 + 1) as f32 >= 0.2 * sp).collect();
        let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
        let ok = v.len() == 2 && v.iter().all(|r| (r.1 - r.0 + 1) as f32 <= 0.75 * sp) && (0.75 * sp..=1.3 * sp).contains(&(mid(v[1]) - mid(v[0])));
        ok.then(|| (mid(v[0]), mid(v[1])))
    };
    // (las filas en las que sólo están los dos palos: por encima y por debajo de las dos franjas)
    let poles = |q: usize| -> Option<(f32, f32)> {
        let v = runs_in_row(clean, w, q, xa, xb);
        let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
        let thin = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32 <= 0.3 * sp;
        v.windows(2).find(|p| p.iter().all(thin) && (0.28 * sp..=0.48 * sp).contains(&(mid(p[1]) - mid(p[0])))).map(|p| (mid(p[0]), mid(p[1])))
    };
    let at = |k: f32| (y + k * sp) as usize;
    let some = |a: f32, b: f32| (at(a)..=at(b).min(h - 1)).filter_map(poles).collect::<Vec<_>>();
    let (up, down) = (some(-1.3, -0.95), some(0.95, 1.3));
    // (de letra manuscrita se inclinan un poco: arriba van más a la derecha)
    let middle = |v: &[(f32, f32)]| {
        let mut v = v.to_vec();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v[v.len() / 2]
    };
    if up.len() < 2 || down.len() < 2 {
        return None;
    }
    let (p, q) = (middle(&up), middle(&down));
    if !(-0.1 * sp..=0.35 * sp).contains(&(p.0 - q.0)) || !(-0.1 * sp..=0.35 * sp).contains(&(p.1 - q.1)) {
        return None;
    }
    let (l, r) = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    let near = |x: f32| bars(x.round().max(0.0) as usize);
    let (a, c) = (near(l - 0.27 * sp)?, near(r + 0.27 * sp)?);
    // (en medio, donde los palos rozan, basta con que las franjas sigan y con un blanco entre las dos)
    let (top, foot) = ((a.0 + c.0) / 2.0, (a.1 + c.1) / 2.0);
    let across = |x: usize| {
        let ink = |q: f32| clean[q.round() as usize * w + x] == 1;
        let blank = (top as usize..=foot as usize).collect::<Vec<_>>();
        ink(top) && ink(foot) && blank.chunk_by(|a, b| clean[a * w + x] == clean[b * w + x]).any(|g| clean[g[0] * w + x] == 0 && g.len() as f32 >= 0.14 * sp)
    };
    let m = ((l + r) / 2.0).round() as usize;
    let center = (top + foot) / 2.0;
    // (suben hacia la derecha)
    let rises = (0.1 * sp..=0.7 * sp).contains(&(a.0 - c.0)) && (0.1 * sp..=0.7 * sp).contains(&(a.1 - c.1));
    ((center - y).abs() <= 0.35 * sp && rises && (m - 1..=m + 1).any(across)).then(|| Sign { x0: (l - 0.35 * sp) as usize, x1: (r + 0.35 * sp) as usize, center, kind: "#", half: 0 })
}

/// ♮ con los palos mellados justo a la izquierda de una nota, a su altura: las dos franjas enteras, el hueco entre ellas, el palo izquierdo
/// sólo por arriba y el derecho sólo por abajo, contando la mayoría de sus píxeles. Devuelve la columna del palo izquierdo.
fn blurred_natural(bin: &[u8], clean: &[u8], w: usize, h: usize, edge: usize, y: f32, sp: f32) -> Option<f32> {
    if (edge as f32) < 2.5 * sp || y < 2.0 * sp || y + 2.0 * sp >= h as f32 || edge >= w {
        return None;
    }
    // parte de las filas, entre dos alturas, con tinta en alguna columna de `x` - `m` a `x` + `m`
    let part = |img: &[u8], c: f32, a: f32, b: f32, x: f32, m: usize| {
        let (ya, yb) = ((c + a * sp).round() as usize, (c + b * sp).round() as usize);
        let x = x.round() as usize;
        let n = (ya..=yb).filter(|&q| (x - m..=x + m).any(|p| img[q * w + p.min(w - 1)] == 1)).count();
        n as f32 / (yb + 1 - ya) as f32
    };
    let (from, to) = ((edge as f32 - 1.75 * sp) as usize, (edge as f32 - 0.6 * sp) as usize);
    (from..=to).find_map(|l| {
        let l = l as f32;
        ((0.42 * sp).round() as usize..=(0.62 * sp).round() as usize).any(|d| {
            let r = l + d as f32;
            let m = (l + r) / 2.0;
            r <= edge as f32 - 0.1 * sp && (-2..=2).any(|k| {
                let c = y + k as f32 * 0.1 * sp;
                let solid = [-0.5f32, 0.5].iter().all(|&b| [l + 0.2 * sp, m, r - 0.2 * sp].iter().all(|&x| part(bin, c, b - 0.1, b + 0.1, x, 0) >= 0.99));
                solid
                    && part(clean, c, -0.12, 0.12, m, 0) <= 0.35
                    && part(bin, c, -0.15, 0.15, l, 1) >= 0.75
                    && part(bin, c, -0.15, 0.15, r, 1) >= 0.75
                    && part(bin, c, -1.25, -0.85, l, 1) >= 0.8
                    && part(bin, c, 0.85, 1.25, r, 1) >= 0.8
                    && part(clean, c, -1.3, -0.95, r, 1) <= 0.2
                    && part(clean, c, 0.95, 1.3, l, 1) <= 0.2
                    && part(clean, c, -0.6, 0.6, l - 0.32 * sp, 0) <= 0.3
            })
        }).then_some(l)
    })
}

/// Como `tied_sharp`, un ♮: el palo izquierdo sube, el derecho baja, y las dos franjas sólo están entre ellos.
fn tied_natural(clean: &[u8], w: usize, h: usize, edge: usize, y: f32, sp: f32) -> Option<Sign> {
    let (xa, xb) = (edge.checked_sub((2.4 * sp) as usize)?, edge.saturating_sub(1));
    let (ya, yb) = ((y - 1.45 * sp).max(0.0) as usize, ((y + 1.45 * sp) as usize).min(h - 1));
    if yb <= ya + 2 {
        return None;
    }
    let mid = |r: (usize, usize)| (r.0 + r.1) as f32 / 2.0;
    let thin = |r: &(usize, usize)| (r.1 - r.0 + 1) as f32 <= 0.3 * sp;
    let row = |q: usize| runs_in_row(clean, w, q, xa, xb);
    let at = |k: f32| ((y + k * sp).max(0.0) as usize).min(h - 1);
    // entre las franjas, los dos palos
    let pairs: Vec<(f32, f32)> = (at(-0.25)..=at(0.25)).filter_map(|q| {
        row(q).windows(2).rev().find(|p| p.iter().all(thin) && (0.35 * sp..=0.75 * sp).contains(&(mid(p[1]) - mid(p[0])))).map(|p| (mid(p[0]), mid(p[1])))
    }).collect();
    if (pairs.len() as f32) < 0.15 * sp {
        return None;
    }
    let (l, r) = pairs[pairs.len() / 2];
    // por encima sólo sigue el izquierdo, y por debajo sólo el derecho
    let slack = 0.2 * sp;
    let only = |a: f32, b: f32, own: f32, other: f32| {
        let rows = at(a)..=at(b);
        let n = rows.clone().count();
        let ok = rows.filter(|&q| {
            let v = row(q);
            v.iter().any(|t| thin(t) && (mid(*t) - own).abs() <= slack) && !v.iter().any(|t| t.0 as f32 <= other + 0.1 * sp && t.1 as f32 >= other - 0.1 * sp)
        }).count();
        ok * 4 >= n * 3
    };
    if !only(-1.4, -1.05, l, r) || !only(1.05, 1.4, r, l) {
        return None;
    }
    let bars = |x: f32| -> Vec<(usize, usize)> { runs_in(clean, w, x.round() as usize, ya, yb).into_iter().filter(|t| (t.1 - t.0 + 1) as f32 >= 0.2 * sp).collect() };
    let v = bars((l + r) / 2.0);
    let two = v.len() == 2 && v.iter().all(|t| (t.1 - t.0 + 1) as f32 <= 0.75 * sp) && (0.7 * sp..=1.3 * sp).contains(&(mid(v[1]) - mid(v[0])));
    if !two || ((mid(v[0]) + mid(v[1])) / 2.0 - y).abs() > 0.35 * sp {
        return None;
    }
    // (las franjas no asoman por fuera de los palos: eso es un ♯)
    let out = |x: f32| v.iter().any(|t| (t.0..=t.1).filter(|&q| clean[q * w + x.max(0.0) as usize] == 1).count() * 2 > t.1 - t.0 + 1);
    if out(l - 0.3 * sp) || out(r + 0.3 * sp) {
        return None;
    }
    Some(Sign { x0: (l - 0.1 * sp) as usize, x1: (r + 0.1 * sp) as usize, center: (mid(v[0]) + mid(v[1])) / 2.0, kind: "n", half: 0 })
}

/// ¿Tiene la cabeza una plica de cada voz, la de arriba a la derecha y la de abajo a la izquierda?
fn both_stems(bin: &[u8], w: usize, h: usize, n: &Note, sp: f32) -> bool {
    let (x, y) = (n.x, n.y);
    let run = |a: f32, b: f32| stem_run(bin, w, h, a.max(0.0) as usize, b.max(0.0) as usize, y, sp);
    run(x + 0.3 * sp, x + 0.8 * sp).is_some_and(|s| y - s.1 as f32 >= 2.0 * sp) && run(x - 0.8 * sp, x - 0.3 * sp).is_some_and(|s| s.2 as f32 - y >= 2.0 * sp)
}

/// Plica de una nota: (columna, arriba, abajo). Con dos voces en la misma cabeza hay una a cada lado, y vale la de su sentido.
fn voice_stem(bin: &[u8], w: usize, h: usize, n: &Note, sp: f32) -> Option<(usize, usize, usize)> {
    // (la cabeza mide unos 1,3 espacios de ancho)
    let half = 0.65 * sp;
    let run = |a: f32, b: f32| stem_run(bin, w, h, a.max(0.0) as usize, b as usize, n.y, sp);
    let right_way = |s: &(usize, usize, usize)| if n.dir > 0 { n.y - s.1 as f32 >= 2.0 * sp } else { s.2 as f32 - n.y >= 2.0 * sp };
    let any = run(n.x - half, n.x + half);
    if n.dir == 0 || any.as_ref().is_some_and(right_way) {
        return any;
    }
    let own = if n.dir > 0 { run(n.x + 0.3 * sp, n.x + half + 0.15 * sp) } else { run(n.x - half - 0.15 * sp, n.x - 0.3 * sp) };
    own.filter(right_way).or(any)
}

/// ¿Une una barra las puntas de dos plicas? Tiene que haber tinta gruesa todo a lo largo de la recta que va de una a otra.
fn beam_between(bin: &[u8], w: usize, h: usize, a: (usize, usize), b: (usize, usize), sp: f32) -> bool {
    if b.0 <= a.0 + 2 {
        return false;
    }
    let near = (0.6 * sp) as isize;
    (a.0 + 2..b.0 - 1).all(|x| {
        let f = (x - a.0) as f32 / (b.0 - a.0) as f32;
        let y = (a.1 as f32 + f * (b.1 as f32 - a.1 as f32)).round() as isize;
        let (mut run, mut longest) = (0usize, 0usize);
        for q in (y - near).max(0)..=(y + near).min(h as isize - 1) {
            run = if bin[q as usize * w + x] == 1 { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        longest as f32 >= 0.3 * sp
    })
}

// ------------------------------------------------------- repeticiones y casillas

/// Como `dot_at`; skip = -1 / +1 no exige blanco a la izquierda / derecha (punto de repetición pegado a la barra).
fn dot_at_side(clean: &[u8], w: usize, h: usize, cx: f32, cy: f32, sp: f32, skip: i32) -> bool {
    // los puntos de repetición pueden ser más pequeños que un puntillo: ventana algo menor
    let r = ((if skip != 0 { 0.22 } else { 0.28 }) * sp).max(1.5);
    let (mut dark, mut tot) = (0u32, 0u32);
    let mut y = cy - r;
    while y <= cy + r {
        let mut x = cx - r;
        while x <= cx + r {
            let (xi, yi) = (x.round() as isize, y.round() as isize);
            if xi >= 0 && yi >= 0 && (xi as usize) < w && (yi as usize) < h {
                tot += 1;
                if clean[yi as usize * w + xi as usize] == 1 { dark += 1; }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    if !(tot > 0 && dark as f32 / tot as f32 >= 0.55) {
        return false;
    }
    // aislado: a ambos lados del punto (a una distancia corta) no hay tinta; así se distingue de una barra
    let g = (r + 2.0).round() as isize;
    let (xi, yi) = (cx.round() as isize, cy.round() as isize);
    for dx in [-g, g] {
        if skip != 0 && (dx > 0) == (skip > 0) {
            continue;
        }
        let xx = xi + dx;
        if xx >= 0 && (xx as usize) < w && clean[yi as usize * w + xx as usize] == 1 {
            return false;
        }
    }
    for dy in [-g, g] {
        let yy = yi + dy;
        if yy >= 0 && (yy as usize) < h && clean[yy as usize * w + xi as usize] == 1 {
            return false;
        }
    }
    true
}

/// ¿Hay una repetición :| justo a la derecha de `x1`? Sus dos puntos caen donde se buscan los puntillos.
fn repeat_near(s: &Staff, x1: usize) -> bool {
    let x1 = x1 as f32;
    s.repeats.iter().any(|(bx, k)| k == "end" && *bx > x1 && *bx - x1 < 2.6 * s.sp)
}

/// Dos puntos en los espacios centrales junto a una barra: |: (a la derecha) o :| (a la izquierda).
fn find_repeats(clean: &[u8], w: usize, h: usize, s: &Staff) -> Vec<(f32, String)> {
    let sp = s.sp;
    let (y1, y2) = (s.top + 1.5 * sp, s.top + 2.5 * sp);
    let mut out: Vec<(f32, String)> = Vec::new();
    let mut bl = s.barlines.clone();
    bl.push(s.x0);
    bl.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut groups: Vec<(f32, f32)> = Vec::new();
    for &x in &bl {
        match groups.last_mut() {
            Some(g) if x - g.1 <= 1.4 * sp => g.1 = x,
            _ => groups.push((x, x)),
        }
    }
    // junto a una sola barra fina no hay repetición: son los puntillos de un acorde
    let (ya, yb) = (s.top.max(0.0) as usize, (s.bottom as usize).min(h - 1));
    let single = |gl: f32, gr: f32| {
        let (xa, xb) = ((gl - 1.3 * sp).max(0.0) as usize, ((gr + 1.3 * sp) as usize).min(w - 1));
        let full = |x: usize| (ya..=yb).filter(|&y| clean[y * w + x] == 1).count() * 10 >= (yb - ya) * 7;
        !s.wavy && !s.worn && gr - gl < 0.3 * sp && ((xa..=xb).filter(|&x| full(x)).count() as f32) < (0.3 * sp).max(3.5)
    };
    for &(gl, gr) in &groups {
        if single(gl, gr) {
            continue;
        }
        for (name, edge, dir) in [("start", gr, 1.0f32), ("end", gl, -1.0f32)] {
            let mut d = 0.3 * sp;
            let skip = if dir > 0.0 { -1 } else { 1 };
            while d <= 2.4 * sp {
                let x = edge + dir * d;
                if dot_at_side(clean, w, h, x, y1, sp, skip) && dot_at_side(clean, w, h, x, y2, sp, skip) {
                    out.push((if dir > 0.0 { gr } else { gl }, name.to_string()));
                    break;
                }
                d += 1.0;
            }
        }
    }
    // barras dobles generan dos columnas: se queda una por tipo y zona
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut res: Vec<(f32, String)> = Vec::new();
    for (x, k) in out {
        if res.iter().any(|(rx, rk)| *rk == k && (rx - x).abs() < 3.0 * sp) { continue; }
        res.push((x, k));
    }
    res
}

/// Corchete de casilla: línea horizontal fina sobre el pentagrama con una pequeña línea vertical hacia abajo en el extremo izquierdo.
fn find_voltas(clean: &[u8], w: usize, h: usize, s: &Staff) -> Vec<(f32, f32)> {
    let sp = s.sp;
    let ya = (s.top - 4.2 * sp).max(1.0) as usize;
    let yb = (s.top - 1.0 * sp).max(2.0) as usize;
    let min_len = (3.0 * sp) as usize;
    let mut out: Vec<(f32, f32)> = Vec::new();
    for y in ya..=yb.min(h - 2) {
        let mut x = s.x0 as usize;
        while x < (s.x1 as usize).min(w - 1) {
            if clean[y * w + x] == 1 {
                let st = x;
                while x < (s.x1 as usize).min(w - 1) && clean[y * w + x] == 1 { x += 1; }
                let len = x - st;
                if len >= min_len {
                    // fina: dos filas por encima no oscuras o la de debajo no oscura de forma extendida
                    let thick = |yy: usize| (st..x).filter(|&xx| clean[yy * w + xx] == 1).count() as f32 / len as f32;
                    let thin = thick(y.saturating_sub(3)) < 0.3 && thick((y + 3).min(h - 1)) < 0.3;
                    // tic vertical hacia abajo en el extremo izquierdo
                    let tick_len = (0..(1.2 * sp) as usize).take_while(|k| {
                        let yy = y + 1 + k;
                        yy < h && (st.saturating_sub(1)..=st + 2).any(|xx| clean[yy * w + xx] == 1)
                    }).count();
                    if thin && tick_len as f32 >= 0.9 * sp && !out.iter().any(|&(a, _)| (a - st as f32).abs() < sp) {
                        out.push((st as f32, x as f32));
                    }
                }
            } else {
                x += 1;
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}
