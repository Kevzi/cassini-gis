use super::*;

#[test]
fn thousands_are_separated_by_spaces() {
    assert_eq!(thousands(12500), "12 500");
    assert_eq!(thousands(1000), "1 000");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1_234_567), "1 234 567");
}

#[test]
fn distances_write_their_preposition() {
    let km = Dist {
        value: json!(1),
        unit: "km",
        bare: "un kilomètre".into(),
    };
    assert_eq!(km.de(), "d'un kilomètre");
    let m = Dist {
        value: json!(500),
        unit: "m",
        bare: "500 m".into(),
    };
    assert_eq!(m.de(), "de 500 m");
    assert_eq!(m.json(), json!({"value": 500, "unit": "m"}));
}

#[test]
fn a_distance_in_meters_stays_a_buffer_then_an_intersection() {
    // Le contraire d'un trajet : « à moins de 500 m d'une gare » reste un plan, jamais une
    // question de coordonnées, même quand la couche des gares est là.
    let examples = valid(distance, 300);
    for e in &examples {
        assert_eq!(
            commands(e),
            ["analysis.buffer", "analysis.intersect"],
            "{}",
            e.request
        );
    }
    assert!(examples.iter().any(|e| has_theme(e, "gares")));
}

/// Exemples valides d'une famille, sur `n` tirages.
pub(super) fn valid(make: fn(&mut Rng) -> Option<Example>, n: usize) -> Vec<Example> {
    let registry = cassini_core::registry::Registry::standard();
    let mut rng = Rng::new(7);
    let out: Vec<Example> = (0..n)
        .filter_map(|_| make(&mut rng))
        .inspect(|e| assert_eq!(crate::validate(&registry, e), Ok(()), "{}", e.request))
        .collect();
    assert!(!out.is_empty());
    out
}

pub(super) fn commands(e: &Example) -> Vec<&str> {
    e.expected["calls"]
        .as_array()
        .map(|c| c.iter().map(|s| s["command"].as_str().unwrap()).collect())
        .unwrap_or_default()
}

pub(super) fn has_theme(e: &Example, slug_of: &str) -> bool {
    let t = theme(slug_of);
    e.inventory["layers"].as_array().unwrap().iter().any(|l| {
        let id = l["layer_id"].as_str().unwrap();
        t.slugs.iter().any(|s| id.starts_with(&format!("{s}_")))
    })
}

// -- géométrie (11.12, lot 1) ---------------------------------------------

/// Les exemples d'une famille de géométrie : valides, et leur plan laissé tel quel par le
/// garde-fou des coordonnées avec leur demande (`guard_coordinates(plan) == plan`).
pub(super) fn geometry_examples(make: fn(&mut Rng) -> Option<Example>) -> Vec<Example> {
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(make, 600);
    for e in &examples {
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    examples
}

/// Le nombre `value` est écrit dans la demande, lu comme le lit le garde-fou.
pub(super) fn written(e: &Example, value: &Value) {
    let v = value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} : {}", e.request));
    let numbers = cassini_core::point::request_numbers(&e.request);
    assert!(
        numbers.iter().any(|n| (n - v).abs() < 1e-9),
        "{v} absent : {}",
        e.request
    );
}

pub(super) fn call(e: &Example, k: usize) -> &Value {
    &e.expected["calls"][k]
}

/// Un angle du plan porte toujours son unité, et sa valeur est écrite dans la demande.
pub(super) fn written_angle(e: &Example, angle: &Value) {
    let unit = angle["unit"]
        .as_str()
        .unwrap_or_else(|| panic!("{}", e.request));
    let r = e.request.as_str();
    match unit {
        "gon" => assert!(r.contains(" gr"), "{r}"),
        _ => assert!(r.contains('°') || r.contains("degrés"), "{r}"),
    }
    written(e, &angle["value"]);
}

/// Un résultat demandé en MGRS : `coord.convert` sur le point de l'étape 1, la précision
/// seulement si elle est écrite.
pub(super) fn mgrs_tail(examples: &[Example], command: &str) {
    let (mut with, mut without) = (0, 0);
    for e in examples {
        assert_eq!(commands(e)[0], command, "{}", e.request);
        let asks = e.request.contains("MGRS");
        assert_eq!(commands(e).len(), if asks { 2 } else { 1 }, "{}", e.request);
        if asks {
            with += 1;
            let p = &call(e, 1)["params"];
            assert_eq!(p["point"], "step:1.point", "{}", e.request);
            assert_eq!(p["to"], json!(["mgrs"]), "{}", e.request);
            assert_eq!(
                p.get("mgrs_precision").is_some(),
                e.request.contains("chiffres"),
                "{}",
                e.request
            );
            if let Some(n) = p.get("mgrs_precision") {
                written(e, n);
            }
        } else {
            without += 1;
        }
    }
    assert!(with > 0 && without > 0);
}

