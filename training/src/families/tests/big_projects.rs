use super::*;

/// Un exemple de `make` posé dans un gros projet de `total` couches, et la sortie brute que
/// `big` a rendue par la vue triée, retirée avec le même tirage.
pub(super) fn big_with_raw(
    make: fn(&mut Rng) -> Option<Example>,
    seed: u64,
    total: usize,
) -> Option<(Example, Example, Value)> {
    let mut rng = Rng::new(seed);
    let base = make(&mut rng)?;
    let mut again = rng.clone();
    let (raw, _) = big_project(&mut again, &base.inventory, &base.request, total)?;
    let wrapped = big(&mut rng, base.clone(), total)?;
    Some((base, wrapped, raw))
}

#[test]
fn a_missing_value_question_in_a_big_project_keeps_its_field_or_is_rejected() {
    // 5.54, séance 3 : la vue triée peut ôter le champ à valeurs que cite la question ;
    // `validate` écarte alors l'exemple, et garde ceux qui le montrent en entier.
    let registry = cassini_core::registry::Registry::standard();
    let (mut kept, mut cut) = (0, 0);
    for seed in 0..1500 {
        let Some((_, e, _)) = big_with_raw(question_valeur_absente, seed, 45) else {
            continue;
        };
        let Some(listed) = &e.listed else {
            continue;
        };
        match crate::validate(&registry, &e) {
            Ok(()) => {
                kept += 1;
                let layer = e.inventory["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|l| l["layer_id"] == listed.layer_id.as_str())
                    .unwrap_or_else(|| panic!("{} absente", listed.layer_id));
                let field = layer["fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|f| f["name"] == listed.field.as_str())
                    .unwrap();
                assert_eq!(field_values(field), listed.values);
                // Le même exemple, le champ ôté par la vue (couche plafonnée) : écarté.
                let mut shorn = e.clone();
                for l in shorn.inventory["layers"].as_array_mut().unwrap() {
                    if l["layer_id"] == listed.layer_id.as_str() {
                        l["fields"]
                            .as_array_mut()
                            .unwrap()
                            .retain(|f| f["name"] != listed.field.as_str());
                    }
                }
                let reason = crate::validate(&registry, &shorn).unwrap_err();
                assert!(reason.contains("champ à valeurs"), "{reason}");
                cut += 1;
            }
            Err(reason) if reason.contains("champ à valeurs") => cut += 1,
            Err(_) => {}
        }
    }
    assert!(kept > 0 && cut > 0, "gardés {kept}, coupés {cut}");
}

#[test]
fn a_big_project_is_the_sorted_view_of_its_raw_inventory() {
    let mut sorted = 0;
    for seed in 0..40 {
        let Some((base, e, raw)) = big_with_raw(tampon, seed, 45) else {
            continue;
        };
        let (view, _) = sorted_view(
            &raw,
            &[],
            &HashSet::new(),
            &LastPlan::default(),
            &base.request,
            &ViewLimits::default(),
        );
        let mut expected = view.inventory;
        expected["unloaded_files"] = base.inventory["unloaded_files"].clone();
        assert_eq!(e.inventory, expected, "{}", e.request);
        assert_eq!(e.family, "gros_projet");
        assert_eq!(e.request, base.request);
        let total = raw["layers"].as_array().unwrap().len();
        assert!((BIG_MIN_LAYERS..=BIG_MAX_LAYERS).contains(&total));
        if e.inventory.get("index").is_some() {
            sorted += 1;
            let keys: Vec<&String> = e.inventory.as_object().unwrap().keys().collect();
            assert_eq!(keys, ["index", "layers", "project", "unloaded_files"]);
            // Le tampon cite la couche par l'identifiant court qu'en montre l'index.
            let id = e.expected["calls"][0]["params"]["layer_id"]
                .as_str()
                .unwrap();
            let index = e.inventory["index"].as_array().unwrap();
            assert!(index.iter().any(|l| l["layer_id"] == id), "{id}");
            assert_eq!(index.len(), total);
        }
    }
    assert!(sorted > 20, "{sorted}");
}

#[test]
fn a_light_project_below_the_threshold_keeps_the_plain_view() {
    let mut rng = Rng::new(3);
    let base = tampon(&mut rng).unwrap();
    let (mut raw, _) = big_project(&mut rng, &base.inventory, &base.request, 20).unwrap();
    for layer in raw["layers"].as_array_mut().unwrap() {
        layer["fields"] = json!([]);
    }
    let (view, _) = sorted_view(
        &raw,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        &base.request,
        &ViewLimits::default(),
    );
    assert!(view.inventory.get("index").is_none());
    assert_eq!(view.inventory["layers"].as_array().unwrap().len(), 20);
}

#[test]
fn ids_of_the_plan_and_of_a_retry_become_the_shown_short_ids() {
    let mut checked = 0;
    for seed in 0..60 {
        let Some((base, e, _)) = big_with_raw(redemande, seed, 30) else {
            continue;
        };
        let shown: HashSet<&str> = e.inventory["index"]
            .as_array()
            .or(e.inventory["layers"].as_array())
            .unwrap()
            .iter()
            .filter_map(|l| l["layer_id"].as_str())
            .collect();
        for call in e.expected["calls"].as_array().unwrap() {
            if let Some(id) = call["params"]["layer_id"].as_str() {
                assert!(id.starts_with("step:") || shown.contains(id), "{id}");
            }
        }
        let (Some(r), Some(r0)) = (&e.retry, &base.retry) else {
            panic!("redemande sans tour rejeté");
        };
        let reg = cassini_core::registry::Registry::standard();
        let plan: cassini_core::plan::Plan = serde_json::from_str(&r.rejected).unwrap();
        let err = reg.check_plan(&plan).unwrap_err();
        assert_eq!(r.errors, [format!("étape {} : {}", err.step, err.message)]);
        assert_eq!(r.errors.len(), r0.errors.len());
        checked += 1;
    }
    assert!(checked > 5, "{checked}");
    // La forme courte : `slug_<4 hex>` garde ses chiffres, `slug_<8 hex>` est montré sur 4.
    let ids: HashMap<String, String> =
        [("gares_ab12cd34".to_string(), "gares_ab12".to_string())].into();
    assert_eq!(
        renamed(
            r#"{"layer_id":"gares_ab12cd34","x":"gares_ab12cd345"}"#,
            &ids
        ),
        r#"{"layer_id":"gares_ab12","x":"gares_ab12cd345"}"#
    );
}

/// Un inventaire trié où `gares_1` n'est que dans l'index, pour juger un plan.
pub(super) fn reduced_gares(expected: Value) -> Example {
    Example {
        family: "essai",
        inventory: json!({
                "index": [{"layer_id": "gares_1", "name": "Gares", "geometry": "Point"},
                    {"layer_id": "parcelles_1", "name": "Parcelles", "geometry": "Polygon"}],
                "layers": [{"layer_id": "parcelles_1", "name": "Parcelles", "kind": "vector"}],
                "project": {}, "unloaded_files": []}),
        request: "Les parcelles à moins de 500 m des gares.".into(),
        expected,
        retry: None,
        focus: vec!["gares_1".into(), "parcelles_1".into()],
        listed: None,
    }
}

#[test]
fn a_useful_layer_left_in_the_index_is_kept_only_as_a_geometry() {
    let registry = cassini_core::registry::Registry::standard();
    let d = json!({"value": 500, "unit": "m"});
    let geometry = reduced_gares(json!({"kind": "calls", "calls": [
            {"command": "analysis.buffer", "params": {"layer_id": "gares_1", "distance": d}},
            {"command": "analysis.intersect",
                "params": {"layer_id": "parcelles_1", "overlay_layer_id": "step:1.layer_id"}}]}));
    assert_eq!(crate::validate(&registry, &geometry), Ok(()));
    let field = reduced_gares(json!({"kind": "calls", "calls": [
            {"command": "analysis.select_by_attribute", "params": {"layer_id": "gares_1",
                "field": "nom", "operator": "eq", "value": "Orly"}}]}));
    let err = crate::validate(&registry, &field).unwrap_err();
    assert!(err.contains("montrée réduite"), "{err}");
    let asked = reduced_gares(question("Quelle gare ?".into()));
    assert!(crate::validate(&registry, &asked).is_err());
}

#[test]
fn a_prompt_beyond_the_bound_is_rejected() {
    let registry = cassini_core::registry::Registry::standard();
    let mut e = reduced_gares(question("Quelle gare ?".into()));
    e.inventory = json!({"layers": [], "project": {}, "unloaded_files": []});
    e.focus.clear();
    assert_eq!(crate::validate(&registry, &e), Ok(()));
    e.request = "gares ".repeat(crate::MAX_PROMPT_CHARS / 6);
    let err = crate::validate(&registry, &e).unwrap_err();
    assert!(err.contains("prompt trop long"), "{err}");
}

#[test]
fn two_close_layers_ask_which_one_unless_the_qualifier_is_said() {
    let examples = valid(couches_proches, 600);
    let (mut asked, mut planned) = (0, 0);
    for e in &examples {
        let layers = e.inventory["layers"].as_array().unwrap();
        let name = |id: &str| {
            layers
                .iter()
                .find(|l| l["layer_id"] == id)
                .and_then(|l| l["name"].as_str())
                .unwrap()
                .to_string()
        };
        if let Some(q) = e.expected["question"].as_str() {
            asked += 1;
            assert!(q.ends_with('?'), "{q}");
            let cited: Vec<&str> = q
                .split('«')
                .skip(1)
                .filter_map(|p| p.split('»').next())
                .collect();
            assert_eq!(cited.len(), 2, "{q}");
            for c in cited {
                assert!(layers.iter().any(|l| l["name"] == c.trim()), "{q}");
            }
            continue;
        }
        planned += 1;
        let id = e.expected["calls"][0]["params"]["layer_id"]
            .as_str()
            .unwrap();
        let chosen = name(id);
        let qualifier = chosen.rsplit(' ').next().unwrap();
        let said = crate::normalize(&e.request);
        assert!(
            said.contains(&crate::normalize(qualifier)),
            "{} → {chosen}",
            e.request
        );
    }
    assert!(
        asked > planned && planned * 5 > examples.len(),
        "{asked} / {planned}"
    );
}

pub(super) fn layer_named<'a>(e: &'a Example, id: &str) -> &'a Value {
    e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["layer_id"] == id)
        .unwrap_or_else(|| panic!("couche {id} absente"))
}

