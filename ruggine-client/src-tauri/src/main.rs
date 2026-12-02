

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("Errore avvio Tauri");
}
