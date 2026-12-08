use thermos::engineering::{
    Layer, MAX_LAYERS, analyze, annual_energy, metres, millimetres, savings,
};
use thermos::optimization::{TargetKind, optimize};
use thermos::persistence::{REGRESSION, REVERSED, WINTER_WALL, decode};

fn near(actual: f64, expected: f64) {
    let bound = if expected == 0.0 {
        1e-12
    } else {
        expected.abs() * 1e-8
    };
    assert!(
        (actual - expected).abs() <= bound,
        "expected {expected}, got {actual}"
    );
}

fn insulation() -> Layer {
    Layer {
        name: "Test insulation".into(),
        thickness_m: 0.1,
        conductivity_w_mk: 0.04,
        reference_id: None,
    }
}

#[test]
fn specified_two_layer_regression_and_flux_conservation() {
    let project = decode(REGRESSION).unwrap();
    let result = analyze(&project.conditions, &project.layers).unwrap();
    near(result.resistance_m2k_w, 2.7);
    near(result.u_value_w_m2k, 1.0 / 2.7);
    near(result.flux_w_m2, 10.0);
    near(result.rate_w, 20.0);
    for (actual, expected) in result.interface_c.iter().zip([29.0, 24.0, 4.0]) {
        near(*actual, expected);
    }
    near(result.layer_resistances_m2k_w[0], 0.5);
    near(result.layer_resistances_m2k_w[1], 2.0);
    near(result.inside_resistance_m2k_w, 0.1);
    near(result.outside_resistance_m2k_w, 0.1);
    near(
        (30.0 - result.interface_c[0]) / result.inside_resistance_m2k_w,
        10.0,
    );
    near(
        (result.interface_c[2] - 3.0) / result.outside_resistance_m2k_w,
        10.0,
    );
    for (layer, surface) in project.layers.iter().zip(result.interface_c.windows(2)) {
        near(
            layer.conductivity_w_mk * (surface[0] - surface[1]) / layer.thickness_m,
            10.0,
        );
    }
}

#[test]
fn single_layer_fourier_solution_without_films() {
    let mut project = decode(REGRESSION).unwrap();
    project.conditions.inside_h_w_m2k = None;
    project.conditions.outside_h_w_m2k = None;
    let result = analyze(&project.conditions, &project.layers[..1]).unwrap();
    near(result.resistance_m2k_w, 0.5);
    near(result.u_value_w_m2k, 2.0);
    near(result.flux_w_m2, 54.0);
    near(result.rate_w, 108.0);
    assert_eq!(result.interface_c, [30.0, 3.0]);
    near(metres(millimetres(project.layers[0].thickness_m)), 0.1);
}

#[test]
fn equal_boundary_temperatures_and_reversed_flow() {
    let mut project = decode(REGRESSION).unwrap();
    std::mem::swap(
        &mut project.conditions.indoor_c,
        &mut project.conditions.outdoor_c,
    );
    let reverse = analyze(&project.conditions, &project.layers).unwrap();
    near(reverse.rate_w, -20.0);
    near(reverse.flux_w_m2, -10.0);
    for (actual, expected) in reverse.interface_c.iter().zip([4.0, 9.0, 29.0]) {
        near(*actual, expected);
    }
    let energy = annual_energy(&reverse, &project.energy).unwrap();
    near(energy.heat_gain_kwh, 36.0);
    near(energy.purchased_heating_kwh, 0.0);
    near(energy.heating_cost.unwrap(), 0.0);
    project.conditions.outdoor_c = 3.0;
    let equal = analyze(&project.conditions, &project.layers).unwrap();
    near(equal.flux_w_m2, 0.0);
    assert_eq!(equal.interface_c, [3.0; 3]);
    near(equal.u_value_w_m2k, 1.0 / 2.7);
    assert!(
        optimize(
            &project.conditions,
            &project.layers,
            &insulation(),
            TargetKind::RateMagnitude,
            0.0
        )
        .unwrap()
        .added_layer
        .is_none()
    );
}

