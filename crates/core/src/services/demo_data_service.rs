use crate::domain::{CostCalculationType, SizeQuantities};
use crate::error::{AppError, AppResult};
use crate::services::{
    CostComponentService, CreateOrderInput, GarmentModelService, MaterialService, ModelCostInput,
    ModelMaterialInput, OrderItemInput, OrderService, UpsertCostComponentInput,
    UpsertGarmentModelInput, UpsertMaterialInput,
};
use chrono::{Duration, Local};
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DemoSeedResult {
    pub materials_count: usize,
    pub cost_components_count: usize,
    pub models_count: usize,
    pub active_orders_count: usize,
    pub completed_orders_count: usize,
}

pub struct DemoDataService;

impl DemoDataService {
    pub fn seed(conn: &mut Connection) -> AppResult<DemoSeedResult> {
        let has_demo: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM materials WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM cost_components WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM garment_models WHERE is_demo = 1)
                 OR EXISTS(SELECT 1 FROM orders WHERE is_demo = 1)",
            [],
            |row| row.get(0),
        )?;
        if has_demo {
            return Err(AppError::Business(
                "Data contoh sudah ada, gunakan Atur Ulang Data Contoh jika ingin mengembalikan ke awal"
                    .to_string(),
            ));
        }

        // 1. Bahan Kain (6 bahan realistis konveksi)
        let materials_data = [
            ("Cotton Cross Fire", "62000", "m"),
            ("Rayon Twill", "45000", "m"),
            ("Linen Rami", "68000", "m"),
            ("Katun Toyobo", "52000", "m"),
            ("Crinkle Airflow", "38000", "m"),
            ("Furing Hero", "22000", "m"),
        ];
        let mut mat_ids = Vec::with_capacity(materials_data.len());
        for (name, price, unit) in materials_data {
            let m = MaterialService::create(
                conn,
                &UpsertMaterialInput {
                    name: name.to_string(),
                    price_per_meter: price.to_string(),
                    unit: Some(unit.to_string()),
                },
                true,
            )?;
            mat_ids.push(m.id);
        }

        // 2. Komponen Biaya (7 komponen: per_pcs, per_unit, percentage)
        let costs_data = [
            (
                "Ongkos Jahit",
                CostCalculationType::PerPcs,
                "35000",
                "1",
                true,
                1,
            ),
            (
                "Ongkos Potong",
                CostCalculationType::PerPcs,
                "5000",
                "1",
                true,
                2,
            ),
            ("Kancing", CostCalculationType::PerUnit, "600", "6", true, 3),
            (
                "Label dan Hangtag",
                CostCalculationType::PerPcs,
                "2500",
                "1",
                true,
                4,
            ),
            ("Packing", CostCalculationType::PerPcs, "2500", "1", true, 5),
            ("Obras", CostCalculationType::PerPcs, "3000", "1", true, 6),
            (
                "Keuntungan",
                CostCalculationType::Percentage,
                "10",
                "1",
                false,
                7,
            ),
        ];
        let mut cost_ids = Vec::with_capacity(costs_data.len());
        for (name, calc_type, val, qty, show, order) in costs_data {
            let c = CostComponentService::create(
                conn,
                &UpsertCostComponentInput {
                    name: name.to_string(),
                    calculation_type: calc_type,
                    default_value: val.to_string(),
                    default_quantity: Some(qty.to_string()),
                    show_in_customer_detail: show,
                    sort_order: Some(order),
                },
                true,
            )?;
            cost_ids.push(c.id);
        }

        // 3. Model Baju (6 model: ada yang 1 bahan dan ada yang 2 bahan)
        let models_spec = [
            (
                "27123-GD",
                "Mini Rufle Dress",
                "Dress",
                vec![(mat_ids[0], "2.5")],
                vec![
                    (cost_ids[0], "40000", "1"),
                    (cost_ids[1], "5000", "1"),
                    (cost_ids[3], "2500", "1"),
                    (cost_ids[4], "2500", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
            (
                "27124-GD",
                "Maxi Rufle Dress",
                "Dress",
                vec![(mat_ids[0], "3.4"), (mat_ids[5], "1.5")],
                vec![
                    (cost_ids[0], "45000", "1"),
                    (cost_ids[1], "5000", "1"),
                    (cost_ids[3], "2500", "1"),
                    (cost_ids[4], "2500", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
            (
                "KMJ-001",
                "Kemeja Basic",
                "Atasan",
                vec![(mat_ids[3], "1.8")],
                vec![
                    (cost_ids[0], "32000", "1"),
                    (cost_ids[2], "600", "7"),
                    (cost_ids[5], "3000", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
            (
                "BLS-002",
                "Blouse Puff",
                "Atasan",
                vec![(mat_ids[4], "1.6")],
                vec![
                    (cost_ids[0], "28000", "1"),
                    (cost_ids[2], "600", "4"),
                    (cost_ids[4], "2500", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
            (
                "KLT-003",
                "Celana Kulot",
                "Bawahan",
                vec![(mat_ids[1], "1.7")],
                vec![
                    (cost_ids[0], "25000", "1"),
                    (cost_ids[1], "4000", "1"),
                    (cost_ids[5], "3000", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
            (
                "TNK-004",
                "Tunik Linen",
                "Atasan",
                vec![(mat_ids[2], "2.2"), (mat_ids[5], "1.0")],
                vec![
                    (cost_ids[0], "35000", "1"),
                    (cost_ids[2], "600", "6"),
                    (cost_ids[3], "2500", "1"),
                    (cost_ids[6], "10", "1"),
                ],
            ),
        ];

        let mut model_ids = Vec::with_capacity(models_spec.len());
        for (code, name, cat, mats, costs) in models_spec {
            let model = GarmentModelService::create(
                conn,
                &UpsertGarmentModelInput {
                    code: code.to_string(),
                    name: name.to_string(),
                    category: Some(cat.to_string()),
                    selling_price: None,
                    materials: mats
                        .into_iter()
                        .enumerate()
                        .map(|(idx, (material_id, cons))| ModelMaterialInput {
                            material_id,
                            consumption_per_pcs: cons.to_string(),
                            sort_order: Some((idx + 1) as i32),
                        })
                        .collect(),
                    costs: costs
                        .into_iter()
                        .enumerate()
                        .map(|(idx, (cost_component_id, val, qty))| ModelCostInput {
                            cost_component_id,
                            value: val.to_string(),
                            quantity: Some(qty.to_string()),
                            show_in_customer_detail: None,
                            sort_order: Some((idx + 1) as i32),
                        })
                        .collect(),
                },
                true,
            )?;
            model_ids.push(model.id);
        }

        // 4. PO Berjalan (2 PO)
        let today = Local::now().date_naive();
        let d_today = today.format("%Y-%m-%d").to_string();
        let d_delivery = (today + Duration::days(14)).format("%Y-%m-%d").to_string();

        let po_berjalan_1 = OrderService::create_order(
            conn,
            &CreateOrderInput {
                po_number: Some("PO-DEMO-AKTIF-01".to_string()),
                customer_name: "Butik Anggrek".to_string(),
                order_date: Some(d_today.clone()),
                delivery_date: Some(d_delivery.clone()),
                notes: Some("Contoh PO yang masih berjalan".to_string()),
            },
            true,
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_1.order.id,
            &demo_item(model_ids[0], "Hitam", 0, 10, 15, 10, 5, 0, 0),
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_1.order.id,
            &demo_item(model_ids[2], "Putih", 0, 8, 12, 10, 0, 0, 0),
        )?;

        let po_berjalan_2 = OrderService::create_order(
            conn,
            &CreateOrderInput {
                po_number: Some("PO-DEMO-AKTIF-02".to_string()),
                customer_name: "Toko Seruni".to_string(),
                order_date: Some((today - Duration::days(2)).format("%Y-%m-%d").to_string()),
                delivery_date: Some((today + Duration::days(10)).format("%Y-%m-%d").to_string()),
                notes: None,
            },
            true,
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_2.order.id,
            &demo_item(model_ids[1], "Sage", 2, 8, 10, 8, 4, 0, 0),
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_2.order.id,
            &demo_item(model_ids[3], "Dusty Pink", 0, 10, 15, 10, 5, 0, 0),
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_2.order.id,
            &demo_item(model_ids[4], "Cream", 0, 12, 18, 12, 6, 0, 0),
        )?;
        OrderService::add_item(
            conn,
            po_berjalan_2.order.id,
            &demo_item(model_ids[5], "Milo", 0, 6, 10, 8, 4, 0, 0),
        )?;

        // 5. Riwayat PO Selesai (4 PO tersebar di 3 bulan terakhir)
        let history_specs = [
            (
                "PO-DEMO-SLS-01",
                "Galeri Kirana",
                5,
                model_ids[0],
                "Navy",
                20,
            ),
            (
                "PO-DEMO-SLS-02",
                "Busana Nusantara",
                22,
                model_ids[1],
                "Maroon",
                15,
            ),
            (
                "PO-DEMO-SLS-03",
                "Butik Anggrek",
                45,
                model_ids[2],
                "Biru Muda",
                30,
            ),
            (
                "PO-DEMO-SLS-04",
                "Rumah Mode Lestari",
                70,
                model_ids[5],
                "Olive",
                25,
            ),
        ];

        for (po_num, cust, days_ago, m_id, color, qty_m) in history_specs {
            let date_str = (today - Duration::days(days_ago))
                .format("%Y-%m-%d")
                .to_string();
            let po = OrderService::create_order(
                conn,
                &CreateOrderInput {
                    po_number: Some(po_num.to_string()),
                    customer_name: cust.to_string(),
                    order_date: Some(date_str),
                    delivery_date: None,
                    notes: None,
                },
                true,
            )?;
            OrderService::add_item(
                conn,
                po.order.id,
                &demo_item(m_id, color, 0, 10, qty_m, 10, 5, 0, 0),
            )?;
            OrderService::mark_completed(conn, po.order.id)?;
        }

        Ok(DemoSeedResult {
            materials_count: mat_ids.len(),
            cost_components_count: cost_ids.len(),
            models_count: model_ids.len(),
            active_orders_count: 2,
            completed_orders_count: 4,
        })
    }

    pub fn clear(conn: &mut Connection) -> AppResult<()> {
        let tx = conn.transaction()?;

        // Cek apakah ada model contoh yang dipakai di PO asli (is_demo = 0)
        let mut model_check = tx.prepare(
            "SELECT DISTINCT gm.name
             FROM garment_models gm
             JOIN order_items oi ON oi.garment_model_id = gm.id
             JOIN orders o ON o.id = oi.order_id
             WHERE gm.is_demo = 1 AND o.is_demo = 0
             LIMIT 1",
        )?;
        if let Some(model_name) = model_check
            .query_map([], |row| row.get::<_, String>(0))?
            .next()
            .transpose()?
        {
            return Err(AppError::Business(format!(
                "Model {model_name} dipakai di PO asli, tidak dihapus"
            )));
        }
        drop(model_check);

        // Cek apakah ada bahan contoh yang dipakai di model asli (is_demo = 0)
        let mut mat_check = tx.prepare(
            "SELECT DISTINCT m.name
             FROM materials m
             JOIN garment_model_materials gmm ON gmm.material_id = m.id
             JOIN garment_models gm ON gm.id = gmm.garment_model_id
             WHERE m.is_demo = 1 AND gm.is_demo = 0
             LIMIT 1",
        )?;
        if let Some(mat_name) = mat_check
            .query_map([], |row| row.get::<_, String>(0))?
            .next()
            .transpose()?
        {
            return Err(AppError::Business(format!(
                "Bahan {mat_name} dipakai di model asli, tidak dihapus"
            )));
        }
        drop(mat_check);

        // Hapus PO contoh beserta turunannya
        tx.execute(
            "DELETE FROM order_material_snapshots WHERE order_id IN (SELECT id FROM orders WHERE is_demo = 1)",
            [],
        )?;
        tx.execute(
            "DELETE FROM order_cost_snapshots WHERE order_id IN (SELECT id FROM orders WHERE is_demo = 1)",
            [],
        )?;
        tx.execute(
            "DELETE FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE is_demo = 1)",
            [],
        )?;
        tx.execute("DELETE FROM orders WHERE is_demo = 1", [])?;

        // Hapus model, komponen biaya, dan bahan contoh yang tidak dipakai data asli
        tx.execute(
            "DELETE FROM garment_models
             WHERE is_demo = 1
               AND id NOT IN (SELECT DISTINCT garment_model_id FROM order_items)",
            [],
        )?;
        tx.execute(
            "DELETE FROM cost_components
             WHERE is_demo = 1
               AND id NOT IN (SELECT DISTINCT cost_component_id FROM garment_model_costs)
               AND id NOT IN (SELECT DISTINCT cost_component_id FROM order_cost_snapshots WHERE cost_component_id IS NOT NULL)",
            [],
        )?;
        tx.execute(
            "DELETE FROM materials
             WHERE is_demo = 1
               AND id NOT IN (SELECT DISTINCT material_id FROM garment_model_materials)
               AND id NOT IN (SELECT DISTINCT material_id FROM order_material_snapshots WHERE material_id IS NOT NULL)",
            [],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn reset(conn: &mut Connection) -> AppResult<DemoSeedResult> {
        Self::clear(conn)?;
        Self::seed(conn)
    }
}

#[allow(clippy::too_many_arguments)]
fn demo_item(
    garment_model_id: i64,
    color: &str,
    xs: i32,
    s: i32,
    m: i32,
    l: i32,
    xl: i32,
    xxl: i32,
    os: i32,
) -> OrderItemInput {
    OrderItemInput {
        garment_model_id,
        color: color.to_string(),
        sizes: SizeQuantities {
            xs,
            s,
            m,
            l,
            xl,
            xxl,
            os,
        },
        selling_price_override: None,
        konsum_override: None,
        po_group: None,
        customer_po_reference: None,
        ship_date: None,
        cancel_date: None,
    }
}
