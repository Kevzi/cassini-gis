use super::*;

#[test]
fn several_conditions_vary_operators_and_lose_no_step() {
    // Constats H17 à H22 : étapes perdues, mauvais opérateur, mauvaise commande.
    let examples = valid(conditions_multiples, 3000);
    let mut ops = std::collections::BTreeSet::new();
    let mut counts = std::collections::BTreeMap::new();
    let (mut five, mut whole_layer, mut two_filters) = (0, 0, 0);
    for e in &examples {
        let calls = e.expected["calls"].as_array().unwrap();
        let chain: Vec<&Value> = calls
            .iter()
            .filter(|c| c["command"] != "layout.export_pdf")
            .collect();
        for c in &chain {
            if c["command"] == "analysis.select_by_attribute" {
                let op = c["params"]["operator"].as_str().unwrap().to_string();
                *counts.entry(op.clone()).or_insert(0usize) += 1;
                ops.insert(op);
            }
            if c["command"] == "analysis.intersect"
                && !c["params"]["overlay_layer_id"]
                    .as_str()
                    .unwrap()
                    .starts_with("step:")
            {
                whole_layer += 1;
            }
        }
        // Aucune étape perdue : chaque étape sauf la dernière sert à une étape suivante.
        for k in 1..chain.len() {
            let r = step(k);
            assert!(
                chain[k..]
                    .iter()
                    .any(|c| LAYER_KEYS.iter().any(|key| c["params"][*key] == r.as_str())),
                "étape {k} perdue : {}",
                e.request
            );
        }
        assert_eq!(chain.last().unwrap()["command"], "analysis.intersect");
        let names: Vec<&str> = chain
            .iter()
            .map(|c| c["command"].as_str().unwrap())
            .collect();
        if names
            == [
                "analysis.select_by_attribute",
                "analysis.buffer",
                "analysis.buffer",
                "analysis.intersect",
                "analysis.intersect",
            ]
        {
            five += 1;
            assert_eq!(chain[3]["params"]["layer_id"], step(1).as_str());
        }
        // Cible filtrée près d'une référence filtrée (après 11.23) : quatre étapes exactes.
        if names
            == [
                "analysis.select_by_attribute",
                "analysis.select_by_attribute",
                "analysis.buffer",
                "analysis.intersect",
            ]
        {
            two_filters += 1;
            assert_eq!(chain[2]["params"]["layer_id"], step(2).as_str());
            assert_eq!(chain[3]["params"]["layer_id"], step(1).as_str());
            assert_eq!(chain[3]["params"]["overlay_layer_id"], step(3).as_str());
        }
    }
    assert!(two_filters > 0);
    for op in [
        "eq",
        "gt",
        "lt",
        "gte",
        "lte",
        "ne",
        "contains",
        "begins_with",
    ] {
        assert!(ops.contains(op), "{op} : {ops:?}");
    }
    // 5.54, séance 3 (opérateur faux) : les quatre opérateurs numériques à parts égales,
    // chacun entre 20 et 30 % des sélections numériques (avant : `gt` 3/7, `lte` 1/7).
    let numeric: usize = ["gt", "lt", "gte", "lte"]
        .iter()
        .map(|op| counts.get(*op).copied().unwrap_or(0))
        .sum();
    for op in ["gt", "lt", "gte", "lte"] {
        let n = counts.get(op).copied().unwrap_or(0);
        let share = n as f64 / numeric as f64;
        assert!(
            (0.2..=0.3).contains(&share),
            "{op} : {n} sur {numeric} ({counts:?})"
        );
    }
    // La différence de `filtered_target` : deux tirages sur huit, contre trois égalités
    // (texte et catégorie), soit 40 % de `eq + ne` (25 % avant, un tirage sur sept).
    let mut rng = Rng::new(17);
    let (mut eq, mut ne) = (0usize, 0usize);
    for _ in 0..4000 {
        let mut b = Builder::new();
        if let Some((_, _, sel, _, _)) = filtered_target(&mut rng, &mut b, ordinary) {
            match sel["params"]["operator"].as_str().unwrap() {
                "eq" => eq += 1,
                "ne" => ne += 1,
                _ => {}
            }
        }
    }
    let share = ne as f64 / (eq + ne) as f64;
    assert!(share > 0.33, "ne {ne}, eq {eq}");
    assert!(five > 0 && whole_layer > 0, "{five} {whole_layer}");
}

