#[path = "../../../../src-tauri/src/detect.rs"]
mod detect;
fn main() {
    let p = std::env::args().nth(1).expect("uso: coretest <imagen.png>");
    let im = image::open(&p).unwrap().to_luma8();
    let (w, h) = (im.width() as usize, im.height() as usize);
    let a = detect::analyze(im.as_raw(), w, h);
    println!("{}", serde_json::to_string(&a).unwrap());
}