#[test]
fn independent_convection_switches() {
    let project = decode(REVERSED).unwrap();
    let result = analyze(&project.conditions, &project.layers).unwrap();
    near(result.inside_resistance_m2k_w, 0.0);
    near(result.outside_resistance_m2k_w, 1.0 / 18.0);
    near(result.interface_c[0], 23.0);
    near((result.interface_c[1] - 39.0) * 18.0, result.flux_w_m2);
}

#[test]
fn analytical_optimum_is_minimal_for_all_targets() {
    let project = decode(REGRESSION).unwrap();
    for (kind, limit) in [
        (TargetKind::UValue, 0.25),
        (TargetKind::FluxMagnitude, 6.75),
        (TargetKind::RateMagnitude, 13.5),
    ] {
        let optimized = optimize(
            &project.conditions,
            &project.layers,
            &insulation(),
            kind,
            limit,
        )
        .unwrap();
        let added = optimized.added_layer.unwrap();
        near(added.thickness_m, 0.052);
        assert!(kind.metric(&optimized.analysis) <= limit);
        let mut shorter = project.layers.clone();
        shorter.push(Layer {
            thickness_m: added.thickness_m * 0.99999,
            ..added
        });
        assert!(kind.metric(&analyze(&project.conditions, &shorter).unwrap()) > limit);
    }
    let reversed = decode(REVERSED).unwrap();
    let optimum = optimize(
        &reversed.conditions,
        &reversed.layers,
        &insulation(),
        TargetKind::RateMagnitude,
        100.0,
    )
    .unwrap();
    assert!(optimum.analysis.rate_w < 0.0);
    near(optimum.analysis.rate_w.abs(), 100.0);
}

#[test]
fn handles_met_targets_impossible_targets_and_capacity() {
    let project = decode(REGRESSION).unwrap();
    for (kind, limit) in [
        (TargetKind::UValue, 0.0),
        (TargetKind::RateMagnitude, 0.0),
        (TargetKind::UValue, f64::MIN_POSITIVE),
        (TargetKind::UValue, f64::NAN),
        (TargetKind::UValue, -1.0),
    ] {
        assert!(
            optimize(
                &project.conditions,
                &project.layers,
                &insulation(),
                kind,
                limit
            )
            .is_err()
        );
    }
    assert!(
        optimize(
            &project.conditions,
            &project.layers,
            &insulation(),
            TargetKind::FluxMagnitude,
            10.0
        )
        .unwrap()
        .added_layer
        .is_none()
    );
    let full = vec![insulation(); MAX_LAYERS];
    assert!(
        optimize(
            &project.conditions,
            &full,
            &insulation(),
            TargetKind::UValue,
            0.001
        )
        .is_err()
    );
    let baseline = analyze(&project.conditions, &project.layers).unwrap();
    let near_limit = baseline.u_value_w_m2k.next_down();
    let tight = optimize(
        &project.conditions,
        &project.layers,
        &insulation(),
        TargetKind::UValue,
        near_limit,
    )
    .unwrap();
    assert!(tight.analysis.u_value_w_m2k <= near_limit);
    near(tight.added_layer.unwrap().thickness_m, 1e-9);
}

#[test]
fn rejects_invalid_physical_parameters() {
    let project = decode(REGRESSION).unwrap();
    for area in [0.0, -2.0, f64::NAN, f64::INFINITY, 1e12] {
        let mut conditions = project.conditions.clone();
        conditions.area_m2 = area;
        assert!(analyze(&conditions, &project.layers).is_err());
    }
    for (thickness, conductivity) in [
        (0.0, 0.1),
        (-0.1, 0.1),
        (0.01, 0.0),
        (f64::INFINITY, 1.0),
        (1.0, f64::NAN),
    ] {
        let layer = Layer {
            thickness_m: thickness,
            conductivity_w_mk: conductivity,
            ..insulation()
        };
        assert!(analyze(&project.conditions, &[layer]).is_err());
    }
    assert!(analyze(&project.conditions, &[]).is_err());
    let mut conditions = project.conditions.clone();
    conditions.outdoor_c = -300.0;
    assert!(analyze(&conditions, &project.layers).is_err());
    conditions.outdoor_c = -10.0;
    conditions.outside_h_w_m2k = Some(0.0);
    assert!(analyze(&conditions, &project.layers).is_err());
}

