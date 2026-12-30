use crate::error::{AppError, AppResult};
use crate::queries::ReportQuery;
use crate::services::OrderService;
use rusqlite::Connection;
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};
use std::path::Path;
use std::str::FromStr;

pub struct ExcelExport;

impl ExcelExport {
    pub fn export_po(conn: &Connection, order_id: i64, output_path: &Path) -> AppResult<()> {
        let detail = OrderService::get_order(conn, order_id)?;
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.set_name("Lembar PO").map_err(xlsx_err)?;

        let title_fmt = Format::new().set_bold().set_font_size(13);
        let header_fmt = header_format();
        let cell_fmt = cell_format();
        let num_fmt = number_format();
        let money_fmt = currency_format();

        sheet
            .write_string_with_format(
                0,
                0,
                sanitize_cell(&format!("Lembar PO {}", detail.order.po_number)),
                &title_fmt,
            )
            .map_err(xlsx_err)?;
        sheet
            .write_string(
                1,
                0,
                sanitize_cell(&format!("Pelanggan: {}", detail.order.customer_name)),
            )
            .map_err(xlsx_err)?;
        sheet
            .write_string(
                2,
                0,
                sanitize_cell(&format!("Tanggal: {}", detail.order.order_date)),
            )
            .map_err(xlsx_err)?;

        let has_extra = detail.items.iter().any(|it| {
            it.po_group.is_some()
                || it.customer_po_reference.is_some()
                || it.ship_date.is_some()
                || it.cancel_date.is_some()
        });

        let mut headers: Vec<&str> = vec![
            "No",
            "Grup PO",
            "Code",
            "Style",
            "Material",
            "Color",
            "XS",
            "S",
            "M",
            "L",
            "XL",
            "XXL",
            "OS",
            "Qty",
            "Pemakaian/Pcs (m)",
            "Kebutuhan Kain (m)",
            "Price",
            "Amount",
        ];
        if has_extra {
            headers.extend(["PO Number & Customer", "Ship Date", "Cancel Date"]);
        }
        for (col, h) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(4, col as u16, *h, &header_fmt)
                .map_err(xlsx_err)?;
        }

        let meter_fmt = Format::new()
            .set_border(FormatBorder::Thin)
            .set_num_format("#,##0.0000");
        let mut total_meters_sum = 0.0_f64;

        let mut snap_stmt = conn.prepare(
            "SELECT consumption_per_pcs_snapshot, total_meters
             FROM order_material_snapshots
             WHERE order_item_id = ?1
             ORDER BY id ASC LIMIT 1",
        )?;

