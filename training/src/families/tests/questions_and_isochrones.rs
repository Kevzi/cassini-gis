use super::*;

/// La tête d'une demande de tampon jusqu'à « autour » : « crée un tampon autour ».
pub(super) fn head_before_around(r: &str) -> String {
    format!("{} autour", r.split_once(" autour").unwrap().0)
}

#[test]
fn a_buffer_without_a_distance_asks_for_it() {
    // Après 5.49 (RA09) : aucune distance écrite → la question de la distance, sur une
    // couche bien présente ; jamais la tête « Fais un tampon autour ».
    let examples = valid(question_tampon_sans_distance, 600);
    let mut heads = HashSet::new();
    for e in &examples {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        // Jamais le réseau routier pour couche cible, à un mot de RA09.
        let r = e.request.to_lowercase();
        for w in ["route", "routier", "voirie", "réseau de voirie", "réseau »"] {
            assert!(!r.contains(w), "{}", e.request);
        }
        assert!(
            !e.request.chars().any(|c| c.is_ascii_digit()),
            "{}",
            e.request
        );
        let r = e.request.to_lowercase();
        assert!(!r.starts_with("fais un tampon autour"), "{}", e.request);
        assert!(
            r.contains("tampon") || r.contains("périmètre"),
            "{}",
            e.request
        );
        let q = e.expected["question"].as_str().unwrap();
        assert!(q.contains("distance") || q.contains("largeur"), "{q}");
        let named = q
            .split('«')
            .nth(1)
            .and_then(|s| s.split('»').next())
            .unwrap()
            .trim();
        assert!(
            e.inventory["layers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["name"] == named),
            "couche cible absente : {q}"
        );
        heads.insert(head_before_around(&r));
    }
    assert!(heads.len() >= 5, "{heads:?}");
    // Chaque tête de la question ouvre aussi un plan de `tampon`, distance écrite : aucune
    // tête n'appelle seule la question.
    let planned: HashSet<String> = valid(tampon, 1500)
        .iter()
        .map(|e| {
            // « crée un tampon de 500 m autour » → « crée un tampon autour ».
            let r = e.request.to_lowercase();
            let head = r.split_once(" autour").unwrap().0;
            let words: Vec<&str> = head.split_whitespace().collect();
            let cut = words
                .iter()
                .position(|w| *w == "de" || w.starts_with("d'"))
                .unwrap_or(words.len());
            format!("{} autour", words[..cut].join(" "))
        })
        .collect();
    for h in &heads {
        assert!(planned.contains(h), "tête sans plan : {h} ; {planned:?}");
    }
}

#[test]
fn a_radius_written_before_the_point_is_a_viewshed_radius() {
    // 5.41 : « dans un rayon de 800 m autour du point … » rend `terrain.viewshed` à `radius`.
    let around: Vec<Example> = valid(champ_de_vision, 400)
        .into_iter()
        .filter(|e| e.request.contains(" autour du point"))
        .collect();
    assert!(!around.is_empty());
    for e in &around {
        let p = &e.expected["calls"][0]["params"];
        assert_eq!(e.expected["calls"][0]["command"], "terrain.viewshed");
        assert!(p["radius"].is_object(), "{}", e.request);
        assert!(
            e.request.to_lowercase().contains("dans un rayon de"),
            "{}",
            e.request
        );
        // Un seul rayon, celui écrit avant le point : aucune seconde clause après lui.
        let text = e.request.to_lowercase();
        let (before, after) = text.split_once(" autour d").unwrap();
        let forms: &[&str] = match (
            p["radius"]["value"].to_string().as_str(),
            p["radius"]["unit"].as_str().unwrap(),
        ) {
            ("300", "m") => &["300 m", "300 mètres"],
            ("500", "m") => &["500 m", "500 mètres"],
            ("800", "m") => &["800 m"],
            ("1", "km") => &["1 km", "un kilomètre"],
            ("1.5", "km") => &["1,5 km"],
            ("2", "km") => &["2 km", "deux kilomètres"],
            ("3", "km") => &["3 km"],
            other => panic!("rayon inattendu {other:?} : {}", e.request),
        };
        assert!(
            forms
                .iter()
                .any(|f| before.ends_with(&format!("dans un rayon de {f}"))),
            "{}",
            e.request
        );
        for marker in ["rayon", " sur ", "jusqu'à"] {
            assert!(!after.contains(marker), "{}", e.request);
        }
    }
}

#[test]
fn out_of_registry_requests_are_refused_never_planned() {
    let registry = cassini_core::registry::Registry::standard();
    for e in valid(refus_hors_registre, 300) {
        assert_eq!(e.expected["kind"], "refusal", "{}", e.request);
        let reason = e.expected["reason"].as_str().unwrap();
        // Aucun refus ne nomme une commande du registre, ni le terrain qu'il calcule (4.6).
        for spec in registry.specs() {
            assert!(!reason.contains(spec.id.as_str()), "{reason}");
        }
        for word in ["champ de vision", "ligne de vue", "pente", "visib"] {
            assert!(!reason.contains(word), "{reason}");
        }
        assert!(!selects_no_cell(&e.expected), "{}", e.request);
    }
}

#[test]
fn belonging_to_a_commune_selects_it_or_asks() {
    let examples = valid(appartenance_commune, 300);
    let (mut planned, mut asked) = (0, 0);
    for e in &examples {
        if e.expected["kind"] == "calls" {
            planned += 1;
            let calls = e.expected["calls"].as_array().unwrap();
            assert_eq!(calls[0]["command"], "analysis.select_by_attribute");
            let commune = calls[0]["params"]["value"].as_str().unwrap();
            assert!(COMMUNES.contains(&commune) && e.request.contains(commune));
            assert_eq!(
                calls[1],
                intersect(calls[1]["params"]["layer_id"].as_str().unwrap(), &step(1))
            );
            assert!(has_theme(e, "communes"));
        } else {
            asked += 1;
            assert_eq!(e.expected["kind"], "question", "{}", e.request);
        }
    }
    assert!(planned > 0 && asked > 0);
    // Sans couche de communes, toujours une question.
    assert!(examples
        .iter()
        .filter(|e| !has_theme(e, "communes"))
        .all(|e| e.expected["kind"] == "question"));
}

#[test]
fn an_isochrone_without_coordinates_asks_for_the_point() {
    for e in valid(question_isochrone, 200) {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        assert!(e.expected["question"]
            .as_str()
            .unwrap()
            .contains("coordonnées"));
        assert!(!e.request.contains("Lambert") && !e.request.contains("EPSG"));
    }
}

/// Thèmes des lieux qui sont aussi des couches de points (`place_with_layer`).
pub(super) const PLACE_THEMES: [&str; 5] = ["gares", "ecoles", "hopitaux", "arrets", "pharmacies"];

#[test]
fn a_travel_time_from_a_place_layer_asks_for_the_point() {
    // Phrase E (constat de 5.15) : la couche des gares est là, la demande ne donne pas de
    // coordonnées ; la réponse est une question, jamais une origine inventée.
    let examples = valid(question_isochrone, 600);
    let with_layer = examples
        .iter()
        .filter(|e| PLACE_THEMES.iter().any(|t| has_theme(e, t)))
        .count();
    // Taux attendu 25/36 : une marge sous lui, que le tirage ne la franchisse pas.
    assert!(with_layer * 5 >= examples.len() * 3, "{with_layer}");
    let mut targeted = 0;
    for e in &examples {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        let r = e.request.to_lowercase();
        if (r.contains(" de la gare ") || r.contains(" d'une gare"))
            && (r.contains(" min") || r.contains("heure") || r.contains("seconde"))
            && has_theme(e, "gares")
        {
            targeted += 1;
        }
    }
    assert!(targeted > 0);
    assert!(examples
        .iter()
        .any(|e| e.expected["question"] == cassini_core::point::GUARD_QUESTION));
    // « D'une gare » : on demande laquelle.
    assert!(examples.iter().any(|e| e.request.contains(" d'une gare")
        && e.expected["question"]
            .as_str()
            .unwrap()
            .contains("quelle gare")
        || e.request.contains(" d'une gare")
            && e.expected["question"]
                .as_str()
                .unwrap()
                .starts_with("Quelle gare")));
}

#[test]
fn a_travel_time_from_a_given_point_is_an_isochrone_crossed_with_the_target() {
    // Le contraire de la phrase E : même tournure, point donné ; isochrone, puis la cible
    // croisée avec l'étape 1. Le garde-fou de 5.16 laisse le plan tel quel.
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(isochrone_vers_cible, 400);
    for e in &examples {
        let c = commands(e);
        assert_eq!(
            c[..2],
            ["analysis.isochrone", "analysis.intersect"],
            "{}",
            e.request
        );
        assert!(c.len() == 2 || c[2] == "layout.export_pdf");
        let calls = e.expected["calls"].as_array().unwrap();
        assert_eq!(calls[1]["params"]["overlay_layer_id"], step(1).as_str());
        assert!(!calls[1]["params"]["layer_id"]
            .as_str()
            .unwrap()
            .starts_with("step:"));
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    assert!(examples.iter().any(|e| has_theme(e, "gares")));
    assert!(examples
        .iter()
        .any(|e| e.request.contains(" à pied du point ")));
    // Un lieu nommé avec ses coordonnées : c'est encore un plan.
    assert!(examples.iter().any(|e| {
        (e.request.contains("la gare ") || e.request.contains("l'école Jean Moulin"))
            && !e.request.contains(" point ")
    }));
}

#[test]
fn a_point_given_in_utm_is_an_isochrone_left_unchanged_by_the_guard() {
    // 5.37 : la zone UTM écrite avec son hémisphère donne le code du plan (32631, 32632).
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(isochrone_utm, 400);
    for e in &examples {
        assert_eq!(e.family, "isochrone_utm");
        assert_eq!(commands(e), ["analysis.isochrone"], "{}", e.request);
        let epsg = &e.expected["calls"][0]["params"]["origin"]["epsg"];
        assert!(epsg == 32631 || epsg == 32632, "{epsg} {}", e.request);
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    for form in ["UTM 31N", "UTM 32 N", "UTM zone 31 Nord", "UTM32N"] {
        assert!(examples.iter().any(|e| e.request.contains(form)), "{form}");
    }
}

#[test]
fn the_travel_mode_and_duration_are_mapped_as_written() {
    let mut examples = valid(isochrone, 400);
    examples.extend(valid(isochrone_vers_cible, 400));
    for e in &examples {
        let calls = e.expected["calls"].as_array().unwrap();
        let p = &calls[0]["params"];
        let r = &e.request;
        let walk = ["à pied", "en marchant", "à la marche"]
            .iter()
            .any(|m| r.contains(m));
        assert_eq!(p["mode"] == "walk", walk, "{r}");
        assert_eq!(p["mode"] == "car", !walk, "{r}");
        let chars: Vec<char> = r.chars().collect();
        let seconds = r.contains("seconde")
            || (0..chars.len().saturating_sub(2)).any(|i| {
                chars[i].is_ascii_digit()
                    && chars[i + 1] == ' '
                    && chars[i + 2] == 's'
                    && !chars
                        .get(i + 3)
                        .is_some_and(|c| c.is_alphabetic() || *c == '\'')
            });
        assert_eq!(p["duration"]["unit"] == "s", seconds, "{r}");
        if r.contains("un quart d'heure") {
            assert_eq!(p["duration"], json!({"value": 15, "unit": "min"}), "{r}");
        }
        if r.contains("une demi-heure") {
            assert_eq!(p["duration"], json!({"value": 30, "unit": "min"}), "{r}");
        }
    }
}

#[test]
fn a_travel_time_from_several_places_is_refused() {
    // Décision a : « de chaque gare », « de toutes les gares », « des gares » → refus.
    let examples: Vec<Example> = valid(refus_hors_registre, 1500)
        .into_iter()
        .filter(|e| e.expected["reason"] == NO_MULTI_ORIGIN)
        .collect();
    assert!(!examples.is_empty());
    for e in &examples {
        let r = e.request.to_lowercase();
        // L'origine, au pluriel, juste après « depuis » ou le mode.
        let modes = [
            "à pied",
            "en marchant",
            "à la marche",
            "en voiture",
            "en auto",
            "en véhicule",
        ];
        let plural = [
            "depuis les ",
            "depuis chaque ",
            "depuis toutes les ",
            "depuis tous les ",
        ]
        .iter()
        .any(|p| r.contains(p))
            || modes.iter().any(|m| {
                ["des ", "de chaque ", "de toutes les ", "de tous les "]
                    .iter()
                    .any(|p| r.contains(&format!("{m} {p}")))
            });
        assert!(plural, "{}", e.request);
        assert!(
            !r.contains("depuis une ") && !r.contains("depuis un "),
            "{}",
            e.request
        );
    }
}
