use super::*;

fn plu() -> Value {
    json!({
        "layer_id": "plu_1", "name": "Zonage du PLU", "source": "plu.gpkg",
        "crs": "EPSG:2154", "kind": "vector", "geometry": "MultiPolygon",
        "feature_count": 42,
        "fields": [
            {"name": "typezone", "type": "String", "values": ["U", "Nh", "N"]},
            {"name": "surface", "type": "Real"}
        ]
    })
}

#[test]
fn a_vector_layer_takes_the_learned_shape() {
    let raw = json!({"project_name": "projet-test", "project_crs": "EPSG:2154",
            "extent": null, "layers": [plu()]});
    assert_eq!(
        agent_inventory(&raw),
        json!({
            "project": {"name": "projet-test", "epsg": 2154},
            "layers": [{
                "layer_id": "plu_1", "name": "Zonage du PLU", "kind": "vector",
                "geometry": "MultiPolygon", "epsg": 2154, "feature_count": 42,
                "source": "plu.gpkg",
                "fields": [
                    {"name": "typezone", "type": "string", "values": ["N", "Nh", "U"]},
                    {"name": "surface", "type": "number"}
                ]
            }],
            "unloaded_files": []
        })
    );
}

#[test]
fn the_units_of_the_systems_never_reach_the_model() {
    // Lues par le noyau pour choisir un système de calcul (entrée 9.16), jamais montrées.
    let mut layer = plu();
    layer["crs_unit"] = json!("m");
    let with = json!({"project_name": "projet-test", "project_crs": "EPSG:2154",
            "project_crs_unit": "m", "extent": null, "layers": [layer]});
    let without = json!({"project_name": "projet-test", "project_crs": "EPSG:2154",
            "extent": null, "layers": [plu()]});
    assert_eq!(agent_inventory(&with), agent_inventory(&without));
    assert!(!agent_inventory(&with).to_string().contains("unit\""));
}

fn with_lonlat(west: f64, south: f64, east: f64, north: f64) -> Value {
    json!({"project_crs": "EPSG:2154", "layers": [], "extent": {
            "xmin": 0.0, "ymin": 0.0, "xmax": 1.0, "ymax": 1.0, "crs": "EPSG:2154",
            "lonlat": {"west": west, "south": south, "east": east, "north": north,
                "crs": "EPSG:4326"}}})
}

#[test]
fn the_project_utm_zone_comes_from_the_centre_of_the_wgs84_extent() {
    for (raw, code) in [
        (with_lonlat(5.9, 45.7, 6.4, 46.1), 32632),     // Annecy
        (with_lonlat(2.35, 48.68, 2.45, 48.75), 32631), // Villeneuve-le-Roi
        (with_lonlat(-1.8, 47.1, -1.4, 47.3), 32630),   // Nantes
        (with_lonlat(55.2, -21.4, 55.9, -20.8), 32740), // La Réunion, au sud
        (with_lonlat(5.0, 45.0, 7.4, 46.0), 32632),     // à cheval : le centre (6,2° E) décide
    ] {
        assert_eq!(
            agent_inventory(&raw)["project"]["utm_epsg"],
            json!(code),
            "{raw}"
        );
    }
    assert_eq!(
        agent_inventory(&with_lonlat(2.35, 48.68, 2.45, 48.75))["project"],
        json!({"epsg": 2154, "utm_epsg": 32631})
    );
}

#[test]
fn without_a_readable_wgs84_extent_there_is_no_utm_zone() {
    let mut cases = vec![
        json!({"project_crs": "EPSG:2154", "layers": [], "extent": null}),
        json!({"project_crs": "EPSG:2154", "layers": []}),
        json!({"extent": {"xmin": 0.0, "ymin": 0.0, "xmax": 1.0, "ymax": 1.0,
                "crs": "EPSG:2154"}}),
        json!({"extent": {"lonlat": {"west": "6", "south": 45.0, "east": 6.2,
                "north": 46.0}}}),
        json!({"extent": {"lonlat": {"west": 6.0, "south": 45.0, "east": 6.2}}}),
        json!({"extent": {"lonlat": null}}),
        // Sans code, ou dans un autre système : rien n'est lu.
        json!({"extent": {"lonlat": {"west": 5.9, "south": 45.7, "east": 6.4,
                "north": 46.1}}}),
        json!({"extent": {"lonlat": {"west": 5.9, "south": 45.7, "east": 6.4,
                "north": 46.1, "crs": "EPSG:4258"}}}),
    ];
    for (w, s, e, n) in [
        (190.0, 45.0, 195.0, 46.0),       // longitude hors bornes
        (6.0, -95.0, 6.2, 46.0),          // latitude hors bornes
        (6.2, 45.0, 6.0, 46.0),           // ouest après est
        (6.0, 46.0, 6.2, 45.0),           // sud après nord
        (10.0, 85.0, 12.0, 89.0),         // au-delà de 84° N
        (10.0, -89.0, 12.0, -85.0),       // en deçà de 80° S
        (f64::MAX, 45.0, f64::MAX, 46.0), // hors bornes, fini
        (-180.0, -85.0, 180.0, 83.6),     // une couche du monde (Natural Earth)
        (-180.0, -21.0, 180.0, -20.0),    // antiméridien passé : -180 à 180
        (-1.0, 45.0, 11.5, 46.0),         // plus de 12° : trois fuseaux
    ] {
        cases.push(with_lonlat(w, s, e, n));
    }
    for raw in cases {
        assert!(
            agent_inventory(&raw)["project"].get("utm_epsg").is_none(),
            "{raw}"
        );
    }
}

