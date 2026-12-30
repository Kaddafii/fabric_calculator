use crate::domain::SizeQuantities;
use crate::error::{AppError, AppResult};
use crate::queries::ReportQuery;
use genpdf::elements::{Break, CellDecorator, LinearLayout, PaddedElement, Paragraph, TableLayout};
use genpdf::fonts::{FontData, FontFamily};
use genpdf::{
    render, style, Alignment, Context, Document, Element, Margins, PageDecorator, Position,
    RenderResult, Size,
};
use rusqlite::Connection;
use rust_decimal::Decimal;
use std::path::Path;
use std::str::FromStr;

const FONT_REGULAR: &[u8] = include_bytes!("../../fonts/DejaVuSans.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../fonts/DejaVuSans-Bold.ttf");
const FONT_ITALIC: &[u8] = include_bytes!("../../fonts/DejaVuSans-Oblique.ttf");
const FONT_BOLD_ITALIC: &[u8] = include_bytes!("../../fonts/DejaVuSans-BoldOblique.ttf");

const COLOR_INK: style::Color = style::Color::Rgb(17, 24, 39);
const COLOR_ACCENT: style::Color = style::Color::Rgb(13, 110, 110);
const COLOR_MUTED: style::Color = style::Color::Rgb(95, 105, 118);
const COLOR_RULE: style::Color = style::Color::Rgb(208, 213, 221);

pub struct PdfExport;

impl PdfExport {
    pub fn export_cost_detail(
        conn: &Connection,
        order_id: i64,
        output_path: &Path,
        business_name: &str,
    ) -> AppResult<()> {
        let report = ReportQuery::cost_detail(conn, order_id)?;
        let order = &report.order;

        let font_family = load_embedded_fonts()?;
        let mut doc = Document::new(font_family);
        doc.set_title(format!("Invoice {}", order.po_number));
        doc.set_minimal_conformance();

        let decorator = InvoicePageDecorator {
            business_name: business_name.to_string(),
            po_number: order.po_number.clone(),
            page_num: 0,
        };
        doc.set_page_decorator(decorator);

        // === Header Banner ===
        let mut header_tbl = TableLayout::new(vec![6, 4]);
        let mut header_row = header_tbl.row();

        let mut brand_box = LinearLayout::vertical();
        brand_box.push(Break::new(0.4));
        brand_box.push(
            Paragraph::new(business_name.to_uppercase()).styled(
                style::Style::new()
                    .bold()
                    .with_font_size(17)
                    .with_color(COLOR_INK),
            ),
        );
        header_row.push_element(brand_box);

        let mut inv_box = LinearLayout::vertical();
        inv_box.push(
            Paragraph::new("INVOICE").aligned(Alignment::Right).styled(
                style::Style::new()
                    .bold()
                    .with_font_size(20)
                    .with_color(COLOR_ACCENT),
            ),
        );
        inv_box.push(
            Paragraph::new(format!("No PO: {}", order.po_number))
                .aligned(Alignment::Right)
                .styled(
                    style::Style::new()
                        .bold()
                        .with_font_size(9)
                        .with_color(COLOR_INK),
                ),
        );
        header_row.push_element(inv_box);
        header_row.push().map_err(pdf_err)?;
        doc.push(header_tbl);

        doc.push(HorizontalRule::new(COLOR_ACCENT, 2.0, 2.5, 2));

        // === Informasi Pelanggan & Metadata Pesanan ===
        let mut meta_tbl = TableLayout::new(vec![5, 5]);
        let mut meta_row = meta_tbl.row();

        let mut bill_to = LinearLayout::vertical();
        bill_to.push(
            Paragraph::new("DITAGIHKAN KEPADA").styled(
                style::Style::new()
                    .bold()
                    .with_font_size(7)
                    .with_color(COLOR_MUTED),
            ),
        );
        bill_to.push(Break::new(0.25));
        bill_to.push(
            Paragraph::new(&order.customer_name).styled(
                style::Style::new()
                    .bold()
                    .with_font_size(11)
                    .with_color(COLOR_INK),
            ),
        );
        if let Some(notes) = order
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            bill_to.push(Break::new(0.25));
            bill_to.push(
                Paragraph::new(format!("Catatan: {notes}")).styled(
                    style::Style::new()
                        .with_font_size(8)
                        .with_color(COLOR_MUTED),
                ),
            );
        }
        meta_row.push_element(bill_to);