#[test]
fn a_single_operation_with_another_layer_in_context_is_one_step() {
    for e in valid(etape_unique, 200) {
        assert_eq!(commands(&e).len(), 1, "{}", e.request);
        assert!(e.inventory["layers"].as_array().unwrap().len() >= 2);
    }
}

#[test]
fn three_conditions_keep_every_step_and_never_pass_six() {
    let examples = valid(conditions_multiples, 600);
    let mut lengths: Vec<usize> = examples.iter().map(|e| commands(e).len()).collect();
    lengths.sort_unstable();
    lengths.dedup();
    assert!(lengths.contains(&5) && lengths.contains(&6), "{lengths:?}");
    assert!(
        lengths.iter().all(|n| (3..=MAX_DRAFT_STEPS).contains(n)),
        "{lengths:?}"
    );
    assert!(examples
        .iter()
        .any(|e| commands(e).contains(&"layout.export_pdf")));
    // Cible filtrée, zone, distance : deux sélections, un tampon, deux intersections.
    assert!(examples.iter().any(|e| {
        let c = commands(e);
        c.iter()
            .filter(|s| **s == "analysis.select_by_attribute")
            .count()
            == 2
            && c.iter().filter(|s| **s == "analysis.intersect").count() == 2
            && c.contains(&"analysis.buffer")
    }));
}

#[test]
fn a_retry_example_shows_a_rejected_output_and_answers_the_right_plan() {
    let registry = cassini_core::registry::Registry::standard();
    for e in valid(redemande, 300) {
        let retry = e.retry.as_ref().expect("redemande");
        let rejected: cassini_core::plan::Plan = serde_json::from_str(&retry.rejected).unwrap();
        let err = registry.check_plan(&rejected).unwrap_err();
        assert_eq!(
            retry.errors,
            [format!("étape {} : {}", err.step, err.message)]
        );
        assert_eq!(e.expected["kind"], "calls");
    }
}

#[test]
fn a_corruption_that_check_plan_accepts_is_left_out() {
    // Un identifiant de couche inconnu : `check_plan` ne voit pas l'inventaire.
    let calls = vec![buffer(
        "gares_1",
        &Dist {
            value: json!(300),
            unit: "m",
            bare: "300 m".into(),
        },
        false,
    )];
    let registry = cassini_core::registry::Registry::standard();
    let mut rng = Rng::new(1);
    loop {
        let out = corrupt(&mut rng, &calls);
        let Some(out) = out else { continue };
        if out[0]["params"]["layer_id"] != "step:1.layer_id"
            && out[0]["params"]["layer_id"] != "step:2.layer_id"
        {
            let plan: cassini_core::plan::Plan =
                serde_json::from_value(json!({"kind": "calls", "calls": out})).unwrap();
            assert_eq!(registry.check_plan(&plan), Ok(()));
            break;
        }
    }
}

