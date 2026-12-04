use super::*;

#[test]
fn what_is_refused_as_absent_is_absent_from_the_registry() {
    // Leçon de la remesure : les refus des fonctions absentes. Chaque mot-clé d'un refus est
    // absent des identifiants du registre (le jour où une commande le porte, le refus est faux)
    // ; chaque refus est rendu au moins une fois, aucun ne dit qu'aucune commande ne change le
    // style, ne retire ou n'exporte une couche, et un tiers des exemples sont des plans voisins.
    let registry = cassini_core::registry::Registry::standard();
    for (reason, words, mots) in ABSENT_FUNCTIONS {
        assert!(!words.is_empty() && !mots.is_empty(), "{reason}");
        assert!(!reason.contains('?'), "{reason}");
        for word in *words {
            assert!(
                !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{word}"
            );
            for spec in registry.specs() {
                assert!(!spec.id.contains(word), "{} contient « {word} »", spec.id);
            }
        }
        // Bogue 19 : un identifiant anglais ne dit pas tout ce qu'une commande rend (la durée
        // d'un trajet est dans `network.shortest_path`) ; la description française le dit.
        for mot in *mots {
            assert!(
                !mot.is_empty()
                    && mot
                        .chars()
                        .all(|c| (c.is_alphabetic() && !c.is_uppercase()) || c == ' ' || c == '\''),
                "{mot}"
            );
            for spec in registry.specs() {
                assert!(
                    !spec.description_fr.to_lowercase().contains(mot),
                    "le refus « {reason} » est contredit par {}, dont la description dit « {mot} »",
                    spec.id
                );
            }
        }
    }
    // Ce qu'une commande existante fait (l'isochrone, la pente, l'exposition, les couleurs
    // topographiques, le dégradé) n'est jamais dans la demande d'un refus : ce sont les
    // « presque refus », des plans.
    const EXISTING: [(&str, &str); 5] = [
        ("isochron", "analysis.isochrone"),
        ("pente", "terrain.slope"),
        ("exposition des versants", "terrain.aspect"),
        ("couleurs topographiques", "map.topographic_style"),
        ("dégradé", "map.graduated_style"),
    ];
    for (_, command) in EXISTING {
        assert!(registry.spec(command).is_some(), "{command}");
    }
    // Séance 2 de 5.54 : les voisins neufs (chemin de moindre coût entre deux points, décompte
    // par zone avec le nom, questions du poste).
    let near: HashSet<&str> = EXISTING
        .iter()
        .map(|(_, c)| *c)
        .chain([
            "raster.reclassify",
            "terrain.least_cost_path",
            "analysis.count_points_in_polygon",
            "model.list",
            "system.about",
        ])
        .collect();
    let (mut labelled_zones, mut classes_only) = (0, 0);
    let (mut seen, mut planned) = (HashSet::new(), HashSet::new());
    let (mut refusals, mut plans) = (0, 0);
    for e in valid(refus_fonction_absente, 1500) {
        if e.expected["kind"] == "calls" {
            plans += 1;
            let commands = commands(&e);
            assert_eq!(commands.len(), 1, "{}", e.request);
            assert!(near.contains(commands[0]), "{}", e.request);
            planned.insert(commands[0].to_string());
            let p = &e.expected["calls"][0]["params"];
            if commands[0] == "analysis.count_points_in_polygon" {
                assert!(p["label_field"].is_string(), "{}", e.request);
                labelled_zones += 1;
            }
            if commands[0] == "terrain.least_cost_path" {
                assert!(
                    p["start"].is_object() && p["end"].is_object(),
                    "{}",
                    e.request
                );
            }
            if p.get("class_count").is_some() {
                assert!(p.get("method").is_none() && p.get("ramp").is_none());
                let n = p["class_count"].as_u64().unwrap();
                assert!(e.request.contains(&format!("{n} classes")), "{}", e.request);
                classes_only += 1;
            }
            continue;
        }
        refusals += 1;
        assert_eq!(e.expected["kind"], "refusal", "{}", e.request);
        let reason = e.expected["reason"].as_str().unwrap();
        assert!(
            ABSENT_FUNCTIONS.iter().any(|(r, _, _)| *r == reason),
            "{reason}"
        );
        let r = e.request.to_lowercase();
        for (word, _) in EXISTING {
            assert!(!r.contains(word), "{word} : {}", e.request);
        }
        assert!(!styles_no_layer(&e.expected), "{}", e.request);
        assert!(!removes_no_layer(&e.expected), "{}", e.request);
        assert!(!exports_no_layer(&e.expected), "{}", e.request);
        assert!(!refuses_a_known_page(&e.expected), "{}", e.request);
        assert!(!selects_no_cell(&e.expected), "{}", e.request);
        seen.insert(reason.to_string());
    }
    assert_eq!(seen.len(), ABSENT_FUNCTIONS.len(), "{seen:?}");
    // Environ un presque refus pour un refus depuis la séance 2 de 5.54 (un pour deux avant),
    // chaque commande voisine au moins une fois.
    assert!(
        plans * 4 >= refusals * 3 && plans * 3 <= refusals * 4,
        "{plans} {refusals}"
    );
    assert_eq!(planned.len(), near.len(), "{planned:?}");
    assert!(
        labelled_zones > 20 && classes_only > 10,
        "{labelled_zones} {classes_only}"
    );
}