#[test]
fn a_conversion_between_wgs84_utm_and_mgrs_is_one_coord_convert() {
    let examples = geometry_examples(conversion_coordonnees);
    let mut inputs = std::collections::BTreeSet::new();
    for e in &examples {
        let r = &e.request;
        let last = call(e, commands(e).len() - 1);
        assert_eq!(last["command"], "coord.convert", "{r}");
        let p = &last["params"];
        let to = p["to"].as_array().unwrap();
        assert!((1..=2).contains(&to.len()), "{r}");
        // Un point en Lambert-93 passe d'abord par `data.transform_point` vers le WGS84.
        if commands(e).len() == 2 {
            assert_eq!(commands(e)[0], "data.transform_point", "{r}");
            assert_eq!(call(e, 0)["params"]["point"]["epsg"], 2154, "{r}");
            assert_eq!(call(e, 0)["params"]["target_epsg"], 4326, "{r}");
            assert_eq!(p["point"], "step:1.point", "{r}");
            assert!(!to.contains(&json!("wgs84")), "{r}");
            inputs.insert("lambert");
        } else if let Some(m) = p["mgrs"].as_str() {
            // MGRS valide et canonique, recopié de la demande.
            let parsed = cassini_core::geodesy::Mgrs::parse(m).unwrap();
            assert_eq!(parsed.canonical(), m, "{r}");
            assert!(!to.contains(&json!("mgrs")), "{r}");
            inputs.insert("mgrs");
        } else {
            let epsg = p["point"]["epsg"].as_u64().unwrap();
            let utm = (32601..=32660).contains(&epsg);
            assert!(epsg == 4326 || utm, "{r}");
            if utm && to == &[json!("utm")] {
                // D'un fuseau UTM à l'autre (report de 11.16) : le fuseau écrit, voisin.
                let zone = p["utm_zone"].as_u64().unwrap_or_else(|| panic!("{r}"));
                assert_eq!(zone.abs_diff(epsg - 32600), 1, "{r}");
                inputs.insert("utm_vers_utm");
            } else {
                assert!(
                    !to.contains(&json!(if utm { "utm" } else { "wgs84" })),
                    "{r}"
                );
                inputs.insert(if utm { "utm" } else { "wgs84" });
            }
        }
        assert_eq!(
            p.get("mgrs_precision").is_some(),
            r.contains("chiffres"),
            "{r}"
        );
        // Le fuseau d'arrivée s'écrit de six façons (`convert_words`) : « dans le fuseau 32 »,
        // « dans la zone 32 », « fuseau 32 », « dans le fuseau UTM 32 », « en UTM zone 32 »,
        // « vers l'UTM 32N » (essais GPU après 11.23). Dans les deux sens : `utm_zone` si et
        // seulement si une de ces écritures est dans la demande. « UTM zone 31 Nord » est le
        // système du point de départ, pas un fuseau d'arrivée.
        let low = r.to_lowercase();
        let zone_written = |z: u64| {
            let low = low.replace(&format!("utm zone {z} nord"), "");
            [
                format!("fuseau {z}"),
                format!("fuseau utm {z}"),
                format!("dans la zone {z}"),
                format!("utm zone {z}"),
                format!("vers l'utm {z}n"),
                format!("coordonnées en utm {z}n"),
            ]
            .iter()
            .any(|f| low.contains(f.as_str()))
        };
        match p.get("utm_zone").and_then(Value::as_u64) {
            Some(z) => assert!(zone_written(z), "{r}"),
            None => assert!((29..=34).all(|z| !zone_written(z)), "{r}"),
        }
        for key in ["mgrs_precision", "utm_zone"] {
            if let Some(n) = p.get(key) {
                written(e, n);
            }
        }
    }
    assert_eq!(inputs.len(), 5, "{inputs:?}");
    assert!(examples.iter().any(|e| call(e, 0)["params"]["to"]
        .as_array()
        .is_some_and(|t| t.len() == 2)));
}

