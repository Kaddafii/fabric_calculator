use crate::calculation::decimal::{format_currency_db, parse_decimal};
use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialRecord {
    pub id: i64,
    pub name: String,
    pub price_per_meter: String,
    pub unit: String,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertMaterialInput {
    pub name: String,
    pub price_per_meter: String,
    pub unit: Option<String>,
}

pub struct MaterialService;

impl MaterialService {
    pub fn list(conn: &Connection, search: Option<&str>) -> AppResult<Vec<MaterialRecord>> {
        let term = search
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let mut stmt = conn.prepare(
            "SELECT id, name, price_per_meter, unit, is_demo
             FROM materials
             WHERE (?1 IS NULL OR name LIKE ?1)
             ORDER BY name ASC",
        )?;

        let rows = stmt
            .query_map(params![term], |row| {
                let is_demo_int: i64 = row.get(4)?;
                Ok(MaterialRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    price_per_meter: row.get(2)?,
                    unit: row.get(3)?,
                    is_demo: is_demo_int != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rows)
    }

    pub fn get(conn: &Connection, id: i64) -> AppResult<MaterialRecord> {
        conn.query_row(
            "SELECT id, name, price_per_meter, unit, is_demo FROM materials WHERE id = ?1",
            [id],
            |row| {
                let is_demo_int: i64 = row.get(4)?;
                Ok(MaterialRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    price_per_meter: row.get(2)?,
                    unit: row.get(3)?,
                    is_demo: is_demo_int != 0,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Bahan kain tidak ditemukan".to_string()))
    }

    pub fn create(
        conn: &Connection,
        input: &UpsertMaterialInput,
        is_demo: bool,
    ) -> AppResult<MaterialRecord> {
        let (name, price_str, unit) = Self::validate_input(input)?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM materials WHERE LOWER(name) = LOWER(?1))",
            [&name],
            |row| row.get(0),
        )?;
        if exists {
            return Err(AppError::Validation(
                "Nama bahan kain sudah ada".to_string(),
            ));
        }

        conn.execute(
            "INSERT INTO materials (name, price_per_meter, unit, is_demo)
             VALUES (?1, ?2, ?3, ?4)",
            params![name, price_str, unit, i64::from(is_demo)],
        )?;

        Self::get(conn, conn.last_insert_rowid())
    }

    pub fn update(
        conn: &Connection,
        id: i64,
        input: &UpsertMaterialInput,
    ) -> AppResult<MaterialRecord> {
        Self::get(conn, id)?;
        let (name, price_str, unit) = Self::validate_input(input)?;

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM materials WHERE LOWER(name) = LOWER(?1) AND id != ?2)",
            params![name, id],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(AppError::Validation(
                "Nama bahan kain sudah digunakan bahan lain".to_string(),
            ));
        }

        conn.execute(
            "UPDATE materials
             SET name = ?1, price_per_meter = ?2, unit = ?3, updated_at = datetime('now')
             WHERE id = ?4",
            params![name, price_str, unit, id],
        )?;

        Self::get(conn, id)
    }

    pub fn delete(conn: &Connection, id: i64) -> AppResult<()> {
        Self::get(conn, id)?;

        let in_model: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM garment_model_materials WHERE material_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if in_model {
            return Err(AppError::Business(
                "Bahan kain tidak dapat dihapus karena masih dipakai pada model baju".to_string(),
            ));
        }

        let in_order: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM order_material_snapshots WHERE material_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if in_order {
            return Err(AppError::Business(
                "Bahan kain tidak dapat dihapus karena tercatat pada riwayat PO".to_string(),
            ));
        }

        conn.execute("DELETE FROM materials WHERE id = ?1", [id])?;
        Ok(())
    }

    fn validate_input(input: &UpsertMaterialInput) -> AppResult<(String, String, String)> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Nama bahan kain wajib diisi".to_string(),
            ));
        }
        if name.len() > 150 {
            return Err(AppError::Validation(
                "Nama bahan kain maksimal 150 karakter".to_string(),
            ));
        }

        let price = parse_decimal(&input.price_per_meter, "Harga per meter")?;
        if price < Decimal::ZERO {
            return Err(AppError::Validation(
                "Harga per meter tidak boleh negatif".to_string(),
            ));
        }

        let unit = input
            .unit
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("m")
            .to_string();

        Ok((name, format_currency_db(price), unit))
    }
}
