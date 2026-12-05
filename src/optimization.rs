use crate::engineering::{
    Analysis, Conditions, Invalid, Layer, MAX_LAYERS, MAX_THICKNESS_M, MIN_THICKNESS_M, analyze,
    validate_conductivity, validate_name,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    UValue,
    FluxMagnitude,
    RateMagnitude,
}

impl TargetKind {
    pub const ALL: [Self; 3] = [Self::UValue, Self::FluxMagnitude, Self::RateMagnitude];

    pub fn label(self) -> &'static str {
        match self {
            Self::UValue => "U-value",
            Self::FluxMagnitude => "Heat flux magnitude",
            Self::RateMagnitude => "Heat transfer magnitude",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::UValue => "W/(m²·K)",
            Self::FluxMagnitude => "W/m²",
            Self::RateMagnitude => "W",
        }
    }

    pub fn metric(self, analysis: &Analysis) -> f64 {
        match self {
            Self::UValue => analysis.u_value_w_m2k,
            Self::FluxMagnitude => analysis.flux_w_m2.abs(),
            Self::RateMagnitude => analysis.rate_w.abs(),
        }
    }
}

#[derive(Debug)]
pub struct Optimization {
    pub added_layer: Option<Layer>,
    pub ideal_thickness_m: f64,
    pub analysis: Analysis,
}

pub fn optimize(
    conditions: &Conditions,
    layers: &[Layer],
    insulation: &Layer,
    kind: TargetKind,
    limit: f64,
) -> Result<Optimization, Invalid> {
    let baseline = analyze(conditions, layers)?;
    if !limit.is_finite() || limit < 0.0 {
        return Err(Invalid(
            "Target must be a finite, nonnegative maximum.".into(),
        ));
    }
    validate_name("Insulation name", &insulation.name)?;
    validate_conductivity(insulation.conductivity_w_mk)?;
    if kind.metric(&baseline) <= limit {
        return Ok(Optimization {
            added_layer: None,
            ideal_thickness_m: 0.0,
            analysis: baseline,
        });
    }
    if limit == 0.0 {
        return Err(Invalid(
            "A zero target requires infinite resistance under these conditions.".into(),
        ));
    }
    if layers.len() == MAX_LAYERS {
        return Err(Invalid(
            "The structure has reached the layer limit. Remove a layer before adding insulation."
                .into(),
        ));
    }
    let delta = (conditions.indoor_c - conditions.outdoor_c).abs();
    let numerator = match kind {
        TargetKind::UValue => 1.0,
        TargetKind::FluxMagnitude => delta,
        TargetKind::RateMagnitude => delta * conditions.area_m2,
    };
    let added_resistance = (-limit).mul_add(baseline.resistance_m2k_w, numerator) / limit;
    let ideal_thickness = (added_resistance * insulation.conductivity_w_mk).max(0.0);
    let mut layer = insulation.clone();
    layer.thickness_m = ideal_thickness.max(MIN_THICKNESS_M);
    if layer.thickness_m > MAX_THICKNESS_M {
        return Err(Invalid(
            "The required added thickness exceeds the supported 100 m per layer.".into(),
        ));
    }
    let mut improved = layers.to_vec();
    improved.push(layer.clone());
    let mut analysis = analyze(conditions, &improved)?;
    if kind.metric(&analysis) > limit {
        let resistance_margin =
            baseline.resistance_m2k_w.max(numerator / limit) * (8.0 * f64::EPSILON);
        layer.thickness_m =
            (layer.thickness_m + resistance_margin * layer.conductivity_w_mk).min(MAX_THICKNESS_M);
        if let Some(last) = improved.last_mut() {
            last.thickness_m = layer.thickness_m;
        }
        analysis = analyze(conditions, &improved)?;
        if kind.metric(&analysis) > limit {
            return Err(Invalid(
                "The target cannot be represented within the supported layer thickness.".into(),
            ));
        }
    }
    Ok(Optimization {
        added_layer: Some(layer),
        ideal_thickness_m: ideal_thickness,
        analysis,
    })
}