#[test]
fn a_point_in_another_system_is_one_transform_point() {
    let examples = geometry_examples(reprojection_point);
    let mut targets = std::collections::BTreeSet::new();
    for e in &examples {
        let r = &e.request;
        assert_eq!(commands(e), ["data.transform_point"], "{r}");
        let p = &call(e, 0)["params"];
        let (from, to) = (
            p["point"]["epsg"].as_u64().unwrap(),
            p["target_epsg"].clone(),
        );
        assert_ne!(json!(from), to, "{r}");
        // Un système hors WGS84, UTM et MGRS est toujours en jeu.
        assert!(from == 2154 || ![json!(4326)].contains(&to), "{r}");
        assert!(
            from == 2154 || !(32601..=32660).contains(&to.as_u64().unwrap()),
            "{r}"
        );
        written(e, &to);
        targets.insert(to.as_u64().unwrap());
    }
    assert_eq!(
        targets.into_iter().collect::<Vec<_>>(),
        [2154, 3857, 4326, 27572]
    );
}

#[test]
fn a_distance_and_azimuth_takes_the_written_unit_and_reprojects_lambert_first() {
    let examples = geometry_examples(distance_azimut);
    let (mut lambert, mut once) = (0, 0);
    for e in &examples {
        let r = &e.request;
        let last = call(e, commands(e).len() - 1);
        assert_eq!(last["command"], "geo.distance_azimuth", "{r}");
        let p = &last["params"];
        let unit = p.get("unit").and_then(Value::as_str);
        assert_eq!(unit == Some("gon"), r.contains("grades"), "{r}");
        assert_eq!(unit == Some("deg"), r.contains("degrés"), "{r}");
        if commands(e).len() == 3 {
            lambert += 1;
            for k in 0..2 {
                assert_eq!(call(e, k)["command"], "data.transform_point", "{r}");
                assert_eq!(call(e, k)["params"]["point"]["epsg"], 2154, "{r}");
                assert_eq!(call(e, k)["params"]["target_epsg"], 4326, "{r}");
            }
            assert_eq!(p["from"], "step:1.point", "{r}");
            assert_eq!(p["to"], "step:2.point", "{r}");
        } else {
            assert_eq!(commands(e).len(), 1, "{r}");
            assert_ne!(p["from"]["epsg"], 2154, "{r}");
        }
        once += usize::from(r.contains("les points"));
    }
    assert!(lambert > 0 && once > 0);
}

#[test]
fn a_destination_point_takes_the_written_azimuth_and_distance() {
    let examples = geometry_examples(point_projete);
    for e in &examples {
        let p = &call(e, 0)["params"];
        written_angle(e, &p["azimuth"]);
        written(e, &p["distance"]["value"]);
        assert!(["m", "km"].contains(&p["distance"]["unit"].as_str().unwrap()));
    }
    assert!(examples
        .iter()
        .any(|e| call(e, 0)["params"]["azimuth"]["unit"] == "gon"));
    mgrs_tail(&examples, "geo.destination_point");
}

#[test]
fn every_grid_bearing_says_grid_with_named_wgs84_places_and_utm_north() {
    // D5 (après 5.49) : toute demande de `gisement` porte `north: "grid"` ; des lieux nommés
    // suivis de leurs coordonnées WGS84, « nord UTM » et « quadrillage » sont vus, des deux
    // côtés (distance et azimut, point projeté). Jamais un « nord Lambert ».
    let examples = geometry_examples(gisement);
    let (mut named, mut utm_north, mut grid_words) = (HashSet::new(), 0, 0);
    for e in &examples {
        let step = call(e, 0);
        assert_eq!(step["params"]["north"], "grid", "{}", e.request);
        let r = e.request.to_lowercase();
        assert!(!r.contains("lambert"), "{}", e.request);
        if ["château d'eau", "sommet", "refuge", "pylône", "carrefour"]
            .iter()
            .any(|w| r.contains(w))
            && (r.contains("wgs") || r.contains("epsg:4326"))
        {
            named.insert(step["command"].as_str().unwrap().to_string());
        }
        utm_north += usize::from(r.contains("nord utm"));
        grid_words += usize::from(r.contains("quadrillage"));
    }
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(utm_north > 0 && grid_words > 0, "{utm_north} {grid_words}");
    // Le lieu nommé se voit aussi au nord géographique et au nord magnétique : il n'est pas
    // un signe du seul nord du quadrillage.
    for make in [
        distance_azimut as fn(&mut Rng) -> Option<Example>,
        azimut_magnetique,
    ] {
        assert!(valid(make, 600).iter().any(|e| {
            let r = e.request.to_lowercase();
            [
                "refuge du col",
                "sommet de la crête",
                "pylône",
                "carrefour de la route",
                "sommet boisé",
                "château d'eau isolé",
            ]
            .iter()
            .any(|w| r.contains(w))
        }));
    }
}

