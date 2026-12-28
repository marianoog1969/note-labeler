//! Abre la partitura de origen. Un PDF se usa tal cual; una foto (JPG o PNG) se envuelve en un PDF de una página,
//! siempre igual, para que verla, analizarla y exportarla siga el mismo camino que un PDF.

use image::{metadata::Orientation, ColorType, DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use lopdf::{dictionary, Dictionary, Document, Object, Stream};
use std::io::Cursor;

/// Lados de un A4 en puntos: la foto se ajusta a esa hoja, de pie o apaisada.
const A4: (f32, f32) = (595.0, 842.0);

/// Bytes del PDF que corresponde a `raw` (el propio PDF, o la foto convertida).
pub fn to_pdf(raw: Vec<u8>) -> Result<Vec<u8>, String> {
    match image::guess_format(&raw) {
        Ok(f @ (ImageFormat::Jpeg | ImageFormat::Png)) => image_pdf(raw, f),
        _ => Ok(raw),
    }
}

/// Identifica el contenido de un fichero (FNV-1a de 64 bits y longitud), aunque cambie de nombre o de carpeta.
pub fn fingerprint(raw: &[u8]) -> String {
    let h = raw.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}-{:x}", raw.len())
}

/// Grados (en el sentido del reloj) que hay que girar la foto para verla derecha, según sus datos EXIF.
fn degrees(o: Orientation) -> i64 {
    match o {
        Orientation::Rotate90 | Orientation::Rotate90FlipH => 90,
        Orientation::Rotate180 | Orientation::FlipVertical => 180,
        Orientation::Rotate270 | Orientation::Rotate270FlipH => 270,
        _ => 0,
    }
}

fn image_pdf(raw: Vec<u8>, format: ImageFormat) -> Result<Vec<u8>, String> {
    let bad = |e: image::ImageError| format!("Could not read the image: {e}");
    let mut dec = ImageReader::with_format(Cursor::new(&raw), format).into_decoder().map_err(bad)?;
    let (w, h) = dec.dimensions();
    let rotate = degrees(dec.orientation().unwrap_or(Orientation::NoTransforms));
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => w as i64,
        "Height" => h as i64,
        "BitsPerComponent" => 8,
    };
    // El JPEG en gris o en color entra sin recomprimir; lo demás (PNG, CMYK) se decodifica.
    let jpeg_space = match (format, jpeg_components(&raw)) {
        (ImageFormat::Jpeg, Some(1)) => Some("DeviceGray"),
        (ImageFormat::Jpeg, Some(3)) => Some("DeviceRGB"),
        _ => None,
    };
    let image = if let Some(cs) = jpeg_space {
        dict.set("ColorSpace", cs);
        dict.set("Filter", "DCTDecode");
        Stream::new(dict, raw.clone()).with_compression(false)
    } else {
        let gray = matches!(dec.color_type(), ColorType::L8 | ColorType::L16);
        let img = DynamicImage::from_decoder(dec).map_err(bad)?;
        let data = if gray {
            dict.set("ColorSpace", "DeviceGray");
            img.into_luma8().into_raw()
        } else {
            dict.set("ColorSpace", "DeviceRGB");
            on_white(img)
        };
        let mut s = Stream::new(dict, data);
        s.compress().map_err(|e| e.to_string())?;
        s
    };

    let sheet = if w <= h { A4 } else { (A4.1, A4.0) };
    let k = (sheet.0 / w as f32).min(sheet.1 / h as f32);
    let (pw, ph) = (w as f32 * k, h as f32 * k);
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let img_id = doc.add_object(image);
    let content = doc.add_object(Stream::new(Dictionary::new(), format!("q {pw:.3} 0 0 {ph:.3} 0 0 cm /Im0 Do Q\n").into_bytes()));
    let page = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw), Object::Real(ph)],
        "Rotate" => rotate,
        "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => img_id } },
        "Contents" => content,
    });
    doc.objects.insert(pages_id, dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into());
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", root);
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Color sin transparencia: lo transparente queda blanco, como el papel.
fn on_white(img: DynamicImage) -> Vec<u8> {
    if !img.color().has_alpha() {
        return img.into_rgb8().into_raw();
    }
    img.into_rgba8()
        .pixels()
        .flat_map(|p| {
            let a = p[3] as u32;
            [0, 1, 2].map(|i| ((p[i] as u32 * a + 255 * (255 - a) + 127) / 255) as u8)
        })
        .collect()
}

/// Número de componentes de color de un JPEG, leído de su cabecera SOF.
fn jpeg_components(d: &[u8]) -> Option<u8> {
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xff {
            return None;
        }
        let m = d[i + 1];
        if m == 0xff {
            i += 1;
            continue;
        }
        if (0xc0..=0xcf).contains(&m) && !matches!(m, 0xc4 | 0xc8 | 0xcc) {
            return Some(d[i + 9]);
        }
        i += 2 + u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        RgbaImage::from_pixel(w, h, Rgba(c)).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(w, h, image::Rgb([200, 200, 200])).write_to(&mut out, ImageFormat::Jpeg).unwrap();
        out.into_inner()
    }

    fn page(pdf: &[u8]) -> (Vec<f32>, i64) {
        let doc = Document::load_mem(pdf).unwrap();
        let id = doc.get_pages()[&1];
        let d = doc.get_dictionary(id).unwrap();
        let mb = d.get(b"MediaBox").unwrap().as_array().unwrap().iter().map(|o| o.as_float().unwrap()).collect();
        (mb, d.get(b"Rotate").unwrap().as_i64().unwrap())
    }

    #[test]
    fn pdf_untouched() {
        let raw = b"%PDF-1.4 lo que sea".to_vec();
        assert_eq!(to_pdf(raw.clone()).unwrap(), raw);
    }

    #[test]
    fn png_fits_a4_landscape() {
        let (mb, r) = page(&to_pdf(png(400, 100, [0, 0, 0, 255])).unwrap());
        assert!((mb[2] - 842.0).abs() < 0.1 && (mb[3] - 210.5).abs() < 0.1, "{mb:?}");
        assert_eq!(r, 0);
    }

    #[test]
    fn transparent_is_white() {
        let img = image::load_from_memory(&png(2, 2, [0, 0, 0, 0])).unwrap();
        assert!(on_white(img).iter().all(|v| *v == 255));
    }

    #[test]
    fn jpeg_kept_and_exif_rotation() {
        let j = jpeg(300, 200);
        assert_eq!(jpeg_components(&j), Some(3));
        // EXIF mínimo con orientación 6 (girar 90° a la derecha)
        let tiff = [b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0];
        let mut e = j[..2].to_vec();
        e.extend([0xff, 0xe1, 0, (2 + 6 + tiff.len()) as u8]);
        e.extend(b"Exif\0\0");
        e.extend(tiff);
        e.extend(&j[2..]);
        let pdf = to_pdf(e.clone()).unwrap();
        assert_eq!(page(&pdf).1, 90);
        assert!(pdf.windows(e.len()).any(|w| w == &e[..]), "el JPEG debe ir sin recomprimir");
    }

    #[test]
    fn fingerprint_changes_with_content() {
        assert_eq!(fingerprint(b"abc"), fingerprint(b"abc"));
        assert_ne!(fingerprint(b"abc"), fingerprint(b"abd"));
    }
}
