# Thermos

Thermos is an offline desktop calculator for steady-state heat transfer through walls, roofs, and other flat assemblies. Build an assembly layer by layer, inspect the temperature profile, and compare how insulation changes heat loss and estimated heating cost.

[Download for Windows or Linux](https://github.com/hymandot/Thermos/releases/latest) · [Model and equations](TECHNICAL_PAPER.md) · [Verification results](VERIFICATION.md)

## Work through a reference wall

On Windows x86-64, extract `thermos-windows-x86_64.zip` and open `thermos.exe`. On Linux x86-64, extract `thermos-linux-x86_64.tar.gz` and run `./thermos`. The Linux release is built on Ubuntu 24.04.

1. Open **Project → Two-layer reference wall**. With 30 °C indoors and 3 °C outdoors, the example gives a total resistance of 2.7 m²·K/W, a U-value of 0.3704 W/(m²·K), and an outward heat flux of 10 W/m².
2. Use **Define structure** to edit the area, temperatures, and film coefficients. Add layers from indoors to outdoors and enter thickness in millimetres.
3. In **Optimize**, set a maximum U-value of 0.25 W/(m²·K) and choose mineral wool at 0.040 W/(m·K). The reference wall needs 52 mm of added insulation. Use **Add to comparison** to keep the result as an alternative.
4. Open **Compare** to review alternatives under the same conditions. Save a versioned JSON project or export the results to CSV or printable HTML.

| Example | Try it for |
| --- | --- |
| [Reference wall](examples/regression-wall.json) | Surface films, layer resistance, and interface temperatures |
| [Winter retrofit](examples/winter-retrofit.json) | Insulation alternatives and simple payback |
| [Inward heat gain](examples/inward-heat-gain.json) | Reversed heat flow and a disabled convection film |

Pass a project JSON path to the executable to open it at launch.

## What the model assumes

Thermos treats each layer as homogeneous, with constant conductivity and perfect contact with its neighbors. Heat flows in one dimension at steady state. Thermal bridges, radiation, moisture, and air leakage are outside this model. A disabled convection film means the entered temperature applies to the solid surface. Annual estimates assume the entered conditions hold for the selected hours, and inward heat gain is reported separately from purchased heating energy.

## Build and verify

Thermos uses Rust 1.88.0, egui, winit, and a CPU rasterizer that presents through softbuffer. Windows builds need MSVC and Visual Studio C++ Build Tools. Linux desktop runs need X11 or XWayland and compatible X11, XCB, and xkbcommon libraries.

```sh
cargo run --locked --release --bin thermos
cargo test --locked
cargo run --locked --release --bin thermos-experiment
python3 scripts/benchmark.py --skip-build
```

Run `cargo build --locked --release --bins` before using the benchmark with `--skip-build`. Use `xvfb-run -a python3 scripts/desktop_benchmark.py` on Linux to measure an offscreen desktop session.

[`src/engineering.rs`](src/engineering.rs) computes layer and film resistance, heat flux, and interface temperatures. [`src/optimization.rs`](src/optimization.rs) solves for extra insulation. [`src/persistence.rs`](src/persistence.rs) and [`src/reports.rs`](src/reports.rs) handle project files and exports.

[Material data](MATERIALS.md) · [MIT license](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.txt)
