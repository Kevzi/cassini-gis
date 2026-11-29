use super::*;

/// Le raster de coût d'un plan : la couche `cout` dont `cost` est la `source`, jamais le MNT.
pub(super) fn cited_cost(e: &Example) -> &Value {
    let layer = cited_raster(e, "cost");
    let id = layer["layer_id"].as_str().unwrap();
    assert!(
        theme("cout")
            .slugs
            .iter()
            .any(|s| id.starts_with(&format!("{s}_"))),
        "{id} : {}",
        e.request
    );
    layer
}

/// Les plans d'appels d'une famille de coût : une étape `command`, ses clés exactement
/// `keys`, `cost` source du raster de coût, le plan laissé par le garde-fou ; et ses
/// questions, sans plan. Rend les deux parts.
pub(super) fn cost_examples(
    make: fn(&mut Rng) -> Option<Example>,
    command: &str,
    keys: &[&str],
) -> (Vec<Example>, Vec<Example>) {
    let registry = cassini_core::registry::Registry::standard();
    let (planned, asked): (Vec<Example>, Vec<Example>) = valid(make, 600)
        .into_iter()
        .partition(|e| e.expected["kind"] == "calls");
    for e in &planned {
        assert_eq!(commands(e).last(), Some(&command), "{}", e.request);
        let params = last_params(e).as_object().unwrap();
        let mut got: Vec<&str> = params.keys().map(String::as_str).collect();
        got.sort_unstable();
        let mut want = keys.to_vec();
        want.sort_unstable();
        assert_eq!(got, want, "{}", e.request);
        cited_cost(e);
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    for e in &asked {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        assert!(e.expected.get("calls").is_none());
    }
    assert!(!planned.is_empty() && !asked.is_empty());
    (planned, asked)
}

/// Un point du plan : écrit dans la demande, dans le système du raster de coût ou, recopié
/// tel qu'écrit, dans un autre (11.23 : le noyau le convertit). Rend le rang de son X parmi
/// les nombres de la demande, pour l'ordre.
pub(super) fn cost_point(
    e: &Example,
    point: &Value,
    systems: &mut std::collections::BTreeSet<u64>,
) -> usize {
    systems.insert(point["epsg"].as_u64().unwrap());
    written(e, &point["x"]);
    written(e, &point["y"]);
    let x = point["x"].as_f64().unwrap();
    cassini_core::point::request_numbers(&e.request)
        .iter()
        .position(|n| (n - x).abs() < 1e-9)
        .unwrap()
}

/// Une question de point manquant : X, Y et système.
pub(super) fn asks_for_the_point(q: &str) -> bool {
    let q = q.to_lowercase();
    q.contains('x') && q.contains('y') && q.contains("système")
}

#[test]
fn a_cost_distance_takes_one_to_three_written_sources_of_the_cost_system() {
    let (planned, asked) =
        cost_examples(cout_cumule, "terrain.cost_distance", &["cost", "sources"]);
    let mut counts = std::collections::BTreeSet::new();
    let mut systems = std::collections::BTreeSet::new();
    for e in &planned {
        let sources = params0(e)["sources"].as_array().unwrap();
        counts.insert(sources.len());
        let ranks: Vec<usize> = sources
            .iter()
            .map(|s| cost_point(e, s, &mut systems))
            .collect();
        let distinct: std::collections::BTreeSet<String> =
            sources.iter().map(|s| s["x"].to_string()).collect();
        if distinct.len() == sources.len() {
            assert!(ranks.is_sorted(), "ordre : {}", e.request);
        }
        for s in sources {
            assert!(!s.to_string().contains("step:"), "{}", e.request);
        }
    }
    assert_eq!(counts.into_iter().collect::<Vec<_>>(), [1, 2, 3]);
    // Les trois systèmes des rasters, et le WGS84 d'une source recopiée telle qu'écrite.
    for epsg in [2154, 32631, 32632, 4326] {
        assert!(systems.contains(&epsg), "{epsg} : {systems:?}");
    }
    // Le MNT en distraction ne change pas le raster cité.
    assert!(planned.iter().any(|e| has_theme(e, "mnt")));
    for e in &asked {
        assert!(has_theme(e, "cout"), "{}", e.request);
        assert!(asks_for_the_point(e.expected["question"].as_str().unwrap()));
    }
    assert!(planned.iter().any(|e| e.request.contains("« ")));
}

#[test]
fn a_least_cost_path_goes_from_the_written_start_to_the_written_end() {
    let (planned, asked) = cost_examples(
        chemin_moindre_cout,
        "terrain.least_cost_path",
        &["cost", "start", "end"],
    );
    let mut systems = std::collections::BTreeSet::new();
    let mut converted = 0;
    for e in &planned {
        let p = last_params(e);
        let epsg = cited_cost(e)["epsg"].as_u64();
        if commands(e).len() > 1 {
            // Départ et arrivée en références MGRS : convertis d'abord (`coord.convert` puis
            // `data.transform_point`), puis cités par `step:k.point`. Un point d'un autre
            // système écrit en coordonnées est recopié tel quel (11.23).
            let epsg = epsg.unwrap_or_else(|| panic!("système du raster absent : {}", e.request));
            // Les deux, le départ d'abord.
            assert_eq!(conversions_into(e, epsg), 2, "{}", e.request);
            let k = |key: &str| -> usize {
                let r = p[key]
                    .as_str()
                    .unwrap_or_else(|| panic!("{key} : {}", e.request));
                r.strip_prefix("step:")
                    .and_then(|t| t.strip_suffix(".point"))
                    .and_then(|t| t.parse().ok())
                    .unwrap_or_else(|| panic!("{r} : {}", e.request))
            };
            assert!(k("start") < k("end"), "départ puis arrivée : {}", e.request);
            converted += 1;
            continue;
        }
        let start = cost_point(e, &p["start"], &mut systems);
        let end = cost_point(e, &p["end"], &mut systems);
        if p["start"]["x"] != p["end"]["x"] {
            assert!(start < end, "départ puis arrivée : {}", e.request);
        }
    }
    assert!(converted > 0, "aucune référence MGRS convertie");
    // Les trois systèmes des rasters, et le WGS84 d'un point recopié tel qu'écrit (11.23).
    for epsg in [2154, 32631, 32632, 4326] {
        assert!(systems.contains(&epsg), "{epsg} : {systems:?}");
    }
    assert!(planned.iter().any(|e| has_theme(e, "mnt")));
    let (mut no_cost, mut no_cost_with_dem, mut no_point) = (0, 0, 0);
    for e in &asked {
        let q = e.expected["question"].as_str().unwrap();
        if has_theme(e, "cout") {
            no_point += 1;
            assert!(asks_for_the_point(q), "{q}");
        } else {
            // Sans raster de coût, on le demande ; le MNT n'en tient jamais lieu.
            no_cost += 1;
            no_cost_with_dem += usize::from(has_theme(e, "mnt"));
            assert!(q.contains("raster de coût"), "{q}");
            assert!(!q.contains("MNT"), "{q}");
        }
    }
    assert!(no_cost > 0 && no_cost_with_dem > 0 && no_point > 0);
}

// -- critères, masques et superposition (11.12, lot 2b-2) ------------------

/// Le thème et la couche du raster de source `path` : présent dans l'inventaire, sinon échec.
pub(super) fn listed_raster<'a>(e: &'a Example, path: &Value) -> (&'static str, &'a Value) {
    assert!(
        !path.to_string().contains("step:"),
        "étape en liste : {}",
        e.request
    );
    let layer = e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "raster" && l.get("source") == Some(path))
        .unwrap_or_else(|| panic!("raster {path} absent : {}", e.request));
    let id = layer["layer_id"].as_str().unwrap();
    let t = THEMES
        .iter()
        .find(|t| t.slugs.iter().any(|s| id.starts_with(&format!("{s}_"))))
        .unwrap_or_else(|| panic!("{id} sans thème"));
    (t.key, layer)
}