#[test]
fn twin_bdtopo_tables_ask_which_one_unless_the_request_says_it() {
    let examples = valid(jumeaux_bdtopo, 600);
    let (mut asked, mut planned) = (0, 0);
    for e in &examples {
        let layers = e.inventory["layers"].as_array().unwrap();
        if let Some(q) = e.expected["question"].as_str() {
            asked += 1;
            let cited = quoted(q);
            assert_eq!(cited.len(), 2, "{q}");
            for c in &cited {
                assert!(layers.iter().any(|l| l["name"] == c.as_str()), "{q}");
            }
            // Les deux sont des jumelles : leurs noms partagent le mot de la demande.
            let said = crate::normalize(&e.request);
            assert!(
                said.contains("route") || said.contains("voie"),
                "{}",
                e.request
            );
            continue;
        }
        planned += 1;
        let id = e.expected["calls"][0]["params"]["layer_id"]
            .as_str()
            .unwrap();
        let chosen = crate::normalize(layer_named(e, id)["name"].as_str().unwrap());
        let said = crate::normalize(&e.request);
        // La demande lève l'ambiguïté : le tronçon, ou le qualificatif de la table nommée.
        if chosen.contains("troncon") {
            assert!(
                said.contains("troncon") || said.contains("couche"),
                "{said}"
            );
        } else {
            assert!(
                said.contains("nomm") || said.contains("numerot") || said.contains("couche"),
                "{said} → {chosen}"
            );
        }
    }
    assert!(
        asked > planned && planned * 6 > examples.len(),
        "{asked} / {planned}"
    );
}