/// Un réglage écrit dans la demande, reconnu à ses mots : la valeur de la plus longue forme de
/// `forms` (`GRADUATED_METHODS` ou `GRADUATED_RAMPS`) que la demande contient.
pub(super) fn written_form<'a>(request: &str, forms: &'a [(&'a str, &'a str)]) -> Option<&'a str> {
    let r = request.to_lowercase();
    let bare = |w: &str| w.trim_start_matches(", ").trim().to_lowercase();
    forms
        .iter()
        .filter(|(w, _)| r.contains(&bare(w)))
        .max_by_key(|(w, _)| bare(w).len())
        .map(|(_, v)| *v)
}

#[test]
fn a_written_option_is_in_the_plan_and_an_unwritten_one_is_not() {
    // Leçon de la remesure : les options écrites (méthode, dégradé, nombre de classes ; courbure,
    // réfraction, hauteurs, rayon) sont au plan, et elles seules ; au moins deux par demande.
    let examples = valid(options_ecrites, 1200);
    let (mut styles, mut views, mut flat, mut classes_only) = (0, 0, 0, 0);
    for e in &examples {
        let call = &e.expected["calls"][0];
        let p = &call["params"];
        let r = e.request.to_lowercase();
        let options = p.as_object().unwrap().len();
        match call["command"].as_str().unwrap() {
            "map.graduated_style" => {
                styles += 1;
                // Au moins une option ; une seule, alors le nombre de classes (séance 2 de
                // 5.54 : « en 5 classes » seul devenait un refus).
                assert!(options >= 3, "{}", e.request);
                if options == 3 {
                    assert!(p.get("class_count").is_some(), "{}", e.request);
                    classes_only += 1;
                }
                assert_eq!(
                    p.get("method").and_then(Value::as_str),
                    written_form(&e.request, GRADUATED_METHODS),
                    "{}",
                    e.request
                );
                assert_eq!(
                    p.get("ramp").and_then(Value::as_str),
                    written_form(&e.request, GRADUATED_RAMPS),
                    "{}",
                    e.request
                );
                match p.get("class_count").and_then(Value::as_u64) {
                    Some(n) => assert!(r.contains(&format!("{n} classes")), "{}", e.request),
                    None => assert!(
                        (2..=12).all(|n| !r.contains(&format!("{n} classes"))),
                        "{}",
                        e.request
                    ),
                }
            }
            "terrain.viewshed" => {
                views += 1;
                assert!(options >= 4, "{}", e.request);
                let curvature = p.get("curvature").and_then(Value::as_bool);
                let off = r.contains("courbure")
                    && (r.contains("sans ") || r.contains("ignor"))
                    && !r.contains("en tenant compte");
                let on =
                    r.contains("en tenant compte de la courbure") || r.contains("avec la courbure");
                assert_eq!(
                    curvature,
                    if off {
                        Some(false)
                    } else if on {
                        Some(true)
                    } else {
                        None
                    },
                    "{}",
                    e.request
                );
                flat += usize::from(curvature == Some(false));
                assert_eq!(
                    p.get("refraction").is_some(),
                    r.contains("réfraction"),
                    "{}",
                    e.request
                );
                if let Some(k) = p.get("refraction") {
                    assert_ne!(curvature, Some(false), "{}", e.request);
                    written(e, k);
                }
                assert_eq!(
                    p.get("target_height").is_some(),
                    r.contains("cible"),
                    "{}",
                    e.request
                );
                let radius = r.contains(" sur ") || r.contains("rayon") || r.contains("jusqu'à");
                assert_eq!(p.get("radius").is_some(), radius, "{}", e.request);
                let eye =
                    r.contains("œil") || r.contains("observateur à") || r.contains("m de hauteur");
                assert_eq!(p.get("observer_height").is_some(), eye, "{}", e.request);
            }
            other => panic!("{other} : {}", e.request),
        }
    }
    assert!(
        styles > 100 && views > 100 && flat > 50 && classes_only > 20,
        "{styles} {views} {flat} {classes_only}"
    );
}

