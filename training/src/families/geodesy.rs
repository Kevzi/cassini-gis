//! Familles de géodésie : distance, azimut, gisement, recoupement.

use super::*;

/// Nord géographique (vrai) de `geo.distance_azimuth` : `north` absent (D1, 2026-11-11 : un seul
/// plan par sens, le nord vrai étant le défaut). « Le contre-azimut » est rendu par
/// `back_azimuth`, sans paramètre.
pub(super) const TRUE_NORTH_WORDS: &[&str] = &[
    "l'azimut",
    "l'azimut géographique",
    "l'azimut vrai",
    "l'azimut par rapport au nord géographique",
    "la direction",
    "l'azimut et le contre-azimut",
];

/// Le nord géographique de `geo.destination_point`, `north` absent : `{az}` est l'azimut écrit
/// avec son unité (`azimuth`).
pub(super) const TRUE_NORTH_HEADINGS: &[&str] = &[
    "à l'azimut {az}",
    "à l'azimut géographique {az}",
    "à l'azimut vrai {az}",
    "à {az} par rapport au nord géographique",
    "suivant la direction {az}",
];

/// La distance de `geo.distance_azimuth`, sans azimut ni `unit` (la distance est rendue en
/// mètres) : des noms, à côté de « la distance ».
pub(super) const DISTANCE_WORDS: &[&str] = &[
    "la distance à vol d'oiseau",
    "la distance géodésique",
    "la distance en ligne droite",
];

/// Les questions de distance seule, suivies de « A de B » : `geo.distance_azimuth` sans `unit`.
pub(super) const DISTANCE_QUESTIONS: &[&str] =
    &["combien de kilomètres séparent", "quelle distance sépare"];

/// Le gisement, compté depuis le nord du quadrillage UTM : `north: "grid"` sur
/// `geo.distance_azimuth`, `utm_zone` seulement si la zone est écrite (`grid_zone_words`).
/// Jamais « gisement Lambert » ni « nord Lambert » (D2 : le gisement du noyau est UTM).
pub(super) const GRID_NORTH_WORDS: &[&str] = &[
    "le gisement",
    "l'azimut du quadrillage",
    "l'azimut en nord du quadrillage",
    "l'azimut par rapport au nord du quadrillage",
    "l'azimut par rapport au quadrillage UTM",
    "l'azimut en nord UTM",
    "l'angle compté depuis le nord du quadrillage UTM",
];

/// Le gisement de `geo.destination_point` : `north: "grid"`, `{az}` l'azimut écrit.
pub(super) const GRID_NORTH_HEADINGS: &[&str] = &[
    "au gisement {az}",
    "au gisement de {az}",
    "à l'azimut du quadrillage {az}",
    "à {az} en nord du quadrillage",
    "à {az} par rapport au nord du quadrillage",
    "à {az} par rapport au quadrillage UTM",
    "à l'azimut {az} en nord UTM",
    "à {az} comptés depuis le nord du quadrillage UTM",
];

/// L'azimut magnétique (boussole) : `north: "magnetic"` sur `geo.distance_azimuth`, `date`
/// seulement si elle est écrite (`magnetic_date_words`). « Cap » n'y est jamais seul
/// (`AMBIGUOUS_TERMS`). Une tournure qui commence par « en » suit les points, après
/// « l'azimut ».
pub(super) const MAGNETIC_NORTH_WORDS: &[&str] = &[
    "l'azimut magnétique",
    "l'azimut à la boussole",
    "l'azimut boussole",
    "l'azimut lu à la boussole",
    "l'azimut par rapport au nord magnétique",
    "le cap magnétique",
    "en tenant compte de la déclinaison magnétique",
];

/// L'azimut magnétique de `geo.destination_point` : `north: "magnetic"`, `{az}` l'azimut écrit.
pub(super) const MAGNETIC_NORTH_HEADINGS: &[&str] = &[
    "à l'azimut magnétique {az}",
    "à {az} à la boussole",
    "à l'azimut boussole {az}",
    "à {az} lus à la boussole",
    "à {az} par rapport au nord magnétique",
    "au cap magnétique {az}",
    "à l'azimut {az}, en tenant compte de la déclinaison magnétique",
];

/// Les verbes de `geo.destination_point`, et s'ils ouvrent une question : `{d}` la distance,
/// `{p}` le départ (« le point … »), `{de_p}` le même précédé de « de » (« du point … »), `{h}` le
/// cap d'un des trois nords (`*_HEADINGS`). « Où suis-je » n'y est permis que sans visée vers un
/// repère (`AMBIGUOUS_TERMS`, D5).
pub(super) const DESTINATION_VERBS: &[(&str, bool)] = &[
    ("projette un point à {d} {de_p}, {h}", false),
    ("depuis {p}, avance de {d} {h}", false),
    ("donne les coordonnées du point à {d} {de_p}, {h}", false),
    ("reporte un point à {d} {de_p}, {h}", false),
    ("implante un point à {d} {de_p}, {h}", false),
    ("place un point à {d} {de_p}, {h}", false),
    ("positionne un point à {d} {de_p}, {h}", false),
    ("trace le point situé à {d} {de_p}, {h}", false),
    ("quel point atteint-on à {d} {de_p}, {h}", true),
    (
        "je pars {de_p} et je marche {d} {h} : quel est le point d'arrivée",
        true,
    ),
    ("je pars {de_p} et je marche {d} {h}. Où suis-je", true),
];

/// Les verbes d'une mesure entre deux points (`geo.distance_azimuth`, `geo.bearing_intersection`).
pub(super) const MEASURE_VERBS: &[&str] = &["donne", "calcule", "mesure", "indique", "détermine"];

/// Le recoupement de deux visées, `geo.bearing_intersection` : nord vrai seul, sans `north`
/// (D4 : jamais « à la boussole »). Une tournure qui finit par « depuis » prend les stations
/// juste après elle.
pub(super) const INTERSECTION_WORDS: &[&str] = &[
    "le recoupement",
    "l'intersection des deux visées",
    "le croisement des deux azimuts",
    "le point où se coupent les deux directions",
    "l'intersection des relèvements pris depuis",
    "l'intersection des relèvements",
];

/// Une tournure ambiguë, jamais engendrée. Les fragments se cherchent dans la demande normalisée
/// par `ambiguity_text` (minuscules, ponctuation en espaces, une espace de chaque côté : « cap »
/// s'écrit « ␣cap␣ » pour ne pas prendre « captage »).
pub struct Ambiguous {
    /// Tous présents.
    pub all: &'static [&'static str],
    /// Au moins un présent (aucune condition si vide).
    pub any: &'static [&'static str],
    /// Retirés avant la recherche, occurrence par occurrence (« cap magnétique » n'est pas un
    /// « cap » seul, mais n'excuse pas un autre « cap » de la demande).
    pub except: &'static [&'static str],
    /// Un seul présent lève l'ambiguïté (un système nommé).
    pub lifted_by: &'static [&'static str],
    pub why: &'static str,
}