#[test]
fn a_layer_found_only_by_a_value_gets_the_selection_on_the_table_that_has_it() {
    let examples = valid(couche_par_valeur, 600);
    let (mut asked, mut planned) = (0, 0);
    for e in &examples {
        let said = crate::normalize(&e.request);
        if let Some(q) = e.expected["question"].as_str() {
            asked += 1;
            let cited = quoted(q);
            assert_eq!(cited.len(), 2, "{q}");
            assert!(q.ends_with('?'), "{q}");
            continue;
        }
        planned += 1;
        let select = &e.expected["calls"][0];
        assert_eq!(select["command"], "analysis.select_by_attribute");
        let params = &select["params"];
        let layer = layer_named(e, params["layer_id"].as_str().unwrap());
        let field = layer["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == params["field"])
            .unwrap();
        let value = params["value"].as_str().unwrap();
        assert!(
            field["values"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == value),
            "{value} absente de {field}"
        );
        // La valeur est dite dans la demande, et aucune couche n'en porte le nom.
        let word = crate::normalize(value);
        let stem = word.split(' ').next().unwrap().trim_end_matches('s');
        assert!(said.contains(stem), "{said} / {value}");
        for l in e.inventory["layers"].as_array().unwrap() {
            let name = crate::normalize(l["name"].as_str().unwrap());
            assert!(
                !name.split(' ').any(|w| w.trim_end_matches('s') == stem),
                "{name} / {said}"
            );
        }
        // Aucune autre couche ne porte cette valeur.
        let carriers = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| {
                l["fields"].as_array().unwrap().iter().any(|f| {
                    f["values"]
                        .as_array()
                        .is_some_and(|vs| vs.iter().any(|v| v == value))
                })
            })
            .count();
        assert_eq!(carriers, 1, "{said}");
    }
    assert!(
        asked * 20 > examples.len() && planned > asked,
        "{asked} / {planned}"
    );
}