        for (idx, item) in detail.items.iter().enumerate() {
            let row = (5 + idx) as u32;
            let (cons_str, meters_str) = snap_stmt
                .query_row([item.id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .unwrap_or_else(|_| {
                    (
                        item.konsum_override.clone().unwrap_or_default(),
                        "0.0000".to_string(),
                    )
                });
            let meters_val = parse_f64(&meters_str);
            total_meters_sum += meters_val;

            sheet
                .write_number_with_format(row, 0, (idx + 1) as f64, &num_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(
                    row,
                    1,
                    sanitize_cell(item.po_group.as_deref().unwrap_or(&detail.order.po_number)),
                    &cell_fmt,
                )
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(
                    row,
                    2,
                    sanitize_cell(&item.model_code_snapshot),
                    &cell_fmt,
                )
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(
                    row,
                    3,
                    sanitize_cell(&item.model_name_snapshot),
                    &cell_fmt,
                )
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(
                    row,
                    4,
                    sanitize_cell(item.primary_material_name.as_deref().unwrap_or("")),
                    &cell_fmt,
                )
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(row, 5, sanitize_cell(&item.color), &cell_fmt)
                .map_err(xlsx_err)?;
            let qtys = [
                item.sizes.xs,
                item.sizes.s,
                item.sizes.m,
                item.sizes.l,
                item.sizes.xl,
                item.sizes.xxl,
                item.sizes.os,
                item.total_pcs,
            ];
            for (q_idx, q) in qtys.iter().enumerate() {
                sheet
                    .write_number_with_format(row, (6 + q_idx) as u16, *q as f64, &num_fmt)
                    .map_err(xlsx_err)?;
            }
            sheet
                .write_number_with_format(row, 14, parse_f64(&cons_str), &meter_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_number_with_format(row, 15, meters_val, &meter_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_number_with_format(row, 16, parse_f64(&item.unit_price), &money_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_number_with_format(row, 17, parse_f64(&item.line_total), &money_fmt)
                .map_err(xlsx_err)?;

            if has_extra {
                sheet
                    .write_string_with_format(
                        row,
                        18,
                        sanitize_cell(item.customer_po_reference.as_deref().unwrap_or("")),
                        &cell_fmt,
                    )
                    .map_err(xlsx_err)?;
                sheet
                    .write_string_with_format(
                        row,
                        19,
                        sanitize_cell(item.ship_date.as_deref().unwrap_or("")),
                        &cell_fmt,
                    )
                    .map_err(xlsx_err)?;
                sheet
                    .write_string_with_format(
                        row,
                        20,
                        sanitize_cell(item.cancel_date.as_deref().unwrap_or("")),
                        &cell_fmt,
                    )
                    .map_err(xlsx_err)?;
            }
        }

        let total_row = (5 + detail.items.len()) as u32;
        sheet
            .write_string_with_format(total_row, 12, "Total", &header_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(total_row, 13, detail.order.total_pcs as f64, &header_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(total_row, 15, total_meters_sum, &meter_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(
                total_row,
                17,
                parse_f64(&detail.order.total_amount),
                &money_fmt,
            )
            .map_err(xlsx_err)?;

        sheet.autofit();
        workbook.save(output_path).map_err(xlsx_err)?;
        Ok(())
    }

    pub fn export_fabric_recap(
        conn: &Connection,
        order_id: i64,
        output_path: &Path,
    ) -> AppResult<()> {
        let report = ReportQuery::fabric_recap(conn, order_id)?;
        write_fabric_recap_workbook(
            &format!("Rekap Kain {}", report.order.po_number),
            &format!("Pelanggan: {}", report.order.customer_name),
            &report.lines,
            report.grand_total_pcs,
            &report.grand_total_meters,
            &report.grand_total_material_cost,
            output_path,
        )
    }

    pub fn export_combined_fabric_recap(
        conn: &Connection,
        order_ids: &[i64],
        output_path: &Path,
    ) -> AppResult<()> {
        let report = ReportQuery::combined_fabric_recap(conn, order_ids)?;
        let po_list: Vec<&str> = report.orders.iter().map(|o| o.po_number.as_str()).collect();
        write_fabric_recap_workbook(
            "Rekap Kebutuhan Kain Gabungan",
            &format!("PO: {}", po_list.join(", ")),
            &report.lines,
            report.grand_total_pcs,
            &report.grand_total_meters,
            &report.grand_total_material_cost,
            output_path,
        )
    }

    pub fn export_cost_detail(
        conn: &Connection,
        order_id: i64,
        output_path: &Path,
    ) -> AppResult<()> {
        let report = ReportQuery::cost_detail(conn, order_id)?;
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.set_name("Rincian Biaya").map_err(xlsx_err)?;

        let title_fmt = Format::new().set_bold().set_font_size(13);
        let header_fmt = header_format();
        let cell_fmt = cell_format();
        let money_fmt = currency_format();

        sheet
            .write_string_with_format(
                0,
                0,
                sanitize_cell(&format!("Rincian Biaya {}", report.order.po_number)),
                &title_fmt,
            )
            .map_err(xlsx_err)?;
        sheet
            .write_string(
                1,
                0,
                sanitize_cell(&format!("Pelanggan: {}", report.order.customer_name)),
            )
            .map_err(xlsx_err)?;

        let mut row: u32 = 3;
        for block in &report.items {
            sheet
                .write_string_with_format(
                    row,
                    0,
                    sanitize_cell(&format!(
                        "{} ({}) | Warna: {} | {} pcs",
                        block.item.model_name_snapshot,
                        block.item.model_code_snapshot,
                        block.item.color,
                        block.item.total_pcs
                    )),
                    &header_fmt,
                )
                .map_err(xlsx_err)?;
            row += 1;

            sheet
                .write_string_with_format(row, 0, "Komponen", &header_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(row, 1, "Keterangan", &header_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(row, 2, "Price", &header_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_string_with_format(row, 3, "Amount", &header_fmt)
                .map_err(xlsx_err)?;
            row += 1;

            for mat in &block.materials {
                sheet
                    .write_string_with_format(row, 0, sanitize_cell(&mat.material_name), &cell_fmt)
                    .map_err(xlsx_err)?;
                sheet
                    .write_string_with_format(
                        row,
                        1,
                        sanitize_cell(&format!(
                            "{} {} x Rp {}",
                            mat.consumption_per_pcs, mat.unit, mat.price_per_meter
                        )),
                        &cell_fmt,
                    )
                    .map_err(xlsx_err)?;
                sheet
                    .write_number_with_format(row, 2, parse_f64(&mat.cost_per_pcs), &money_fmt)
                    .map_err(xlsx_err)?;
                sheet
                    .write_number_with_format(
                        row,
                        3,
                        parse_f64(&mat.total_material_cost),
                        &money_fmt,
                    )
                    .map_err(xlsx_err)?;
                row += 1;
            }

            for cost in &block.costs {
                sheet
                    .write_string_with_format(
                        row,
                        0,
                        sanitize_cell(&cost.component_name),
                        &cell_fmt,
                    )
                    .map_err(xlsx_err)?;
                sheet
                    .write_string_with_format(row, 1, cost.calculation_type.label(), &cell_fmt)
                    .map_err(xlsx_err)?;
                sheet
                    .write_number_with_format(row, 2, parse_f64(&cost.cost_per_pcs), &money_fmt)
                    .map_err(xlsx_err)?;
                sheet
                    .write_number_with_format(
                        row,
                        3,
                        parse_f64(&cost.total_component_cost),
                        &money_fmt,
                    )
                    .map_err(xlsx_err)?;
                row += 1;
            }

            sheet
                .write_string_with_format(row, 0, "Total Item", &header_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_number_with_format(row, 2, parse_f64(&block.item.unit_price), &money_fmt)
                .map_err(xlsx_err)?;
            sheet
                .write_number_with_format(row, 3, parse_f64(&block.item.line_total), &money_fmt)
                .map_err(xlsx_err)?;
            row += 2;
        }

        sheet.autofit();
        workbook.save(output_path).map_err(xlsx_err)?;
        Ok(())
    }
}

fn write_fabric_recap_workbook(
    title: &str,
    subtitle: &str,
    lines: &[crate::queries::FabricRecapLine],
    grand_pcs: i32,
    grand_meters: &str,
    grand_cost: &str,
    output_path: &Path,
) -> AppResult<()> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Rekap Kain").map_err(xlsx_err)?;

    let title_fmt = Format::new().set_bold().set_font_size(13);
    let header_fmt = header_format();
    let cell_fmt = cell_format();
    let num_fmt = number_format();
    let meter_fmt = Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("#,##0.0000");
    let money_fmt = currency_format();

    sheet
        .write_string_with_format(0, 0, sanitize_cell(title), &title_fmt)
        .map_err(xlsx_err)?;
    sheet
        .write_string(1, 0, sanitize_cell(subtitle))
        .map_err(xlsx_err)?;

    let headers = [
        "No",
        "Bahan Kain",
        "Warna",
        "Satuan",
        "Price",
        "Qty",
        "Total Kebutuhan",
        "Amount",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(3, col as u16, *h, &header_fmt)
            .map_err(xlsx_err)?;
    }

    for (idx, line) in lines.iter().enumerate() {
        let row = (4 + idx) as u32;
        sheet
            .write_number_with_format(row, 0, (idx + 1) as f64, &num_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_string_with_format(row, 1, sanitize_cell(&line.material_name), &cell_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_string_with_format(row, 2, sanitize_cell(&line.color), &cell_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_string_with_format(row, 3, sanitize_cell(&line.unit), &cell_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(row, 4, parse_f64(&line.price_per_meter), &money_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(row, 5, line.total_pcs as f64, &num_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(row, 6, parse_f64(&line.total_meters), &meter_fmt)
            .map_err(xlsx_err)?;
        sheet
            .write_number_with_format(row, 7, parse_f64(&line.total_material_cost), &money_fmt)
            .map_err(xlsx_err)?;
    }

    let total_row = (4 + lines.len()) as u32;
    sheet
        .write_string_with_format(total_row, 4, "Total", &header_fmt)
        .map_err(xlsx_err)?;
    sheet
        .write_number_with_format(total_row, 5, grand_pcs as f64, &header_fmt)
        .map_err(xlsx_err)?;
    sheet
        .write_number_with_format(total_row, 6, parse_f64(grand_meters), &meter_fmt)
        .map_err(xlsx_err)?;
    sheet
        .write_number_with_format(total_row, 7, parse_f64(grand_cost), &money_fmt)
        .map_err(xlsx_err)?;

    sheet.autofit();
    workbook.save(output_path).map_err(xlsx_err)?;
    Ok(())
}

fn sanitize_cell(s: &str) -> String {
    let trimmed = s.trim_start();
    if trimmed.starts_with('=')
        || trimmed.starts_with('+')
        || trimmed.starts_with('-')
        || trimmed.starts_with('@')
    {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn parse_f64(s: &str) -> f64 {
    f64::from_str(s).unwrap_or(0.0)
}

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center)
}

fn cell_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn number_format() -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("#,##0")
}

fn currency_format() -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("#,##0.00")
}

fn xlsx_err(err: rust_xlsxwriter::XlsxError) -> AppError {
    AppError::Business(format!("Gagal membuat file Excel: {err}"))
}