#[test]
fn extreme_valid_combinations_remain_finite_and_monotonic() {
    let mut project = decode(REGRESSION).unwrap();
    project.conditions.indoor_c = 5000.0;
    project.conditions.outdoor_c = -273.15;
    project.conditions.area_m2 = 1e9;
    project.conditions.inside_h_w_m2k = Some(1e-6);
    project.conditions.outside_h_w_m2k = None;
    let mut layers = vec![
        Layer {
            thickness_m: 100.0,
            conductivity_w_mk: 1e-6,
            ..insulation()
        };
        MAX_LAYERS - 1
    ];
    layers.push(Layer {
        thickness_m: 1e-9,
        conductivity_w_mk: 1e5,
        ..insulation()
    });
    let result = analyze(&project.conditions, &layers).unwrap();
    near(result.resistance_m2k_w, 12_701_000_000.0);
    assert!(result.rate_w.is_finite() && result.rate_w > 0.0);
    assert!(result.interface_c.windows(2).all(|pair| pair[0] >= pair[1]));
    assert_eq!(result.interface_c.last(), Some(&-273.15));
    assert!(
        annual_energy(&result, &project.energy)
            .unwrap()
            .heat_loss_kwh
            .is_finite()
    );
    project.conditions.outside_h_w_m2k = Some(1e7);
    let result = analyze(&project.conditions, &layers).unwrap();
    assert!(*result.interface_c.last().unwrap() >= -273.15);
}

#[test]
fn annual_energy_cost_and_payback_are_dimensionally_consistent() {
    let mut project = decode(REGRESSION).unwrap();
    let analysis = analyze(&project.conditions, &project.layers).unwrap();
    let baseline = annual_energy(&analysis, &project.energy).unwrap();
    near(baseline.heat_loss_kwh, 36.0);
    near(baseline.purchased_heating_kwh, 40.0);
    near(baseline.heating_cost.unwrap(), 8.8);
    let result = optimize(
        &project.conditions,
        &project.layers,
        &insulation(),
        TargetKind::UValue,
        0.25,
    )
    .unwrap();
    let improved = annual_energy(&result.analysis, &project.energy).unwrap();
    near(improved.heat_loss_kwh, 24.3);
    near(improved.heating_cost.unwrap(), 5.94);
    let saved = savings(baseline, improved, Some(28.6)).unwrap();
    near(saved.heat_loss_kwh, 11.7);
    near(saved.heating_cost.unwrap(), 2.86);
    near(saved.payback_years.unwrap(), 10.0);
    assert!(
        savings(improved, baseline, Some(28.6))
            .unwrap()
            .payback_years
            .is_none()
    );
    assert!(savings(baseline, improved, Some(-2.0)).is_err());
    project.energy.price_per_kwh = None;
    assert!(
        annual_energy(&analysis, &project.energy)
            .unwrap()
            .heating_cost
            .is_none()
    );
    project.energy.heating_efficiency = 0.0;
    assert!(annual_energy(&analysis, &project.energy).is_err());
    project.energy.heating_efficiency = 0.9;
    project.energy.operating_hours_per_year = 9000.0;
    assert!(annual_energy(&analysis, &project.energy).is_err());
}

#[test]
fn diminishing_savings_for_equal_thickness_steps() {
    let project = decode(WINTER_WALL).unwrap();
    let rates: Vec<_> = (0..=4)
        .map(|step| {
            let mut layers = project.layers.clone();
            if step > 0 {
                layers.push(Layer {
                    thickness_m: f64::from(step) * 0.05,
                    ..insulation()
                });
            }
            analyze(&project.conditions, &layers).unwrap().rate_w
        })
        .collect();
    let savings: Vec<_> = rates.windows(2).map(|pair| pair[0] - pair[1]).collect();
    assert!(
        savings
            .windows(2)
            .all(|pair| pair[0] > pair[1] && pair[1] > 0.0)
    );
}
