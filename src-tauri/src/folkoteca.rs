//! Música gallega: partituras de la Folkoteca Galega (https://folkotecagalega.gal, CC BY-NC 4.0).
//! Unas pocas van dentro de la app; las demás se bajan de su web al abrirlas. Todas quedan como PDF
//! normales en Documentos, para que los proyectos y «Recientes» las vuelvan a encontrar.
//! El catálogo (src/folkoteca.json) y el zip los genera tools/folkoteca_catalogo.py.

use std::io::Read;
use std::path::{Path, PathBuf};

const WEB: &str = "https://folkotecagalega.gal/pezas";
/// Partituras incluidas: `<id>.pdf`, tal como las publica la web.
const BUNDLED: &[u8] = include_bytes!("../resources/folkoteca.zip");
/// Tamaño máximo de un PDF (el mayor de la web ronda los 0,4 MB).
const MAX_PDF: u64 = 20 * 1024 * 1024;

/// Ruta de la partitura en la web: `muineiras/muineira-de-lugo/muineira-de-lugo-partitura`.
fn valid_id(id: &str) -> bool {
    id.len() <= 300
        && id.split('/').count() >= 2
        && id.split('/').all(|s| {
            !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        })
}

/// Nombre de carpeta o fichero que vale en Windows, macOS y Linux y no sale de su carpeta.
fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 200
        && !n.starts_with(['.', ' '])
        && !n.ends_with(['.', ' '])
        && !n.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

fn is_pdf(b: &[u8]) -> bool {
    b.starts_with(b"%PDF")
}

fn bundled(id: &str) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(BUNDLED)).ok()?;
    let mut f = z.by_name(&format!("{id}.pdf")).ok()?;
    let mut data = Vec::new();
    f.read_to_end(&mut data).ok()?;
    Some(data)
}

/// Error de descarga; la interfaz lo cambia por un aviso para revisar la conexión.
const DOWNLOAD_ERROR: &str = "download";

fn download(id: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(90))
        .try_proxy_from_env(true)
        .build();
    let resp = agent.get(&format!("{WEB}/{id}/@@download/pdf")).call().map_err(|_| DOWNLOAD_ERROR)?;
    let mut buf = Vec::new();
    resp.into_reader().take(MAX_PDF + 1).read_to_end(&mut buf).map_err(|_| DOWNLOAD_ERROR)?;
    if buf.len() as u64 > MAX_PDF {
        return Err("file too large".into());
    }
    Ok(buf)
}

fn has_pdf(p: &Path) -> bool {
    let mut head = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut head)).is_ok() && is_pdf(&head)
}

/// Devuelve la ruta del PDF en `root/<tipo>/<fichero>`; si no está, lo saca de la app o lo descarga.
pub fn fetch(root: &Path, id: &str, kind: &str, file: &str) -> Result<PathBuf, String> {
    if !valid_id(id) || !valid_name(kind) || !valid_name(file) || !file.ends_with(".pdf") {
        return Err(format!("invalid score: {id}"));
    }
    let dir = root.join(kind);
    let dst = dir.join(file);
    if has_pdf(&dst) {
        return Ok(dst);
    }
    let data = match bundled(id) {
        Some(d) => d,
        None => download(id)?,
    };
    if !is_pdf(&data) {
        return Err("the server did not return a PDF".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Se escribe aparte y se renombra, para que un corte no deje un PDF a medias.
    let tmp = dir.join(format!("{file}.part"));
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    Ok(dst)
}

/// Partituras que ya están en el disco, como `<tipo>/<fichero>`.
pub fn saved(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let Ok(kind) = dir.file_name().into_string() else { continue };
        for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            if let Ok(name) = f.file_name().into_string() {
                if name.ends_with(".pdf") {
                    out.push(format!("{kind}/{name}"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Row {
        id: String,
        #[serde(rename = "type")]
        kind: String,
        file: String,
        #[serde(default)]
        offline: u8,
    }

    fn catalog() -> Vec<Row> {
        serde_json::from_str(include_str!("../../src/folkoteca.json")).unwrap()
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nl-folk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn catalog_names_are_valid_and_unique() {
        let rows = catalog();
        assert!(rows.len() > 1400);
        let mut seen = std::collections::HashSet::new();
        for r in &rows {
            assert!(valid_id(&r.id), "{}", r.id);
            assert!(valid_name(&r.kind) && valid_name(&r.file) && r.file.ends_with(".pdf"), "{}", r.file);
            // Windows y macOS no distinguen mayúsculas
            assert!(seen.insert(format!("{}/{}", r.kind, r.file).to_lowercase()), "{}", r.file);
        }
    }

    #[test]
    fn bundled_scores_open_without_network() {
        let root = tmp("bundled");
        let rows: Vec<Row> = catalog().into_iter().filter(|r| r.offline == 1).collect();
        assert_eq!(rows.len(), 50);
        for r in &rows {
            assert!(bundled(&r.id).is_some_and(|d| is_pdf(&d)), "{}", r.id);
            let p = fetch(&root, &r.id, &r.kind, &r.file).unwrap();
            assert!(has_pdf(&p));
        }
        let mut got = saved(&root);
        got.sort();
        let mut want: Vec<String> = rows.iter().map(|r| format!("{}/{}", r.kind, r.file)).collect();
        want.sort();
        assert_eq!(got, want);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_paths_outside_the_folder() {
        let root = tmp("bad");
        for (id, kind, file) in [
            ("../x/y", "Jotas", "a.pdf"),
            ("jotas/a?b", "Jotas", "a.pdf"),
            ("jotas/a/b", "..", "a.pdf"),
            ("jotas/a/b", "Jotas", "../a.pdf"),
            ("jotas/a/b", "Jotas", "a.exe"),
        ] {
            assert!(fetch(&root, id, kind, file).is_err(), "{id} {kind} {file}");
        }
        assert!(!root.exists());
    }
}

/// Descarga real de la web (necesita red): `cargo test --lib -- --ignored folkoteca`
#[cfg(test)]
mod net_tests {
    #[test]
    #[ignore]
    fn downloads_a_score() {
        let root = std::env::temp_dir().join(format!("nl-folk-net-{}", std::process::id()));
        let id = "muineiras/muineira-de-chantada/muineira-de-chantada-partitura";
        assert!(super::bundled(id).is_none());
        let p = super::fetch(&root, id, "Muiñeiras", "Muiñeira de Chantada.pdf").unwrap();
        assert!(super::has_pdf(&p));
        assert_eq!(super::fetch(&root, "jotas/non-existe/non-existe", "Jotas", "Non existe.pdf").unwrap_err(), super::DOWNLOAD_ERROR);
        assert_eq!(super::saved(&root).len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
