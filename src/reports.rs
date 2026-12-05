use crate::engineering::{
    Analysis, AnnualEnergy, Invalid, Layer, MODEL_SCOPE, Savings, analyze, annual_energy, savings,
};
use crate::materials::reference;
use crate::persistence::Project;
use std::fmt::Write;

pub fn display_number(value: f64) -> String {
    if value != 0.0 && !(0.001..1e7).contains(&value.abs()) {
        format!("{value:.4e}")
    } else {
        let formatted = format!("{value:.4}");
        formatted.trim_end_matches('0').trim_end_matches('.').into()
    }
}

struct Scenario<'a> {
    name: &'a str,
    layers: &'a [Layer],
    analysis: Analysis,
    energy: AnnualEnergy,
    investment: Option<f64>,
    savings: Option<Savings>,
}

fn scenarios(project: &Project) -> Result<Vec<Scenario<'_>>, Invalid> {
    project.validate()?;
    let analysis = analyze(&project.conditions, &project.layers)?;
    let energy = annual_energy(&analysis, &project.energy)?;
    let mut cases = vec![Scenario {
        name: "Baseline",
        layers: &project.layers,
        analysis,
        energy,
        investment: None,
        savings: None,
    }];
    for alternative in &project.alternatives {
        let analysis = analyze(&project.conditions, &alternative.layers)?;
        let alternative_energy = annual_energy(&analysis, &project.energy)?;
        cases.push(Scenario {
            name: &alternative.name,
            layers: &alternative.layers,
            analysis,
            energy: alternative_energy,
            investment: alternative.installed_cost,
            savings: Some(savings(
                energy,
                alternative_energy,
                alternative.installed_cost,
            )?),
        });
    }
    Ok(cases)
}

type Metric<'a> = (&'static str, Option<f64>, &'a str);

fn conditions(project: &Project) -> [Metric<'_>; 8] {
    let boundary = &project.conditions;
    let energy = &project.energy;
    [
        ("Indoor temperature", Some(boundary.indoor_c), "°C"),
        ("Outdoor temperature", Some(boundary.outdoor_c), "°C"),
        ("Surface area", Some(boundary.area_m2), "m²"),
        (
            "Interior convection coefficient",
            boundary.inside_h_w_m2k,
            "W/(m²·K)",
        ),
        (
            "Exterior convection coefficient",
            boundary.outside_h_w_m2k,
            "W/(m²·K)",
        ),
        (
            "Operating hours",
            Some(energy.operating_hours_per_year),
            "h/year",
        ),
        (
            "Heating efficiency",
            Some(energy.heating_efficiency),
            "fraction",
        ),
        (
            "Heating energy price",
            energy.price_per_kwh,
            &energy.currency,
        ),
    ]
}

fn results<'a>(scenario: &Scenario<'_>, currency: &'a str) -> Vec<Metric<'a>> {
    let analysis = &scenario.analysis;
    let energy = &scenario.energy;
    let mut metrics = vec![
        (
            "Interior film resistance",
            Some(analysis.inside_resistance_m2k_w),
            "m²·K/W",
        ),
        (
            "Exterior film resistance",
            Some(analysis.outside_resistance_m2k_w),
            "m²·K/W",
        ),
        (
            "Total area-specific resistance",
            Some(analysis.resistance_m2k_w),
            "m²·K/W",
        ),
        ("U-value", Some(analysis.u_value_w_m2k), "W/(m²·K)"),
        ("Signed heat flux", Some(analysis.flux_w_m2), "W/m²"),
        ("Signed heat transfer rate", Some(analysis.rate_w), "W"),
        ("Annual heat loss", Some(energy.heat_loss_kwh), "kWh/year"),
        ("Annual heat gain", Some(energy.heat_gain_kwh), "kWh/year"),
        (
            "Purchased heating energy",
            Some(energy.purchased_heating_kwh),
            "kWh/year",
        ),
        ("Annual heating cost", energy.heating_cost, currency),
    ];
    if let Some(saved) = scenario.savings {
        metrics.extend([
            ("Installed cost", scenario.investment, currency),
            (
                "Annual heat loss avoided",
                Some(saved.heat_loss_kwh),
                "kWh/year",
            ),
            (
                "Annual heat gain avoided",
                Some(saved.heat_gain_avoided_kwh),
                "kWh/year",
            ),
            (
                "Annual purchased heating energy saved",
                Some(saved.purchased_heating_kwh),
                "kWh/year",
            ),
            ("Annual heating cost saved", saved.heating_cost, currency),
            ("Simple payback", saved.payback_years, "years"),
        ]);
    }
    metrics
}