/// Les plans d'appels d'une famille de rasters en liste : une étape `command`, ses clés
/// parmi `keys` (les `required` toujours là) ; et ses questions, sans plan, qui nomment un
/// raster de `named` absent de l'inventaire.
pub(super) fn listed_examples(
    make: fn(&mut Rng) -> Option<Example>,
    command: &str,
    required: &[&str],
    keys: &[&str],
    named: &[&str],
) -> (Vec<Example>, Vec<Example>) {
    let (planned, asked): (Vec<Example>, Vec<Example>) = valid(make, 800)
        .into_iter()
        .partition(|e| e.expected["kind"] == "calls");
    for e in &planned {
        assert_eq!(commands(e), [command], "{}", e.request);
        let params = params0(e).as_object().unwrap();
        for k in params.keys() {
            assert!(keys.contains(&k.as_str()), "{k} : {}", e.request);
        }
        for k in required {
            assert!(params.contains_key(*k), "{k} : {}", e.request);
        }
    }
    for e in &asked {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        assert!(e.expected.get("calls").is_none());
        let q = e.expected["question"].as_str().unwrap();
        assert!(
            named
                .iter()
                .any(|k| q.contains(theme(k).of_none) && !has_theme(e, k)),
            "{q} : {}",
            e.request
        );
    }
    assert!(!planned.is_empty() && !asked.is_empty());
    (planned, asked)
}

