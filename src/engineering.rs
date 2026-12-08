use serde::{Deserialize, Serialize};

pub const MAX_LAYERS: usize = 128;
pub const MIN_THICKNESS_M: f64 = 1e-9;
pub const MAX_THICKNESS_M: f64 = 100.0;
pub const MODEL_SCOPE: &str = "One-dimensional, steady-state heat transfer through planar, homogeneous layers with constant properties. Excludes thermal bridges, radiation, moisture, air leakage, transient effects and multidimensional heat transfer. For engineering estimates only. Unsuitable for certification or safety-critical calculations.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub thickness_m: f64,
    pub conductivity_w_mk: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conditions {
    pub indoor_c: f64,
    pub outdoor_c: f64,
    pub area_m2: f64,
    pub inside_h_w_m2k: Option<f64>,
    pub outside_h_w_m2k: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnergySettings {
    pub operating_hours_per_year: f64,
    pub heating_efficiency: f64,
    pub price_per_kwh: Option<f64>,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub inside_resistance_m2k_w: f64,
    pub outside_resistance_m2k_w: f64,
    pub layer_resistances_m2k_w: Vec<f64>,
    pub resistance_m2k_w: f64,
    pub u_value_w_m2k: f64,
    pub flux_w_m2: f64,
    pub rate_w: f64,
    pub depth_m: Vec<f64>,
    pub interface_c: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnnualEnergy {
    pub heat_loss_kwh: f64,
    pub heat_gain_kwh: f64,
    pub purchased_heating_kwh: f64,
    pub heating_cost: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Savings {
    pub heat_loss_kwh: f64,
    pub heat_gain_avoided_kwh: f64,
    pub purchased_heating_kwh: f64,
    pub heating_cost: Option<f64>,
    pub payback_years: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(pub String);

impl std::fmt::Display for Invalid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Invalid {}

pub fn validate_number(label: &str, value: f64, min: f64, max: f64) -> Result<(), Invalid> {
    if !(min..=max).contains(&value) {
        return Err(Invalid(format!(
            "{label} must be finite and between {min} and {max}."
        )));
    }
    Ok(())
}

pub fn validate_name(label: &str, value: &str) -> Result<(), Invalid> {
    if value.trim().is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control)
    {
        return Err(Invalid(format!(
            "{label} needs 1–120 characters without control characters."
        )));
    }
    Ok(())
}

pub fn validate_conductivity(value: f64) -> Result<(), Invalid> {
    validate_number("Conductivity (W/m·K)", value, 1e-6, 1e5)
}

pub fn analyze(conditions: &Conditions, layers: &[Layer]) -> Result<Analysis, Invalid> {
    validate_number(
        "Indoor temperature (°C)",
        conditions.indoor_c,
        -273.15,
        5000.0,
    )?;
    validate_number(
        "Outdoor temperature (°C)",
        conditions.outdoor_c,
        -273.15,
        5000.0,
    )?;
    validate_number("Area (m²)", conditions.area_m2, 1e-9, 1e9)?;
    for (name, coefficient) in [
        (
            "Interior convection coefficient (W/m²·K)",
            conditions.inside_h_w_m2k,
        ),
        (
            "Exterior convection coefficient (W/m²·K)",
            conditions.outside_h_w_m2k,
        ),
    ] {
        if let Some(value) = coefficient {
            validate_number(name, value, 1e-6, 1e7)?;
        }
    }
    if !(1..=MAX_LAYERS).contains(&layers.len()) {
        return Err(Invalid(format!(
            "Specify between 1 and {MAX_LAYERS} layers."
        )));
    }
    let inside_resistance = conditions.inside_h_w_m2k.map_or(0.0, f64::recip);
    let outside_resistance = conditions.outside_h_w_m2k.map_or(0.0, f64::recip);
    let mut resistance_at_interface = vec![inside_resistance];
    let mut layer_resistances = Vec::with_capacity(layers.len());
    let mut depth_m = vec![0.0];
    let mut cumulative_resistance = inside_resistance;
    let mut cumulative_depth = 0.0;
    for (index, layer) in layers.iter().enumerate() {
        (|| {
            validate_name("Material name", &layer.name)?;
            validate_number(
                "Thickness (m)",
                layer.thickness_m,
                MIN_THICKNESS_M,
                MAX_THICKNESS_M,
            )?;
            validate_conductivity(layer.conductivity_w_mk)
        })()
        .map_err(|error| Invalid(format!("Layer {}: {error}", index + 1)))?;
        let resistance = layer.thickness_m / layer.conductivity_w_mk;
        layer_resistances.push(resistance);
        cumulative_resistance += resistance;
        cumulative_depth += layer.thickness_m;
        resistance_at_interface.push(cumulative_resistance);
        depth_m.push(cumulative_depth);
    }
    let resistance = cumulative_resistance + outside_resistance;
    let u_value = resistance.recip();
    let delta = conditions.indoor_c - conditions.outdoor_c;
    let flux = delta / resistance;
    let mut interface_c = Vec::with_capacity(layers.len() + 1);
    let mut remaining = outside_resistance;
    for (index, past) in resistance_at_interface.into_iter().enumerate().rev() {
        let temperature = if past <= remaining {
            (-delta).mul_add(past / resistance, conditions.indoor_c)
        } else {
            delta.mul_add(remaining / resistance, conditions.outdoor_c)
        };
        interface_c.push(temperature);
        if index > 0 {
            remaining += layer_resistances[index - 1];
        }
    }
    interface_c.reverse();
    Ok(Analysis {
        inside_resistance_m2k_w: inside_resistance,
        outside_resistance_m2k_w: outside_resistance,
        layer_resistances_m2k_w: layer_resistances,
        resistance_m2k_w: resistance,
        u_value_w_m2k: u_value,
        flux_w_m2: flux,
        rate_w: flux * conditions.area_m2,
        depth_m,
        interface_c,
    })
}

pub fn annual_energy(
    analysis: &Analysis,
    settings: &EnergySettings,
) -> Result<AnnualEnergy, Invalid> {
    validate_number(
        "Annual operating hours",
        settings.operating_hours_per_year,
        0.0,
        8784.0,
    )?;
    validate_number(
        "Heating efficiency (fraction)",
        settings.heating_efficiency,
        1e-6,
        1.0,
    )?;
    if let Some(price) = settings.price_per_kwh {
        validate_number("Energy price per kWh", price, 0.0, 1e9)?;
    }
    if settings.currency.len() != 3
        || !settings
            .currency
            .bytes()
            .all(|byte| byte.is_ascii_uppercase())
    {
        return Err(Invalid(
            "Currency needs three uppercase letters, such as USD or EUR.".into(),
        ));
    }
    let duration_s = settings.operating_hours_per_year * 3600.0;
    let heat_loss = analysis.rate_w.max(0.0) * duration_s / 3_600_000.0;
    let heat_gain = (-analysis.rate_w).max(0.0) * duration_s / 3_600_000.0;
    let purchased = heat_loss / settings.heating_efficiency;
    Ok(AnnualEnergy {
        heat_loss_kwh: heat_loss,
        heat_gain_kwh: heat_gain,
        purchased_heating_kwh: purchased,
        heating_cost: settings.price_per_kwh.map(|price| purchased * price),
    })
}

pub fn savings(
    baseline: AnnualEnergy,
    alternative: AnnualEnergy,
    installed_cost: Option<f64>,
) -> Result<Savings, Invalid> {
    if let Some(cost) = installed_cost {
        validate_number("Installed cost", cost, 0.0, 1e12)?;
    }
    let cost_saved = baseline
        .heating_cost
        .zip(alternative.heating_cost)
        .map(|(before, after)| before - after);
    let payback_years = cost_saved
        .filter(|value| *value > 0.0)
        .zip(installed_cost)
        .map(|(saved, cost)| cost / saved)
        .filter(|year| year.is_finite());
    Ok(Savings {
        heat_loss_kwh: baseline.heat_loss_kwh - alternative.heat_loss_kwh,
        heat_gain_avoided_kwh: baseline.heat_gain_kwh - alternative.heat_gain_kwh,
        purchased_heating_kwh: baseline.purchased_heating_kwh - alternative.purchased_heating_kwh,
        heating_cost: cost_saved,
        payback_years,
    })
}

pub fn millimetres(metres: f64) -> f64 {
    metres * 1000.0
}

pub fn metres(millimetres: f64) -> f64 {
    millimetres / 1000.0
}
