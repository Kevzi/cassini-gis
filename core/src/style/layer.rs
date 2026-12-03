//! Style par défaut des couches vecteur qu'une demande crée (bogue 13, 2026-12-03).
//!
//! Une couche posée par une sélection, un tampon, un décompte par zone… prenait le symbole au
//! hasard de QGIS. Le noyau compose ici, d'après la commande et ses paramètres journalisés, un
//! style lisible, et le passe au geste qui pose la couche dans le champ caché
//! [`crate::registry::LAYER_STYLE_FIELD`] de l'ordre, jamais journalisé et recomposé au rejeu,
//! comme le nom lisible (`crate::layer_name`, bogue 12). Le geste l'applique sans rien décider
//! (AD-5) ; un style que QGIS ne peut appliquer laisse le rendu d'avant, sans erreur. Un
//! `layer.set_style` ultérieur le remplace.
//!
//! Le style s'écrit en [`StyleSpec`], sans en changer la forme (catalogue figé). `graduated`
//! n'a pas d'opacité : l'enveloppe `{"style", "opacity"?}` porte l'opacité de la couche. Les
//! rasters de résultat gardent leur style dicté et journalisé ([`super::result`]).
//!
//! Couleurs : schémas ColorBrewer à 9 classes (licence Apache-2.0, attribution dans `NOTICE`),
//! chacune avec sa classe dans sa source.

use serde_json::{json, Value};

/// Opacité des mesures vectorielles par zone (décompte, somme, statistiques, surface) : des zones
/// qui couvrent souvent toute l'emprise ; la carte doit rester lisible dessous (bogue 16).
pub const MEASURE_OPACITY: f64 = 0.45;
use super::spec::{ColorRamp, GraduatedMethod, StyleSpec};
use super::table::ramp;

/// Champ écrit par le décompte de points par zone (`native:countpointsinpolygon`).
pub const COUNT_FIELD: &str = "NUMPOINTS";
/// Champ de la somme pondérée du même décompte, avec `weight_field` (passe pondérée).
pub const WEIGHT_FIELD: &str = "SUMWEIGHT";
/// Champ écrit par la somme des longueurs de lignes par zone (`native:sumlinelengths`).
pub const LENGTH_FIELD: &str = "length_m";
/// Champ de la moyenne écrit par les statistiques zonales (`native:zonalstatisticsfb`, préfixe `_`).
pub const ZONAL_MEAN_FIELD: &str = "_mean";
/// Champs de surface d'`analysis.area`, par unité.
pub const AREA_FIELDS: [(&str, &str); 2] = [("m2", "area_m2"), ("ha", "area_ha")];

/// Une couleur dictée et sa source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerColor {
    pub hex: &'static str,
    pub source: &'static str,
}

const YL_OR_RD: &str =
    "ColorBrewer 2.0, schéma séquentiel YlOrRd à 9 classes, https://colorbrewer2.org, licence Apache-2.0";
const BLUES: &str =
    "ColorBrewer 2.0, schéma séquentiel Blues à 9 classes, https://colorbrewer2.org, licence Apache-2.0";
const PURPLES: &str =
    "ColorBrewer 2.0, schéma séquentiel Purples à 9 classes, https://colorbrewer2.org, licence Apache-2.0";
const GREYS: &str =
    "ColorBrewer 2.0, schéma séquentiel Greys à 9 classes, https://colorbrewer2.org, licence Apache-2.0";

/// Contour d'une sélection, sans remplissage (la carte reste visible dedans) : rouge sombre,
/// 8e classe de YlOrRd.
pub const SELECTION_STROKE: LayerColor = LayerColor {
    hex: "#bd0026",
    source: YL_OR_RD,
};
/// Remplissage des points : orange vif, 5e classe de YlOrRd.
pub const POINT_FILL: LayerColor = LayerColor {
    hex: "#fd8d3c",
    source: YL_OR_RD,
};
/// Contour d'une zone : bleu, 8e classe de Blues.
pub const ZONE_STROKE: LayerColor = LayerColor {
    hex: "#08519c",
    source: BLUES,
};
/// Voile d'une zone : bleu léger, 4e classe de Blues.
pub const ZONE_FILL: LayerColor = LayerColor {
    hex: "#9ecae1",
    source: BLUES,
};
/// Trait d'une ligne créée : violet, 8e classe de Purples, absent du fond de carte.
pub const LINE_STROKE: LayerColor = LayerColor {
    hex: "#54278f",
    source: PURPLES,
};
/// Cerne des points : noir, 9e classe de Greys.
pub const POINT_STROKE: LayerColor = LayerColor {
    hex: "#000000",
    source: GREYS,
};
/// Contour fin des zones d'un dégradé : gris, 6e classe de Greys.
pub const MEASURE_STROKE: LayerColor = LayerColor {
    hex: "#737373",
    source: GREYS,
};