#[test]
fn a_very_varied_text_field_has_no_values() {
    let many: Vec<String> = (0..=MAX_VALUES).map(|i| format!("P{i:04}")).collect();
    let at_cap: Vec<String> = many[..MAX_VALUES].to_vec();
    let raw = json!({"layers": [{"name": "parcelles", "kind": "vector", "fields": [
        {"name": "id_parcelle", "type": "String", "values": many},
        {"name": "section", "type": "String", "values": at_cap},
        {"name": "vide", "type": "String", "values": [null, ""]}
    ]}]});
    let fields = &agent_inventory(&raw)["layers"][0]["fields"];
    assert_eq!(fields[0], json!({"name": "id_parcelle", "type": "string"}));
    assert_eq!(fields[1]["values"].as_array().unwrap().len(), MAX_VALUES);
    assert_eq!(fields[2], json!({"name": "vide", "type": "string"}));
}

#[test]
fn qgis_types_become_the_three_learned_types() {
    for (qgis, learned) in [
        ("Integer", "integer"),
        ("Integer64", "integer"),
        ("Real", "number"),
        ("Double", "number"),
        ("String", "string"),
        ("Date", "string"),
        ("int4", "integer"),
        ("tinyint", "integer"),
        ("mediumint", "integer"),
        ("int16", "integer"),
        ("int32", "integer"),
        ("serial", "integer"),
        ("bigserial", "integer"),
        ("longlong", "integer"),
        ("bpchar", "string"),
        ("citext", "string"),
        ("VARCHAR(80)", "string"),
        ("JSON", "string"),
        ("", "string"),
    ] {
        assert_eq!(field_type(qgis), learned, "{qgis}");
    }
}

#[test]
fn only_text_fields_keep_their_values() {
    let raw = json!({"layers": [{"name": "x", "fields": [
        {"name": "d", "type": "Date", "values": ["2024-01-01"]},
        {"name": "n", "type": "Integer", "values": ["1", "2"]},
        {"name": "t", "type": "text", "values": ["b", "a", "b"]},
        {"name": "p", "type": "bpchar", "values": ["x"]},
        {"name": "c", "type": "citext", "values": ["y"]}
    ]}]});
    let fields = &agent_inventory(&raw)["layers"][0]["fields"];
    assert!(fields[0].get("values").is_none());
    assert!(fields[1].get("values").is_none());
    assert_eq!(fields[2]["values"], json!(["a", "b"]));
    assert_eq!(fields[3]["values"], json!(["x"]));
    assert_eq!(fields[4]["values"], json!(["y"]));
}

#[test]
fn another_kind_of_layer_has_no_kind_key() {
    let raw = json!({"layers": [{"layer_id": "m_1", "name": "Maillage", "crs": "EPSG:2154",
            "kind": "other", "geometry": null, "fields": []}]});
    assert_eq!(
        agent_inventory(&raw)["layers"][0],
        json!({"layer_id": "m_1", "name": "Maillage", "epsg": 2154,
                "geometry": null, "fields": []})
    );
}

#[test]
fn a_non_epsg_crs_has_no_epsg_key() {
    let raw = json!({"project_crs": "IGNF:LAMB93", "layers": [
        {"name": "x", "crs": "IGNF:LAMB93"}, {"name": "y", "crs": "EPSG:abc"}, {"name": "z"}
    ]});
    let out = agent_inventory(&raw);
    assert_eq!(out["project"], json!({}));
    for l in out["layers"].as_array().unwrap() {
        assert!(l.get("epsg").is_none(), "{l}");
    }
    assert_eq!(epsg("epsg:4326"), Some(4326));
}

#[test]
fn a_raster_has_no_geometry_and_no_fields() {
    let raw = json!({"layers": [{"layer_id": "mnt_1", "name": "MNT", "source": "mnt.tif",
            "crs": "EPSG:2154", "kind": "raster", "geometry": null, "fields": []}]});
    assert_eq!(
        agent_inventory(&raw)["layers"][0],
        json!({"layer_id": "mnt_1", "name": "MNT", "source": "mnt.tif", "epsg": 2154,
                "kind": "raster", "geometry": null, "fields": []})
    );
}

#[test]
fn an_older_extension_output_translates_without_new_keys() {
    let raw = json!({"layers": [{"layer_id": "g_1", "name": "Gares", "source": null,
            "crs": "EPSG:2154"}], "project_crs": "EPSG:2154", "extent": null});
    assert_eq!(
        agent_inventory(&raw),
        json!({"project": {"epsg": 2154},
                "layers": [{"layer_id": "g_1", "name": "Gares", "epsg": 2154}],
                "unloaded_files": []})
    );
    assert_eq!(
        agent_inventory(&json!({})),
        json!({"project": {}, "layers": [], "unloaded_files": []})
    );
}

#[test]
fn wkb_names_come_back_to_the_six_learned_geometries() {
    for (wkb, learned) in [
        ("MultiPolygon", Some("MultiPolygon")),
        ("PointZ", Some("Point")),
        ("MultiLineStringZM", Some("MultiLineString")),
        ("LineString25D", Some("LineString")),
        ("MultiSurface", Some("MultiPolygon")),
        ("NoGeometry", None),
        ("Unknown", None),
    ] {
        assert_eq!(geometry(wkb), learned, "{wkb}");
    }
    let raw = json!({"layers": [{"name": "t", "kind": "vector", "geometry": "NoGeometry"}]});
    assert_eq!(agent_inventory(&raw)["layers"][0]["geometry"], Value::Null);
}

// -- budget d'inventaire (ticket 5.18) --

use std::time::{Duration, UNIX_EPOCH};

fn user_layer(id: &str) -> Value {
    json!({"layer_id": id, "name": id, "kind": "vector", "geometry": "MultiPolygon",
            "epsg": 2154, "feature_count": 12, "source": "villeneuve.gpkg",
            "fields": [{"name": "typezone", "type": "string", "values": ["N", "U"]}]})
}