/// Rang de la première mention d'un raster dans la demande : un de ses sujets, ou le nom de
/// sa couche entre guillemets.
pub(super) fn mention(e: &Example, key: &str, layer: &Value) -> usize {
    let name = format!("« {} »", layer["name"].as_str().unwrap());
    let words: Vec<&str> = match key {
        "masque_inondable" => vec!["inondables", "inondation"],
        "masque_protege" => vec!["protégés"],
        _ => raster_subjects(key).to_vec(),
    };
    words
        .iter()
        .copied()
        .chain([name.as_str()])
        .filter_map(|w| e.request.find(w))
        .min()
        .unwrap_or_else(|| panic!("{key} non écrit : {}", e.request))
}

#[test]
fn a_weighted_overlay_takes_the_written_criteria_weights_and_masks_in_order() {
    let (planned, _) = listed_examples(
        superposition_ponderee,
        "raster.weighted_overlay",
        &["criteria"],
        &["criteria", "exclusions"],
        &CRITERIA,
    );
    let (mut counts, mut masks) = (BTreeSet::new(), BTreeSet::new());
    let (mut weighted, mut equal, mut double) = (0, 0, 0);
    for e in &planned {
        let p = params0(e);
        let criteria = p["criteria"].as_array().unwrap();
        counts.insert(criteria.len());
        let mut ranks = Vec::new();
        for c in criteria {
            let mut keys: Vec<&str> = c.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, ["raster", "weight"], "{}", e.request);
            let (key, layer) = listed_raster(e, &c["raster"]);
            assert!(CRITERIA.contains(&key), "critère {key} : {}", e.request);
            ranks.push(mention(e, key, layer));
        }
        assert!(ranks.is_sorted(), "ordre des critères : {}", e.request);
        let weights: Vec<u64> = criteria
            .iter()
            .map(|c| c["weight"].as_u64().unwrap())
            .collect();
        if e.request.contains("double") {
            double += 1;
            let mut w = weights.clone();
            w.sort_unstable();
            let mut want = vec![1; w.len() - 1];
            want.push(2);
            assert_eq!(w, want, "{}", e.request);
        } else if cassini_core::point::request_numbers(&e.request).is_empty() {
            equal += 1;
            assert!(weights.iter().all(|w| *w == 1), "{}", e.request);
        } else {
            weighted += 1;
            for c in criteria {
                written(e, &c["weight"]);
            }
        }
        let exclusions = p["exclusions"].as_array().cloned().unwrap_or_default();
        masks.insert(exclusions.len());
        let mut ranks = Vec::new();
        for m in &exclusions {
            let (key, layer) = listed_raster(e, m);
            assert!(MASKS.contains(&key), "masque {key} : {}", e.request);
            ranks.push(mention(e, key, layer));
        }
        assert!(ranks.is_sorted(), "ordre des masques : {}", e.request);
        if exclusions.is_empty() {
            assert!(
                !e.request.contains("inond") && !e.request.contains("protégé"),
                "masque non écrit : {}",
                e.request
            );
        }
    }
    assert_eq!(counts.into_iter().collect::<Vec<_>>(), [2, 3, 4]);
    assert_eq!(masks.into_iter().collect::<Vec<_>>(), [0, 1, 2]);
    assert!(weighted > 0 && equal > 0 && double > 0);
    // Le MNT ou le raster de coût en distraction ne deviennent jamais un critère.
    assert!(planned.iter().any(|e| has_theme(e, "mnt")));
    assert!(planned.iter().any(|e| has_theme(e, "cout")));
}

