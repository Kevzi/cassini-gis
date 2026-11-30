use super::*;
use crate::agent_inventory::model_inventory;
use std::time::{Duration, UNIX_EPOCH};

/// Une couche brute de QGIS, d'identifiant QGIS `<name>_<uuid>` (uuid tiré de `seed`).
fn qgis_layer(name: &str, seed: usize, source: &str, fields: Vec<Value>) -> Value {
    json!({"layer_id": qgis_id(name, seed), "name": name, "source": source,
            "crs": "EPSG:2154", "kind": "vector", "geometry": "MultiPolygon",
            "feature_count": 10, "fields": fields})
}

fn qgis_id(name: &str, seed: usize) -> String {
    format!("{name}_{seed:08x}_1111_2222_3333_444455556666")
}

fn raster(name: &str, seed: usize) -> Value {
    json!({"layer_id": qgis_id(name, seed), "name": name, "source": format!("{name}.tif"),
            "crs": "EPSG:2154", "kind": "raster"})
}

fn text_field(name: &str, values: &[&str]) -> Value {
    json!({"name": name, "type": "String", "values": values})
}

fn real_field(name: &str) -> Value {
    json!({"name": name, "type": "Real"})
}

fn project(layers: Vec<Value>) -> Value {
    json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": layers})
}

/// Réglages qui trient toujours (seuil nul), plafonds et budgets par défaut.
fn always() -> ViewLimits {
    ViewLimits {
        threshold: 0,
        ..ViewLimits::default()
    }
}

fn view(raw: &Value, request: &str, limits: &ViewLimits) -> ModelInventory {
    sorted_view(
        raw,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        request,
        limits,
    )
    .0
}

fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|l| l["name"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// Quelques couches neutres, qu'aucune demande des tests ne désigne.
fn neutral(count: usize) -> Vec<Value> {
    (0..count)
        .map(|k| {
            qgis_layer(
                &format!("objet_{k}"),
                100 + k,
                "fond.gpkg",
                vec![real_field("hauteur")],
            )
        })
        .collect()
}

#[test]
fn under_the_threshold_the_view_is_the_model_inventory_byte_for_byte() {
    let mut layers = neutral(3);
    layers.push(qgis_layer(
        "gare_sncf",
        1,
        "gares.gpkg",
        vec![text_field("nature", &["Gare"])],
    ));
    let raw = project(layers);
    let files: Vec<WorkFile> = Vec::new();
    let expected = model_inventory(
        &raw,
        &files,
        &HashSet::new(),
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    let got = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "les gares",
        &ViewLimits::default(),
    );
    assert_eq!(
        got.0.inventory.to_string(),
        expected.0.inventory.to_string()
    );
    assert_eq!(got, expected);
}

#[test]
fn a_plural_word_finds_the_layer_by_its_name() {
    let mut layers = neutral(3);
    layers.push(qgis_layer("gare_sncf", 1, "fer.gpkg", vec![]));
    let out = view(&project(layers), "Trouve les gares", &always());
    assert_eq!(names(&out.inventory["layers"]), ["gare_sncf"]);
    // Les quatre couches de l'utilisateur en tête de l'index : l'ancrage du cache.
    assert_eq!(out.user_layers, 4);
    assert_eq!(out.inventory["index"].as_array().map(Vec::len), Some(4));
}

#[test]
fn accents_and_plurals_in_x_are_folded() {
    let layers = vec![
        qgis_layer("Réseau des eaux", 1, "a.gpkg", vec![]),
        qgis_layer("Écoles", 2, "b.gpkg", vec![]),
        qgis_layer("autre", 3, "c.gpkg", vec![]),
    ];
    let out = view(
        &project(layers),
        "le reseau d'eau près des ÉCOLE",
        &always(),
    );
    assert_eq!(
        names(&out.inventory["layers"]),
        ["Réseau des eaux", "Écoles"]
    );
}

#[test]
fn the_id_stem_and_the_file_stem_designate_a_layer_too() {
    let layers = vec![
        json!({"layer_id": qgis_id("troncon_route", 1), "name": "Couche 1",
                "source": "x.gpkg", "kind": "vector", "fields": []}),
        json!({"layer_id": "c2", "name": "Couche 2",
                "source": "C:/data/Communes_74.shp|layername=communes_74", "kind": "vector",
                "fields": []}),
        json!({"layer_id": "c3", "name": "Couche 3", "source": "x.gpkg|layername=troncon",
                "kind": "vector", "fields": []}),
    ];
    let out = view(
        &project(layers.clone()),
        "les routes des communes",
        &always(),
    );
    assert_eq!(names(&out.inventory["layers"]), ["Couche 1", "Couche 2"]);
    // La table `layername=` d'un GeoPackage désigne sa couche, pas le fichier partagé.
    let out = view(&project(layers.clone()), "le troncon", &always());
    assert_eq!(names(&out.inventory["layers"]), ["Couche 1", "Couche 3"]);
    let out = view(&project(layers), "le fichier x", &always());
    assert!(names(&out.inventory["layers"]).is_empty());
}

#[test]
fn a_short_value_designates_only_the_layer_with_that_exact_value() {
    let layers = vec![
        qgis_layer(
            "plu_a",
            1,
            "a.shp",
            vec![text_field("typezone", &["AU", "N"])],
        ),
        qgis_layer(
            "plu_b",
            2,
            "b.shp",
            vec![text_field("typezone", &["N", "U"])],
        ),
        qgis_layer(
            "plu_c",
            3,
            "c.shp",
            vec![text_field("typezone", &["Ua", "u"])],
        ),
    ];
    let out = view(&project(layers), "les zones U", &always());
    assert_eq!(names(&out.inventory["layers"]), ["plu_b"]);
    // Un mot vide de la demande ne désigne pas une valeur courte qui l'égale.
    let layers = vec![
        qgis_layer("plu_d", 4, "d.shp", vec![text_field("particule", &["de"])]),
        qgis_layer("plu_e", 5, "e.shp", vec![text_field("typezone", &["A"])]),
    ];
    let out = view(&project(layers), "les zones de type A", &always());
    assert_eq!(names(&out.inventory["layers"]), ["plu_e"]);
}

#[test]
fn the_threshold_measures_the_user_layers_only() {
    let (raw, files) = with_results();
    let (ordered, users) = stable_order(agent_inventory(&raw), &files);
    let ids = ShortIds::of_inventory(&ordered);
    let all = ids.shorten(results_without_values(ordered, &files));
    let mut user_only = all.clone();
    user_only["layers"] = json!(all["layers"].as_array().unwrap()[..users].to_vec());
    let (small, big) = (json_chars(&user_only), json_chars(&all));
    assert!(small < big);
    let limits = ViewLimits {
        threshold: (small + big) / 2,
        ..ViewLimits::default()
    };
    let got = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "",
        &limits,
    );
    let expected = model_inventory(&raw, &files, &HashSet::new(), limits.budget, limits.low);
    assert_eq!(
        got.0.inventory.to_string(),
        expected.0.inventory.to_string()
    );
    assert!(got.0.inventory.get("index").is_none());
    assert_eq!(got, expected);
}

