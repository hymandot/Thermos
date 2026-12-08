# Thermos technical paper

## Abstract

Thermos estimates steady-state heat transfer through planar layers, with an optional convection film on each surface. It applies the series thermal resistance model and calculates added insulation thickness analytically. Annual energy and simple payback are conditional on fixed operating inputs. Verification compares software results with analytical solutions and provides no evidence about the accuracy of measurements in an actual building.

## Physical model

Let depth `x` increase from indoors to outdoors. For a homogeneous layer at steady state with constant conductivity `k`, no internal heat generation and uniform section area `A`, Fourier's law gives

```text
q″ = −k dT/dx     [W/m²]
Q̇ = A q″         [W]
```

`q″` is the heat flux per unit area and `Q̇` the total signed rate. Perfect thermal contact requires temperature and flux continuity at each solid interface. With no source term, every layer and enabled film carries the same flux. Integrating across layer `i` of thickness `Lᵢ` yields `T_left − T_right = q″ Lᵢ/kᵢ`. Newton's law of cooling across a boundary film gives the same form with a resistance of `1/h`, where `h` is the convective heat transfer coefficient. When a film is disabled, the corresponding specified temperature is the solid surface temperature.

```text
R″ᵢ = Lᵢ / kᵢ                                      [m²·K/W]
R″total = R″interior + Σ R″ᵢ + R″exterior             [m²·K/W]
U = 1 / R″total                                      [W/(m²·K)]
q″ = (T_indoor − T_outdoor) / R″total                  [W/m²]
Q̇ = A q″                                            [W]
Tⱼ = T_indoor − q″(R″interior + Σ R″ᵢ up to j)        [°C]
```

The total resistance in K/W would be `R″total/A`. Temperature differences entered in °C have the same numerical value in K. The implementation uses double precision and reconstructs interface temperatures from the nearer endpoint in resistance space to reduce cancellation. The plot uses physical depth in the solids and a schematic horizontal width for any film. Identical boundary temperatures yield zero flux and a flat profile. Swapping the endpoint temperatures reverses the sign of the flux.

## Operating energy and economics

The annual model assumes equivalent hours of constant load. It converts the entered hours to seconds, integrates constant power to joules, and divides by 3.6 million to express the result in kWh. Positive transfer contributes to heat loss. Negative transfer contributes to heat gain according to its magnitude. Purchased heating energy is outward heat loss divided by heating efficiency, a dimensionless fraction. Cost multiplies purchased energy (kWh) by energy price (currency/kWh). With common settings, annual cost savings are the baseline cost minus the alternative cost. Simple payback equals installed cost divided by strictly positive annual savings. The calculation excludes maintenance, replacement, discount rates and cooling costs.

## Analytical optimization

The optimizer adds one homogeneous layer with conductivity `k_ins` outside the existing assembly. It assumes area, convection coefficients, temperatures and material properties stay fixed. For a positive maximum limit `b`, the relevant metric has the form `F/R″new`. `F` equals 1 for U-value, `|ΔT|` for flux magnitude and `A|ΔT|` for rate magnitude.

```text
R″new = R″base + L_ins / k_ins
L_ins = max(0, k_ins × (F/b − R″base))
```

When the baseline meets the limit, no layer is added. A zero target with positive `F` requires infinite resistance. A zero flux or rate limit with equal endpoint temperatures is already satisfied. The result is checked against the same solved thermal model. A small floating-point adjustment is applied only when needed to satisfy the limit, and sub-minimum layers are raised to the representable lower thickness limit. Limits beyond the supported maximum thickness return an error. Real product sizes and installation constraints are outside the optimization.

For fixed `F > 0`, `d(F/R″new)/dL = −F/(k_ins × (R″new)²)`. Its magnitude falls as the assembly gets thicker. Annual thermal energy savings therefore diminish for equal subsequent thickness increments at fixed conditions. Financial savings depend additionally on hours, efficiency and cost.

## Numerical domain and validation

| Input | Supported domain | Unit |
| --- | --- | --- |
| Temperatures | −273.15 to 5,000 | °C |
| Area | 10⁻⁹ to 10⁹ | m² |
| Thickness per layer | 10⁻⁹ to 100 | m |
| Conductivity | 10⁻⁶ to 10⁵ | W/(m·K) |
| Enabled convection coefficient | 10⁻⁶ to 10⁷ | W/(m²·K) |
| Layers | 1–128 | count |
| Annual operating hours | 0–8,784 | h |
| Heating efficiency | 10⁻⁶ to 1 | fraction |
| Price and installed cost | 0–10⁹ and 0–10¹² respectively | currency/kWh and currency |

These are computational guardrails. Physical suitability depends on the specific application. Values must be finite. Extremely different adjacent resistances or thicknesses can produce indistinguishable interface temperatures or depths at double precision. Interface temperatures and heat-flow metrics are reported at sensible display precision, with full-precision values in CSV.

## Reproducible experiments

Run `cargo test --locked` to compare calculated values with independent analytical expectations. For nonzero expected values the test harness bounds relative error by 10⁻⁸, below the required 0.01%. For expected zero it uses an absolute tolerance of 10⁻¹². The regression case uses the stated 30 °C and 3 °C boundary temperatures, 2 m² area, layers of 0.1 m / 0.2 W/(m·K) and 0.08 m / 0.04 W/(m·K), and two 10 W/(m²·K) films. Expected resistance is 2.7 m²·K/W, U-value `1/2.7` W/(m²·K), flux 10 W/m², rate 20 W and solid interface temperatures 29 °C, 24 °C and 4 °C. Tests recover the same flux from temperature drops in each solid and film.

Run `cargo run --locked --release --bin thermos-experiment` for the regression error and a reproducible diminishing-savings example. The example holds indoor/outdoor temperatures at 21/−4 °C, area at 40 m² and annual operation at 2,400 h. It adds 0–200 mm of mineral wool (`k = 0.040`) in 50 mm increments to `examples/winter-retrofit.json`. Reported step savings are the difference from the preceding modeled thickness.

Run `python3 scripts/benchmark.py` for repeated release compute timings and Linux process peak RSS. The same workloads use a warmup for thermal solves, consume outputs to prevent dead-code elimination, and include allocations and validation. Run `xvfb-run -a python3 scripts/desktop_benchmark.py` after building the release desktop for X11 window-map time, process idle RSS, peak RSS and sampled CPU usage. Window-map timing begins before spawning the app and ends on the first successful window poll. Both benchmarks are hardware and system-load dependent. See [the Cloud verification record](VERIFICATION.md) for measured results.

## Limitations

The analytical comparisons are mathematical verification. Real-world validation would require independent measurements or a controlled guarded hot plate or hot-box experiment, calibrated instrumentation, a defined uncertainty budget, and characterized materials and boundary coefficients. Thermos does not model contact defects, thermal bridges, radiation, moisture, air leakage, thermal storage, transient weather or multidimensional geometry. Use it for preliminary estimates and comparisons. Its estimates are unsuitable for certification and safety-critical decisions.