#[test]
fn what_is_refused_out_of_registry_is_still_missing_from_the_registry() {
    // Le jour où une de ces commandes arrive, ce test échoue : le refus devient faux.
    let registry = cassini_core::registry::Registry::standard();
    for spec in registry.specs() {
        let id = spec.id.as_str();
        // Ni calculatrice raster. Le seuil sur la pente n'est plus un refus depuis 11.12,
        // lot 2a : `terrain.slope` puis `raster.reclassify` (`pente_seuil`).
        for word in ["threshold", "raster_calc"] {
            assert!(!id.contains(word), "{id}");
        }
        for word in ["zoom", "frame", "extent", "pan", "center", "centre", "cadr"] {
            assert!(!id.contains(word), "{id}");
        }
    }
    // Point reprojeté (11.12) : `data.transform_point` est au registre, donc aucun refus
    // ne dit plus qu'aucune commande ne reprojette un point. Ce volet échoue si le refus
    // de 5.41 revient dans une famille de refus.
    assert!(registry.spec("data.transform_point").is_some());
    // Couche reprojetée (10.7) : `data.reproject` est au registre, donc aucun refus ne dit
    // plus qu'aucune commande ne reprojette une couche.
    assert!(registry.spec("data.reproject").is_some());
    for make in [
        refus as fn(&mut Rng) -> Option<Example>,
        refus_hors_registre,
    ] {
        let mut rng = Rng::new(3);
        for _ in 0..2000 {
            let Some(e) = make(&mut rng) else {
                continue;
            };
            assert!(!reprojects_no_point(&e.expected), "{}", e.request);
            assert!(!reprojects_no_layer(&e.expected), "{}", e.request);
            assert!(!exports_no_layer(&e.expected), "{}", e.request);
            assert!(!removes_no_layer(&e.expected), "{}", e.request);
            assert!(!selects_no_cell(&e.expected), "{}", e.request);
            // Format, orientation et carroyage (11.11) : plus aucun refus « A4 paysage »
            // ni d'un format ou d'une orientation du catalogue (11.12, lot 3).
            assert!(!refuses_a_known_page(&e.expected), "{}", e.request);
        }
    }
    assert!(registry.spec("layout.export_pdf").is_some_and(|s| {
        let params = &s.params_schema["properties"];
        ["page_size", "orientation", "grid"]
            .iter()
            .all(|p| params.get(p).is_some())
    }));
    assert!(refuses_a_known_page(&json!({"kind": "refusal", "reason":
            "L'export PDF du catalogue produit seulement une page A4 paysage."})));
    assert!(!refuses_a_known_page(&refusal(NO_PAGE_SIZE)));
    assert!(!refuses_a_known_page(&refusal(NO_PRINTING)));
    assert!(reprojects_no_point(&json!({"kind": "refusal", "reason":
            "Les commandes de terrain du catalogue prennent un point écrit dans le système du MNT : aucune ne reprojette un point."})));
    assert!(reprojects_no_layer(&refusal(
        "Aucune commande du catalogue ne reprojette une couche."
    )));
    // Couche convertie (10.9) : `data.convert` est au registre, donc aucun refus ne dit plus
    // qu'aucune commande n'exporte une couche vers un fichier ; le refus d'un tableur, qui
    // nomme les formats de la conversion, reste.
    assert!(registry.spec("data.convert").is_some());
    assert!(exports_no_layer(&refusal(
        "Aucune commande du catalogue n'exporte une couche vers un fichier."
    )));
    assert!(!exports_no_layer(&refusal(NO_SPREADSHEET)));
    // Couche retirée du projet (10.27) : `layer.remove` est au registre, donc aucun refus ne
    // dit plus qu'aucune commande ne retire une couche ; effacer son fichier reste refusé.
    assert!(registry.spec("layer.remove").is_some());
    assert!(removes_no_layer(&refusal(
        "Aucune commande du catalogue ne retire de couche du projet."
    )));
    assert!(!removes_no_layer(&refusal(NO_FILE_DELETION)));
    // Style des couches (11.20) : les deux commandes sont au registre, donc aucun refus ne
    // dit plus qu'aucune commande ne change le style d'une couche (11.23).
    assert!(registry.spec("map.topographic_style").is_some());
    assert!(registry.spec("map.graduated_style").is_some());
    assert!(styles_no_layer(&refusal(
        "Aucune commande du catalogue ne change le style d'une couche."
    )));
    assert!(!styles_no_layer(&refusal(NO_CHOSEN_COLOR)));
    // Aucune famille, de refus ou non, ne rend ces refus.
    for family in FAMILIES {
        let mut rng = Rng::new(11);
        for _ in 0..300 {
            if let Some(e) = (family.make)(&mut rng) {
                assert!(!reprojects_no_layer(&e.expected), "{}", e.request);
                assert!(!exports_no_layer(&e.expected), "{}", e.request);
                assert!(!removes_no_layer(&e.expected), "{}", e.request);
                assert!(!styles_no_layer(&e.expected), "{}", e.request);
            }
        }
    }
}

// -- retrait d'une couche (10.27) -----------------------------------------