fn result_layer(step: usize) -> Value {
    json!({"layer_id": format!("Intersection_{step}"), "name": "Intersection",
            "kind": "vector", "geometry": "MultiPolygon", "epsg": 2154, "feature_count": 7,
            "source": format!("{step}-analysis.intersect.gpkg"),
            "fields": [{"name": "idu", "type": "string"}, {"name": "surface", "type": "number"}]})
}

fn work_file(step: usize, seconds: u64) -> WorkFile {
    WorkFile {
        name: format!("{step}-analysis.intersect.gpkg"),
        modified: UNIX_EPOCH + Duration::from_secs(seconds),
    }
}

/// Trois couches de l'utilisateur, puis dix résultats (étapes 1 à 10, la 10 la plus
/// récente), mêlés comme QGIS les pose : les nouveaux en tête de légende.
fn session() -> (Value, Vec<WorkFile>) {
    let mut layers = vec![user_layer("plu"), user_layer("gares")];
    layers.extend((1..=10).rev().map(result_layer));
    layers.insert(5, user_layer("parcelles"));
    let inventory = json!({"project": {"name": "p", "epsg": 2154}, "layers": layers,
            "unloaded_files": []});
    let files = (1..=10).map(|k| work_file(k, 1_000 + k as u64)).collect();
    (inventory, files)
}