fn csv_field(output: &mut String, value: &str, user_text: bool) {
    let formula_prefix = user_text && value.trim_start().starts_with(['=', '+', '-', '@']);
    output.push('"');
    if formula_prefix {
        output.push('\'');
    }
    output.push_str(&value.replace('"', "\"\""));
    output.push('"');
}

fn csv_record(output: &mut String, fields: [(&str, bool); 6]) {
    for (index, (value, user_text)) in fields.into_iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        csv_field(output, value, user_text);
    }
    output.push_str("\r\n");
}

fn csv_metric(
    output: &mut String,
    case: &str,
    section: &str,
    item: &str,
    property: &str,
    value: Option<f64>,
    unit: &str,
) {
    let number = value.map_or_else(String::new, |value| value.to_string());
    csv_record(
        output,
        [
            (case, true),
            (section, false),
            (item, true),
            (property, false),
            (&number, false),
            (unit, false),
        ],
    );
}

pub fn csv(project: &Project) -> Result<String, Invalid> {
    let mut output = String::from("\u{feff}scenario,section,item,quantity,value,unit\r\n");
    csv_record(
        &mut output,
        [
            ("", false),
            ("project", false),
            (&project.name, true),
            ("name", false),
            ("", false),
            ("", false),
        ],
    );
    for (label, value, unit) in conditions(project) {
        let unit = if label == "Heating energy price" {
            format!("{unit}/kWh")
        } else {
            unit.into()
        };
        csv_metric(&mut output, "", "conditions", "", label, value, &unit);
    }
    for scenario in scenarios(project)? {
        let name = scenario.name;
        for (label, value, unit) in results(&scenario, &project.energy.currency) {
            let unit = if label.starts_with("Annual") && unit == project.energy.currency {
                format!("{unit}/year")
            } else {
                unit.into()
            };
            csv_metric(&mut output, name, "results", "", label, value, &unit);
        }
        for (index, layer) in scenario.layers.iter().enumerate() {
            let item = format!("{} · {}", index + 1, layer.name);
            for (quantity, number, unit) in [
                ("Thickness", layer.thickness_m, "m"),
                ("Conductivity", layer.conductivity_w_mk, "W/(m·K)"),
                (
                    "Area-specific resistance",
                    scenario.analysis.layer_resistances_m2k_w[index],
                    "m²·K/W",
                ),
            ] {
                csv_metric(
                    &mut output,
                    name,
                    "layers",
                    &item,
                    quantity,
                    Some(number),
                    unit,
                );
            }
        }
        for (index, (depth, temperature)) in scenario
            .analysis
            .depth_m
            .iter()
            .zip(&scenario.analysis.interface_c)
            .enumerate()
        {
            let item = interface_name(index, scenario.layers.len());
            csv_metric(
                &mut output,
                name,
                "interfaces",
                &item,
                "Depth from inner surface",
                Some(*depth),
                "m",
            );
            csv_metric(
                &mut output,
                name,
                "interfaces",
                &item,
                "Temperature",
                Some(*temperature),
                "°C",
            );
        }
    }
    csv_record(
        &mut output,
        [
            ("", false),
            ("assumptions", false),
            ("", false),
            ("Model", false),
            (MODEL_SCOPE, false),
            ("", false),
        ],
    );
    csv_record(
        &mut output,
        [
            ("", false),
            ("assumptions", false),
            ("", false),
            ("Sign and energy basis", false),
            (ENERGY_SCOPE, false),
            ("", false),
        ],
    );
    Ok(output)
}

