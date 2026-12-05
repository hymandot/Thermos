use std::hint::black_box;
use std::path::Path;
use std::time::Instant;
use thermos::engineering::{Layer, MAX_LAYERS, analyze, annual_energy};
use thermos::materials::MATERIALS;
use thermos::optimization::{TargetKind, optimize};
use thermos::persistence::{REGRESSION, WINTER_WALL, decode, load, write_file};
use thermos::reports::{csv, html};

fn experiment() -> Result<(), Box<dyn std::error::Error>> {
    let project = decode(REGRESSION)?;
    let regression = analyze(&project.conditions, &project.layers)?;
    let actual = [
        regression.resistance_m2k_w,
        regression.u_value_w_m2k,
        regression.flux_w_m2,
        regression.rate_w,
        regression.interface_c[0],
        regression.interface_c[1],
        regression.interface_c[2],
    ];
    let expected = [2.7, 1.0 / 2.7, 10.0, 20.0, 29.0, 24.0, 4.0];
    let maximum_error = actual
        .iter()
        .zip(expected)
        .map(|(a, e)| (a - e).abs() / e)
        .fold(0.0, f64::max);
    if maximum_error >= 0.0001 {
        return Err("Analytical regression exceeds 0.01% relative error".into());
    }
    println!(
        "regression R={:.12} U={:.12} flux={:.12} rate={:.12} interfaces={:?} maximum_relative_error={maximum_error:.3e}",
        actual[0], actual[1], actual[2], actual[3], regression.interface_c
    );
    let optimum = optimize(
        &project.conditions,
        &project.layers,
        &MATERIALS[4].layer(0.01),
        TargetKind::UValue,
        0.25,
    )?;
    println!(
        "optimal_added_m={:.12} resulting_u={:.12}",
        optimum.ideal_thickness_m, optimum.analysis.u_value_w_m2k
    );
    let project = decode(WINTER_WALL)?;
    println!("added_mm,signed_rate_w,annual_heat_loss_kwh,step_heat_saved_kwh");
    let mut previous: Option<f64> = None;
    for step in 0..=4 {
        let mut layers = project.layers.clone();
        if step > 0 {
            layers.push(MATERIALS[4].layer(f64::from(step) * 0.05));
        }
        let analysis = analyze(&project.conditions, &layers)?;
        let energy = annual_energy(&analysis, &project.energy)?;
        let saved = previous.map_or_else(String::new, |before| {
            format!("{:.6}", before - energy.heat_loss_kwh)
        });
        println!(
            "{},{:.6},{:.6},{saved}",
            step * 50,
            analysis.rate_w,
            energy.heat_loss_kwh
        );
        previous = Some(energy.heat_loss_kwh);
    }
    Ok(())
}

fn benchmark(iterations: u64) -> Result<(), Box<dyn std::error::Error>> {
    if iterations == 0 {
        return Err("Iterations must be greater than zero".into());
    }
    let project = decode(REGRESSION)?;
    let full = vec![
        Layer {
            name: "Benchmark material".into(),
            thickness_m: 0.002,
            conductivity_w_mk: 0.12,
            reference_id: None
        };
        MAX_LAYERS
    ];
    let insulation = MATERIALS[4].layer(0.01);
    let mut checksum = 0.0;
    for (label, layers) in [
        ("two_layer", project.layers.as_slice()),
        ("128_layer", &full),
    ] {
        for _ in 0..100 {
            black_box(analyze(&project.conditions, layers)?);
        }
        let start = Instant::now();
        for _ in 0..iterations {
            checksum +=
                black_box(analyze(black_box(&project.conditions), black_box(layers))?).flux_w_m2;
        }
        let elapsed = start.elapsed().as_secs_f64();
        println!(
            "{label},iterations={iterations},seconds={elapsed:.6},ns_per_call={:.1}",
            elapsed * 1e9 / iterations as f64
        );
    }
    let start = Instant::now();
    for _ in 0..iterations {
        checksum += black_box(optimize(
            black_box(&project.conditions),
            black_box(&project.layers),
            black_box(&insulation),
            TargetKind::UValue,
            black_box(0.25),
        )?)
        .analysis
        .flux_w_m2;
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "two_layer_optimize,iterations={iterations},seconds={elapsed:.6},ns_per_call={:.1}",
        elapsed * 1e9 / iterations as f64
    );
    println!("checksum={checksum:.6}");
    let peak = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmHWM:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .map(str::to_owned)
        });
    println!("peak_rss_kib={}", peak.as_deref().unwrap_or("unmeasured"));
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => experiment(),
        [command, iterations] if command == "benchmark" => {
            benchmark(iterations.to_string_lossy().parse()?)
        }
        [command, file, csv_path, html_path] if command == "export" => {
            let project = load(Path::new(file))?;
            write_file(Path::new(csv_path), csv(&project)?.as_bytes(), false)?;
            write_file(Path::new(html_path), html(&project)?.as_bytes(), false)?;
            Ok(())
        }
        _ => {
            Err("Usage: thermos-experiment [benchmark ITERATIONS | export PROJECT CSV HTML]".into())
        }
    }
}