fn ids(inventory: &Value) -> Vec<String> {
    inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["layer_id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_newest_results_are_decided_by_file_date_then_step_number() {
    let (inventory, mut files) = session();
    // Le fichier de l'étape 2 est réécrit en dernier : il devient le plus récent.
    files[1].modified = UNIX_EPOCH + Duration::from_secs(5_000);
    let (ordered, _) = stable_order(inventory.clone(), &files);
    assert_eq!(ids(&ordered).last().unwrap(), "Intersection_2");
    // À date égale, le numéro d'étape tranche : l'étape 10 est la plus récente, pas « 9-… ».
    let same: Vec<WorkFile> = files
        .into_iter()
        .map(|f| WorkFile {
            modified: UNIX_EPOCH,
            ..f
        })
        .collect();
    let (ordered, _) = stable_order(inventory, &same);
    assert_eq!(ids(&ordered).last().unwrap(), "Intersection_10");
    assert_eq!(step_number("21-analysis.intersect.gpkg"), Some(21));
    assert_eq!(step_number("resultat.gpkg"), None);
    assert!(step_number("resultat.gpkg") < step_number("1-a.gpkg"));
}

#[test]
fn a_work_file_the_layer_does_not_name_does_not_make_it_a_result() {
    let (inventory, _) = session();
    let other = [WorkFile {
        name: "journal.jsonl".to_string(),
        modified: UNIX_EPOCH,
    }];
    assert_eq!(
        within_budget_by_batches(inventory.clone(), &other, 10, 5),
        inventory
    );
}

// -- ordre stable et identifiants courts (ticket 5.19) --

#[test]
fn users_come_first_in_qgis_order_then_results_from_oldest_to_newest() {
    let (inventory, files) = session();
    let (ordered, users) = stable_order(inventory.clone(), &files);
    assert_eq!(users, 3);
    let mut want = vec!["plu".to_string(), "gares".into(), "parcelles".into()];
    want.extend((1..=10).map(|k| format!("Intersection_{k}")));
    assert_eq!(ids(&ordered), want);
    // Seul l'ordre change : mêmes couches à l'octet près, même reste.
    for layer in ordered["layers"].as_array().unwrap() {
        assert!(inventory["layers"].as_array().unwrap().contains(layer));
    }
    assert_eq!(ordered["project"], inventory["project"]);
    // Sans dossier de travail, rien n'est un résultat : l'ordre de QGIS est gardé.
    let (same, all) = stable_order(inventory.clone(), &[]);
    assert_eq!((same, all), (inventory, 13));
    assert_eq!(stable_order(json!({}), &files), (json!({}), 0));
}

#[test]
fn one_more_result_only_adds_a_layer_at_the_end() {
    let (inventory, mut files) = session();
    let (before, _) = stable_order(inventory.clone(), &files);
    // Le plan suivant ajoute l'étape 11, que QGIS pose en tête de légende.
    let mut next = inventory.clone();
    next["layers"]
        .as_array_mut()
        .unwrap()
        .insert(0, result_layer(11));
    files.push(work_file(11, 2_000));
    let (after, users) = stable_order(next, &files);
    assert_eq!(users, 3);
    let before = before["layers"].as_array().unwrap();
    let after = after["layers"].as_array().unwrap();
    assert_eq!(&after[..before.len()], &before[..]);
    assert_eq!(after[before.len()], result_layer(11));
    assert_eq!(after.len(), before.len() + 1);
}

#[test]
fn a_user_layer_added_in_qgis_changes_the_prefix_in_the_middle() {
    let (inventory, files) = session();
    let mut next = inventory.clone();
    next["layers"]
        .as_array_mut()
        .unwrap()
        .insert(0, user_layer("routes"));
    let (after, users) = stable_order(next, &files);
    assert_eq!(users, 4);
    assert_eq!(ids(&after)[..4], ["routes", "plu", "gares", "parcelles"]);
}

const PARCELLES: &str = "parcelles_e9ba733c_8a43_4717_ac73_04344c1b6bb5";
const GARES: &str = "gares_83d935aa_ca33_431d_966f_dbbf0fb7ac0f";
const RESULT: &str = "141_analysis_select_by_attribute_e63fa196_c4d5_4255_9a08_203c73df1f96";

#[test]
fn a_qgis_id_is_shown_with_the_first_four_hex_digits_of_its_uuid() {
    let ids = ShortIds::of([PARCELLES, GARES, RESULT, "plu_1", "Intersection_3"]);
    let mut inventory = json!({"layers": [
            {"layer_id": PARCELLES, "name": "Parcelles"},
            {"layer_id": GARES, "name": "Gares"},
            {"layer_id": RESULT, "name": "141-analysis.select_by_attribute"},
            {"layer_id": "plu_1", "name": "PLU"},
            {"layer_id": "Intersection_3", "name": "Intersection"}
        ], "project": {}});
    inventory = ids.shorten(inventory);
    assert_eq!(
        inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["layer_id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "parcelles_e9ba",
            "gares_83d9",
            "141_analysis_select_by_attribute_e63f",
            "plu_1",
            "Intersection_3"
        ]
    );
    assert_eq!(inventory["layers"][0]["name"], "Parcelles");
    // Formes voisines qui ne sont pas un identifiant QGIS : montrées telles quelles.
    for id in [
        "e9ba733c_8a43_4717_ac73_04344c1b6bb5",
        "_e9ba733c_8a43_4717_ac73_04344c1b6bb5",
        "x_e9ba733c_8a43_4717_ac73_04344c1b6bbz",
        "x_e9ba733c-8a43-4717-ac73-04344c1b6bb5",
        "x_e9ba733c_8a43_4717_ac7_304344c1b6bb5",
        "é",
    ] {
        assert_eq!(qgis_uuid_id(id), None, "{id}");
    }
    assert_eq!(
        qgis_uuid_id("zoné_E9BA733C_8A43_4717_AC73_04344C1B6BB5").map(|p| p.0),
        Some("zoné")
    );
}

#[test]
fn colliding_short_ids_are_lengthened_until_unique_whatever_the_order() {
    let a = "parcelles_e9ba733c_8a43_4717_ac73_04344c1b6bb5";
    let b = "parcelles_e9ba7f00_0000_4717_ac73_04344c1b6bb5";
    let c = "parcelles_e9bb0000_0000_4717_ac73_04344c1b6bb5";
    let ids = ShortIds::of([a, b, c]);
    assert_eq!(ids.short[a], "parcelles_e9ba73");
    assert_eq!(ids.short[b], "parcelles_e9ba7f");
    assert_eq!(ids.short[c], "parcelles_e9bb");
    assert_eq!(ShortIds::of([c, b, a]), ids);
    // Un identifiant montré tel quel qui vaut le court d'un autre : l'autre s'allonge.
    let ids = ShortIds::of(["parcelles_e9ba", a]);
    assert_eq!(ids.short[a], "parcelles_e9ba7");
    assert!(!ids.short.contains_key("parcelles_e9ba"));
    // Deux fois le même identifiant (impossible dans QGIS) : complet, sans boucler.
    let ids = ShortIds::of([a, a]);
    assert!(ids.short.is_empty());
}

#[test]
fn a_plan_is_translated_back_to_the_full_ids_and_unknown_ids_stay() {
    let ids = ShortIds::of([PARCELLES, GARES, "plu_1"]);
    let mut params = json!({"layer_id": "parcelles_e9ba", "overlay_layer_id": "step:1.layer_id",
            "layers": ["gares_83d9", "plu_1", "routes_ab12"], "distance": {"value": 5, "unit": "m"},
            "title": "parcelles_e9ba près des gares"});
    ids.restore(&mut params);
    assert_eq!(
        params,
        json!({"layer_id": PARCELLES, "overlay_layer_id": "step:1.layer_id",
                "layers": [GARES, "plu_1", "routes_ab12"], "distance": {"value": 5, "unit": "m"},
                "title": "parcelles_e9ba près des gares"})
    );
    // Un identifiant complet recopié tel quel reste complet.
    let mut full = json!({"layer_id": PARCELLES});
    ids.restore(&mut full);
    assert_eq!(full, json!({"layer_id": PARCELLES}));
}

#[test]
fn the_model_inventory_is_ordered_shortened_then_bounded() {
    let raw_layer = |id: &str, source: &str| {
        json!({"layer_id": id, "name": id, "source": source, "crs": "EPSG:2154",
                "kind": "vector", "geometry": "MultiPolygon", "feature_count": 3, "fields": []})
    };
    let result_id = |k: u64| format!("{k}_analysis_buffer_e63fa196_c4d5_4255_9a08_20{k:010}");
    let mut layers: Vec<Value> = (1..=3u64)
        .rev()
        .map(|k| raw_layer(&result_id(k), &format!("{k}-analysis.buffer.gpkg")))
        .collect();
    layers.push(raw_layer(PARCELLES, "villeneuve.gpkg"));
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers});
    let files: Vec<WorkFile> = (1..=3u64)
        .map(|k| WorkFile {
            name: format!("{k}-analysis.buffer.gpkg"),
            modified: UNIX_EPOCH + Duration::from_secs(k),
        })
        .collect();
    let (view, table) = model_inventory(
        &raw,
        &files,
        &HashSet::new(),
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert_eq!(view.user_layers, 1);
    assert_eq!(
        ids(&view.inventory),
        [
            "parcelles_e9ba",
            "1_analysis_buffer_e63f",
            "2_analysis_buffer_e63f",
            "3_analysis_buffer_e63f"
        ]
    );
    let mut back = json!(["parcelles_e9ba", "3_analysis_buffer_e63f"]);
    table.restore(&mut back);
    assert_eq!(back, json!([PARCELLES, result_id(3)]));
    // Au-delà du budget, les plus anciens résultats sortent ; les courts ne changent pas.
    let one = {
        let (all, _) = model_inventory(&raw, &files, &HashSet::new(), 0, 0);
        json_chars(&all.inventory) + json_chars(&view.inventory["layers"][3]) + 1
    };
    let (small, same_table) = model_inventory(&raw, &files, &HashSet::new(), one, one);
    assert_eq!(
        ids(&small.inventory),
        ["parcelles_e9ba", "3_analysis_buffer_e63f"]
    );
    assert_eq!(same_table, table);
    assert_eq!(small.user_layers, 1);
}

