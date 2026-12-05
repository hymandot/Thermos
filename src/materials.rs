use crate::engineering::Layer;

pub struct Material {
    pub id: &'static str,
    pub name: &'static str,
    pub nominal_w_mk: f64,
    pub range_w_mk: (f64, f64),
    pub basis: &'static str,
    pub rgb: [u8; 3],
}

impl Material {
    pub fn layer(&self, thickness_m: f64) -> Layer {
        Layer {
            name: self.name.into(),
            thickness_m,
            conductivity_w_mk: self.nominal_w_mk,
            reference_id: Some(self.id.into()),
        }
    }
}

pub const MATERIALS: &[Material] = &[
    Material {
        id: "gypsum",
        name: "Gypsum board",
        nominal_w_mk: 0.17,
        range_w_mk: (0.16, 0.21),
        basis: "Dry, solid board with facings ignored. ASHRAE Fundamentals.",
        rgb: [237, 177, 108],
    },
    Material {
        id: "brick",
        name: "Clay brick",
        nominal_w_mk: 0.72,
        range_w_mk: (0.45, 0.90),
        basis: "Dry, solid fired brick. ASHRAE Fundamentals.",
        rgb: [202, 117, 93],
    },
    Material {
        id: "concrete",
        name: "Normal-weight concrete",
        nominal_w_mk: 1.65,
        range_w_mk: (1.0, 2.3),
        basis: "Dry, normal-weight aggregate. ASHRAE Fundamentals.",
        rgb: [166, 179, 193],
    },
    Material {
        id: "wood",
        name: "Softwood",
        nominal_w_mk: 0.12,
        range_w_mk: (0.09, 0.18),
        basis: "Across grain, conditioned wood. USDA Wood Handbook.",
        rgb: [220, 159, 97],
    },
    Material {
        id: "mineral-wool",
        name: "Mineral wool",
        nominal_w_mk: 0.040,
        range_w_mk: (0.033, 0.045),
        basis: "Dry, uncompressed batts. DOE Building America and ASHRAE Fundamentals.",
        rgb: [102, 194, 179],
    },
    Material {
        id: "eps",
        name: "Expanded polystyrene",
        nominal_w_mk: 0.036,
        range_w_mk: (0.032, 0.043),
        basis: "Dry, unfaced EPS board. DOE Building America and ASHRAE Fundamentals.",
        rgb: [117, 165, 226],
    },
    Material {
        id: "polyiso",
        name: "Polyisocyanurate",
        nominal_w_mk: 0.026,
        range_w_mk: (0.022, 0.030),
        basis: "Illustrative aged board near room temperature. DOE Building America and ASHRAE Fundamentals.",
        rgb: [174, 151, 221],
    },
];

pub fn reference(id: Option<&str>) -> Option<&'static Material> {
    MATERIALS.iter().find(|material| Some(material.id) == id)
}