#[test]
fn the_lambert_93_inverse_lands_on_the_projection_origin_and_near_paris() {
    let (lat, lon) = lambert93_to_lat_lon(700_000.0, 6_600_000.0);
    assert!(
        (lat - 46.5).abs() < 1e-9 && (lon - 3.0).abs() < 1e-9,
        "{lat} {lon}"
    );
    // Le centre de Paris, à quelques kilomètres près.
    let (lat, lon) = lambert93_to_lat_lon(652_000.0, 6_862_000.0);
    assert!(
        (lat - 48.85).abs() < 0.05 && (lon - 2.35).abs() < 0.05,
        "{lat} {lon}"
    );
}

/// Un point d'une commande `geo.*` ou de `coord.convert` est en WGS84 ou en UTM du WGS84
/// (`geo.unsupported_crs` sinon), ou `step:k.point` d'une étape précédente qui rend un point
/// en WGS84 : un `data.transform_point` vers 4326, ou une commande `geo.*` ou `coord.convert`
/// (qui rendent leur point en WGS84). Une référence hors plage ou vers une autre commande est
/// refusée.
pub(super) fn geo_point_is_readable(calls: &[Value], value: &Value) -> bool {
    if let Some(r) = value.as_str() {
        let from = r
            .strip_prefix("step:")
            .and_then(|r| r.strip_suffix(".point"))
            .and_then(|k| k.parse::<usize>().ok())
            .and_then(|k| k.checked_sub(1))
            .and_then(|i| calls.get(i));
        let Some(from) = from else {
            return false;
        };
        return match from["command"].as_str().unwrap_or_default() {
            "data.transform_point" => from["params"]["target_epsg"] == 4326,
            c => c.starts_with("geo.") || c == "coord.convert",
        };
    }
    let epsg = value["epsg"].as_u64().unwrap_or(0);
    epsg == 4326 || (32601..=32660).contains(&epsg) || (32701..=32760).contains(&epsg)
}

