use crate::calculation::decimal::{parse_decimal, percentage_of, round_currency, round_quantity};
use crate::domain::{
    CostCalculationType, CostComponentLineInput, CostLineCalc, CostSnapshotCalc, MaterialLineCalc,
    MaterialLineInput, MaterialSnapshotCalc, ModelCalculationResult, OrderItemCalculationResult,
    SizeQuantities,
};
use crate::error::{AppError, AppResult};
use rust_decimal::Decimal;

pub struct MaterialRequirementCalculator;

impl MaterialRequirementCalculator {
    pub fn calculate_model(
        materials: &[MaterialLineInput],
        costs: &[CostComponentLineInput],
        selling_price_override: Option<&str>,
    ) -> AppResult<ModelCalculationResult> {
        if materials.is_empty() {
            return Err(AppError::Business(
                "Model baju harus memiliki minimal satu bahan kain".to_string(),
            ));
        }

        let (material_lines, material_cost_per_pcs) = Self::calculate_material_lines(materials)?;
        let (nominal_lines, nominal_cost_per_pcs) = Self::calculate_nominal_cost_lines(costs)?;

        let subtotal_per_pcs = round_currency(material_cost_per_pcs + nominal_cost_per_pcs);

        let (percentage_lines, percentage_cost_per_pcs) =
            Self::calculate_percentage_cost_lines(costs, subtotal_per_pcs)?;

        let calculated_price_per_pcs = round_currency(subtotal_per_pcs + percentage_cost_per_pcs);
        let normalized_override = Self::normalize_optional_price(selling_price_override)?;
        let effective_unit_price = normalized_override.unwrap_or(calculated_price_per_pcs);

        let mut all_cost_lines = nominal_lines;
        all_cost_lines.extend(percentage_lines);
        all_cost_lines.sort_by_key(|line| line.sort_order);

        Ok(ModelCalculationResult {
            material_lines,
            cost_lines: all_cost_lines,
            material_cost_per_pcs,
            nominal_cost_per_pcs,
            subtotal_per_pcs,
            percentage_cost_per_pcs,
            calculated_price_per_pcs,
            selling_price_override: normalized_override,
            effective_unit_price,
        })
    }

    pub fn calculate_order_item(
        materials: &[MaterialLineInput],
        costs: &[CostComponentLineInput],
        color: &str,
        sizes: &SizeQuantities,
        selling_price_override: Option<&str>,
    ) -> AppResult<OrderItemCalculationResult> {
        let trimmed_color = color.trim();
        if trimmed_color.is_empty() {
            return Err(AppError::Validation("Warna kain wajib diisi".to_string()));
        }

        Self::validate_sizes(sizes)?;
        let total_pcs = sizes.total();
        if total_pcs <= 0 {
            return Err(AppError::Validation(
                "Total kuantitas ukuran harus lebih dari nol".to_string(),
            ));
        }

        let model_calculation = Self::calculate_model(materials, costs, selling_price_override)?;
        let pcs_decimal = Decimal::from(total_pcs);

        let mut material_snapshots = Vec::with_capacity(model_calculation.material_lines.len());
        let mut total_material_cost = Decimal::ZERO;

        for line in &model_calculation.material_lines {
            let total_meters = round_quantity(line.consumption_per_pcs * pcs_decimal);
            let line_material_cost = round_currency(total_meters * line.price_per_meter);
            total_material_cost = round_currency(total_material_cost + line_material_cost);

            material_snapshots.push(MaterialSnapshotCalc {
                material_id: line.material_id,
                material_name_snapshot: line.material_name.clone(),
                color_snapshot: trimmed_color.to_string(),
                unit_snapshot: line.unit.clone(),
                price_per_meter_snapshot: line.price_per_meter,
                consumption_per_pcs_snapshot: line.consumption_per_pcs,
                total_pcs_snapshot: total_pcs,
                total_meters,
                cost_per_pcs: line.cost_per_pcs,
                total_material_cost: line_material_cost,
            });
        }

        let cost_snapshots = model_calculation
            .cost_lines
            .iter()
            .map(|cost_line| CostSnapshotCalc {
                cost_component_id: cost_line.cost_component_id,
                component_name_snapshot: cost_line.component_name.clone(),
                calculation_type_snapshot: cost_line.calculation_type,
                value_snapshot: cost_line.value,
                quantity_snapshot: cost_line.quantity,
                cost_per_pcs: cost_line.cost_per_pcs,
                total_component_cost: round_currency(cost_line.cost_per_pcs * pcs_decimal),
                show_in_customer_detail_snapshot: cost_line.show_in_customer_detail,
                sort_order_snapshot: cost_line.sort_order,
            })
            .collect();

        let line_total = round_currency(model_calculation.effective_unit_price * pcs_decimal);

        Ok(OrderItemCalculationResult {
            unit_price: model_calculation.effective_unit_price,
            model_calculation,
            color: trimmed_color.to_string(),
            sizes: sizes.clone(),
            total_pcs,
            line_total,
            total_material_cost,
            material_snapshots,
            cost_snapshots,
        })
    }