// -- retrait par paquets (ticket 5.19, décision du 2026-10-29) --

/// La session, rangée dans l'ordre stable, avec les étapes 1 à `last` seulement ; un budget qui
/// tient six résultats et un seuil bas qui en tient trois.
fn batches_up_to(last: usize) -> (Value, Vec<WorkFile>, usize, usize) {
    let mut layers = vec![
        user_layer("plu"),
        user_layer("gares"),
        user_layer("parcelles"),
    ];
    layers.extend((1..=last).map(result_layer));
    let inventory = json!({"project": {"name": "p", "epsg": 2154}, "layers": layers,
            "unloaded_files": []});
    let files = (1..=last).map(|k| work_file(k, 1_000 + k as u64)).collect();
    let users = json!({"project": {"name": "p", "epsg": 2154},
            "layers": [user_layer("plu"), user_layer("gares"), user_layer("parcelles")],
            "unloaded_files": []});
    let per = json_chars(&result_layer(10)) + 1;
    let base = json_chars(&users);
    (
        inventory,
        files,
        base + 6 * per + per / 2,
        base + 3 * per + per / 2,
    )
}

fn results_in(inventory: &Value) -> Vec<String> {
    ids(inventory)
        .into_iter()
        .filter(|id| id.starts_with("Intersection_"))
        .collect()
}

fn steps(range: std::ops::RangeInclusive<usize>) -> Vec<String> {
    range.map(|k| format!("Intersection_{k}")).collect()
}

#[test]
fn under_the_budget_nothing_leaves_by_batches() {
    let (inventory, files, budget, low) = batches_up_to(6);
    assert_eq!(
        within_budget_by_batches(inventory.clone(), &files, budget, low),
        inventory
    );
}

#[test]
fn over_the_budget_the_oldest_results_leave_down_to_the_low_mark() {
    // Sept résultats : le 7ᵉ fait dépasser, la vue retombe à trois (5, 6, 7).
    let (inventory, files, budget, low) = batches_up_to(7);
    let out = within_budget_by_batches(inventory.clone(), &files, budget, low);
    assert_eq!(results_in(&out), steps(5..=7));
    assert!(json_chars(&out) <= low);
    assert_eq!(ids(&out)[..3], ["plu", "gares", "parcelles"]);
    for layer in out["layers"].as_array().unwrap() {
        assert!(inventory["layers"].as_array().unwrap().contains(layer));
    }
}

#[test]
fn after_a_batch_new_results_only_add_to_the_end_until_the_next_overflow() {
    let view = |last: usize| {
        let (inventory, files, budget, low) = batches_up_to(last);
        within_budget_by_batches(inventory, &files, budget, low)
    };
    // De 7 à 10 résultats, la vue garde 5, 6, 7 et ne fait qu'ajouter : chaque vue est le
    // début de la suivante, donc l'invite d'avant reste un préfixe.
    for last in 7..10 {
        let before = view(last)["layers"].as_array().unwrap().clone();
        let after = view(last + 1)["layers"].as_array().unwrap().clone();
        assert_eq!(&after[..before.len()], &before[..], "étape {}", last + 1);
        assert_eq!(after.len(), before.len() + 1);
    }
    assert_eq!(results_in(&view(10)), steps(5..=10));
    // Le 11ᵉ refait dépasser : nouveau paquet, la vue retombe à 9, 10, 11.
    assert_eq!(results_in(&view(11)), steps(9..=11));
    // Déterministe, et indépendant de l'ordre d'entrée (celui de QGIS ici, nouveaux en tête).
    let (mut inventory, files, budget, low) = batches_up_to(10);
    inventory["layers"].as_array_mut().unwrap()[3..].reverse();
    let out = within_budget_by_batches(inventory, &files, budget, low);
    let mut got = results_in(&out);
    got.sort_by_key(|id| id[13..].parse::<u32>().unwrap());
    assert_eq!(got, steps(5..=10));
}

#[test]
fn user_layers_never_leave_by_batches() {
    let (inventory, files, _, _) = batches_up_to(4);
    let out = within_budget_by_batches(inventory, &files, 10, 5);
    assert_eq!(ids(&out), ["plu", "gares", "parcelles"]);
    let (inventory, _, _, _) = batches_up_to(4);
    // Sans dossier de travail, rien n'est un résultat : rien ne sort.
    assert_eq!(
        within_budget_by_batches(inventory.clone(), &[], 10, 5),
        inventory
    );
    assert_eq!(
        within_budget_by_batches(json!({}), &files, 10, 5),
        json!({})
    );
}

#[test]
fn users_over_the_low_mark_still_see_the_newest_result() {
    // Couches de l'utilisateur au-dessus du seuil bas, sous le budget : à chaque dépassement,
    // le résultat qui vient d'entrer reste ; il ne sort que s'il ne tient pas sous le budget.
    let (inventory, files, _, _) = batches_up_to(4);
    let users = json!({"project": {"name": "p", "epsg": 2154},
            "layers": [user_layer("plu"), user_layer("gares"), user_layer("parcelles")],
            "unloaded_files": []});
    let per = json_chars(&result_layer(10)) + 1;
    let low = json_chars(&users) - 1;
    let budget = json_chars(&users) + per + per / 2;
    let out = within_budget_by_batches(inventory.clone(), &files, budget, low);
    assert_eq!(results_in(&out), steps(4..=4));
    assert!(json_chars(&out) <= budget);
    // Un budget qui ne laisse la place à aucun résultat : aucun ne reste.
    let tight = json_chars(&users) + per / 2;
    let out = within_budget_by_batches(inventory, &files, tight, low);
    assert!(results_in(&out).is_empty());
}

