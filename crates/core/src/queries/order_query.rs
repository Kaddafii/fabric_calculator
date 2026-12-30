use crate::calculation::decimal::format_quantity_db;
use crate::domain::OrderStatus;
use crate::error::AppResult;
use chrono::Local;
use rusqlite::{params, Connection};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderListItem {
    pub id: i64,
    pub po_number: String,
    pub customer_name: String,
    pub order_date: String,
    pub delivery_date: Option<String>,
    pub status: OrderStatus,
    pub completed_at: Option<String>,
    pub total_pcs: i32,
    pub item_count: i64,
    pub total_meters: String,
    pub total_material_cost: String,
    pub total_amount: String,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HistoryFilter {
    pub search: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardSummary {
    pub active_po_count: i64,
    pub completed_this_month_count: i64,
    pub has_any_data: bool,
    pub has_demo_data: bool,
    pub recent_active_orders: Vec<OrderListItem>,
}

pub struct OrderQuery;

impl OrderQuery {
    pub fn list_active(conn: &Connection, search: Option<&str>) -> AppResult<Vec<OrderListItem>> {
        let term = search
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let mut stmt = conn.prepare(
            "SELECT o.id, o.po_number, o.customer_name, o.order_date, o.delivery_date,
                    o.status, o.completed_at, o.total_pcs,
                    (SELECT COUNT(*) FROM order_items oi WHERE oi.order_id = o.id) AS item_count,
                    o.total_material_cost, o.total_amount, o.is_demo
             FROM orders o
             WHERE o.status = 'draft'
               AND (?1 IS NULL OR o.po_number LIKE ?1 OR o.customer_name LIKE ?1)
             ORDER BY o.updated_at DESC, o.id DESC",
        )?;

        let mut items = stmt
            .query_map(params![term], Self::map_order_row)?
            .collect::<Result<Vec<_>, _>>()?;

        Self::populate_total_meters(conn, &mut items)?;
        Ok(items)
    }

    pub fn list_history(
        conn: &Connection,
        filter: &HistoryFilter,
    ) -> AppResult<Vec<OrderListItem>> {
        let term = filter
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));
        let start_date = filter
            .start_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let end_date = filter
            .end_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let mut stmt = conn.prepare(
            "SELECT o.id, o.po_number, o.customer_name, o.order_date, o.delivery_date,
                    o.status, o.completed_at, o.total_pcs,
                    (SELECT COUNT(*) FROM order_items oi WHERE oi.order_id = o.id) AS item_count,
                    o.total_material_cost, o.total_amount, o.is_demo
             FROM orders o
             WHERE o.status = 'completed'
               AND (?1 IS NULL OR o.po_number LIKE ?1 OR o.customer_name LIKE ?1)
               AND (?2 IS NULL OR o.order_date >= ?2)
               AND (?3 IS NULL OR o.order_date <= ?3)
             ORDER BY o.completed_at DESC, o.id DESC",
        )?;

        let mut items = stmt
            .query_map(params![term, start_date, end_date], Self::map_order_row)?
            .collect::<Result<Vec<_>, _>>()?;

        Self::populate_total_meters(conn, &mut items)?;
        Ok(items)
    }

    pub fn dashboard_summary(conn: &Connection) -> AppResult<DashboardSummary> {
        let active_po_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM orders WHERE status = 'draft'",
            [],
            |row| row.get(0),
        )?;

        let month_prefix = format!("{}%", Local::now().format("%Y-%m"));
        let completed_this_month_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM orders WHERE status = 'completed' AND completed_at LIKE ?1",
            [month_prefix],
            |row| row.get(0),
        )?;

        let has_any_data: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM materials)
                 OR EXISTS(SELECT 1 FROM cost_components)
                 OR EXISTS(SELECT 1 FROM garment_models)
                 OR EXISTS(SELECT 1 FROM orders)",
            [],
            |row| row.get(0),
        )?;

        let has_demo_data: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM materials WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM cost_components WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM garment_models WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM orders WHERE is_demo = 1)",
            [],
            |row| row.get(0),
        )?;

        let mut recent_active_orders = Self::list_active(conn, None)?;
        recent_active_orders.truncate(5);

        Ok(DashboardSummary {
            active_po_count,
            completed_this_month_count,
            has_any_data,
            has_demo_data,
            recent_active_orders,
        })
    }

    fn populate_total_meters(conn: &Connection, items: &mut [OrderListItem]) -> AppResult<()> {
        let mut stmt =
            conn.prepare("SELECT total_meters FROM order_material_snapshots WHERE order_id = ?1")?;

        for item in items {
            let mut sum = Decimal::ZERO;
            let rows = stmt.query_map([item.id], |row| row.get::<_, String>(0))?;
            for row in rows {
                sum += Decimal::from_str(&row?).unwrap_or(Decimal::ZERO);
            }
            item.total_meters = format_quantity_db(sum);
        }

        Ok(())
    }

    fn map_order_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OrderListItem> {
        let status_str: String = row.get(5)?;
        let is_demo_int: i64 = row.get(11)?;
        Ok(OrderListItem {
            id: row.get(0)?,
            po_number: row.get(1)?,
            customer_name: row.get(2)?,
            order_date: row.get(3)?,
            delivery_date: row.get(4)?,
            status: OrderStatus::from_db(&status_str).unwrap_or(OrderStatus::Draft),
            completed_at: row.get(6)?,
            total_pcs: row.get(7)?,
            item_count: row.get(8)?,
            total_meters: "0.0000".to_string(),
            total_material_cost: row.get(9)?,
            total_amount: row.get(10)?,
            is_demo: is_demo_int != 0,
        })
    }
}