/// Tournures ambiguës, jamais engendrées : les tests
/// `the_default_set_has_every_wording_list_one_north_per_request_and_no_ambiguous_term` (jeu
/// engendré, graines 1 à 5) et `every_ambiguous_term_is_caught_and_its_neighbours_are_not`
/// (chaque entrée épinglée) les tiennent.
pub const AMBIGUOUS_TERMS: &[Ambiguous] = &[
    Ambiguous {
        all: &[" cap "],
        any: &[],
        except: &[" cap magnétique "],
        lifted_by: &[],
        why: "« cap » seul est souvent magnétique (2026-11-11)",
    },
    Ambiguous {
        all: &[" gisement", " lambert"],
        any: &[],
        except: &[],
        lifted_by: &[],
        why: "gisement en Lambert : le gisement du noyau est UTM (D2)",
    },
    Ambiguous {
        all: &[" nord lambert"],
        any: &[],
        except: &[],
        lifted_by: &[],
        why: "le nord du quadrillage du noyau est UTM (D2)",
    },
    Ambiguous {
        all: &[" coordonnées kilométriques"],
        any: &[],
        except: &[],
        lifted_by: &[" lambert", " utm", " epsg"],
        why: "coordonnées kilométriques sans système nommé",
    },
    Ambiguous {
        all: &[],
        any: &[
            " degrés minutes secondes",
            " degrés minutes et secondes",
            " dms ",
            " sexagésima",
        ],
        except: &[],
        lifted_by: &[],
        why: "le noyau ne rend pas les degrés, minutes et secondes",
    },
    Ambiguous {
        all: &[" boussole"],
        any: &[" relèvement", " recoupement", " recoupe "],
        except: &[],
        lifted_by: &[],
        why: "relèvement ou recoupement à la boussole : l'intersection est au nord vrai (D4)",
    },
    Ambiguous {
        all: &[" où suis je "],
        any: &[" vise", " visée", " repère", " relèvement", " relevé"],
        except: &[],
        lifted_by: &[],
        why: "relèvement inverse depuis des visées vers des repères, hors du catalogue (D5)",
    },
    Ambiguous {
        all: &[],
        any: &[" crêtes ", " ligne de crête", " lignes de crête"],
        except: &[],
        lifted_by: &[],
        why: "des crêtes ne sont ni des sommets ni des maximums (`terrain.peaks`)",
    },
    Ambiguous {
        all: &[],
        any: &[" points cotés", " point coté"],
        except: &[],
        lifted_by: &[],
        why: "des points cotés ne sont ni des sommets ni des maximums (`terrain.peaks`)",
    },
    Ambiguous {
        all: &[" triangulation"],
        any: &[],
        except: &[],
        lifted_by: &[],
        why: "triangulation : hors du catalogue",
    },
];

/// La demande telle que la lit `AMBIGUOUS_TERMS` : minuscules, tout signe hors lettre et chiffre
/// changé en espace, une espace de chaque côté.
pub fn ambiguity_text(request: &str) -> String {
    let words: String = request
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(
        " {} ",
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// La raison de la première tournure ambiguë de la demande, s'il y en a une.
pub fn ambiguous_term(request: &str) -> Option<&'static str> {
    let text = ambiguity_text(request);
    AMBIGUOUS_TERMS
        .iter()
        .find(|a| {
            let mut t = text.clone();
            for e in a.except {
                t = t.replace(e, " ");
            }
            a.all.iter().all(|f| t.contains(f))
                && (a.any.is_empty() || a.any.iter().any(|f| t.contains(f)))
                && !a.lifted_by.iter().any(|f| t.contains(f))
        })
        .map(|a| a.why)
}

/// Le nord d'une demande d'azimut, et ses listes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum North {
    True,
    Grid,
    Magnetic,
}

impl North {
    pub(super) fn words(self) -> &'static [&'static str] {
        match self {
            North::True => TRUE_NORTH_WORDS,
            North::Grid => GRID_NORTH_WORDS,
            North::Magnetic => MAGNETIC_NORTH_WORDS,
        }
    }

    pub(super) fn headings(self) -> &'static [&'static str] {
        match self {
            North::True => TRUE_NORTH_HEADINGS,
            North::Grid => GRID_NORTH_HEADINGS,
            North::Magnetic => MAGNETIC_NORTH_HEADINGS,
        }
    }
}

/// « Quel est », « Quelle est » ou « Quels sont » devant le nom d'une mesure.
pub(super) fn quel_est(np: &str) -> &'static str {
    let nouns: Vec<&str> = np.split(", ").flat_map(|n| n.split(" et ")).collect();
    let feminine = nouns.iter().all(|n| n.starts_with("la "));
    match (nouns.len() > 1, feminine) {
        (true, true) => "Quelles sont",
        (true, false) => "Quels sont",
        (false, true) => "Quelle est",
        (false, false) => "Quel est",
    }
}

/// Le nom d'une mesure entre deux points : avec `bearing`, une tournure du nord `north`, la
/// distance devant une fois sur trois ; sans, la distance seule. Rend le nom et ce qui suit les
/// points (« en tenant compte de la déclinaison magnétique »).
pub(super) fn measure_noun(rng: &mut Rng, north: North, bearing: bool) -> (String, String) {
    let distance = |rng: &mut Rng| {
        if rng.chance(1, 2) {
            "la distance"
        } else {
            pick_str(rng, DISTANCE_WORDS)
        }
    };
    if !bearing {
        return (distance(rng).to_string(), String::new());
    }
    let w = pick_str(rng, north.words());
    let (noun, after) = if w.starts_with("en ") {
        ("l'azimut".to_string(), format!(" {w}"))
    } else {
        (w.to_string(), String::new())
    };
    if !rng.chance(1, 3) {
        return (noun, after);
    }
    let d = distance(rng);
    let noun = if noun.contains(" et ") {
        format!("{d}, {noun}")
    } else {
        format!("{d} et {noun}")
    };
    (noun, after)
}

/// Une mesure entre `pa` et `pc`, assemblée avec un verbe de mesure ou une question. Rend le
/// corps et s'il est interrogatif.
pub(super) fn two_point_request(
    rng: &mut Rng,
    noun: &str,
    after: &str,
    pa: &str,
    pc: &str,
) -> (String, bool) {
    let verb = pick_str(rng, MEASURE_VERBS);
    match rng.below(4) {
        0 => (
            format!("{verb} {noun} {} {}{after}", de_np(pa), a_np(pc)),
            false,
        ),
        1 => (format!("{verb} {noun} entre {pa} et {pc}{after}"), false),
        2 => (
            format!("{} {noun} {} vers {pc}{after}", quel_est(noun), de_np(pa)),
            true,
        ),
        _ => (
            format!("{verb} {noun} {} vers {pc}{after}", de_np(pa)),
            false,
        ),
    }
}

/// La demande de `geo.destination_point` au nord `north` : un verbe de `DESTINATION_VERBS`, un
/// cap de la liste du nord, puis `extra` (zone du quadrillage, date de la déclinaison) collé au
/// cap. Rend le corps et s'il est interrogatif.
pub(super) fn heading_request(
    rng: &mut Rng,
    north: North,
    p: &str,
    d_text: &str,
    az_text: &str,
    extra: &str,
) -> (String, bool) {
    let h = format!(
        "{}{extra}",
        pick_str(rng, north.headings()).replace("{az}", az_text)
    );
    let (verb, q) = *rng.pick(DESTINATION_VERBS);
    let body = verb
        .replace("{d}", d_text)
        .replace("{de_p}", &de_np(p))
        .replace("{p}", p)
        .replace("{h}", &h);
    (body, q)
}