#[test]
fn a_question_or_a_reason_quoting_short_ids_gets_the_full_ids() {
    let longer = "parcelles_e9ba7f00_0000_4717_ac73_04344c1b6bb5";
    let ids = ShortIds::of([PARCELLES, longer, GARES]);
    // `parcelles_e9ba73` et `parcelles_e9ba7f` : le plus long d'abord, aucun n'est coupé.
    assert_eq!(
        ids.restore_text("Laquelle : parcelles_e9ba73 ou parcelles_e9ba7f, près de gares_83d9 ?"),
        format!("Laquelle : {PARCELLES} ou {longer}, près de {GARES} ?")
    );
    // Un identifiant complet déjà écrit n'est pas touché ; un texte sans court non plus.
    assert_eq!(ids.restore_text(GARES), GARES);
    assert_eq!(ids.restore_text("Aucune couche."), "Aucune couche.");
}

// -- résultats allégés (ticket 5.22) --

fn raw_layer(id: &str, source: &str) -> Value {
    json!({"layer_id": id, "name": id, "source": source, "crs": "EPSG:2154",
            "kind": "vector", "geometry": "MultiPolygon", "feature_count": 3,
            "fields": [{"name": "typezone", "type": "String", "values": ["U", "N"]},
                {"name": "surface", "type": "Real"}]})
}

/// Le plan de démo exécuté : PLU et gares de l'utilisateur, puis sélection (1), tampon (2) et
/// deux intersections (3, 4), posés par QGIS en tête de légende.
fn demo() -> (Value, Vec<WorkFile>) {
    let steps = [
        "1-analysis.select_by_attribute.gpkg",
        "2-analysis.buffer.gpkg",
        "3-analysis.intersect.gpkg",
        "4-analysis.intersect.gpkg",
    ];
    let mut layers: Vec<Value> = steps
        .iter()
        .enumerate()
        .rev()
        .map(|(i, f)| raw_layer(&format!("r{}", i + 1), f))
        .collect();
    layers.push(raw_layer("plu", "plu.gpkg"));
    layers.push(raw_layer("gares", "gares.gpkg"));
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers});
    let files = steps
        .iter()
        .enumerate()
        .map(|(i, f)| WorkFile {
            name: (*f).to_string(),
            modified: UNIX_EPOCH + Duration::from_secs(10 + i as u64),
        })
        .collect();
    (raw, files)
}