#[test]
fn a_requested_removal_is_one_step_per_layer_of_the_inventory() {
    let (mut heads, mut raster, mut several, mut asked) = (HashSet::new(), 0, 0, 0);
    for e in valid(retrait_couche, 600) {
        let r = e.request.to_lowercase();
        // Jamais « la couche des <pluriel> … du projet » (S04 de `plan_reel`), jamais
        // « ne sert plus » (H35 du jeu tenu à l'écart).
        assert!(!r.contains("la couche des "), "{}", e.request);
        assert!(!r.contains("ne sert plus"), "{}", e.request);
        // Retrait du projet, jamais d'un fichier.
        assert!(
            !r.contains("fichier") && !r.contains("disque"),
            "{}",
            e.request
        );
        heads.insert(r.split_whitespace().next().unwrap().to_string());
        if e.expected["kind"] == "question" {
            // Le verbe seul : ni « du projet » ni « de la carte ».
            asked += 1;
            assert!(
                !r.contains("du projet") && !r.contains("de la carte"),
                "{}",
                e.request
            );
            let text = e.expected["question"].as_str().unwrap();
            assert!(text.contains("retirer la couche « "), "{text}");
            assert!(text.contains("du projet"), "{text}");
            continue;
        }
        assert!(
            r.contains("du projet") || r.contains("de la carte") || r.starts_with("range"),
            "{}",
            e.request
        );
        let calls = e.expected["calls"].as_array().unwrap();
        assert!(
            commands(&e).iter().all(|c| *c == "layer.remove"),
            "{}",
            e.request
        );
        let mut ids = HashSet::new();
        for c in calls {
            // Le seul paramètre de la fiche : une couche de l'inventaire, une fois.
            assert_eq!(c["params"].as_object().unwrap().len(), 1, "{}", e.request);
            let id = c["params"]["layer_id"].as_str().unwrap();
            let layer = layer_of(&e, id);
            assert!(ids.insert(id), "{}", e.request);
            raster += usize::from(layer["kind"] == "raster");
        }
        several += usize::from(calls.len() > 1);
    }
    assert!(heads.len() >= 5, "{heads:?}");
    assert!(
        raster > 60 && several > 60 && asked > 60,
        "{raster} {several} {asked}"
    );
}

#[test]
fn several_layers_are_removed_in_the_order_of_the_sentence() {
    for e in valid(retrait_couche, 600) {
        let Some(calls) = e.expected["calls"].as_array() else {
            continue;
        };
        if calls.len() < 2 {
            continue;
        }
        let at: Vec<usize> = calls
            .iter()
            .map(|c| {
                let layer = layer_of(&e, c["params"]["layer_id"].as_str().unwrap());
                let name = layer["name"].as_str().unwrap();
                e.request.find(&format!("« {name} »")).unwrap_or_else(|| {
                    let theme = crate::inventories::THEMES
                        .iter()
                        .find(|t| t.names.contains(&name))
                        .unwrap();
                    e.request.find(&format!("les {}", theme.noun.pl)).unwrap()
                })
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{}", e.request);
    }
}

#[test]
fn deleting_a_file_from_the_disk_is_still_refused() {
    let mut rng = Rng::new(7);
    let mut seen = 0;
    for _ in 0..2000 {
        let Some(e) = refus(&mut rng) else { continue };
        let r = e.request.to_lowercase();
        if r.contains("disque") {
            seen += 1;
            assert_eq!(e.expected, refusal(NO_FILE_DELETION), "{}", e.request);
        }
        assert!(!removes_no_layer(&e.expected), "{}", e.request);
    }
    assert!(seen > 0);
}

// -- conversion de format (10.9) ------------------------------------------

#[test]
fn a_requested_conversion_is_one_step_to_the_written_format() {
    let mut formats = HashSet::new();
    for e in valid(conversion_format, 300) {
        assert_eq!(commands(&e), ["data.convert"], "{}", e.request);
        let params = &e.expected["calls"][0]["params"];
        let format = params["format"].as_str().unwrap();
        formats.insert(format.to_string());
        // La couche convertie est une couche de l'inventaire ; `out` n'est jamais écrit.
        layer_of(&e, params["layer_id"].as_str().unwrap());
        assert!(params.get("out").is_none(), "{}", e.request);
        let r = e.request.to_lowercase();
        let written = match format {
            "gpkg" => r.contains("geopackage") || r.contains("gpkg"),
            "shp" => r.contains("shapefile") || r.contains("shp"),
            _ => r.contains("geojson"),
        };
        assert!(written, "{}", e.request);
        // Jamais un système de coordonnées : ça, c'est une reprojection.
        for system in ["lambert", "wgs", "utm", "epsg"] {
            assert!(!r.contains(system), "{}", e.request);
        }
    }
    for f in ["gpkg", "shp", "geojson"] {
        assert!(formats.contains(f), "format absent : {f}");
    }
}

#[test]
fn a_spreadsheet_is_still_refused_and_names_the_conversion_formats() {
    let mut rng = Rng::new(5);
    let mut seen = 0;
    for _ in 0..2000 {
        let Some(e) = refus(&mut rng) else { continue };
        let r = e.request.to_lowercase();
        assert!(!r.contains("shapefile"), "{}", e.request);
        if r.contains("excel") || r.contains("csv") {
            seen += 1;
            assert_eq!(e.expected, refusal(NO_SPREADSHEET), "{}", e.request);
        }
    }
    assert!(seen > 0);
}

// -- reprojection de couche (10.7) ----------------------------------------

pub(super) fn layer_of<'a>(e: &'a Example, id: &str) -> &'a Value {
    e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["layer_id"] == id)
        .unwrap_or_else(|| panic!("couche absente {id} : {}", e.request))
}