#[test]
fn a_raw_raster_is_reclassified_directly_into_contiguous_classes() {
    let (planned, _) = listed_examples(
        reclassement_raster,
        "raster.reclassify",
        &["raster", "classes"],
        &["raster", "classes"],
        &RAW_RASTERS,
    );
    let (mut lengths, mut rasters) = (BTreeSet::new(), BTreeSet::new());
    let mut written_values = 0;
    for e in &planned {
        let p = params0(e);
        let (key, _) = listed_raster(e, &p["raster"]);
        assert!(RAW_RASTERS.contains(&key), "{key} : {}", e.request);
        rasters.insert(key);
        let noise = key == "bruit";
        if !noise {
            assert!(!e.request.contains("dB"), "{}", e.request);
        }
        let classes = p["classes"].as_array().unwrap();
        lengths.insert(classes.len());
        for c in classes {
            for bound in ["min", "max"] {
                if let Some(b) = c.get(bound) {
                    written(e, b);
                    // La borne est écrite avec son unité : « 65 dB », « 1 000 m ».
                    let n = b.as_u64().unwrap();
                    let with_unit = if noise {
                        format!("{n} dB")
                    } else {
                        format!("{} m", thousands(n))
                    };
                    assert!(
                        e.request.contains(&with_unit),
                        "{with_unit} : {}",
                        e.request
                    );
                }
            }
        }
        if let [only] = classes.as_slice() {
            assert_eq!(only["value"], 1, "{}", e.request);
            let above = ["dépasse", "au-dessus", "plus de"];
            let below = ["sous", "en dessous", "moins de"];
            let words = if only.get("min").is_some() {
                assert!(only.get("max").is_none());
                above
            } else {
                assert!(only.get("max").is_some());
                below
            };
            assert!(words.iter().any(|w| e.request.contains(w)), "{}", e.request);
            continue;
        }
        // Bornes contiguës : ouverte en bas, ouverte en haut, chaque min la max d'avant.
        assert!(classes[0].get("min").is_none(), "{}", e.request);
        assert!(classes[classes.len() - 1].get("max").is_none());
        for pair in classes.windows(2) {
            assert_eq!(pair[1]["min"], pair[0]["max"], "{}", e.request);
        }
        let values: Vec<u64> = classes
            .iter()
            .map(|c| c["value"].as_u64().unwrap())
            .collect();
        let default: Vec<u64> = (1..=values.len() as u64).collect();
        if values != default {
            written_values += 1;
            for c in classes {
                written(e, &c["value"]);
            }
        }
    }
    assert_eq!(lengths.into_iter().collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(
        rasters.into_iter().collect::<Vec<_>>(),
        ["bruit", "distance_routes"]
    );
    assert!(written_values > 0);
    assert!(planned.iter().any(|e| has_theme(e, "mnt")));
}

// -- 11.23 : style, carroyage au fuseau du projet, constats de 11.16 -------

#[test]
fn a_topographic_style_takes_no_parameter_or_the_named_layers_in_order() {
    let (mut all, mut some) = (0, 0);
    for e in valid(style_topographique, 300) {
        assert_eq!(commands(&e), ["map.topographic_style"], "{}", e.request);
        let p = params0(&e).as_object().unwrap();
        match p.get("layers") {
            None => {
                assert!(p.is_empty(), "{}", e.request);
                all += 1;
            }
            Some(layers) => {
                assert_eq!(p.len(), 1, "{}", e.request);
                let ids: Vec<&str> = layers
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l.as_str().unwrap())
                    .collect();
                assert!(!ids.is_empty() && ids.len() <= 2, "{}", e.request);
                for id in &ids {
                    layer_of(&e, id);
                }
                some += 1;
            }
        }
    }
    assert!(all > 0 && some > 0);
}