    fn calculate_material_lines(
        materials: &[MaterialLineInput],
    ) -> AppResult<(Vec<MaterialLineCalc>, Decimal)> {
        let mut lines = Vec::with_capacity(materials.len());
        let mut total = Decimal::ZERO;

        for material in materials {
            let trimmed_name = material.material_name.trim();
            if trimmed_name.is_empty() {
                return Err(AppError::Business(
                    "Nama bahan kain pada model tidak boleh kosong".to_string(),
                ));
            }

            let consumption = parse_decimal(&material.consumption_per_pcs, "Konsumsi bahan")?;
            let price = parse_decimal(&material.price_per_meter, "Harga bahan per meter")?;

            if consumption <= Decimal::ZERO {
                return Err(AppError::Validation(
                    "Konsumsi bahan per pcs harus lebih besar dari nol".to_string(),
                ));
            }
            if price < Decimal::ZERO {
                return Err(AppError::Validation(
                    "Harga bahan per meter tidak boleh negatif".to_string(),
                ));
            }

            let rounded_consumption = round_quantity(consumption);
            let rounded_price = round_currency(price);
            let cost_per_pcs = round_currency(rounded_consumption * rounded_price);
            total = round_currency(total + cost_per_pcs);

            let unit = if material.unit.trim().is_empty() {
                "m".to_string()
            } else {
                material.unit.trim().to_string()
            };

            lines.push(MaterialLineCalc {
                material_id: material.material_id,
                material_name: trimmed_name.to_string(),
                unit,
                price_per_meter: rounded_price,
                consumption_per_pcs: rounded_consumption,
                cost_per_pcs,
            });
        }

        Ok((lines, total))
    }

    fn calculate_nominal_cost_lines(
        costs: &[CostComponentLineInput],
    ) -> AppResult<(Vec<CostLineCalc>, Decimal)> {
        let mut lines = Vec::new();
        let mut total = Decimal::ZERO;

        for cost in costs {
            if !cost.calculation_type.is_nominal() {
                continue;
            }

            let value = parse_decimal(&cost.value, "Nilai komponen biaya")?;
            let quantity = parse_decimal(&cost.quantity, "Jumlah komponen biaya")?;

            if value < Decimal::ZERO {
                return Err(AppError::Validation(
                    "Nilai komponen biaya tidak boleh negatif".to_string(),
                ));
            }
            if quantity < Decimal::ZERO {
                return Err(AppError::Validation(
                    "Jumlah komponen biaya tidak boleh negatif".to_string(),
                ));
            }

            let rounded_value = round_currency(value);
            let effective_qty = if cost.calculation_type == CostCalculationType::PerPcs {
                Decimal::ONE
            } else {
                round_quantity(quantity)
            };

            let cost_per_pcs = round_currency(rounded_value * effective_qty);
            total = round_currency(total + cost_per_pcs);

            lines.push(CostLineCalc {
                cost_component_id: cost.cost_component_id,
                component_name: cost.component_name.trim().to_string(),
                calculation_type: cost.calculation_type,
                value: rounded_value,
                quantity: effective_qty,
                cost_per_pcs,
                show_in_customer_detail: cost.show_in_customer_detail,
                sort_order: cost.sort_order,
            });
        }

        Ok((lines, total))
    }

    fn calculate_percentage_cost_lines(
        costs: &[CostComponentLineInput],
        subtotal_per_pcs: Decimal,
    ) -> AppResult<(Vec<CostLineCalc>, Decimal)> {
        let mut lines = Vec::new();
        let mut total = Decimal::ZERO;

        for cost in costs {
            if cost.calculation_type != CostCalculationType::Percentage {
                continue;
            }

            let percent_value = parse_decimal(&cost.value, "Persentase komponen biaya")?;
            if percent_value < Decimal::ZERO {
                return Err(AppError::Validation(
                    "Persentase komponen biaya tidak boleh negatif".to_string(),
                ));
            }

            let rounded_percent = round_currency(percent_value);
            let cost_per_pcs = percentage_of(rounded_percent, subtotal_per_pcs);
            total = round_currency(total + cost_per_pcs);

            lines.push(CostLineCalc {
                cost_component_id: cost.cost_component_id,
                component_name: cost.component_name.trim().to_string(),
                calculation_type: cost.calculation_type,
                value: rounded_percent,
                quantity: Decimal::ONE,
                cost_per_pcs,
                show_in_customer_detail: cost.show_in_customer_detail,
                sort_order: cost.sort_order,
            });
        }

        Ok((lines, total))
    }