#[test]
fn a_grid_bearing_says_grid_and_names_its_zone_only_when_written() {
    let examples = geometry_examples(gisement);
    let (mut both, mut zones, mut grads) = (HashSet::new(), 0, 0);
    for e in &examples {
        let step = call(e, 0);
        let p = &step["params"];
        assert_eq!(p["north"], "grid", "{}", e.request);
        both.insert(step["command"].as_str().unwrap().to_string());
        let r = e.request.to_lowercase();
        // 5.49 : « quadrillage UTM » est aussi la tournure du carroyage du PDF ; un gisement
        // ne parle ni de carte ni d'export, et son plan n'a aucun appel `layout.*` : les deux
        // familles ne s'enseignent pas deux plans pour une même demande.
        for w in ["carte", "pdf", "export", "carroyage", "grille", "tous les"] {
            assert!(!r.contains(w), "{w} : {}", e.request);
        }
        for c in e.expected["calls"].as_array().unwrap() {
            assert!(
                !c["command"].as_str().unwrap().starts_with("layout."),
                "{}",
                e.request
            );
        }
        assert!(
            r.contains("gisement") || r.contains("quadrillage") || r.contains("nord utm"),
            "{}",
            e.request
        );
        match p.get("utm_zone") {
            Some(z) => {
                zones += 1;
                let z = z.as_u64().unwrap();
                assert!(
                    r.contains(&format!("quadrillage de la zone {z}"))
                        || r.contains(&format!("quadrillage utm zone {z}"))
                        || r.contains(&format!("fuseau {z}")),
                    "{}",
                    e.request
                );
            }
            None => assert!(
                !r.contains("quadrillage de la zone") && !r.contains("fuseau"),
                "{}",
                e.request
            ),
        }
        if step["command"] == "geo.destination_point" {
            written_angle(e, &p["azimuth"]);
            written(e, &p["distance"]["value"]);
            grads += usize::from(p["azimuth"]["unit"] == "gon");
        } else {
            grads += usize::from(p["unit"] == "gon");
        }
    }
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(zones > 0 && grads > examples.len() / 4, "{zones} {grads}");
    let points: Vec<Example> = examples
        .iter()
        .filter(|e| commands(e)[0] == "geo.destination_point")
        .cloned()
        .collect();
    mgrs_tail(&points, "geo.destination_point");
}

#[test]
fn a_magnetic_azimuth_says_compass_and_writes_its_date_only_when_written() {
    let examples = geometry_examples(azimut_magnetique);
    let (mut both, mut dates, mut grads) = (HashSet::new(), 0, 0);
    for e in &examples {
        let step = call(e, 0);
        let p = &step["params"];
        assert_eq!(p["north"], "magnetic", "{}", e.request);
        assert!(p.get("utm_zone").is_none(), "{}", e.request);
        both.insert(step["command"].as_str().unwrap().to_string());
        let r = e.request.to_lowercase();
        assert!(
            r.contains("magnétique") || r.contains("boussole"),
            "{}",
            e.request
        );
        assert!(
            !r.contains("gisement") && !r.contains("quadrillage"),
            "{}",
            e.request
        );
        match p.get("date") {
            Some(date) => {
                dates += 1;
                let date = cassini_core::wmm::Date::parse(date.as_str().unwrap()).unwrap();
                let day = if date.day == 1 {
                    "1er".to_string()
                } else {
                    date.day.to_string()
                };
                let words = format!("{day} {} {}", MONTHS[date.month as usize - 1], date.year);
                let numeric = format!("{:02}/{:02}/{}", date.day, date.month, date.year);
                assert!(
                    r.contains(&words) || r.contains(&numeric) || r.contains(&date.to_string()),
                    "{}",
                    e.request
                );
            }
            None => assert!(
                !r.contains("date") && !r.contains("déclinaison du"),
                "{}",
                e.request
            ),
        }
        if step["command"] == "geo.destination_point" {
            written_angle(e, &p["azimuth"]);
            written(e, &p["distance"]["value"]);
            grads += usize::from(p["azimuth"]["unit"] == "gon");
        } else {
            grads += usize::from(p["unit"] == "gon");
        }
    }
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(dates > examples.len() / 5 && grads > 0, "{dates} {grads}");
    // Des dates en JJ/MM/AAAA, des fins de mois et des dates hors de la validité du WMM2025.
    let all: Vec<&str> = examples
        .iter()
        .filter_map(|e| call(e, 0)["params"]["date"].as_str())
        .collect();
    assert!(
        all.iter().any(|d| d.ends_with("-31") || d.ends_with("-30")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|d| d.starts_with("2030") || d.starts_with("2031")),
        "{all:?}"
    );
    assert!(
        examples.iter().any(|e| e.request.contains("/20")),
        "aucune date JJ/MM/AAAA"
    );
    let points: Vec<Example> = examples
        .iter()
        .filter(|e| commands(e)[0] == "geo.destination_point")
        .cloned()
        .collect();
    mgrs_tail(&points, "geo.destination_point");
}