#[test]
fn a_field_designated_by_a_value_is_kept_in_a_capped_layer() {
    let fields: Vec<Value> = (0..12)
        .map(|k| {
            let values: Vec<String> = (0..8).map(|i| format!("valeur_{k}_{i}")).collect();
            let values: Vec<&str> = values.iter().map(String::as_str).collect();
            let mut f = text_field(&format!("champ_{k}"), &values);
            if k == 11 {
                f = text_field("champ_11", &["Viaduc", "Pont"]);
            }
            f
        })
        .collect();
    let raw = project(vec![qgis_layer("ouvrages", 1, "o.gpkg", fields)]);
    let limits = ViewLimits {
        max_layer_chars: 600,
        ..always()
    };
    let out = view(&raw, "les ouvrages de type viaduc", &limits);
    let layer = &out.inventory["layers"][0];
    assert!(json_chars(layer) <= 600);
    let kept: Vec<&str> = layer["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(kept.contains(&"champ_11"), "{kept:?}");
    assert!(kept.len() < 12);
}

#[test]
fn name_comes_before_field_then_value_and_ties_keep_the_stable_order() {
    let layers = vec![
        qgis_layer(
            "par_valeur",
            1,
            "a.gpkg",
            vec![text_field("t", &["Gare TGV"])],
        ),
        qgis_layer("par_champ", 2, "b.gpkg", vec![real_field("dist_gare")]),
        qgis_layer("gare_b", 3, "c.gpkg", vec![]),
        qgis_layer("gare_a", 4, "d.gpkg", vec![]),
    ];
    let raw = project(layers);
    let request = Request::new("la gare");
    let real = stable_order(agent_inventory(&raw), &[]).0;
    let real = real["layers"].as_array().unwrap().clone();
    let order = detail_order(&real, &[true; 4], &[], &LastPlan::default(), &[], &request);
    assert_eq!(order, [2, 3, 1, 0]);
    // Rendues dans l'ordre stable, quelle que soit la priorité.
    let out = view(&raw, "la gare", &always());
    assert_eq!(
        names(&out.inventory["layers"]),
        ["par_valeur", "par_champ", "gare_b", "gare_a"]
    );
}

#[test]
fn two_close_layers_are_both_detailed() {
    let mut layers = neutral(4);
    layers.insert(1, qgis_layer("gare_sncf", 1, "a.gpkg", vec![]));
    layers.push(qgis_layer("gares_routieres", 2, "b.gpkg", vec![]));
    let out = view(&project(layers), "à moins de 500 m des gares", &always());
    assert_eq!(
        names(&out.inventory["layers"]),
        ["gare_sncf", "gares_routieres"]
    );
}

/// Une couche de 88 champs : 4 textes à valeurs, 20 numériques, 64 textes sans valeurs, mêlés.
fn wide_layer() -> Value {
    let fields: Vec<Value> = (0..88)
        .map(|k| match k % 22 {
            _ if k == 87 => json!({"name": "pente_87", "type": "String"}),
            0 => text_field(&format!("nature_{k}"), &["Autoroute", "Route", "Chemin"]),
            1..=5 => json!({"name": format!("largeur_{k}"), "type": "Integer"}),
            _ => json!({"name": format!("commentaire_{k}"), "type": "String"}),
        })
        .collect();
    qgis_layer("troncon_large", 9, "large.gpkg", fields)
}

#[test]
fn a_wide_layer_keeps_designated_then_valued_fields_under_both_caps() {
    let raw = project(vec![wide_layer(), qgis_layer("autre", 1, "a.gpkg", vec![])]);
    let out = view(&raw, "troncon large, pente", &always());
    let layers = out.inventory["layers"].as_array().unwrap();
    assert_eq!(names(&out.inventory["layers"]), ["troncon_large"]);
    let layer = &layers[0];
    let fields: Vec<&str> = layer["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(fields.len() <= DETAIL_MAX_FIELDS, "{}", fields.len());
    assert!(
        json_chars(layer) <= DETAIL_MAX_CHARS,
        "{}",
        json_chars(layer)
    );
    // Le champ désigné, puis les quatre champs à valeurs, puis des numériques.
    assert!(fields.contains(&"pente_87"));
    for k in [0, 22, 44, 66] {
        assert!(
            fields.contains(&format!("nature_{k}").as_str()),
            "{fields:?}"
        );
    }
    assert!(fields.contains(&"largeur_1"));
    // Rendus dans l'ordre de QGIS.
    let position = |n: &str| n.rsplit('_').next().unwrap().parse::<usize>().unwrap();
    assert!(fields.windows(2).all(|w| position(w[0]) < position(w[1])));
    // Tous les numériques, puis des champs du dernier rang jusqu'au plafond de 30.
    let numeric = fields.iter().filter(|f| f.starts_with("largeur")).count();
    assert_eq!(numeric, 20);
    assert_eq!(fields.len(), DETAIL_MAX_FIELDS);
}

#[test]
fn a_cut_layer_is_listed_in_cut_layers_and_a_whole_one_is_not() {
    let raw = project(vec![
        wide_layer(),
        qgis_layer("petite", 1, "a.gpkg", vec![text_field("nature", &["Gare"])]),
    ]);
    let out = view(&raw, "troncon large, petite", &always());
    let shown = out.inventory["layers"].as_array().unwrap();
    let id_of = |name: &str| {
        shown
            .iter()
            .find(|l| l["name"] == name)
            .unwrap_or_else(|| panic!("{name} détaillée"))["layer_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(out.cut_layers.len(), 1, "{:?}", out.cut_layers);
    assert!(out.cut_layers.contains(&id_of("troncon_large")));
    assert!(!out.cut_layers.contains(&id_of("petite")));
    // Rien de la liste n'est montré au modèle.
    assert!(out.inventory.get("cut_layers").is_none());
}

/// Ticket 5.57b : la sortie réelle de la vue (identifiants courts, `cut_layers`) mène le
/// garde-fou : un champ absent d'une couche entière donne la question, d'une couche coupée
/// laisse le plan.
#[test]
fn the_real_view_drives_the_attribute_guard() {
    use crate::attribute_guard::guard_attributes_with_cuts;
    use crate::plan::{Plan, QuestionSource};
    use crate::registry::Registry;
    let raw = project(vec![
        wide_layer(),
        qgis_layer("petite", 1, "a.gpkg", vec![text_field("nature", &["Gare"])]),
    ]);
    let out = view(&raw, "troncon large, petite", &always());
    assert!(out.inventory.get("index").is_some());
    let id_of = |name: &str| {
        out.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .unwrap()["layer_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let registry = Registry::standard();
    let guard = |layer: String| {
        let plan: Plan = serde_json::from_value(json!({"kind": "calls", "calls": [
                {"command": "analysis.select_by_attribute",
                 "params": {"layer_id": layer, "field": "champ_inexistant",
                            "operator": "eq", "value": "x"}}]}))
        .unwrap();
        assert_eq!(registry.check_plan(&plan), Ok(()));
        let got = guard_attributes_with_cuts(
            &registry,
            plan.clone(),
            &out.inventory,
            Some(&out.cut_layers),
        );
        (plan, got)
    };
    let (_, got) = guard(id_of("petite"));
    assert!(
        matches!(
            got,
            Plan::Question {
                source: QuestionSource::Guard,
                ..
            }
        ),
        "{got:?}"
    );
    let (plan, got) = guard(id_of("troncon_large"));
    assert_eq!(got, plan);
}

#[test]
fn the_character_cap_stops_at_the_first_field_that_does_not_fit() {
    let limits = ViewLimits {
        max_layer_chars: 600,
        ..always()
    };
    let raw = project(vec![wide_layer()]);
    let out = view(&raw, "troncon", &limits);
    let layer = &out.inventory["layers"][0];
    assert!(json_chars(layer) <= 600);
    let fields = layer["fields"].as_array().unwrap();
    assert!(!fields.is_empty() && fields.len() < 30);
}

#[test]
fn the_index_is_the_same_for_two_different_requests() {
    let mut layers = neutral(5);
    layers.push(qgis_layer("gare_sncf", 1, "a.gpkg", vec![]));
    layers.push(qgis_layer(
        "plu",
        2,
        "b.gpkg",
        vec![text_field("typezone", &["U"])],
    ));
    let raw = project(layers);
    let a = view(&raw, "les gares", &always());
    let b = view(&raw, "zones U du plu", &always());
    assert_ne!(a.inventory["layers"], b.inventory["layers"]);
    assert_eq!(
        a.inventory["index"].to_string(),
        b.inventory["index"].to_string()
    );
    // Toutes les couches y figurent, en forme réduite, aux identifiants courts.
    let index = a.inventory["index"].as_array().unwrap();
    assert_eq!(index.len(), 7);
    assert_eq!(
        index[5],
        json!({"layer_id": "gare_sncf_0000", "name": "gare_sncf", "geometry": "MultiPolygon"})
    );
    // `index` vient avant `layers` dans le texte.
    let text = a.inventory.to_string();
    assert!(text.find("\"index\"").unwrap() < text.find("\"layers\"").unwrap());
}

#[test]
fn the_view_is_deterministic() {
    let raw = project(vec![
        wide_layer(),
        qgis_layer("gare_sncf", 1, "a.gpkg", vec![]),
        raster("mnt", 2),
    ]);
    let plan = LastPlan {
        results: HashSet::new(),
        cited: [qgis_id("troncon_large", 9), qgis_id("gare_sncf", 1)]
            .into_iter()
            .collect(),
    };
    let first = sorted_view(&raw, &[], &HashSet::new(), &plan, "gares", &always());
    for _ in 0..20 {
        let again = sorted_view(&raw, &[], &HashSet::new(), &plan, "gares", &always());
        assert_eq!(again.0.inventory.to_string(), first.0.inventory.to_string());
        assert_eq!(again, first);
    }
}

/// Projet à résultats : trois couches de l'utilisateur (PLU, gares, MNT), puis les résultats
/// des étapes 1 à 4, posés par QGIS en tête de légende ; l'étape 4 est du dernier plan.
fn with_results() -> (Value, Vec<WorkFile>) {
    let step = |k: usize| format!("{k}-analysis.buffer.gpkg");
    let mut layers: Vec<Value> = (1..=4)
        .rev()
        .map(|k| {
            qgis_layer(
                &format!("tampon_{k}"),
                10 + k,
                &step(k),
                vec![text_field("nature", &["Gare"])],
            )
        })
        .collect();
    layers.push(qgis_layer(
        "plu",
        1,
        "plu.gpkg",
        vec![text_field("typezone", &["U"])],
    ));
    layers.push(qgis_layer("gare_sncf", 2, "gares.gpkg", vec![]));
    layers.push(raster("mnt", 3));
    let files = (1..=4)
        .map(|k| WorkFile {
            name: step(k),
            modified: UNIX_EPOCH + Duration::from_secs(k as u64),
        })
        .collect();
    (project(layers), files)
}

#[test]
fn the_last_plan_results_and_cited_layers_come_after_the_designated_then_rasters() {
    let (raw, files) = with_results();
    let plan = LastPlan {
        results: ["4-analysis.buffer.gpkg".to_string()].into_iter().collect(),
        cited: [qgis_id("plu", 1)].into_iter().collect(),
    };
    let (ordered, _) = stable_order(agent_inventory(&raw), &files);
    let real = results_without_values(ordered, &files)["layers"]
        .as_array()
        .unwrap()
        .clone();
    let names_of = |order: Vec<usize>| -> Vec<String> {
        order
            .into_iter()
            .map(|i| real[i]["name"].as_str().unwrap().to_string())
            .collect()
    };
    let order = detail_order(
        &real,
        &[true; 7],
        &files,
        &plan,
        &[],
        &Request::new("gares"),
    );
    assert_eq!(names_of(order), ["gare_sncf", "tampon_4", "plu", "mnt"]);
    // Une couche réclamée par la redemande passe avant toute autre.
    let wanted = [qgis_id("tampon_1", 11)];
    let order = detail_order(
        &real,
        &[true; 7],
        &files,
        &plan,
        &wanted,
        &Request::new("gares"),
    );
    assert_eq!(
        names_of(order),
        ["tampon_1", "gare_sncf", "tampon_4", "plu", "mnt"]
    );

    let (out, ids) = sorted_view(&raw, &files, &HashSet::new(), &plan, "gares", &always());
    // Ordre stable : l'utilisateur d'abord, puis les résultats du plus ancien au plus récent.
    assert_eq!(
        names(&out.inventory["layers"]),
        ["plu", "gare_sncf", "mnt", "tampon_4"]
    );
    assert_eq!(out.user_layers, 3);
    assert_eq!(
        names(&out.inventory["index"]),
        [
            "plu",
            "gare_sncf",
            "mnt",
            "tampon_1",
            "tampon_2",
            "tampon_3",
            "tampon_4"
        ]
    );
    // Le résultat est montré sans valeurs, la couche de l'utilisateur avec.
    let layers = out.inventory["layers"].as_array().unwrap();
    assert!(layers[3]["fields"][0].get("values").is_none());
    assert_eq!(layers[0]["fields"][0]["values"], json!(["U"]));
    // Identifiants courts partout, retraduits par la table.
    for layer in layers
        .iter()
        .chain(out.inventory["index"].as_array().unwrap())
    {
        let id = layer["layer_id"].as_str().unwrap();
        assert!(id.len() < 20, "{id}");
        let mut back = json!(id);
        ids.restore(&mut back);
        assert_ne!(back, json!(id));
    }
    assert!(out.left_out.is_empty());
}

#[test]
fn a_layer_that_does_not_fit_is_skipped_and_the_next_one_tried() {
    let (raw, files) = with_results();
    let plan = LastPlan {
        results: ["4-analysis.buffer.gpkg".to_string()].into_iter().collect(),
        cited: [qgis_id("plu", 1)].into_iter().collect(),
    };
    let full = sorted_view(&raw, &files, &HashSet::new(), &plan, "gares", &always()).0;
    // Budget qui tient la vue sans `plu` : le PLU (3e) ne tient pas, il est sauté ; le MNT
    // (4e), plus court, tient encore.
    let plu = json_chars(&full.inventory["layers"][0]) + 1;
    let limits = ViewLimits {
        sorted_budget: json_chars(&full.inventory) - plu,
        ..always()
    };
    let out = sorted_view(&raw, &files, &HashSet::new(), &plan, "gares", &limits).0;
    assert_eq!(
        names(&out.inventory["layers"]),
        ["gare_sncf", "mnt", "tampon_4"]
    );
    assert!(json_chars(&out.inventory) <= limits.sorted_budget);
    assert_eq!(out.user_layers, 3);
}

#[test]
fn the_sorted_budget_bounds_the_view_and_the_under_threshold_budget_does_not() {
    let (raw, files) = with_results();
    let wide = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "gares plu",
        &always(),
    )
    .0;
    let limits = ViewLimits {
        sorted_budget: json_chars(&wide.inventory) - 1,
        budget: 1_000_000,
        ..always()
    };
    let out = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "gares plu",
        &limits,
    )
    .0;
    assert!(json_chars(&out.inventory) <= limits.sorted_budget);
    assert!(names(&out.inventory["layers"]).len() < names(&wide.inventory["layers"]).len());
}

#[test]
fn a_word_counts_once_and_name_words_come_first() {
    // « bâtiments par commune » : la couche des bâtiments (un mot par son nom) passe avant une
    // couche désignée par deux noms de champ.
    let layers = vec![
        qgis_layer(
            "erp",
            1,
            "a.gpkg",
            vec![
                real_field("insee_commune"),
                real_field("liens_vers_batiment"),
            ],
        ),
        qgis_layer("batiment", 2, "b.gpkg", vec![real_field("hauteur")]),
        qgis_layer("commune", 3, "c.gpkg", vec![real_field("population")]),
        qgis_layer(
            "valeurs",
            4,
            "d.gpkg",
            vec![text_field("t", &["Bâtiment", "Commune"])],
        ),
    ];
    let raw = project(layers);
    let real = stable_order(agent_inventory(&raw), &[]).0;
    let real = real["layers"].as_array().unwrap().clone();
    let request = Request::new("Combien de bâtiments par commune ?");
    let order = detail_order(&real, &[true; 4], &[], &LastPlan::default(), &[], &request);
    // Deux couches à un mot par leur nom ; puis deux mots par champ, puis deux par valeur.
    assert_eq!(order, [1, 2, 0, 3]);
    // Un même mot trouvé par trois champs d'une couche ne compte qu'une fois.
    let one = Request::new("la commune");
    let thrice = qgis_layer(
        "x",
        5,
        "x.gpkg",
        vec![
            real_field("insee_commune"),
            real_field("nom_commune"),
            real_field("code_commune"),
        ],
    );
    let layer = &agent_inventory(&project(vec![thrice]))["layers"][0];
    assert_eq!(
        layer_score(layer, &one),
        Some(Score {
            by_name: 0,
            all: 1,
            by_field: 1
        })
    );
}

#[test]
fn a_sigle_finds_a_longer_word_it_begins() {
    let layers = vec![
        qgis_layer(
            "zone_urba",
            1,
            "z.shp",
            vec![text_field("idurba", &["200066793_PLUI_20260326"])],
        ),
        qgis_layer("pluviometre", 2, "p.shp", vec![text_field("t", &["Pluie"])]),
        qgis_layer("autre", 3, "a.shp", vec![text_field("t", &["plume"])]),
    ];
    let raw = project(layers);
    // « PLU » en capitales trouve « PLUI » (un signe de plus) ; ni « pluviometre » ni
    // « pluie » ni « plume » (deux signes de plus ou davantage).
    let out = view(&raw, "le zonage du PLU", &always());
    assert_eq!(names(&out.inventory["layers"]), ["zone_urba"]);
    // En minuscules, « plu » n'est pas un sigle : rien.
    let out = view(&raw, "le zonage du plu", &always());
    assert!(names(&out.inventory["layers"]).is_empty());
    // Un sigle trouve aussi un mot égal (et, d'un signe de plus, « pluie »), jamais « plume ».
    let out = view(&raw, "les zones du PLUI", &always());
    assert_eq!(
        names(&out.inventory["layers"]),
        ["zone_urba", "pluviometre"]
    );
    // Un mot à moins de deux lettres n'est pas un sigle (« A3 », « 500 »).
    assert!(Request::new("format A3, 500 m, MNT").sigles.contains("mnt"));
    assert_eq!(Request::new("format A3, 500 m, MNT").sigles.len(), 1);
}

#[test]
fn a_wanted_layer_is_detailed_first_even_if_nothing_designates_it() {
    let mut layers = neutral(3);
    layers.push(qgis_layer(
        "zonage",
        7,
        "z.gpkg",
        vec![text_field("typezone", &["U", "N"])],
    ));
    let raw = project(layers);
    let wanted = [qgis_id("zonage", 7)];
    let (out, _) = sorted_view_learned(
        agent_inventory(&raw),
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        "rien ici",
        &wanted,
        &always(),
    );
    assert_eq!(names(&out.inventory["layers"]), ["zonage"]);
    // Sans réclamation, rien n'est détaillé.
    assert!(names(&view(&raw, "rien ici", &always()).inventory["layers"]).is_empty());
}

#[test]
fn the_learned_entry_is_the_raw_entry_after_translation() {
    let (raw, files) = with_results();
    for request in ["gares", "", "le plu"] {
        for limits in [always(), ViewLimits::default()] {
            let a = sorted_view(
                &raw,
                &files,
                &HashSet::new(),
                &LastPlan::default(),
                request,
                &limits,
            );
            let b = sorted_view_learned(
                agent_inventory(&raw),
                &files,
                &HashSet::new(),
                &LastPlan::default(),
                request,
                &[],
                &limits,
            );
            assert_eq!(a, b, "{request:?}");
        }
    }
}

#[test]
fn an_index_too_long_drops_the_oldest_results_by_batches_never_a_user_layer() {
    let (raw, files) = with_results();
    let full = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "",
        &always(),
    )
    .0;
    let index = full.inventory["index"].as_array().unwrap();
    let users: usize = index[..3].iter().map(json_chars).sum::<usize>() + 2 + 2;
    let one = json_chars(&index[3]) + 1;
    // L'index tient l'utilisateur et trois résultats, pas quatre ; le seuil bas, un seul.
    let limits = ViewLimits {
        index_budget: users + 3 * one,
        index_low: users + one,
        ..always()
    };
    let (out, _) = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "les tampons",
        &limits,
    );
    assert_eq!(
        names(&out.inventory["index"]),
        ["plu", "gare_sncf", "mnt", "tampon_4"]
    );
    assert_eq!(
        out.left_out,
        vec![
            json!({"layer_id": qgis_id("tampon_1", 11), "name": "tampon_1"}),
            json!({"layer_id": qgis_id("tampon_2", 12), "name": "tampon_2"}),
            json!({"layer_id": qgis_id("tampon_3", 13), "name": "tampon_3"}),
        ]
    );
    // Une couche sortie de l'index n'est pas détaillée ; le raster l'est.
    assert_eq!(names(&out.inventory["layers"]), ["mnt", "tampon_4"]);
    // Même un index minuscule garde toutes les couches de l'utilisateur.
    let tiny = ViewLimits {
        index_budget: 0,
        index_low: 0,
        ..always()
    };
    let (out, _) = sorted_view(
        &raw,
        &files,
        &HashSet::new(),
        &LastPlan::default(),
        "",
        &tiny,
    );
    assert_eq!(names(&out.inventory["index"]), ["plu", "gare_sncf", "mnt"]);
    assert_eq!(out.left_out.len(), 4);
}

#[test]
fn intermediates_leave_the_index_as_they_leave_the_view() {
    let (raw, files) = with_results();
    let hidden: HashSet<String> = ["2-analysis.buffer.gpkg".to_string()].into_iter().collect();
    let (out, _) = sorted_view(&raw, &files, &hidden, &LastPlan::default(), "", &always());
    assert_eq!(
        names(&out.inventory["index"]),
        [
            "plu",
            "gare_sncf",
            "mnt",
            "tampon_1",
            "tampon_3",
            "tampon_4"
        ]
    );
    assert!(out.left_out.is_empty());
}

// -- gros projet synthétique, de même forme que la BD TOPO 74 + PLUi + MNT --

/// Forme de chaque couche du projet réel de 63 couches, mesurée le 2026-11-10 hors du dépôt
/// (nombres seulement, aucun nom ni valeur réels) : géométrie, champs, dont entiers, dont
/// réels, dont textes à valeurs, et nombre de valeurs de la couche. Les 54 premières sont
/// d'un GeoPackage, les 7 suivantes de fichiers Shapefile, les 2 dernières des MNT.
const SHAPES: [(&str, usize, usize, usize, usize, usize); 63] = [
    ("Point", 20, 1, 0, 2, 12),
    ("MultiPolygon", 19, 0, 2, 9, 27),
    ("MultiPolygon", 11, 0, 0, 7, 44),
    ("MultiPolygon", 20, 0, 1, 4, 4),
    ("MultiPolygon", 28, 2, 7, 6, 39),
    ("Point", 6, 0, 0, 0, 0),
    ("LineString", 14, 0, 2, 5, 10),
    ("MultiPolygon", 12, 0, 0, 4, 16),
    ("MultiPolygon", 17, 0, 2, 8, 26),
    ("MultiPolygon", 10, 0, 0, 6, 16),
    ("MultiPolygon", 26, 2, 0, 5, 17),
    ("MultiPolygon", 14, 1, 0, 3, 22),
    ("LineString", 17, 0, 2, 7, 37),
    ("Point", 18, 0, 3, 7, 37),
    ("MultiPolygon", 17, 0, 2, 7, 26),
    ("MultiLineString", 15, 0, 0, 4, 9),
    ("MultiPolygon", 10, 0, 0, 6, 16),
    ("Point", 19, 0, 1, 7, 16),
    ("Point", 17, 0, 1, 5, 14),
    ("MultiPolygon", 11, 0, 0, 1, 2),
    ("MultiPolygon", 25, 0, 2, 5, 22),
    ("Point", 34, 2, 1, 7, 36),
    ("MultiPolygon", 13, 0, 1, 5, 8),
    ("LineString", 11, 2, 1, 2, 2),
    ("MultiLineString", 13, 0, 0, 4, 10),
    ("LineString", 15, 1, 0, 3, 13),
    ("Point", 16, 0, 1, 3, 10),
    ("LineString", 15, 0, 2, 7, 22),
    ("LineString", 15, 0, 2, 4, 17),
    ("Point", 22, 0, 2, 6, 19),
    ("Point", 7, 0, 0, 0, 0),
    ("MultiPolygon", 15, 0, 1, 6, 28),
    ("MultiPolygon", 14, 0, 2, 5, 8),
    ("MultiPolygon", 22, 0, 2, 4, 15),
    ("Point", 19, 1, 1, 6, 28),
    ("Point", 20, 0, 2, 7, 21),
    ("MultiPolygon", 15, 0, 2, 5, 12),
    ("Point", 14, 0, 3, 4, 15),
    ("MultiPolygon", 9, 0, 0, 5, 5),
    ("MultiPolygon", 20, 0, 8, 6, 20),
    ("MultiLineString", 12, 0, 0, 4, 21),
    ("LineString", 11, 0, 0, 4, 16),
    ("MultiPolygon", 29, 0, 2, 9, 28),
    ("MultiPolygon", 14, 0, 2, 6, 32),
    ("Point", 9, 0, 0, 1, 4),
    ("LineString", 16, 0, 2, 7, 29),
    ("LineString", 86, 5, 8, 22, 104),
    ("LineString", 21, 2, 2, 8, 34),
    ("LineString", 44, 0, 2, 14, 50),
    ("MultiLineString", 9, 0, 0, 5, 16),
    ("MultiLineString", 17, 0, 0, 1, 2),
    ("MultiPolygon", 23, 0, 1, 5, 20),
    ("MultiPolygon", 20, 0, 1, 6, 27),
    ("MultiPolygon", 10, 0, 1, 2, 12),
    ("MultiPolygon", 19, 0, 0, 9, 12),
    ("MultiPolygon", 13, 0, 0, 8, 8),
    ("MultiPolygon", 19, 0, 0, 9, 24),
    ("MultiPolygon", 19, 0, 0, 14, 48),
    ("MultiPolygon", 19, 0, 0, 13, 25),
    ("MultiPolygon", 19, 0, 0, 9, 27),
    ("MultiPolygon", 13, 0, 0, 5, 9),
    ("raster", 0, 0, 0, 0, 0),
    ("raster", 0, 0, 0, 0, 0),
];

/// Taille de l'inventaire complet du projet réel, forme de l'entraînement (2026-11-10).
const REAL_FULL_CHARS: usize = 84_463;

/// Le projet synthétique : noms, champs et valeurs inventés, de longueurs moyennes proches
/// du projet réel (nom de couche ≈ 18 signes, de champ ≈ 16, valeur ≈ 11).
fn big_project() -> Value {
    let layers: Vec<Value> = SHAPES
        .iter()
        .enumerate()
        .map(|(k, &(geometry, count, ints, reals, valued, values))| {
            let name = format!("couche{k:02}_objet_synth");
            let id = format!("{name}_{k:08x}_1111_2222_3333_444455556666");
            if geometry == "raster" {
                return json!({"layer_id": id, "name": name, "source": format!("mnt_{k}.tif"),
                        "crs": "EPSG:2154", "kind": "raster"});
            }
            let source = if k < 54 {
                format!("referentiel_synthetique.gpkg|layername={name}")
            } else {
                format!("plan_local_synth_{k}.shp")
            };
            let fields: Vec<Value> = (0..count)
                .map(|j| {
                    let field = format!("attribut_{j:02}_synth");
                    if j < ints {
                        json!({"name": field, "type": "Integer"})
                    } else if j < ints + reals {
                        json!({"name": field, "type": "Real"})
                    } else if j < ints + reals + valued {
                        let v = j - ints - reals;
                        let n = values / valued + usize::from(v < values % valued);
                        let vals: Vec<String> =
                            (0..n).map(|i| format!("valeur_{i:02}_x")).collect();
                        json!({"name": field, "type": "String", "values": vals})
                    } else {
                        json!({"name": field, "type": "String"})
                    }
                })
                .collect();
            json!({"layer_id": id, "name": name, "source": source, "crs": "EPSG:2154",
                    "kind": "vector", "geometry": geometry, "feature_count": 12345,
                    "fields": fields})
        })
        .collect();
    json!({"project_name": "gros-projet", "project_crs": "EPSG:2154", "layers": layers})
}

#[test]
fn the_synthetic_big_project_has_the_size_of_the_real_one() {
    let raw = big_project();
    let full = ShortIds::of_inventory(&agent_inventory(&raw)).shorten(agent_inventory(&raw));
    let size = json_chars(&full);
    assert!(
        size.abs_diff(REAL_FULL_CHARS) * 10 <= REAL_FULL_CHARS,
        "{size} au lieu de {REAL_FULL_CHARS} à 10 % près"
    );
    // Six fois le budget : sans tri, ni la vue d'aujourd'hui ni le budget n'y peuvent rien.
    let today = model_inventory(
        &raw,
        &[],
        &HashSet::new(),
        INVENTORY_BUDGET_CHARS,
        INVENTORY_LOW_CHARS,
    );
    assert!(json_chars(&today.0.inventory) > 6 * INVENTORY_BUDGET_CHARS);
}

#[test]
fn the_big_project_fits_the_budget_whatever_the_request() {
    let raw = big_project();
    for request in [
        "la couche12 et la couche30",
        "tous les objets synthétiques",
        "attribut_03_synth vaut valeur_01_x",
        "",
    ] {
        let (out, _) = sorted_view(
            &raw,
            &[],
            &HashSet::new(),
            &LastPlan::default(),
            request,
            &ViewLimits::default(),
        );
        let size = json_chars(&out.inventory);
        assert!(size <= SORTED_BUDGET_CHARS, "{request:?} : {size}");
        assert_eq!(out.inventory["index"].as_array().map(Vec::len), Some(63));
        assert!(out.left_out.is_empty());
        // Chaque couche détaillée tient sous les deux plafonds.
        let layers = out.inventory["layers"].as_array().unwrap();
        assert!(!layers.is_empty(), "{request:?}");
        for layer in layers {
            assert!(json_chars(layer) <= DETAIL_MAX_CHARS);
            assert!(layer["fields"].as_array().unwrap().len() <= DETAIL_MAX_FIELDS);
        }
    }
    // La couche de 86 champs désignée est détaillée, plafonnée.
    let (out, _) = sorted_view(
        &raw,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        "la couche46",
        &ViewLimits::default(),
    );
    let wide = &out.inventory["layers"][0];
    assert_eq!(wide["name"], "couche46_objet_synth");
    assert_eq!(wide["layer_id"], "couche46_objet_synth_0000");
    assert!(json_chars(wide) <= DETAIL_MAX_CHARS);
}
