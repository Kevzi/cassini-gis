use super::*;

#[test]
fn a_page_out_of_the_series_and_printing_stay_refusals() {
    // 11.12, lot 3 (décision 2) : A5, lettre US, impression et exemplaires restent des
    // refus, chacun avec sa raison.
    let mut rng = Rng::new(5);
    let (mut pages, mut prints) = (0, 0);
    for _ in 0..2000 {
        let Some(e) = refus_hors_registre(&mut rng) else {
            continue;
        };
        let r = e.request.to_lowercase();
        if r.contains("a5") || r.contains("lettre us") {
            pages += 1;
            assert_eq!(e.expected, refusal(NO_PAGE_SIZE), "{}", e.request);
        } else if r.contains("exemplaires") || r.contains("imprimante") {
            prints += 1;
            assert_eq!(e.expected, refusal(NO_PRINTING), "{}", e.request);
        }
    }
    assert!(pages > 0 && prints > 0);
}

#[test]
fn an_export_at_a_format_carries_only_the_written_parameters() {
    // 11.12, lot 3 : clés attendues seules, valeurs du catalogue, chaque valeur retrouvée
    // écrite dans la demande, intervalle et unité recopiés, un seul export par plan.
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(export_pdf_format, 800);
    let (mut questions, mut searches, mut alone) = (0, 0, 0);
    let (mut from_inventory, mut utm_questions, mut written_over_inventory) = (0, 0, 0);
    let mut seen = BTreeSet::new();
    for e in &examples {
        assert_eq!(e.family, "export_pdf_format");
        let r = e.request.to_lowercase();
        let project_utm = e.inventory["project"]["utm_epsg"].as_u64();
        assert!(
            !r.contains("mgrs") && !r.contains("exemplaire"),
            "{}",
            e.request
        );
        if e.expected["kind"] == "question" {
            questions += 1;
            assert_eq!(e.expected["question"], GRID_SYSTEM_QUESTION);
            // Un carroyage écrit sans son système : ni Lambert, ni zone UTM, ni degrés.
            let named = ["lambert", "utm 3", "utm zone", "°", "degré", "grade", "gr "]
                .iter()
                .any(|w| r.contains(w));
            assert!(!named, "{}", e.request);
            // Un carroyage UTM sans fuseau ne se demande que si l'inventaire n'en a pas.
            if r.contains("utm") {
                utm_questions += 1;
                assert_eq!(project_utm, None, "{}", e.request);
            }
            assert!(
                ["carroyage", "quadrillage", "grille"]
                    .iter()
                    .any(|w| r.contains(w)),
                "{}",
                e.request
            );
            continue;
        }
        let calls = e.expected["calls"].as_array().unwrap();
        let exports: Vec<&Value> = calls
            .iter()
            .filter(|c| c["command"] == "layout.export_pdf")
            .collect();
        assert_eq!(exports.len(), 1, "{}", e.request);
        assert_eq!(
            calls.last().unwrap()["command"],
            "layout.export_pdf",
            "{}",
            e.request
        );
        if calls.len() > 1 {
            searches += 1;
        } else {
            alone += 1;
        }
        let params = exports[0]["params"].as_object().unwrap();
        assert!(params["title"].as_str().is_some_and(|t| !t.is_empty()));
        let keys: BTreeSet<&str> = params.keys().map(String::as_str).collect();
        assert!(keys.len() >= 2, "{}", e.request);
        for k in &keys {
            assert!(
                ["title", "page_size", "orientation", "grid"].contains(k),
                "{k} : {}",
                e.request
            );
        }
        if let Some(size) = params.get("page_size") {
            let size = size.as_str().unwrap();
            let (_, written) = PAGE_SIZES.iter().find(|(v, _)| *v == size).unwrap();
            assert!(e.request.contains(written), "{size} : {}", e.request);
            seen.insert(size.to_string());
        } else {
            for (_, written) in PAGE_SIZES {
                assert!(!e.request.contains(written), "{}", e.request);
            }
        }
        match params.get("orientation").and_then(Value::as_str) {
            Some("portrait") => {
                assert!(r.contains("portrait") || r.contains("à la française"));
                seen.insert("portrait".into());
            }
            Some("landscape") => {
                assert!(r.contains("paysage") || r.contains("à l'italienne"));
                seen.insert("landscape".into());
            }
            Some(o) => panic!("orientation {o}"),
            None => {
                for w in ["portrait", "paysage", "française", "italienne"] {
                    assert!(!r.contains(w), "{}", e.request);
                }
            }
        }
        match params.get("grid") {
            Some(grid) => {
                let interval = &grid["interval"];
                let unit = interval["unit"].as_str().unwrap();
                let value = interval["value"].as_f64().unwrap();
                assert!(value > 0.0);
                let words: &[&str] = match grid["kind"].as_str().unwrap() {
                    "degrees" => {
                        assert_eq!(grid.as_object().unwrap().len(), 2);
                        seen.insert("degrees".into());
                        match unit {
                            "deg" => &["°", "degré"],
                            "gon" => &[" gr", "grade"],
                            u => panic!("unité {u}"),
                        }
                    }
                    "projected" => {
                        seen.insert("projected".into());
                        let epsg = grid["epsg"].as_u64().unwrap();
                        let zone_written = ["utm 3", "utm zone"].iter().any(|w| r.contains(w));
                        if epsg == 2154 {
                            assert!(r.contains("lambert"), "{}", e.request);
                        } else if zone_written {
                            assert!((32630..=32632).contains(&epsg), "{epsg}");
                            assert!(
                                {
                                    let z = epsg - 32600;
                                    r.contains(&format!("utm {z}"))
                                        || r.contains(&format!("utm zone {z}"))
                                },
                                "{}",
                                e.request
                            );
                            // Le fuseau écrit l'emporte sur celui de l'inventaire.
                            if project_utm.is_some_and(|u| u != epsg) {
                                written_over_inventory += 1;
                            }
                        } else {
                            // « UTM » sans fuseau : celui du projet, recopié.
                            assert!(r.contains("utm"), "{}", e.request);
                            assert_eq!(Some(epsg), project_utm, "{}", e.request);
                            from_inventory += 1;
                        }
                        match unit {
                            "m" => &[" m", "mètre"],
                            "km" => &["km", "kilomètre"],
                            u => panic!("unité {u}"),
                        }
                    }
                    k => panic!("grille {k}"),
                };
                let number = if grid["kind"] == "degrees" {
                    decimal_fr(value)
                } else {
                    thousands(value as u64)
                };
                assert!(
                    words
                        .iter()
                        .any(|w| e.request.contains(&format!("{number}{w}"))
                            || e.request.contains(&format!("{number} {}", w.trim())))
                        || (value == 1.0 && unit == "km" && r.contains("au kilomètre")),
                    "{number} {unit} : {}",
                    e.request
                );
            }
            None => {
                for w in ["carroyage", "quadrillage", "graticule", "grille"] {
                    assert!(!r.contains(w), "{}", e.request);
                }
            }
        }
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    assert!(questions > 0 && searches > 0 && alone > 0);
    // Les trois cas du fuseau : recopié de l'inventaire, demandé faute d'inventaire, écrit
    // et différent de celui de l'inventaire.
    assert!(
        from_inventory > 0 && utm_questions > 0 && written_over_inventory > 0,
        "{from_inventory} {utm_questions} {written_over_inventory}"
    );
    for v in [
        "a4",
        "a3",
        "a2",
        "a1",
        "a0",
        "portrait",
        "landscape",
        "degrees",
        "projected",
    ] {
        assert!(seen.contains(v), "{v} absent");
    }
}

#[test]
fn page_words_and_grid_steps_are_written_with_their_unit() {
    assert_eq!(decimal_fr(0.01), "0,01");
    assert_eq!(decimal_fr(5.0), "5");
    assert_eq!(number_json(1.0), json!(1));
    assert_eq!(number_json(0.5), json!(0.5));
    let mut rng = Rng::new(5);
    for _ in 0..50 {
        let t = distance_step_text(&mut rng, 1000, "m");
        assert!(t == "1 000 m" || t == "1 000 mètres", "{t}");
        let t = distance_step_text(&mut rng, 1, "km");
        assert!(t == "1 km" || t == "1 kilomètre", "{t}");
        let t = page_words(&mut rng, Some("A3"), None);
        assert!(t.starts_with(' ') && t.contains("A3"), "{t}");
        for p in [true, false] {
            let t = page_words(&mut rng, None, Some(p));
            let words: &[&str] = if p {
                &["portrait", "à la française"]
            } else {
                &["paysage", "à l'italienne"]
            };
            assert!(words.iter().any(|w| t.contains(w)), "{t}");
            let t = page_words(&mut rng, Some("A0"), Some(p));
            assert!(t.contains("A0"), "{t}");
            assert!(words.iter().any(|w| t.contains(w)), "{t}");
        }
        assert_eq!(page_words(&mut rng, None, None), "");
    }
}

#[test]
fn an_export_at_a_scale_carries_the_written_number_and_passes_the_guard() {
    // 5.38 : `scale` est l'entier écrit dans la demande, quelle que soit sa forme ; ce
    // n'est pas un `Point`, le garde-fou laisse le plan.
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(export_pdf_scale, 400);
    for e in &examples {
        assert_eq!(e.family, "export_pdf_scale");
        let calls = e.expected["calls"].as_array().unwrap();
        let last = calls.last().unwrap();
        assert_eq!(last["command"], "layout.export_pdf", "{}", e.request);
        let scale = last["params"]["scale"].as_u64().expect("scale entier");
        assert!(SCALES.contains(&scale), "{scale}");
        let written = [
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
            written.iter().any(|w| e.request.contains(w.as_str())),
            "{scale} {}",
            e.request
        );
        if e.request.contains(&format!("1:{}k", scale / 1000)) {
            assert!(scale.is_multiple_of(1000), "{}", e.request);
        }
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    assert!(examples.iter().any(|e| {
        let scale = e.expected["calls"].as_array().unwrap().last().unwrap()["params"]["scale"]
            .as_u64()
            .unwrap();
        e.request.contains(&format!("1:{}k", scale / 1000))
    }));
    for form in [
        "au 1:",
        "au 1/",
        "000e",
        "à l'échelle 1/",
        "au 1 : ",
        "000ème",
    ] {
        assert!(examples.iter().any(|e| e.request.contains(form)), "{form}");
    }
    // « au 1:25000 » : le nombre collé, sans espace de milliers.
    assert!(examples.iter().any(|e| {
        let scale = e.expected["calls"].as_array().unwrap().last().unwrap()["params"]["scale"]
            .as_u64()
            .unwrap();
        scale >= 10000 && e.request.contains(&format!("au 1:{scale}"))
    }));
    assert!(examples.iter().any(|e| commands(e).len() > 1));
    assert!(examples.iter().any(|e| commands(e).len() == 1));
}

/// Le MNT d'un plan de terrain : la couche raster dont `dem` est la `source`.
pub(super) fn cited_dem(e: &Example) -> &Value {
    cited_raster(e, "dem")
}

/// La couche raster dont le paramètre `key` de la première étape est la `source`.
pub(super) fn cited_raster<'a>(e: &'a Example, key: &str) -> &'a Value {
    // La première étape qui cite le raster par sa source (pas par `step:k`).
    let path = e.expected["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["params"][key].as_str())
        .find(|p| !p.starts_with("step:"))
        .unwrap_or_else(|| panic!("aucune étape ne cite « {key} » : {}", e.request));
    e.inventory["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "raster" && l["source"] == path)
        .unwrap_or_else(|| panic!("raster « {path} » absent : {}", e.request))
}

/// Les exemples d'une famille de terrain : une étape, la commande attendue, le `dem` source
/// d'un raster de l'inventaire, aucun paramètre de plus que ceux qu'elle écrit, et le
/// garde-fou qui laisse le plan.
pub(super) fn terrain_examples(
    make: fn(&mut Rng) -> Option<Example>,
    command: &str,
    allowed: &[&str],
) -> Vec<Example> {
    let registry = cassini_core::registry::Registry::standard();
    // Les questions des points d'un autre système (2026-11-08) sont retirées en 11.23 : le
    // noyau convertit chaque point. Une question fait échouer l'essai.
    let all = valid(make, 400);
    for e in &all {
        assert_ne!(e.expected["kind"], "question", "{}", e.request);
    }
    let examples: Vec<Example> = all
        .into_iter()
        .filter(|e| e.expected["kind"] == "calls")
        .collect();
    for e in &examples {
        assert_eq!(commands(e), [command], "{}", e.request);
        cited_dem(e);
        let params = e.expected["calls"][0]["params"].as_object().unwrap();
        for key in params.keys() {
            assert!(allowed.contains(&key.as_str()), "{key} : {}", e.request);
        }
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
    }
    examples
}

/// Les points d'un plan de terrain sont dans le système du MNT, quand l'inventaire le
/// donne ; les deux zones UTM et le Lambert-93 sont vus.
pub(super) fn points_in_the_dem_system(examples: &[Example], keys: &[&str]) {
    let mut systems = std::collections::BTreeSet::new();
    for e in examples {
        let dem = cited_dem(e);
        for key in keys {
            let epsg = &e.expected["calls"][0]["params"][key]["epsg"];
            if let Some(d) = dem.get("epsg") {
                assert_eq!(d, epsg, "{}", e.request);
            }
            systems.insert(epsg.as_u64().unwrap());
        }
    }
    assert_eq!(
        systems.into_iter().collect::<Vec<_>>(),
        [2154, 32631, 32632]
    );
    for form in [
        "UTM 31N",
        "UTM 32 N",
        "UTM zone 31 Nord",
        "UTM32N",
        "Lambert",
    ] {
        assert!(examples.iter().any(|e| e.request.contains(form)), "{form}");
    }
}

/// Un paramètre facultatif n'est au plan que si la demande l'écrit.
pub(super) fn written_only(examples: &[Example], key: &str, markers: &[&str]) {
    let (mut with, mut without) = (0, 0);
    for e in examples {
        let written = markers.iter().any(|m| e.request.contains(m));
        let planned = e.expected["calls"][0]["params"].get(key).is_some();
        assert_eq!(written, planned, "{key} : {}", e.request);
        if planned {
            with += 1;
        } else {
            without += 1;
        }
    }
    assert!(with > 0 && without > 0, "{key}");
}

pub(super) const EYE_MARKERS: &[&str] = &["œil", "observateur", "de hauteur"];

#[test]
fn a_slope_carries_the_dem_source_and_the_written_unit() {
    let examples = terrain_examples(pente, "terrain.slope", &["dem", "unit"]);
    for e in &examples {
        let unit = &e.expected["calls"][0]["params"]["unit"];
        let r = &e.request;
        let degrees = r.contains("degrés") || r.contains('°');
        assert_eq!(unit == "degrees", degrees, "{r}");
        assert_eq!(
            unit == "percent",
            r.contains("pourcentage") || r.contains('%') || r.contains("pour cent"),
            "{r}"
        );
    }
    assert!(examples.iter().any(|e| e.request.contains("« ")));
}

#[test]
fn a_line_of_sight_takes_two_written_points_and_only_the_written_heights() {
    let examples = terrain_examples(
        ligne_de_vue,
        "terrain.line_of_sight",
        &[
            "dem",
            "observer",
            "target",
            "observer_height",
            "target_height",
        ],
    );
    // Séance 2 de 5.54 : une fois sur trois l'observateur, la cible ou les deux dans un autre
    // système que le MNT (`foreign_point` : WGS84, autre fuseau UTM, Lambert-93 sur un MNT en
    // UTM), recopiés tels qu'écrits ; le noyau les convertit (11.22). Les autres plans ont
    // leurs deux points dans le système du MNT.
    // Un point en WGS84 est toujours étranger ; un autre, s'il diffère du système du MNT que
    // l'inventaire donne.
    let foreign_end = |e: &Example, key: &str| {
        let epsg = &params0(e)[key]["epsg"];
        *epsg == 4326 || cited_dem(e).get("epsg").is_some_and(|d| d != epsg)
    };
    let (foreign, own): (Vec<Example>, Vec<Example>) = examples
        .iter()
        .cloned()
        .partition(|e| foreign_end(e, "observer") || foreign_end(e, "target"));
    points_in_the_dem_system(&own, &["observer", "target"]);
    assert!(foreign.len() * 5 >= examples.len(), "{}", foreign.len());
    let mut cases = HashSet::new();
    for e in &foreign {
        let Some(dem) = cited_dem(e)["epsg"].as_u64() else {
            continue;
        };
        let ends = (foreign_end(e, "observer"), foreign_end(e, "target"));
        cases.insert(format!("{ends:?}"));
        for key in ["observer", "target"] {
            if foreign_end(e, key) {
                let epsg = params0(e)[key]["epsg"].as_u64().unwrap();
                // Les systèmes de `foreign_point` : le Lambert-93 seulement sur un MNT en UTM.
                assert!(
                    epsg == 4326 || (32631..=32632).contains(&epsg) || dem != 2154,
                    "{}",
                    e.request
                );
                cases.insert(format!("{epsg} sur {dem}"));
            }
        }
    }
    for case in [
        "(true, false)",
        "(false, true)",
        "(true, true)",
        "4326 sur 2154",
        "32632 sur 32631",
        "32631 sur 2154",
        "2154 sur 32632",
    ] {
        assert!(cases.contains(case), "{case} : {cases:?}");
    }
    // Les tournures neuves de la séance 2 sont tirées.
    for form in ["Voit-on ", " est-il visible ", " se voit-il "] {
        assert!(examples.iter().any(|e| e.request.contains(form)), "{form}");
    }
    let eye: Vec<&str> = EYE_MARKERS.iter().chain(BOTH_MARKERS).copied().collect();
    let target: Vec<&str> = ["cible"].iter().chain(BOTH_MARKERS).copied().collect();
    written_only(&examples, "observer_height", &eye);
    written_only(&examples, "target_height", &target);
    // Une hauteur écrite pour les deux bouts (constat S21) : la même des deux côtés.
    let both: Vec<&Example> = examples
        .iter()
        .filter(|e| BOTH_MARKERS.iter().any(|m| e.request.contains(m)))
        .collect();
    assert!(both.len() > 20, "{}", both.len());
    for e in &both {
        let p = params0(e);
        assert_eq!(p["observer_height"], p["target_height"], "{}", e.request);
    }
    assert!(both
        .iter()
        .any(|e| e.request.contains("de hauteur de chaque côté")));
}

/// Les tournures d'une même hauteur pour l'observateur et la cible.
pub(super) const BOTH_MARKERS: &[&str] = &[
    "chaque côté",
    "deux côtés",
    "deux extrémités",
    "pour les deux points",
    "de part et d'autre",
];

#[test]
fn a_viewshed_takes_the_written_point_and_only_the_written_radius() {
    let examples = terrain_examples(
        champ_de_vision,
        "terrain.viewshed",
        &[
            "dem",
            "observer",
            "observer_height",
            "target_height",
            "radius",
        ],
    );
    points_in_the_dem_system(&examples, &["observer"]);
    written_only(&examples, "observer_height", EYE_MARKERS);
    written_only(&examples, "target_height", &["cible"]);
    written_only(&examples, "radius", &[" sur ", "rayon", "jusqu'à"]);
    assert!(examples.iter().any(|e| {
        let p = &e.expected["calls"][0]["params"];
        p["observer"]["epsg"] == 32631 && p["radius"]["unit"] == "km"
    }));
}

#[test]
fn what_a_terrain_request_lacks_is_asked() {
    let examples = valid(question_terrain, 400);
    let (mut no_dem, mut no_point, mut no_unit) = (0, 0, 0);
    for e in &examples {
        assert_eq!(e.expected["kind"], "question", "{}", e.request);
        let q = e.expected["question"].as_str().unwrap();
        assert!(!q.contains(" de le "), "{q}");
        // Le raster de coût peut venir en distraction (11.12, lot 2b-1) : c'est le MNT
        // qui manque, pas tout raster.
        if !has_theme(e, "mnt") {
            no_dem += 1;
            assert!(q.contains("MNT") || q.contains("modèle numérique"), "{q}");
        } else if q.contains("degrés") {
            no_unit += 1;
            assert!(q.contains("pourcentage"), "{q}");
        } else {
            no_point += 1;
            let q = q.to_lowercase();
            assert!(
                q.contains('x') && q.contains('y') && q.contains("système"),
                "{q}"
            );
        }
    }
    assert!(no_dem > 0 && no_point > 0 && no_unit > 0);
    // Une ligne de vue dont un seul point est écrit, un lieu nommé sans coordonnées.
    assert!(examples
        .iter()
        .any(|e| e.request.contains("ligne de vue") && e.request.contains(" point ")));
    assert!(examples.iter().any(|e| e.request.contains("clocher")));
}

// -- dérivés du MNT (11.12, lot 2a) ---------------------------------------

/// Les paramètres de la première étape d'un plan.
pub(super) fn params0(e: &Example) -> &Value {
    &e.expected["calls"][0]["params"]
}

/// Paramètres de la dernière étape : la commande de terrain, après d'éventuelles conversions.
pub(super) fn last_params(e: &Example) -> &Value {
    let calls = e.expected["calls"].as_array().unwrap();
    &calls[calls.len() - 1]["params"]
}

/// Les étapes avant la dernière ne sont que des conversions vers `epsg` (une référence MGRS
/// passe d'abord par `coord.convert`) ; rend le nombre de `data.transform_point`.
pub(super) fn conversions_into(e: &Example, epsg: u64) -> usize {
    let calls = e.expected["calls"].as_array().unwrap();
    let mut n = 0;
    for step in &calls[..calls.len() - 1] {
        match step["command"].as_str().unwrap() {
            "data.transform_point" => {
                assert_eq!(step["params"]["target_epsg"], epsg, "{}", e.request);
                n += 1;
            }
            "coord.convert" => assert_eq!(step["params"]["to"], json!(["wgs84"])),
            other => panic!("étape inattendue {other} : {}", e.request),
        }
    }
    n
}

/// Un angle facultatif d'un plan : unité écrite, valeur écrite ; jamais présent sans être
/// écrit (repères `markers`).
pub(super) fn written_angle_only(examples: &[Example], key: &str, markers: &[&str]) {
    written_only(examples, key, markers);
    for e in examples {
        if let Some(angle) = params0(e).get(key) {
            written_angle(e, angle);
        }
    }
}

#[test]
fn an_aspect_carries_the_dem_source_only() {
    let examples = terrain_examples(exposition, "terrain.aspect", &["dem"]);
    assert!(examples.iter().any(|e| e.request.contains("exposition")));
    assert!(examples.iter().any(|e| e.request.contains("versants")));
}

#[test]
fn a_hillshade_takes_only_the_written_sun_and_exaggeration() {
    let examples = terrain_examples(
        ombrage,
        "terrain.hillshade",
        &["dem", "sun_azimuth", "sun_altitude", "z_factor"],
    );
    written_angle_only(&examples, "sun_azimuth", &["azimut"]);
    written_angle_only(
        &examples,
        "sun_altitude",
        &["horizon", "hauteur du soleil", "élevé de"],
    );
    written_only(&examples, "z_factor", &["exagération", "facteur z"]);
    for e in &examples {
        if let Some(z) = params0(e).get("z_factor") {
            written(e, z);
        }
    }
    // Degrés et grades vus ; une direction nommée porte son azimut écrit.
    let units: std::collections::BTreeSet<&str> = examples
        .iter()
        .filter_map(|e| params0(e)["sun_azimuth"]["unit"].as_str())
        .collect();
    assert_eq!(units.into_iter().collect::<Vec<_>>(), ["deg", "gon"]);
    assert!(examples
        .iter()
        .any(|e| e.request.contains("à l'ouest (azimut")));
}

#[test]
fn a_cumulative_viewshed_with_points_of_another_system_copies_them_as_written() {
    // 11.23 : des points écrits dans un autre système que le MNT sont recopiés tels quels, le
    // noyau convertit chacun (11.22) ; plus aucune question sur leur système.
    let mut foreign = 0;
    for e in valid(champ_de_vision_cumule, 400) {
        assert_eq!(e.expected["kind"], "calls", "{}", e.request);
        let dem = cited_dem(&e);
        let Some(epsg) = dem.get("epsg") else {
            continue;
        };
        let observers = params0(&e)["observers"].as_array().unwrap();
        let outside = observers.iter().filter(|o| &o["epsg"] != epsg).count();
        // Tous dans le système du MNT, ou tous écrits dans un autre système.
        assert!(outside == 0 || outside == observers.len(), "{}", e.request);
        foreign += usize::from(outside > 0);
    }
    assert!(foreign > 0);
}

#[test]
fn a_cumulative_viewshed_takes_two_to_six_written_points_of_the_dem_system() {
    // Deux à quatre points jusqu'à 5.54, lot 2 ; deux à six depuis (leçon de la remesure).
    let examples = terrain_examples(
        champ_de_vision_cumule,
        "terrain.viewshed_cumulative",
        &[
            "dem",
            "observers",
            "observer_height",
            "target_height",
            "radius",
        ],
    );
    let mut counts = std::collections::BTreeSet::new();
    let mut systems = std::collections::BTreeSet::new();
    for e in &examples {
        let dem = cited_dem(e);
        let observers = params0(e)["observers"].as_array().unwrap();
        counts.insert(observers.len());
        // Un point d'un autre système est recopié tel qu'écrit (11.23) : l'essai voisin
        // le vérifie ; ici, les points dans le système du MNT.
        let native = dem
            .get("epsg")
            .is_some_and(|d| observers.iter().all(|o| &o["epsg"] == d));
        for o in observers {
            if native {
                systems.insert(o["epsg"].as_u64().unwrap());
            }
            written(e, &o["x"]);
            written(e, &o["y"]);
        }
        // Le rayon peut s'écrire en lettres (« un kilomètre »), comme pour `champ_de_vision`.
        for key in ["observer_height", "target_height"] {
            if let Some(v) = params0(e).get(key) {
                written(e, &v["value"]);
            }
        }
    }
    assert_eq!(counts.into_iter().collect::<Vec<_>>(), [2, 3, 4, 5, 6]);
    assert_eq!(
        systems.into_iter().collect::<Vec<_>>(),
        [2154, 32631, 32632]
    );
    written_only(&examples, "observer_height", EYE_MARKERS);
    written_only(&examples, "target_height", &["cible"]);
    written_only(&examples, "radius", &[" sur ", "rayon", "jusqu'à"]);
}

#[test]
fn peaks_take_only_the_written_count_prominence_and_spacing() {
    let examples = terrain_examples(
        points_hauts,
        "terrain.peaks",
        &["dem", "max_count", "min_prominence", "min_distance"],
    );
    written_only(&examples, "min_prominence", &["proéminence"]);
    written_only(
        &examples,
        "min_distance",
        &["espacés", "distants", "séparés"],
    );
    let (mut counted, mut uncounted) = (0, 0);
    for e in &examples {
        let p = params0(e);
        match p.get("max_count") {
            Some(n) => {
                counted += 1;
                let n = n.as_u64().unwrap();
                assert!((1..=100).contains(&n), "{}", e.request);
                written(e, &json!(n));
            }
            None => uncounted += 1,
        }
        for key in ["min_prominence", "min_distance"] {
            if let Some(v) = p.get(key) {
                written(e, &v["value"]);
            }
        }
    }
    assert!(counted > 0 && uncounted > 0);
}

#[test]
fn a_slope_threshold_is_a_slope_then_a_reclassification_of_step_1() {
    let registry = cassini_core::registry::Registry::standard();
    let examples = valid(pente_seuil, 600);
    let (mut above, mut below, mut two, mut three) = (0, 0, 0, 0);
    for e in &examples {
        assert_eq!(
            commands(e),
            ["terrain.slope", "raster.reclassify"],
            "{}",
            e.request
        );
        cited_dem(e);
        let plan: cassini_core::plan::Plan = serde_json::from_value(e.expected.clone()).unwrap();
        let guarded = cassini_core::point::guard_coordinates(&registry, plan.clone(), &e.request);
        assert_eq!(guarded, plan, "{}", e.request);
        // L'unité de la pente est celle du seuil.
        let r = &e.request;
        let degrees = r.contains("degrés") || r.contains('°');
        assert_eq!(degrees, !r.contains('%'), "{r}");
        let unit = &params0(e)["unit"];
        assert_eq!(unit == "degrees", degrees, "{r}");
        let p = &call(e, 1)["params"];
        assert_eq!(p["raster"], "step:1", "{r}");
        assert_eq!(p.as_object().unwrap().len(), 2, "{r}");
        let classes = p["classes"].as_array().unwrap();
        // Valeurs 1, 2, 3 dans l'ordre, bornes contiguës et croissantes, toutes écrites.
        for (k, c) in classes.iter().enumerate() {
            assert_eq!(c["value"], json!(k + 1), "{r}");
            for bound in ["min", "max"] {
                if let Some(v) = c.get(bound) {
                    written(e, v);
                }
            }
            if let (Some(lo), Some(hi)) = (c["min"].as_f64(), c["max"].as_f64()) {
                assert!(lo < hi, "{r}");
            }
        }
        for pair in classes.windows(2) {
            assert_eq!(pair[0]["max"], pair[1]["min"], "{r}");
        }
        assert!(classes.first().unwrap().get("min").is_none() || classes.len() == 1);
        assert!(classes.last().unwrap().get("max").is_none() || classes.len() == 1);
        match classes.len() {
            1 if classes[0].get("min").is_some() => above += 1,
            1 => below += 1,
            2 => two += 1,
            3 => three += 1,
            n => panic!("{n} classes : {r}"),
        }
    }
    assert!(above > 0 && below > 0 && two > 0 && three > 0);
    assert!(examples
        .iter()
        .any(|e| e.request.contains("dépasse-t-elle")));
}

#[test]
fn the_cell_selection_guard_catches_the_old_refusal() {
    // Le garde-fou de l'entrée 11.12, lot 2a : il reconnaît l'ancien refus, s'il revenait.
    assert!(selects_no_cell(&refusal(
        "Aucune commande du catalogue ne sélectionne les cellules d'un raster par leur valeur."
    )));
}

// -- coût de déplacement (11.12, lot 2b-1) ---------------------------------