#[test]
fn a_lambert_point_reaches_a_geo_command_through_a_visible_transform() {
    // Leçon de la remesure : un point en Lambert-93 passe par `data.transform_point` vers 4326,
    // puis la commande lit `step:k.point`. Dans la famille, les quatre commandes y passent ;
    // dans toutes les familles, aucun point d'une commande `geo.*` ou de `coord.convert`
    // n'est dans un système qu'elle ne lit pas.
    let mut seen = HashSet::new();
    let mut lambert_transforms = 0;
    let check = |e: &Example| -> Vec<String> {
        let calls = e.expected["calls"].as_array().cloned().unwrap_or_default();
        let mut commands = Vec::new();
        for c in &calls {
            let command = c["command"].as_str().unwrap();
            let keys: &[&str] = match command {
                "geo.distance_azimuth" => &["from", "to"],
                "geo.destination_point" => &["from"],
                "geo.bearing_intersection" => &["first", "second"],
                "coord.convert" => &["point"],
                _ => continue,
            };
            commands.push(command.to_string());
            for key in keys {
                if let Some(v) = c["params"].get(key) {
                    assert!(geo_point_is_readable(&calls, v), "{key} : {}", e.request);
                }
            }
        }
        commands
    };
    // `geometry_examples` : valides, et `guard_coordinates(plan) == plan` pour chacun.
    for e in geometry_examples(point_lambert_vers_geo) {
        let calls = e.expected["calls"].as_array().unwrap();
        for c in calls
            .iter()
            .filter(|c| c["command"] == "data.transform_point")
        {
            assert_eq!(c["params"]["point"]["epsg"], 2154, "{}", e.request);
            assert_eq!(c["params"]["target_epsg"], 4326, "{}", e.request);
            lambert_transforms += 1;
        }
        let used = check(&e);
        assert!(!used.is_empty(), "{}", e.request);
        seen.extend(used);
        one_north_per_request(&e);
    }
    for command in [
        "geo.distance_azimuth",
        "geo.destination_point",
        "geo.bearing_intersection",
        "coord.convert",
    ] {
        assert!(seen.contains(command), "{command}");
    }
    assert!(lambert_transforms > 300, "{lambert_transforms}");
    for family in FAMILIES {
        let mut rng = Rng::new(13);
        for _ in 0..300 {
            if let Some(e) = (family.make)(&mut rng) {
                check(&e);
            }
        }
    }
}