/// Ajoute `text` (le résultat en MGRS) au corps, avant le « Où suis-je » final s'il y est.
pub(super) fn push_before_question(body: &mut String, text: &str) {
    const ASK: &str = ". Où suis-je";
    match body.strip_suffix(ASK) {
        Some(head) => *body = format!("{head}{text}{ASK}"),
        None => body.push_str(text),
    }
}

/// « La distance à vol d'oiseau entre le point … et le point … », « Calcule l'azimut vrai et le
/// contre-azimut entre les points … et … (UTM 31N) » : `geo.distance_azimuth` au nord
/// géographique (`TRUE_NORTH_WORDS`, `DISTANCE_WORDS`), `north` absent (D1) ; `unit` seulement
/// si elle est écrite (`gon` pour les grades). Des points en Lambert-93 sont d'abord reprojetés
/// en WGS84, chacun par son étape.
pub(super) fn distance_azimut(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let roll = rng.below(3);
    let make = |rng: &mut Rng| match roll {
        0 => {
            let c = wgs84_coord(rng, east);
            named_or_plain(rng, c)
        }
        1 => utm_coord(rng, if east { 32 } else { 31 }),
        _ => lambert_coord(rng),
    };
    let a = make(rng);
    let c = make(rng);
    if a.point == c.point {
        return None;
    }
    // Trois fois sur huit, la distance seule ; une de ces trois, une question de
    // `DISTANCE_QUESTIONS` (« combien de kilomètres séparent A de B »).
    let kind = rng.below(8);
    let bearing = kind >= 3;
    let (mut body, q) = if kind == 0 {
        let head = pick_str(rng, DISTANCE_QUESTIONS);
        (format!("{head} {} {}", a.place, de_np(&c.place)), true)
    } else if rng.chance(1, 3) {
        // Le système écrit une fois pour les deux points.
        let suffix = if a.bare.starts_with('X') || a.bare.starts_with('(') {
            format!("en {}", a.crs)
        } else {
            format!("({})", a.crs)
        };
        let between = format!("les points {} et {} {suffix}", a.bare, c.bare);
        let (noun, after) = measure_noun(rng, North::True, bearing);
        if rng.chance(1, 3) {
            (
                format!("{} {noun} entre {between}{after}", quel_est(&noun)),
                true,
            )
        } else {
            let verb = pick_str(rng, MEASURE_VERBS);
            (format!("{verb} {noun} entre {between}{after}"), false)
        }
    } else {
        let (noun, after) = measure_noun(rng, North::True, bearing);
        two_point_request(rng, &noun, &after, &a.place, &c.place)
    };
    let unit = match (bearing, rng.below(4)) {
        (true, 0) => {
            body.push_str(pick_str(
                rng,
                &[", azimut en grades", " (angles en grades)"],
            ));
            Some("gon")
        }
        (true, 1) => {
            body.push_str(pick_str(
                rng,
                &[", azimut en degrés", " (angles en degrés)"],
            ));
            Some("deg")
        }
        _ => None,
    };
    let mut list = Vec::new();
    let (from, to) = if roll == 2 {
        list.push(transform_call(a.point, 4326));
        list.push(transform_call(c.point, 4326));
        (json!("step:1.point"), json!("step:2.point"))
    } else {
        (a.point, c.point)
    };
    let mut params = json!({"from": from, "to": to});
    if let Some(u) = unit {
        params["unit"] = json!(u);
    }
    list.push(json!({"command": "geo.distance_azimuth", "params": params}));
    let request = finish(rng, &body, q, false);
    Some(example("distance_azimut", b, rng, request, calls(list)))
}

/// « Reporte un point à 3 km du point …, à l'azimut vrai 45° » : `geo.destination_point` au nord
/// géographique (`TRUE_NORTH_HEADINGS`, `north` absent), l'azimut avec son unité et la distance
/// tels qu'écrits ; résultat demandé en MGRS → `coord.convert` sur `step:1.point`.
pub(super) fn point_projete(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let from = wgs84_or_utm(rng, east);
    let gon = rng.chance(1, 4);
    let (az, az_text) = azimuth_words(rng, gon, 10, 350);
    let (d, d_text) = geo_distance(rng);
    let (mut body, q) = heading_request(rng, North::True, &from.place, &d_text, &az_text, "");
    let mut list = vec![json!({"command": "geo.destination_point",
        "params": {"from": from.point, "azimuth": az, "distance": d}})];
    if rng.chance(1, 3) {
        let (text, call) = mgrs_result(rng, 1);
        push_before_question(&mut body, &text);
        list.push(call);
    }
    let request = finish(rng, &body, q, false);
    Some(example("point_projete", b, rng, request, calls(list)))
}

/// La zone du quadrillage écrite dans la demande, une fois sur quatre : la zone normale de la
/// région ou une voisine (31 à l'ouest, 32 à l'est). Rend la tournure et la zone.
pub(super) fn grid_zone_words(rng: &mut Rng, east: bool) -> Option<(String, u64)> {
    if !rng.chance(1, 4) {
        return None;
    }
    let zone = if east {
        *rng.pick(&[32u64, 32, 31, 33])
    } else {
        *rng.pick(&[31u64, 31, 30, 32])
    };
    let text = match rng.below(3) {
        0 => format!(" dans le quadrillage de la zone {zone}"),
        1 => format!(" (quadrillage UTM zone {zone})"),
        _ => format!(", quadrillage du fuseau {zone}"),
    };
    Some((text, zone))
}

/// Lieux génériques nommés devant leurs coordonnées (D5, après 5.49) : aucune commune, dont
/// les coordonnées ne seraient pas celles du point.
pub(super) fn named_landmark(rng: &mut Rng) -> &'static str {
    pick_str(
        rng,
        &[
            "le sommet de la crête",
            "le refuge du col",
            "le pylône de la ligne électrique",
            "le carrefour de la route forestière",
            "le sommet boisé",
            "le pylône du relais",
            "le château d'eau isolé",
        ],
    )
}

/// Un point WGS84 sur trois devient un lieu nommé suivi de ses coordonnées entre parenthèses
/// (« le refuge du col (48,1234 N, 7,1234 E, WGS84) ») ; les autres points restent tels quels.
/// Partagé par `gisement`, `distance_azimut` et `azimut_magnetique` : le lieu nommé se voit avec
/// chaque nord, jamais comme un signe du seul nord du quadrillage.
pub(super) fn named_or_plain(rng: &mut Rng, c: Coord) -> Coord {
    if c.point["epsg"] == 4326 && rng.chance(1, 3) {
        let place = format!("{} ({}, {})", named_landmark(rng), c.bare, c.crs);
        Coord { place, ..c }
    } else {
        c
    }
}

/// `wgs84_or_utm`, le point WGS84 parfois nommé (`named_or_plain`).
pub(super) fn named_or_plain_any(rng: &mut Rng, east: bool) -> Coord {
    let c = wgs84_or_utm(rng, east);
    named_or_plain(rng, c)
}

/// Un point d'un gisement : en WGS84 deux fois sur trois (une sur deux avant D5), sinon en
/// UTM, le point WGS84 parfois nommé (`named_or_plain`).
pub(super) fn grid_point(rng: &mut Rng, east: bool) -> Coord {
    if !rng.chance(2, 3) {
        return utm_coord(rng, if east { 32 } else { 31 });
    }
    let c = wgs84_coord(rng, east);
    named_or_plain(rng, c)
}

