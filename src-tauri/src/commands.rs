use denbagus_core::domain::ModelCalculationResult;
use denbagus_core::error::AppError;
use denbagus_core::exports::{ExcelExport, PdfExport};
use denbagus_core::queries::{
    CombinedFabricRecapReport, DashboardSummary, FabricRecapReport, HistoryFilter,
    OrderCostDetailReport, OrderListItem, OrderQuery, ReportQuery,
};
use denbagus_core::services::{
    BackupService, CostComponentRecord, CostComponentService, CreateOrderInput, DemoDataService,
    DemoSeedResult, GarmentModelDetail, GarmentModelService, GarmentModelSummary, MaterialRecord,
    MaterialService, OrderDetail, OrderItemInput, OrderService, UpdateOrderHeaderInput,
    UpsertCostComponentInput, UpsertGarmentModelInput, UpsertMaterialInput,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

pub struct AppState {
    pub conn: Mutex<Connection>,
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSettingsDto {
    pub business_name: String,
    pub backup_dir: String,
}

fn map_err(err: AppError) -> String {
    match &err {
        AppError::Database(e) => {
            eprintln!("Database error: {e}");
            "Terjadi kesalahan pada database".to_string()
        }
        AppError::Io(e) => {
            eprintln!("IO error: {e}");
            "Terjadi kesalahan saat membaca atau menulis file".to_string()
        }
        _ => err.to_string(),
    }
}

fn lock_conn<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state
        .conn
        .lock()
        .map_err(|_| "Gagal mengakses database".to_string())
}

#[tauri::command]
pub fn get_dashboard_summary(state: State<'_, AppState>) -> Result<DashboardSummary, String> {
    let conn = lock_conn(&state)?;
    OrderQuery::dashboard_summary(&conn).map_err(map_err)
}

#[tauri::command]
pub fn list_active_orders(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<OrderListItem>, String> {
    let conn = lock_conn(&state)?;
    OrderQuery::list_active(&conn, search.as_deref()).map_err(map_err)
}

#[tauri::command]
pub fn list_history_orders(
    state: State<'_, AppState>,
    filter: HistoryFilter,
) -> Result<Vec<OrderListItem>, String> {
    let conn = lock_conn(&state)?;
    OrderQuery::list_history(&conn, &filter).map_err(map_err)
}

#[tauri::command]
pub fn create_order(
    state: State<'_, AppState>,
    input: CreateOrderInput,
) -> Result<OrderDetail, String> {
    let conn = lock_conn(&state)?;
    OrderService::create_order(&conn, &input, false).map_err(map_err)
}

#[tauri::command]
pub fn get_order(state: State<'_, AppState>, order_id: i64) -> Result<OrderDetail, String> {
    let conn = lock_conn(&state)?;
    OrderService::get_order(&conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn update_order_header(
    state: State<'_, AppState>,
    order_id: i64,
    input: UpdateOrderHeaderInput,
) -> Result<OrderDetail, String> {
    let conn = lock_conn(&state)?;
    OrderService::update_header(&conn, order_id, &input).map_err(map_err)
}

#[tauri::command]
pub fn add_order_item(
    state: State<'_, AppState>,
    order_id: i64,
    input: OrderItemInput,
) -> Result<OrderDetail, String> {
    let mut conn = lock_conn(&state)?;
    OrderService::add_item(&mut conn, order_id, &input).map_err(map_err)
}

#[tauri::command]
pub fn update_order_item(
    state: State<'_, AppState>,
    item_id: i64,
    input: OrderItemInput,
) -> Result<OrderDetail, String> {
    let mut conn = lock_conn(&state)?;
    OrderService::update_item(&mut conn, item_id, &input).map_err(map_err)
}

#[tauri::command]
pub fn remove_order_item(state: State<'_, AppState>, item_id: i64) -> Result<OrderDetail, String> {
    let mut conn = lock_conn(&state)?;
    OrderService::remove_item(&mut conn, item_id).map_err(map_err)
}

#[tauri::command]
pub fn mark_order_completed(
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<OrderDetail, String> {
    let conn = lock_conn(&state)?;
    OrderService::mark_completed(&conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn reopen_order(state: State<'_, AppState>, order_id: i64) -> Result<OrderDetail, String> {
    let conn = lock_conn(&state)?;
    OrderService::reopen_order(&conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn duplicate_order(state: State<'_, AppState>, order_id: i64) -> Result<OrderDetail, String> {
    let mut conn = lock_conn(&state)?;
    OrderService::duplicate_order(&mut conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn delete_order(state: State<'_, AppState>, order_id: i64) -> Result<(), String> {
    let mut conn = lock_conn(&state)?;
    OrderService::delete_order(&mut conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn get_fabric_recap(
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<FabricRecapReport, String> {
    let conn = lock_conn(&state)?;
    ReportQuery::fabric_recap(&conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn get_combined_fabric_recap(
    state: State<'_, AppState>,
    order_ids: Vec<i64>,
) -> Result<CombinedFabricRecapReport, String> {
    let conn = lock_conn(&state)?;
    ReportQuery::combined_fabric_recap(&conn, &order_ids).map_err(map_err)
}

#[tauri::command]
pub fn get_cost_detail(
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<OrderCostDetailReport, String> {
    let conn = lock_conn(&state)?;
    ReportQuery::cost_detail(&conn, order_id).map_err(map_err)
}

#[tauri::command]
pub fn list_materials(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<MaterialRecord>, String> {
    let conn = lock_conn(&state)?;
    MaterialService::list(&conn, search.as_deref()).map_err(map_err)
}

#[tauri::command]
pub fn create_material(
    state: State<'_, AppState>,
    input: UpsertMaterialInput,
) -> Result<MaterialRecord, String> {
    let conn = lock_conn(&state)?;
    MaterialService::create(&conn, &input, false).map_err(map_err)
}

#[tauri::command]
pub fn update_material(
    state: State<'_, AppState>,
    id: i64,
    input: UpsertMaterialInput,
) -> Result<MaterialRecord, String> {
    let conn = lock_conn(&state)?;
    MaterialService::update(&conn, id, &input).map_err(map_err)
}

#[tauri::command]
pub fn delete_material(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = lock_conn(&state)?;
    MaterialService::delete(&conn, id).map_err(map_err)
}

#[tauri::command]
pub fn list_cost_components(
    state: State<'_, AppState>,
) -> Result<Vec<CostComponentRecord>, String> {
    let conn = lock_conn(&state)?;
    CostComponentService::list(&conn).map_err(map_err)
}

#[tauri::command]
pub fn create_cost_component(
    state: State<'_, AppState>,
    input: UpsertCostComponentInput,
) -> Result<CostComponentRecord, String> {
    let conn = lock_conn(&state)?;
    CostComponentService::create(&conn, &input, false).map_err(map_err)
}

#[tauri::command]
pub fn update_cost_component(
    state: State<'_, AppState>,
    id: i64,
    input: UpsertCostComponentInput,
) -> Result<CostComponentRecord, String> {
    let conn = lock_conn(&state)?;
    CostComponentService::update(&conn, id, &input).map_err(map_err)
}

#[tauri::command]
pub fn delete_cost_component(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = lock_conn(&state)?;
    CostComponentService::delete(&conn, id).map_err(map_err)
}

#[tauri::command]
pub fn list_models(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<GarmentModelSummary>, String> {
    let conn = lock_conn(&state)?;
    GarmentModelService::list(&conn, search.as_deref()).map_err(map_err)
}

#[tauri::command]
pub fn get_model(state: State<'_, AppState>, id: i64) -> Result<GarmentModelDetail, String> {
    let conn = lock_conn(&state)?;
    GarmentModelService::get(&conn, id).map_err(map_err)
}

#[tauri::command]
pub fn calculate_model_preview(
    state: State<'_, AppState>,
    input: UpsertGarmentModelInput,
) -> Result<ModelCalculationResult, String> {
    let conn = lock_conn(&state)?;
    GarmentModelService::calculate_preview(&conn, &input).map_err(map_err)
}

#[tauri::command]
pub fn create_model(
    state: State<'_, AppState>,
    input: UpsertGarmentModelInput,
) -> Result<GarmentModelDetail, String> {
    let mut conn = lock_conn(&state)?;
    GarmentModelService::create(&mut conn, &input, false).map_err(map_err)
}

#[tauri::command]
pub fn update_model(
    state: State<'_, AppState>,
    id: i64,
    input: UpsertGarmentModelInput,
) -> Result<GarmentModelDetail, String> {
    let mut conn = lock_conn(&state)?;
    GarmentModelService::update(&mut conn, id, &input).map_err(map_err)
}

#[tauri::command]
pub fn duplicate_model(state: State<'_, AppState>, id: i64) -> Result<GarmentModelDetail, String> {
    let mut conn = lock_conn(&state)?;
    GarmentModelService::duplicate(&mut conn, id).map_err(map_err)
}

#[tauri::command]
pub fn delete_model(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = lock_conn(&state)?;
    GarmentModelService::delete(&conn, id).map_err(map_err)
}

#[tauri::command]
pub fn seed_demo_data(state: State<'_, AppState>) -> Result<DemoSeedResult, String> {
    let mut conn = lock_conn(&state)?;
    DemoDataService::seed(&mut conn).map_err(map_err)
}

#[tauri::command]
pub fn clear_demo_data(state: State<'_, AppState>) -> Result<(), String> {
    let mut conn = lock_conn(&state)?;
    DemoDataService::clear(&mut conn).map_err(map_err)
}

#[tauri::command]
pub fn reset_demo_data(state: State<'_, AppState>) -> Result<DemoSeedResult, String> {
    let mut conn = lock_conn(&state)?;
    DemoDataService::reset(&mut conn).map_err(map_err)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettingsDto, String> {
    let conn = lock_conn(&state)?;
    Ok(read_settings(&conn, &state.data_dir))
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    business_name: String,
    backup_dir: String,
) -> Result<AppSettingsDto, String> {
    let conn = lock_conn(&state)?;
    let name = business_name.trim();
    if name.is_empty() {
        return Err("Nama usaha wajib diisi".to_string());
    }
    let dir = backup_dir.trim();
    upsert_setting(&conn, "business_name", name).map_err(map_err)?;
    if !dir.is_empty() {
        upsert_setting(&conn, "backup_dir", dir).map_err(map_err)?;
    }
    Ok(read_settings(&conn, &state.data_dir))
}

#[tauri::command]
pub fn export_po_excel_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<Option<String>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("Lembar_PO.xlsx")
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    ExcelExport::export_po(&conn, order_id, &path_buf).map_err(map_err)?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn export_fabric_recap_excel_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<Option<String>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("Rekap_Kain.xlsx")
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    ExcelExport::export_fabric_recap(&conn, order_id, &path_buf).map_err(map_err)?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn export_combined_recap_excel_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    order_ids: Vec<i64>,
) -> Result<Option<String>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("Rekap_Kain_Gabungan.xlsx")
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    ExcelExport::export_combined_fabric_recap(&conn, &order_ids, &path_buf).map_err(map_err)?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn export_cost_detail_excel_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<Option<String>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("Rincian_Biaya.xlsx")
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    ExcelExport::export_cost_detail(&conn, order_id, &path_buf).map_err(map_err)?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn export_cost_detail_pdf_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
    order_id: i64,
) -> Result<Option<String>, String> {
    let default_name = {
        let conn = lock_conn(&state)?;
        let po_num = OrderService::get_order_record(&conn, order_id)
            .map(|o| o.po_number)
            .unwrap_or_else(|_| "PO".to_string());
        let safe: String = po_num
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("Invoice_{safe}.pdf")
    };
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("PDF", &["pdf"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    let settings = read_settings(&conn, &state.data_dir);
    PdfExport::export_cost_detail(&conn, order_id, &path_buf, &settings.business_name)
        .map_err(map_err)?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn export_backup_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("cadangan_denbagus.json")
        .add_filter("JSON", &["json"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let conn = lock_conn(&state)?;
    let json = BackupService::export_json(&conn).map_err(map_err)?;
    std::fs::write(&path_buf, json).map_err(|_| "Gagal menyimpan file cadangan".to_string())?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn import_backup_dialog(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi file tidak valid".to_string())?;
    let json = std::fs::read_to_string(&path_buf)
        .map_err(|_| "Gagal membaca file cadangan".to_string())?;
    let mut conn = lock_conn(&state)?;
    BackupService::import_json(&mut conn, &json).map_err(map_err)?;
    Ok(true)
}

#[tauri::command]
pub fn backup_now(state: State<'_, AppState>) -> Result<String, String> {
    let conn = lock_conn(&state)?;
    let settings = read_settings(&conn, &state.data_dir);
    let path = BackupService::write_auto_backup(&conn, &PathBuf::from(&settings.backup_dir))
        .map_err(map_err)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn pick_folder_dialog(app: AppHandle) -> Result<Option<String>, String> {
    let Some(path) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let path_buf = path
        .into_path()
        .map_err(|_| "Lokasi folder tidak valid".to_string())?;
    Ok(Some(path_buf.to_string_lossy().to_string()))
}

pub fn read_settings(conn: &Connection, data_dir: &Path) -> AppSettingsDto {
    let business_name = get_setting(conn, "business_name")
        .unwrap_or(None)
        .unwrap_or_else(|| "Denbagus Collection".to_string());
    let backup_dir = get_setting(conn, "backup_dir")
        .unwrap_or(None)
        .unwrap_or_else(|| data_dir.join("backups").to_string_lossy().to_string());
    AppSettingsDto {
        business_name,
        backup_dir,
    }
}

fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, rusqlite::Error> {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = ?1",
        [key],
        |r| r.get(0),
    )
    .optional()
}

fn upsert_setting(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at)
         VALUES (?1, ?2, datetime('now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
        params![key, value],
    )?;
    Ok(())
}
