use super::*;

#[test]
fn with_two_dems_the_request_names_the_one_the_plan_cites() {
    let examples = geometry_examples(terrain_autre_systeme);
    let mut pairs = 0;
    for e in &examples {
        let dems: Vec<&Value> = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| {
                let id = l["layer_id"].as_str().unwrap();
                l["kind"] == "raster" && ["mnt", "MNT", "Mod"].iter().any(|p| id.starts_with(p))
            })
            .collect();
        if dems.len() < 2 {
            continue;
        }
        pairs += 1;
        let calls = e.expected["calls"].as_array().unwrap();
        let cited = calls[calls.len() - 1]["params"]["dem"].as_str().unwrap();
        let layer = dems
            .iter()
            .find(|l| l["source"] == cited)
            .expect("MNT cité absent");
        let name = layer["name"].as_str().unwrap();
        // « MNT 5 m » ou « mnt_5m_vallee » : « à 5 m », « de 5 m », ou le nom entre guillemets.
        let res: String = name
            .split(|c: char| !c.is_ascii_digit())
            .find(|d| !d.is_empty())
            .unwrap()
            .to_string();
        // Le fichier n'est pas l'identifiant : le plan cite la `source`.
        assert!(!layer["layer_id"]
            .as_str()
            .unwrap()
            .starts_with(cited.rsplit('/').next().unwrap().trim_end_matches(".tif")));
        assert!(
            e.request.contains(&format!("« {name} »"))
                || e.request.contains(&format!("à {res} m"))
                || e.request.contains(&format!("de {res} m")),
            "{}",
            e.request
        );
        let other = dems.iter().find(|l| l["source"] != cited).unwrap();
        assert!(
            !e.request.contains(other["name"].as_str().unwrap()),
            "{}",
            e.request
        );
    }
    assert!(pairs > 0, "aucun exemple à deux MNT");
    assert!(examples
        .iter()
        .any(|e| e.request.starts_with("Qu'est-ce qu'on voit depuis")));
    assert!(examples
        .iter()
        .any(|e| e.request.starts_with("Que voit-on depuis")));
}

