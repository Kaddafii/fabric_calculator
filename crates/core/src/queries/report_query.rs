use crate::calculation::decimal::{
    format_currency_db, format_quantity_db, round_currency, round_quantity,
};
use crate::domain::CostCalculationType;
use crate::error::AppResult;
use crate::services::{OrderItemRecord, OrderRecord, OrderService};
use rusqlite::Connection;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;
use std::str::FromStr;

#[derive(Debug, Clone, Serialize)]
pub struct FabricRecapLine {
    pub material_name: String,
    pub color: String,
    pub unit: String,
    pub price_per_meter: String,
    pub total_pcs: i32,
    pub total_meters: String,
    pub total_material_cost: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FabricRecapReport {
    pub order: OrderRecord,
    pub lines: Vec<FabricRecapLine>,
    pub grand_total_pcs: i32,
    pub grand_total_meters: String,
    pub grand_total_material_cost: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CombinedFabricRecapReport {
    pub orders: Vec<OrderRecord>,
    pub lines: Vec<FabricRecapLine>,
    pub grand_total_pcs: i32,
    pub grand_total_meters: String,
    pub grand_total_material_cost: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostDetailMaterialLine {
    pub material_name: String,
    pub color: String,
    pub unit: String,
    pub price_per_meter: String,
    pub consumption_per_pcs: String,
    pub cost_per_pcs: String,
    pub total_meters: String,
    pub total_material_cost: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostDetailCostLine {
    pub component_name: String,
    pub calculation_type: CostCalculationType,
    pub value: String,
    pub quantity: String,
    pub cost_per_pcs: String,
    pub total_component_cost: String,
    pub show_in_customer_detail: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostDetailItemBlock {
    pub item: OrderItemRecord,
    pub materials: Vec<CostDetailMaterialLine>,
    pub costs: Vec<CostDetailCostLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderCostDetailReport {
    pub order: OrderRecord,
    pub items: Vec<CostDetailItemBlock>,
}

pub struct ReportQuery;

impl ReportQuery {
    pub fn fabric_recap(conn: &Connection, order_id: i64) -> AppResult<FabricRecapReport> {
        let order = OrderService::get_order_record(conn, order_id)?;
        let (lines, grand_total_pcs, grand_total_meters, grand_total_material_cost) =
            Self::aggregate_fabric_snapshots(conn, &[order_id])?;

        Ok(FabricRecapReport {
            order,
            lines,
            grand_total_pcs,
            grand_total_meters,
            grand_total_material_cost,
        })
    }

    pub fn combined_fabric_recap(
        conn: &Connection,
        order_ids: &[i64],
    ) -> AppResult<CombinedFabricRecapReport> {
        let mut orders = Vec::with_capacity(order_ids.len());
        for &id in order_ids {
            orders.push(OrderService::get_order_record(conn, id)?);
        }

        let (lines, grand_total_pcs, grand_total_meters, grand_total_material_cost) =
            Self::aggregate_fabric_snapshots(conn, order_ids)?;

        Ok(CombinedFabricRecapReport {
            orders,
            lines,
            grand_total_pcs,
            grand_total_meters,
            grand_total_material_cost,
        })
    }

    pub fn cost_detail(conn: &Connection, order_id: i64) -> AppResult<OrderCostDetailReport> {
        let detail = OrderService::get_order(conn, order_id)?;
        let mut mat_stmt = conn.prepare(
            "SELECT material_name_snapshot, color_snapshot, unit_snapshot,
                    price_per_meter_snapshot, consumption_per_pcs_snapshot,
                    cost_per_pcs, total_meters, total_material_cost
             FROM order_material_snapshots
             WHERE order_item_id = ?1
             ORDER BY id ASC",
        )?;
        let mut cost_stmt = conn.prepare(
            "SELECT component_name_snapshot, calculation_type_snapshot, value_snapshot,
                    quantity_snapshot, cost_per_pcs, total_component_cost,
                    show_in_customer_detail_snapshot
             FROM order_cost_snapshots
             WHERE order_item_id = ?1
             ORDER BY sort_order_snapshot ASC, id ASC",
        )?;

        let mut blocks = Vec::with_capacity(detail.items.len());
        for item in detail.items {
            let materials = mat_stmt
                .query_map([item.id], |row| {
                    Ok(CostDetailMaterialLine {
                        material_name: row.get(0)?,
                        color: row.get(1)?,
                        unit: row.get(2)?,
                        price_per_meter: row.get(3)?,
                        consumption_per_pcs: row.get(4)?,
                        cost_per_pcs: row.get(5)?,
                        total_meters: row.get(6)?,
                        total_material_cost: row.get(7)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let costs = cost_stmt
                .query_map([item.id], |row| {
                    let type_str: String = row.get(1)?;
                    let show_int: i64 = row.get(6)?;
                    Ok(CostDetailCostLine {
                        component_name: row.get(0)?,
                        calculation_type: CostCalculationType::from_db(&type_str)
                            .unwrap_or(CostCalculationType::PerPcs),
                        value: row.get(2)?,
                        quantity: row.get(3)?,
                        cost_per_pcs: row.get(4)?,
                        total_component_cost: row.get(5)?,
                        show_in_customer_detail: show_int != 0,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            blocks.push(CostDetailItemBlock {
                item,
                materials,
                costs,
            });
        }

        Ok(OrderCostDetailReport {
            order: detail.order,
            items: blocks,
        })
    }

    fn aggregate_fabric_snapshots(
        conn: &Connection,
        order_ids: &[i64],
    ) -> AppResult<(Vec<FabricRecapLine>, i32, String, String)> {
        if order_ids.is_empty() {
            return Ok((Vec::new(), 0, "0.0000".to_string(), "0.00".to_string()));
        }

        type GroupKey = (String, String, String, String);
        let mut grouped: BTreeMap<GroupKey, (i32, Decimal, Decimal)> = BTreeMap::new();

        let mut stmt = conn.prepare(
            "SELECT material_name_snapshot, color_snapshot, unit_snapshot,
                    price_per_meter_snapshot, total_pcs_snapshot, total_meters, total_material_cost
             FROM order_material_snapshots
             WHERE order_id = ?1",
        )?;

        for &order_id in order_ids {
            let rows = stmt.query_map([order_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i32>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })?;

            for row in rows {
                let (mat_name, color, unit, price, pcs, meters_str, cost_str) = row?;
                let meters = Decimal::from_str(&meters_str).unwrap_or(Decimal::ZERO);
                let cost = Decimal::from_str(&cost_str).unwrap_or(Decimal::ZERO);
                let entry = grouped.entry((mat_name, color, unit, price)).or_insert((
                    0,
                    Decimal::ZERO,
                    Decimal::ZERO,
                ));
                entry.0 += pcs;
                entry.1 = round_quantity(entry.1 + meters);
                entry.2 = round_currency(entry.2 + cost);
            }
        }

        let mut lines = Vec::with_capacity(grouped.len());
        let mut grand_pcs = 0;
        let mut grand_meters = Decimal::ZERO;
        let mut grand_cost = Decimal::ZERO;

        for ((material_name, color, unit, price_per_meter), (pcs, meters, cost)) in grouped {
            grand_pcs += pcs;
            grand_meters = round_quantity(grand_meters + meters);
            grand_cost = round_currency(grand_cost + cost);

            lines.push(FabricRecapLine {
                material_name,
                color,
                unit,
                price_per_meter,
                total_pcs: pcs,
                total_meters: format_quantity_db(meters),
                total_material_cost: format_currency_db(cost),
            });
        }

        Ok((
            lines,
            grand_pcs,
            format_quantity_db(grand_meters),
            format_currency_db(grand_cost),
        ))
    }
}
