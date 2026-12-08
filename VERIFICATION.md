# Thermos platform validation

## Acceptance criteria

| Criterion | Status | Evidence |
| --- | --- | --- |
| Define, Analyze, Optimize and Compare | Passed on Linux | Interactive desktop exercise showed the baseline profile, analytical results, 52 mm optimization and side-by-side alternative. |
| Conduction, optional convection and conservation | Passed | Analytical tests cover one and multiple layers, independent film switches, interfaces and recovery of the same heat flux through solids and films. |
| Equal and reversed temperatures, invalid inputs and extreme valid inputs | Passed | Automated tests cover zero and negative heat rates, nonfinite and out-of-bounds inputs, capacity limits and monotonic extreme profiles. The live desktop rejected zero surface area and hid the results. |
| Minimum additional thickness for all three target types | Passed | Analytical minimum, slightly thinner assemblies, impossible targets and already-satisfied limits are covered by tests. |
| Annual energy cost, savings and simple payback | Passed | The tests verify a separate 10-year case and omit payback when heating savings are nonpositive. |
| Versioned JSON, CSV and HTML reports | Passed | Round-trip, safe overwrite, invalid file, version and export tests passed. A live Linux session saved and reopened the optimized project and produced CSV and HTML exports. The reference HTML rendered to a three-page A4 PDF in WeasyPrint. |
| English documentation, materials, examples and licensing | Passed | The source contains the README, technical paper, material sources, three example projects, MIT license and dependency notices. |
| Formatting, lint and Linux release build | Passed | `cargo fmt --all -- --check`, strict Clippy and the locked release build succeeded. All 14 integration tests passed. |
| Reproducible experiments and performance measurement | Passed on Linux | Release compute and X11 window benchmarks ran on a hosted Linux instance. Results are below. |
| Portable Windows x86-64 archive | Passed for cross-build and archive verification | The GNU cross-build produced a Windows GUI PE32+ executable. Inspection showed only Windows system DLL imports. The archive was checked against the built executable. |
| Native Windows build and automated tests | Passed | On the maintenance branch, the [Windows CI job](https://github.com/hymandot/Thermos/actions/runs/48117833221) passed the tests and analytical experiment, then built and uploaded a portable x64 package. |
| Desktop runtime and memory on a 4 GB Windows machine | Unverified | The hosted job checks the build and tests. The interactive desktop measurements below are from Linux. |
| Experimental accuracy in a real assembly | Unverified | Verification used analytical solutions and deterministic software experiments. Physical validation would require independent measurements. |

## Specified two-layer case

| Quantity | Expected | Measured |
| --- | ---: | ---: |
| Area-specific resistance (m²·K/W) | 2.7 | 2.7 |
| U-value (W/(m²·K)) | 1/2.7 | 0.370370370370 |
| Signed flux (W/m²) | 10 | 10 |
| Signed heat transfer rate (W) | 20 | 20 |
| Interior surface, layer interface, exterior surface (°C) | 29, 24, 4 | 29, 24, 4 |

The floating-point experiment reported a maximum relative error of `0.000e0` across these seven quantities when compared to the full-precision analytical expectations. The 0.25 W/(m²·K) target with mineral wool at 0.040 W/(m·K) required 52 mm. The tested GUI export recorded 11.7 kWh/year of modeled outward heat savings and 2.86 USD/year of modeled heating cost savings at 1,800 hours, USD 0.22/kWh and 90% efficiency. With 100 USD of hypothetical installed cost, simple payback was 34.97 years.

## Diminishing heat-loss reduction

The winter retrofit example held temperatures, area, convection, annual operating hours and mineral wool conductivity fixed. Each step added 50 mm. The figures below are outputs from the analytical model.

| Added mineral wool (mm) | Outward rate (W) | Annual heat loss (kWh) | Annual heat saved versus previous step (kWh) |
| ---: | ---: | ---: | ---: |
| 0 | 1,918.73 | 4,604.96 | — |
| 50 | 564.60 | 1,355.03 | 3,249.93 |
| 100 | 331.00 | 794.39 | 560.64 |
| 150 | 234.13 | 561.91 | 232.49 |
| 200 | 181.12 | 434.69 | 127.22 |

## Linux performance

Measurements used release binaries compiled with Rust 1.88.0 on Debian 13 x86-64, on a shared AMD EPYC 9V45 host. The compute benchmark ran five trials of 100,000 calls per workload. The Linux desktop measurement ran three 1,180 × 820 Xvfb launches with the pointer outside the window and three seconds of idle sampling per launch.

| Workload | Median | Observed range |
| --- | ---: | ---: |
| Two-layer thermal solve | 90.2 ns | 87.8–180.4 ns |
| 128-layer thermal solve | 3.21 µs | 2.94–3.55 µs |
| Two-layer insulation optimization | 334.6 ns | 312.9–366.1 ns |
| Compute process peak RSS | 1,372 KiB | 1,352–1,388 KiB |
| Desktop window map | 49.8 ms | 14.9–124.4 ms |
| Desktop peak RSS | 15,196 KiB | 15,172–15,196 KiB |
| Desktop sampled idle CPU | 0.00% | 0.00–0.00% |

The Linux executable was 6,094,288 bytes. The Windows executable was 4,533,248 bytes before ZIP compression. Window-map timing includes process creation and polling and ends before confirmation of the first painted frame. The X11 server's memory is outside the desktop process RSS. These performance results are specific to the Cloud environment.
