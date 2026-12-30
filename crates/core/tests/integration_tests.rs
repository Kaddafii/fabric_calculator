use denbagus_core::db::open_in_memory;
use denbagus_core::domain::{CostCalculationType, OrderStatus, SizeQuantities};
use denbagus_core::error::AppError;
use denbagus_core::exports::{ExcelExport, PdfExport};
use denbagus_core::queries::{HistoryFilter, OrderQuery, ReportQuery};
use denbagus_core::services::{
    BackupService, CostComponentService, CreateOrderInput, DemoDataService, GarmentModelService,
    MaterialService, ModelCostInput, ModelMaterialInput, OrderItemInput, OrderService,
    UpsertCostComponentInput, UpsertGarmentModelInput, UpsertMaterialInput,
};

fn setup_master(conn: &mut rusqlite::Connection) -> (i64, i64, i64) {
    let mat = MaterialService::create(
        conn,
        &UpsertMaterialInput {
            name: "Cotton Cross Fire".to_string(),
            price_per_meter: "62000".to_string(),
            unit: Some("m".to_string()),
        },
        false,
    )
    .unwrap();

    let cost1 = CostComponentService::create(
        conn,
        &UpsertCostComponentInput {
            name: "Ongkos Jahit".to_string(),
            calculation_type: CostCalculationType::PerPcs,
            default_value: "62000".to_string(),
            default_quantity: Some("1".to_string()),
            show_in_customer_detail: true,
            sort_order: Some(1),
        },
        false,
    )
    .unwrap();

    let cost2 = CostComponentService::create(
        conn,
        &UpsertCostComponentInput {
            name: "Ristan".to_string(),
            calculation_type: CostCalculationType::Percentage,
            default_value: "10".to_string(),
            default_quantity: Some("1".to_string()),
            show_in_customer_detail: true,
            sort_order: Some(2),
        },
        false,
    )
    .unwrap();

    let model = GarmentModelService::create(
        conn,
        &UpsertGarmentModelInput {
            code: "27123-GD".to_string(),
            name: "Mini Rufle Dress".to_string(),
            category: Some("Dress".to_string()),
            selling_price: None,
            materials: vec![ModelMaterialInput {
                material_id: mat.id,
                consumption_per_pcs: "2.5".to_string(),
                sort_order: Some(1),
            }],
            costs: vec![
                ModelCostInput {
                    cost_component_id: cost1.id,
                    value: "62000".to_string(),
                    quantity: Some("1".to_string()),
                    show_in_customer_detail: Some(true),
                    sort_order: Some(1),
                },
                ModelCostInput {
                    cost_component_id: cost2.id,
                    value: "10".to_string(),
                    quantity: Some("1".to_string()),
                    show_in_customer_detail: Some(true),
                    sort_order: Some(2),
                },
            ],
        },
        false,
    )
    .unwrap();

    (mat.id, cost1.id, model.id)
}

