use super::*;

/// Les textes entre guillemets français d'une question, dans l'ordre.
pub(super) fn quoted(text: &str) -> Vec<String> {
    text.split('«')
        .skip(1)
        .filter_map(|part| part.split_once('»'))
        .map(|(inside, _)| inside.trim().to_string())
        .collect()
}

/// La couche de l'inventaire dont le nom est cité entre guillemets dans `question`.
pub(super) fn named_layer<'a>(e: &'a Example, question: &str) -> &'a Value {
    let names = quoted(question);
    e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| names.iter().any(|n| l["name"] == n.as_str()))
        .unwrap_or_else(|| panic!("aucune couche citée : {question}"))
}

pub(super) fn field_values(field: &Value) -> Vec<&str> {
    field["values"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().unwrap())
        .collect()
}

#[test]
fn a_missing_value_asks_with_the_known_values_and_a_listed_one_is_a_plan() {
    // 5.54, séance 3 : question ⇔ valeur hors des valeurs listées (clé `values`) ; plan ⇔
    // valeur listée ; chaque branche (filtre seul, cible filtrée et distance, zonage) ; jamais
    // un refus.
    let registry = cassini_core::registry::Registry::standard();
    let mut rng = Rng::new(11);
    let mut a_beside_au = 0;
    for branch in 0..3 {
        for ask in [true, false] {
            let mut n = 0;
            for _ in 0..300 {
                let Some(e) = missing_value_case(&mut rng, branch, ask) else {
                    continue;
                };
                assert_eq!(crate::validate(&registry, &e), Ok(()), "{}", e.request);
                n += 1;
                if branch == 2 {
                    assert!(e.request.contains("en zone "), "{}", e.request);
                }
                if !ask {
                    assert_eq!(e.expected["kind"], "calls", "{}", e.request);
                    assert!(e.listed.is_none());
                    let sel = call(&e, 0);
                    assert_eq!(sel["command"], "analysis.select_by_attribute");
                    let p = &sel["params"];
                    let layer = e.inventory["layers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|l| l["layer_id"] == p["layer_id"])
                        .unwrap();
                    let field = layer["fields"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|f| f["name"] == p["field"])
                        .unwrap();
                    let values = field_values(field);
                    let value = p["value"].as_str().unwrap();
                    if branch == 2 {
                        assert_eq!(
                            p["operator"],
                            zone_operator(value, values.iter().copied()),
                            "{}",
                            e.request
                        );
                        assert!(values.iter().any(|v| in_zone_category(value, v)));
                    } else {
                        assert_eq!(p["operator"], "eq");
                        assert!(values.contains(&value), "{}", e.request);
                    }
                    let buffered = commands(&e).contains(&"analysis.buffer");
                    if branch == 0 {
                        assert_eq!(commands(&e), ["analysis.select_by_attribute"]);
                    }
                    if branch == 1 {
                        assert!(buffered, "{}", e.request);
                    }
                    continue;
                }
                assert_eq!(e.expected["kind"], "question", "{}", e.request);
                let q = e.expected["question"].as_str().unwrap();
                let layer = named_layer(&e, q);
                let quotes = quoted(q);
                assert_eq!(quotes.len(), 2, "{q}");
                let value = quotes
                    .iter()
                    .find(|v| layer["name"] != v.as_str())
                    .unwrap()
                    .as_str();
                let field = layer["fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|f| q.contains(&format!("champ {} ", f["name"].as_str().unwrap())))
                    .unwrap_or_else(|| panic!("aucun champ cité : {q}"));
                // Un champ à valeurs, toutes nommées par la question, sans la valeur demandée.
                let values = field_values(field);
                assert!(!values.is_empty(), "{q}");
                for v in &values {
                    assert!(q.contains(v), "{v} : {q}");
                }
                if branch == 2 {
                    assert!(values.iter().all(|v| !in_zone_category(value, v)), "{q}");
                    a_beside_au +=
                        usize::from(value == "A" && values.iter().any(|v| v.starts_with("AU")));
                } else {
                    assert!(values.iter().all(|v| !overlapping(v, value)), "{q}");
                }
                // La valeur citée est celle que la demande écrit.
                assert!(
                    has_words(&e.request, value),
                    "{value} : {} / {q}",
                    e.request
                );
                // Aucune autre couche ni aucun autre champ du rendu ne la liste.
                for l in e.inventory["layers"].as_array().unwrap() {
                    for f in l["fields"].as_array().unwrap() {
                        if l["layer_id"] == layer["layer_id"] && f["name"] == field["name"] {
                            continue;
                        }
                        for v in field_values(f) {
                            assert_ne!(
                                crate::normalize(v),
                                crate::normalize(value),
                                "{q} : {}",
                                l["name"]
                            );
                        }
                    }
                }
                let listed = e.listed.as_ref().unwrap();
                assert_eq!(listed.layer_id, layer["layer_id"].as_str().unwrap());
                assert_eq!(listed.field, field["name"].as_str().unwrap());
                assert_eq!(listed.values, values);
            }
            assert!(n > 100, "branche {branch}, question {ask} : {n}");
        }
    }
    // « Zone A » demandée à côté de `AUc` ou `AUs` : une question (`in_zone_category`).
    assert!(a_beside_au > 0);
    // Un champ montré sans clé `values` (champ de nom) : le plan avec la valeur écrite,
    // jamais une question.
    let mut names = 0;
    for _ in 0..300 {
        let Some(e) = unlisted_name_plan(&mut rng) else {
            continue;
        };
        assert_eq!(crate::validate(&registry, &e), Ok(()), "{}", e.request);
        assert_eq!(e.expected["kind"], "calls", "{}", e.request);
        let p = &call(&e, 0)["params"];
        assert!(["contains", "begins_with", "eq"].contains(&p["operator"].as_str().unwrap()));
        assert!(
            has_words(&e.request, p["value"].as_str().unwrap()),
            "{}",
            e.request
        );
        let layer = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["layer_id"] == p["layer_id"])
            .unwrap();
        let field = layer["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == p["field"])
            .unwrap();
        assert!(field.get("values").is_none(), "{}", e.request);
        names += 1;
    }
    assert!(names > 100, "{names}");
    // La famille : deux questions pour un plan environ, aucun refus.
    let examples = valid(question_valeur_absente, 1500);
    let asked = examples
        .iter()
        .filter(|e| e.expected["kind"] == "question")
        .count();
    assert!(examples.iter().all(|e| e.expected["kind"] != "refusal"));
    let share = asked as f64 / examples.len() as f64;
    assert!((0.45..0.7).contains(&share), "{share}");
    assert!(examples
        .iter()
        .any(|e| commands(e).contains(&"layout.export_pdf")));
}

#[test]
fn a_missing_field_in_a_long_request_asks_and_a_present_one_plans() {
    // 5.54, séance 3 : à une demande à plusieurs conditions, question ⇔ champ absent ; le
    // contraste, champ présent, rend le plan entier (sélection, tampon, intersections).
    let registry = cassini_core::registry::Registry::standard();
    let mut rng = Rng::new(13);
    for constructible in [false, true] {
        for present in [false, true] {
            let mut n = 0;
            for _ in 0..300 {
                let Some((e, def)) = long_field_case(&mut rng, constructible, present) else {
                    continue;
                };
                assert_eq!(crate::validate(&registry, &e), Ok(()), "{}", e.request);
                n += 1;
                if present {
                    assert_eq!(e.expected["kind"], "calls", "{}", e.request);
                    let sel = &call(&e, 0)["params"];
                    assert!(def.names.contains(&sel["field"].as_str().unwrap()));
                    let chain: Vec<&str> = commands(&e)
                        .into_iter()
                        .filter(|c| *c != "layout.export_pdf")
                        .collect();
                    let expected: &[&str] = if constructible {
                        &[
                            "analysis.select_by_attribute",
                            "analysis.buffer",
                            "analysis.intersect",
                            "analysis.intersect",
                        ]
                    } else {
                        &[
                            "analysis.select_by_attribute",
                            "analysis.buffer",
                            "analysis.intersect",
                        ]
                    };
                    assert_eq!(chain, expected, "{}", e.request);
                    continue;
                }
                assert_eq!(e.expected["kind"], "question", "{}", e.request);
                let q = e.expected["question"].as_str().unwrap();
                assert!(q.contains(def.label), "{q}");
                let layer = named_layer(&e, q);
                for f in layer["fields"].as_array().unwrap() {
                    assert!(
                        !def.names.contains(&f["name"].as_str().unwrap()),
                        "{q} : {}",
                        e.inventory
                    );
                    // Aucun autre champ de la couche cible ne liste la valeur écrite (le
                    // zonage de « constructible » n'a pas de valeur écrite).
                    for v in field_values(f) {
                        if !constructible && crate::normalize(v).len() >= 3 {
                            assert!(!has_words(&e.request, v), "{v} : {}", e.request);
                        }
                    }
                }
            }
            assert!(n > 100, "{constructible} {present} : {n}");
        }
    }
    // La famille : la branche longue et son contraste vus, aucun refus.
    let examples = valid(question_champ_absent, 1500);
    let near_words = |r: &str| r.contains("à moins ") || r.contains("dans un rayon ");
    let long_questions = examples
        .iter()
        .filter(|e| e.expected["kind"] == "question" && near_words(&e.request))
        .count();
    let plans = examples
        .iter()
        .filter(|e| e.expected["kind"] == "calls")
        .count();
    assert!(examples.iter().all(|e| e.expected["kind"] != "refusal"));
    assert!(long_questions > 100, "{long_questions}");
    let share = plans as f64 / examples.len() as f64;
    assert!((0.15..0.35).contains(&share), "{share}");
}

/// Distances écrites dans une demande : ses nombres, moins ceux des valeurs de ses sélections
/// et d'un titre donné par l'utilisateur, plus les kilomètres écrits en lettres.
pub(super) fn written_distances(e: &Example) -> usize {
    let mut numbers = cassini_core::point::request_numbers(&e.request);
    let mut drop = |text: &str| {
        for n in cassini_core::point::request_numbers(text) {
            if let Some(i) = numbers.iter().position(|m| (m - n).abs() < 1e-9) {
                numbers.remove(i);
            }
        }
    };
    for c in e.expected["calls"].as_array().unwrap() {
        if c["command"] == "analysis.select_by_attribute" {
            drop(c["params"]["value"].as_str().unwrap());
            let field = c["params"]["field"].as_str().unwrap();
            if e.request.contains(field) {
                drop(field);
            }
        }
        if c["command"] == "layout.export_pdf" {
            let title = c["params"]["title"].as_str().unwrap();
            if USER_TITLES.contains(&title) {
                drop(title);
            }
        }
    }
    for layer in e.inventory["layers"].as_array().unwrap() {
        let name = layer["name"].as_str().unwrap_or_default();
        if !name.is_empty() && e.request.contains(name) {
            drop(name);
        }
    }
    let r = e.request.to_lowercase();
    let words: usize = ["un kilomètre", "deux kilomètres", "cinq kilomètres"]
        .iter()
        .map(|w| r.matches(w).count())
        .sum();
    numbers.len() + words
}

#[test]
fn a_long_plan_has_one_step_per_written_condition_and_no_more() {
    // 5.54, séance 3 (plans à 4 étapes rendus en 3, une étape de trop) : aux plans de
    // `conditions_multiples` et de `constructible`, une sélection par condition d'attribut
    // écrite, un tampon par distance écrite, le PDF si et seulement si la demande le nomme, et
    // chaque étape sert à une suivante.
    let mut lengths = std::collections::BTreeMap::new();
    for make in [
        conditions_multiples as fn(&mut Rng) -> Option<Example>,
        constructible,
    ] {
        let registry = cassini_core::registry::Registry::standard();
        let mut rng = Rng::new(7);
        for _ in 0..2000 {
            WRITTEN_CONDITIONS.with(|c| c.set(0));
            let Some(e) = make(&mut rng) else {
                continue;
            };
            assert_eq!(crate::validate(&registry, &e), Ok(()), "{}", e.request);
            // Une sélection par condition d'attribut écrite (zone, cible ou référence
            // filtrées, constructible), comptée par le générateur là où il l'écrit.
            let selects = commands(&e)
                .iter()
                .filter(|c| **c == "analysis.select_by_attribute")
                .count();
            assert_eq!(
                selects,
                WRITTEN_CONDITIONS.with(|c| c.get()),
                "{}",
                e.request
            );
            let calls = e.expected["calls"].as_array().unwrap();
            let pdfs = commands(&e)
                .iter()
                .filter(|c| **c == "layout.export_pdf")
                .count();
            assert_eq!(
                pdfs,
                usize::from(e.request.contains("PDF")),
                "{}",
                e.request
            );
            if pdfs == 1 {
                assert_eq!(calls.last().unwrap()["command"], "layout.export_pdf");
            }
            let chain = &calls[..calls.len() - pdfs];
            for k in 1..chain.len() {
                let r = step(k);
                assert!(
                    chain[k..]
                        .iter()
                        .any(|c| LAYER_KEYS.iter().any(|key| c["params"][*key] == r.as_str())),
                    "étape {k} de trop ou perdue : {}",
                    e.request
                );
            }
            let buffers = commands(&e)
                .iter()
                .filter(|c| **c == "analysis.buffer")
                .count();
            assert_eq!(buffers, written_distances(&e), "{}", e.request);
            *lengths.entry(calls.len()).or_insert(0usize) += 1;
        }
    }
    for n in 2..=6 {
        assert!(lengths.contains_key(&n), "{n} : {lengths:?}");
    }
}

// -- garde-fou des attributs (5.57) ----------------------------------------

/// Le modèle n'apprend rien que le noyau bloque : tout exemple du jeu complet (graine et
/// taille par défaut) passe `guard_attributes` inchangé avec son inventaire, redemandes
/// comprises (le plan attendu après la redemande).
#[test]
fn every_generated_example_passes_the_attribute_guard_unchanged() {
    let registry = cassini_core::registry::Registry::standard();
    let (examples, _) = crate::generate(crate::DEFAULT_SEED, crate::DEFAULT_COUNT);
    let mut selects = 0;
    for e in &examples {
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        selects += commands(e)
            .iter()
            .filter(|c| **c == "analysis.select_by_attribute")
            .count();
        let guarded =
            cassini_core::attribute_guard::guard_attributes(&registry, plan.clone(), &e.inventory);
        assert_eq!(guarded, plan, "{} : {}", e.family, e.request);
    }
    assert!(selects > 500, "{selects}");
}

/// Une question de valeur absente du générateur nomme la même couche, le même champ, la même
/// valeur et les mêmes valeurs, dans le même ordre, que la question du noyau sur le plan que
/// la famille compose quand la valeur est listée : `eq`, ou `begins_with` pour une catégorie de
/// zonage à sous-zones (`zone_operator`), zonage compris.
#[test]
fn a_value_absent_question_matches_the_core_question() {
    let registry = cassini_core::registry::Registry::standard();
    let zonage = theme("zonage");
    let mut rng = Rng::new(11);
    let (mut asked, mut zoning) = (0, 0);
    for _ in 0..1500 {
        let Some(e) = question_valeur_absente(&mut rng) else {
            continue;
        };
        let Some(listed) = &e.listed else {
            continue;
        };
        asked += 1;
        let q = e.expected["question"].as_str().unwrap();
        let layer = e.inventory["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["layer_id"] == listed.layer_id.as_str())
            .unwrap();
        let name = layer["name"].as_str().unwrap();
        // La valeur citée : le segment entre guillemets qui n'est pas le nom de la couche.
        let value = q
            .split('«')
            .skip(1)
            .filter_map(|s| s.split_once('»').map(|(v, _)| v.trim()))
            .find(|v| *v != name)
            .unwrap_or_else(|| panic!("{q}"));
        let is_zoning = zonage
            .slugs
            .iter()
            .any(|s| listed.layer_id.starts_with(&format!("{s}_")));
        let operator = match ZONE_CATEGORIES.iter().find(|c| c.2 == value) {
            Some((_, _, code, category)) if is_zoning => {
                zoning += 1;
                if category.iter().any(|v| v != code) {
                    "begins_with"
                } else {
                    "eq"
                }
            }
            _ => "eq",
        };
        let plan: cassini_core::plan::Plan = serde_json::from_value(json!({
            "kind": "calls",
            "calls": [select(&listed.layer_id, &listed.field, operator, value)]
        }))
        .unwrap();
        let cassini_core::plan::Plan::Question { question, source } =
            cassini_core::attribute_guard::guard_attributes(&registry, plan, &e.inventory)
        else {
            panic!("aucune question du noyau ({operator}) : {q}");
        };
        assert_eq!(source, cassini_core::plan::QuestionSource::Guard);
        // Les valeurs listées, dans l'ordre de la question du générateur.
        let list = listed.values.join(", ");
        for part in [
            format!("« {name} »"),
            format!("champ {}", listed.field),
            format!("« {value} »"),
            list,
        ] {
            assert!(q.contains(&part), "générateur sans {part} : {q}");
            assert!(
                question.contains(&part),
                "noyau sans {part} : {question} / {q}"
            );
        }
    }
    assert!(asked > 300, "{asked}");
    assert!(zoning > 50, "{zoning}");
}