#[test]
fn the_value_family_never_writes_a_bar_sentence_for_cols() {
    for e in valid(couche_par_valeur, 6000) {
        assert_ne!(e.request, "Trouve les cols.");
    }
}

#[test]
fn a_value_carried_by_two_tables_names_both() {
    for e in valid(couche_par_valeur, 600)
        .iter()
        .filter(|e| e.expected["kind"] == "question")
    {
        let q = e.expected["question"].as_str().unwrap();
        let cited = quoted(q);
        let carrying = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| cited.iter().any(|c| l["name"] == c.as_str()))
            .count();
        assert_eq!(carrying, 2, "{q}");
    }
}

#[test]
fn the_main_layer_is_the_one_with_the_exact_name() {
    let examples = valid(couche_principale, 600);
    let mut exact = 0;
    for e in &examples {
        assert_eq!(e.expected["kind"], "calls");
        let layers = e.inventory["layers"].as_array().unwrap();
        let id = e.expected["calls"][0]["params"]["layer_id"]
            .as_str()
            .unwrap();
        let chosen = crate::normalize(layer_named(e, id)["name"].as_str().unwrap());
        // Un nom contenu dans celui d'une autre couche : la bonne est la plus courte, sauf
        // si la demande dit le qualificatif de la longue.
        let longer = layers.iter().any(|l| {
            let n = crate::normalize(l["name"].as_str().unwrap());
            n != chosen && n.starts_with(&chosen)
        });
        if longer {
            exact += 1;
        } else {
            let said = crate::normalize(&e.request);
            assert!(
                [
                    "associ",
                    "delegu",
                    "hors service",
                    "en projet",
                    "reserve",
                    "temporaire",
                    "verifier"
                ]
                .iter()
                .any(|q| said.contains(q)),
                "{said} → {chosen}"
            );
        }
    }
    assert!(
        exact * 4 >= examples.len() * 3,
        "{exact} / {}",
        examples.len()
    );
}