/// « Donne le gisement du point … au point … », « Implante un point à 800 m du point …, au
/// gisement 250 gr » : tournures de géomètre (`GRID_NORTH_WORDS`, `GRID_NORTH_HEADINGS`),
/// grades fréquents → `geo.distance_azimuth` ou `geo.destination_point` avec `north: "grid"` ;
/// `utm_zone` seulement si la zone du quadrillage est écrite (10.28).
pub(super) fn gisement(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let gon = rng.chance(1, 2);
    let zone = grid_zone_words(rng, east);
    let zone_text = zone.as_ref().map(|(t, _)| t.as_str()).unwrap_or("");
    let mut list = Vec::new();
    let (body, q) = if rng.chance(1, 2) {
        let a = grid_point(rng, east);
        let c = grid_point(rng, east);
        if a.point == c.point {
            return None;
        }
        let (mut body, q) = if rng.chance(1, 6) {
            // Tournure de géomètre gardée à côté des listes (avant 5.53).
            (
                format!(
                    "Quel gisement faut-il prendre depuis {} pour aller {}",
                    a.place,
                    a_np(&c.place)
                ),
                true,
            )
        } else {
            let (noun, after) = measure_noun(rng, North::Grid, true);
            two_point_request(rng, &noun, &after, &a.place, &c.place)
        };
        body.push_str(zone_text);
        let mut params = json!({"from": a.point, "to": c.point, "north": "grid"});
        if gon {
            body.push_str(pick_str(
                rng,
                &[", en grades", " (en grades)", ", résultat en gon"],
            ));
            params["unit"] = json!("gon");
        } else if rng.chance(1, 4) {
            body.push_str(pick_str(rng, &[", en degrés", " (en degrés)"]));
            params["unit"] = json!("deg");
        }
        if let Some((_, z)) = zone {
            params["utm_zone"] = json!(z);
        }
        list.push(json!({"command": "geo.distance_azimuth", "params": params}));
        (body, q)
    } else {
        let from = grid_point(rng, east);
        let (az, az_text) = azimuth_words(rng, gon, 10, 350);
        let (d, d_text) = geo_distance(rng);
        let (mut body, q) =
            heading_request(rng, North::Grid, &from.place, &d_text, &az_text, zone_text);
        let mut params = json!({"from": from.point, "azimuth": az, "distance": d,
            "north": "grid"});
        if let Some((_, z)) = zone {
            params["utm_zone"] = json!(z);
        }
        list.push(json!({"command": "geo.destination_point", "params": params}));
        if rng.chance(1, 4) {
            let (text, call) = mgrs_result(rng, 1);
            push_before_question(&mut body, &text);
            list.push(call);
        }
        (body, q)
    };
    let request = finish(rng, &body, q, false);
    Some(example("gisement", b, rng, request, calls(list)))
}