        let mut info_tbl = TableLayout::new(vec![4, 5]);
        push_meta_line(&mut info_tbl, "No PO", &order.po_number)?;
        push_meta_line(
            &mut info_tbl,
            "Tanggal Pesanan",
            &format_date_id(&order.order_date),
        )?;
        if let Some(deliv) = order
            .delivery_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            push_meta_line(&mut info_tbl, "Tanggal Kirim", &format_date_id(deliv))?;
        }
        let status_label = match order.status {
            crate::domain::OrderStatus::Completed => "Selesai",
            crate::domain::OrderStatus::Draft => "Draft",
        };
        push_meta_line(&mut info_tbl, "Status", status_label)?;
        meta_row.push_element(info_tbl);
        meta_row.push().map_err(pdf_err)?;
        doc.push(meta_tbl);

        doc.push(Break::new(0.6));

        // === Tabel Ringkasan Item Invoice ===
        let mut items_tbl = TableLayout::new(vec![10, 42, 22, 48, 18, 28, 32]);
        items_tbl.set_cell_decorator(InvoiceTableDecorator::new(COLOR_INK, COLOR_RULE));

        let head_style = style::Style::new()
            .bold()
            .with_font_size(7)
            .with_color(COLOR_ACCENT);

        let mut hrow = items_tbl.row();
        hrow.push_element(padded_cell(
            Paragraph::new("NO").styled(head_style),
            1.5,
            1.0,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("MODEL / ITEM").styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("WARNA").styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("UKURAN").styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("QTY")
                .aligned(Alignment::Right)
                .styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("PRICE")
                .aligned(Alignment::Right)
                .styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push_element(padded_cell(
            Paragraph::new("AMOUNT")
                .aligned(Alignment::Right)
                .styled(head_style),
            1.5,
            1.5,
        ));
        hrow.push().map_err(pdf_err)?;

        let cell_style = style::Style::new().with_font_size(8).with_color(COLOR_INK);
        let muted_small = style::Style::new()
            .with_font_size(7)
            .with_color(COLOR_MUTED);
        let bold_cell = style::Style::new()
            .bold()
            .with_font_size(8)
            .with_color(COLOR_INK);

        for (idx, block) in report.items.iter().enumerate() {
            let item = &block.item;
            let mut row = items_tbl.row();

            row.push_element(padded_cell(
                Paragraph::new(format!("{}", idx + 1)).styled(cell_style),
                1.4,
                1.0,
            ));

            let mut model_col = LinearLayout::vertical();
            model_col.push(Paragraph::new(&item.model_name_snapshot).styled(bold_cell));
            model_col.push(Paragraph::new(&item.model_code_snapshot).styled(muted_small));
            row.push_element(padded_cell(model_col, 1.4, 1.5));

            row.push_element(padded_cell(
                Paragraph::new(&item.color).styled(cell_style),
                1.4,
                1.5,
            ));
            row.push_element(padded_cell(
                Paragraph::new(format_sizes_summary(&item.sizes)).styled(muted_small),
                1.4,
                1.5,
            ));
            row.push_element(padded_cell(
                Paragraph::new(format!("{} pcs", item.total_pcs))
                    .aligned(Alignment::Right)
                    .styled(cell_style),
                1.4,
                1.5,
            ));
            row.push_element(padded_cell(
                Paragraph::new(format_rupiah_id(&item.unit_price))
                    .aligned(Alignment::Right)
                    .styled(cell_style),
                1.4,
                1.5,
            ));
            row.push_element(padded_cell(
                Paragraph::new(format_rupiah_id(&item.line_total))
                    .aligned(Alignment::Right)
                    .styled(bold_cell),
                1.4,
                1.5,
            ));
            row.push().map_err(pdf_err)?;
        }

        doc.push(items_tbl);
        doc.push(Break::new(0.45));

        // === Blok Ringkasan Total ===
        let mut totals_wrap = TableLayout::new(vec![5, 5]);
        let mut tw_row = totals_wrap.row();

        let mut note_box = LinearLayout::vertical();
        note_box.push(
            Paragraph::new("TERIMA KASIH").styled(
                style::Style::new()
                    .bold()
                    .with_font_size(7)
                    .with_color(COLOR_MUTED),
            ),
        );
        note_box.push(Break::new(0.2));
        note_box.push(
            Paragraph::new("Terima kasih atas kepercayaan dan pesanan Anda").styled(
                style::Style::new()
                    .with_font_size(8)
                    .with_color(COLOR_MUTED),
            ),
        );
        tw_row.push_element(note_box);

        let mut sum_tbl = TableLayout::new(vec![4, 5]);
        sum_tbl.set_cell_decorator(TotalsTableDecorator::new(COLOR_RULE, COLOR_ACCENT));
        push_total_row(
            &mut sum_tbl,
            "Total Qty",
            &format!("{} pcs", order.total_pcs),
            style::Style::new()
                .with_font_size(8)
                .with_color(COLOR_MUTED),
            style::Style::new()
                .bold()
                .with_font_size(8)
                .with_color(COLOR_INK),
        )?;
        push_total_row(
            &mut sum_tbl,
            "Subtotal",
            &format_rupiah_id(&order.total_amount),
            style::Style::new()
                .with_font_size(8)
                .with_color(COLOR_MUTED),
            style::Style::new()
                .bold()
                .with_font_size(8)
                .with_color(COLOR_INK),
        )?;
        push_total_row(
            &mut sum_tbl,
            "TOTAL AMOUNT",
            &format_rupiah_id(&order.total_amount),
            style::Style::new()
                .bold()
                .with_font_size(10)
                .with_color(COLOR_INK),
            style::Style::new()
                .bold()
                .with_font_size(11)
                .with_color(COLOR_ACCENT),
        )?;
        tw_row.push_element(sum_tbl);
        tw_row.push().map_err(pdf_err)?;
        doc.push(totals_wrap);

        // === Rincian Biaya Produksi (satu halaman dengan Invoice) ===
        let has_details = report
            .items
            .iter()
            .any(|b| !b.materials.is_empty() || b.costs.iter().any(|c| c.show_in_customer_detail));
        if has_details {
            let det_head_style = style::Style::new()
                .bold()
                .with_font_size(6)
                .with_color(COLOR_ACCENT);
            let det_cell_style = style::Style::new().with_font_size(7).with_color(COLOR_INK);
            let det_muted_style = style::Style::new()
                .with_font_size(6)
                .with_color(COLOR_MUTED);
            let det_bold_style = style::Style::new()
                .bold()
                .with_font_size(7)
                .with_color(COLOR_INK);

            doc.push(Break::new(0.5));
            doc.push(
                Paragraph::new("RINCIAN BIAYA PRODUKSI").styled(
                    style::Style::new()
                        .bold()
                        .with_font_size(9)
                        .with_color(COLOR_ACCENT),
                ),
            );
            doc.push(HorizontalRule::new(COLOR_ACCENT, 1.0, 1.5, 1));

            for (idx, block) in report.items.iter().enumerate() {
                doc.push(
                    Paragraph::new(format!(
                        "{}. {} ({}) | Warna: {} | Qty: {} pcs",
                        idx + 1,
                        block.item.model_name_snapshot,
                        block.item.model_code_snapshot,
                        block.item.color,
                        block.item.total_pcs
                    ))
                    .styled(
                        style::Style::new()
                            .bold()
                            .with_font_size(7)
                            .with_color(COLOR_INK),
                    ),
                );
                doc.push(Break::new(0.1));

                let mut tbl = TableLayout::new(vec![4, 4, 3, 3]);
                tbl.set_cell_decorator(InvoiceTableDecorator::new(COLOR_INK, COLOR_RULE));

                let mut hdr = tbl.row();
                hdr.push_element(padded_cell(
                    Paragraph::new("KOMPONEN").styled(det_head_style),
                    0.65,
                    1.2,
                ));
                hdr.push_element(padded_cell(
                    Paragraph::new("RINCIAN").styled(det_head_style),
                    0.65,
                    1.2,
                ));
                hdr.push_element(padded_cell(
                    Paragraph::new("PRICE")
                        .aligned(Alignment::Right)
                        .styled(det_head_style),
                    0.65,
                    1.2,
                ));
                hdr.push_element(padded_cell(
                    Paragraph::new("AMOUNT")
                        .aligned(Alignment::Right)
                        .styled(det_head_style),
                    0.65,
                    1.2,
                ));
                hdr.push().map_err(pdf_err)?;

                for mat in &block.materials {
                    let mut row = tbl.row();
                    row.push_element(padded_cell(
                        Paragraph::new(&mat.material_name).styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(format!(
                            "{} {} x {}",
                            format_decimal_id(&mat.consumption_per_pcs),
                            mat.unit,
                            format_rupiah_id(&mat.price_per_meter)
                        ))
                        .styled(det_muted_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(format_rupiah_id(&mat.cost_per_pcs))
                            .aligned(Alignment::Right)
                            .styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(format_rupiah_id(&mat.total_material_cost))
                            .aligned(Alignment::Right)
                            .styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push().map_err(pdf_err)?;
                }

                for cost in block.costs.iter().filter(|c| c.show_in_customer_detail) {
                    let mut row = tbl.row();
                    row.push_element(padded_cell(
                        Paragraph::new(&cost.component_name).styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(cost.calculation_type.label()).styled(det_muted_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(format_rupiah_id(&cost.cost_per_pcs))
                            .aligned(Alignment::Right)
                            .styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push_element(padded_cell(
                        Paragraph::new(format_rupiah_id(&cost.total_component_cost))
                            .aligned(Alignment::Right)
                            .styled(det_cell_style),
                        0.65,
                        1.2,
                    ));
                    row.push().map_err(pdf_err)?;
                }

                let mut trow = tbl.row();
                trow.push_element(padded_cell(
                    Paragraph::new("Total Item").styled(det_bold_style),
                    0.65,
                    1.2,
                ));
                trow.push_element(padded_cell(Paragraph::new(""), 0.65, 1.2));
                trow.push_element(padded_cell(
                    Paragraph::new(format_rupiah_id(&block.item.unit_price))
                        .aligned(Alignment::Right)
                        .styled(det_bold_style),
                    0.65,
                    1.2,
                ));
                trow.push_element(padded_cell(
                    Paragraph::new(format_rupiah_id(&block.item.line_total))
                        .aligned(Alignment::Right)
                        .styled(det_bold_style),
                    0.65,
                    1.2,
                ));
                trow.push().map_err(pdf_err)?;

                doc.push(tbl);
                doc.push(Break::new(0.3));
            }
        }

        // === Blok Tanda Tangan (kanan saja, tanpa Penerima) ===
        doc.push(Break::new(0.6));
        doc.push(
            Paragraph::new("Hormat kami")
                .aligned(Alignment::Right)
                .styled(
                    style::Style::new()
                        .with_font_size(8)
                        .with_color(COLOR_MUTED),
                ),
        );
        doc.push(Break::new(1.4));
        doc.push(
            Paragraph::new(business_name)
                .aligned(Alignment::Right)
                .styled(
                    style::Style::new()
                        .bold()
                        .with_font_size(8)
                        .with_color(COLOR_INK),
                ),
        );

        doc.render_to_file(output_path).map_err(pdf_err)?;
        Ok(())
    }
}

fn push_meta_line(tbl: &mut TableLayout, label: &str, value: &str) -> AppResult<()> {
    let mut row = tbl.row();
    row.push_element(padded_cell(
        Paragraph::new(label).styled(
            style::Style::new()
                .with_font_size(8)
                .with_color(COLOR_MUTED),
        ),
        1.0,
        1.0,
    ));
    row.push_element(padded_cell(
        Paragraph::new(value).aligned(Alignment::Right).styled(
            style::Style::new()
                .bold()
                .with_font_size(8)
                .with_color(COLOR_INK),
        ),
        1.0,
        1.0,
    ));
    row.push().map_err(pdf_err)?;
    Ok(())
}

fn push_total_row(
    tbl: &mut TableLayout,
    label: &str,
    value: &str,
    label_style: style::Style,
    value_style: style::Style,
) -> AppResult<()> {
    let mut row = tbl.row();
    row.push_element(padded_cell(
        Paragraph::new(label).styled(label_style),
        1.4,
        2.0,
    ));
    row.push_element(padded_cell(
        Paragraph::new(value)
            .aligned(Alignment::Right)
            .styled(value_style),
        1.4,
        2.0,
    ));
    row.push().map_err(pdf_err)?;
    Ok(())
}

fn padded_cell<E: Element + 'static>(el: E, v_mm: f64, h_mm: f64) -> PaddedElement<E> {
    PaddedElement::new(el, Margins::trbl(v_mm, h_mm, v_mm, h_mm))
}

#[derive(Clone, Debug)]
struct InvoicePageDecorator {
    business_name: String,
    po_number: String,
    page_num: usize,
}

impl PageDecorator for InvoicePageDecorator {
    fn decorate_page<'a>(
        &mut self,
        context: &Context,
        mut area: render::Area<'a>,
        style: style::Style,
    ) -> Result<render::Area<'a>, genpdf::error::Error> {
        self.page_num += 1;
        area.add_margins(Margins::trbl(10, 13, 9, 13));
        let size = area.size();
        let footer_y = size.height - genpdf::Mm::from(6.0);

        area.draw_line(
            vec![
                Position::new(0, footer_y),
                Position::new(size.width, footer_y),
            ],
            style::Style::new().with_color(COLOR_RULE),
        );

        let footer_style = style.with_font_size(7).with_color(COLOR_MUTED);
        let left_text = format!("{} | Invoice {}", self.business_name, self.po_number);
        let _ = area.print_str(
            &context.font_cache,
            Position::new(0, footer_y + genpdf::Mm::from(1.8)),
            footer_style,
            &left_text,
        );

        let page_text = format!("Halaman {}", self.page_num);
        let _ = area.print_str(
            &context.font_cache,
            Position::new(
                size.width - genpdf::Mm::from(16.0),
                footer_y + genpdf::Mm::from(1.8),
            ),
            footer_style,
            &page_text,
        );

        area.add_margins(Margins::trbl(0, 0, 8.0, 0));
        Ok(area)
    }
}

#[derive(Clone, Debug)]
struct HorizontalRule {
    color: style::Color,
    top_pad: f64,
    bottom_pad: f64,
    passes: usize,
}

impl HorizontalRule {
    fn new(color: style::Color, top_pad: f64, bottom_pad: f64, passes: usize) -> Self {
        Self {
            color,
            top_pad,
            bottom_pad,
            passes,
        }
    }
}

impl Element for HorizontalRule {
    fn render(
        &mut self,
        _context: &Context,
        area: render::Area<'_>,
        _style: style::Style,
    ) -> Result<RenderResult, genpdf::error::Error> {
        let width = area.size().width;
        let line_style = style::Style::new().with_color(self.color);
        for i in 0..self.passes {
            let y = genpdf::Mm::from(self.top_pad + (i as f64) * 0.35);
            area.draw_line(
                vec![Position::new(0, y), Position::new(width, y)],
                line_style,
            );
        }
        let total_h = self.top_pad + (self.passes as f64) * 0.35 + self.bottom_pad;
        Ok(RenderResult {
            size: Size::new(width, genpdf::Mm::from(total_h)),
            has_more: false,
        })
    }
}

#[derive(Clone, Debug)]
struct InvoiceTableDecorator {
    strong_color: style::Color,
    rule_color: style::Color,
    num_rows: usize,
}

impl InvoiceTableDecorator {
    fn new(strong_color: style::Color, rule_color: style::Color) -> Self {
        Self {
            strong_color,
            rule_color,
            num_rows: 0,
        }
    }
}

impl CellDecorator for InvoiceTableDecorator {
    fn set_table_size(&mut self, _num_columns: usize, num_rows: usize) {
        self.num_rows = num_rows;
    }

    fn decorate_cell(
        &mut self,
        _column: usize,
        row: usize,
        _has_more: bool,
        area: render::Area<'_>,
        _style: style::Style,
    ) {
        let w = area.size().width;
        let h = area.size().height;
        if row == 0 {
            let s = style::Style::new().with_color(self.strong_color);
            area.draw_line(vec![Position::new(0, 0), Position::new(w, 0)], s);
            area.draw_line(vec![Position::new(0, h), Position::new(w, h)], s);
        } else if row + 1 == self.num_rows {
            let s = style::Style::new().with_color(self.strong_color);
            area.draw_line(vec![Position::new(0, h), Position::new(w, h)], s);
        } else {
            let s = style::Style::new().with_color(self.rule_color);
            area.draw_line(vec![Position::new(0, h), Position::new(w, h)], s);
        }
    }
}

#[derive(Clone, Debug)]
struct TotalsTableDecorator {
    rule_color: style::Color,
    accent_color: style::Color,
    num_rows: usize,
}

impl TotalsTableDecorator {
    fn new(rule_color: style::Color, accent_color: style::Color) -> Self {
        Self {
            rule_color,
            accent_color,
            num_rows: 0,
        }
    }
}

impl CellDecorator for TotalsTableDecorator {
    fn set_table_size(&mut self, _num_columns: usize, num_rows: usize) {
        self.num_rows = num_rows;
    }

    fn decorate_cell(
        &mut self,
        _column: usize,
        row: usize,
        _has_more: bool,
        area: render::Area<'_>,
        _style: style::Style,
    ) {
        let w = area.size().width;
        let h = area.size().height;
        if row + 1 == self.num_rows {
            let s = style::Style::new().with_color(self.accent_color);
            area.draw_line(vec![Position::new(0, 0), Position::new(w, 0)], s);
            area.draw_line(vec![Position::new(0, h), Position::new(w, h)], s);
        } else {
            let s = style::Style::new().with_color(self.rule_color);
            area.draw_line(vec![Position::new(0, h), Position::new(w, h)], s);
        }
    }
}

pub fn format_rupiah_id(raw: &str) -> String {
    format!("Rp. {}", format_decimal_id_max(raw, 2))
}

pub fn format_decimal_id(raw: &str) -> String {
    format_decimal_id_max(raw, 4)
}

fn format_decimal_id_max(raw: &str, max_scale: u32) -> String {
    let trimmed = raw.trim();
    let Ok(val) = Decimal::from_str(trimmed) else {
        return trimmed.to_string();
    };
    let rounded = val
        .round_dp_with_strategy(
            max_scale,
            rust_decimal::RoundingStrategy::MidpointAwayFromZero,
        )
        .normalize();
    let s = rounded.to_string();
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    let (int_part, dec_part) = match rest.split_once('.') {
        Some((i, d)) => (i, Some(d)),
        None => (rest, None),
    };
    let grouped = group_thousands_dot(int_part);
    match dec_part {
        Some(d) if !d.is_empty() => format!("{neg}{grouped},{d}"),
        _ => format!("{neg}{grouped}"),
    }
}

fn group_thousands_dot(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    let len = digits.len();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

fn format_date_id(iso: &str) -> String {
    let s = iso.trim();
    if s.eq_ignore_ascii_case("ASAP") {
        return "ASAP".to_string();
    }
    let parts: Vec<&str> = s.get(0..10).unwrap_or(s).split('-').collect();
    if parts.len() == 3 {
        format!("{}/{}/{}", parts[2], parts[1], parts[0])
    } else {
        s.to_string()
    }
}

fn format_sizes_summary(sizes: &SizeQuantities) -> String {
    let pairs = [
        ("XS", sizes.xs),
        ("S", sizes.s),
        ("M", sizes.m),
        ("L", sizes.l),
        ("XL", sizes.xl),
        ("XXL", sizes.xxl),
        ("OS", sizes.os),
    ];
    let parts: Vec<String> = pairs
        .into_iter()
        .filter(|(_, qty)| *qty > 0)
        .map(|(label, qty)| format!("{label}: {qty}"))
        .collect();
    if parts.is_empty() {
        "Kosong".to_string()
    } else {
        parts.join(", ")
    }
}

fn load_embedded_fonts() -> AppResult<FontFamily<FontData>> {
    let regular = FontData::new(FONT_REGULAR.to_vec(), None).map_err(pdf_err)?;
    let bold = FontData::new(FONT_BOLD.to_vec(), None).map_err(pdf_err)?;
    let italic = FontData::new(FONT_ITALIC.to_vec(), None).map_err(pdf_err)?;
    let bold_italic = FontData::new(FONT_BOLD_ITALIC.to_vec(), None).map_err(pdf_err)?;
    Ok(FontFamily {
        regular,
        bold,
        italic,
        bold_italic,
    })
}

fn pdf_err(err: genpdf::error::Error) -> AppError {
    AppError::Business(format!("Gagal membuat file PDF: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_rupiah_id() {
        assert_eq!(format_rupiah_id("2000000.00"), "Rp. 2.000.000");
        assert_eq!(format_rupiah_id("2000"), "Rp. 2.000");
        assert_eq!(format_rupiah_id("25000.50"), "Rp. 25.000,5");
        assert_eq!(format_rupiah_id("0.00"), "Rp. 0");
    }

    #[test]
    fn test_format_decimal_id() {
        assert_eq!(format_decimal_id("2.5000"), "2,5");
        assert_eq!(format_decimal_id("1.0000"), "1");
        assert_eq!(format_decimal_id("1250.7500"), "1.250,75");
    }

    #[test]
    fn test_format_date_id() {
        assert_eq!(format_date_id("2026-12-25"), "25/12/2026");
        assert_eq!(format_date_id("ASAP"), "ASAP");
    }

    #[test]
    fn test_format_sizes_summary() {
        let s = SizeQuantities {
            s: 10,
            m: 25,
            l: 5,
            ..Default::default()
        };
        assert_eq!(format_sizes_summary(&s), "S: 10, M: 25, L: 5");
    }
}
