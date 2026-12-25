mod detect;
mod export;
mod folkoteca;
mod instruments;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};

/// Lee un fichero y lo devuelve en base64 (para pasarlo a pdf.js).
#[tauri::command]
async fn read_file_b64(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Could not read {path}: {e}"))?;
    Ok(STANDARD.encode(bytes))
}

/// Guarda bytes (base64) en un fichero (para exportar MIDI).
#[tauri::command]
async fn write_file_b64(path: String, data_b64: String) -> Result<(), String> {
    let bytes = STANDARD.decode(data_b64.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("Could not write {path}: {e}"))
}

/// Recibe la página renderizada como PNG (base64) y detecta pentagramas y notas.
#[tauri::command]
async fn analyze_page(png_b64: String) -> Result<detect::Analysis, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = STANDARD.decode(png_b64.as_bytes()).map_err(|e| e.to_string())?;
        let img = image::load_from_memory(&data).map_err(|e| e.to_string())?.to_luma8();
        let (w, h) = img.dimensions();
        Ok(detect::analyze(img.as_raw(), w as usize, h as usize))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Escribe los nombres de nota sobre el PDF original y guarda una copia nueva.
#[tauri::command]
async fn export_pdf(req: export::ExportReq) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || export::export(&req))
        .await
        .map_err(|e| e.to_string())?
}

/// Carga un instrumento descargable (lo baja de GitHub la primera vez y lo guarda en caché).
#[tauri::command]
async fn load_remote_instrument(app: AppHandle, id: String) -> Result<Vec<(u8, String)>, String> {
    let root = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || instruments::load(root, &id))
        .await
        .map_err(|e| e.to_string())?
}

/// Instrumentos descargables que ya están en la caché local.
#[tauri::command]
fn cached_instruments(app: AppHandle) -> Vec<String> {
    app.path().app_cache_dir().map(instruments::cached).unwrap_or_default()
}

/// Carpeta de las partituras de la Folkoteca: en Documentos, a la vista, porque al exportar se propone la misma carpeta.
fn folkoteca_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let base = app.path().document_dir().or_else(|_| app.path().app_data_dir()).map_err(|e| e.to_string())?;
    Ok(base.join("Note Labeler").join("Folkoteca Galega"))
}

/// Ruta del PDF de una partitura de la Folkoteca Galega (la descarga la primera vez si no va incluida).
#[tauri::command]
async fn folkoteca_open(app: AppHandle, id: String, kind: String, file: String) -> Result<String, String> {
    let root = folkoteca_dir(&app)?;
    let p = tauri::async_runtime::spawn_blocking(move || folkoteca::fetch(&root, &id, &kind, &file))
        .await
        .map_err(|e| e.to_string())??;
    Ok(p.to_string_lossy().into_owned())
}

/// Partituras de la Folkoteca que ya están en el equipo.
#[tauri::command]
async fn folkoteca_saved(app: AppHandle) -> Vec<String> {
    folkoteca_dir(&app).map(|d| folkoteca::saved(&d)).unwrap_or_default()
}

/// Tiempo que se muestra la pantalla de inicio.
const SPLASH_MIN: Duration = Duration::from_millis(3000);
/// Si la interfaz no avisa a tiempo, se muestra la ventana principal igualmente.
const SPLASH_MAX: Duration = Duration::from_secs(8);

/// Momento en que arrancó la app, para medir cuánto lleva el splash en pantalla.
struct Started(Instant);

/// Cierra la pantalla de inicio y muestra la ventana principal.
fn finish_splash(app: &AppHandle) {
    if let Some(splash) = app.get_webview_window("splashscreen") {
        let _ = splash.close();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }
}

/// La interfaz llama a este comando cuando ha terminado de cargar.
#[tauri::command]
fn app_ready(app: AppHandle, started: State<'_, Started>) {
    let rest = SPLASH_MIN.saturating_sub(started.0.elapsed());
    std::thread::spawn(move || {
        std::thread::sleep(rest);
        finish_splash(&app);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Started(Instant::now()))
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(SPLASH_MAX);
                finish_splash(&handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![app_ready, read_file_b64, write_file_b64, analyze_page, export_pdf, load_remote_instrument, cached_instruments, folkoteca_open, folkoteca_saved])
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación");
}
