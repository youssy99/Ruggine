mod api; // se hai un file src-tauri/src/api.rs o src/api/mod.rs

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            api::login,
            api::signup,
            api::logout,
            api::list_all_users_except,
            api::send_message,
            api::list_all_user_groups,
            api::list_all_group_members,
            // puoi aggiungere altri comandi qui
        ])
        .run(tauri::generate_context!())
        .expect("Errore avvio Tauri");
}