#[test]
fn the_geometry_steps_of_the_core_run_without_error() {
    // Les commandes de géométrie du noyau, exécutées sur chaque exemple : un recoupement
    // dont les visées ne se coupent pas en avant, ou un point projeté hors de la grille UTM,
    // apprendrait un plan qui échoue.
    let registry = cassini_core::registry::Registry::standard();
    for make in [
        point_projete as fn(&mut Rng) -> Option<Example>,
        gisement,
        azimut_magnetique,
        recoupement,
        distance_azimut,
        conversion_coordonnees,
    ] {
        for e in valid(make, 600) {
            let step = call(&e, 0);
            let params = &step["params"];
            if step["command"] == "data.transform_point" {
                continue;
            }
            let out = registry.call(step["command"].as_str().unwrap(), params.clone());
            assert!(out.is_ok(), "{out:?} : {}", e.request);
        }
    }
}

#[test]
fn a_bearing_intersection_takes_both_written_azimuths() {
    let examples = geometry_examples(recoupement);
    for e in &examples {
        let p = &call(e, 0)["params"];
        written_angle(e, &p["first_azimuth"]);
        written_angle(e, &p["second_azimuth"]);
        assert_eq!(p["first_azimuth"]["unit"], p["second_azimuth"]["unit"]);
    }
    mgrs_tail(&examples, "geo.bearing_intersection");
}

// -- formulations de géométrie et de terrain (5.53, livrable 4) ----------------

