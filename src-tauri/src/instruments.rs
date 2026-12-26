//! Instrumentos descargables: se publican como assets de una release de GitHub
//! (un zip por instrumento con `<nota midi>.mp3`) y se guardan en la caché local
//! la primera vez que se eligen.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Release que aloja los sonidos. Es una pre-release para no tapar la última versión de la app.
const BASE_URL: &str = "https://github.com/marianoog1969/note-labeler/releases/download/instruments-v1";
/// Tamaño máximo de un zip de instrumento (los actuales rondan 1,5 MB).
const MAX_ZIP: u64 = 40 * 1024 * 1024;

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn download(id: &str) -> Result<Vec<u8>, String> {
    let url = format!("{BASE_URL}/{id}.zip");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(180))
        .try_proxy_from_env(true)
        .build();
    let resp = agent.get(&url).call().map_err(|e| format!("Could not download {id}: {e}"))?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(MAX_ZIP + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Could not download {id}: {e}"))?;
    if buf.len() as u64 > MAX_ZIP {
        return Err(format!("{id}: file too large"));
    }
    Ok(buf)
}

/// Extrae solo `<midi>.mp3` y LICENSE.txt a una carpeta temporal y la renombra al final,
/// para que una descarga cortada no deje la caché a medias.
fn unpack(zip_bytes: &[u8], dir: &Path) -> Result<(), String> {
    let tmp = dir.with_extension("part");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let mut notes = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let ok = name == "LICENSE.txt"
            || name.strip_suffix(".mp3").and_then(|n| n.parse::<u8>().ok()).map_or(false, |m| m < 128);
        if !ok || f.size() > 4 * 1024 * 1024 {
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        std::fs::write(tmp.join(&name), data).map_err(|e| e.to_string())?;
        if name.ends_with(".mp3") {
            notes += 1;
        }
    }
    if notes < 10 {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("instrument package has too few notes".into());
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&tmp, dir).map_err(|e| e.to_string())
}

fn read_notes(dir: &Path) -> Result<Vec<(u8, String)>, String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let p = e.map_err(|e| e.to_string())?.path();
        let midi = p
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".mp3"))
            .and_then(|n| n.parse::<u8>().ok());
        if let Some(m) = midi {
            out.push((m, STANDARD.encode(std::fs::read(&p).map_err(|e| e.to_string())?)));
        }
    }
    out.sort_by_key(|x| x.0);
    Ok(out)
}

/// Devuelve las muestras del instrumento (midi, mp3 en base64), descargándolas si no están en caché.
pub fn load(cache_root: PathBuf, id: &str) -> Result<Vec<(u8, String)>, String> {
    if !valid_id(id) {
        return Err(format!("invalid instrument: {id}"));
    }
    let dir = cache_root.join("instruments").join(id);
    if let Ok(n) = read_notes(&dir) {
        if n.len() >= 10 {
            return Ok(n);
        }
    }
    std::fs::create_dir_all(dir.parent().unwrap()).map_err(|e| e.to_string())?;
    let bytes = download(id)?;
    unpack(&bytes, &dir)?;
    read_notes(&dir)
}

/// Instrumentos que ya están descargados.
pub fn cached(cache_root: PathBuf) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(cache_root.join("instruments")) else { return vec![] };
    rd.filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir() && e.path().extension().is_none())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| valid_id(n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn unpack_keeps_only_notes_and_license() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let opt = zip::write::SimpleFileOptions::default();
            for m in 45..60 {
                z.start_file(format!("{m}.mp3"), opt).unwrap();
                z.write_all(&[m as u8; 8]).unwrap();
            }
            z.start_file("../evil.mp3", opt).unwrap();
            z.write_all(b"x").unwrap();
            z.start_file("LICENSE.txt", opt).unwrap();
            z.write_all(b"CC BY").unwrap();
            z.finish().unwrap();
        }
        let root = std::env::temp_dir().join(format!("nl-inst-test-{}", std::process::id()));
        let dir = root.join("instruments").join("flute");
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        unpack(buf.get_ref(), &dir).unwrap();
        let notes = read_notes(&dir).unwrap();
        assert_eq!(notes.len(), 15);
        assert_eq!(notes[0].0, 45);
        assert!(dir.join("LICENSE.txt").exists());
        assert!(!root.join("instruments").join("evil.mp3").exists());
        assert_eq!(cached(root.clone()), vec!["flute".to_string()]);
        assert!(load(root.clone(), "../x").is_err());
        // ya en caché: no descarga
        assert_eq!(load(root.clone(), "flute").unwrap().len(), 15);
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Descarga real de la release (necesita red): `cargo test --lib -- --ignored instruments`
#[cfg(test)]
mod net_tests {
    #[test]
    #[ignore]
    fn downloads_every_instrument_from_release() {
        let root = std::env::temp_dir().join(format!("nl-inst-net-{}", std::process::id()));
        // los de la primera tanda llevan 55 notas; en los demás sólo van las del registro del instrumento
        let v1 = [
            "bagpipe_highland", "gaita_gallega", "flute", "whistle", "recorder", "oboe", "trumpet", "trombone",
            "violin", "cello", "acoustic_guitar_nylon", "accordion", "choir_aahs", "voice_oohs",
        ];
        let v2 = [
            "shanai", "piccolo", "ocarina", "pan_flute", "english_horn", "bassoon", "soprano_sax", "tenor_sax",
            "baritone_sax", "french_horn", "tuba", "fiddle", "viola", "contrabass", "string_ensemble_1",
            "acoustic_guitar_steel", "banjo", "orchestral_harp", "tango_accordion", "harmonica", "church_organ",
            "harpsichord", "marimba", "vibraphone", "glockenspiel",
        ];
        for id in v1.iter().chain(&v2) {
            let n = super::load(root.clone(), id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(if v1.contains(id) { n.len() == 55 } else { n.len() >= 34 }, "{id}: {}", n.len());
        }
        assert_eq!(super::cached(root.clone()).len(), v1.len() + v2.len());
        std::fs::remove_dir_all(root).unwrap();
    }
}