#[test]
fn north_before_east_is_read_by_its_labels() {
    // Leçon de la remesure : « N 6 862 000, E 652 000 (Lambert-93) » → x = 652 000,
    // y = 6 862 000. L'est suit son étiquette « E » (ou « est »), le nord la sienne, dans
    // l'ordre écrit ; le nord écrit d'abord le plus souvent, l'ordre ordinaire parfois.
    let (mut inverted, mut ordinary) = (0, 0);
    let mut commands = HashSet::new();
    // `geometry_examples` : valides, et `guard_coordinates(plan) == plan` pour chacun.
    for e in geometry_examples(ordre_nord_est) {
        let call = &e.expected["calls"][0];
        commands.insert(call["command"].as_str().unwrap().to_string());
        // La cible : celle que la demande écrit. Le système d'arrivée d'une reprojection est
        // écrit en dernier ; celui d'une conversion, par ses mots, absents du système du point.
        match call["command"].as_str().unwrap() {
            "data.transform_point" => {
                let target = [
                    ("WGS84", 4326),
                    ("Lambert", 2154),
                    ("EPSG:2154", 2154),
                    ("UTM 31N", 32631),
                    ("EPSG:32631", 32631),
                ]
                .iter()
                .filter_map(|(w, code)| e.request.rfind(w).map(|at| (at, *code)))
                .max()
                .map(|(_, code)| code);
                assert_eq!(
                    call["params"]["target_epsg"].as_u64(),
                    target,
                    "{}",
                    e.request
                );
            }
            "coord.convert" => {
                let source = call["params"]["point"]["epsg"].as_u64().unwrap();
                let r = &e.request;
                let target = if r.contains("MGRS") || r.contains("USNG") {
                    "mgrs"
                } else if source == 4326 && r.contains("UTM") {
                    "utm"
                } else {
                    assert!(
                        [
                            "latitude et longitude",
                            "latitude et la longitude",
                            "WGS84",
                            "décimaux",
                            "GPS",
                            "géographiques"
                        ]
                        .iter()
                        .any(|w| r.contains(w)),
                        "{r}"
                    );
                    "wgs84"
                };
                assert_eq!(call["params"]["to"], json!([target]), "{r}");
            }
            _ => {}
        }
        let point = ["point", "observer"]
            .iter()
            .find_map(|k| call["params"].get(*k))
            .unwrap();
        let (x, y) = (&point["x"], &point["y"]);
        let forms = |v: &Value| -> Vec<String> {
            match v.as_u64() {
                Some(n) => vec![thousands(n), n.to_string()],
                None => {
                    let n = (v.as_f64().unwrap() * 10_000.0).round() as u64;
                    vec![format!("{},{:04}", n / 10_000, n % 10_000)]
                }
            }
        };
        let labelled = |label: &[&str], after: &[&str], v: &Value| -> Option<usize> {
            forms(v).iter().find_map(|f| {
                label
                    .iter()
                    .find_map(|l| e.request.find(&format!("{l}{f}")))
                    .or_else(|| {
                        after
                            .iter()
                            .find_map(|a| e.request.find(&format!("{f}{a}")))
                    })
            })
        };
        let east = labelled(&["E = ", "E : ", "E ", "est ", "longitude "], &[" E"], x)
            .unwrap_or_else(|| panic!("est mal étiqueté : {}", e.request));
        let north = labelled(&["N = ", "N : ", "N ", "nord ", "latitude "], &[" N"], y)
            .unwrap_or_else(|| panic!("nord mal étiqueté : {}", e.request));
        // L'ordre ordinaire : la latitude d'abord en WGS84, l'est d'abord en projeté.
        let wgs84 = point["epsg"] == 4326;
        if (north < east) != wgs84 {
            inverted += 1;
        } else {
            ordinary += 1;
        }
    }
    assert!(
        inverted > 2 * ordinary && ordinary > 0,
        "{inverted} {ordinary}"
    );
    // Séance 2 de 5.54 : la ligne de vue entre deux points étiquetés s'y ajoute.
    for command in [
        "data.transform_point",
        "terrain.viewshed",
        "terrain.line_of_sight",
        "coord.convert",
    ] {
        assert!(commands.contains(command), "{command}");
    }
}

/// Le jeu graine 1 complet et le jeu ciblé de la séance 2 de 5.54, partagés par ses tests.
/// Le jeu graine 1 et les jeux ciblés des séances 2 et 3 de 5.54.
pub(super) fn default_and_session_sets() -> Vec<Example> {
    let (mut examples, _) = crate::generate(crate::DEFAULT_SEED, crate::DEFAULT_COUNT);
    for families in [
        crate::SECOND_SESSION_FAMILIES,
        crate::THIRD_SESSION_FAMILIES,
    ] {
        let (focus, _) =
            crate::generate_families(crate::FOCUS_SEED, crate::FOCUS_COUNT, families).unwrap();
        examples.extend(focus);
    }
    examples
}

/// Une tournure de ligne de vue : voir un point B depuis un point A. « Que voit-on depuis A »,
/// « depuis combien de points voit-on chaque endroit » restent des champs de vision.
pub(super) fn line_of_sight_wording(request: &str) -> bool {
    let r = request.to_lowercase();
    [
        "voit-on le ",
        "voit-on la ",
        "voit-on l'",
        "aperçoit-on le ",
        "aperçoit-on la ",
        " est-il visible ",
        " est-elle visible ",
        " se voit-il ",
        " se voit-elle ",
    ]
    .iter()
    .any(|w| r.contains(w))
}