    fn normalize_optional_price(price: Option<&str>) -> AppResult<Option<Decimal>> {
        let Some(raw) = price else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        let parsed = parse_decimal(raw, "Harga jual per pcs")?;
        if parsed <= Decimal::ZERO {
            return Ok(None);
        }
        Ok(Some(round_currency(parsed)))
    }

    fn validate_sizes(sizes: &SizeQuantities) -> AppResult<()> {
        let pairs = [
            ("XS", sizes.xs),
            ("S", sizes.s),
            ("M", sizes.m),
            ("L", sizes.l),
            ("XL", sizes.xl),
            ("XXL", sizes.xxl),
            ("OS", sizes.os),
        ];
        for (label, qty) in pairs {
            if qty < 0 {
                return Err(AppError::Validation(format!(
                    "Kuantitas ukuran {label} tidak boleh negatif"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn standard_dress_costs() -> Vec<CostComponentLineInput> {
        vec![
            CostComponentLineInput {
                cost_component_id: Some(1),
                component_name: "Ongkos Tukang Jahit".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "40000".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 1,
            },
            CostComponentLineInput {
                cost_component_id: Some(2),
                component_name: "Ongkos Potong".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "5000".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 2,
            },
            CostComponentLineInput {
                cost_component_id: Some(3),
                component_name: "Ongkos Ceking dan Paking".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "2500".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 3,
            },
            CostComponentLineInput {
                cost_component_id: Some(4),
                component_name: "Benang dan Listrik".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "2500".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 4,
            },
            CostComponentLineInput {
                cost_component_id: Some(5),
                component_name: "Servis, Jarum, Minyak dll".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "2000".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 5,
            },
            CostComponentLineInput {
                cost_component_id: Some(6),
                component_name: "Jasa Fee".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "10000".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 6,
            },
            CostComponentLineInput {
                cost_component_id: Some(7),
                component_name: "Ristan".to_string(),
                calculation_type: CostCalculationType::Percentage,
                value: "10".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 7,
            },
        ]
    }

    #[test]
    fn test_mini_rufle_dress_exact_formula() {
        let materials = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton Cros Fire".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "2.5".to_string(),
            unit: "m".to_string(),
        }];

        let result = MaterialRequirementCalculator::calculate_model(
            &materials,
            &standard_dress_costs(),
            None,
        )
        .unwrap();

        assert_eq!(result.material_cost_per_pcs, dec!(155000.00));
        assert_eq!(result.nominal_cost_per_pcs, dec!(62000.00));
        assert_eq!(result.subtotal_per_pcs, dec!(217000.00));
        assert_eq!(result.percentage_cost_per_pcs, dec!(21700.00));
        assert_eq!(result.calculated_price_per_pcs, dec!(238700.00));
        assert_eq!(result.selling_price_override, None);
        assert_eq!(result.effective_unit_price, dec!(238700.00));
    }

    #[test]
    fn test_maxi_rufle_dress_comma_decimal() {
        let materials = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton Cros Fire".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "3,4".to_string(),
            unit: "m".to_string(),
        }];

        let result = MaterialRequirementCalculator::calculate_model(
            &materials,
            &standard_dress_costs(),
            None,
        )
        .unwrap();

        assert_eq!(result.material_cost_per_pcs, dec!(210800.00));
        assert_eq!(result.nominal_cost_per_pcs, dec!(62000.00));
        assert_eq!(result.subtotal_per_pcs, dec!(272800.00));
        assert_eq!(result.percentage_cost_per_pcs, dec!(27280.00));
        assert_eq!(result.calculated_price_per_pcs, dec!(300080.00));
        assert_eq!(result.effective_unit_price, dec!(300080.00));
    }

    #[test]
    fn test_multiple_materials_per_unit_and_override() {
        let materials = vec![
            MaterialLineInput {
                material_id: Some(1),
                material_name: "Cotton Cros Fire".to_string(),
                price_per_meter: "62000".to_string(),
                consumption_per_pcs: "1.5".to_string(),
                unit: "m".to_string(),
            },
            MaterialLineInput {
                material_id: Some(2),
                material_name: "Furing Katun".to_string(),
                price_per_meter: "25000".to_string(),
                consumption_per_pcs: "1.2".to_string(),
                unit: "m".to_string(),
            },
        ];

        let costs = vec![
            CostComponentLineInput {
                cost_component_id: Some(1),
                component_name: "Jahit".to_string(),
                calculation_type: CostCalculationType::PerPcs,
                value: "35000".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 1,
            },
            CostComponentLineInput {
                cost_component_id: Some(2),
                component_name: "Lubang Kancing".to_string(),
                calculation_type: CostCalculationType::PerUnit,
                value: "500".to_string(),
                quantity: "6".to_string(),
                show_in_customer_detail: true,
                sort_order: 2,
            },
            CostComponentLineInput {
                cost_component_id: Some(3),
                component_name: "Ristan".to_string(),
                calculation_type: CostCalculationType::Percentage,
                value: "10".to_string(),
                quantity: "1".to_string(),
                show_in_customer_detail: true,
                sort_order: 3,
            },
        ];

        let result =
            MaterialRequirementCalculator::calculate_model(&materials, &costs, Some("185000"))
                .unwrap();

        assert_eq!(result.material_cost_per_pcs, dec!(123000.00));
        assert_eq!(result.nominal_cost_per_pcs, dec!(38000.00));
        assert_eq!(result.subtotal_per_pcs, dec!(161000.00));
        assert_eq!(result.percentage_cost_per_pcs, dec!(16100.00));
        assert_eq!(result.calculated_price_per_pcs, dec!(177100.00));
        assert_eq!(result.selling_price_override, Some(dec!(185000.00)));
        assert_eq!(result.effective_unit_price, dec!(185000.00));
    }

    #[test]
    fn test_order_item_sizes_and_large_quantities() {
        let materials = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton Cros Fire".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "2.5".to_string(),
            unit: "m".to_string(),
        }];
        let sizes = SizeQuantities {
            xs: 100,
            s: 200,
            m: 300,
            l: 200,
            xl: 100,
            xxl: 50,
            os: 50,
        };

        let result = MaterialRequirementCalculator::calculate_order_item(
            &materials,
            &standard_dress_costs(),
            "Black",
            &sizes,
            None,
        )
        .unwrap();

        assert_eq!(result.total_pcs, 1000);
        assert_eq!(result.unit_price, dec!(238700.00));
        assert_eq!(result.line_total, dec!(238700000.00));
        assert_eq!(result.material_snapshots[0].total_meters, dec!(2500.0000));
        assert_eq!(result.total_material_cost, dec!(155000000.00));
    }