#[test]
fn the_three_bdtopo_families_stay_in_the_prompt_bound_and_a_big_project() {
    let registry = cassini_core::registry::Registry::standard();
    for (make, name) in [
        (jumeaux_bdtopo as fn(&mut Rng) -> Option<Example>, "jumeaux"),
        (couche_par_valeur, "valeur"),
        (couche_principale, "principale"),
    ] {
        let mut rng = Rng::new(11);
        let (mut kept, mut tried) = (0, 0);
        for _ in 0..300 {
            let Some(base) = make(&mut rng) else { continue };
            tried += 1;
            let total = rng.range(BIG_MIN_LAYERS as u64, BIG_MAX_LAYERS as u64) as usize;
            let Some(big) = big(&mut rng, base, total) else {
                continue;
            };
            if crate::validate(&registry, &big).is_ok() {
                kept += 1;
                assert!(crate::prompt_text(&big).chars().count() <= crate::MAX_PROMPT_CHARS);
            }
        }
        assert!(
            kept * 2 > tried,
            "{name} : {kept} / {tried} gardés en gros projet"
        );
    }
}

#[test]
fn no_filler_doubles_a_bdtopo_table_the_family_already_placed() {
    let mut rng = Rng::new(5);
    let mut seen = 0;
    for i in 0..200 {
        let make = if i % 2 == 0 {
            couche_par_valeur
        } else {
            jumeaux_bdtopo
        };
        let Some(base) = make(&mut rng) else { continue };
        let Some(big) = big(&mut rng, base, 40) else {
            continue;
        };
        // L'index porte toutes les couches : une table y figure une fois, pas deux.
        for table in ["plan_d_eau", "troncon_de_voie_ferree"] {
            let n = big.inventory["index"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["layer_id"].as_str().unwrap().contains(table))
                .count();
            seen += n;
            assert!(n <= 1, "{table} : {n}");
        }
    }
    assert!(seen > 20, "{seen}");
}

#[test]
fn no_civil_theme_slug_hides_a_bdtopo_table_name() {
    // `big_project` écarte un remplissage dont la table est dans l'identifiant d'une couche
    // apprise : aucun thème civil ne doit en porter, sans quoi son tirage changerait.
    for f in crate::inventories::BIG_FILLERS {
        for t in THEMES {
            assert!(
                !t.slugs.iter().any(|s| s.contains(f.table)),
                "{} / {}",
                t.key,
                f.table
            );
        }
    }
}

#[test]
fn no_bdtopo_value_is_also_a_civil_theme_value() {
    // Une demande par valeur ne doit pas viser aussi un champ d'un thème civil.
    let civil: BTreeSet<String> = THEMES
        .iter()
        .flat_map(|t| t.fields.iter())
        .filter_map(|f| match &f.kind {
            Kind::Text { values, .. } => Some(values.iter().map(|v| v.v)),
            _ => None,
        })
        .flatten()
        .flat_map(crate::inventories::plain_words)
        .collect();
    for f in VALUE_FACTS {
        let words = crate::inventories::plain_words(f.value);
        assert!(words.is_disjoint(&civil), "{} : {:?}", f.value, words);
    }
}

#[test]
fn no_big_filler_shares_the_head_noun_of_a_theme() {
    let heads: BTreeSet<String> = THEMES
        .iter()
        .filter_map(|t| crate::inventories::plain_words(t.noun.sg.split(' ').next()?).pop_first())
        .collect();
    for f in crate::inventories::BIG_FILLERS {
        for name in f.names {
            let head = name.split([' ', '\'', '-']).next().unwrap();
            let head = crate::inventories::plain_words(head);
            assert!(head.is_disjoint(&heads), "{name} : {head:?}");
        }
    }
}

#[test]
fn the_mgrs_grid_family_writes_its_interval_and_never_the_core_fields() {
    // Epic 10, entrée 31 : chaque exemple passe `check_plan` ; l'intervalle est écrit, la
    // zone et les carrés jamais (le noyau les fournit).
    for e in valid(carroyage_mgrs, 600) {
        let grid = &e.expected["calls"][0]["params"]["grid"];
        assert_eq!(grid["kind"], "mgrs", "{}", e.request);
        assert!(
            grid.get("epsg").is_none() && grid.get("squares").is_none(),
            "{}",
            e.request
        );
        let km = grid["interval"]["value"].as_u64().unwrap();
        assert!([1, 10, 100].contains(&km), "{}", e.request);
        let r = e.request.to_lowercase();
        assert!(r.contains("mgrs") || r.contains("usng"), "{}", e.request);
        let written = if km == 1 {
            r.contains("1 km") || r.contains("kilom")
        } else {
            r.contains(&format!("{km} km")) || r.contains(&format!("{km} kilom"))
        };
        assert!(written, "intervalle non écrit : {}", e.request);
    }
}

