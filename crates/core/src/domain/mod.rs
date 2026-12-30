pub mod enums;

pub use enums::{CostCalculationType, GarmentSize, OrderStatus};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterialLineInput {
    pub material_id: Option<i64>,
    pub material_name: String,
    pub price_per_meter: String,
    pub consumption_per_pcs: String,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CostComponentLineInput {
    pub cost_component_id: Option<i64>,
    pub component_name: String,
    pub calculation_type: CostCalculationType,
    pub value: String,
    pub quantity: String,
    pub show_in_customer_detail: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterialLineCalc {
    pub material_id: Option<i64>,
    pub material_name: String,
    pub unit: String,
    pub price_per_meter: Decimal,
    pub consumption_per_pcs: Decimal,
    pub cost_per_pcs: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CostLineCalc {
    pub cost_component_id: Option<i64>,
    pub component_name: String,
    pub calculation_type: CostCalculationType,
    pub value: Decimal,
    pub quantity: Decimal,
    pub cost_per_pcs: Decimal,
    pub show_in_customer_detail: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelCalculationResult {
    pub material_lines: Vec<MaterialLineCalc>,
    pub cost_lines: Vec<CostLineCalc>,
    pub material_cost_per_pcs: Decimal,
    pub nominal_cost_per_pcs: Decimal,
    pub subtotal_per_pcs: Decimal,
    pub percentage_cost_per_pcs: Decimal,
    pub calculated_price_per_pcs: Decimal,
    pub selling_price_override: Option<Decimal>,
    pub effective_unit_price: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SizeQuantities {
    pub xs: i32,
    pub s: i32,
    pub m: i32,
    pub l: i32,
    pub xl: i32,
    pub xxl: i32,
    pub os: i32,
}

impl SizeQuantities {
    pub fn total(&self) -> i32 {
        self.xs + self.s + self.m + self.l + self.xl + self.xxl + self.os
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterialSnapshotCalc {
    pub material_id: Option<i64>,
    pub material_name_snapshot: String,
    pub color_snapshot: String,
    pub unit_snapshot: String,
    pub price_per_meter_snapshot: Decimal,
    pub consumption_per_pcs_snapshot: Decimal,
    pub total_pcs_snapshot: i32,
    pub total_meters: Decimal,
    pub cost_per_pcs: Decimal,
    pub total_material_cost: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CostSnapshotCalc {
    pub cost_component_id: Option<i64>,
    pub component_name_snapshot: String,
    pub calculation_type_snapshot: CostCalculationType,
    pub value_snapshot: Decimal,
    pub quantity_snapshot: Decimal,
    pub cost_per_pcs: Decimal,
    pub total_component_cost: Decimal,
    pub show_in_customer_detail_snapshot: bool,
    pub sort_order_snapshot: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrderItemCalculationResult {
    pub model_calculation: ModelCalculationResult,
    pub color: String,
    pub sizes: SizeQuantities,
    pub total_pcs: i32,
    pub unit_price: Decimal,
    pub line_total: Decimal,
    pub total_material_cost: Decimal,
    pub material_snapshots: Vec<MaterialSnapshotCalc>,
    pub cost_snapshots: Vec<CostSnapshotCalc>,
}
