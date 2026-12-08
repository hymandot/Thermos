# Reference material library

Use these defaults for early comparisons when product-specific conductivity is unavailable. The ranges are approximate engineering guidance compiled from the source families below. They describe order-of-magnitude variation among common products and are neither exact reproductions of source tables nor uncertainty intervals. Thermos uses the nominal conductivity until the user enters a different value. All values are in W/(m·K).

| Material | Nominal | Indicative range | Basis |
| --- | ---: | ---: | --- |
| Gypsum board | 0.170 | 0.160–0.210 | Dry, solid board with facings ignored. ASHRAE. |
| Clay brick | 0.720 | 0.450–0.900 | Dry, solid fired brick. Density and porosity vary. ASHRAE. |
| Normal-weight concrete | 1.650 | 1.000–2.300 | Dry, normal-weight aggregate. Excludes lightweight concrete and cavities. ASHRAE. |
| Softwood | 0.120 | 0.090–0.180 | Across the grain and conditioned. Species, density and moisture affect conductivity. USDA. |
| Mineral wool | 0.040 | 0.033–0.045 | Dry, uncompressed batts at room temperature. DOE and ASHRAE. |
| Expanded polystyrene | 0.036 | 0.032–0.043 | Dry, unfaced EPS board, with density-dependent behavior. DOE and ASHRAE. |
| Polyisocyanurate | 0.026 | 0.022–0.030 | Illustrative aged board near room temperature. Cold service temperatures, facing and aging affect real performance. DOE and ASHRAE. |

Where literature gives US R-value per inch, multiply the R-value by 0.176110 to obtain area-specific resistance in m²·K/W for an inch of material. Divide 0.0254 m by that resistance to obtain W/(m·K). An R-3.7/in material therefore has approximately 0.0390 W/(m·K). The library does not automatically vary properties with temperature, density, aging or moisture. Enter a measured or manufacturer-declared value at the pertinent conditions for a particular product. The example cases use hypothetical energy prices and installed costs.

## Sources

- ASHRAE Handbook—Fundamentals, chapter *Heat, Air, and Moisture Control in Building Assemblies—Material Properties*. Category and property reference for building materials and insulations. The handbook may require access. [ASHRAE Handbook](https://www.ashrae.org/technical-resources/ashrae-handbook)
- U.S. Department of Energy, Building America, *Builders Challenge Guide to 40% Whole-House Energy Savings in the Cold and Very Cold Climates*, common insulation materials table. The table gives R-3 to R-4 per inch for EPS, R-5.6 to R-8 for polyiso, and R-3.7 for mineral wool. [DOE Building America](https://www1.eere.energy.gov/buildings/publications/pdfs/building_america/cold_climate_guide_40percent.pdf#page=69)
- USDA Forest Products Laboratory, *Wood Handbook—Wood as an Engineering Material*, FPL-GTR-282 (2021), chapter 4. Discusses conductivity, moisture, specific gravity and grain direction. [USDA Forest Service](https://research.fs.usda.gov/treesearch/62200)