fn set(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn a_chained_plan_shows_only_its_last_result_without_values() {
    let (raw, files) = demo();
    let hidden = set(&[
        "1-analysis.select_by_attribute.gpkg",
        "2-analysis.buffer.gpkg",
        "3-analysis.intersect.gpkg",
    ]);
    let (view, table) = model_inventory(
        &raw,
        &files,
        &hidden,
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert_eq!(ids(&view.inventory), ["plu", "gares", "r4"]);
    assert_eq!(view.user_layers, 2);
    let layers = view.inventory["layers"].as_array().unwrap();
    // L'utilisateur garde ses valeurs ; le résultat a la forme d'un champ trop varié.
    assert_eq!(layers[0]["fields"][0]["values"], json!(["N", "U"]));
    assert_eq!(
        layers[2]["fields"],
        json!([{"name": "typezone", "type": "string"}, {"name": "surface", "type": "number"}])
    );
    // La table est faite sur toutes les couches, cachées comprises.
    assert_eq!(
        table,
        ShortIds::of(["r1", "r2", "r3", "r4", "plu", "gares"])
    );
}

#[test]
fn a_one_step_plan_keeps_its_result_without_values() {
    let (raw, files) = demo();
    let (view, _) = model_inventory(&raw, &files, &HashSet::new(), 100_000, 50_000);
    assert_eq!(
        ids(&view.inventory),
        ["plu", "gares", "r1", "r2", "r3", "r4"]
    );
    for layer in &view.inventory["layers"].as_array().unwrap()[2..] {
        for field in layer["fields"].as_array().unwrap() {
            assert!(field.get("values").is_none(), "{field}");
        }
    }
}

#[test]
fn a_raster_result_is_known_by_the_file_name_of_its_relative_source() {
    // Ticket 4.3 : la source d'un raster est un chemin relatif au projet ; le dernier
    // segment le relie au fichier de travail. Un raster de l'utilisateur n'est jamais retiré.
    let files = [WorkFile {
        name: "1-terrain.slope.tif".to_string(),
        modified: UNIX_EPOCH + Duration::from_secs(5),
    }];
    let inventory = json!({"project": {}, "unloaded_files": [], "layers": [
            {"layer_id": "pente", "kind": "raster", "source": "p.cassini/1-terrain.slope.tif",
             "fields": [{"name": "v", "values": ["a"]}]},
            {"layer_id": "mnt", "kind": "raster", "source": "dem/mnt.tif",
             "fields": [{"name": "v", "values": ["a"]}]}]});
    let (ordered, users) = stable_order(inventory.clone(), &files);
    assert_eq!(users, 1);
    assert_eq!(ids(&ordered), ["mnt", "pente"]);
    let hidden = set(&["1-terrain.slope.tif", "mnt.tif"]);
    assert_eq!(
        ids(&without_intermediates(inventory.clone(), &files, &hidden)),
        ["mnt"]
    );
    let bare = results_without_values(inventory, &files);
    assert!(bare["layers"][0]["fields"][0].get("values").is_none());
    assert_eq!(bare["layers"][1]["fields"][0]["values"], json!(["a"]));
}

#[test]
fn a_user_layer_named_as_intermediate_stays_whole() {
    // `layer.add` puis une étape qui reprend la couche ouverte : elle reste vue, valeurs comprises.
    let (raw, files) = demo();
    let hidden = set(&["plu.gpkg", "2-analysis.buffer.gpkg"]);
    let shaped = stable_order(agent_inventory(&raw), &files).0;
    let out = without_intermediates(shaped.clone(), &files, &hidden);
    assert_eq!(ids(&out), ["plu", "gares", "r1", "r3", "r4"]);
    assert_eq!(out["layers"][0], shaped["layers"][0]);
    // Ensemble vide ou sans dossier de travail : rien ne sort.
    assert_eq!(
        without_intermediates(shaped.clone(), &files, &HashSet::new()),
        shaped
    );
    assert_eq!(without_intermediates(shaped.clone(), &[], &hidden), shaped);
    assert_eq!(results_without_values(shaped.clone(), &[]), shaped);
}

#[test]
fn with_the_same_results_the_view_does_not_change_and_a_new_plan_only_adds() {
    let (raw, mut files) = demo();
    let mut hidden = set(&[
        "1-analysis.select_by_attribute.gpkg",
        "2-analysis.buffer.gpkg",
        "3-analysis.intersect.gpkg",
    ]);
    let view = |raw: &Value, files: &[WorkFile], hidden: &HashSet<String>| {
        model_inventory(
            raw,
            files,
            hidden,
            INVENTORY_BUDGET_CHARS,
            INVENTORY_LOW_CHARS,
        )
        .0
        .inventory
    };
    let before = view(&raw, &files, &hidden);
    assert_eq!(view(&raw, &files, &hidden), before);
    // Un plan de deux étapes chaînées ajoute r5 (consommée) et r6.
    let mut next = raw.clone();
    let layers = next["layers"].as_array_mut().unwrap();
    layers.insert(0, raw_layer("r5", "5-analysis.buffer.gpkg"));
    layers.insert(0, raw_layer("r6", "6-analysis.intersect.gpkg"));
    for (k, name) in [
        (5, "5-analysis.buffer.gpkg"),
        (6, "6-analysis.intersect.gpkg"),
    ] {
        files.push(WorkFile {
            name: name.to_string(),
            modified: UNIX_EPOCH + Duration::from_secs(100 + k),
        });
    }
    hidden.insert("5-analysis.buffer.gpkg".to_string());
    let after = view(&next, &files, &hidden);
    let before = before["layers"].as_array().unwrap();
    let after = after["layers"].as_array().unwrap();
    assert_eq!(&after[..before.len()], &before[..]);
    assert_eq!(ids(&json!({"layers": after})), ["plu", "gares", "r4", "r6"]);
}

#[test]
fn the_lightening_runs_before_the_budget() {
    // Douze résultats à vingt champs texte de dix valeurs : la vue brute dépasse le budget ;
    // huit sont intermédiaires, et les quatre autres, sans valeurs, tiennent tous.
    let fields: Vec<Value> = (0..20)
        .map(|i| {
            let values: Vec<String> = (0..10).map(|v| format!("valeur_{i:02}_{v}")).collect();
            json!({"name": format!("champ_{i:02}"), "type": "String", "values": values})
        })
        .collect();
    let mut layers: Vec<Value> = (1..=12)
        .rev()
        .map(|k| {
            let mut l = raw_layer(&format!("r{k}"), &format!("{k}-analysis.intersect.gpkg"));
            l["fields"] = json!(fields);
            l
        })
        .collect();
    layers.push(raw_layer("plu", "plu.gpkg"));
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers});
    let files: Vec<WorkFile> = (1..=12u64)
        .map(|k| WorkFile {
            name: format!("{k}-analysis.intersect.gpkg"),
            modified: UNIX_EPOCH + Duration::from_secs(k),
        })
        .collect();
    assert!(json_chars(&agent_inventory(&raw)) > INVENTORY_BUDGET_CHARS);
    let hidden: HashSet<String> = [1, 2, 4, 5, 7, 8, 10, 11]
        .iter()
        .map(|k| format!("{k}-analysis.intersect.gpkg"))
        .collect();
    let (view, _) = model_inventory(
        &raw,
        &files,
        &hidden,
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert_eq!(ids(&view.inventory), ["plu", "r3", "r6", "r9", "r12"]);
    assert!(json_chars(&view.inventory) <= INVENTORY_BUDGET_CHARS);
}

// -- couches retirées par le budget, signalées (ticket 5.33) --

/// Douze résultats lourds aux identifiants QGIS (`intersection_<uuid>`, tous nommés
/// « Intersection »), plus le PLU de l'utilisateur.
fn heavy_results() -> (Value, Vec<WorkFile>) {
    let fields: Vec<Value> = (0..20)
        .map(|i| json!({"name": format!("champ_long_numero_{i:02}"), "type": "String"}))
        .collect();
    let uuid = |k: u64| format!("intersection_{k:08x}_aaaa_bbbb_cccc_{k:012x}");
    let mut layers: Vec<Value> = (1..=12u64)
        .rev()
        .map(|k| {
            let mut l = raw_layer(&uuid(k), &format!("{k}-analysis.intersect.gpkg"));
            l["name"] = json!("Intersection");
            l["fields"] = json!(fields);
            l
        })
        .collect();
    layers.push(raw_layer("plu", "plu.gpkg"));
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers});
    let files = (1..=12u64)
        .map(|k| WorkFile {
            name: format!("{k}-analysis.intersect.gpkg"),
            modified: UNIX_EPOCH + Duration::from_secs(k),
        })
        .collect();
    (raw, files)
}