#[test]
fn test_order_lifecycle_complete_reopen_and_lock() {
    let mut conn = open_in_memory().unwrap();
    let (_mat_id, _cost_id, model_id) = setup_master(&mut conn);

    let order = OrderService::create_order(
        &conn,
        &CreateOrderInput {
            po_number: Some("PO-TEST-001".to_string()),
            customer_name: "Toko Mawar".to_string(),
            order_date: Some("2026-12-20".to_string()),
            delivery_date: None,
            notes: None,
        },
        false,
    )
    .unwrap();

    // Tidak bisa selesai jika belum ada item
    let err = OrderService::mark_completed(&conn, order.order.id).unwrap_err();
    assert!(matches!(err, AppError::Business(_)));

    let updated = OrderService::add_item(
        &mut conn,
        order.order.id,
        &OrderItemInput {
            garment_model_id: model_id,
            color: "Hitam".to_string(),
            sizes: SizeQuantities {
                s: 10,
                m: 10,
                ..Default::default()
            },
            selling_price_override: None,
            konsum_override: None,
            po_group: None,
            customer_po_reference: None,
            ship_date: None,
            cancel_date: None,
        },
    )
    .unwrap();

    assert_eq!(updated.order.total_pcs, 20);
    assert_eq!(updated.order.total_amount, "4774000.00");
    assert_eq!(OrderQuery::list_active(&conn, None).unwrap().len(), 1);
    assert_eq!(
        OrderQuery::list_history(&conn, &HistoryFilter::default())
            .unwrap()
            .len(),
        0
    );

    // Tandai Selesai -> pindah ke Riwayat dan terkunci
    let completed = OrderService::mark_completed(&conn, order.order.id).unwrap();
    assert_eq!(completed.order.status, OrderStatus::Completed);
    assert!(completed.order.completed_at.is_some());
    assert_eq!(OrderQuery::list_active(&conn, None).unwrap().len(), 0);
    assert_eq!(
        OrderQuery::list_history(&conn, &HistoryFilter::default())
            .unwrap()
            .len(),
        1
    );

    let add_when_completed = OrderService::add_item(
        &mut conn,
        order.order.id,
        &OrderItemInput {
            garment_model_id: model_id,
            color: "Putih".to_string(),
            sizes: SizeQuantities {
                m: 5,
                ..Default::default()
            },
            selling_price_override: None,
            konsum_override: None,
            po_group: None,
            customer_po_reference: None,
            ship_date: None,
            cancel_date: None,
        },
    );
    assert!(matches!(add_when_completed, Err(AppError::Business(_))));

    // Buka Kembali -> kembali ke PO Berjalan
    let reopened = OrderService::reopen_order(&conn, order.order.id).unwrap();
    assert_eq!(reopened.order.status, OrderStatus::Draft);
    assert!(reopened.order.completed_at.is_none());
    assert_eq!(OrderQuery::list_active(&conn, None).unwrap().len(), 1);
}

#[test]
fn test_order_snapshot_unchanged_after_material_price_update() {
    let mut conn = open_in_memory().unwrap();
    let (mat_id, _cost_id, model_id) = setup_master(&mut conn);

    let order = OrderService::create_order(
        &conn,
        &CreateOrderInput {
            po_number: Some("PO-SNAP-001".to_string()),
            customer_name: "Butik Melati".to_string(),
            order_date: Some("2026-12-20".to_string()),
            delivery_date: None,
            notes: None,
        },
        false,
    )
    .unwrap();

    OrderService::add_item(
        &mut conn,
        order.order.id,
        &OrderItemInput {
            garment_model_id: model_id,
            color: "Maroon".to_string(),
            sizes: SizeQuantities {
                m: 10,
                ..Default::default()
            },
            selling_price_override: None,
            konsum_override: None,
            po_group: None,
            customer_po_reference: None,
            ship_date: None,
            cancel_date: None,
        },
    )
    .unwrap();

    // Naikkan harga bahan dari 62000 menjadi 100000
    MaterialService::update(
        &conn,
        mat_id,
        &UpsertMaterialInput {
            name: "Cotton Cross Fire".to_string(),
            price_per_meter: "100000".to_string(),
            unit: Some("m".to_string()),
        },
    )
    .unwrap();

    // Snapshot PO lama harus tetap memakai harga 62000 dan total 2387000.00
    let saved = OrderService::get_order(&conn, order.order.id).unwrap();
    assert_eq!(saved.order.total_amount, "2387000.00");
    let recap = ReportQuery::fabric_recap(&conn, order.order.id).unwrap();
    assert_eq!(recap.lines[0].price_per_meter, "62000.00");
    assert_eq!(recap.grand_total_meters, "25.0000");

    let cost_detail = ReportQuery::cost_detail(&conn, order.order.id).unwrap();
    assert_eq!(cost_detail.items.len(), 1);
    assert_eq!(
        cost_detail.items[0].materials[0].price_per_meter,
        "62000.00"
    );
}

#[test]
fn test_delete_material_blocked_when_used_in_model() {
    let mut conn = open_in_memory().unwrap();
    let (mat_id, _cost_id, _model_id) = setup_master(&mut conn);

    let err = MaterialService::delete(&conn, mat_id).unwrap_err();
    assert!(matches!(err, AppError::Business(_)));
}

