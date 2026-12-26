//! Autoguardado de las correcciones: un JSON por partitura, con la huella de su contenido como nombre.

use std::path::{Path, PathBuf};

/// Partituras que se recuerdan; al pasar de aquí se olvidan las más antiguas.
const KEEP: usize = 300;

fn file(dir: &Path, key: &str) -> Result<PathBuf, String> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err("Invalid autosave key".into());
    }
    Ok(dir.join(format!("{key}.json")))
}

pub fn read(dir: &Path, key: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(file(dir, key)?) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Escribe primero en un fichero aparte, para que un corte a medias no estropee lo ya guardado.
pub fn write(dir: &Path, key: &str, data: &str) -> Result<(), String> {
    let dst = file(dir, key)?;
    let tmp = dst.with_extension("tmp");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    prune(dir, KEEP);
    Ok(())
}

pub fn delete(dir: &Path, key: &str) -> Result<(), String> {
    match std::fs::remove_file(file(dir, key)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn prune(dir: &Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<_> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if all.len() <= keep {
        return;
    }
    all.sort();
    for (_, p) in &all[..all.len() - keep] {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_prune_and_bad_key() {
        let dir = std::env::temp_dir().join(format!("nl-autosave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read(&dir, "ab-1").unwrap(), None);
        write(&dir, "ab-1", "uno").unwrap();
        write(&dir, "ab-1", "dos").unwrap();
        assert_eq!(read(&dir, "ab-1").unwrap().as_deref(), Some("dos"));
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&dir, "ab-2", "x").unwrap();
        prune(&dir, 1);
        assert_eq!(read(&dir, "ab-1").unwrap(), None);
        assert!(read(&dir, "ab-2").unwrap().is_some());
        delete(&dir, "ab-2").unwrap();
        delete(&dir, "ab-2").unwrap();
        assert!(write(&dir, "../fuera", "x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