#[test]
fn the_results_left_out_by_the_budget_are_noted_with_their_real_ids() {
    let (raw, files) = heavy_results();
    let (view, table) = model_inventory(&raw, &files, &HashSet::new(), 6_000, 3_000);
    let shown = ids(&view.inventory);
    assert!(shown.len() < 13, "le budget doit retirer : {shown:?}");
    assert!(!view.left_out.is_empty());
    // Vrais identifiants QGIS, du plus ancien au plus récent, et rien de ce qui est vu.
    let expected: Vec<Value> = (1..=12u64)
        .map(|k| format!("intersection_{k:08x}_aaaa_bbbb_cccc_{k:012x}"))
        .filter(|id| !shown.contains(table.short.get(id).unwrap()))
        .map(|id| json!({"layer_id": id, "name": "Intersection"}))
        .collect();
    assert_eq!(view.left_out, expected);
    assert_eq!(view.left_out.len() + shown.len(), 13);
    // Un nom vide ou blanc est remplacé par l'identifiant.
    let mut blank = raw.clone();
    for (layer, name) in blank["layers"].as_array_mut().unwrap()[10..]
        .iter_mut()
        .zip(["", "  "])
    {
        layer["name"] = json!(name);
    }
    let (view, _) = model_inventory(&blank, &files, &HashSet::new(), 6_000, 3_000);
    for k in [1u64, 2] {
        let id = format!("intersection_{k:08x}_aaaa_bbbb_cccc_{k:012x}");
        assert!(
            view.left_out.contains(&json!({"layer_id": id, "name": id})),
            "{:?}",
            view.left_out
        );
    }
    assert_eq!(
        view.left_out[0]["layer_id"],
        "intersection_00000001_aaaa_bbbb_cccc_000000000001"
    );
}

#[test]
fn under_the_budget_nothing_is_left_out_and_intermediates_do_not_count() {
    let (raw, files) = heavy_results();
    let (view, _) = model_inventory(&raw, &files, &HashSet::new(), 100_000, 50_000);
    assert_eq!(ids(&view.inventory).len(), 13);
    assert!(view.left_out.is_empty());
    // Résultats cachés par 5.22, le reste sous le budget : rien n'est signalé.
    let hidden: HashSet<String> = (1..=10u64)
        .map(|k| format!("{k}-analysis.intersect.gpkg"))
        .collect();
    let (view, _) = model_inventory(
        &raw,
        &files,
        &hidden,
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert_eq!(ids(&view.inventory).len(), 3);
    assert!(view.left_out.is_empty());
    // La démo, sous le budget : rien non plus.
    let (raw, files) = demo();
    let (view, _) = model_inventory(
        &raw,
        &files,
        &set(&[
            "1-analysis.select_by_attribute.gpkg",
            "2-analysis.buffer.gpkg",
            "3-analysis.intersect.gpkg",
        ]),
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert!(view.left_out.is_empty());
}

#[test]
fn the_unloaded_files_survive_the_sorted_view_above_the_threshold() {
    // Bug 11 : les fichiers posés à côté du projet restent dans la vue triée d'un gros projet.
    let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": [plu()]});
    let files = [
        DataFile {
            path: "donnees/limites_cantons.gpkg".to_string(),
            kind: "vector",
        },
        DataFile {
            path: "dem/nord.tif".to_string(),
            kind: "raster",
        },
    ];
    let request = "ajoute les limites des cantons";
    let learned = with_unloaded_files(agent_inventory(&raw), &files, request);
    let limits = ViewLimits {
        threshold: 0,
        ..ViewLimits::default()
    };
    let (view, _) = sorted_view_learned(
        learned,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        request,
        &[],
        &limits,
    );
    assert!(view.inventory.get("index").is_some(), "vue triée attendue");
    assert_eq!(
        view.inventory["unloaded_files"],
        json!([
            {"path": "donnees/limites_cantons.gpkg", "kind": "vector"},
            {"path": "dem/nord.tif", "kind": "raster"}
        ])
    );
}

#[test]
fn the_fresh_view_shows_the_declared_files_ranked_by_the_request() {
    // Bug 18 : la vue d'un projet sans journal passe les fichiers par le même filtre, le même
    // ordre et la même borne que `plan.propose`.
    let mut learned = agent_inventory(&json!({"project_name": "p", "project_crs": "EPSG:2154",
        "layers": [plu()]}));
    learned["unloaded_files"] = json!([
        {"path": "a/autre.gpkg", "kind": "vector"},
        {"path": "b/bis.gpkg", "kind": "vector"},
        {"path": "c/cours_eau.gpkg", "kind": "vector"},
        {"path": "d/dem.tif", "kind": "raster"},
        {"path": "e/ecoles.gpkg", "kind": "vector"},
        {"path": "plu.gpkg", "kind": "vector"},
        {"path": "limites/cantons.geojson", "kind": "vector"},
    ]);
    let data = declared_data_files(&learned);
    let request = "Ouvre les limites des cantons";
    let (view, ids) = fresh_view(learned.clone(), &data, request);
    assert_eq!(
        view.inventory["unloaded_files"],
        json!([
            {"path": "limites/cantons.geojson", "kind": "vector"},
            {"path": "a/autre.gpkg", "kind": "vector"},
            {"path": "b/bis.gpkg", "kind": "vector"},
            {"path": "c/cours_eau.gpkg", "kind": "vector"},
            {"path": "d/dem.tif", "kind": "raster"},
        ])
    );
    // Le reste : la vue de `sorted_view_learned` sur l'inventaire aux fichiers choisis.
    let expected = sorted_view_learned(
        with_unloaded_files(learned, &data, request),
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        request,
        &[],
        &ViewLimits::default(),
    );
    assert_eq!((view, ids), expected);
}
