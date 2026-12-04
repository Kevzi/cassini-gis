//! Ticket 5.48 : les essais réels composent par la vue du noyau (`common::shown_view`). Sous le
//! seuil du tri, c'est, à l'octet près, l'inventaire aux identifiants courts qu'ils lisaient avant,
//! à ceci près que, depuis le bug 18, ses fichiers déclarés (`unloaded_files`) sont choisis pour la
//! demande comme dans `plan.propose`. Au-dessus, la vue est triée par la demande. Sans modèle.

mod common;

use cassini_core::agent_inventory::{declared_data_files, fresh_view, with_unloaded_files};
use cassini_core::file_guard::guard_files;
use cassini_core::plan::{Plan, QuestionSource};
use serde_json::{json, Value};

const INVENTORIES: [&str; 2] = [
    include_str!("../../tests/epreuve-modele-local/inventory.json"),
    include_str!("tenu_a_l_ecart/inventory.json"),
];

#[test]
fn under_the_threshold_the_view_of_the_tests_is_the_shortened_inventory() {
    for text in INVENTORIES {
        let inventory: Value = serde_json::from_str(text).unwrap();
        let (shortened, ids) = common::shown_inventory(&inventory);
        let declared = declared_data_files(&inventory);
        for request in ["Trouve les parcelles à moins de 500 m d'une gare.", ""] {
            let (view, users, view_ids) = common::shown_view(&inventory, request);
            let expected = with_unloaded_files(shortened.clone(), &declared, request);
            assert_eq!(view.to_string(), expected.to_string());
            assert_eq!(view_ids, ids);
            let layers = inventory["layers"].as_array().unwrap().len();
            assert_eq!(users, Some(layers));
        }
    }
}

#[test]
fn a_raw_inventory_of_qgis_is_translated_then_sorted_when_big() {
    let fields: Vec<Value> = (0..12)
        .map(|i| {
            json!({"name": format!("attribut_{i:02}"), "type": "String",
            "values": ["valeur_a", "valeur_b", "valeur_c"]})
        })
        .collect();
    let mut layers: Vec<Value> = (0..30)
        .map(|k| {
            json!({"layer_id": format!("objet_{k:02}_0b8f3a2c_1111_2222_3333_444455556666"),
                "name": format!("objet_{k:02}"), "source": "fond.gpkg", "crs": "EPSG:2154",
                "kind": "vector", "geometry": "MultiPolygon", "feature_count": 3,
                "fields": fields})
        })
        .collect();
    layers.push(
        json!({"layer_id": "gares_83d935aa_ca33_431d_966f_dbbf0fb7ac0f", "name": "gares",
        "source": "gares.gpkg", "crs": "EPSG:2154", "kind": "vector", "geometry": "Point",
        "feature_count": 3, "fields": []}),
    );
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers});
    let (view, users, ids) = common::shown_view(&raw, "les gares");
    assert_eq!(view["index"].as_array().map(Vec::len), Some(31));
    assert_eq!(users, Some(31));
    let detailed: Vec<&str> = view["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert!(detailed.contains(&"gares"), "{detailed:?}");
    // Identifiants courts montrés, retraduits par la table.
    let mut short = view["layers"][0]["layer_id"].clone();
    assert!(short.as_str().unwrap().len() < 20);
    ids.restore(&mut short);
    assert!(short.as_str().unwrap().len() > 36);
}

#[test]
fn the_view_of_a_bar_with_declared_files_is_the_one_of_plan_propose() {
    // Bug 18 : une barre dont les fichiers déclarés ne sont pas dans l'ordre de la demande, et dont
    // l'un est déjà ouvert. Le banc les passe par le même filtre, le même ordre et la même borne que
    // `plan.propose` : sa vue est `fresh_view`, que `Snapshot::view` rend sans journal (test du
    // noyau), et le garde-fou y rend le même plan.
    let mut inventory: Value =
        serde_json::from_str(include_str!("tenu_a_l_ecart/inventory.json")).unwrap();
    inventory["unloaded_files"] = json!([
        {"path": "donnees/espaces_verts.gpkg", "kind": "vector"},
        {"path": "donnees/gares.gpkg", "kind": "vector"},
        {"path": "donnees/pistes_cyclables.shp", "kind": "vector"},
        {"path": "donnees/lidar_mnt_1m.tif", "kind": "raster"},
        {"path": "autres/a.gpkg", "kind": "vector"},
        {"path": "autres/b.gpkg", "kind": "vector"},
        {"path": "limites/cantons.geojson", "kind": "vector"},
    ]);
    let request = "Ouvre les limites des cantons";
    let (view, users, ids) = common::shown_view(&inventory, request);
    // La vue de `plan.propose` sans journal, pour le même inventaire, les mêmes fichiers, la même
    // phrase.
    let learned = common::learned(&inventory);
    let data = declared_data_files(&learned);
    let (product, product_ids) = fresh_view(learned, &data, request);
    assert_eq!(view, product.inventory);
    assert_eq!(users, Some(product.user_layers));
    assert_eq!(ids, product_ids);
    // Le fichier de la demande en tête, le fichier déjà ouvert retiré, cinq au plus.
    assert_eq!(
        view["unloaded_files"],
        json!([
            {"path": "limites/cantons.geojson", "kind": "vector"},
            {"path": "autres/a.gpkg", "kind": "vector"},
            {"path": "autres/b.gpkg", "kind": "vector"},
            {"path": "donnees/espaces_verts.gpkg", "kind": "vector"},
            {"path": "donnees/lidar_mnt_1m.tif", "kind": "raster"},
        ])
    );
    // Le plan noté est le plan gardé : même plan que `plan.propose`.
    let add = |path: &str| -> Plan {
        serde_json::from_value(json!({"kind": "calls", "calls": [
            {"command": "layer.add", "params": {"path": path}}]}))
        .unwrap()
    };
    for path in [
        "limites/cantons.geojson",
        "inconnu.gpkg",
        "donnees/pistes_cyclables.shp",
    ] {
        let bench = common::guarded_restored(Ok(add(path)), &view, request, &ids).unwrap();
        let guarded = guard_files(add(path), &product.inventory, request);
        assert_eq!(bench, guarded, "{path}");
    }
    assert!(matches!(
        common::guarded_restored(Ok(add("inconnu.gpkg")), &view, request, &ids),
        Ok(Plan::Question {
            source: QuestionSource::Guard,
            ..
        })
    ));
}