#[test]
fn the_margin_family_copies_header_and_footer_verbatim() {
    let mut both = 0;
    for e in valid(entete_pied_de_page, 600) {
        let params = &e.expected["calls"][0]["params"];
        let header = params["header"].as_str();
        let footer = params["footer"].as_str();
        assert!(header.is_some() || footer.is_some(), "{}", e.request);
        for text in [header, footer].into_iter().flatten() {
            assert!(
                e.request.contains(&format!("« {text} »")),
                "{} : {text}",
                e.request
            );
            assert!(text.chars().count() <= 120);
        }
        if let (Some(h), Some(f)) = (header, footer) {
            assert_ne!(h, f, "{}", e.request);
        }
        both += usize::from(header.is_some() && footer.is_some());
        if params["title"] != "Carte du projet" {
            let title = params["title"].as_str().unwrap();
            assert!(e.request.contains(&format!("« {title} »")), "{}", e.request);
        }
    }
    assert!(both > 50, "{both}");
}

// -- première séance continue (5.54, lot 2) --------------------------------------------

#[test]
fn an_export_at_a_scale_keeps_the_written_page_and_orientation() {
    // Leçon de la remesure : `page_size` perdu à côté de `scale`. Un seul export, à l'échelle
    // écrite, qui porte le format et l'orientation écrits et eux seuls ; jamais un refus.
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(export_pdf_echelle_format, 600);
    let (mut alone, mut chained, mut sur_un) = (0, 0, 0);
    for e in &examples {
        assert_eq!(e.expected["kind"], "calls", "{}", e.request);
        let calls = e.expected["calls"].as_array().unwrap();
        let exports: Vec<&Value> = calls
            .iter()
            .filter(|c| c["command"] == "layout.export_pdf")
            .collect();
        assert_eq!(exports.len(), 1, "{}", e.request);
        assert_eq!(calls.last(), Some(exports[0]), "{}", e.request);
        let p = &exports[0]["params"];
        // L'échelle est celle écrite, sous une des formes de `scale_text` (comme le test
        // d'`export_pdf_scale`).
        let scale = p["scale"].as_u64().expect("scale entier");
        assert!(SCALES.contains(&scale), "{scale}");
        let forms = [
            format!("1:{}", thousands(scale)),
            format!("1/{scale}"),
            format!("{}e", thousands(scale)),
            format!("1/{}", thousands(scale)),
            format!("1:{scale}"),
            format!("1 : {}", thousands(scale)),
            format!("{}ème", thousands(scale)),
            format!("1:{}k", scale / 1000),
        ];
        assert!(
            forms.iter().any(|w| e.request.contains(w.as_str())),
            "{scale} {}",
            e.request
        );
        assert!(
            p.get("page_size").is_some() || p.get("orientation").is_some(),
            "{}",
            e.request
        );
        let size = PAGE_SIZES
            .iter()
            .find(|(_, w)| e.request.contains(&format!(" {w}")));
        assert_eq!(
            p.get("page_size").and_then(Value::as_str),
            size.map(|(v, _)| *v),
            "{}",
            e.request
        );
        let r = e.request.to_lowercase();
        let orientation = if r.contains("portrait") || r.contains("française") {
            Some("portrait")
        } else if r.contains("paysage") || r.contains("italienne") {
            Some("landscape")
        } else {
            None
        };
        assert_eq!(
            p.get("orientation").and_then(Value::as_str),
            orientation,
            "{}",
            e.request
        );
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
        if calls.len() == 1 {
            alone += 1;
        } else {
            chained += 1;
        }
        sur_un += usize::from(e.request.contains(" sur un A"));
    }
    assert!(
        alone > 0 && chained > 0 && sur_un > 0,
        "{alone} {chained} {sur_un}"
    );
}