/// La demande en minuscules, ses angles écrits (« 45° », « 45 degrés », « 50 gr »,
/// « 50 grades ») remplacés par `{az}`, l'emplacement des listes `*_HEADINGS`.
pub(super) fn masked_request(r: &str) -> String {
    let chars: Vec<char> = r.to_lowercase().chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() && (i == 0 || !chars[i - 1].is_alphanumeric()) {
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let rest: String = chars[j..].iter().collect();
            let unit = ["°", " degrés", " grades", " gr"].iter().find(|u| {
                rest.starts_with(*u) && !rest[u.len()..].starts_with(|c: char| c.is_alphanumeric())
            });
            if let Some(u) = unit {
                out.push_str("{az}");
                i = j + u.chars().count();
            } else {
                out.extend(&chars[i..j]);
                i = j;
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// La tournure `w` de `list` est-elle celle tirée dans la demande masquée `r` : écrite en
/// entier, article compris, bornée par des non-lettres, et non couverte par une tournure plus
/// longue de la même liste qui la contient (« l'azimut » dans « l'azimut vrai » ne compte
/// pas). Un `{of}` est un joker : les morceaux autour, dans l'ordre.
pub(super) fn drawn(r: &str, w: &str, list: &[&str]) -> bool {
    let w = w.to_lowercase();
    if w.contains("{of}") {
        let mut rest = r;
        for chunk in w.split("{of}") {
            match rest.find(chunk) {
                Some(k) => rest = &rest[k + chunk.len()..],
                None => return false,
            }
        }
        return true;
    }
    let longer: Vec<String> = list
        .iter()
        .map(|f| f.to_lowercase())
        .filter(|f| *f != w && f.contains(w.as_str()))
        .collect();
    r.match_indices(w.as_str()).any(|(i, _)| {
        let before = r[..i].chars().last().is_none_or(|c| !c.is_alphanumeric());
        let after = r[i + w.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        before
            && after
            && !longer.iter().any(|f| {
                f.match_indices(w.as_str())
                    .any(|(k, _)| i >= k && r[i - k..].starts_with(f.as_str()))
            })
    })
}

/// Le verbe `v` (gabarit à emplacements) est-il celui de la demande : elle commence par sa
/// tête (avant le premier emplacement) et contient sa queue (après le dernier).
pub(super) fn drawn_verb(r: &str, v: &str) -> bool {
    let v = v.to_lowercase();
    // Un verbe sans emplacement (« donne ») est suivi d'une espace.
    let head = match v.find('{') {
        Some(k) => v[..k].to_string(),
        None => format!("{v} "),
    };
    let tail = &v[v.rfind('}').map_or(v.len(), |k| k + 1)..];
    r.starts_with(head.as_str()) && (tail.is_empty() || r.contains(tail))
}

pub(super) type FamilyFn = fn(&mut Rng) -> Option<Example>;

/// Une liste de tournures : son nom, ses tournures, si ce sont des verbes (gabarits), les
/// familles qui la tirent et les commandes dont le plan l'emploie (la branche qui la sert).
pub(super) struct WordingList {
    pub(super) name: &'static str,
    pub(super) words: Vec<&'static str>,
    pub(super) verbs: bool,
    pub(super) makes: Vec<FamilyFn>,
    pub(super) commands: &'static [&'static str],
}

pub(super) fn wording_lists() -> Vec<WordingList> {
    let verbs = |l: &[(&'static str, bool)]| l.iter().map(|(v, _)| *v).collect::<Vec<_>>();
    fn list(
        name: &'static str,
        words: &[&'static str],
        makes: Vec<FamilyFn>,
        commands: &'static [&'static str],
    ) -> WordingList {
        WordingList {
            name,
            words: words.to_vec(),
            verbs: false,
            makes,
            commands,
        }
    }
    const DA: &[&str] = &["geo.distance_azimuth"];
    const DP: &[&str] = &["geo.destination_point"];
    vec![
        list(
            "TRUE_NORTH_WORDS",
            TRUE_NORTH_WORDS,
            vec![distance_azimut],
            DA,
        ),
        list(
            "TRUE_NORTH_HEADINGS",
            TRUE_NORTH_HEADINGS,
            vec![point_projete],
            DP,
        ),
        list("DISTANCE_WORDS", DISTANCE_WORDS, vec![distance_azimut], DA),
        list(
            "DISTANCE_QUESTIONS",
            DISTANCE_QUESTIONS,
            vec![distance_azimut],
            DA,
        ),
        list("GRID_NORTH_WORDS", GRID_NORTH_WORDS, vec![gisement], DA),
        list(
            "GRID_NORTH_HEADINGS",
            GRID_NORTH_HEADINGS,
            vec![gisement],
            DP,
        ),
        list(
            "MAGNETIC_NORTH_WORDS",
            MAGNETIC_NORTH_WORDS,
            vec![azimut_magnetique],
            DA,
        ),
        list(
            "MAGNETIC_NORTH_HEADINGS",
            MAGNETIC_NORTH_HEADINGS,
            vec![azimut_magnetique],
            DP,
        ),
        WordingList {
            name: "DESTINATION_VERBS",
            words: verbs(DESTINATION_VERBS),
            verbs: true,
            makes: vec![point_projete, gisement, azimut_magnetique],
            commands: DP,
        },
        WordingList {
            name: "MEASURE_VERBS",
            words: MEASURE_VERBS.to_vec(),
            verbs: true,
            makes: vec![distance_azimut, gisement, azimut_magnetique],
            commands: DA,
        },
        list(
            "INTERSECTION_WORDS",
            INTERSECTION_WORDS,
            vec![recoupement],
            &["geo.bearing_intersection"],
        ),
        list("SLOPE_WORDS", SLOPE_WORDS, vec![pente], &["terrain.slope"]),
        list(
            "ASPECT_WORDS",
            ASPECT_WORDS,
            vec![exposition],
            &["terrain.aspect"],
        ),
        list(
            "HILLSHADE_WORDS",
            HILLSHADE_WORDS,
            vec![ombrage],
            &["terrain.hillshade"],
        ),
        list(
            "PEAK_WORDS",
            PEAK_WORDS,
            vec![points_hauts],
            &["terrain.peaks"],
        ),
        list(
            "VIEWSHED_WORDS",
            VIEWSHED_WORDS,
            vec![champ_de_vision],
            &["terrain.viewshed"],
        ),
        list(
            "LINE_OF_SIGHT_WORDS",
            LINE_OF_SIGHT_WORDS,
            vec![ligne_de_vue],
            &["terrain.line_of_sight"],
        ),
        list(
            "CUMULATIVE_VIEWSHED_WORDS",
            CUMULATIVE_VIEWSHED_WORDS,
            vec![champ_de_vision_cumule],
            &["terrain.viewshed_cumulative"],
        ),
        WordingList {
            name: "DEM_PRODUCT_VERBS",
            words: verbs(DEM_PRODUCT_VERBS),
            verbs: true,
            makes: vec![pente, exposition],
            commands: &["terrain.slope", "terrain.aspect"],
        },
        // Ajouts de 5.53 aux conversions, à la reprojection d'un point et aux grilles du PDF.
        list(
            "convert_words",
            &[
                "en degrés décimaux",
                "coordonnées gps (wgs84)",
                "coordonnées mgrs",
                "référence usng",
            ],
            vec![conversion_coordonnees],
            &["coord.convert"],
        ),
        list(
            "TO_LAMBERT",
            &["en rgf93 / lambert-93"],
            vec![reprojection_point],
            &["data.transform_point"],
        ),
        list(
            "grilles du PDF (UTM)",
            &["quadrillage kilométrique utm"],
            vec![carroyage_utm_projet],
            &["layout.export_pdf"],
        ),
        list(
            "grilles du PDF (MGRS)",
            &["quadrillage mgrs"],
            vec![carroyage_mgrs],
            &["layout.export_pdf"],
        ),
        list(
            "grilles du PDF (degrés)",
            &["méridiens et parallèles"],
            vec![export_pdf_format],
            &["layout.export_pdf"],
        ),
    ]
}

/// Les demandes masquées des exemples dont le plan appelle une des `commands`.
pub(super) fn requests_of(examples: &[Example], wanted: &[&str]) -> Vec<String> {
    examples
        .iter()
        .filter(|e| commands(e).iter().any(|c| wanted.contains(c)))
        .map(|e| masked_request(&e.request))
        .collect()
}

/// La tournure `w` de la liste `l` est-elle tirée dans une des demandes.
pub(super) fn seen_in(requests: &[String], l: &WordingList, w: &str) -> bool {
    // « quadrillage MGRS » nu, jamais celui d'un « quadrillage MGRS étiqueté ».
    let context: Vec<&str> = if l.name == "grilles du PDF (MGRS)" {
        vec!["quadrillage mgrs", "quadrillage mgrs étiqueté"]
    } else {
        l.words.clone()
    };
    requests.iter().any(|r| {
        if l.verbs {
            drawn_verb(r, w)
        } else {
            drawn(r, w, &context)
        }
    })
}

#[test]
fn every_wording_of_every_list_is_generated() {
    for l in wording_lists() {
        let examples: Vec<Example> = l.makes.iter().flat_map(|m| valid(*m, 600)).collect();
        let requests = requests_of(&examples, l.commands);
        assert!(!requests.is_empty(), "{}", l.name);
        for w in &l.words {
            assert!(
                seen_in(&requests, &l, w),
                "{} : « {w} » jamais tirée",
                l.name
            );
        }
    }
}

#[test]
fn a_wording_is_recognised_only_as_drawn() {
    let r = masked_request("Calcule l'azimut vrai du point A au point B, à 45° (en degrés)");
    assert!(drawn(&r, "l'azimut vrai", TRUE_NORTH_WORDS));
    assert!(!drawn(&r, "l'azimut", TRUE_NORTH_WORDS));
    assert!(drawn(&r, "à {az}", &["à {az}"]));
    assert!(!drawn(
        &masked_request("les pentes du MNT"),
        "la pente",
        SLOPE_WORDS
    ));
    assert!(drawn_verb(
        &masked_request("Je pars du point A et je marche 2 km à 45°. Où suis-je ?"),
        "je pars {de_p} et je marche {d} {h}. Où suis-je"
    ));
    assert!(!drawn_verb(
        &masked_request(
            "Je pars du point A et je marche 2 km à 45° : quel est le point d'arrivée ?"
        ),
        "je pars {de_p} et je marche {d} {h}. Où suis-je"
    ));
}

/// Les nords qu'une demande nomme : `grid`, `magnetic`, `true`. « L'azimut » et « la
/// direction » nus ne nomment aucun nord : ils comptent comme nord vrai.
pub(super) fn norths_written(request: &str) -> Vec<&'static str> {
    let r = request.to_lowercase();
    let mut out = Vec::new();
    if ["gisement", "quadrillage", "nord utm"]
        .iter()
        .any(|m| r.contains(m))
    {
        out.push("grid");
    }
    if ["magnétique", "boussole"].iter().any(|m| r.contains(m)) {
        out.push("magnetic");
    }
    if ["nord géographique", "azimut géographique", "azimut vrai"]
        .iter()
        .any(|m| r.contains(m))
    {
        out.push("true");
    }
    out
}

/// Une demande d'azimut parle d'un seul nord, et son plan porte le `north` de sa liste :
/// `grid`, `magnetic`, ou rien pour le nord vrai, nommé ou nu (D1). Un recoupement est au
/// nord vrai seul (D4).
pub(super) fn one_north_per_request(e: &Example) {
    let written = norths_written(&e.request);
    assert!(written.len() <= 1, "deux nords {written:?} : {}", e.request);
    for c in e.expected["calls"].as_array().into_iter().flatten() {
        let north = c["params"].get("north").and_then(Value::as_str);
        match c["command"].as_str().unwrap() {
            "geo.distance_azimuth" | "geo.destination_point" => {
                let expected = match written.first() {
                    Some(&"grid") => Some("grid"),
                    Some(&"magnetic") => Some("magnetic"),
                    _ => None,
                };
                assert_eq!(north, expected, "{}", e.request);
            }
            "geo.bearing_intersection" => {
                assert!(written.is_empty() || written == ["true"], "{}", e.request);
                assert!(north.is_none(), "{}", e.request);
            }
            _ => {}
        }
    }
}

#[test]
fn a_request_speaks_of_one_north_and_its_plan_carries_it() {
    let (mut named, mut bare) = (HashSet::new(), 0);
    for make in [
        distance_azimut as FamilyFn,
        point_projete,
        gisement,
        azimut_magnetique,
        recoupement,
    ] {
        for e in geometry_examples(make) {
            one_north_per_request(&e);
            let written = norths_written(&e.request);
            bare += usize::from(written.is_empty());
            named.extend(written);
        }
    }
    assert_eq!(named.len(), 3, "{named:?}");
    assert!(bare > 0);
    // Le nord vrai, nommé ou nu, n'a pas de `north` (D1).
    for e in valid(distance_azimut, 600)
        .into_iter()
        .chain(valid(point_projete, 600))
    {
        for c in e.expected["calls"].as_array().unwrap() {
            assert!(c["params"].get("north").is_none(), "{}", e.request);
        }
    }
}

#[test]
fn every_ambiguous_term_is_caught_and_its_neighbours_are_not() {
    // (phrase, indice de l'entrée de `AMBIGUOUS_TERMS` qui la prend).
    let caught: &[(&str, usize)] = &[
        ("Quel cap faut-il prendre ?", 0),
        ("Donne le cap magnétique, puis le cap vers le refuge.", 0),
        ("Le gisement Lambert du point A au point B.", 1),
        ("Donne le gisement en Lambert-93 du point A au point B.", 1),
        ("Le gisement dans le quadrillage Lambert du point A.", 1),
        ("L'azimut en nord Lambert du point A au point B.", 2),
        ("Donne les coordonnées kilométriques du point.", 3),
        ("Convertis le point en degrés, minutes et secondes.", 4),
        ("Convertis le point en degrés minutes secondes.", 4),
        ("Donne la position en DMS.", 4),
        ("Écris les coordonnées en sexagésimal.", 4),
        ("Recoupement de deux relèvements à la boussole.", 5),
        ("Recoupe à la boussole les deux visées.", 5),
        (
            "Je vise le clocher à 40° et le château d'eau à 300°. Où suis-je ?",
            6,
        ),
        ("Deux repères relevés à 40° et 300° : où suis-je ?", 6),
        ("Trouve les crêtes du MNT.", 7),
        ("Trace la ligne de crête du MNT.", 7),
        ("Liste les points cotés du MNT.", 8),
        ("Fais une triangulation des trois points.", 9),
    ];
    let mut pinned = HashSet::new();
    for (sentence, k) in caught {
        assert_eq!(
            ambiguous_term(sentence),
            Some(AMBIGUOUS_TERMS[*k].why),
            "{sentence}"
        );
        pinned.insert(*k);
    }
    assert_eq!(pinned.len(), AMBIGUOUS_TERMS.len(), "entrée non épinglée");
    for sentence in [
        "Donne le cap magnétique du point A au point B.",
        "Les captages de la commune.",
        "Le sommet de la crête (48,1 N, 2,3 E, WGS84).",
        "Des coordonnées kilométriques en Lambert-93.",
        "Je pars du point A et je marche 800 m à l'azimut 200°. Où suis-je ?",
        "Je marche 2 km à 120° à la boussole.",
        "Calcule le recoupement : 40° depuis le point A, 310° depuis le point B.",
    ] {
        assert_eq!(ambiguous_term(sentence), None, "{sentence}");
    }
}

#[test]
fn the_default_set_has_every_wording_list_one_north_per_request_and_no_ambiguous_term() {
    for seed in 1..=5 {
        let (examples, _) = crate::generate(seed, crate::DEFAULT_COUNT);
        for e in &examples {
            if let Some(why) = ambiguous_term(&e.request) {
                panic!("graine {seed}, tournure ambiguë ({why}) : {}", e.request);
            }
            if commands(e).iter().any(|c| c.starts_with("geo.")) {
                one_north_per_request(e);
            }
        }
        if seed != crate::DEFAULT_SEED {
            continue;
        }
        for l in wording_lists() {
            let requests = requests_of(&examples, l.commands);
            assert!(
                l.words.iter().any(|w| seen_in(&requests, &l, w)),
                "{} absente du jeu par défaut",
                l.name
            );
        }
    }
}