#[test]
fn a_graduated_style_takes_the_field_and_only_the_written_options() {
    let (mut planned, mut asked) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for e in valid(style_degrade, 600) {
        if let Some(q) = e.expected["question"].as_str() {
            assert!(q.contains("champ"), "{q}");
            asked += 1;
            continue;
        }
        assert_eq!(commands(&e), ["map.graduated_style"], "{}", e.request);
        let p = params0(&e);
        let layer = layer_of(&e, p["layer_id"].as_str().unwrap());
        let field = p["field"].as_str().unwrap();
        let def = layer["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == field)
            .unwrap_or_else(|| panic!("champ absent : {}", e.request));
        assert!(
            ["integer", "number"].contains(&def["type"].as_str().unwrap()),
            "{}",
            e.request
        );
        let r = e.request.as_str();
        if let Some(n) = p.get("class_count") {
            assert!(r.contains(&format!("en {n} classes")), "{r}");
            assert!((2..=12).contains(&n.as_u64().unwrap()), "{r}");
        }
        for key in ["method", "ramp", "class_count"] {
            if p.get(key).is_some() {
                seen.insert(key);
            }
        }
        if p.get("method").is_none() {
            assert!(!r.contains("quantile") && !r.contains("intervalles"), "{r}");
        }
        planned += 1;
    }
    assert!(planned > 0 && asked > 0);
    assert_eq!(seen.len(), 3, "{seen:?}");
    // Chaque tournure de méthode donne sa `method` (constat ST08 : « à intervalles égaux »
    // perdu au premier essai de 11.23), et chacune est tirée.
    let examples = valid(style_degrade, 1500);
    for (w, m) in GRADUATED_METHODS {
        let words = w.trim_start_matches(',').trim();
        let with: Vec<&Example> = examples
            .iter()
            .filter(|e| e.request.contains(words))
            .collect();
        assert!(!with.is_empty(), "tournure jamais tirée : {words}");
        for e in with {
            assert_eq!(params0(e)["method"], *m, "{}", e.request);
        }
    }
    // Chaque plan passe le validateur du registre (dégradé et méthode nommés).
    let registry = cassini_core::registry::Registry::standard();
    let mut rng = Rng::new(5);
    for _ in 0..200 {
        if let Some(e) = style_degrade(&mut rng) {
            let plan: cassini_core::plan::Plan =
                serde_json::from_value(e.expected.clone()).unwrap();
            assert_eq!(registry.check_plan(&plan), Ok(()), "{}", e.request);
        }
    }
}

#[test]
fn a_chosen_color_is_refused_without_saying_no_command_styles_a_layer() {
    let colors: Vec<Example> = valid(refus, 600)
        .into_iter()
        .filter(|e| e.request.contains("en rouge"))
        .collect();
    assert!(!colors.is_empty());
    for e in &colors {
        assert_eq!(e.expected["reason"], NO_CHOSEN_COLOR, "{}", e.request);
        assert!(!styles_no_layer(&e.expected));
    }
}

#[test]
fn an_mgrs_point_is_converted_then_reprojected_before_a_cumulative_viewshed_and_a_pdf() {
    // 5.61 : la chaîne de la démonstration de 11.14, une seule référence, jamais une couche.
    for e in valid(mgrs_vers_vision_cumulee_pdf, 600) {
        assert_eq!(
            commands(&e),
            [
                "coord.convert",
                "data.transform_point",
                "terrain.viewshed_cumulative",
                "layout.export_pdf"
            ],
            "{}",
            e.request
        );
        let steps = e.expected["calls"].as_array().unwrap();
        assert_eq!(steps[1]["params"]["point"], "step:1.wgs84");
        assert_eq!(steps[2]["params"]["observers"], json!(["step:2.point"]));
        assert_eq!(steps[3]["params"]["page_size"], "a3");
        let grid = &steps[3]["params"]["grid"];
        assert_eq!(grid["kind"], "projected");
        assert_eq!(grid["interval"], json!({"value": 1, "unit": "km"}));
        assert!(
            e.request.contains("MGRS") || e.request.contains("mgrs"),
            "{}",
            e.request
        );
        assert!(e.request.contains("A3"), "{}", e.request);
    }
}

#[test]
fn a_utm_grid_takes_the_project_zone_or_the_written_one_or_asks() {
    let (mut copied, mut written_zone, mut asked_absent, mut asked_unnamed) = (0, 0, 0, 0);
    let mut other_ways = std::collections::BTreeSet::new();
    for e in valid(carroyage_utm_projet, 600) {
        let r = e.request.to_lowercase();
        assert!(!r.starts_with("fais un pdf de la carte"), "{r}");
        let utm = e.inventory["project"]["utm_epsg"].as_u64();
        let zone_written = ["30", "31", "32"].iter().find(|z| {
            r.contains(&format!("utm {z}"))
                || r.contains(&format!("utm{z}"))
                || r.contains(&format!("zone {z}"))
        });
        if e.expected["kind"] == "question" {
            assert_eq!(e.expected["question"], GRID_SYSTEM_QUESTION);
            if r.contains("utm") {
                assert!(utm.is_none(), "{r}");
                asked_absent += 1;
            } else {
                asked_unnamed += 1;
            }
            continue;
        }
        let grid = &params0(&e)["grid"];
        assert_eq!(grid["kind"], "projected", "{r}");
        let epsg = grid["epsg"].as_u64().unwrap();
        match zone_written {
            Some(z) => {
                assert_eq!(epsg, 32600 + z.parse::<u64>().unwrap(), "{r}");
                let code = utm.unwrap_or_else(|| panic!("{r}"));
                assert_ne!(code, epsg, "{r}");
                other_ways.insert((code, epsg));
                written_zone += 1;
            }
            None => {
                assert_eq!(Some(epsg), utm, "{r}");
                copied += 1;
            }
        }
        // Le nom du projet suit son fuseau.
        if let (Some(code), Some(name)) = (utm, e.inventory["project"]["name"].as_str()) {
            let east = crate::inventories::project_names(32632).contains(&name);
            let west = crate::inventories::project_names(32630).contains(&name);
            assert_eq!(east, code == 32632, "{name} : {code}");
            assert_eq!(west, code == 32630, "{name} : {code}");
        }
    }
    assert!(copied > 0 && written_zone > 0 && asked_absent > 0 && asked_unnamed > 0);
    // Le fuseau écrit diffère de celui de l'inventaire, dans les deux sens.
    assert!(other_ways.contains(&(32632, 32631)), "{other_ways:?}");
    assert!(other_ways.contains(&(32631, 32632)), "{other_ways:?}");
}

#[test]
fn a_pdf_that_names_its_layers_is_refused() {
    let named: Vec<Example> = valid(refus_hors_registre, 900)
        .into_iter()
        .filter(|e| e.expected["reason"] == NO_LAYER_CHOICE)
        .collect();
    assert!(!named.is_empty());
    for e in &named {
        assert!(e.request.contains("PDF"), "{}", e.request);
        assert!(!refuses_a_known_page(&e.expected));
    }
    assert!(named.iter().any(|e| ["A3", "A0", "portrait", "paysage"]
        .iter()
        .any(|w| e.request.contains(w))));
}

#[test]
fn the_orientation_of_the_slopes_is_an_aspect() {
    let slopes: Vec<Example> = valid(exposition, 300)
        .into_iter()
        .filter(|e| e.request.contains("pentes"))
        .collect();
    assert!(!slopes.is_empty());
    for e in &slopes {
        assert_eq!(commands(e), ["terrain.aspect"], "{}", e.request);
    }
}

#[test]
fn a_named_place_with_written_coordinates_is_a_viewshed() {
    let named: Vec<Example> = valid(champ_de_vision, 600)
        .into_iter()
        .filter(|e| {
            ["clocher", "château d'eau", "mairie", "colline", "belvédère"]
                .iter()
                .any(|w| e.request.contains(w))
        })
        .collect();
    assert!(!named.is_empty());
    let registry = cassini_core::registry::Registry::standard();
    for e in &named {
        assert_eq!(commands(e), ["terrain.viewshed"], "{}", e.request);
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
}

// -- après 11.23 : refus, zones du PLU, dégradé --------------------------

#[test]
fn a_partial_3d_view_and_a_filtered_spreadsheet_are_whole_refusals() {
    let examples = valid(refus, 3000);
    let (mut partial_3d, mut filtered_sheet, mut purpose) = (0, 0, 0);
    for e in &examples {
        let r = e.request.to_lowercase();
        if r.contains("3d") || r.contains("trois dimensions") {
            assert_eq!(e.expected, refusal(NO_3D), "{}", e.request);
            if !r.contains("la carte") {
                partial_3d += 1;
            }
        }
        let sheet = ["csv", "excel", "tableur", ".xlsx"]
            .iter()
            .any(|w| r.contains(w));
        if sheet {
            assert_eq!(e.expected, refusal(NO_SPREADSHEET), "{}", e.request);
            if r.contains(" de type ") || r.contains(" classé") || r.contains(" dont ") {
                filtered_sheet += 1;
            }
            if r.contains(" pour ") || r.contains("transmettre") {
                purpose += 1;
            }
        }
    }
    assert!(partial_3d > 0 && filtered_sheet > 0 && purpose > 0);
    let edits = examples
        .iter()
        .filter(|e| e.expected == refusal(NO_EDIT))
        .map(|e| e.request.split_whitespace().next().unwrap().to_string())
        .collect::<HashSet<_>>();
    assert!(edits.len() >= 3, "{edits:?}");
}

/// Valeurs montrées du champ d'une sélection, lues dans l'inventaire de l'exemple.
pub(super) fn shown_values<'a>(e: &'a Example, call: &Value) -> Vec<&'a str> {
    let layer = layer_of(e, call["params"]["layer_id"].as_str().unwrap());
    let field = layer["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == call["params"]["field"])
        .unwrap_or_else(|| panic!("champ absent : {}", e.request));
    field["values"]
        .as_array()
        .map(|v| v.iter().map(|v| v.as_str().unwrap()).collect())
        .unwrap_or_default()
}

/// Après 5.49 (RA05) : l'opérateur d'une catégorie de zone suit les valeurs montrées. Rend
/// l'opérateur attendu, que le test compare au plan.
pub(super) fn expected_zone_operator(code: &str, shown: &[&str]) -> &'static str {
    match code {
        "A" | "U" => "eq",
        "AU" => "begins_with",
        "N" if shown.iter().any(|v| v.starts_with('N') && *v != "N") => "begins_with",
        "N" => "eq",
        other => panic!("code inattendu {other}"),
    }
}