#[test]
fn a_requested_layer_reprojection_is_one_step_to_the_written_system() {
    let mut targets = HashSet::new();
    for e in valid(reprojection_couche, 300) {
        assert_eq!(commands(&e), ["data.reproject"], "{}", e.request);
        let params = &e.expected["calls"][0]["params"];
        let target = params["target_epsg"].as_u64().unwrap();
        targets.insert(target);
        let layer = layer_of(&e, params["layer_id"].as_str().unwrap());
        // La couche est dans un autre système que la cible, et l'inventaire le dit.
        assert_ne!(layer["epsg"].as_u64(), Some(target), "{}", e.request);
        assert!(layer["epsg"].is_u64(), "{}", e.request);
        let r = e.request.to_lowercase();
        let written = match target {
            2154 => r.contains("lambert") || r.contains("2154"),
            4326 => r.contains("wgs") || r.contains("4326"),
            32631 => r.contains("31"),
            32632 => r.contains("32"),
            _ => r.contains(&target.to_string()),
        };
        assert!(written, "{}", e.request);
        assert!(!r.contains("le point "), "{}", e.request);
    }
    for t in [2154, 4326, 32631, 32632, 3857, 27572] {
        assert!(targets.contains(&t), "cible absente : {t}");
    }
}

#[test]
fn a_metric_analysis_on_a_layer_in_degrees_reprojects_it_first() {
    let registry = cassini_core::registry::Registry::standard();
    let (mut buffers, mut searches, mut utm, mut fallback) = (0, 0, 0, 0);
    // Recette d'Annecy : seconde couche en degrés non citée, source `.csv`, inventaire long.
    let (mut two_in_degrees, mut csv, mut long, mut annecy) = (0, 0, 0, 0);
    for e in valid(reprojection_avant_analyse, 600) {
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        assert_eq!(registry.check_plan(&plan), Ok(()), "{}", e.request);
        let calls = e.expected["calls"].as_array().unwrap();
        assert_eq!(calls[0]["command"], "data.reproject", "{}", e.request);
        assert_eq!(calls[1]["command"], "analysis.buffer", "{}", e.request);
        assert_eq!(
            calls[1]["params"]["layer_id"], "step:1.layer_id",
            "{}",
            e.request
        );
        let degrees = calls[0]["params"]["layer_id"].as_str().unwrap();
        assert_eq!(layer_of(&e, degrees)["epsg"], 4326, "{}", e.request);
        // La demande ne parle pas de reprojection : l'inventaire la commande.
        let r = e.request.to_lowercase();
        assert!(
            !r.contains("reproj") && !r.contains("epsg"),
            "{}",
            e.request
        );
        // Cible : le système des autres couches vecteur en mètres ; à défaut, celui du
        // projet, toujours en mètres.
        let target = calls[0]["params"]["target_epsg"].as_u64().unwrap();
        let project = e.inventory["project"]["epsg"].as_u64();
        let metric: HashSet<u64> = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["kind"] == "vector" && l["layer_id"] != degrees)
            .filter_map(|l| l["epsg"].as_u64())
            .filter(|&epsg| epsg != 4326)
            .collect();
        if metric.is_empty() {
            assert_eq!(project, Some(target), "{}", e.request);
            fallback += 1;
        } else {
            assert_eq!(metric, HashSet::from([target]), "{}", e.request);
            assert_eq!(project, Some(target), "{}", e.request);
        }
        assert!(
            matches!(target, 2154 | 32631 | 32632),
            "{target} : {}",
            e.request
        );
        let layers = e.inventory["layers"].as_array().unwrap();
        let in_degrees = layers.iter().filter(|l| l["epsg"] == 4326).count();
        let from_csv = layer_of(&e, degrees)["source"]
            .as_str()
            .is_some_and(|s| s.ends_with(".csv"));
        if !metric.is_empty() && in_degrees == 2 {
            two_in_degrees += 1;
        }
        csv += usize::from(from_csv);
        long += usize::from(layers.len() >= 8);
        if target == 2154
            && !metric.is_empty()
            && in_degrees == 2
            && from_csv
            && layers.len() >= 8
            && calls.len() == 2
        {
            annecy += 1;
        }
        if target != 2154 {
            utm += 1;
        }
        match calls.len() {
            2 => buffers += 1,
            3 => {
                assert_eq!(calls[2]["command"], "analysis.intersect", "{}", e.request);
                assert_eq!(calls[2]["params"]["overlay_layer_id"], "step:2.layer_id");
                searches += 1;
            }
            n => panic!("{n} étapes : {}", e.request),
        }
    }
    assert!(buffers > 0 && searches > 0 && utm > 0 && fallback > 0);
    assert!(
        two_in_degrees > 0 && csv > 0 && long > 0,
        "{two_in_degrees} {csv} {long}"
    );
    // Le cas des gares d'Annecy entier : projet en 2154, couche ponctuelle en `.csv` et en
    // degrés tamponnée, une autre couche en degrés non citée, une dizaine de couches.
    assert!(annecy > 0);
}