#[test]
fn test_demo_seed_clear_reset_and_protect_real_po() {
    let mut conn = open_in_memory().unwrap();
    let seeded = DemoDataService::seed(&mut conn).unwrap();
    assert_eq!(seeded.materials_count, 6);
    assert_eq!(seeded.models_count, 6);
    assert_eq!(seeded.active_orders_count, 2);
    assert_eq!(seeded.completed_orders_count, 4);

    // Seed kedua kali ditolak
    assert!(matches!(
        DemoDataService::seed(&mut conn),
        Err(AppError::Business(_))
    ));

    // Buat PO asli yang memakai salah satu model contoh
    let models = GarmentModelService::list(&conn, None).unwrap();
    let real_po = OrderService::create_order(
        &conn,
        &CreateOrderInput {
            po_number: Some("PO-ASLI-001".to_string()),
            customer_name: "Pelanggan Asli".to_string(),
            order_date: Some("2026-12-24".to_string()),
            delivery_date: None,
            notes: None,
        },
        false,
    )
    .unwrap();
    OrderService::add_item(
        &mut conn,
        real_po.order.id,
        &OrderItemInput {
            garment_model_id: models[0].id,
            color: "Putih".to_string(),
            sizes: SizeQuantities {
                m: 5,
                ..Default::default()
            },
            selling_price_override: None,
            konsum_override: None,
            po_group: None,
            customer_po_reference: None,
            ship_date: None,
            cancel_date: None,
        },
    )
    .unwrap();

    // Hapus data contoh harus menolak karena model contoh dipakai di PO asli
    let clear_err = DemoDataService::clear(&mut conn).unwrap_err();
    assert!(matches!(clear_err, AppError::Business(_)));

    // Hapus PO asli, lalu reset data contoh harus berhasil tanpa duplikat
    OrderService::delete_order(&mut conn, real_po.order.id).unwrap();
    let reset_res = DemoDataService::reset(&mut conn).unwrap();
    assert_eq!(reset_res.models_count, 6);
}

#[test]
fn test_backup_export_import_and_excel_pdf_exports() {
    let mut conn = open_in_memory().unwrap();
    DemoDataService::seed(&mut conn).unwrap();

    let json = BackupService::export_json(&conn).unwrap();
    let mut conn2 = open_in_memory().unwrap();
    BackupService::import_json(&mut conn2, &json).unwrap();
    assert_eq!(OrderQuery::list_active(&conn2, None).unwrap().len(), 2);
    assert_eq!(
        OrderQuery::list_history(&conn2, &HistoryFilter::default())
            .unwrap()
            .len(),
        4
    );

    let active = OrderQuery::list_active(&conn2, None).unwrap();
    let order_id = active[0].id;
    let tmp_dir = std::env::temp_dir().join("denbagus_test_exports");
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let po_xlsx = tmp_dir.join("po.xlsx");
    let recap_xlsx = tmp_dir.join("rekap.xlsx");
    let cost_xlsx = tmp_dir.join("biaya.xlsx");
    let cost_pdf = tmp_dir.join("biaya.pdf");

    ExcelExport::export_po(&conn2, order_id, &po_xlsx).unwrap();
    ExcelExport::export_fabric_recap(&conn2, order_id, &recap_xlsx).unwrap();
    ExcelExport::export_cost_detail(&conn2, order_id, &cost_xlsx).unwrap();
    PdfExport::export_cost_detail(&conn2, order_id, &cost_pdf, "Denbagus Collection").unwrap();

    assert!(po_xlsx.exists() && std::fs::metadata(&po_xlsx).unwrap().len() > 0);
    assert!(recap_xlsx.exists() && std::fs::metadata(&recap_xlsx).unwrap().len() > 0);
    assert!(cost_xlsx.exists() && std::fs::metadata(&cost_xlsx).unwrap().len() > 0);
    assert!(cost_pdf.exists() && std::fs::metadata(&cost_pdf).unwrap().len() > 0);
}