/// Toutes les couleurs dictées ici.
pub const COLORS: [LayerColor; 7] = [
    SELECTION_STROKE,
    POINT_FILL,
    ZONE_STROKE,
    ZONE_FILL,
    LINE_STROKE,
    POINT_STROKE,
    MEASURE_STROKE,
];

/// Opacité d'une zone : un voile, la carte reste lisible dessous.
pub const ZONE_OPACITY: f64 = 0.5;
/// Nombre de classes d'un dégradé de mesure, calculées par QGIS (Jenks).
pub const MEASURE_CLASSES: u32 = 5;

/// Épaisseurs, en millimètres de carte.
mod width {
    pub const SELECTION: f64 = 0.8;
    pub const ZONE: f64 = 0.6;
    pub const LINE: f64 = 0.8;
    pub const POINT: f64 = 0.3;
    pub const MEASURE: f64 = 0.1;
}

/// Les sortes de style par défaut, une par ligne de la matrice du bogue 13.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// Mise en évidence d'entités retenues.
    Selection,
    /// Zone calculée, en voile.
    Zone,
    /// Dégradé sur un champ de mesure.
    Measure,
    /// Ligne calculée.
    Line,
    /// Points calculés.
    Points,
}

/// La sorte de style par défaut de la couche que pose la commande `id` ; `None` : rendu d'avant.
pub fn kind_of(id: &str) -> Option<LayerKind> {
    Some(match id {
        "analysis.select_by_attribute" | "analysis.intersect" | "analysis.nearest" => {
            LayerKind::Selection
        }
        "analysis.buffer" | "analysis.isochrone" | "analysis.difference" | "analysis.dissolve" => {
            LayerKind::Zone
        }
        "analysis.count_points_in_polygon"
        | "analysis.sum_line_lengths"
        | "raster.zonal_statistics"
        | "analysis.area" => LayerKind::Measure,
        "network.shortest_path"
        | "terrain.least_cost_path"
        | "raster.contour"
        | "network.prepare" => LayerKind::Line,
        "terrain.peaks" => LayerKind::Points,
        _ => return None,
    })
}

/// Le champ de mesure que la commande `id` écrit, d'après ses paramètres.
fn measure_field(id: &str, params: &Value) -> Option<&'static str> {
    match id {
        "analysis.count_points_in_polygon" => {
            // Avec un champ de poids, la couche porte aussi la somme pondérée : c'est elle la mesure.
            let weighted = params
                .get("weight_field")
                .and_then(Value::as_str)
                .is_some_and(|f| !f.trim().is_empty());
            Some(if weighted { WEIGHT_FIELD } else { COUNT_FIELD })
        }
        "analysis.sum_line_lengths" => Some(LENGTH_FIELD),
        "raster.zonal_statistics" => Some(ZONAL_MEAN_FIELD),
        "analysis.area" => {
            let unit = params.get("unit").and_then(Value::as_str)?;
            AREA_FIELDS
                .iter()
                .find(|(u, _)| *u == unit)
                .map(|(_, field)| *field)
        }
        _ => None,
    }
}