pub const ENERGY_SCOPE: &str = "Positive heat transfer is outward. Annual energy assumes constant conditions during the selected hours. Heating cost applies only to outward losses. A blank convection coefficient means a prescribed surface temperature. A blank energy price or cost means it was unspecified or could not be calculated.";

pub fn interface_name(index: usize, layers: usize) -> String {
    if index == 0 {
        "Interior surface".into()
    } else if index == layers {
        "Exterior surface".into()
    } else {
        format!("Layers {index} / {}", index + 1)
    }
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn html(project: &Project) -> Result<String, Invalid> {
    let name = html_escape(&project.name);
    let mut output = format!(
        r#"<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name} | Thermos report</title>
<style>
:root{{font:15px/1.5 system-ui,sans-serif;color:#142a32}}body{{max-width:980px;margin:2.5rem auto;padding:0 1.3rem}}header{{border-bottom:3px solid #197969;padding-bottom:1rem}}h1{{line-height:1.15}}h2{{margin-top:2rem;color:#175e56}}h3{{margin-bottom:.4rem}}small{{color:#405761}}table{{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}}th,td{{padding:.42rem .55rem;border-bottom:1px solid #cad7db;text-align:left}}thead{{background:#e8f4f1}}tr{{break-inside:avoid}}.scroll{{overflow-x:auto}}svg{{display:block;width:100%;max-width:720px;height:auto}}footer{{border-top:1px solid #cad7db;margin-top:2rem;padding-top:1rem}}@media print{{body{{margin:0;padding:0;font-size:10pt}}h2,h3{{break-after:avoid}}thead{{display:table-header-group}}svg{{break-inside:avoid}}}}
</style><body><header><small>THERMOS / ENGINEERING REPORT</small><h1>{name}</h1><p>Planar steady-state heat transfer</p></header>
<h2>Boundary and energy settings</h2><table><thead><tr><th>Quantity</th><th>Value</th><th>Unit</th></tr></thead><tbody>"#
    );
    for (label, value, unit) in conditions(project) {
        let missing = if label.contains("convection") {
            "Omitted"
        } else {
            "Unspecified"
        };
        let unit = if label == "Heating energy price" {
            format!("{unit}/kWh")
        } else {
            unit.into()
        };
        let shown = value.map_or_else(|| missing.into(), display_number);
        write!(
            output,
            "<tr><th>{label}</th><td>{shown}</td><td>{unit}</td></tr>"
        )
        .unwrap();
    }
    output.push_str("</tbody></table><h2>Performance comparison</h2>");
    let scenarios = scenarios(project)?;
    let (baseline, alternatives) = scenarios
        .split_first()
        .expect("reports always include a baseline");
    if alternatives.is_empty() {
        append_comparison(&mut output, baseline, &[], &project.energy.currency);
    }
    for group in alternatives.chunks(3) {
        append_comparison(&mut output, baseline, group, &project.energy.currency);
    }
    for scenario in &scenarios {
        write!(output, "<section><h2>{}</h2><h3>Layers, indoors to outdoors</h3><table><thead><tr><th>Material</th><th>Thickness (m)</th><th>k (W/(m·K))</th><th>R (m²·K/W)</th></tr></thead><tbody>", html_escape(scenario.name)).unwrap();
        for (layer, resistance) in scenario
            .layers
            .iter()
            .zip(&scenario.analysis.layer_resistances_m2k_w)
        {
            write!(
                output,
                "<tr><th>{}</th><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(&layer.name),
                display_number(layer.thickness_m),
                display_number(layer.conductivity_w_mk),
                display_number(*resistance)
            )
            .unwrap();
        }
        output.push_str("</tbody></table><h3>Temperature profile through solid layers</h3>");
        append_profile(&mut output, scenario);
        output.push_str("<table><thead><tr><th>Location</th><th>Depth (m)</th><th>Temperature (°C)</th></tr></thead><tbody>");
        for (index, (depth, temperature)) in scenario
            .analysis
            .depth_m
            .iter()
            .zip(&scenario.analysis.interface_c)
            .enumerate()
        {
            write!(
                output,
                "<tr><th>{}</th><td>{}</td><td>{}</td></tr>",
                interface_name(index, scenario.layers.len()),
                display_number(*depth),
                display_number(*temperature)
            )
            .unwrap();
        }
        output.push_str("</tbody></table></section>");
    }
    writeln!(output, "<footer><h2>Model scope</h2><p>{MODEL_SCOPE}</p><p>{ENERGY_SCOPE} Simple payback excludes discounting, maintenance and replacement.</p></footer></body></html>").unwrap();
    Ok(output)
}

fn append_comparison(
    output: &mut String,
    baseline: &Scenario<'_>,
    alternatives: &[Scenario<'_>],
    currency: &str,
) {
    output.push_str("<div class=\"scroll\"><table><thead><tr><th>Quantity</th><th>Unit</th>");
    for scenario in std::iter::once(baseline).chain(alternatives) {
        write!(output, "<th>{}</th>", html_escape(scenario.name)).unwrap();
    }
    output.push_str("</tr></thead><tbody>");
    let all_metrics: Vec<_> = std::iter::once(baseline)
        .chain(alternatives)
        .map(|scenario| results(scenario, currency))
        .collect();
    if let Some(rows) = all_metrics.last() {
        for (index, (label, _, unit)) in rows.iter().enumerate() {
            let unit = if label.starts_with("Annual") && *unit == currency {
                format!("{unit}/year")
            } else {
                (*unit).into()
            };
            write!(output, "<tr><th>{label}</th><td>{unit}</td>").unwrap();
            for metrics in &all_metrics {
                let shown = metrics
                    .get(index)
                    .and_then(|entry| entry.1)
                    .map_or_else(|| "—".into(), display_number);
                write!(output, "<td>{shown}</td>").unwrap();
            }
            output.push_str("</tr>");
        }
    }
    output.push_str("</tbody></table></div>");
}

fn append_profile(output: &mut String, scenario: &Scenario<'_>) {
    let analysis = &scenario.analysis;
    let total = analysis.depth_m.last().copied().unwrap_or(1.0);
    let (low, high) = analysis
        .interface_c
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &value| {
            (low.min(value), high.max(value))
        });
    let center = (high + low) / 2.0;
    let extent = (high - low).max(0.1);
    let x = |depth: f64| 78.0 + 492.0 * depth / total;
    let y = |temperature: f64| 82.0 - 104.0 * (temperature - center) / extent;
    output.push_str(r##"<svg viewBox="0 0 600 170" role="img" aria-label="Temperature versus depth"><rect x="78" y="20" width="492" height="124" fill="#eff5f5"/>"##);
    for (index, layer) in scenario.layers.iter().enumerate() {
        let [red, green, blue] =
            reference(layer.reference_id.as_deref()).map_or([136, 158, 177], |entry| entry.rgb);
        let left = x(analysis.depth_m[index]);
        let width = x(analysis.depth_m[index + 1]) - left;
        write!(output, r#"<rect x="{left:.2}" y="20" width="{width:.2}" height="124" fill="rgb({red},{green},{blue})" opacity=".26"/>"#).unwrap();
    }
    output.push_str(r##"<polyline fill="none" stroke="#176f63" stroke-width="3" points=""##);
    for (&depth, &temperature) in analysis.depth_m.iter().zip(&analysis.interface_c) {
        write!(output, "{:.2},{:.2} ", x(depth), y(temperature)).unwrap();
    }
    output.push_str("\"/>");
    write!(output, r##"<g font-size="11" fill="#142a32"><text x="3" y="30">{} °C</text><text x="3" y="136">{} °C</text><text x="78" y="163">0 m</text><text x="570" y="163" text-anchor="end">{} m</text></g></svg>"##, display_number(center + extent / 2.0), display_number(center - extent / 2.0), display_number(total)).unwrap();
}