#[test]
fn a_zone_operator_follows_the_values_shown() {
    assert_eq!(zone_operator("N", ["A", "N", "U"]), "eq");
    assert_eq!(zone_operator("N", ["N", "Nh", "U"]), "begins_with");
    assert_eq!(zone_operator("N", ["Nh", "U"]), "begins_with");
    assert_eq!(zone_operator("A", ["A", "AUc", "AUs", "N"]), "eq");
    assert_eq!(zone_operator("U", ["AUc", "U"]), "eq");
    assert_eq!(zone_operator("AU", ["AUc", "U"]), "begins_with");
}

#[test]
fn a_plu_zone_said_in_plain_words_selects_its_code() {
    let mut seen = HashSet::new();
    let mut natural = HashSet::new();
    for e in valid(dans_une_zone, 1500) {
        let r = e.request.to_lowercase();
        let Some((_, _, code, _)) = ZONE_CATEGORIES.iter().find(|(sg, pl, ..)| {
            r.contains(&format!("zone {sg}")) || r.contains(&format!("zones {pl}"))
        }) else {
            continue;
        };
        let first = &e.expected["calls"][0];
        assert_eq!(
            first["command"], "analysis.select_by_attribute",
            "{}",
            e.request
        );
        let shown = shown_values(&e, first);
        assert!(shown.iter().any(|v| v.starts_with(code)), "{}", e.request);
        let op = expected_zone_operator(code, &shown);
        assert_eq!(first["params"]["operator"], op, "{}", e.request);
        assert_eq!(first["params"]["value"], *code, "{}", e.request);
        if *code == "N" {
            natural.insert(op);
        }
        seen.insert(*code);
    }
    assert_eq!(seen.len(), ZONE_CATEGORIES.len(), "{seen:?}");
    assert_eq!(natural.len(), 2, "« naturelle » : {natural:?}");
}