#[test]
fn an_unopened_dem_of_the_folder_is_never_the_one_cited() {
    // C02 et K02 d'`epic11_reel` (2026-11-08) : un MNT du dossier non ouvert, que la phrase
    // ne désigne pas ; le plan cite le MNT ouvert.
    let mut seen = 0;
    for family in [champ_de_vision, points_hauts, champ_de_vision_cumule] {
        for e in valid(family, 300) {
            let files: Vec<&str> = e.inventory["unloaded_files"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|f| f["path"].as_str())
                .collect();
            if files.is_empty() {
                continue;
            }
            // La phrase ne désigne pas le MNT non ouvert.
            for f in &files {
                let stem = f.rsplit('/').next().unwrap().trim_end_matches(".tif");
                assert!(!e.request.contains(stem), "{}", e.request);
            }
            let Some(calls) = e.expected["calls"].as_array() else {
                continue;
            };
            seen += 1;
            let dem = calls[calls.len() - 1]["params"]["dem"].as_str().unwrap();
            assert!(!files.contains(&dem), "{}", e.request);
            assert!(e.inventory["layers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["source"] == dem));
        }
    }
    assert!(seen > 0, "aucun MNT non ouvert");
}

#[test]
fn a_cost_distance_with_sources_of_another_system_copies_them_as_written() {
    // 11.23 (décision 3 du changement de cap du 2026-11-08) : des sources écrites dans un
    // autre système que le raster de coût sont recopiées telles quelles, le noyau les
    // convertit ; plus aucune question sur leur système.
    let registry = cassini_core::registry::Registry::standard();
    let mut foreign = 0;
    for e in valid(cout_cumule, 600) {
        if let Some(q) = e.expected["question"].as_str() {
            assert!(!q.contains("EPSG:"), "{q}");
            continue;
        }
        assert_eq!(commands(&e), ["terrain.cost_distance"], "{}", e.request);
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
        let sources = call(&e, 0)["params"]["sources"].as_array().unwrap().clone();
        if let Some(epsg) = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["source"] == call(&e, 0)["params"]["cost"])
            .and_then(|l| l["epsg"].as_u64())
        {
            foreign += usize::from(sources.iter().any(|s| s["epsg"] != epsg));
        }
        assert!(sources.iter().all(|s| s["epsg"].is_u64()), "{}", e.request);
    }
    assert!(foreign > 0);
}

#[test]
fn a_terrain_point_in_another_system_is_copied_as_written() {
    // 11.23 (décision 3 du changement de cap du 2026-11-08) : un point WGS84, UTM d'une autre
    // zone ou Lambert-93 sur un MNT en UTM est recopié tel qu'écrit, sans
    // `data.transform_point` : le noyau complète le plan (11.22). Une référence MGRS, qui
    // n'est pas un `Point`, garde `coord.convert` puis `data.transform_point` vers le système
    // du MNT, et la commande prend `step:k.point`.
    let examples = geometry_examples(terrain_autre_systeme);
    let mut seen = std::collections::BTreeSet::new();
    let mut mixed = 0;
    for e in &examples {
        let r = &e.request;
        let names = commands(e);
        let last = call(e, names.len() - 1);
        assert!(
            ["terrain.viewshed", "terrain.line_of_sight"].contains(&names[names.len() - 1]),
            "{r}"
        );
        let dem = cited_dem_of(e, last);
        let epsg = dem["epsg"].as_u64();
        let mgrs = names.contains(&"coord.convert");
        if !mgrs {
            assert_eq!(names.len(), 1, "{r}");
        }
        for (k, step) in e.expected["calls"].as_array().unwrap().iter().enumerate() {
            let p = &step["params"];
            match step["command"].as_str().unwrap() {
                "data.transform_point" => {
                    // Seulement après une référence MGRS, convertie en WGS84 juste avant.
                    let epsg = epsg.unwrap_or_else(|| panic!("{r}"));
                    assert_eq!(p["target_epsg"], epsg, "{r}");
                    assert_eq!(p["point"], format!("step:{k}.wgs84"), "{r}");
                    assert_eq!(call(e, k - 1)["command"], "coord.convert", "{r}");
                    assert_eq!(call(e, k - 1)["params"]["to"], json!(["wgs84"]));
                    seen.insert((epsg, 0));
                }
                "coord.convert" => assert!(p["mgrs"].is_string(), "{r}"),
                _ => {
                    let mut systems = Vec::new();
                    for key in ["observer", "target"] {
                        let Some(point) = p.get(key) else { continue };
                        if mgrs {
                            assert!(point.as_str().is_some_and(|s| s.starts_with("step:")));
                        } else {
                            let from = point["epsg"].as_u64().unwrap_or_else(|| panic!("{r}"));
                            systems.push(from);
                        }
                    }
                    if let (Some(epsg), Some(from)) = (epsg, systems.first()) {
                        // L'observateur est toujours dans un autre système que le MNT.
                        assert_ne!(*from, epsg, "{r}");
                        seen.insert((epsg, *from));
                        mixed += usize::from(systems.get(1) == Some(&epsg));
                    }
                }
            }
        }
    }
    assert!(
        mixed > 0,
        "aucune ligne de vue vers un point du système du MNT"
    );
    for pair in [
        (2154, 4326),
        (2154, 32631),
        (2154, 32632),
        (2154, 0),
        (32631, 32632),
        (32632, 32631),
        (32631, 2154),
        (32632, 2154),
        (32632, 4326),
        (32631, 0),
    ] {
        assert!(seen.contains(&pair), "{pair:?} : {seen:?}");
    }
}

/// Le MNT cité par l'étape de terrain `last`.
pub(super) fn cited_dem_of<'a>(e: &'a Example, last: &Value) -> &'a Value {
    let dem = last["params"]["dem"].as_str().unwrap();
    e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "raster" && l["source"] == dem)
        .unwrap_or_else(|| panic!("MNT « {dem} » absent : {}", e.request))
}

