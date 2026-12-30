use crate::calculation::decimal::{format_currency_db, format_quantity_db, parse_decimal};
use crate::domain::CostCalculationType;
use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostComponentRecord {
    pub id: i64,
    pub name: String,
    pub calculation_type: CostCalculationType,
    pub default_value: String,
    pub default_quantity: String,
    pub show_in_customer_detail: bool,
    pub sort_order: i32,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertCostComponentInput {
    pub name: String,
    pub calculation_type: CostCalculationType,
    pub default_value: String,
    pub default_quantity: Option<String>,
    pub show_in_customer_detail: bool,
    pub sort_order: Option<i32>,
}

pub struct CostComponentService;

impl CostComponentService {
    pub fn list(conn: &Connection) -> AppResult<Vec<CostComponentRecord>> {
        let mut stmt = conn.prepare(
            "SELECT id, name, calculation_type, default_value, default_quantity,
                    show_in_customer_detail, sort_order, is_demo
             FROM cost_components
             ORDER BY sort_order ASC, id ASC",
        )?;

        let rows = stmt
            .query_map([], Self::map_row)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rows)
    }

    pub fn get(conn: &Connection, id: i64) -> AppResult<CostComponentRecord> {
        conn.query_row(
            "SELECT id, name, calculation_type, default_value, default_quantity,
                    show_in_customer_detail, sort_order, is_demo
             FROM cost_components WHERE id = ?1",
            [id],
            Self::map_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Komponen biaya tidak ditemukan".to_string()))
    }

    pub fn create(
        conn: &Connection,
        input: &UpsertCostComponentInput,
        is_demo: bool,
    ) -> AppResult<CostComponentRecord> {
        let (name, value_str, qty_str, sort_order) = Self::validate_input(input)?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cost_components WHERE LOWER(name) = LOWER(?1))",
            [&name],
            |row| row.get(0),
        )?;
        if exists {
            return Err(AppError::Validation(
                "Nama komponen biaya sudah ada".to_string(),
            ));
        }

        conn.execute(
            "INSERT INTO cost_components
                (name, calculation_type, default_value, default_quantity, show_in_customer_detail, sort_order, is_demo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                name,
                input.calculation_type.as_str(),
                value_str,
                qty_str,
                i64::from(input.show_in_customer_detail),
                sort_order,
                i64::from(is_demo)
            ],
        )?;

        Self::get(conn, conn.last_insert_rowid())
    }

    pub fn update(
        conn: &Connection,
        id: i64,
        input: &UpsertCostComponentInput,
    ) -> AppResult<CostComponentRecord> {
        Self::get(conn, id)?;
        let (name, value_str, qty_str, sort_order) = Self::validate_input(input)?;

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cost_components WHERE LOWER(name) = LOWER(?1) AND id != ?2)",
            params![name, id],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(AppError::Validation(
                "Nama komponen biaya sudah digunakan komponen lain".to_string(),
            ));
        }

        conn.execute(
            "UPDATE cost_components
             SET name = ?1, calculation_type = ?2, default_value = ?3, default_quantity = ?4,
                 show_in_customer_detail = ?5, sort_order = ?6, updated_at = datetime('now')
             WHERE id = ?7",
            params![
                name,
                input.calculation_type.as_str(),
                value_str,
                qty_str,
                i64::from(input.show_in_customer_detail),
                sort_order,
                id
            ],
        )?;

        Self::get(conn, id)
    }

    pub fn delete(conn: &Connection, id: i64) -> AppResult<()> {
        Self::get(conn, id)?;

        let in_model: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM garment_model_costs WHERE cost_component_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if in_model {
            return Err(AppError::Business(
                "Komponen biaya tidak dapat dihapus karena masih dipakai pada model baju"
                    .to_string(),
            ));
        }

        let in_order: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM order_cost_snapshots WHERE cost_component_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if in_order {
            return Err(AppError::Business(
                "Komponen biaya tidak dapat dihapus karena tercatat pada riwayat PO".to_string(),
            ));
        }

        conn.execute("DELETE FROM cost_components WHERE id = ?1", [id])?;
        Ok(())
    }

    fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CostComponentRecord> {
        let type_str: String = row.get(2)?;
        let calc_type =
            CostCalculationType::from_db(&type_str).unwrap_or(CostCalculationType::PerPcs);
        let show_int: i64 = row.get(5)?;
        let is_demo_int: i64 = row.get(7)?;
        Ok(CostComponentRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            calculation_type: calc_type,
            default_value: row.get(3)?,
            default_quantity: row.get(4)?,
            show_in_customer_detail: show_int != 0,
            sort_order: row.get(6)?,
            is_demo: is_demo_int != 0,
        })
    }

    fn validate_input(
        input: &UpsertCostComponentInput,
    ) -> AppResult<(String, String, String, i32)> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Nama komponen biaya wajib diisi".to_string(),
            ));
        }
        if name.len() > 150 {
            return Err(AppError::Validation(
                "Nama komponen biaya maksimal 150 karakter".to_string(),
            ));
        }

        let value = parse_decimal(&input.default_value, "Nilai komponen biaya")?;
        if value < Decimal::ZERO {
            return Err(AppError::Validation(
                "Nilai komponen biaya tidak boleh negatif".to_string(),
            ));
        }

        let qty_raw = input.default_quantity.as_deref().unwrap_or("1");
        let qty = parse_decimal(qty_raw, "Jumlah komponen biaya")?;
        if qty < Decimal::ZERO {
            return Err(AppError::Validation(
                "Jumlah komponen biaya tidak boleh negatif".to_string(),
            ));
        }

        let effective_qty = if input.calculation_type == CostCalculationType::PerPcs {
            Decimal::ONE
        } else {
            qty
        };

        Ok((
            name,
            format_currency_db(value),
            format_quantity_db(effective_qty),
            input.sort_order.unwrap_or(0),
        ))
    }
}
