mod commands;

use commands::{
    add_order_item, backup_now, calculate_model_preview, clear_demo_data, create_cost_component,
    create_material, create_model, create_order, delete_cost_component, delete_material,
    delete_model, delete_order, duplicate_model, duplicate_order, export_backup_dialog,
    export_combined_recap_excel_dialog, export_cost_detail_excel_dialog,
    export_cost_detail_pdf_dialog, export_fabric_recap_excel_dialog, export_po_excel_dialog,
    get_combined_fabric_recap, get_cost_detail, get_dashboard_summary, get_fabric_recap, get_model,
    get_order, get_settings, import_backup_dialog, list_active_orders, list_cost_components,
    list_history_orders, list_materials, list_models, mark_order_completed, pick_folder_dialog,
    remove_order_item, reopen_order, reset_demo_data, save_settings, seed_demo_data,
    update_cost_component, update_material, update_model, update_order_header, update_order_item,
    AppState,
};
use denbagus_core::db::open_file;
use denbagus_core::services::BackupService;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let db_path = data_dir.join("data.db");
            let conn = open_file(&db_path)?;

            app.manage(AppState {
                conn: Mutex::new(conn),
                data_dir,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                let state = window.state::<AppState>();
                if let Ok(conn) = state.conn.lock() {
                    let settings = commands::read_settings(&conn, &state.data_dir);
                    let _ = BackupService::write_auto_backup(
                        &conn,
                        &PathBuf::from(settings.backup_dir),
                    );
                };
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard_summary,
            list_active_orders,
            list_history_orders,
            create_order,
            get_order,
            update_order_header,
            add_order_item,
            update_order_item,
            remove_order_item,
            mark_order_completed,
            reopen_order,
            duplicate_order,
            delete_order,
            get_fabric_recap,
            get_combined_fabric_recap,
            get_cost_detail,
            list_materials,
            create_material,
            update_material,
            delete_material,
            list_cost_components,
            create_cost_component,
            update_cost_component,
            delete_cost_component,
            list_models,
            get_model,
            calculate_model_preview,
            create_model,
            update_model,
            duplicate_model,
            delete_model,
            seed_demo_data,
            clear_demo_data,
            reset_demo_data,
            get_settings,
            save_settings,
            export_po_excel_dialog,
            export_fabric_recap_excel_dialog,
            export_combined_recap_excel_dialog,
            export_cost_detail_excel_dialog,
            export_cost_detail_pdf_dialog,
            export_backup_dialog,
            import_backup_dialog,
            backup_now,
            pick_folder_dialog,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
