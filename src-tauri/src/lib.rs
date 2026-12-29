mod commands;
mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_mcp_setup_info,
            commands::poll_agent_live_state,
            commands::open_external_url,
            commands::download_and_install_update,
            commands::data::load_sample_dataset,
            commands::data::load_dataset,
            commands::data::preview_csv_import,
            commands::data::load_csv_with_options,
            commands::data::list_datasets,
            commands::data::remove_dataset,
            commands::data::preview_dataset,
            commands::data::cache_dataset_parquet,
            commands::query::execute_viz,
            commands::query::query_table_page,
            commands::query::get_field_values,
            commands::query::cancel_query,
            commands::project::save_project,
            commands::project::load_project,
            commands::project::save_autosave,
            commands::project::load_autosave,
            commands::project::clear_autosave,
            commands::export::export_data,
            commands::export::save_text_file,
            commands::export::read_text_file,
            commands::export::save_binary_base64,
            commands::analytics::validate_calc_field,
            commands::analytics::create_join_dataset,
            commands::analytics::get_enabled_db_drivers,
            commands::analytics::test_db_connection,
            commands::analytics::load_db_query,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tabrust");
}
