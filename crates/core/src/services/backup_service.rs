use crate::error::{AppError, AppResult};
use chrono::Local;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBackupPayload {
    pub version: u32,
    pub exported_at: String,
    pub app_settings: Vec<(String, String)>,
    pub materials: Vec<BackupMaterial>,
    pub cost_components: Vec<BackupCostComponent>,
    pub garment_models: Vec<BackupGarmentModel>,
    pub garment_model_materials: Vec<BackupModelMaterial>,
    pub garment_model_costs: Vec<BackupModelCost>,
    pub orders: Vec<BackupOrder>,
    pub order_items: Vec<BackupOrderItem>,
    pub order_material_snapshots: Vec<BackupOrderMaterialSnapshot>,
    pub order_cost_snapshots: Vec<BackupOrderCostSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupMaterial {
    pub id: i64,
    pub name: String,
    pub price_per_meter: String,
    pub unit: String,
    pub is_demo: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCostComponent {
    pub id: i64,
    pub name: String,
    pub calculation_type: String,
    pub default_value: String,
    pub default_quantity: String,
    pub show_in_customer_detail: i64,
    pub sort_order: i32,
    pub is_demo: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupGarmentModel {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category: String,
    pub selling_price: Option<String>,
    pub calculated_price: String,
    pub is_demo: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupModelMaterial {
    pub garment_model_id: i64,
    pub material_id: i64,
    pub consumption_per_pcs: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupModelCost {
    pub garment_model_id: i64,
    pub cost_component_id: i64,
    pub value: String,
    pub quantity: String,
    pub show_in_customer_detail: i64,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupOrder {
    pub id: i64,
    pub po_number: String,
    pub customer_name: String,
    pub order_date: String,
    pub delivery_date: Option<String>,
    pub status: String,
    pub completed_at: Option<String>,
    pub total_pcs: i32,
    pub total_material_cost: String,
    pub total_amount: String,
    pub notes: Option<String>,
    pub is_demo: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupOrderItem {
    pub id: i64,
    pub order_id: i64,
    pub garment_model_id: i64,
    pub model_code_snapshot: String,
    pub model_name_snapshot: String,
    pub primary_material_name: Option<String>,
    pub konsum_override: Option<String>,
    pub color: String,
    pub po_group: Option<String>,
    pub customer_po_reference: Option<String>,
    pub ship_date: Option<String>,
    pub cancel_date: Option<String>,
    pub qty_xs: i32,
    pub qty_s: i32,
    pub qty_m: i32,
    pub qty_l: i32,
    pub qty_xl: i32,
    pub qty_xxl: i32,
    pub qty_os: i32,
    pub total_pcs: i32,
    pub material_cost_per_pcs: String,
    pub nominal_cost_per_pcs: String,
    pub subtotal_per_pcs: String,
    pub percentage_cost_per_pcs: String,
    pub calculated_price_per_pcs: String,
    pub selling_price_override: Option<String>,
    pub unit_price: String,
    pub line_total: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupOrderMaterialSnapshot {
    pub order_id: i64,
    pub order_item_id: i64,
    pub material_id: Option<i64>,
    pub material_name_snapshot: String,
    pub color_snapshot: String,
    pub unit_snapshot: String,
    pub price_per_meter_snapshot: String,
    pub consumption_per_pcs_snapshot: String,
    pub total_pcs_snapshot: i32,
    pub total_meters: String,
    pub cost_per_pcs: String,
    pub total_material_cost: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupOrderCostSnapshot {
    pub order_id: i64,
    pub order_item_id: i64,
    pub cost_component_id: Option<i64>,
    pub component_name_snapshot: String,
    pub calculation_type_snapshot: String,
    pub value_snapshot: String,
    pub quantity_snapshot: String,
    pub cost_per_pcs: String,
    pub total_component_cost: String,
    pub show_in_customer_detail_snapshot: i64,
    pub sort_order_snapshot: i32,
}

pub struct BackupService;

impl BackupService {
    pub fn export_json(conn: &Connection) -> AppResult<String> {
        let app_settings = conn
            .prepare("SELECT key, value FROM app_settings ORDER BY key")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let materials = conn
            .prepare("SELECT id, name, price_per_meter, unit, is_demo FROM materials ORDER BY id")?
            .query_map([], |r| {
                Ok(BackupMaterial {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    price_per_meter: r.get(2)?,
                    unit: r.get(3)?,
                    is_demo: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let cost_components = conn
            .prepare(
                "SELECT id, name, calculation_type, default_value, default_quantity,
                        show_in_customer_detail, sort_order, is_demo
                 FROM cost_components ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupCostComponent {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    calculation_type: r.get(2)?,
                    default_value: r.get(3)?,
                    default_quantity: r.get(4)?,
                    show_in_customer_detail: r.get(5)?,
                    sort_order: r.get(6)?,
                    is_demo: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let garment_models = conn
            .prepare(
                "SELECT id, code, name, category, selling_price, calculated_price, is_demo
                 FROM garment_models ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupGarmentModel {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    selling_price: r.get(4)?,
                    calculated_price: r.get(5)?,
                    is_demo: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let garment_model_materials = conn
            .prepare(
                "SELECT garment_model_id, material_id, consumption_per_pcs, sort_order
                 FROM garment_model_materials ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupModelMaterial {
                    garment_model_id: r.get(0)?,
                    material_id: r.get(1)?,
                    consumption_per_pcs: r.get(2)?,
                    sort_order: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let garment_model_costs = conn
            .prepare(
                "SELECT garment_model_id, cost_component_id, value, quantity,
                        show_in_customer_detail, sort_order
                 FROM garment_model_costs ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupModelCost {
                    garment_model_id: r.get(0)?,
                    cost_component_id: r.get(1)?,
                    value: r.get(2)?,
                    quantity: r.get(3)?,
                    show_in_customer_detail: r.get(4)?,
                    sort_order: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let orders = conn
            .prepare(
                "SELECT id, po_number, customer_name, order_date, delivery_date, status,
                        completed_at, total_pcs, total_material_cost, total_amount, notes, is_demo
                 FROM orders ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupOrder {
                    id: r.get(0)?,
                    po_number: r.get(1)?,
                    customer_name: r.get(2)?,
                    order_date: r.get(3)?,
                    delivery_date: r.get(4)?,
                    status: r.get(5)?,
                    completed_at: r.get(6)?,
                    total_pcs: r.get(7)?,
                    total_material_cost: r.get(8)?,
                    total_amount: r.get(9)?,
                    notes: r.get(10)?,
                    is_demo: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let order_items = conn
            .prepare(
                "SELECT id, order_id, garment_model_id, model_code_snapshot, model_name_snapshot,
                        primary_material_name, konsum_override, color, po_group, customer_po_reference,
                        ship_date, cancel_date, qty_xs, qty_s, qty_m, qty_l, qty_xl, qty_xxl, qty_os,
                        total_pcs, material_cost_per_pcs, nominal_cost_per_pcs, subtotal_per_pcs,
                        percentage_cost_per_pcs, calculated_price_per_pcs, selling_price_override,
                        unit_price, line_total
                 FROM order_items ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupOrderItem {
                    id: r.get(0)?,
                    order_id: r.get(1)?,
                    garment_model_id: r.get(2)?,
                    model_code_snapshot: r.get(3)?,
                    model_name_snapshot: r.get(4)?,
                    primary_material_name: r.get(5)?,
                    konsum_override: r.get(6)?,
                    color: r.get(7)?,
                    po_group: r.get(8)?,
                    customer_po_reference: r.get(9)?,
                    ship_date: r.get(10)?,
                    cancel_date: r.get(11)?,
                    qty_xs: r.get(12)?,
                    qty_s: r.get(13)?,
                    qty_m: r.get(14)?,
                    qty_l: r.get(15)?,
                    qty_xl: r.get(16)?,
                    qty_xxl: r.get(17)?,
                    qty_os: r.get(18)?,
                    total_pcs: r.get(19)?,
                    material_cost_per_pcs: r.get(20)?,
                    nominal_cost_per_pcs: r.get(21)?,
                    subtotal_per_pcs: r.get(22)?,
                    percentage_cost_per_pcs: r.get(23)?,
                    calculated_price_per_pcs: r.get(24)?,
                    selling_price_override: r.get(25)?,
                    unit_price: r.get(26)?,
                    line_total: r.get(27)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let order_material_snapshots = conn
            .prepare(
                "SELECT order_id, order_item_id, material_id, material_name_snapshot, color_snapshot,
                        unit_snapshot, price_per_meter_snapshot, consumption_per_pcs_snapshot,
                        total_pcs_snapshot, total_meters, cost_per_pcs, total_material_cost
                 FROM order_material_snapshots ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupOrderMaterialSnapshot {
                    order_id: r.get(0)?,
                    order_item_id: r.get(1)?,
                    material_id: r.get(2)?,
                    material_name_snapshot: r.get(3)?,
                    color_snapshot: r.get(4)?,
                    unit_snapshot: r.get(5)?,
                    price_per_meter_snapshot: r.get(6)?,
                    consumption_per_pcs_snapshot: r.get(7)?,
                    total_pcs_snapshot: r.get(8)?,
                    total_meters: r.get(9)?,
                    cost_per_pcs: r.get(10)?,
                    total_material_cost: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let order_cost_snapshots = conn
            .prepare(
                "SELECT order_id, order_item_id, cost_component_id, component_name_snapshot,
                        calculation_type_snapshot, value_snapshot, quantity_snapshot,
                        cost_per_pcs, total_component_cost, show_in_customer_detail_snapshot,
                        sort_order_snapshot
                 FROM order_cost_snapshots ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(BackupOrderCostSnapshot {
                    order_id: r.get(0)?,
                    order_item_id: r.get(1)?,
                    cost_component_id: r.get(2)?,
                    component_name_snapshot: r.get(3)?,
                    calculation_type_snapshot: r.get(4)?,
                    value_snapshot: r.get(5)?,
                    quantity_snapshot: r.get(6)?,
                    cost_per_pcs: r.get(7)?,
                    total_component_cost: r.get(8)?,
                    show_in_customer_detail_snapshot: r.get(9)?,
                    sort_order_snapshot: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let payload = AppBackupPayload {
            version: 1,
            exported_at: Local::now().to_rfc3339(),
            app_settings,
            materials,
            cost_components,
            garment_models,
            garment_model_materials,
            garment_model_costs,
            orders,
            order_items,
            order_material_snapshots,
            order_cost_snapshots,
        };

        serde_json::to_string_pretty(&payload)
            .map_err(|_| AppError::Business("Gagal membuat file cadangan".to_string()))
    }

    pub fn import_json(conn: &mut Connection, json_str: &str) -> AppResult<()> {
        let payload: AppBackupPayload = serde_json::from_str(json_str).map_err(|_| {
            AppError::Validation("Format file cadangan tidak valid atau rusak".to_string())
        })?;

        if payload.version != 1 {
            return Err(AppError::Validation(
                "Versi file cadangan tidak didukung".to_string(),
            ));
        }

        let tx = conn.transaction()?;

        // Kosongkan data dengan urutan anak ke induk
        tx.execute("DELETE FROM order_cost_snapshots", [])?;
        tx.execute("DELETE FROM order_material_snapshots", [])?;
        tx.execute("DELETE FROM order_items", [])?;
        tx.execute("DELETE FROM orders", [])?;
        tx.execute("DELETE FROM garment_model_costs", [])?;
        tx.execute("DELETE FROM garment_model_materials", [])?;
        tx.execute("DELETE FROM garment_models", [])?;
        tx.execute("DELETE FROM cost_components", [])?;
        tx.execute("DELETE FROM materials", [])?;
        tx.execute("DELETE FROM app_settings", [])?;

        for (k, v) in &payload.app_settings {
            tx.execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)",
                params![k, v],
            )?;
        }

        for m in &payload.materials {
            tx.execute(
                "INSERT INTO materials (id, name, price_per_meter, unit, is_demo)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![m.id, m.name, m.price_per_meter, m.unit, m.is_demo],
            )?;
        }

        for c in &payload.cost_components {
            tx.execute(
                "INSERT INTO cost_components
                    (id, name, calculation_type, default_value, default_quantity,
                     show_in_customer_detail, sort_order, is_demo)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    c.id,
                    c.name,
                    c.calculation_type,
                    c.default_value,
                    c.default_quantity,
                    c.show_in_customer_detail,
                    c.sort_order,
                    c.is_demo
                ],
            )?;
        }

        for g in &payload.garment_models {
            tx.execute(
                "INSERT INTO garment_models
                    (id, code, name, category, selling_price, calculated_price, is_demo)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    g.id,
                    g.code,
                    g.name,
                    g.category,
                    g.selling_price,
                    g.calculated_price,
                    g.is_demo
                ],
            )?;
        }

        for mm in &payload.garment_model_materials {
            tx.execute(
                "INSERT INTO garment_model_materials
                    (garment_model_id, material_id, consumption_per_pcs, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    mm.garment_model_id,
                    mm.material_id,
                    mm.consumption_per_pcs,
                    mm.sort_order
                ],
            )?;
        }

        for mc in &payload.garment_model_costs {
            tx.execute(
                "INSERT INTO garment_model_costs
                    (garment_model_id, cost_component_id, value, quantity,
                     show_in_customer_detail, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    mc.garment_model_id,
                    mc.cost_component_id,
                    mc.value,
                    mc.quantity,
                    mc.show_in_customer_detail,
                    mc.sort_order
                ],
            )?;
        }

        for o in &payload.orders {
            tx.execute(
                "INSERT INTO orders
                    (id, po_number, customer_name, order_date, delivery_date, status,
                     completed_at, total_pcs, total_material_cost, total_amount, notes, is_demo)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    o.id,
                    o.po_number,
                    o.customer_name,
                    o.order_date,
                    o.delivery_date,
                    o.status,
                    o.completed_at,
                    o.total_pcs,
                    o.total_material_cost,
                    o.total_amount,
                    o.notes,
                    o.is_demo
                ],
            )?;
        }

        for oi in &payload.order_items {
            tx.execute(
                "INSERT INTO order_items (
                    id, order_id, garment_model_id, model_code_snapshot, model_name_snapshot,
                    primary_material_name, konsum_override, color, po_group, customer_po_reference,
                    ship_date, cancel_date, qty_xs, qty_s, qty_m, qty_l, qty_xl, qty_xxl, qty_os,
                    total_pcs, material_cost_per_pcs, nominal_cost_per_pcs, subtotal_per_pcs,
                    percentage_cost_per_pcs, calculated_price_per_pcs, selling_price_override,
                    unit_price, line_total
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28
                 )",
                params![
                    oi.id,
                    oi.order_id,
                    oi.garment_model_id,
                    oi.model_code_snapshot,
                    oi.model_name_snapshot,
                    oi.primary_material_name,
                    oi.konsum_override,
                    oi.color,
                    oi.po_group,
                    oi.customer_po_reference,
                    oi.ship_date,
                    oi.cancel_date,
                    oi.qty_xs,
                    oi.qty_s,
                    oi.qty_m,
                    oi.qty_l,
                    oi.qty_xl,
                    oi.qty_xxl,
                    oi.qty_os,
                    oi.total_pcs,
                    oi.material_cost_per_pcs,
                    oi.nominal_cost_per_pcs,
                    oi.subtotal_per_pcs,
                    oi.percentage_cost_per_pcs,
                    oi.calculated_price_per_pcs,
                    oi.selling_price_override,
                    oi.unit_price,
                    oi.line_total,
                ],
            )?;
        }

        for ms in &payload.order_material_snapshots {
            tx.execute(
                "INSERT INTO order_material_snapshots (
                    order_id, order_item_id, material_id, material_name_snapshot, color_snapshot,
                    unit_snapshot, price_per_meter_snapshot, consumption_per_pcs_snapshot,
                    total_pcs_snapshot, total_meters, cost_per_pcs, total_material_cost
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    ms.order_id,
                    ms.order_item_id,
                    ms.material_id,
                    ms.material_name_snapshot,
                    ms.color_snapshot,
                    ms.unit_snapshot,
                    ms.price_per_meter_snapshot,
                    ms.consumption_per_pcs_snapshot,
                    ms.total_pcs_snapshot,
                    ms.total_meters,
                    ms.cost_per_pcs,
                    ms.total_material_cost,
                ],
            )?;
        }

        for cs in &payload.order_cost_snapshots {
            tx.execute(
                "INSERT INTO order_cost_snapshots (
                    order_id, order_item_id, cost_component_id, component_name_snapshot,
                    calculation_type_snapshot, value_snapshot, quantity_snapshot,
                    cost_per_pcs, total_component_cost, show_in_customer_detail_snapshot,
                    sort_order_snapshot
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    cs.order_id,
                    cs.order_item_id,
                    cs.cost_component_id,
                    cs.component_name_snapshot,
                    cs.calculation_type_snapshot,
                    cs.value_snapshot,
                    cs.quantity_snapshot,
                    cs.cost_per_pcs,
                    cs.total_component_cost,
                    cs.show_in_customer_detail_snapshot,
                    cs.sort_order_snapshot,
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn write_auto_backup(conn: &Connection, backup_dir: &Path) -> AppResult<PathBuf> {
        std::fs::create_dir_all(backup_dir)?;
        let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
        let file_path = backup_dir.join(format!("cadangan_{stamp}.json"));
        let json = Self::export_json(conn)?;
        std::fs::write(&file_path, json)?;

        // Simpan maksimal 14 file cadangan otomatis terbaru
        let mut entries: Vec<_> = std::fs::read_dir(backup_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with("cadangan_") && n.ends_with(".json"))
            })
            .collect();

        entries.sort_by_key(|e| e.file_name());
        while entries.len() > 14 {
            let oldest = entries.remove(0);
            let _ = std::fs::remove_file(oldest.path());
        }

        Ok(file_path)
    }
}