    #[test]
    fn test_rejects_empty_materials() {
        let err =
            MaterialRequirementCalculator::calculate_model(&[], &standard_dress_costs(), None)
                .unwrap_err();
        assert!(matches!(err, AppError::Business(_)));
    }

    #[test]
    fn test_rejects_zero_or_non_numeric_consumption() {
        let zero = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "0".to_string(),
            unit: "m".to_string(),
        }];
        assert!(matches!(
            MaterialRequirementCalculator::calculate_model(&zero, &[], None),
            Err(AppError::Validation(_))
        ));

        let non_num = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "abc".to_string(),
            unit: "m".to_string(),
        }];
        assert!(matches!(
            MaterialRequirementCalculator::calculate_model(&non_num, &[], None),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn test_rejects_zero_total_pcs_or_negative_size() {
        let materials = vec![MaterialLineInput {
            material_id: Some(1),
            material_name: "Cotton".to_string(),
            price_per_meter: "62000".to_string(),
            consumption_per_pcs: "2.5".to_string(),
            unit: "m".to_string(),
        }];

        let zero_sizes = SizeQuantities::default();
        assert!(matches!(
            MaterialRequirementCalculator::calculate_order_item(
                &materials,
                &[],
                "Black",
                &zero_sizes,
                None
            ),
            Err(AppError::Validation(_))
        ));

        let neg_sizes = SizeQuantities {
            xs: -1,
            s: 5,
            ..Default::default()
        };
        assert!(matches!(
            MaterialRequirementCalculator::calculate_order_item(
                &materials,
                &[],
                "Black",
                &neg_sizes,
                None
            ),
            Err(AppError::Validation(_))
        ));
    }
}