/// Le style par défaut de la couche vecteur que pose la commande `id` (paramètres journalisés
/// `params`) : l'enveloppe `{"style": StyleSpec, "opacity"?: nombre}` du champ caché
/// `layer_style`, ou `None` (aucun style passé, rendu d'avant). Toujours un `StyleSpec` valide.
pub fn default_style(id: &str, params: &Value) -> Option<Value> {
    let single =
        |stroke: LayerColor, fill: Option<LayerColor>, width: f64, opacity| StyleSpec::Single {
            stroke: Some(stroke.hex.to_string()),
            fill: fill.map(|f| f.hex.to_string()),
            width_mm: Some(width),
            opacity,
            max_scale: None,
        };
    let (style, opacity) = match kind_of(id)? {
        LayerKind::Selection => (single(SELECTION_STROKE, None, width::SELECTION, None), None),
        LayerKind::Zone => (
            single(
                ZONE_STROKE,
                Some(ZONE_FILL),
                width::ZONE,
                Some(ZONE_OPACITY),
            ),
            None,
        ),
        LayerKind::Line => (single(LINE_STROKE, None, width::LINE, None), None),
        LayerKind::Points => (
            single(POINT_STROKE, Some(POINT_FILL), width::POINT, None),
            None,
        ),
        LayerKind::Measure => {
            // Dégradé absent de la table : aucun style plutôt qu'une panique en session.
            let colors = ramp("yellow_red")?;
            (
                StyleSpec::Graduated {
                    field: measure_field(id, params)?.to_string(),
                    method: GraduatedMethod::Jenks,
                    class_count: MEASURE_CLASSES,
                    ramp: ColorRamp {
                        from: colors.from.to_string(),
                        to: colors.to.to_string(),
                    },
                    stroke: Some(MEASURE_STROKE.hex.to_string()),
                    width_mm: Some(width::MEASURE),
                    max_scale: None,
                },
                Some(MEASURE_OPACITY),
            )
        }
    };
    debug_assert!(style.validate().is_ok(), "{id}");
    let mut envelope = json!({ "style": style });
    if let Some(opacity) = opacity {
        envelope["opacity"] = json!(opacity);
    }
    Some(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Registry, RunsIn};
    use crate::style::spec::StyleTarget;

    /// Commandes de la matrice du bogue 13, avec des paramètres plausibles, et leur sorte.
    fn matrix() -> Vec<(&'static str, Value, LayerKind)> {
        use LayerKind::*;
        vec![
            (
                "analysis.select_by_attribute",
                json!({"layer_id": "r", "field": "largeur", "operator": "gte", "value": "5.5"}),
                Selection,
            ),
            (
                "analysis.intersect",
                json!({"layer_id": "a", "overlay_layer_id": "b"}),
                Selection,
            ),
            (
                "analysis.nearest",
                json!({"layer_id": "a", "target_layer_id": "b"}),
                Selection,
            ),
            (
                "analysis.buffer",
                json!({"layer_id": "g", "distance": {"value": 5, "unit": "km"}}),
                Zone,
            ),
            (
                "analysis.isochrone",
                json!({"duration": {"value": 10, "unit": "min"}}),
                Zone,
            ),
            (
                "analysis.difference",
                json!({"layer_id": "a", "overlay_layer_id": "b"}),
                Zone,
            ),
            ("analysis.dissolve", json!({"layer_id": "a"}), Zone),
            (
                "analysis.count_points_in_polygon",
                json!({"layer_id": "s", "points_layer_id": "g"}),
                Measure,
            ),
            (
                "analysis.sum_line_lengths",
                json!({"layer_id": "s", "lines_layer_id": "r"}),
                Measure,
            ),
            (
                "raster.zonal_statistics",
                json!({"layer_id": "s", "raster": "out:1.1"}),
                Measure,
            ),
            (
                "analysis.area",
                json!({"layer_id": "s", "unit": "ha"}),
                Measure,
            ),
            ("network.shortest_path", json!({}), Line),
            ("terrain.least_cost_path", json!({}), Line),
            ("raster.contour", json!({}), Line),
            ("network.prepare", json!({"layer_id": "r"}), Line),
            ("terrain.peaks", json!({}), Points),
        ]
    }

    fn parsed(envelope: &Value) -> StyleSpec {
        serde_json::from_value(envelope["style"].clone()).expect("StyleSpec lisible")
    }

    /// Chaque commande de la matrice reçoit un style vecteur valide, de sa sorte, dans une
    /// enveloppe qui n'a que `style` et, au besoin, `opacity`.
    #[test]
    fn every_command_of_the_matrix_gets_a_valid_vector_style_of_its_kind() {
        for (id, params, kind) in matrix() {
            assert_eq!(kind_of(id), Some(kind), "{id}");
            let envelope = default_style(id, &params).unwrap_or_else(|| panic!("{id}"));
            let keys: Vec<&String> = envelope.as_object().unwrap().keys().collect();
            assert!(
                keys.iter().all(|k| *k == "style" || *k == "opacity"),
                "{id}"
            );
            let style = parsed(&envelope);
            style
                .validate()
                .unwrap_or_else(|e| panic!("{id} : {}", e.message));
            assert_eq!(style.target(), StyleTarget::Vector, "{id}");
            match (kind, &style) {
                (
                    LayerKind::Measure,
                    StyleSpec::Graduated {
                        method,
                        class_count,
                        ramp,
                        ..
                    },
                ) => {
                    assert_eq!(*method, GraduatedMethod::Jenks);
                    assert_eq!(*class_count, 5);
                    assert_eq!(
                        (ramp.from.as_str(), ramp.to.as_str()),
                        ("#ffffcc", "#800026")
                    );
                    assert_eq!(envelope["opacity"], json!(MEASURE_OPACITY), "{id}");
                }
                (LayerKind::Measure, _) => panic!("{id} : dégradé attendu"),
                (_, StyleSpec::Single { .. }) => assert!(envelope.get("opacity").is_none()),
                _ => panic!("{id} : symbole unique attendu"),
            }
        }
    }

    #[test]
    fn a_selection_is_a_thick_dark_red_outline_that_hides_nothing() {
        let style = parsed(&default_style("analysis.select_by_attribute", &json!({})).unwrap());
        assert_eq!(
            serde_json::to_value(style).unwrap(),
            json!({"kind": "single", "stroke": "#bd0026", "width_mm": 0.8})
        );
    }

    #[test]
    fn a_zone_is_a_light_blue_veil_with_a_blue_outline() {
        let StyleSpec::Single {
            stroke,
            fill,
            opacity,
            ..
        } = parsed(&default_style("analysis.buffer", &json!({})).unwrap())
        else {
            panic!();
        };
        assert_eq!(stroke.as_deref(), Some(ZONE_STROKE.hex));
        assert_eq!(fill.as_deref(), Some(ZONE_FILL.hex));
        assert_eq!(opacity, Some(0.5));
    }

    #[test]
    fn a_line_is_a_coloured_stroke_and_points_are_orange_ringed_in_black() {
        let line = parsed(&default_style("network.shortest_path", &json!({})).unwrap());
        assert_eq!(
            serde_json::to_value(line).unwrap(),
            json!({"kind": "single", "stroke": "#54278f", "width_mm": 0.8})
        );
        let points = parsed(&default_style("terrain.peaks", &json!({})).unwrap());
        assert_eq!(
            serde_json::to_value(points).unwrap(),
            json!({"kind": "single", "stroke": "#000000", "fill": "#fd8d3c", "width_mm": 0.3})
        );
    }

    #[test]
    fn a_measure_grades_the_field_its_command_writes() {
        let field = |id: &str, params: Value| {
            let envelope = default_style(id, &params)?;
            envelope["style"]["field"].as_str().map(str::to_string)
        };
        assert_eq!(
            field("analysis.count_points_in_polygon", json!({})).as_deref(),
            Some("NUMPOINTS")
        );
        // Avec un champ de poids : la somme pondérée ; un champ vide n'en est pas un.
        assert_eq!(
            field(
                "analysis.count_points_in_polygon",
                json!({"weight_field": "voyageurs"})
            )
            .as_deref(),
            Some("SUMWEIGHT")
        );
        assert_eq!(
            field(
                "analysis.count_points_in_polygon",
                json!({"weight_field": " "})
            )
            .as_deref(),
            Some("NUMPOINTS")
        );
        assert_eq!(
            field("analysis.sum_line_lengths", json!({})).as_deref(),
            Some("length_m")
        );
        assert_eq!(
            field("raster.zonal_statistics", json!({})).as_deref(),
            Some("_mean")
        );
        assert_eq!(
            field("analysis.area", json!({"unit": "m2"})).as_deref(),
            Some("area_m2")
        );
        assert_eq!(
            field("analysis.area", json!({"unit": "ha"})).as_deref(),
            Some("area_ha")
        );
        // Une unité inconnue ou absente : aucun style plutôt qu'un champ deviné.
        assert_eq!(
            default_style("analysis.area", &json!({"unit": "km2"})),
            None
        );
        assert_eq!(default_style("analysis.area", &json!({})), None);
    }

    #[test]
    fn other_commands_get_no_style() {
        for id in [
            "data.reproject",
            "raster.polygonize",
            "analysis.join_table",
            "terrain.slope",
            "terrain.viewshed",
            "layer.open_vector",
            "layer.add",
            "inconnue",
        ] {
            assert_eq!(default_style(id, &json!({})), None, "{id}");
        }
    }

    /// Chaque commande stylée pose bien une couche vecteur : une commande déléguée qui écrit une
    /// sortie et rend un `layer_id`, ou une commande du noyau qui écrit un GeoJSON, ouvert par
    /// `layer.open_vector` (même condition que le nom lisible, `journal::compose_inputs`).
    #[test]
    fn every_styled_command_places_a_vector_layer() {
        let registry = Registry::standard();
        for (id, _, _) in matrix() {
            let spec = registry.spec(id).unwrap_or_else(|| panic!("{id} absente"));
            assert!(!spec.output_params.is_empty() && !spec.output_none, "{id}");
            let places = match spec.runs_in {
                Some(RunsIn::Qgis) => spec
                    .output_schema
                    .get("properties")
                    .is_some_and(|p| p.get("layer_id").is_some()),
                _ => crate::geojson::VECTOR_EXTENSIONS.contains(&spec.output_ext.as_str()),
            };
            assert!(places, "{id} ne pose pas de couche vecteur");
        }
    }

    /// Les champs de mesure sont ceux qu'écrit l'extension : `fixtures/result-fields.json`, lu
    /// aussi par `qgis-plugin/tests/test_analysis.py`, les garde égaux des deux côtés.
    #[test]
    fn the_measure_fields_agree_with_the_extension() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../fixtures/result-fields.json"
        );
        let text = std::fs::read_to_string(path).expect("fixtures/result-fields.json");
        let shared: Value = serde_json::from_str(&text).unwrap();
        let fields = &shared["fields"];
        assert_eq!(fields["count_points_in_polygon"], COUNT_FIELD);
        assert_eq!(fields["count_points_in_polygon_weighted"], WEIGHT_FIELD);
        assert_eq!(fields["sum_line_lengths"], LENGTH_FIELD);
        assert_eq!(fields["zonal_statistics_mean"], ZONAL_MEAN_FIELD);
        for (unit, field) in AREA_FIELDS {
            assert_eq!(fields["area"][unit], field, "{unit}");
        }
        assert_eq!(fields["area"].as_object().unwrap().len(), AREA_FIELDS.len());
    }

    /// Le contrat d'enveloppe avec l'extension : `fixtures/default-styles.json`, une entrée par
    /// sorte, que `qgis-plugin/tests/test_style_gestures.py` fait lire et appliquer par
    /// `normalize_default_style` et `apply_default_style`. Chaque enveloppe y est exactement celle
    /// que compose `default_style`.
    #[test]
    fn the_shared_default_styles_are_those_composed_here() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../fixtures/default-styles.json"
        );
        let text = std::fs::read_to_string(path).expect("fixtures/default-styles.json");
        let shared: Value = serde_json::from_str(&text).unwrap();
        let cases = shared["cases"].as_array().unwrap();
        let mut kinds = Vec::new();
        for case in cases {
            let id = case["id"].as_str().unwrap();
            assert_eq!(
                default_style(id, &case["params"]).as_ref(),
                Some(&case["envelope"]),
                "{id}"
            );
            kinds.push(kind_of(id).unwrap());
        }
        for (_, _, kind) in matrix() {
            assert!(kinds.contains(&kind), "{kind:?} absente du fichier partagé");
        }
    }

    /// Chaque couleur dictée est sourcée ; celles du dégradé viennent de la table.
    #[test]
    fn every_colour_is_sourced() {
        for color in COLORS {
            assert!(color.source.contains("ColorBrewer"), "{}", color.hex);
        }
        let sourced: Vec<&str> = COLORS
            .iter()
            .map(|c| c.hex)
            .chain(
                super::super::table::RAMPS
                    .iter()
                    .flat_map(|r| [r.from, r.to]),
            )
            .collect();
        for (id, params, _) in matrix() {
            let style = parsed(&default_style(id, &params).unwrap());
            for color in style.colors() {
                assert!(sourced.contains(&color), "{id} : {color}");
            }
        }
    }
}