#[test]
fn raster_polygonization_is_planned_from_the_raster_source() {
    // Ticket 37 : le raster par son `source`, ou `step:1` après un reclassement ; la bande n'est
    // posée que si la demande l'écrit ; un raster absent donne la question, jamais un plan.
    let examples = valid(vectorisation_raster, 300);
    let (mut plain, mut banded, mut chained, mut asked) = (0, 0, 0, 0);
    for e in &examples {
        if e.expected.get("calls").is_none() {
            asked += 1;
            continue;
        }
        let calls = e.expected["calls"].as_array().unwrap();
        let last = calls.last().unwrap();
        assert_eq!(last["command"], "raster.polygonize", "{}", e.request);
        let params = &last["params"];
        let raster = params["raster"].as_str().unwrap();
        match calls.len() {
            1 => {
                assert!(
                    e.inventory["layers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|l| l["kind"] == "raster" && l["source"] == raster),
                    "raster « {raster} » absent : {}",
                    e.request
                );
                match params.get("band") {
                    Some(band) => {
                        banded += 1;
                        assert!(
                            e.request.contains(&format!("bande {band}")),
                            "{}",
                            e.request
                        );
                    }
                    None => {
                        plain += 1;
                        assert!(!e.request.contains("bande"), "{}", e.request);
                    }
                }
            }
            _ => {
                chained += 1;
                assert_eq!(raster, "step:1", "{}", e.request);
                assert_eq!(calls[0]["command"], "raster.reclassify", "{}", e.request);
            }
        }
    }
    assert!(plain > 0 && banded > 0 && chained > 0 && asked > 0);
}

#[test]
fn raster_alignment_is_planned_from_the_two_sources() {
    // Ticket 38 : le raster et le MNT par leur `source` ; `resampling` seulement quand la demande
    // écrit la méthode ; un raster absent donne la question, jamais un plan.
    let examples = valid(alignement_raster, 300);
    let (mut plain, mut bilinear, mut nearest, mut asked) = (0, 0, 0, 0);
    for e in &examples {
        if e.expected.get("calls").is_none() {
            asked += 1;
            continue;
        }
        let calls = e.expected["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{}", e.request);
        assert_eq!(calls[0]["command"], "raster.align", "{}", e.request);
        let params = &calls[0]["params"];
        let layers = e.inventory["layers"].as_array().unwrap();
        for key in ["raster", "reference"] {
            let source = params[key].as_str().unwrap();
            assert!(
                layers
                    .iter()
                    .any(|l| l["kind"] == "raster" && l["source"] == source),
                "raster « {source} » absent : {}",
                e.request
            );
        }
        assert_ne!(params["raster"], params["reference"], "{}", e.request);
        let r = e.request.to_lowercase();
        match params.get("resampling").and_then(|v| v.as_str()) {
            Some("bilinear") => {
                bilinear += 1;
                assert!(r.contains("bilinéaire"), "{}", e.request);
            }
            Some("nearest") => {
                nearest += 1;
                assert!(
                    r.contains("plus proche voisin") || r.contains("sans interpoler"),
                    "{}",
                    e.request
                );
            }
            _ => {
                plain += 1;
                assert!(
                    !r.contains("bilinéaire") && !r.contains("interpol"),
                    "{}",
                    e.request
                );
            }
        }
    }
    assert!(plain > 0 && bilinear > 0 && nearest > 0 && asked > 0);
}

#[test]
fn contour_lines_are_planned_with_the_written_interval() {
    // Ticket 26 : le MNT par son `source`, l'équidistance écrite dans la demande, jamais devinée.
    let examples = valid(courbes_de_niveau, 300);
    let (mut metres, mut km) = (0, 0);
    for e in &examples {
        let calls = e.expected["calls"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{}", e.request);
        assert_eq!(calls[0]["command"], "raster.contour", "{}", e.request);
        let params = &calls[0]["params"];
        let raster = params["raster"].as_str().unwrap();
        assert!(
            e.inventory["layers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["kind"] == "raster" && l["source"] == raster),
            "MNT « {raster} » absent : {}",
            e.request
        );
        let r = e.request.replace(',', ".").to_lowercase();
        let value = params["interval"]["value"].as_f64().unwrap();
        let written = format!("{}", value);
        assert!(r.contains(&written), "{written} absent : {}", e.request);
        match params["interval"]["unit"].as_str().unwrap() {
            "m" => metres += 1,
            _ => {
                km += 1;
                assert!(r.contains("km"), "{}", e.request);
            }
        }
    }
    assert!(metres > 0 && km > 0);
}

#[test]
fn statistics_of_a_raster_per_zone_are_planned() {
    // Ticket 12 : l'altitude par zone vise le MNT par son `source` ; la pente par zone est
    // `terrain.slope` puis la statistique de `step:1`, avec l'unité de la pente.
    let examples = valid(statistiques_raster_par_zone, 800);
    let (mut altitude, mut slope, mut two, mut labelled, mut short) = (0, 0, 0, 0, 0);
    let mut refused = 0;
    for e in &examples {
        if e.expected["kind"] == "refusal" {
            // La part visible d'un champ de vision par zone : refus entier, MNT présent.
            refused += 1;
            assert_eq!(e.expected, refusal(NO_VISIBILITY_STATS), "{}", e.request);
            assert!(
                e.request.to_lowercase().contains("champ de vision"),
                "{}",
                e.request
            );
            assert!(has_theme(e, "mnt"), "MNT présent : {}", e.request);
            continue;
        }
        let calls = e.expected["calls"].as_array().unwrap();
        let last = calls.last().unwrap();
        assert_eq!(last["command"], "raster.zonal_statistics", "{}", e.request);
        assert!(has_theme(e, "mnt"), "MNT présent : {}", e.request);
        assert!(
            ["communes", "quartiers"].iter().any(|z| has_theme(e, z)),
            "{}",
            e.request
        );
        let params = &last["params"];
        let raster = params["raster"].as_str().unwrap();
        let r = e.request.to_lowercase();
        if calls.len() == 2 {
            slope += 1;
            assert_eq!(calls[0]["command"], "terrain.slope", "{}", e.request);
            assert_eq!(raster, "step:1", "{}", e.request);
            // L'unité de la pente est écrite dans la demande et redite par `unit`.
            let (unit, tokens): (&str, &[&str]) = match calls[0]["params"]["unit"].as_str() {
                Some("degrees") => ("°", &["degrés", "°"]),
                _ => ("%", &["pourcentage", "%", "pour cent"]),
            };
            assert_eq!(params["unit"], unit, "{}", e.request);
            assert!(tokens.iter().any(|t| r.contains(t)), "{}", e.request);
            let dem = calls[0]["params"]["dem"].as_str().unwrap();
            assert!(
                e.inventory["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["kind"] == "raster" && l["source"] == dem),
                "MNT « {dem} » absent : {}",
                e.request
            );
        } else {
            altitude += 1;
            assert_eq!(calls.len(), 1, "{}", e.request);
            // Le MNT est cité par sa source, copiée de l'inventaire, jamais par un identifiant.
            assert!(
                e.inventory["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["kind"] == "raster" && l["source"] == raster),
                "MNT « {raster} » absent : {}",
                e.request
            );
            assert!(params.get("unit").is_none(), "{}", e.request);
        }
        if params.get("label_field").is_some() {
            labelled += 1;
        }
        // Jamais les tournures de S15 et S23 (mesurées à part dans `plan_reel`).
        assert!(!r.starts_with("donne-moi"), "{}", e.request);
        assert!(!r.contains("moyenne et maximale"), "{}", e.request);
        assert!(
            !(r.starts_with("calcule la pente") && r.contains(" puis sa moyenne par ")),
            "{}",
            e.request
        );
        assert!(!r.starts_with("fais la pente, puis"), "{}", e.request);
        if RASTER_STATS
            .iter()
            .filter(|stat| r.contains(&format!(" {stat} ")) || r.contains(&format!(" et {stat}")))
            .count()
            >= 2
        {
            two += 1;
        }
        if !r.contains(", puis") && !r.contains(" et sa ") {
            short += 1;
        }
    }
    assert!(altitude > 0 && slope > 0 && two > 0 && labelled > 0 && refused > 0);
    // Les demandes courtes, à une seule proposition, dominent.
    assert!(2 * short > examples.len(), "{short}/{}", examples.len());
    // L'altitude (le cas du jeu de phrases réelles) pèse plus que la pente.
    assert!(altitude > slope, "{altitude} {slope}");
}

#[test]
fn the_statistics_of_a_raster_are_no_longer_refused() {
    // Depuis le ticket 12 la commande est au registre : aucune famille ne dit plus
    // qu'aucune commande ne calcule de statistiques sur un raster.
    let registry = cassini_core::registry::Registry::standard();
    assert!(registry.spec("raster.zonal_statistics").is_some());
    for make in [
        refus as fn(&mut Rng) -> Option<Example>,
        refus_hors_registre,
    ] {
        let mut rng = Rng::new(5);
        for _ in 0..1500 {
            let Some(e) = make(&mut rng) else {
                continue;
            };
            let reason = e.expected["reason"].as_str().unwrap_or("");
            assert!(
                !reason.contains("statistiques sur un raster"),
                "{}",
                e.request
            );
        }
    }
}
