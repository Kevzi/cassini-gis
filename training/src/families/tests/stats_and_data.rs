use super::*;

/// Le thème d'une couche de l'inventaire, par le préfixe de son identifiant.
pub(super) fn theme_of(id: &str) -> &'static Theme {
    THEMES
        .iter()
        .find(|t| {
            t.slugs.iter().any(|s| {
                id.strip_prefix(&format!("{s}_"))
                    .is_some_and(|rest| rest.chars().all(|c| c == '_' || c.is_ascii_hexdigit()))
            })
        })
        .unwrap_or_else(|| panic!("{id} sans thème"))
}

pub(super) fn field_names(layer: &Value) -> Vec<&str> {
    layer["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

#[test]
fn a_nearest_neighbour_request_gives_two_different_layers_and_a_limit_only_when_written() {
    let (mut limited, mut free) = (0, 0);
    for e in valid(plus_proche_voisin, 600) {
        assert_eq!(commands(&e), ["analysis.nearest"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        assert_ne!(p["layer_id"], p["target_layer_id"], "{}", e.request);
        if p.get("max_distance").is_some() {
            limited += 1;
            assert!(e.request.contains("à moins d"), "{}", e.request);
        } else {
            free += 1;
            assert!(!e.request.contains("à moins d"), "{}", e.request);
        }
    }
    assert!(limited > 50 && free > 100, "{limited} {free}");
}

#[test]
fn a_distance_matrix_request_names_two_point_layers_with_their_labels_and_neighbors_only_when_written(
) {
    let (mut limited, mut free) = (0, 0);
    for e in valid(matrice_de_distances, 600) {
        assert_eq!(commands(&e), ["analysis.distance_matrix"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        assert_ne!(p["layer_id"], p["target_layer_id"], "{}", e.request);
        for (layer, field) in [
            ("layer_id", "label_field"),
            ("target_layer_id", "target_label_field"),
        ] {
            let layer = layer_of(&e, p[layer].as_str().unwrap());
            assert!(
                field_names(layer).contains(&p[field].as_str().unwrap()),
                "{}",
                e.request
            );
        }
        match p.get("neighbors").and_then(Value::as_u64) {
            Some(k) => {
                limited += 1;
                assert!((2..=5).contains(&k), "{}", e.request);
                assert!(e.request.contains(&format!("les {k} ")), "{}", e.request);
            }
            None => {
                free += 1;
                assert!(!e.request.contains("plus proches"), "{}", e.request);
            }
        }
    }
    assert!(limited > 50 && free > 100, "{limited} {free}");
}

#[test]
fn a_line_length_request_names_the_zones_then_the_lines_and_an_unit_only_when_written() {
    let (mut km, mut m, mut none) = (0, 0, 0);
    for e in valid(longueurs_par_zone, 600) {
        assert_eq!(commands(&e), ["analysis.sum_line_lengths"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        assert_ne!(p["layer_id"], p["lines_layer_id"], "{}", e.request);
        match p.get("unit").and_then(Value::as_str) {
            Some("km") => {
                km += 1;
                assert!(e.request.contains("kilomètres"), "{}", e.request);
            }
            Some(_) => {
                m += 1;
                assert!(e.request.contains("en mètres"), "{}", e.request);
            }
            None => {
                none += 1;
                assert!(
                    !e.request.contains("kilomètres") && !e.request.contains("en mètres"),
                    "{}",
                    e.request
                );
            }
        }
        if let Some(label) = p.get("label_field").and_then(Value::as_str) {
            let zones = layer_of(&e, p["layer_id"].as_str().unwrap());
            assert!(field_names(zones).contains(&label), "{}", e.request);
        }
    }
    assert!(km > 50 && m > 20 && none > 100, "{km} {m} {none}");
}

#[test]
fn a_shortest_path_request_has_one_call_on_the_roads_with_a_closed_mode_and_two_points() {
    let (mut walk, mut car, mut utm) = (0, 0, 0);
    for e in valid(plus_court_chemin, 600) {
        assert_eq!(commands(&e), ["network.shortest_path"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        let id = p["layer_id"].as_str().unwrap();
        let geometry = layer_of(&e, id)["geometry"].as_str().unwrap();
        assert!(geometry.contains("LineString"), "{}", e.request);
        assert_ne!(p["start"], p["end"], "{}", e.request);
        match p["mode"].as_str().unwrap() {
            "walk" => {
                walk += 1;
                assert!(!e.request.contains("voiture"), "{}", e.request);
            }
            _ => car += 1,
        }
        if e.request.contains("UTM") {
            utm += 1;
            let code = p["start"]["epsg"].as_u64().unwrap();
            assert!(code == 32631 || code == 32632, "{}", e.request);
            assert_eq!(p["start"]["epsg"], p["end"]["epsg"], "{}", e.request);
        }
        assert!(p.get("network").is_none(), "{}", e.request);
    }
    assert!(walk > 100 && car > 100 && utm > 100, "{walk} {car} {utm}");
}

#[test]
fn a_travel_time_request_is_a_shortest_path_and_never_a_refusal() {
    // Bogue 19 : `network.shortest_path` rend la durée du trajet ; la demander est le même plan
    // que le plus court chemin, et `refus_fonction_absente` ne la refuse plus.
    let asks_duration = |r: &str| {
        let r = r.to_lowercase();
        r.contains("durée") || r.contains("combien de temps")
    };
    let mut timed = 0;
    for e in valid(plus_court_chemin, 500) {
        assert_eq!(commands(&e), ["network.shortest_path"], "{}", e.request);
        timed += usize::from(asks_duration(&e.request));
    }
    assert!(timed > 0, "{timed}");
    for e in valid(refus_fonction_absente, 1500) {
        if e.expected["kind"] == "refusal" {
            assert!(!asks_duration(&e.request), "{}", e.request);
        }
    }
}

#[test]
fn a_titled_pdf_export_may_name_a_layer_and_gives_the_scale_only_when_written() {
    let (mut scaled, mut bare) = (0, 0);
    for e in valid(export_pdf_titre_thematique, 600) {
        assert_eq!(commands(&e), ["layout.export_pdf"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        let title = p["title"].as_str().unwrap();
        assert!(e.request.contains(title), "{}", e.request);
        assert_ne!(title, "Réseau routier", "titre de la phrase EU13");
        if p.get("scale").is_some() {
            scaled += 1;
            assert!(
                e.request.chars().any(|c| c.is_ascii_digit()),
                "{}",
                e.request
            );
        } else {
            bare += 1;
            assert!(
                !e.request.chars().any(|c| c.is_ascii_digit()),
                "{}",
                e.request
            );
        }
    }
    assert!(scaled > 150 && bare > 80, "{scaled} {bare}");
}

pub(super) fn has_field(e: &Example, layer: &str, field: &str) -> bool {
    layer_of(e, layer)["fields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["name"] == field)
}

#[test]
fn an_area_request_has_a_closed_unit_and_a_filter_only_in_the_unit_it_writes() {
    let (mut m2, mut ha, mut filtered) = (0, 0, 0);
    for e in valid(surface_des_entites, 600) {
        let p = &call(&e, 0)["params"];
        let unit = p["unit"].as_str().unwrap();
        match unit {
            "m2" => m2 += 1,
            _ => {
                assert_eq!(unit, "ha", "{}", e.request);
                ha += 1;
            }
        }
        if commands(&e).len() == 2 {
            filtered += 1;
            assert_eq!(
                commands(&e),
                ["analysis.area", "analysis.select_by_attribute"]
            );
            let s = &call(&e, 1)["params"];
            assert_eq!(s["layer_id"], "step:1.layer_id", "{}", e.request);
            assert_eq!(s["field"], format!("area_{unit}"), "{}", e.request);
            let digits: String = e.request.chars().filter(char::is_ascii_digit).collect();
            assert_eq!(digits, s["value"].as_str().unwrap(), "{}", e.request);
            // Un filtre vise le champ que la commande ajoute, jamais un champ de surface
            // que la couche aurait déjà.
            let id = p["layer_id"].as_str().unwrap();
            assert!(!has_field(&e, id, "surface_m2"), "{}", e.request);
        } else {
            assert_eq!(commands(&e), ["analysis.area"], "{}", e.request);
        }
    }
    assert!(
        m2 > 100 && ha > 100 && filtered > 100,
        "{m2} {ha} {filtered}"
    );
}

#[test]
fn a_statistics_request_names_a_text_field_and_a_number_field_of_the_same_layer() {
    let (mut counted, mut summed) = (0, 0);
    for e in valid(statistiques_par_categorie, 600) {
        assert_eq!(commands(&e), ["analysis.statistics_by_category"]);
        let p = &call(&e, 0)["params"];
        let id = p["layer_id"].as_str().unwrap();
        let category = layer_of(&e, id)["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == p["category_field"])
            .unwrap_or_else(|| panic!("{}", e.request));
        assert_eq!(category["type"], "string", "{}", e.request);
        match p.get("sum_field") {
            Some(sum) => {
                summed += 1;
                assert!(has_field(&e, id, sum.as_str().unwrap()), "{}", e.request);
            }
            None => counted += 1,
        }
    }
    assert!(counted > 100 && summed > 50, "{counted} {summed}");
}

#[test]
fn a_geocoding_request_names_both_files_and_chains_layer_add_on_the_result_only_when_asked() {
    let (mut plain, mut mapped, mut postcode, mut city) = (0, 0, 0, 0);
    for e in valid(geocodage_ban, 600) {
        let p = &call(&e, 0)["params"];
        assert_eq!(call(&e, 0)["command"], "geocode.ban");
        assert!(
            e.request.contains(p["addresses"].as_str().unwrap()),
            "{}",
            e.request
        );
        assert!(
            e.request.contains(p["address_field"].as_str().unwrap()),
            "{}",
            e.request
        );
        let ban = p["ban"].as_str().unwrap();
        let dep = ban.strip_prefix("donnees/adresses-").unwrap();
        let dep = dep.strip_suffix(".csv").unwrap();
        assert!(e.request.contains(dep), "{}", e.request);
        postcode += usize::from(p.get("postcode_field").is_some());
        city += usize::from(p.get("city_field").is_some());
        if commands(&e).len() == 2 {
            mapped += 1;
            assert_eq!(call(&e, 1)["command"], "layer.add");
            assert_eq!(call(&e, 1)["params"]["x_field"], "step:1.x_field");
            assert_eq!(call(&e, 1)["params"]["path"], "step:1.path");
        } else {
            plain += 1;
        }
    }
    assert!(plain > 100 && mapped > 100, "{plain} {mapped}");
    assert!(postcode > 100 && city > 30, "{postcode} {city}");
}

#[test]
fn an_atlas_request_covers_a_layer_or_a_subset_and_labels_only_when_the_name_is_asked() {
    let (mut labelled, mut subset, mut titled) = (0, 0, 0);
    for e in valid(atlas_pdf, 600) {
        let last = commands(&e).len() - 1;
        assert_eq!(commands(&e)[last], "layout.export_atlas", "{}", e.request);
        let p = &call(&e, last)["params"];
        let title = p["title"].as_str().unwrap();
        if !title.starts_with("Atlas des ") {
            titled += 1;
            assert!(e.request.contains(title), "{}", e.request);
        }
        assert_eq!(
            p.get("label_field").is_some(),
            e.request.contains("le nom"),
            "{}",
            e.request
        );
        labelled += usize::from(p.get("label_field").is_some());
        if last == 1 {
            subset += 1;
            assert_eq!(call(&e, 0)["command"], "analysis.select_by_attribute");
            assert_eq!(p["coverage_layer_id"], "step:1.layer_id");
        } else {
            let id = p["coverage_layer_id"].as_str().unwrap();
            assert!(layer_of(&e, id)["geometry"].as_str().is_some());
        }
    }
    assert!(
        labelled > 200 && subset > 100 && titled > 100,
        "{labelled} {subset} {titled}"
    );
}

#[test]
fn a_network_preparation_works_on_the_roads_and_writes_its_tolerance_and_its_isochrone() {
    let (mut tolerance, mut isochrone) = (0, 0);
    for e in valid(preparation_reseau, 600) {
        assert_eq!(call(&e, 0)["command"], "network.prepare");
        let p = &call(&e, 0)["params"];
        let id = p["layer_id"].as_str().unwrap();
        assert!(layer_of(&e, id)["geometry"]
            .as_str()
            .unwrap()
            .contains("LineString"));
        if let Some(t) = p.get("tolerance") {
            tolerance += 1;
            assert_eq!(t["unit"], "m");
            assert!(e.request.contains(&t["value"].to_string()), "{}", e.request);
        }
        if commands(&e).len() == 2 {
            isochrone += 1;
            assert_eq!(call(&e, 1)["command"], "analysis.isochrone");
            assert_eq!(call(&e, 1)["params"]["layer_id"], "step:1.layer_id");
        }
    }
    assert!(
        tolerance > 150 && isochrone > 100,
        "{tolerance} {isochrone}"
    );
}

#[test]
fn a_difference_request_takes_a_polygon_layer_minus_another_or_a_selection_of_zones() {
    let (mut two_layers, mut zones) = (0, 0);
    for e in valid(difference_de_couches, 600) {
        let last = commands(&e).len() - 1;
        assert_eq!(commands(&e)[last], "analysis.difference", "{}", e.request);
        let p = &call(&e, last)["params"];
        let first = p["layer_id"].as_str().unwrap();
        assert_ne!(first, p["overlay_layer_id"], "{}", e.request);
        assert!(layer_of(&e, first)["geometry"]
            .as_str()
            .unwrap()
            .contains("Polygon"));
        if last == 1 {
            zones += 1;
            assert_eq!(call(&e, 0)["command"], "analysis.select_by_attribute");
            assert_eq!(p["overlay_layer_id"], "step:1.layer_id");
        } else {
            two_layers += 1;
            let other = p["overlay_layer_id"].as_str().unwrap();
            assert!(layer_of(&e, other)["geometry"]
                .as_str()
                .unwrap()
                .contains("Polygon"));
        }
    }
    assert!(two_layers > 200 && zones > 100, "{two_layers} {zones}");
}

#[test]
fn a_table_join_cites_a_geometry_free_table_and_a_key_field_of_each_side() {
    let (mut same, mut different) = (0, 0);
    for e in valid(jointure_de_tableau, 600) {
        assert_eq!(commands(&e), ["analysis.join_table"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        let layer = p["layer_id"].as_str().unwrap();
        let table = p["table_layer_id"].as_str().unwrap();
        assert_ne!(layer, table);
        assert!(layer_of(&e, table)["geometry"].is_null());
        assert!(
            has_field(&e, layer, p["field"].as_str().unwrap()),
            "{}",
            e.request
        );
        assert!(
            has_field(&e, table, p["table_field"].as_str().unwrap()),
            "{}",
            e.request
        );
        assert!(
            e.request.contains(p["field"].as_str().unwrap()),
            "{}",
            e.request
        );
        if p["field"] == p["table_field"] {
            same += 1;
        } else {
            different += 1;
            assert!(
                e.request.contains(p["table_field"].as_str().unwrap()),
                "{}",
                e.request
            );
        }
    }
    assert!(same > 100 && different > 100, "{same} {different}");
}

#[test]
fn a_dissolve_request_groups_by_one_or_two_text_fields_of_the_layer() {
    let (mut one, mut two) = (0, 0);
    for e in valid(fusion_par_champ, 600) {
        assert_eq!(commands(&e), ["analysis.dissolve"], "{}", e.request);
        let p = &call(&e, 0)["params"];
        let fields = p["fields"].as_array().unwrap();
        let layer = layer_of(&e, p["layer_id"].as_str().unwrap());
        for f in fields {
            assert!(
                field_names(layer).contains(&f.as_str().unwrap()),
                "{}",
                e.request
            );
        }
        if fields.len() == 1 {
            one += 1;
        } else {
            two += 1;
            assert!(e.request.contains(" et "), "{}", e.request);
        }
    }
    assert!(one > 200 && two > 3, "{one} {two}");
}

#[test]
fn a_weighted_count_names_a_numeric_field_of_the_points_and_the_others_do_not() {
    let (mut weighted, mut plain) = (0, 0);
    for e in valid(decompte_par_zone, 1500) {
        let p = &call(&e, 0)["params"];
        assert_eq!(call(&e, 0)["command"], "analysis.count_points_in_polygon");
        let Some(weight) = p.get("weight_field").and_then(Value::as_str) else {
            assert!(!e.request.contains("capacité"), "{}", e.request);
            plain += 1;
            continue;
        };
        weighted += 1;
        let points = layer_of(&e, p["points_layer_id"].as_str().unwrap());
        assert!(field_names(points).contains(&weight), "{}", e.request);
        assert!(e.request.contains("capacité"), "{}", e.request);
    }
    assert!(weighted > 100 && plain > 800, "{weighted} {plain}");
}

#[test]
fn a_label_field_is_the_name_field_of_the_zones_as_written_never_a_decoy() {
    let (mut names, mut with_decoys, mut labelled, mut wide) = (HashSet::new(), 0, 0, 0);
    for e in valid(decompte_par_zone, 1500) {
        let p = &call(&e, 0)["params"];
        let Some(label) = p.get("label_field").and_then(Value::as_str) else {
            continue;
        };
        labelled += 1;
        let zones = layer_of(&e, p["layer_id"].as_str().unwrap());
        let fields = field_names(zones);
        assert!(fields.contains(&label), "{}", e.request);
        // Le nom du champ vient du pool commun, jamais du thème (`nom_commune`).
        assert!(
            crate::inventories::NAME_FIELDS.contains(&label),
            "{label} : {}",
            e.request
        );
        names.insert(label.to_string());
        // Leurres seuls : le code INSEE propre aux communes n'en est pas un, et une couche
        // élargie porte `cleabs` ou `code_postal` en remplissage : elle ne compte pas ici.
        let codes = ["code_postal", "cleabs", "code", "id_source", "identifiant"];
        with_decoys += usize::from(
            fields.len() < crate::inventories::WIDE_MIN
                && fields
                    .iter()
                    .any(|f| *f != label && (f.starts_with(label) || codes.contains(f))),
        );
        // Inventaires larges (2026-11-10) : le nom se prend dans une liste de 15 à 20 champs,
        // où il n'est ni le premier ni le dernier.
        if fields.len() >= crate::inventories::WIDE_MIN {
            wide += 1;
            let i = fields.iter().position(|f| *f == label).unwrap();
            assert!(i > 0 && i + 1 < fields.len(), "{}", e.request);
        }
    }
    assert!(labelled > 1000, "{labelled}");
    // Communes une fois sur deux, élargies une fois sur deux en plus du tirage commun.
    assert!(wide > 300, "{wide} sur {labelled}");
    assert!(
        names.len() == crate::inventories::NAME_FIELDS.len(),
        "{names:?}"
    );
    assert!(with_decoys > 200, "{with_decoys}");
}

#[test]
fn no_name_field_is_derived_from_the_theme() {
    // Toute couche de tout thème qui a un champ de nom : son nom vient du pool commun, et
    // aucun leurre ne reprend le nom d'un autre champ de la couche (casse comprise).
    let mut rng = Rng::new(7);
    for t in crate::inventories::THEMES {
        if !t.fields.iter().any(|f| f.role == "nom") {
            continue;
        }
        for _ in 0..60 {
            let mut b = Builder::new();
            let layer = b.add(&mut rng, t.key, &["nom"], &[], &[]);
            let name = &layer.field("nom").unwrap().name;
            assert!(
                crate::inventories::NAME_FIELDS.contains(&name.as_str()),
                "{}",
                t.key
            );
            let mut seen = HashSet::new();
            for f in &layer.fields {
                assert!(seen.insert(f.name.to_lowercase()), "{} : {}", t.key, f.name);
            }
        }
    }
}

#[test]
fn a_dissolve_said_in_a_clause_of_its_own_is_kept() {
    let mut apart = 0;
    for make in [tampon as fn(&mut Rng) -> Option<Example>, tampon_filtre] {
        for e in valid(make, 1500) {
            if !DISSOLVE_APART.iter().any(|w| e.request.contains(w)) {
                continue;
            }
            let buffer = e.expected["calls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["command"] == "analysis.buffer")
                .unwrap();
            assert_eq!(buffer["params"]["dissolve"], true, "{}", e.request);
            apart += 1;
        }
    }
    assert!(apart > 20, "{apart}");
}

#[test]
fn a_plural_adjective_among_neighbour_values_selects_its_own_value() {
    let mut seen = 0;
    for e in valid(tampon_filtre, 1500) {
        let p = &call(&e, 0)["params"];
        let layer = layer_of(&e, p["layer_id"].as_str().unwrap());
        let t = theme_of(p["layer_id"].as_str().unwrap());
        let field = layer["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == p["field"])
            .unwrap();
        let listed: Vec<&str> = field["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let plural_of = |value: &str| {
            t.fields.iter().find_map(|f| match &f.kind {
                Kind::Text { values, .. } => values
                    .iter()
                    .find(|v| v.v == value)
                    .and_then(|v| v.adj.map(|(_, pl)| pl)),
                _ => None,
            })
        };
        let Some(pl) = plural_of(p["value"].as_str().unwrap()) else {
            continue;
        };
        if !e.request.contains(&format!("{} {pl}", t.noun.pl)) {
            continue;
        }
        let neighbours: Vec<&&str> = listed
            .iter()
            .filter(|v| **v != p["value"] && plural_of(v).is_some())
            .collect();
        if neighbours.is_empty() {
            continue;
        }
        for n in neighbours {
            let other = plural_of(n).unwrap();
            assert!(
                !e.request.contains(&format!("{} {other}", t.noun.pl)),
                "{}",
                e.request
            );
        }
        seen += 1;
    }
    assert!(seen > 50, "{seen}");
}

#[test]
fn zones_taken_whole_whatever_their_category_are_one_intersection_without_selection() {
    for e in valid(toutes_zones_confondues, 600) {
        assert_eq!(commands(&e), ["analysis.intersect"], "{}", e.request);
        let r = e.request.as_str();
        assert!(
            r.contains("confondu") || r.contains("quel"),
            "{}",
            e.request
        );
        let overlay = layer_of(
            &e,
            call(&e, 0)["params"]["overlay_layer_id"].as_str().unwrap(),
        );
        assert!(
            overlay["fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f.get("values").is_some()),
            "{}",
            e.request
        );
    }
    // Une zone de bruit précise reste une sélection, puis l'intersection.
    let precise = valid(dans_une_zone, 1500)
        .into_iter()
        .filter(|e| {
            theme_of(call(e, 0)["params"]["layer_id"].as_str().unwrap()).key == "zones_bruit"
        })
        .inspect(|e| {
            assert_eq!(
                commands(e),
                ["analysis.select_by_attribute", "analysis.intersect"],
                "{}",
                e.request
            );
        })
        .count();
    assert!(precise > 10, "{precise}");
}

#[test]
fn a_category_of_a_wider_layer_near_a_filtered_reference_keeps_both_selections() {
    let mut seen = 0;
    for e in valid(conditions_multiples, 4000) {
        let first = &call(&e, 0)["params"];
        let Some(id) = first.get("layer_id").and_then(Value::as_str) else {
            continue;
        };
        if call(&e, 0)["command"] != "analysis.select_by_attribute"
            || theme_of(id).key != "equipements_publics"
        {
            continue;
        }
        let value = first["value"].as_str().unwrap();
        let Some((_, noun)) = CATEGORIES.iter().find(|(v, _)| *v == value) else {
            continue;
        };
        if !e.request.contains(noun.pl) {
            continue;
        }
        let c = commands(&e);
        if c.len() >= 4
                && c[..4]
                    == [
                        "analysis.select_by_attribute",
                        "analysis.select_by_attribute",
                        "analysis.buffer",
                        "analysis.intersect",
                    ]
                // Le tampon sur la référence filtrée : les rangs à zone tamponnent une couche.
                && call(&e, 2)["params"]["layer_id"] == step(2)
        {
            assert_eq!(call(&e, 3)["params"]["layer_id"], step(1), "{}", e.request);
            assert_eq!(
                call(&e, 3)["params"]["overlay_layer_id"],
                step(3),
                "{}",
                e.request
            );
            seen += 1;
        }
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn a_reference_named_by_its_proper_name_is_selected_on_its_name_field() {
    let mut seen = 0;
    for e in valid(distance_reference_filtree, 1500) {
        let Some((_, de, name)) = NAMED_PLACES.iter().find_map(|(k, de, names)| {
            names
                .iter()
                .find(|n| e.request.contains(&format!("{de} {}", n.v)))
                .map(|n| (k, de, n.v))
        }) else {
            continue;
        };
        let sel = &call(&e, 0)["params"];
        assert_eq!(
            call(&e, 0)["command"],
            "analysis.select_by_attribute",
            "{de}"
        );
        assert_eq!(sel["operator"], "eq", "{}", e.request);
        assert_eq!(sel["value"], name, "{}", e.request);
        let layer = layer_of(&e, sel["layer_id"].as_str().unwrap());
        let field = layer["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == sel["field"])
            .unwrap_or_else(|| panic!("{}", e.request));
        assert!(
            field["values"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == name),
            "{}",
            e.request
        );
        assert_eq!(call(&e, 1)["command"], "analysis.buffer", "{}", e.request);
        assert_eq!(call(&e, 1)["params"]["layer_id"], step(1), "{}", e.request);
        seen += 1;
    }
    assert!(seen > 30, "{seen}");
}

#[test]
fn two_belongings_of_one_target_keep_the_target_first_in_the_chain() {
    let mut seen = 0;
    for e in valid(conditions_multiples, 4000) {
        let c = commands(&e);
        if c.len() < 3
            || c[..3]
                != [
                    "analysis.select_by_attribute",
                    "analysis.intersect",
                    "analysis.intersect",
                ]
        {
            continue;
        }
        // La première intersection porte la cible elle-même, jamais une étape ni la zone.
        let first = call(&e, 1)["params"]["layer_id"].as_str().unwrap();
        assert!(!first.starts_with("step:"), "{}", e.request);
        assert_ne!(first, call(&e, 0)["params"]["layer_id"], "{}", e.request);
        assert_eq!(call(&e, 2)["params"]["layer_id"], step(2), "{}", e.request);
        seen += 1;
    }
    assert!(seen > 30, "{seen}");
}

#[test]
fn every_cause_after_11_23_is_in_the_default_set() {
    let (examples, _) = crate::generate(crate::DEFAULT_SEED, crate::DEFAULT_COUNT);
    let has = |pred: &dyn Fn(&Example) -> bool| examples.iter().filter(|e| pred(e)).count();
    let label = has(&|e| {
        e.expected["calls"][0]["params"]["label_field"]
            .as_str()
            .is_some_and(|l| crate::inventories::NAME_FIELDS.contains(&l))
    });
    let apart = has(&|e| DISSOLVE_APART.iter().any(|w| e.request.contains(w)));
    let whole = has(&|e| e.family == "toutes_zones_confondues");
    let category = has(&|e| {
        e.family == "conditions_multiples"
            && e.expected["calls"][0]["params"]["layer_id"]
                .as_str()
                .is_some_and(|id| theme_of(id).key == "equipements_publics")
            && e.expected["calls"][1]["command"] == "analysis.select_by_attribute"
    });
    let named = has(&|e| {
        NAMED_PLACES.iter().any(|(_, de, names)| {
            names
                .iter()
                .any(|n| e.request.contains(&format!("{de} {}", n.v)))
        }) && e.expected["calls"][0]["command"] == "analysis.select_by_attribute"
    });
    let belongings = has(&|e| {
        let c = commands(e);
        e.family == "conditions_multiples"
            && c.len() >= 3
            && c[..3]
                == [
                    "analysis.select_by_attribute",
                    "analysis.intersect",
                    "analysis.intersect",
                ]
    });
    let plural = has(&|e| {
        e.family == "tampon_filtre"
            && THEMES.iter().any(|t| {
                adjective_fields(t).iter().any(|f| match &f.kind {
                    Kind::Text { values, .. } => values.iter().any(|v| {
                        v.adj.is_some_and(|(_, pl)| {
                            e.request.contains(&format!("{} {pl}", t.noun.pl))
                        })
                    }),
                    _ => false,
                })
            })
    });
    let counts = [label, apart, whole, category, named, belongings, plural];
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
}

#[test]
fn family_names_are_unique() {
    let mut names: Vec<&str> = FAMILIES.iter().map(|f| f.name).collect();
    names.sort_unstable();
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n);
}

// -- gros projets et couches proches (5.47) ------------------------------------------------