#[test]
fn the_viewshed_families_never_use_a_line_of_sight_wording() {
    // La réciproque : les familles du champ de vision, tirées seules, n'écrivent jamais une
    // tournure de ligne de vue.
    for make in [
        champ_de_vision as fn(&mut Rng) -> Option<Example>,
        champ_de_vision_cumule,
        options_ecrites,
        terrain_autre_systeme,
        ordre_nord_est,
    ] {
        for e in valid(make, 600) {
            let viewshed = commands(&e)
                .iter()
                .any(|c| c.starts_with("terrain.viewshed"));
            if viewshed {
                assert!(!line_of_sight_wording(&e.request), "{}", e.request);
            }
        }
    }
    assert!(line_of_sight_wording(
        "Aperçoit-on le point X depuis le point Y ?"
    ));
    assert!(!line_of_sight_wording("Que voit-on depuis le point Y ?"));
    assert!(!line_of_sight_wording(
        "Depuis combien de ces points voit-on chaque endroit : A, B ?"
    ));
}

#[test]
fn every_learned_refusal_is_a_known_constant_and_line_of_sight_wordings_never_a_viewshed() {
    // Séance 2 de 5.54 (refus devenus réflexes) : tout refus appris, au jeu graine 1 comme aux
    // jeux ciblés des séances 2 et 3, a pour raison une constante de `KNOWN_REFUSALS` ; chacune est
    // une phrase affirmative, sans doublon. « Voit-on B depuis A », « B est-il visible »,
    // « B se voit-il » : une ligne de vue, jamais un champ de vision ; un recoupement ne
    // reprojette jamais ses stations.
    let known: HashSet<&str> = KNOWN_REFUSALS.iter().copied().collect();
    assert_eq!(known.len(), KNOWN_REFUSALS.len());
    // Chaque refus connu a ses mots-clés, absents des identifiants du registre.
    let registry = cassini_core::registry::Registry::standard();
    let keyed: Vec<(&str, &[&str])> = ABSENT_FUNCTIONS
        .iter()
        .map(|(r, words, _)| (*r, *words))
        .chain(OTHER_REFUSALS.iter().copied())
        .collect();
    assert_eq!(keyed.iter().map(|(r, _)| *r).collect::<HashSet<_>>(), known);
    assert_eq!(keyed.len(), known.len());
    for (reason, words) in &keyed {
        assert!(!words.is_empty(), "{reason}");
        for word in *words {
            assert!(
                !word.is_empty()
                    && word
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{word}"
            );
            for spec in registry.specs() {
                assert!(!spec.id.contains(word), "{} contient « {word} »", spec.id);
            }
        }
    }
    for reason in KNOWN_REFUSALS {
        assert!(!reason.contains('?') && reason.ends_with('.'), "{reason}");
    }
    for (reason, _, _) in ABSENT_FUNCTIONS {
        assert!(known.contains(reason), "{reason}");
    }
    let mut seen = HashSet::new();
    let mut sighted = 0;
    for e in default_and_session_sets() {
        if e.expected["kind"] == "refusal" {
            let reason = e.expected["reason"].as_str().unwrap();
            assert!(known.contains(reason), "{reason} : {}", e.request);
            seen.insert(reason.to_string());
        }
        if line_of_sight_wording(&e.request) {
            // Ni champ de vision ni refus : une ligne de vue (ou la question d'un point).
            assert_ne!(e.expected["kind"], "refusal", "{}", e.request);
            assert!(!commands(&e).contains(&"terrain.viewshed"), "{}", e.request);
            assert!(
                !commands(&e).contains(&"terrain.viewshed_cumulative"),
                "{}",
                e.request
            );
            sighted += usize::from(commands(&e).contains(&"terrain.line_of_sight"));
        }
        if e.family == "recoupement" {
            assert!(
                !commands(&e).contains(&"data.transform_point"),
                "{}",
                e.request
            );
        }
    }
    assert!(sighted > 100, "{sighted}");
    // Chaque refus connu est appris quelque part.
    assert_eq!(
        seen.len(),
        known.len(),
        "{:?}",
        known
            .difference(&seen.iter().map(String::as_str).collect())
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_bearing_intersection_copies_its_wgs84_or_utm_stations_and_transforms_only_lambert_93() {
    // Séance 2 de 5.54 : le recoupement recopie ses stations en WGS84 ou en UTM ; une station
    // en Lambert-93 (`point_lambert_vers_geo`) passe seule par `data.transform_point`, à côté
    // d'une station en UTM recopiée une fois sur deux.
    let mut systems = HashSet::new();
    for e in geometry_examples(recoupement) {
        assert!(
            !commands(&e).contains(&"data.transform_point"),
            "{}",
            e.request
        );
        let p = &call(&e, 0)["params"];
        for key in ["first", "second"] {
            let epsg = p[key]["epsg"].as_u64().unwrap();
            assert!([4326, 32631, 32632].contains(&epsg), "{}", e.request);
            systems.insert(epsg);
        }
    }
    assert_eq!(systems.len(), 3, "{systems:?}");
    let (mut mixed, mut lambert_only) = (0, 0);
    for e in geometry_examples(point_lambert_vers_geo) {
        let calls = e.expected["calls"].as_array().unwrap();
        let Some(intersection) = calls
            .iter()
            .find(|c| c["command"] == "geo.bearing_intersection")
        else {
            continue;
        };
        let transforms = calls
            .iter()
            .filter(|c| c["command"] == "data.transform_point")
            .count();
        let p = &intersection["params"];
        let utm: Vec<&Value> = ["first", "second"]
            .iter()
            .map(|k| &p[*k])
            .filter(|v| v["epsg"] == 32631)
            .collect();
        // La première station est toujours la transformée, d'un point en Lambert-93 vers
        // 4326 : le recoupement rend son point en WGS84, quel que soit l'ordre écrit.
        let first = p["first"].as_str().expect("première station transformée");
        let k: usize = first
            .strip_prefix("step:")
            .and_then(|r| r.strip_suffix(".point"))
            .unwrap()
            .parse()
            .unwrap();
        let source = &calls[k - 1];
        assert_eq!(source["command"], "data.transform_point", "{}", e.request);
        assert_eq!(source["params"]["point"]["epsg"], 2154, "{}", e.request);
        assert_eq!(source["params"]["target_epsg"], 4326, "{}", e.request);
        match utm.len() {
            0 => {
                assert_eq!(transforms, 2, "{}", e.request);
                lambert_only += 1;
            }
            1 => {
                assert_eq!(transforms, 1, "{}", e.request);
                assert_eq!(p["second"]["epsg"], 32631, "{}", e.request);
                mixed += 1;
            }
            _ => panic!("{}", e.request),
        }
    }
    assert!(mixed > 10 && lambert_only > 10, "{mixed} {lambert_only}");
}

#[test]
fn a_count_of_the_points_seeing_each_place_is_a_cumulative_viewshed_of_two_to_six_points() {
    // Leçon de la remesure : le champ de vision cumulé, ses tournures de décompte, deux à six
    // points.
    let examples = geometry_examples(champ_de_vision_cumule);
    let mut counts = HashSet::new();
    let mut counting = 0;
    for e in &examples {
        assert_eq!(
            commands(e),
            ["terrain.viewshed_cumulative"],
            "{}",
            e.request
        );
        let n = e.expected["calls"][0]["params"]["observers"]
            .as_array()
            .unwrap()
            .len();
        assert!((2..=6).contains(&n), "{n} : {}", e.request);
        counts.insert(n);
        let r = e.request.to_lowercase();
        counting += usize::from(
            ["combien", "décompte", "nombre"]
                .iter()
                .any(|w| r.contains(w)),
        );
    }
    assert_eq!(counts.len(), 5, "{counts:?}");
    assert!(
        counting * 3 >= examples.len(),
        "{counting} / {}",
        examples.len()
    );
}

// -- séance 3 de 5.54 ------------------------------------------------------
