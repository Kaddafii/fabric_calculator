use crate::calculation::decimal::{format_currency_db, format_quantity_db, round_quantity};
use crate::calculation::MaterialRequirementCalculator;
use crate::domain::{
    CostCalculationType, CostComponentLineInput, MaterialLineInput, ModelCalculationResult,
};
use crate::error::{AppError, AppResult};
use crate::services::cost_component_service::CostComponentService;
use crate::services::material_service::MaterialService;
use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarmentModelMaterialItem {
    pub id: i64,
    pub material_id: i64,
    pub material_name: String,
    pub unit: String,
    pub price_per_meter: String,
    pub consumption_per_pcs: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarmentModelCostItem {
    pub id: i64,
    pub cost_component_id: i64,
    pub component_name: String,
    pub calculation_type: CostCalculationType,
    pub value: String,
    pub quantity: String,
    pub show_in_customer_detail: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarmentModelSummary {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category: String,
    pub selling_price: Option<String>,
    pub calculated_price: String,
    pub effective_price: String,
    pub material_count: i64,
    pub primary_material_name: Option<String>,
    pub primary_material_unit: Option<String>,
    pub primary_consumption_per_pcs: Option<String>,
    pub other_consumption_per_pcs: Option<String>,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GarmentModelDetail {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub category: String,
    pub selling_price: Option<String>,
    pub calculated_price: String,
    pub effective_price: String,
    pub is_demo: bool,
    pub materials: Vec<GarmentModelMaterialItem>,
    pub costs: Vec<GarmentModelCostItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelMaterialInput {
    pub material_id: i64,
    pub consumption_per_pcs: String,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelCostInput {
    pub cost_component_id: i64,
    pub value: String,
    pub quantity: Option<String>,
    pub show_in_customer_detail: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertGarmentModelInput {
    pub code: String,
    pub name: String,
    pub category: Option<String>,
    pub selling_price: Option<String>,
    pub materials: Vec<ModelMaterialInput>,
    pub costs: Vec<ModelCostInput>,
}

pub struct GarmentModelService;

impl GarmentModelService {
    pub fn list(conn: &Connection, search: Option<&str>) -> AppResult<Vec<GarmentModelSummary>> {
        let term = search
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let mut stmt = conn.prepare(
            "SELECT gm.id, gm.code, gm.name, gm.category, gm.selling_price, gm.calculated_price, gm.is_demo,
                    (SELECT COUNT(*) FROM garment_model_materials gmm WHERE gmm.garment_model_id = gm.id) AS material_count,
                    (SELECT m.name FROM garment_model_materials gmm
                     JOIN materials m ON m.id = gmm.material_id
                     WHERE gmm.garment_model_id = gm.id
                     ORDER BY gmm.sort_order ASC, gmm.id ASC LIMIT 1) AS primary_material_name,
                    (SELECT m.unit FROM garment_model_materials gmm
                     JOIN materials m ON m.id = gmm.material_id
                     WHERE gmm.garment_model_id = gm.id
                     ORDER BY gmm.sort_order ASC, gmm.id ASC LIMIT 1) AS primary_material_unit,
                    (SELECT gmm.consumption_per_pcs FROM garment_model_materials gmm
                     WHERE gmm.garment_model_id = gm.id
                     ORDER BY gmm.sort_order ASC, gmm.id ASC LIMIT 1) AS primary_consumption_per_pcs
             FROM garment_models gm
             WHERE (?1 IS NULL OR gm.code LIKE ?1 OR gm.name LIKE ?1 OR gm.category LIKE ?1)
             ORDER BY gm.name ASC",
        )?;

        let mut rows = stmt
            .query_map(params![term], |row| {
                let selling_price: Option<String> = row.get(4)?;
                let calculated_price: String = row.get(5)?;
                let effective_price = selling_price
                    .clone()
                    .unwrap_or_else(|| calculated_price.clone());
                let is_demo_int: i64 = row.get(6)?;
                Ok(GarmentModelSummary {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    category: row.get(3)?,
                    selling_price,
                    calculated_price,
                    effective_price,
                    material_count: row.get(7)?,
                    primary_material_name: row.get(8)?,
                    primary_material_unit: row.get(9)?,
                    primary_consumption_per_pcs: row.get(10)?,
                    other_consumption_per_pcs: None,
                    is_demo: is_demo_int != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut cons_stmt = conn.prepare(
            "SELECT consumption_per_pcs FROM garment_model_materials
             WHERE garment_model_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )?;
        for model in &mut rows {
            let mat_cons: Vec<String> = cons_stmt
                .query_map([model.id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            if mat_cons.len() > 1 {
                let mut sum = Decimal::ZERO;
                for c in mat_cons.iter().skip(1) {
                    sum = round_quantity(sum + Decimal::from_str(c).unwrap_or(Decimal::ZERO));
                }
                model.other_consumption_per_pcs = Some(format_quantity_db(sum));
            }
        }

        Ok(rows)
    }

    pub fn get(conn: &Connection, id: i64) -> AppResult<GarmentModelDetail> {
        let model = conn
            .query_row(
                "SELECT id, code, name, category, selling_price, calculated_price, is_demo
                 FROM garment_models WHERE id = ?1",
                [id],
                |row| {
                    let selling_price: Option<String> = row.get(4)?;
                    let calculated_price: String = row.get(5)?;
                    let effective_price = selling_price
                        .clone()
                        .unwrap_or_else(|| calculated_price.clone());
                    let is_demo_int: i64 = row.get(6)?;
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        selling_price,
                        calculated_price,
                        effective_price,
                        is_demo_int != 0,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound("Model baju tidak ditemukan".to_string()))?;

        let mut mat_stmt = conn.prepare(
            "SELECT gmm.id, gmm.material_id, m.name, m.unit, m.price_per_meter,
                    gmm.consumption_per_pcs, gmm.sort_order
             FROM garment_model_materials gmm
             JOIN materials m ON m.id = gmm.material_id
             WHERE gmm.garment_model_id = ?1
             ORDER BY gmm.sort_order ASC, gmm.id ASC",
        )?;
        let materials = mat_stmt
            .query_map([id], |row| {
                Ok(GarmentModelMaterialItem {
                    id: row.get(0)?,
                    material_id: row.get(1)?,
                    material_name: row.get(2)?,
                    unit: row.get(3)?,
                    price_per_meter: row.get(4)?,
                    consumption_per_pcs: row.get(5)?,
                    sort_order: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut cost_stmt = conn.prepare(
            "SELECT gmc.id, gmc.cost_component_id, cc.name, cc.calculation_type,
                    gmc.value, gmc.quantity, gmc.show_in_customer_detail, gmc.sort_order
             FROM garment_model_costs gmc
             JOIN cost_components cc ON cc.id = gmc.cost_component_id
             WHERE gmc.garment_model_id = ?1
             ORDER BY gmc.sort_order ASC, gmc.id ASC",
        )?;
        let costs = cost_stmt
            .query_map([id], |row| {
                let type_str: String = row.get(3)?;
                let show_int: i64 = row.get(6)?;
                Ok(GarmentModelCostItem {
                    id: row.get(0)?,
                    cost_component_id: row.get(1)?,
                    component_name: row.get(2)?,
                    calculation_type: CostCalculationType::from_db(&type_str)
                        .unwrap_or(CostCalculationType::PerPcs),
                    value: row.get(4)?,
                    quantity: row.get(5)?,
                    show_in_customer_detail: show_int != 0,
                    sort_order: row.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(GarmentModelDetail {
            id: model.0,
            code: model.1,
            name: model.2,
            category: model.3,
            selling_price: model.4,
            calculated_price: model.5,
            effective_price: model.6,
            is_demo: model.7,
            materials,
            costs,
        })
    }

    pub fn calculate_preview(
        conn: &Connection,
        input: &UpsertGarmentModelInput,
    ) -> AppResult<ModelCalculationResult> {
        let (mat_inputs, cost_inputs) = Self::build_calculation_inputs(conn, input)?;
        MaterialRequirementCalculator::calculate_model(
            &mat_inputs,
            &cost_inputs,
            input.selling_price.as_deref(),
        )
    }

    pub fn create(
        conn: &mut Connection,
        input: &UpsertGarmentModelInput,
        is_demo: bool,
    ) -> AppResult<GarmentModelDetail> {
        let (code, name, category) = Self::validate_header(input)?;
        let (mat_inputs, cost_inputs) = Self::build_calculation_inputs(conn, input)?;
        let calc = MaterialRequirementCalculator::calculate_model(
            &mat_inputs,
            &cost_inputs,
            input.selling_price.as_deref(),
        )?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM garment_models WHERE LOWER(code) = LOWER(?1))",
            [&code],
            |row| row.get(0),
        )?;
        if exists {
            return Err(AppError::Validation(
                "Kode model baju sudah digunakan".to_string(),
            ));
        }

        let selling_price_db = calc.selling_price_override.map(format_currency_db);
        let calculated_price_db = format_currency_db(calc.calculated_price_per_pcs);

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO garment_models (code, name, category, selling_price, calculated_price, is_demo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                code,
                name,
                category,
                selling_price_db,
                calculated_price_db,
                i64::from(is_demo)
            ],
        )?;
        let model_id = tx.last_insert_rowid();
        Self::sync_lines(&tx, model_id, &calc)?;
        tx.commit()?;

        Self::get(conn, model_id)
    }

    pub fn update(
        conn: &mut Connection,
        id: i64,
        input: &UpsertGarmentModelInput,
    ) -> AppResult<GarmentModelDetail> {
        Self::get(conn, id)?;
        let (code, name, category) = Self::validate_header(input)?;
        let (mat_inputs, cost_inputs) = Self::build_calculation_inputs(conn, input)?;
        let calc = MaterialRequirementCalculator::calculate_model(
            &mat_inputs,
            &cost_inputs,
            input.selling_price.as_deref(),
        )?;

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM garment_models WHERE LOWER(code) = LOWER(?1) AND id != ?2)",
            params![code, id],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(AppError::Validation(
                "Kode model baju sudah digunakan model lain".to_string(),
            ));
        }

        let selling_price_db = calc.selling_price_override.map(format_currency_db);
        let calculated_price_db = format_currency_db(calc.calculated_price_per_pcs);

        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE garment_models
             SET code = ?1, name = ?2, category = ?3, selling_price = ?4,
                 calculated_price = ?5, updated_at = datetime('now')
             WHERE id = ?6",
            params![
                code,
                name,
                category,
                selling_price_db,
                calculated_price_db,
                id
            ],
        )?;
        tx.execute(
            "DELETE FROM garment_model_materials WHERE garment_model_id = ?1",
            [id],
        )?;
        tx.execute(
            "DELETE FROM garment_model_costs WHERE garment_model_id = ?1",
            [id],
        )?;
        Self::sync_lines(&tx, id, &calc)?;
        tx.commit()?;

        Self::get(conn, id)
    }

    pub fn duplicate(conn: &mut Connection, id: i64) -> AppResult<GarmentModelDetail> {
        let source = Self::get(conn, id)?;
        let new_code = Self::generate_copy_code(conn, &source.code)?;

        let input = UpsertGarmentModelInput {
            code: new_code,
            name: format!("{} (Salinan)", source.name),
            category: Some(source.category),
            selling_price: source.selling_price,
            materials: source
                .materials
                .iter()
                .map(|m| ModelMaterialInput {
                    material_id: m.material_id,
                    consumption_per_pcs: m.consumption_per_pcs.clone(),
                    sort_order: Some(m.sort_order),
                })
                .collect(),
            costs: source
                .costs
                .iter()
                .map(|c| ModelCostInput {
                    cost_component_id: c.cost_component_id,
                    value: c.value.clone(),
                    quantity: Some(c.quantity.clone()),
                    show_in_customer_detail: Some(c.show_in_customer_detail),
                    sort_order: Some(c.sort_order),
                })
                .collect(),
        };

        Self::create(conn, &input, false)
    }

    pub fn delete(conn: &Connection, id: i64) -> AppResult<()> {
        Self::get(conn, id)?;

        let in_order: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM order_items WHERE garment_model_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if in_order {
            return Err(AppError::Business(
                "Model baju tidak dapat dihapus karena sudah dipakai di PO".to_string(),
            ));
        }

        conn.execute("DELETE FROM garment_models WHERE id = ?1", [id])?;
        Ok(())
    }

    fn validate_header(input: &UpsertGarmentModelInput) -> AppResult<(String, String, String)> {
        let code = input.code.trim().to_string();
        let name = input.name.trim().to_string();
        if code.is_empty() {
            return Err(AppError::Validation("Kode model wajib diisi".to_string()));
        }
        if name.is_empty() {
            return Err(AppError::Validation("Nama model wajib diisi".to_string()));
        }
        let category = input
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Umum")
            .to_string();
        Ok((code, name, category))
    }

    fn build_calculation_inputs(
        conn: &Connection,
        input: &UpsertGarmentModelInput,
    ) -> AppResult<(Vec<MaterialLineInput>, Vec<CostComponentLineInput>)> {
        let mut mat_inputs = Vec::with_capacity(input.materials.len());
        let mut seen_materials = std::collections::HashSet::new();

        for item in &input.materials {
            if !seen_materials.insert(item.material_id) {
                return Err(AppError::Validation(
                    "Bahan kain yang sama tidak boleh dipilih dua kali pada satu model".to_string(),
                ));
            }
            let mat = MaterialService::get(conn, item.material_id)?;
            mat_inputs.push(MaterialLineInput {
                material_id: Some(mat.id),
                material_name: mat.name,
                price_per_meter: mat.price_per_meter,
                consumption_per_pcs: item.consumption_per_pcs.clone(),
                unit: mat.unit,
            });
        }

        let mut cost_inputs = Vec::with_capacity(input.costs.len());
        let mut seen_costs = std::collections::HashSet::new();

        for (idx, item) in input.costs.iter().enumerate() {
            if !seen_costs.insert(item.cost_component_id) {
                return Err(AppError::Validation(
                    "Komponen biaya yang sama tidak boleh dipilih dua kali pada satu model"
                        .to_string(),
                ));
            }
            let comp = CostComponentService::get(conn, item.cost_component_id)?;
            cost_inputs.push(CostComponentLineInput {
                cost_component_id: Some(comp.id),
                component_name: comp.name,
                calculation_type: comp.calculation_type,
                value: item.value.clone(),
                quantity: item
                    .quantity
                    .clone()
                    .unwrap_or_else(|| comp.default_quantity.clone()),
                show_in_customer_detail: item
                    .show_in_customer_detail
                    .unwrap_or(comp.show_in_customer_detail),
                sort_order: item.sort_order.unwrap_or((idx + 1) as i32),
            });
        }

        Ok((mat_inputs, cost_inputs))
    }

    fn sync_lines(
        tx: &rusqlite::Transaction<'_>,
        model_id: i64,
        calc: &ModelCalculationResult,
    ) -> AppResult<()> {
        for (idx, line) in calc.material_lines.iter().enumerate() {
            let mat_id = line
                .material_id
                .ok_or_else(|| AppError::Business("ID bahan kain tidak valid".to_string()))?;
            tx.execute(
                "INSERT INTO garment_model_materials (garment_model_id, material_id, consumption_per_pcs, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    model_id,
                    mat_id,
                    format_quantity_db(line.consumption_per_pcs),
                    (idx + 1) as i32
                ],
            )?;
        }

        for line in &calc.cost_lines {
            let comp_id = line
                .cost_component_id
                .ok_or_else(|| AppError::Business("ID komponen biaya tidak valid".to_string()))?;
            tx.execute(
                "INSERT INTO garment_model_costs
                    (garment_model_id, cost_component_id, value, quantity, show_in_customer_detail, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    model_id,
                    comp_id,
                    format_currency_db(line.value),
                    format_quantity_db(line.quantity),
                    i64::from(line.show_in_customer_detail),
                    line.sort_order
                ],
            )?;
        }

        Ok(())
    }

    fn generate_copy_code(conn: &Connection, base_code: &str) -> AppResult<String> {
        let mut seq = 1;
        loop {
            let candidate = if seq == 1 {
                format!("{base_code}-COPY")
            } else {
                format!("{base_code}-COPY-{seq}")
            };
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM garment_models WHERE LOWER(code) = LOWER(?1))",
                [&candidate],
                |row| row.get(0),
            )?;
            if !exists {
                return Ok(candidate);
            }
            seq += 1;
        }
    }
}