#[test]
fn a_project_whose_layers_are_all_in_degrees_is_in_metres_and_is_the_target() {
    // Après 11.23 : aucun projet réel n'est en EPSG:4326 ; quand toutes les couches vecteur
    // sont en degrés, la reprojection vise le système du projet (Lambert-93 ou UTM).
    let mut targets = HashSet::new();
    for e in valid(reprojection_avant_analyse, 800) {
        let vectors: Vec<&Value> = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["kind"] == "vector")
            .collect();
        if !vectors.iter().all(|l| l["epsg"] == 4326) {
            continue;
        }
        let project = e.inventory["project"]["epsg"].as_u64().unwrap();
        assert_ne!(project, 4326, "{}", e.request);
        assert_eq!(
            e.expected["calls"][0]["params"]["target_epsg"], project,
            "{}",
            e.request
        );
        targets.insert(project);
    }
    assert!(targets.contains(&2154) && targets.len() > 1, "{targets:?}");
}

#[test]
fn a_metric_analysis_on_a_layer_already_in_metres_reprojects_nothing() {
    // Second essai de 11.23 (constat S07) : la couche analysée est en mètres, une autre
    // couche de l'inventaire est en degrés ; le plan n'a aucun `data.reproject`.
    let (mut buffers, mut searches, mut utm) = (0, 0, 0);
    for e in valid(analyse_couche_metrique, 400) {
        let calls = e.expected["calls"].as_array().unwrap();
        assert!(
            calls.iter().all(|c| c["command"] != "data.reproject"),
            "{}",
            e.request
        );
        let first = calls[0]["params"]["layer_id"].as_str().unwrap();
        let epsg = layer_of(&e, first)["epsg"].as_u64();
        // L'`epsg` de la couche analysée reste à l'inventaire, dans un système en mètres.
        assert!(
            matches!(epsg, Some(2154 | 32631 | 32632)),
            "{epsg:?} : {}",
            e.request
        );
        if epsg != Some(2154) {
            utm += 1;
        }
        let degrees = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["epsg"] == 4326)
            .count();
        assert_eq!(degrees, 1, "{}", e.request);
        match calls[0]["command"].as_str().unwrap() {
            "analysis.buffer" if calls.len() == 1 => buffers += 1,
            _ => searches += 1,
        }
        let r = e.request.to_lowercase();
        assert!(!r.contains("reproj") && !r.contains("epsg"), "{r}");
    }
    assert!(buffers > 0 && searches > 0 && utm > 0);
}

#[test]
fn step_references_are_shifted_by_the_inserted_reprojection() {
    let mut plan = json!([{"params": {"layer_id": "step:1.layer_id", "dem": "step:12",
            "list": ["step:2.point", "stepper", "x"]}}]);
    shift_steps(&mut plan, 1);
    assert_eq!(
        plan,
        json!([{"params": {"layer_id": "step:2.layer_id", "dem": "step:13",
            "list": ["step:3.point", "stepper", "x"]}}])
    );
}