#[test]
fn the_plu_zones_of_a_category_said_in_words_are_one_selection() {
    let mut seen = HashSet::new();
    let mut natural = HashSet::new();
    let zonage = theme("zonage");
    for e in valid(filtre_egalite, 3000) {
        let r = e.request.to_lowercase();
        let id = e.expected["calls"][0]["params"]["layer_id"]
            .as_str()
            .unwrap();
        if !zonage
            .slugs
            .iter()
            .any(|s| id.starts_with(&format!("{s}_")))
        {
            continue;
        }
        let Some((_, _, code, _)) = ZONE_CATEGORIES
            .iter()
            .find(|(_, pl, ..)| r.contains(&format!("zones {pl}")))
        else {
            continue;
        };
        let calls = e.expected["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{}", e.request);
        let shown = shown_values(&e, &calls[0]);
        let op = expected_zone_operator(code, &shown);
        assert_eq!(calls[0]["params"]["operator"], op, "{}", e.request);
        assert_eq!(calls[0]["params"]["value"], *code, "{}", e.request);
        let layer = layer_of(&e, calls[0]["params"]["layer_id"].as_str().unwrap());
        let fields = layer["fields"].as_array().unwrap();
        assert!(
            fields
                .iter()
                .all(|f| !["libelle", "libelong"].contains(&f["name"].as_str().unwrap())),
            "{}",
            e.request
        );
        if *code == "N" {
            natural.insert(op);
        }
        seen.insert(*code);
    }
    assert_eq!(seen.len(), ZONE_CATEGORIES.len(), "{seen:?}");
    assert_eq!(natural.len(), 2, "« naturelle » : {natural:?}");
}

#[test]
fn a_named_ramp_comes_with_the_method_in_any_order() {
    let (mut both, mut ramp_first) = (0, 0);
    for e in valid(style_degrade, 1500) {
        let Some(p) = e.expected["calls"][0]["params"].as_object() else {
            continue;
        };
        let (Some(m), Some(r)) = (p.get("method"), p.get("ramp")) else {
            continue;
        };
        both += 1;
        let m_at = GRADUATED_METHODS
            .iter()
            .filter(|(_, v)| *v == m)
            .filter_map(|(w, _)| e.request.find(w))
            .min();
        let r_at = GRADUATED_RAMPS
            .iter()
            .filter(|(_, v)| *v == r)
            .filter_map(|(w, _)| e.request.find(w))
            .min();
        if let (Some(m_at), Some(r_at)) = (m_at, r_at) {
            ramp_first += usize::from(r_at < m_at);
        }
    }
    assert!(both > 50 && ramp_first > 0, "{both} {ramp_first}");
}
