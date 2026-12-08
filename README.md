# Thermos

Thermos is an offline desktop calculator for steady-state heat transfer through layers of a wall, roof or other planar assembly. Enter the assembly from indoors to outdoors, inspect the thermal profile, find a minimum insulation thickness, and compare the resulting energy estimates.

Maintained by [HymanCodes](https://github.com/hymandot).

## Quick start

1. On Windows x86-64, extract the portable archive and run `thermos.exe`. In a GitHub Actions run, download the `thermos-windows-x86_64` artifact and extract the ZIP inside it. On Linux, extract the release archive and run `./thermos`, or build and launch with the commands below. GitHub builds the Linux release on Ubuntu 24.04. The recorded Linux build used Debian 13.
2. Open **Project** and choose **Two-layer reference wall**. The baseline uses 30 °C and 3 °C with both convection coefficients set to 10 W/(m²·K). It should show 2.7 m²·K/W, 0.3704 W/(m²·K), 10 W/m² and 20 W. **Analyze** lists 29 °C, 24 °C and 4 °C at the surfaces and interface.
3. In **Define structure**, adjust the temperatures, area, convection, and layers. Type or drag numeric fields. Click a layer's dropdown to choose a reference material, or type the material name and conductivity. **Up** moves a layer toward the interior. **Down** moves it toward the exterior. Layer thickness is entered in millimetres and saved in metres.
4. Open **Optimize** and choose a maximum U-value, heat flux magnitude or heat transfer magnitude. With the reference wall, a target U-value of 0.25 W/(m²·K) and mineral wool at 0.040 W/(m·K) requires 52 mm of added insulation. **Add to comparison** saves the proposed assembly as an alternative within the project.
5. In **Compare**, edit an alternative or choose **Duplicate baseline** to model a different structure. Enter a total installed cost for simple payback when the energy price and positive heating savings are available. Every alternative shares the baseline's boundary and energy settings.
6. Use **Save** (`Ctrl+S`) or **Project → Save as** for a versioned `.json` file. Use **Export** for CSV or printable HTML. Open the HTML in a browser and use its print command to print or save a PDF. Project and report paths may be typed into the file dialog. Pass a JSON path as the executable's first argument to open it at launch.

When convection is enabled, enter an air-side temperature and a positive film coefficient. With a film disabled, the specified temperature applies directly to the respective solid surface. Positive flux moves from indoors to outdoors. Annual energy assumes that the entered conditions hold for the specified hours. Inward heat gain is reported separately from purchased heating energy. Heating efficiency is a fraction of purchased energy delivered as heat and accepts up to 100%. Cooling system energy and cost are outside the model.

## Build and verification

Thermos uses Rust 1.88.0 and egui. Its CPU rasterizer presents a pixel buffer through softbuffer and winit. The application opens one native window and needs neither a GPU graphics API nor a network connection. Initial builds fetch the locked dependencies. Windows builds require the MSVC Rust toolchain and Visual Studio C++ Build Tools. Linux requires X11 or XWayland and the corresponding X11, XCB, and xkbcommon runtime libraries.

```sh
cargo build --locked --release --bins
cargo run --locked --release --bin thermos
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --release --bin thermos-experiment
python3 scripts/benchmark.py --skip-build
xvfb-run -a python3 scripts/desktop_benchmark.py
```

On Windows, use `py -3 scripts/benchmark.py --skip-build`. The process RSS benchmark uses Linux `/proc`; the compute benchmark and numerical experiment run on both targets. The native Windows CI build statically links the C runtime and packages the executable, examples and notices. A version tag matching `Cargo.toml` publishes the Windows and Linux packages after both CI jobs pass. Release archives are unsigned. The validation record describes the available platform checks.

| Example | What it demonstrates |
| --- | --- |
| `examples/regression-wall.json` | Two solid layers, two convection films and an EPS alternative |
| `examples/winter-retrofit.json` | Masonry wall, two retrofit alternatives and assumed economics |
| `examples/inward-heat-gain.json` | Reversed heat flow, an omitted film and an unset energy price |

## Architecture

[`src/engineering.rs`](src/engineering.rs) computes layer and film resistances, heat flux, and interface temperatures. [`src/optimization.rs`](src/optimization.rs) sizes additional insulation against the selected target. [`src/persistence.rs`](src/persistence.rs) and [`src/reports.rs`](src/reports.rs) manage project JSON and exports. The Rust desktop interface uses egui and winit.

## Files and model scope

Version 1 project JSON wraps `project` and `schema_version`. Each saved project includes the baseline, alternatives, conditions and energy inputs. The CSV is UTF-8 with a BOM and has a long-format layout of scenario, section, item, quantity, value and unit. Blank optional values are preserved. HTML reports are self-contained and include a comparison, layer resistances, profiles and interface tables.

Thermos assumes homogeneous planar layers with constant properties, perfect contact and one-dimensional, steady-state heat flow. Thermal bridges, radiation, moisture, air leakage, transient effects and multidimensional heat transfer are outside its scope. The estimates are unsuitable for certified energy assessments and safety-critical calculations.

See the [technical paper](TECHNICAL_PAPER.md), [material references](MATERIALS.md), [Platform validation](VERIFICATION.md), [MIT license](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.txt).
