use crate::calculation::decimal::{
    format_currency_db, format_quantity_db, parse_decimal, round_currency,
};
use crate::calculation::MaterialRequirementCalculator;
use crate::domain::{
    CostComponentLineInput, MaterialLineInput, OrderItemCalculationResult, OrderStatus,
    SizeQuantities,
};
use crate::error::{AppError, AppResult};
use crate::services::garment_model_service::GarmentModelService;
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRecord {
    pub id: i64,
    pub po_number: String,
    pub customer_name: String,
    pub order_date: String,
    pub delivery_date: Option<String>,
    pub status: OrderStatus,
    pub completed_at: Option<String>,
    pub total_pcs: i32,
    pub total_material_cost: String,
    pub total_amount: String,
    pub notes: Option<String>,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItemRecord {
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
    pub sizes: SizeQuantities,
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
pub struct OrderDetail {
    pub order: OrderRecord,
    pub items: Vec<OrderItemRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateOrderInput {
    pub po_number: Option<String>,
    pub customer_name: String,
    pub order_date: Option<String>,
    pub delivery_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateOrderHeaderInput {
    pub po_number: String,
    pub customer_name: String,
    pub order_date: String,
    pub delivery_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OrderItemInput {
    pub garment_model_id: i64,
    pub color: String,
    pub sizes: SizeQuantities,
    pub selling_price_override: Option<String>,
    pub konsum_override: Option<String>,
    pub po_group: Option<String>,
    pub customer_po_reference: Option<String>,
    pub ship_date: Option<String>,
    pub cancel_date: Option<String>,
}

pub struct OrderService;

impl OrderService {
    pub fn create_order(
        conn: &Connection,
        input: &CreateOrderInput,
        is_demo: bool,
    ) -> AppResult<OrderDetail> {
        let customer_name = input.customer_name.trim().to_string();
        if customer_name.is_empty() {
            return Err(AppError::Validation(
                "Nama pelanggan wajib diisi".to_string(),
            ));
        }

        let order_date = input
            .order_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());

        let po_number = match input
            .po_number
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(po) => {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM orders WHERE LOWER(po_number) = LOWER(?1))",
                    [po],
                    |row| row.get(0),
                )?;
                if exists {
                    return Err(AppError::Validation("Nomor PO sudah digunakan".to_string()));
                }
                po.to_string()
            }
            None => Self::generate_unique_po_number(conn, &order_date)?,
        };

        let delivery_date = clean_opt(input.delivery_date.as_deref());
        let notes = clean_opt(input.notes.as_deref());

        conn.execute(
            "INSERT INTO orders (po_number, customer_name, order_date, delivery_date, status, notes, is_demo)
             VALUES (?1, ?2, ?3, ?4, 'draft', ?5, ?6)",
            params![
                po_number,
                customer_name,
                order_date,
                delivery_date,
                notes,
                i64::from(is_demo)
            ],
        )?;

        Self::get_order(conn, conn.last_insert_rowid())
    }

    pub fn get_order(conn: &Connection, order_id: i64) -> AppResult<OrderDetail> {
        let order = Self::get_order_record(conn, order_id)?;
        let mut stmt = conn.prepare(
            "SELECT id, order_id, garment_model_id, model_code_snapshot, model_name_snapshot,
                    primary_material_name, konsum_override, color, po_group, customer_po_reference,
                    ship_date, cancel_date, qty_xs, qty_s, qty_m, qty_l, qty_xl, qty_xxl, qty_os,
                    total_pcs, material_cost_per_pcs, nominal_cost_per_pcs, subtotal_per_pcs,
                    percentage_cost_per_pcs, calculated_price_per_pcs, selling_price_override,
                    unit_price, line_total
             FROM order_items
             WHERE order_id = ?1
             ORDER BY id ASC",
        )?;

        let items = stmt
            .query_map([order_id], Self::map_item_row)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(OrderDetail { order, items })
    }

    pub fn update_header(
        conn: &Connection,
        order_id: i64,
        input: &UpdateOrderHeaderInput,
    ) -> AppResult<OrderDetail> {
        let existing = Self::get_order_record(conn, order_id)?;
        Self::ensure_editable(&existing)?;

        let po_number = input.po_number.trim().to_string();
        let customer_name = input.customer_name.trim().to_string();
        let order_date = input.order_date.trim().to_string();

        if po_number.is_empty() {
            return Err(AppError::Validation("Nomor PO wajib diisi".to_string()));
        }
        if customer_name.is_empty() {
            return Err(AppError::Validation(
                "Nama pelanggan wajib diisi".to_string(),
            ));
        }
        if order_date.is_empty() {
            return Err(AppError::Validation(
                "Tanggal pesanan wajib diisi".to_string(),
            ));
        }

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM orders WHERE LOWER(po_number) = LOWER(?1) AND id != ?2)",
            params![po_number, order_id],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(AppError::Validation(
                "Nomor PO sudah digunakan PO lain".to_string(),
            ));
        }

        conn.execute(
            "UPDATE orders
             SET po_number = ?1, customer_name = ?2, order_date = ?3, delivery_date = ?4,
                 notes = ?5, updated_at = datetime('now')
             WHERE id = ?6",
            params![
                po_number,
                customer_name,
                order_date,
                clean_opt(input.delivery_date.as_deref()),
                clean_opt(input.notes.as_deref()),
                order_id
            ],
        )?;

        Self::get_order(conn, order_id)
    }

    pub fn add_item(
        conn: &mut Connection,
        order_id: i64,
        input: &OrderItemInput,
    ) -> AppResult<OrderDetail> {
        let order = Self::get_order_record(conn, order_id)?;
        Self::ensure_editable(&order)?;

        let CalculatedItemPayload {
            model_code,
            model_name,
            primary_material,
            konsum_override: konsum_override_db,
            calc,
        } = Self::calculate_item(conn, input)?;

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO order_items (
                order_id, garment_model_id, model_code_snapshot, model_name_snapshot,
                primary_material_name, konsum_override, color, po_group, customer_po_reference,
                ship_date, cancel_date, qty_xs, qty_s, qty_m, qty_l, qty_xl, qty_xxl, qty_os,
                total_pcs, material_cost_per_pcs, nominal_cost_per_pcs, subtotal_per_pcs,
                percentage_cost_per_pcs, calculated_price_per_pcs, selling_price_override,
                unit_price, line_total
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19,
                ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27
            )",
            params![
                order_id,
                input.garment_model_id,
                model_code,
                model_name,
                primary_material,
                konsum_override_db,
                calc.color,
                clean_opt(input.po_group.as_deref()),
                clean_opt(input.customer_po_reference.as_deref()),
                clean_opt(input.ship_date.as_deref()),
                clean_opt(input.cancel_date.as_deref()),
                calc.sizes.xs,
                calc.sizes.s,
                calc.sizes.m,
                calc.sizes.l,
                calc.sizes.xl,
                calc.sizes.xxl,
                calc.sizes.os,
                calc.total_pcs,
                format_currency_db(calc.model_calculation.material_cost_per_pcs),
                format_currency_db(calc.model_calculation.nominal_cost_per_pcs),
                format_currency_db(calc.model_calculation.subtotal_per_pcs),
                format_currency_db(calc.model_calculation.percentage_cost_per_pcs),
                format_currency_db(calc.model_calculation.calculated_price_per_pcs),
                calc.model_calculation
                    .selling_price_override
                    .map(format_currency_db),
                format_currency_db(calc.unit_price),
                format_currency_db(calc.line_total),
            ],
        )?;
        let item_id = tx.last_insert_rowid();
        Self::insert_snapshots(&tx, order_id, item_id, &calc)?;
        Self::recalculate_order_totals(&tx, order_id)?;
        tx.commit()?;

        Self::get_order(conn, order_id)
    }

    pub fn update_item(
        conn: &mut Connection,
        item_id: i64,
        input: &OrderItemInput,
    ) -> AppResult<OrderDetail> {
        let order_id: i64 = conn
            .query_row(
                "SELECT order_id FROM order_items WHERE id = ?1",
                [item_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound("Item pesanan tidak ditemukan".to_string()))?;

        let order = Self::get_order_record(conn, order_id)?;
        Self::ensure_editable(&order)?;

        let CalculatedItemPayload {
            model_code,
            model_name,
            primary_material,
            konsum_override: konsum_override_db,
            calc,
        } = Self::calculate_item(conn, input)?;

        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE order_items SET
                garment_model_id = ?1, model_code_snapshot = ?2, model_name_snapshot = ?3,
                primary_material_name = ?4, konsum_override = ?5, color = ?6, po_group = ?7,
                customer_po_reference = ?8, ship_date = ?9, cancel_date = ?10,
                qty_xs = ?11, qty_s = ?12, qty_m = ?13, qty_l = ?14, qty_xl = ?15,
                qty_xxl = ?16, qty_os = ?17, total_pcs = ?18,
                material_cost_per_pcs = ?19, nominal_cost_per_pcs = ?20, subtotal_per_pcs = ?21,
                percentage_cost_per_pcs = ?22, calculated_price_per_pcs = ?23,
                selling_price_override = ?24, unit_price = ?25, line_total = ?26,
                updated_at = datetime('now')
             WHERE id = ?27",
            params![
                input.garment_model_id,
                model_code,
                model_name,
                primary_material,
                konsum_override_db,
                calc.color,
                clean_opt(input.po_group.as_deref()),
                clean_opt(input.customer_po_reference.as_deref()),
                clean_opt(input.ship_date.as_deref()),
                clean_opt(input.cancel_date.as_deref()),
                calc.sizes.xs,
                calc.sizes.s,
                calc.sizes.m,
                calc.sizes.l,
                calc.sizes.xl,
                calc.sizes.xxl,
                calc.sizes.os,
                calc.total_pcs,
                format_currency_db(calc.model_calculation.material_cost_per_pcs),
                format_currency_db(calc.model_calculation.nominal_cost_per_pcs),
                format_currency_db(calc.model_calculation.subtotal_per_pcs),
                format_currency_db(calc.model_calculation.percentage_cost_per_pcs),
                format_currency_db(calc.model_calculation.calculated_price_per_pcs),
                calc.model_calculation
                    .selling_price_override
                    .map(format_currency_db),
                format_currency_db(calc.unit_price),
                format_currency_db(calc.line_total),
                item_id,
            ],
        )?;
        tx.execute(
            "DELETE FROM order_material_snapshots WHERE order_item_id = ?1",
            [item_id],
        )?;
        tx.execute(
            "DELETE FROM order_cost_snapshots WHERE order_item_id = ?1",
            [item_id],
        )?;
        Self::insert_snapshots(&tx, order_id, item_id, &calc)?;
        Self::recalculate_order_totals(&tx, order_id)?;
        tx.commit()?;

        Self::get_order(conn, order_id)
    }

    pub fn remove_item(conn: &mut Connection, item_id: i64) -> AppResult<OrderDetail> {
        let order_id: i64 = conn
            .query_row(
                "SELECT order_id FROM order_items WHERE id = ?1",
                [item_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound("Item pesanan tidak ditemukan".to_string()))?;

        let order = Self::get_order_record(conn, order_id)?;
        Self::ensure_editable(&order)?;

        let tx = conn.transaction()?;
        tx.execute("DELETE FROM order_items WHERE id = ?1", [item_id])?;
        Self::recalculate_order_totals(&tx, order_id)?;
        tx.commit()?;

        Self::get_order(conn, order_id)
    }

    pub fn mark_completed(conn: &Connection, order_id: i64) -> AppResult<OrderDetail> {
        let order = Self::get_order_record(conn, order_id)?;
        if order.status == OrderStatus::Completed {
            return Err(AppError::Business(
                "PO ini sudah ditandai selesai".to_string(),
            ));
        }
        if order.po_number.trim().is_empty() {
            return Err(AppError::Business(
                "Isi nomor PO dulu sebelum menandai selesai".to_string(),
            ));
        }
        if order.customer_name.trim().is_empty() {
            return Err(AppError::Business(
                "Isi nama pelanggan dulu sebelum menandai selesai".to_string(),
            ));
        }

        let item_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM order_items WHERE order_id = ?1",
            [order_id],
            |row| row.get(0),
        )?;
        if item_count == 0 {
            return Err(AppError::Business(
                "Tambahkan minimal satu item sebelum menandai selesai".to_string(),
            ));
        }

        conn.execute(
            "UPDATE orders
             SET status = 'completed', completed_at = datetime('now'), updated_at = datetime('now')
             WHERE id = ?1",
            [order_id],
        )?;

        Self::get_order(conn, order_id)
    }

    pub fn reopen_order(conn: &Connection, order_id: i64) -> AppResult<OrderDetail> {
        let order = Self::get_order_record(conn, order_id)?;
        if order.status == OrderStatus::Draft {
            return Err(AppError::Business(
                "PO ini masih berstatus berjalan".to_string(),
            ));
        }

        conn.execute(
            "UPDATE orders
             SET status = 'draft', completed_at = NULL, updated_at = datetime('now')
             WHERE id = ?1",
            [order_id],
        )?;

        Self::get_order(conn, order_id)
    }

    pub fn duplicate_order(conn: &mut Connection, source_order_id: i64) -> AppResult<OrderDetail> {
        let source = Self::get_order(conn, source_order_id)?;
        let today = Local::now().format("%Y-%m-%d").to_string();
        let new_po = Self::generate_unique_po_number(conn, &today)?;

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO orders (
                po_number, customer_name, order_date, delivery_date, status,
                total_pcs, total_material_cost, total_amount, notes, is_demo
             ) VALUES (?1, ?2, ?3, ?4, 'draft', ?5, ?6, ?7, ?8, 0)",
            params![
                new_po,
                source.order.customer_name,
                today,
                source.order.delivery_date,
                source.order.total_pcs,
                source.order.total_material_cost,
                source.order.total_amount,
                source.order.notes,
            ],
        )?;
        let new_order_id = tx.last_insert_rowid();

        for item in &source.items {
            tx.execute(
                "INSERT INTO order_items (
                    order_id, garment_model_id, model_code_snapshot, model_name_snapshot,
                    primary_material_name, konsum_override, color, po_group, customer_po_reference,
                    ship_date, cancel_date, qty_xs, qty_s, qty_m, qty_l, qty_xl, qty_xxl, qty_os,
                    total_pcs, material_cost_per_pcs, nominal_cost_per_pcs, subtotal_per_pcs,
                    percentage_cost_per_pcs, calculated_price_per_pcs, selling_price_override,
                    unit_price, line_total
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19,
                    ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27
                )",
                params![
                    new_order_id,
                    item.garment_model_id,
                    item.model_code_snapshot,
                    item.model_name_snapshot,
                    item.primary_material_name,
                    item.konsum_override,
                    item.color,
                    item.po_group,
                    item.customer_po_reference,
                    item.ship_date,
                    item.cancel_date,
                    item.sizes.xs,
                    item.sizes.s,
                    item.sizes.m,
                    item.sizes.l,
                    item.sizes.xl,
                    item.sizes.xxl,
                    item.sizes.os,
                    item.total_pcs,
                    item.material_cost_per_pcs,
                    item.nominal_cost_per_pcs,
                    item.subtotal_per_pcs,
                    item.percentage_cost_per_pcs,
                    item.calculated_price_per_pcs,
                    item.selling_price_override,
                    item.unit_price,
                    item.line_total,
                ],
            )?;
            let new_item_id = tx.last_insert_rowid();

            tx.execute(
                "INSERT INTO order_material_snapshots (
                    order_id, order_item_id, material_id, material_name_snapshot, color_snapshot,
                    unit_snapshot, price_per_meter_snapshot, consumption_per_pcs_snapshot,
                    total_pcs_snapshot, total_meters, cost_per_pcs, total_material_cost
                 )
                 SELECT ?1, ?2, material_id, material_name_snapshot, color_snapshot,
                        unit_snapshot, price_per_meter_snapshot, consumption_per_pcs_snapshot,
                        total_pcs_snapshot, total_meters, cost_per_pcs, total_material_cost
                 FROM order_material_snapshots WHERE order_item_id = ?3",
                params![new_order_id, new_item_id, item.id],
            )?;

            tx.execute(
                "INSERT INTO order_cost_snapshots (
                    order_id, order_item_id, cost_component_id, component_name_snapshot,
                    calculation_type_snapshot, value_snapshot, quantity_snapshot,
                    cost_per_pcs, total_component_cost, show_in_customer_detail_snapshot,
                    sort_order_snapshot
                 )
                 SELECT ?1, ?2, cost_component_id, component_name_snapshot,
                        calculation_type_snapshot, value_snapshot, quantity_snapshot,
                        cost_per_pcs, total_component_cost, show_in_customer_detail_snapshot,
                        sort_order_snapshot
                 FROM order_cost_snapshots WHERE order_item_id = ?3",
                params![new_order_id, new_item_id, item.id],
            )?;
        }

        tx.commit()?;
        Self::get_order(conn, new_order_id)
    }

    pub fn delete_order(conn: &mut Connection, order_id: i64) -> AppResult<()> {
        let order = Self::get_order_record(conn, order_id)?;
        Self::ensure_editable(&order)?;

        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM order_material_snapshots WHERE order_id = ?1",
            [order_id],
        )?;
        tx.execute(
            "DELETE FROM order_cost_snapshots WHERE order_id = ?1",
            [order_id],
        )?;
        tx.execute("DELETE FROM order_items WHERE order_id = ?1", [order_id])?;
        tx.execute("DELETE FROM orders WHERE id = ?1", [order_id])?;
        tx.commit()?;

        Ok(())
    }

    pub fn get_order_record(conn: &Connection, order_id: i64) -> AppResult<OrderRecord> {
        conn.query_row(
            "SELECT id, po_number, customer_name, order_date, delivery_date, status,
                    completed_at, total_pcs, total_material_cost, total_amount, notes, is_demo
             FROM orders WHERE id = ?1",
            [order_id],
            |row| {
                let status_str: String = row.get(5)?;
                let is_demo_int: i64 = row.get(11)?;
                Ok(OrderRecord {
                    id: row.get(0)?,
                    po_number: row.get(1)?,
                    customer_name: row.get(2)?,
                    order_date: row.get(3)?,
                    delivery_date: row.get(4)?,
                    status: OrderStatus::from_db(&status_str).unwrap_or(OrderStatus::Draft),
                    completed_at: row.get(6)?,
                    total_pcs: row.get(7)?,
                    total_material_cost: row.get(8)?,
                    total_amount: row.get(9)?,
                    notes: row.get(10)?,
                    is_demo: is_demo_int != 0,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("PO tidak ditemukan".to_string()))
    }

    fn ensure_editable(order: &OrderRecord) -> AppResult<()> {
        if order.status == OrderStatus::Completed {
            return Err(AppError::Business(
                "PO yang sudah selesai tidak dapat diubah, gunakan Buka Kembali jika perlu mengedit"
                    .to_string(),
            ));
        }
        Ok(())
    }

    fn calculate_item(
        conn: &Connection,
        input: &OrderItemInput,
    ) -> AppResult<CalculatedItemPayload> {
        let model = GarmentModelService::get(conn, input.garment_model_id)?;

        let konsum_override = match clean_opt(input.konsum_override.as_deref()) {
            Some(raw) => {
                let dec = parse_decimal(&raw, "Konsumsi bahan")?;
                if dec <= Decimal::ZERO {
                    return Err(AppError::Validation(
                        "Konsumsi bahan harus lebih besar dari nol".to_string(),
                    ));
                }
                Some(format_quantity_db(dec))
            }
            None => None,
        };

        let mat_inputs: Vec<MaterialLineInput> = model
            .materials
            .iter()
            .enumerate()
            .map(|(idx, m)| MaterialLineInput {
                material_id: Some(m.material_id),
                material_name: m.material_name.clone(),
                price_per_meter: m.price_per_meter.clone(),
                consumption_per_pcs: if idx == 0 {
                    konsum_override
                        .clone()
                        .unwrap_or_else(|| m.consumption_per_pcs.clone())
                } else {
                    m.consumption_per_pcs.clone()
                },
                unit: m.unit.clone(),
            })
            .collect();

        if mat_inputs.is_empty() {
            return Err(AppError::Business(
                "Model baju belum memiliki bahan kain".to_string(),
            ));
        }

        let cost_inputs: Vec<CostComponentLineInput> = model
            .costs
            .iter()
            .map(|c| CostComponentLineInput {
                cost_component_id: Some(c.cost_component_id),
                component_name: c.component_name.clone(),
                calculation_type: c.calculation_type,
                value: c.value.clone(),
                quantity: c.quantity.clone(),
                show_in_customer_detail: c.show_in_customer_detail,
                sort_order: c.sort_order,
            })
            .collect();

        let effective_override = clean_opt(input.selling_price_override.as_deref())
            .or_else(|| model.selling_price.clone());

        let calc = MaterialRequirementCalculator::calculate_order_item(
            &mat_inputs,
            &cost_inputs,
            &input.color,
            &input.sizes,
            effective_override.as_deref(),
        )?;

        let primary_material = model.materials.first().map(|m| m.material_name.clone());

        Ok(CalculatedItemPayload {
            model_code: model.code,
            model_name: model.name,
            primary_material,
            konsum_override,
            calc,
        })
    }

    fn insert_snapshots(
        tx: &rusqlite::Transaction<'_>,
        order_id: i64,
        item_id: i64,
        calc: &OrderItemCalculationResult,
    ) -> AppResult<()> {
        for mat in &calc.material_snapshots {
            tx.execute(
                "INSERT INTO order_material_snapshots (
                    order_id, order_item_id, material_id, material_name_snapshot, color_snapshot,
                    unit_snapshot, price_per_meter_snapshot, consumption_per_pcs_snapshot,
                    total_pcs_snapshot, total_meters, cost_per_pcs, total_material_cost
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    order_id,
                    item_id,
                    mat.material_id,
                    mat.material_name_snapshot,
                    mat.color_snapshot,
                    mat.unit_snapshot,
                    format_currency_db(mat.price_per_meter_snapshot),
                    format_quantity_db(mat.consumption_per_pcs_snapshot),
                    mat.total_pcs_snapshot,
                    format_quantity_db(mat.total_meters),
                    format_currency_db(mat.cost_per_pcs),
                    format_currency_db(mat.total_material_cost),
                ],
            )?;
        }

        for cost in &calc.cost_snapshots {
            tx.execute(
                "INSERT INTO order_cost_snapshots (
                    order_id, order_item_id, cost_component_id, component_name_snapshot,
                    calculation_type_snapshot, value_snapshot, quantity_snapshot,
                    cost_per_pcs, total_component_cost, show_in_customer_detail_snapshot,
                    sort_order_snapshot
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    order_id,
                    item_id,
                    cost.cost_component_id,
                    cost.component_name_snapshot,
                    cost.calculation_type_snapshot.as_str(),
                    format_currency_db(cost.value_snapshot),
                    format_quantity_db(cost.quantity_snapshot),
                    format_currency_db(cost.cost_per_pcs),
                    format_currency_db(cost.total_component_cost),
                    i64::from(cost.show_in_customer_detail_snapshot),
                    cost.sort_order_snapshot,
                ],
            )?;
        }

        Ok(())
    }

    fn recalculate_order_totals(tx: &rusqlite::Transaction<'_>, order_id: i64) -> AppResult<()> {
        let mut total_pcs: i32 = 0;
        let mut total_amount = Decimal::ZERO;

        {
            let mut stmt =
                tx.prepare("SELECT total_pcs, line_total FROM order_items WHERE order_id = ?1")?;
            let rows = stmt.query_map([order_id], |row| {
                Ok((row.get::<_, i32>(0)?, row.get::<_, String>(1)?))
            })?;

            for row in rows {
                let (pcs, line_total_str) = row?;
                total_pcs += pcs;
                let line_dec = Decimal::from_str(&line_total_str).unwrap_or(Decimal::ZERO);
                total_amount = round_currency(total_amount + line_dec);
            }
        }

        let mut total_material_cost = Decimal::ZERO;
        {
            let mut stmt = tx.prepare(
                "SELECT total_material_cost FROM order_material_snapshots WHERE order_id = ?1",
            )?;
            let rows = stmt.query_map([order_id], |row| row.get::<_, String>(0))?;
            for row in rows {
                let mat_dec = Decimal::from_str(&row?).unwrap_or(Decimal::ZERO);
                total_material_cost = round_currency(total_material_cost + mat_dec);
            }
        }

        tx.execute(
            "UPDATE orders
             SET total_pcs = ?1, total_material_cost = ?2, total_amount = ?3, updated_at = datetime('now')
             WHERE id = ?4",
            params![
                total_pcs,
                format_currency_db(total_material_cost),
                format_currency_db(total_amount),
                order_id
            ],
        )?;

        Ok(())
    }

    fn generate_unique_po_number(conn: &Connection, order_date: &str) -> AppResult<String> {
        let compact_date = order_date.replace('-', "");
        let prefix = format!("PO-{compact_date}");
        let mut seq = 1;
        loop {
            let candidate = format!("{prefix}-{seq:03}");
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM orders WHERE LOWER(po_number) = LOWER(?1))",
                [&candidate],
                |row| row.get(0),
            )?;
            if !exists {
                return Ok(candidate);
            }
            seq += 1;
        }
    }

    fn map_item_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OrderItemRecord> {
        Ok(OrderItemRecord {
            id: row.get(0)?,
            order_id: row.get(1)?,
            garment_model_id: row.get(2)?,
            model_code_snapshot: row.get(3)?,
            model_name_snapshot: row.get(4)?,
            primary_material_name: row.get(5)?,
            konsum_override: row.get(6)?,
            color: row.get(7)?,
            po_group: row.get(8)?,
            customer_po_reference: row.get(9)?,
            ship_date: row.get(10)?,
            cancel_date: row.get(11)?,
            sizes: SizeQuantities {
                xs: row.get(12)?,
                s: row.get(13)?,
                m: row.get(14)?,
                l: row.get(15)?,
                xl: row.get(16)?,
                xxl: row.get(17)?,
                os: row.get(18)?,
            },
            total_pcs: row.get(19)?,
            material_cost_per_pcs: row.get(20)?,
            nominal_cost_per_pcs: row.get(21)?,
            subtotal_per_pcs: row.get(22)?,
            percentage_cost_per_pcs: row.get(23)?,
            calculated_price_per_pcs: row.get(24)?,
            selling_price_override: row.get(25)?,
            unit_price: row.get(26)?,
            line_total: row.get(27)?,
        })
    }
}

struct CalculatedItemPayload {
    model_code: String,
    model_name: String,
    primary_material: Option<String>,
    konsum_override: Option<String>,
    calc: OrderItemCalculationResult,
}

fn clean_opt(val: Option<&str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}