pub(super) const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// La date de la déclinaison écrite dans la demande, une fois sur trois : en toutes lettres
/// (« le 1er mai 2026 », « le 14 juillet 2027 »), en JJ/MM/AAAA (« le 10/05/2026 », que le
/// noyau refuse : le plan la récrit) ou en AAAA-MM-JJ ; jusqu'au dernier jour du mois, et
/// parfois en 2030 ou 2031, hors de la validité du WMM2025 (le noyau avertit). Rend la tournure
/// et la date AAAA-MM-JJ du plan.
pub(super) fn magnetic_date_words(rng: &mut Rng) -> Option<(String, String)> {
    if !rng.chance(1, 3) {
        return None;
    }
    let year = if rng.chance(1, 8) {
        rng.range(2030, 2031)
    } else {
        rng.range(2025, 2029)
    };
    let month = rng.range(1, 12);
    let last = match month {
        2 if year % 4 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let day = rng.range(1, last);
    let iso = format!("{year}-{month:02}-{day:02}");
    let name = MONTHS[(month - 1) as usize];
    let day_words = if day == 1 {
        "1er".to_string()
    } else {
        day.to_string()
    };
    let written = match rng.below(5) {
        0 => format!(", le {day_words} {name} {year}"),
        1 => format!(", à la date du {day_words} {name} {year}"),
        2 => format!(", déclinaison du {day_words} {name} {year}"),
        3 => format!(", le {day:02}/{month:02}/{year}"),
        _ => format!(", à la date du {iso}"),
    };
    Some((written, iso))
}

/// « Quel est l'azimut magnétique du point … au point … », « Je pars du point … et je marche
/// 2 km à 120° à la boussole » : tournures de randonnée et d'orientation
/// (`MAGNETIC_NORTH_WORDS`, `MAGNETIC_NORTH_HEADINGS`) → `geo.distance_azimuth` ou
/// `geo.destination_point` avec `north: "magnetic"` ; `date` seulement si la date est écrite
/// (10.29).
pub(super) fn azimut_magnetique(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let gon = rng.chance(1, 5);
    let date = magnetic_date_words(rng);
    let date_text = date.as_ref().map(|(t, _)| t.as_str()).unwrap_or("");
    let mut list = Vec::new();
    let (body, q) = if rng.chance(1, 2) {
        let a = named_or_plain_any(rng, east);
        let c = named_or_plain_any(rng, east);
        if a.point == c.point {
            return None;
        }
        let (noun, after) = measure_noun(rng, North::Magnetic, true);
        let (mut body, q) = two_point_request(rng, &noun, &after, &a.place, &c.place);
        body.push_str(date_text);
        let mut params = json!({"from": a.point, "to": c.point, "north": "magnetic"});
        if gon {
            body.push_str(pick_str(rng, &[", en grades", " (en grades)"]));
            params["unit"] = json!("gon");
        } else if rng.chance(1, 5) {
            body.push_str(pick_str(rng, &[", en degrés", " (en degrés)"]));
            params["unit"] = json!("deg");
        }
        if let Some((_, iso)) = &date {
            params["date"] = json!(iso);
        }
        list.push(json!({"command": "geo.distance_azimuth", "params": params}));
        (body, q)
    } else {
        let from = named_or_plain_any(rng, east);
        let (az, az_text) = azimuth_words(rng, gon, 10, 350);
        let (d, d_text) = geo_distance(rng);
        let (mut body, q) = heading_request(
            rng,
            North::Magnetic,
            &from.place,
            &d_text,
            &az_text,
            date_text,
        );
        let mut params = json!({"from": from.point, "azimuth": az, "distance": d,
            "north": "magnetic"});
        if let Some((_, iso)) = &date {
            params["date"] = json!(iso);
        }
        list.push(json!({"command": "geo.destination_point", "params": params}));
        if rng.chance(1, 5) {
            let (text, call) = mgrs_result(rng, 1);
            push_before_question(&mut body, &text);
            list.push(call);
        }
        (body, q)
    };
    let request = finish(rng, &body, q, false);
    Some(example("azimut_magnetique", b, rng, request, calls(list)))
}

/// « Calcule le recoupement : 40° depuis le point …, 310° depuis le point … » :
/// `geo.bearing_intersection` (`INTERSECTION_WORDS`, nord vrai seul, sans `north`), chaque
/// station avec son azimut écrit (unité comprise) ;
/// résultat demandé en MGRS → `coord.convert` sur `step:1.point`.
pub(super) fn recoupement(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let utm = rng.chance(1, 2);
    let make = |rng: &mut Rng| {
        if utm {
            utm_coord(rng, if east { 32 } else { 31 })
        } else {
            wgs84_coord(rng, east)
        }
    };
    let (mut a, mut c) = (make(rng), make(rng));
    // La première station à l'ouest, visée vers le nord-est ; la seconde à l'est, vers le
    // nord-ouest : les deux visées se coupent en avant des stations.
    let x = |p: &Coord| p.point["x"].as_f64().unwrap_or(0.0);
    if x(&a) == x(&c) {
        return None;
    }
    if x(&a) > x(&c) {
        std::mem::swap(&mut a, &mut c);
    }
    // Les azimuts visent un vrai point au nord des deux stations, à une distance du même ordre
    // que leur écart : tirés au hasard, les deux visées ne se coupaient pas toujours en avant
    // des stations (`geo.no_intersection`).
    let (lat_a, lon_a) = lat_lon(&a)?;
    let (lat_c, lon_c) = lat_lon(&c)?;
    let k = rng.range(40, 120) as f64 / 100.0;
    let lat_t = lat_a.max(lat_c) + (lon_c - lon_a) * k;
    let lon_t = (lon_a + lon_c) / 2.0 + (rng.range(0, 20) as f64 - 10.0) / 100.0 * (lon_c - lon_a);
    let bearing = |lat: f64, lon: f64| {
        cassini_core::geodesic::inverse(lat, lon, lat_t, lon_t)
            .azi1
            .rem_euclid(360.0)
    };
    let (b1, b2) = (bearing(lat_a, lon_a), bearing(lat_c, lon_c));
    // Les visées se coupent sous un angle franc (bien plus que le degré du seuil de parallélisme).
    if !(30.0..=150.0).contains(&(b1 - b2).rem_euclid(360.0)) {
        return None;
    }
    let gon = rng.chance(1, 4);
    let (az1, t1) = angle_words(rng, gon, b1);
    let (az2, t2) = angle_words(rng, gon, b2);
    let (pa, pc) = (&a.place, &c.place);
    let w = pick_str(rng, INTERSECTION_WORDS);
    let stations = if w.ends_with("depuis") {
        format!(" {pa} à {t1} et depuis {pc} à {t2}")
    } else {
        match rng.below(3) {
            0 => format!(" : {t1} depuis {pa}, {t2} depuis {pc}"),
            1 => format!(
                " {} (azimut {t1}) et {} (azimut {t2})",
                de_np(pa),
                de_np(pc)
            ),
            _ => format!(", avec l'azimut {t1} depuis {pa} et l'azimut {t2} depuis {pc}"),
        }
    };
    // Tournures d'avant 5.53, gardées à côté des listes (jamais « à la boussole », D4). Séance 2
    // de 5.54 (0/3 au recoupement, les stations reprojetées vers 4326 sans raison) : trois
    // tournures neuves, les stations en WGS84 ou en UTM toujours recopiées telles qu'écrites.
    // Base-24-1 (0/3 sur BI1 à BI3, recoupement) : trois tournures neuves, l'impératif « Recoupe deux
    // visées », la phrase nominale « Intersection des relèvements » et la visée d'un repère.
    let (mut body, q) = match rng.below(14) {
        11 => (
            format!("Recoupe deux visées : {t1} depuis {pa} et {t2} depuis {pc}"),
            false,
        ),
        12 => (
            format!("Intersection des relèvements {t1} depuis {pa} et {t2} depuis {pc}"),
            false,
        ),
        13 => (
            format!(
                "Depuis {pa} je vois un repère à l'azimut {t1}, et depuis {pc} à l'azimut {t2}. Où est-il"
            ),
            true,
        ),
        8 => (
            format!("Situe le point visé à l'azimut {t1} depuis {pa} et à l'azimut {t2} depuis {pc}"),
            false,
        ),
        9 => (
            format!(
                "Quel point se trouve à l'azimut {t1} depuis {pa} et à l'azimut {t2} depuis {pc}"
            ),
            true,
        ),
        10 => (
            format!("Croise les deux visées : {t1} depuis {pa}, {t2} depuis {pc}"),
            false,
        ),
        0 => (
            format!(
                "Recoupe la visée {} à l'azimut {t1} avec celle {} à l'azimut {t2}",
                de_np(pa),
                de_np(pc)
            ),
            false,
        ),
        1 => (
            format!(
                "Où se croisent l'azimut {t1} relevé depuis {pa} et l'azimut {t2} relevé depuis {pc}"
            ),
            true,
        ),
        2 => (
            format!("Depuis {pa} je relève {t1}, depuis {pc} je relève {t2} : trouve le point visé"),
            false,
        ),
        3 => (format!("Peux-tu calculer {w}{stations}"), true),
        _ => {
            let verb = pick_str(rng, &["calcule", "donne", "trouve", "détermine", "situe"]);
            (format!("{verb} {w}{stations}"), false)
        }
    };
    let mut list = vec![json!({"command": "geo.bearing_intersection", "params": {
        "first": a.point, "first_azimuth": az1, "second": c.point, "second_azimuth": az2}})];
    if rng.chance(1, 3) {
        let (text, call) = mgrs_result(rng, 1);
        body.push_str(&text);
        list.push(call);
    }
    let request = finish(rng, &body, q, false);
    Some(example("recoupement", b, rng, request, calls(list)))
}

/// Un point écrit dans un autre système que celui du raster (`epsg`). Depuis 11.23 (changement
/// de cap du 2026-11-08, décision 3), un `Point` est recopié **tel que la phrase le donne** : le
/// noyau ajoute lui-même au plan la conversion vers le système du raster avant de le montrer
/// (11.22). Une référence MGRS n'est pas un `Point` : `coord.convert` vers le WGS84 puis
/// `data.transform_point` vers `epsg` restent au plan, ajoutés à `steps`, et la commande prend
/// `step:k.point`. Rend la phrase du point et la valeur du paramètre.
pub(super) fn foreign_terrain_point(
    rng: &mut Rng,
    epsg: u32,
    mgrs: bool,
    steps: &mut Vec<Value>,
) -> Option<(String, Value)> {
    if mgrs {
        let m = mgrs_ref(rng, epsg == 32632)?;
        steps.push(json!({"command": "coord.convert",
            "params": {"mgrs": m.canonical, "to": ["wgs84"]}}));
        let k = steps.len();
        steps.push(transform_call(json!(format!("step:{k}.wgs84")), epsg));
        let place = match rng.below(2) {
            0 => format!("le point MGRS {}", m.written),
            _ => format!("la référence MGRS {}", m.written),
        };
        Some((place, json!(format!("step:{}.point", steps.len()))))
    } else {
        let o = foreign_point(rng, epsg)?;
        Some((o.place, o.point))
    }
}

/// Un champ de vision ou une ligne de vue depuis un point écrit dans un autre système que le
/// MNT (WGS84, UTM d'une autre zone, Lambert-93 sur un MNT en UTM) : le point est recopié tel
/// qu'écrit, et le noyau complète le plan par la conversion (11.22, décision 3 du changement de
/// cap du 2026-11-08). Une ligne de vue peut mêler un point d'un autre système et un point du
/// système du MNT. Une référence MGRS (une fois sur quatre, alors pour chaque point) garde
/// `coord.convert` puis `data.transform_point` : sans le système du MNT à l'inventaire, cet
/// exemple-là n'est pas gardé.
pub(super) fn terrain_autre_systeme(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    // Parfois deux MNT de résolutions distinctes (Annecy, 2026-11-08 : 25 m et 5 m) : la phrase
    // désigne celui visé, par sa résolution ou par le nom de sa couche.
    let (dem, on_dem) = if rng.chance(1, 3) {
        let ((a, ra), (c, rc)) = b.add_dem_pair(rng, epsg);
        let (dem, r) = if rng.chance(1, 2) { (a, ra) } else { (c, rc) };
        let on = match rng.below(4) {
            0 => format!(", sur le MNT à {r} m"),
            1 => format!(", sur le MNT de {r} m"),
            2 => format!(", avec le MNT à {r} m"),
            _ => format!(", sur la couche « {} »", dem.name),
        };
        (dem, on)
    } else {
        (b.add_dem(rng, epsg), String::new())
    };
    let mut steps = Vec::new();
    let mgrs = rng.chance(1, 4);
    let (pa, observer) = foreign_terrain_point(rng, epsg, mgrs, &mut steps)?;
    let line = rng.chance(1, 3);
    let (mut body, q, mut params, command) = if line {
        // Hors MGRS, une fois sur trois, la cible est écrite dans le système du MNT (Annecy,
        // 2026-11-08 : un point WGS84 vers un point Lambert-93).
        let (pc, target) = if !mgrs && rng.chance(1, 3) {
            let o = terrain_point(rng, epsg)?;
            (o.place, o.point)
        } else {
            foreign_terrain_point(rng, epsg, mgrs, &mut steps)?
        };
        let (body, q) = match rng.below(3) {
            0 => (
                format!("Y a-t-il une ligne de vue entre {pa} et {pc}"),
                true,
            ),
            1 => (format!("Vérifie si {pc} est visible depuis {pa}"), false),
            _ => (
                format!("Calcule la ligne de vue {} vers {pc}", de_np(&pa)),
                false,
            ),
        };
        let params = json!({"dem": dem.source, "observer": observer, "target": target});
        (body, q, params, "terrain.line_of_sight")
    } else {
        let (body, q) = match rng.below(6) {
            0 => (format!("Calcule le champ de vision depuis {pa}"), false),
            1 => (format!("Quelles zones sont visibles depuis {pa}"), true),
            2 => (format!("Montre la zone vue depuis {pa}"), false),
            3 => (format!("Qu'est-ce qu'on voit depuis {pa}"), true),
            4 => (format!("Que voit-on depuis {pa}"), true),
            _ => (format!("Détermine ce qu'on voit depuis {pa}"), false),
        };
        let params = json!({"dem": dem.source, "observer": observer});
        (body, q, params, "terrain.viewshed")
    };
    if rng.chance(1, 2) {
        let (h, text) = eye_clause(rng);
        body.push_str(&text);
        params["observer_height"] = h;
    }
    if !line && rng.chance(1, 3) {
        let (r, text) = radius_clause(rng);
        body.push_str(&text);
        params["radius"] = r;
    }
    body.push_str(&on_dem);
    steps.push(json!({"command": command, "params": params}));
    let request = finish(rng, &body, q, false);
    let source = dem.source.clone();
    let e = example("terrain_autre_systeme", b, rng, request, calls(steps));
    // Un point recopié ne dépend pas du système du MNT : le noyau le lit dans le fichier. La
    // conversion d'une référence MGRS, elle, le prend dans l'inventaire : sans le système du
    // MNT cité (forme QGIS qui l'a perdu), l'exemple n'est pas gardé. Avec deux MNT, c'est celui
    // de la phrase.
    (!mgrs || raster_has_epsg(&e.inventory, &source)).then_some(e)
}

/// Latitude et longitude (degrés) d'un point en Lambert-93 : projection conique conforme sécante
/// de l'IGN (ellipsoïde GRS80, méridien 3° E, parallèles 44° et 49°), constantes publiées de la
/// projection (`n`, `c`, `xs`, `ys`). Sert à viser juste dans un recoupement en Lambert-93 ; le
/// plan, lui, reprojette par `data.transform_point`.
pub(super) fn lambert93_to_lat_lon(x: f64, y: f64) -> (f64, f64) {
    const N: f64 = 0.725_607_765_053_267;
    const C: f64 = 11_754_255.426_096;
    const XS: f64 = 700_000.0;
    const YS: f64 = 12_655_612.049_876;
    const E: f64 = 0.081_819_191_042_815_8;
    let (dx, dy) = (x - XS, y - YS);
    let r = (dx * dx + dy * dy).sqrt();
    let gamma = (dx / -dy).atan();
    let lon = 3.0_f64.to_radians() + gamma / N;
    let iso = -(r / C).ln() / N;
    let mut lat = 2.0 * iso.exp().atan() - std::f64::consts::FRAC_PI_2;
    for _ in 0..12 {
        let s = E * lat.sin();
        lat = 2.0 * (((1.0 + s) / (1.0 - s)).powf(E / 2.0) * iso.exp()).atan()
            - std::f64::consts::FRAC_PI_2;
    }
    (lat.to_degrees(), lon.to_degrees())
}

/// Les étapes d'un point vers une commande `geo.*` ou `coord.convert`, qui ne lisent que le WGS84
/// et l'UTM : un point en Lambert-93 passe d'abord par `data.transform_point` vers 4326 (une
/// étape visible, ajoutée à `steps`), et la commande lit `step:k.point` ; un autre point est
/// recopié.
pub(super) fn geo_input(c: &Coord, steps: &mut Vec<Value>) -> Value {
    if c.point["epsg"] == 2154 {
        steps.push(transform_call(c.point.clone(), 4326));
        json!(format!("step:{}.point", steps.len()))
    } else {
        c.point.clone()
    }
}

/// Un point en Lambert-93 donné à une commande `geo.*` ou à `coord.convert` (leçon de la
/// remesure) : `data.transform_point` vers 4326 d'abord, puis la commande sur `step:k.point`.
/// Distance et azimut entre deux points (l'un ou les deux en Lambert-93), point projeté, recoupement
/// de deux stations en Lambert-93, conversion vers l'UTM ou le MGRS. Nord vrai seul (`north`
/// absent), comme `distance_azimut`, `point_projete` et `recoupement`.
pub(super) fn point_lambert_vers_geo(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let mut steps: Vec<Value> = Vec::new();
    let (mut body, q) = match rng.below(4) {
        0 => {
            // Deux points en Lambert-93, ou un seul à côté d'un point en UTM. Jamais à côté d'un
            // point en WGS84 : la cible 4326 de la reprojection prendrait au garde-fou le système
            // écrit du second point, et le plan deviendrait la question des coordonnées.
            let a = lambert_coord(rng);
            let mut c = if rng.chance(1, 2) {
                lambert_coord(rng)
            } else {
                utm_coord(rng, 31)
            };
            if a.point == c.point {
                return None;
            }
            let mut a = a;
            if rng.chance(1, 3) {
                std::mem::swap(&mut a, &mut c);
            }
            let bearing = rng.chance(2, 3);
            let (noun, after) = measure_noun(rng, North::True, bearing);
            let (body, q) = two_point_request(rng, &noun, &after, &a.place, &c.place);
            let from = geo_input(&a, &mut steps);
            let to = geo_input(&c, &mut steps);
            steps.push(json!({"command": "geo.distance_azimuth",
                "params": {"from": from, "to": to}}));
            (body, q)
        }
        1 => {
            let from = lambert_coord(rng);
            let gon = rng.chance(1, 4);
            let (az, az_text) = azimuth_words(rng, gon, 10, 350);
            let (d, d_text) = geo_distance(rng);
            let (body, q) = heading_request(rng, North::True, &from.place, &d_text, &az_text, "");
            let start = geo_input(&from, &mut steps);
            steps.push(json!({"command": "geo.destination_point",
                "params": {"from": start, "azimuth": az, "distance": d}}));
            (body, q)
        }
        2 => {
            // Deux stations en Lambert-93 ; une fois sur deux (séance 2 de 5.54), la seconde en
            // UTM 31N, recopiée telle qu'écrite : seule la station en Lambert-93 passe par
            // `data.transform_point`. Jamais une station en WGS84 (voir la branche 0).
            let a = lambert_coord(rng);
            let c = if rng.chance(1, 2) {
                utm_coord(rng, 31)
            } else {
                lambert_coord(rng)
            };
            let geographic = |p: &Coord| -> Option<(f64, f64)> {
                if p.point["epsg"] == 2154 {
                    let x = p.point["x"].as_f64()?;
                    let y = p.point["y"].as_f64()?;
                    Some(lambert93_to_lat_lon(x, y))
                } else {
                    lat_lon(p)
                }
            };
            let (ga, gc) = (geographic(&a)?, geographic(&c)?);
            if ga.1 == gc.1 {
                return None;
            }
            // La première station à l'ouest, comme `recoupement`.
            let ((a, (lat_a, lon_a)), (c, (lat_c, lon_c))) = if ga.1 > gc.1 {
                ((c, gc), (a, ga))
            } else {
                ((a, ga), (c, gc))
            };
            // Comme `recoupement` : les visées visent un vrai point au nord des deux stations.
            let k = rng.range(40, 120) as f64 / 100.0;
            let lat_t = lat_a.max(lat_c) + (lon_c - lon_a) * k;
            let lon_t =
                (lon_a + lon_c) / 2.0 + (rng.range(0, 20) as f64 - 10.0) / 100.0 * (lon_c - lon_a);
            let bearing = |lat: f64, lon: f64| {
                cassini_core::geodesic::inverse(lat, lon, lat_t, lon_t)
                    .azi1
                    .rem_euclid(360.0)
            };
            let (b1, b2) = (bearing(lat_a, lon_a), bearing(lat_c, lon_c));
            if !(30.0..=150.0).contains(&(b1 - b2).rem_euclid(360.0)) {
                return None;
            }
            // Une station en Lambert-93 et une en UTM : la station transformée vient toujours en
            // premier, et le recoupement rend son point dans le système de la première station,
            // le WGS84 de la transformation, quel que soit le côté où elle est.
            let (a, c, b1, b2) = if a.point["epsg"] != 2154 && c.point["epsg"] == 2154 {
                (c, a, b2, b1)
            } else {
                (a, c, b1, b2)
            };
            let gon = rng.chance(1, 4);
            let (az1, t1) = angle_words(rng, gon, b1);
            let (az2, t2) = angle_words(rng, gon, b2);
            let (pa, pc) = (&a.place, &c.place);
            let w = pick_str(rng, INTERSECTION_WORDS);
            let stations = if w.ends_with("depuis") {
                format!(" {pa} à {t1} et depuis {pc} à {t2}")
            } else {
                match rng.below(2) {
                    0 => format!(" : {t1} depuis {pa}, {t2} depuis {pc}"),
                    _ => format!(", avec l'azimut {t1} depuis {pa} et l'azimut {t2} depuis {pc}"),
                }
            };
            let verb = pick_str(rng, &["calcule", "donne", "trouve", "détermine"]);
            let first = geo_input(&a, &mut steps);
            let second = geo_input(&c, &mut steps);
            steps.push(json!({"command": "geo.bearing_intersection", "params": {
                "first": first, "first_azimuth": az1, "second": second, "second_azimuth": az2}}));
            (format!("{verb} {w}{stations}"), false)
        }
        _ => {
            let c = lambert_coord(rng);
            let targets: Vec<&str> = match rng.below(3) {
                0 => vec!["utm"],
                1 => vec!["mgrs"],
                _ => vec!["utm", "mgrs"],
            };
            let precision =
                (targets.contains(&"mgrs") && rng.chance(1, 3)).then(|| rng.range(1, 5));
            let (mut en, mut noun) = (Vec::new(), Vec::new());
            for t in &targets {
                let (e, n) = convert_words(rng, t, precision, None);
                en.push(e);
                noun.push(n);
            }
            let (en, noun) = (en.join(" et "), noun.join(" et "));
            let np = &c.place;
            let (body, q) = match rng.below(4) {
                0 => (format!("Convertis {np} {en}"), false),
                1 => (format!("Donne {noun} {}", de_np(np)), false),
                2 => {
                    // Les noms de `convert_words` sont tous féminins : « la référence MGRS »,
                    // « les coordonnées UTM ».
                    let quelle = if noun.starts_with("les ") || noun.contains(" et ") {
                        "Quelles sont"
                    } else {
                        "Quelle est"
                    };
                    (format!("{quelle} {noun} {}", de_np(np)), true)
                }
                _ => (format!("Exprime {np} {en}"), false),
            };
            // La tournure réparée de CC1 (`conversion_coordonnees`) : « Convertis-moi ».
            let body = if en == "en coordonnées UTM" {
                body.replacen("Convertis ", "Convertis-moi ", 1)
            } else {
                body
            };
            let point = geo_input(&c, &mut steps);
            let mut params = json!({"point": point, "to": targets});
            if let Some(p) = precision {
                params["mgrs_precision"] = json!(p);
            }
            steps.push(json!({"command": "coord.convert", "params": params}));
            (body, q)
        }
    };
    // Le résultat d'un point projeté ou d'un recoupement, demandé en MGRS une fois sur quatre.
    let last = steps.last()?["command"].as_str()?.to_string();
    if matches!(
        last.as_str(),
        "geo.destination_point" | "geo.bearing_intersection"
    ) && rng.chance(1, 4)
    {
        let (text, call) = mgrs_result(rng, steps.len());
        push_before_question(&mut body, &text);
        steps.push(call);
    }
    let request = finish(rng, &body, q, false);
    Some(example(
        "point_lambert_vers_geo",
        b,
        rng,
        request,
        calls(steps),
    ))
}

/// Un point écrit nord avant est, toujours étiqueté (« N = 6 862 000, E = 652 000 (Lambert-93) »,
/// « 2,3522 E, 48,8566 N (WGS84) ») : `x` est l'est, `y` le nord, quel que soit l'ordre écrit. Une
/// fois sur quatre, l'ordre ordinaire étiqueté (« E = …, N = … »), pour que l'étiquette compte et
/// non la place. En WGS84, une fois sur quatre, la latitude d'abord (« 48,8566 N, 2,3522 E »,
/// « latitude 48,8566, longitude 2,3522 »), `x` restant la longitude. Sans étiquette, l'ordre
/// inversé serait ambigu : jamais enseigné. Un point projeté est tiré par `terrain_point`, dans
/// l'emprise des MNT de l'inventaire synthétique.
pub(super) fn labelled_coord(rng: &mut Rng, epsg: u32) -> Option<Coord> {
    if epsg == 4326 {
        let east = rng.chance(1, 3);
        let c = wgs84_coord(rng, east);
        let (lon, lat) = (
            c.point["x"].as_f64().unwrap_or(0.0),
            c.point["y"].as_f64().unwrap_or(0.0),
        );
        let text = |v: f64| {
            let n = (v * 10_000.0).round() as u64;
            format!("{},{:04}", n / 10_000, n % 10_000)
        };
        let (xs, ys) = (text(lon), text(lat));
        let crs = c.crs.clone();
        let bare = if rng.chance(1, 4) {
            match rng.below(2) {
                0 => format!("{ys} N, {xs} E"),
                _ => format!("latitude {ys}, longitude {xs}"),
            }
        } else {
            match rng.below(3) {
                0 => format!("{xs} E, {ys} N"),
                1 => format!("E {xs}, N {ys}"),
                _ => format!("longitude {xs} E, latitude {ys} N"),
            }
        };
        return Some(Coord {
            place: format!("le point {bare} ({crs})"),
            point: c.point,
            bare,
            crs,
        });
    }
    let o = terrain_point(rng, epsg)?;
    let (x, y) = (o.point["x"].as_u64()?, o.point["y"].as_u64()?);
    let crs = if epsg == 2154 {
        (*rng.pick(&["Lambert-93", "Lambert 93", "EPSG:2154"])).to_string()
    } else {
        let zone = epsg - 32600;
        match rng.below(3) {
            0 => format!("UTM {zone}N"),
            1 => format!("UTM zone {zone} Nord"),
            _ => format!("EPSG:{epsg}"),
        }
    };
    let (xs, ys) = if rng.chance(1, 2) {
        (thousands(x), thousands(y))
    } else {
        (x.to_string(), y.to_string())
    };
    let bare = if rng.chance(1, 4) {
        match rng.below(2) {
            0 => format!("E = {xs}, N = {ys}"),
            _ => format!("E {xs} / N {ys}"),
        }
    } else {
        match rng.below(4) {
            0 => format!("N = {ys}, E = {xs}"),
            1 => format!("N {ys}, E {xs}"),
            2 => format!("N : {ys} / E : {xs}"),
            _ => format!("nord {ys}, est {xs}"),
        }
    };
    let place = if rng.chance(1, 2) {
        format!("le point {bare} ({crs})")
    } else {
        format!("le point {bare} en {crs}")
    };
    Some(Coord {
        point: json!({"x": x, "y": y, "epsg": epsg}),
        place,
        bare,
        crs,
    })
}

/// Le nord écrit avant l'est (leçon de la remesure : « N 6 862 000, E 652 000 (Lambert-93) »
/// rendait `x` et `y` inversés) : `x` est l'est et `y` le nord, l'étiquette fait foi. Une
/// reprojection (`data.transform_point`), un champ de vision dans le système du MNT
/// (`terrain.viewshed`) ou une conversion entre WGS84, UTM et MGRS (`coord.convert`). Depuis la
/// séance 2 de 5.54, le champ de vision tombe d'un tirage sur trois à un sur six, et une ligne de
/// vue entre deux points étiquetés (`terrain.line_of_sight`) prend le sixième libéré.
pub(super) fn ordre_nord_est(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (body, q, list) = match rng.below(6) {
        3 => {
            let epsg = terrain_epsg(rng);
            let dem = b.add_dem(rng, epsg);
            let a = labelled_coord(rng, epsg)?;
            let c = labelled_coord(rng, epsg)?;
            if a.point == c.point {
                return None;
            }
            let (pa, pc) = (&a.place, &c.place);
            let (body, q) = match rng.below(3) {
                0 => (format!("Voit-on {pc} depuis {pa}"), true),
                1 => (format!("Vérifie la ligne de vue entre {pa} et {pc}"), false),
                _ => (format!("{pc} est-il visible depuis {pa}"), true),
            };
            (
                body,
                q,
                vec![json!({"command": "terrain.line_of_sight",
                    "params": {"dem": dem.source, "observer": a.point, "target": c.point}})],
            )
        }
        0 | 1 => {
            let (epsg, target, words): (u32, u32, &str) = match rng.below(4) {
                0 => (
                    2154,
                    4326,
                    *rng.pick(&["en WGS84", "en latitude et longitude WGS84"]),
                ),
                1 => (
                    32631,
                    2154,
                    *rng.pick(&["en Lambert-93", "vers l'EPSG:2154"]),
                ),
                2 => (4326, 2154, *rng.pick(&["en Lambert-93", "en Lambert 93"])),
                _ => (2154, 32631, *rng.pick(&["en UTM 31N", "vers l'EPSG:32631"])),
            };
            let c = labelled_coord(rng, epsg)?;
            let np = &c.place;
            let (body, q) = match rng.below(4) {
                0 => (format!("Reprojette {np} {words}"), false),
                1 => (
                    format!("Donne les coordonnées {} {words}", de_np(np)),
                    false,
                ),
                2 => (format!("Que donne {np} {words}"), true),
                _ => (format!("Transforme {np} {words}"), false),
            };
            (body, q, vec![transform_call(c.point, target)])
        }
        2 => {
            let epsg = terrain_epsg(rng);
            let dem = b.add_dem(rng, epsg);
            let c = labelled_coord(rng, epsg)?;
            let p = &c.place;
            let (mut body, q) = match rng.below(4) {
                0 => (format!("Calcule le champ de vision depuis {p}"), false),
                1 => (format!("Qu'est-ce qu'on voit depuis {p}"), true),
                2 => (format!("Montre les zones visibles depuis {p}"), false),
                _ => (format!("Détermine le bassin visuel depuis {p}"), false),
            };
            let mut params = json!({"dem": dem.source, "observer": c.point});
            if rng.chance(1, 3) {
                let (r, text) = radius_clause(rng);
                body.push_str(&text);
                params["radius"] = r;
            }
            (
                body,
                q,
                vec![json!({"command": "terrain.viewshed", "params": params})],
            )
        }
        _ => {
            let wgs = rng.chance(1, 2);
            let c = labelled_coord(rng, if wgs { 4326 } else { 32631 })?;
            let target = if wgs {
                *rng.pick(&["utm", "mgrs"])
            } else {
                *rng.pick(&["wgs84", "mgrs"])
            };
            let (en, noun) = convert_words(rng, target, None, None);
            let np = &c.place;
            let (body, q) = match rng.below(3) {
                0 => (format!("Convertis {np} {en}"), false),
                1 => (format!("Donne {noun} {}", de_np(np)), false),
                _ => (format!("Peux-tu exprimer {np} {en}"), true),
            };
            // La tournure réparée de CC1 (`conversion_coordonnees`) : « Convertis-moi ».
            let body = if en == "en coordonnées UTM" {
                body.replacen("Convertis ", "Convertis-moi ", 1)
            } else {
                body
            };
            (
                body,
                q,
                vec![json!({"command": "coord.convert",
                    "params": {"point": c.point, "to": [target]}})],
            )
        }
    };
    let request = finish(rng, &body, q, false);
    Some(example("ordre_nord_est", b, rng, request, calls(list)))
}

// -- gros projets et couches proches (5.47) ----------------------------------------------------
