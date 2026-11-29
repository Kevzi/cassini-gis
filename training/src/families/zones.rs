//! Familles de zones (PLU, surfaces), d'intersections et de conditions multiples.

use super::*;

/// Une condition de zone : une couche de polygones filtrée par un champ.
pub(super) struct Area {
    pub(super) key: &'static str,
    pub(super) role: &'static str,
    pub(super) phrases: &'static [&'static str],
}

pub(super) const AREAS: &[Area] = &[
    Area {
        key: "zonage",
        role: "zone",
        phrases: &[
            "en zone {v}",
            "{situé} en zone {v}",
            "{situé} dans la zone {v} du PLU",
            "{classé} en zone {v}",
        ],
    },
    Area {
        key: "zonage",
        role: "zone",
        phrases: &["en zone {v} du PLU", "{localisé} en zone {v}"],
    },
    Area {
        key: "inondables",
        role: "alea",
        phrases: &[
            "en zone inondable d'aléa {v}",
            "{situé} en zone d'aléa {v}",
            "dans les zones inondables d'aléa {v}",
        ],
    },
    Area {
        key: "znieff",
        role: "type",
        phrases: &[
            "dans une ZNIEFF de type {v}",
            "{situé} en ZNIEFF de type {v}",
        ],
    },
    Area {
        key: "zones_humides",
        role: "type",
        phrases: &["dans une zone humide de type {v}"],
    },
    Area {
        key: "forets",
        role: "essence",
        phrases: &["dans une forêt à dominante de {v}"],
    },
    Area {
        key: "zones_bruit",
        role: "zone",
        phrases: &[
            "en zone {v} du plan d'exposition au bruit",
            "{situé} en zone {v} du PEB",
            "dans la zone {v} d'exposition au bruit",
        ],
    },
];

/// Catégorie d'une zone du PLU dite en langage courant (standard du CNIG) : mot au singulier,
/// au pluriel, code de `typezone` et valeurs dont l'une est forcée dans l'inventaire (une valeur
/// répétée est tirée plus souvent). L'opérateur n'est pas figé : il se déduit des valeurs
/// montrées (`zone_operator`). Après 5.49 (RA05), `N` est forcé trois fois sur quatre, et
/// alors sans `Nh` (le standard du CNIG de 2017 n'en a plus) : un zonage qui ne montre que `N`
/// appelle l'égalité ; `Nh` forcé, une fois sur quatre, appelle `begins_with`.
pub(super) const ZONE_CATEGORIES: &[(&str, &str, &str, &[&str])] = &[
    ("agricole", "agricoles", "A", &["A"]),
    ("naturelle", "naturelles", "N", &["N", "N", "N", "Nh"]),
    ("urbaine", "urbaines", "U", &["U"]),
    ("à urbaniser", "à urbaniser", "AU", &["AUc", "AUs"]),
];

/// Opérateur de la sélection d'une catégorie de zone, d'après les valeurs montrées : `eq` quand
/// la seule valeur de la catégorie est le code lui-même, `begins_with` sinon. Une valeur est de
/// la catégorie si elle est le code, ou le code suivi d'un indice en minuscule (`Nh` pour `N`,
/// `AUc` pour `AU`) : `AUc` n'est pas une zone agricole, ni `AUs` une zone urbaine.
pub(super) fn zone_operator<'a>(
    code: &str,
    shown: impl IntoIterator<Item = &'a str>,
) -> &'static str {
    let only_code = shown
        .into_iter()
        .filter(|v| in_zone_category(code, v))
        .all(|v| v == code);
    if only_code {
        "eq"
    } else {
        "begins_with"
    }
}

/// Valeur de la catégorie du code : le code, ou le code suivi d'un indice en minuscule.
pub(super) fn in_zone_category(code: &str, v: &str) -> bool {
    v.strip_prefix(code)
        .is_some_and(|rest| rest.chars().next().is_none_or(char::is_lowercase))
}

/// Pose la couche de zonage d'une catégorie tirée et rend son mot au singulier, au pluriel et
/// la sélection, l'opérateur déduit des valeurs montrées. Sans `libelle` : sa valeur « Zone
/// agricole » appellerait une sélection sur ce champ.
pub(super) fn zone_category_select(
    rng: &mut Rng,
    b: &mut Builder,
) -> Option<(&'static str, &'static str, Value)> {
    let (sg, pl, code, values) = *rng.pick(ZONE_CATEGORIES);
    let forced = *rng.pick(values);
    let layer = b.add(rng, "zonage", &["zone"], &["libelle"], &[("zone", forced)]);
    let field = layer.field("zone")?;
    let mut shown = field.values.clone();
    // Le code lui-même forcé : un zonage du standard de 2017, sans sous-zone de la catégorie
    // (aucun `Nh` à côté de `N`).
    if forced == code {
        shown.retain(|v| v.v == code || !in_zone_category(code, v.v));
        b.set_values(&layer.id, "zone", &shown)?;
    }
    let op = zone_operator(code, shown.iter().map(|v| v.v));
    Some((sg, pl, select(&layer.id, &field.name, op, code)))
}

/// Essais GPU après 11.23 (question posée sur un code de zone non écrit) : « en zone
/// agricole », « dans les zones naturelles du PLU » → `typezone` égal au code, ou commençant
/// par lui, jamais une question.
pub(super) fn zone_category(
    rng: &mut Rng,
    b: &mut Builder,
    target: &Noun,
) -> Option<(String, Value)> {
    let (sg, pl, sel) = zone_category_select(rng, b)?;
    let words = match rng.below(6) {
        0 | 1 => format!("en zone {sg}"),
        2 => format!("{} en zone {sg} du PLU", target.agree("situé")),
        3 => format!("{} en zone {sg}", target.agree("classé")),
        4 => format!("dans les zones {pl} du PLU"),
        _ => format!("dans la zone {sg} du PLU"),
    };
    Some((words, sel))
}

thread_local! {
    /// Conditions d'attribut écrites dans la demande (zone, cible ou référence filtrées,
    /// constructible), comptées là où la tournure est écrite, sans tirage : le test des plans longs
    /// (5.54, séance 3) les compare aux sélections du plan.
    pub(super) static WRITTEN_CONDITIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn written_condition() {
    WRITTEN_CONDITIONS.with(|c| c.set(c.get() + 1));
}

/// Pose la condition de zone : rend la tournure et le `select` (à placer en tête du plan).
pub(super) fn area(rng: &mut Rng, b: &mut Builder, target: &Noun) -> Option<(String, Value)> {
    let out = area_words(rng, b, target);
    if out.is_some() {
        written_condition();
    }
    out
}

pub(super) fn area_words(rng: &mut Rng, b: &mut Builder, target: &Noun) -> Option<(String, Value)> {
    let candidates: Vec<&Area> = AREAS
        .iter()
        .filter(|a| !b.free(|t| t.key == a.key).is_empty())
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let a = *rng.pick(&candidates);
    if a.key == "zonage" && rng.chance(1, 3) {
        return zone_category(rng, b, target);
    }
    let layer = b.add(rng, a.key, &[a.role], &[], &[]);
    let field = layer.field(a.role)?;
    let val = *rng.pick(&field.values);
    let words = fill(pick_str(rng, a.phrases), target, val.v);
    Some((words, select(&layer.id, &field.name, "eq", val.v)))
}

pub(super) fn draft_zone(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| {
        ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
    })?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let (words, sel) = area(rng, &mut b, &t.noun)?;
    Some(Draft {
        calls: vec![sel, intersect(&target.id, &step(1))],
        b,
        noun: &t.noun,
        np: format!("les {} {words}", t.noun.pl),
    })
}

pub(super) fn dans_une_zone(rng: &mut Rng) -> Option<Example> {
    let d = draft_zone(rng)?;
    let (head, q) = open_find(rng, d.noun, &d.np, true);
    let request = finish(rng, &head, q, true);
    Some(example("dans_une_zone", d.b, rng, request, calls(d.calls)))
}

/// Couches de polygones qui se lisent comme un périmètre (« dans une zone inondable »).
pub(super) const PERIMETERS: &[&str] = &[
    "inondables",
    "znieff",
    "zones_humides",
    "forets",
    "espaces_verts",
    "zones_bruit",
];

/// Couches de zones prises entières malgré leur champ de catégorie : thème, rôle du champ,
/// tournures d'inclusion, tournures « confondues ».
pub(super) const WHOLE_ZONES: &[(&str, &str, &[&str], &[&str])] = &[
    (
        "zones_bruit",
        "zone",
        &[
            "dans une zone d'exposition au bruit",
            "{situé} dans le plan d'exposition au bruit",
            "{situé} en zone de bruit",
        ],
        &[
            "toutes zones confondues",
            "toutes catégories confondues",
            "quelle que soit la zone",
        ],
    ),
    (
        "inondables",
        "alea",
        &["en zone inondable", "{situé} dans une zone inondable"],
        &[
            "tous aléas confondus",
            "toutes catégories confondues",
            "quel que soit l'aléa",
        ],
    ),
    (
        "znieff",
        "type",
        &["dans une ZNIEFF", "{situé} en ZNIEFF"],
        &["tous types confondus", "types 1 et 2 confondus"],
    ),
    (
        "zones_humides",
        "type",
        &["dans une zone humide", "{localisé} en zone humide"],
        &["tous types confondus", "toutes catégories confondues"],
    ),
];

/// Analyse après 11.23 : une intersection avec une couche de zones entière, « toutes
/// catégories confondues », devenait une question hors de propos. La couche porte son champ de
/// catégorie et ses valeurs ; la demande n'en retient aucune : une intersection avec la couche
/// entière, sans sélection.
pub(super) fn toutes_zones_confondues(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| {
        ordinary(t) && !PERIMETERS.contains(&t.key) && !AREAS.iter().any(|a| a.key == t.key)
    })?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let (key, role, inside, merged) = *rng.pick(WHOLE_ZONES);
    if b.free(|z| z.key == key).is_empty() {
        return None;
    }
    let zones = b.add(rng, key, &[role], &[], &[]);
    let inside = fill(pick_str(rng, inside), &t.noun, "");
    let merged = pick_str(rng, merged);
    let np = match rng.below(3) {
        0 | 1 => format!("les {} {inside}, {merged}", t.noun.pl),
        _ => format!("les {} {inside} ({merged})", t.noun.pl),
    };
    let (head, q) = open_find(rng, &t.noun, &np, true);
    let request = finish(rng, &head, q, true);
    let expected = calls(vec![intersect(&target.id, &zones.id)]);
    Some(example(
        "toutes_zones_confondues",
        b,
        rng,
        request,
        expected,
    ))
}

pub(super) fn intersection(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| ordinary(t) && !PERIMETERS.contains(&t.key))?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let p = pick_theme(rng, &b, |t| PERIMETERS.contains(&t.key))?;
    let perimeter = b.add(rng, p.key, &[], &[], &[]);
    let (body, q) = match rng.below(5) {
        0 | 1 => {
            let np = format!(
                "les {} {} dans {}",
                t.noun.pl,
                t.noun.agree("situé"),
                p.noun.un()
            );
            open_find(rng, &t.noun, &np, true)
        }
        2 => (
            format!("Croise {} avec {}", t.the_layer, p.the_layer),
            false,
        ),
        3 => (
            format!(
                "Intersecte la couche « {} » avec la couche « {} »",
                target.name, perimeter.name
            ),
            false,
        ),
        _ => (
            format!(
                "Quelles parties des {} sont couvertes par les {}",
                t.noun.pl, p.noun.pl
            ),
            true,
        ),
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![intersect(&target.id, &perimeter.id)]);
    Some(example("intersection", b, rng, request, expected))
}

// -- conditions multiples --------------------------------------------------

/// Constat durable après 11.23 : une cible dite par une catégorie d'une couche plus large
/// (« les écoles » parmi les équipements publics) perdait sa sélection. Rend la couche des
/// équipements, « les écoles », la sélection sur la catégorie, le lien et le nom de la
/// catégorie (pour l'accord : « situées »).
pub(super) fn category_target(
    rng: &mut Rng,
    b: &mut Builder,
    pred: impl Fn(&Theme) -> bool,
) -> Option<(Layer, String, Value, &'static str, &'static Noun)> {
    let t = theme("equipements_publics");
    if !pred(t) || b.free(|f| f.key == t.key).is_empty() {
        return None;
    }
    let (value, noun) = rng.pick(CATEGORIES);
    let target = b.add(rng, t.key, &["categorie"], &[], &[("categorie", value)]);
    let field = target.field("categorie")?;
    let sel = select(&target.id, &field.name, "eq", value);
    Some((target, noun.les(), sel, " ", noun))
}

/// La cible filtrée d'un plan à conditions, par égalité, nombre (`gt`, `lt`, `gte`, `lte`),
/// différence (`ne`) ou nom (`contains`, `begins_with`). Rend la couche, le groupe nominal
/// (« les bâtiments de plus de 12 m de haut »), la sélection, et le lien vers la condition
/// suivante : une virgule après une différence ou un nom, que la distance ne s'y rattache pas.
pub(super) fn filtered_target(
    rng: &mut Rng,
    b: &mut Builder,
    pred: impl Fn(&Theme) -> bool,
) -> Option<(Layer, String, Value, &'static str, &'static Noun)> {
    let out = filtered_target_words(rng, b, pred);
    if out.is_some() {
        written_condition();
    }
    out
}

pub(super) fn filtered_target_words(
    rng: &mut Rng,
    b: &mut Builder,
    pred: impl Fn(&Theme) -> bool,
) -> Option<(Layer, String, Value, &'static str, &'static Noun)> {
    // 5.54, séance 3 (`=` pour `!=`) : la différence a deux tirages sur huit (un sur sept).
    match rng.below(8) {
        0 | 1 => {
            let t = pick_theme(rng, b, |t| pred(t) && !text_fields(t).is_empty())?;
            let def = *rng.pick(&text_fields(t));
            let target = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = target.field(def.role)?;
            let val = *rng.pick(&field.values);
            let sel = select(&target.id, &field.name, "eq", val.v);
            let head = qualified(rng, &t.noun, def, val, Det::Les);
            Some((target, head, sel, " ", &t.noun))
        }
        2 | 3 => {
            let t = pick_theme(rng, b, |t| pred(t) && !number_fields(t).is_empty())?;
            let def = *rng.pick(&number_fields(t));
            let target = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = target.field(def.role)?;
            let (op, value, phrase) = numeric(rng, def);
            let sel = select(&target.id, &field.name, op, &value);
            Some((
                target,
                format!("les {} {phrase}", t.noun.pl),
                sel,
                " ",
                &t.noun,
            ))
        }
        4 | 5 => {
            let t = pick_theme(rng, b, |t| pred(t) && !text_fields(t).is_empty())?;
            let def = *rng.pick(&text_fields(t));
            let Kind::Text { phrases, .. } = &def.kind else {
                return None;
            };
            let target = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = target.field(def.role)?;
            let val = *rng.pick(&field.values);
            let phrase = fill(pick_str(rng, phrases), &t.noun, val.v);
            let head = different_np(rng, &t.noun, &field.name, val.v, &phrase, true);
            let sel = select(&target.id, &field.name, "ne", val.v);
            Some((target, head, sel, ", ", &t.noun))
        }
        6 => category_target(rng, b, pred),
        _ => {
            let t = pick_theme(rng, b, |t| {
                pred(t) && t.fields.iter().any(|f| matches!(f.kind, Kind::Name { .. }))
            })?;
            let def = t
                .fields
                .iter()
                .find(|f| matches!(f.kind, Kind::Name { .. }))?;
            let Kind::Name { fragments } = &def.kind else {
                return None;
            };
            let fragment = *rng.pick(fragments);
            let target = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = target.field(def.role)?;
            let (op, phrase) = name_phrase(rng, fragment);
            let sel = select(&target.id, &field.name, op, fragment);
            Some((
                target,
                format!("les {} {phrase}", t.noun.pl),
                sel,
                ", ",
                &t.noun,
            ))
        }
    }
}

pub(super) fn draft_multi(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    // Essais GPU après 11.23 (étape sautée ou ajoutée) : les plans à deux sélections, puis un
    // tampon et des intersections (rangs 2, 4 et 11), sont tirés deux fois plus souvent ; après
    // 11.23, deux appartenances sur une même cible (rang 13), deux fois plus souvent aussi.
    match rng.below(15) {
        // Zone puis distance : select(zone), buffer(réf), intersect(cible, 1), intersect(3, 2).
        0 => {
            let t = pick_theme(rng, &b, |t| {
                ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
            })?;
            let target = b.add(rng, t.key, &[], &[], &[]);
            let (zone, sel) = area(rng, &mut b, &t.noun)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let rr = de_ref(rng, &r.noun);
            let link = if rng.chance(1, 3) { " et " } else { " " };
            let np = format!(
                "les {} {zone}{link}{}",
                t.noun.pl,
                near(rng, &t.noun, &d, &rr)
            );
            Some(Draft {
                calls: vec![
                    sel,
                    buffer(&reference.id, &d, false),
                    intersect(&target.id, &step(1)),
                    intersect(&step(3), &step(2)),
                ],
                b,
                noun: &t.noun,
                np,
            })
        }
        // Cible filtrée puis distance : select(cible), buffer(réf), intersect(1, 2).
        1 => {
            let (_, head, sel, sep, noun) = filtered_target(rng, &mut b, ordinary)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let rr = de_ref(rng, &r.noun);
            let np = format!("{head}{sep}{}", near(rng, noun, &d, &rr));
            Some(Draft {
                calls: vec![
                    sel,
                    buffer(&reference.id, &d, false),
                    intersect(&step(1), &step(2)),
                ],
                b,
                noun,
                np,
            })
        }
        // Zone puis distance à une référence filtrée.
        2 | 9 => {
            let t = pick_theme(rng, &b, |t| {
                ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
            })?;
            let target = b.add(rng, t.key, &[], &[], &[]);
            let (zone, sel_zone) = area(rng, &mut b, &t.noun)?;
            let (_, words, sel_ref) = filtered_reference(rng, &mut b)?;
            let d = dist(rng);
            let np = format!(
                "les {} {zone} {}",
                t.noun.pl,
                near(rng, &t.noun, &d, &words)
            );
            Some(Draft {
                calls: vec![
                    sel_zone,
                    sel_ref,
                    buffer(&step(2), &d, false),
                    intersect(&target.id, &step(1)),
                    intersect(&step(4), &step(3)),
                ],
                b,
                noun: &t.noun,
                np,
            })
        }
        // Cible filtrée près d'une référence filtrée : select(cible), select(réf),
        // buffer(2), intersect(1, 3) (essais GPU après 11.23).
        11 | 12 => {
            // Constat durable : la cible dite par une catégorie d'une couche plus large (une
            // fois sur trois ici, en plus du rang de `filtered_target`).
            let (_, head, sel, sep, noun) = if rng.chance(1, 3) {
                let target = category_target(rng, &mut b, ordinary)?;
                written_condition();
                target
            } else {
                filtered_target(rng, &mut b, ordinary)?
            };
            let (_, words, sel_ref) = filtered_reference(rng, &mut b)?;
            let d = dist(rng);
            let np = format!("{head}{sep}{}", near(rng, noun, &d, &words));
            Some(Draft {
                calls: vec![
                    sel,
                    sel_ref,
                    buffer(&step(2), &d, false),
                    intersect(&step(1), &step(3)),
                ],
                b,
                noun,
                np,
            })
        }
        // Constat durable après 11.23 : deux conditions d'appartenance sur la même cible, une
        // zone filtrée et une autre couche de zones entière. La cible reste la première couche
        // de la chaîne : select(zone), puis intersect(cible, …) et l'autre intersection, dans
        // l'ordre de la phrase.
        13 | 14 => {
            let t = pick_theme(rng, &b, |t| {
                ordinary(t) && !AREAS.iter().any(|a| a.key == t.key) && !PERIMETERS.contains(&t.key)
            })?;
            let target = b.add(rng, t.key, &[], &[], &[]);
            let (zone, sel) = area(rng, &mut b, &t.noun)?;
            let p = pick_theme(rng, &b, |t| PERIMETERS.contains(&t.key))?;
            let perimeter = b.add(rng, p.key, &[], &[], &[]);
            let inside = match rng.below(3) {
                0 => format!("dans {}", p.noun.un()),
                1 => format!("{} dans {}", t.noun.agree("situé"), p.noun.un()),
                _ => format!("{} dans {}", t.noun.agree("localisé"), p.noun.les()),
            };
            let link = *rng.pick(&[" et ", ", et ", " et qui sont "]);
            let (np, calls) = if rng.chance(2, 3) {
                (
                    format!("les {} {zone}{link}{inside}", t.noun.pl),
                    vec![
                        sel,
                        intersect(&target.id, &step(1)),
                        intersect(&step(2), &perimeter.id),
                    ],
                )
            } else {
                (
                    format!("les {} {inside}{link}{zone}", t.noun.pl),
                    vec![
                        sel,
                        intersect(&target.id, &perimeter.id),
                        intersect(&step(2), &step(1)),
                    ],
                )
            };
            Some(Draft {
                calls,
                b,
                noun: &t.noun,
                np,
            })
        }
        // Deux distances : buffer(r1), buffer(r2), intersect(cible, 1), intersect(3, 2).
        3 => {
            let (target, r1) = pair(rng, &mut b)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let r2 = b.add(rng, r.key, &[], &[], &[]);
            let (d1, d2) = (dist(rng), dist(rng));
            let t = &target.theme.noun;
            let first = format!("à moins {} {}", d1.de(), de_ref(rng, &r1.theme.noun));
            let second = format!("à moins {} {}", d2.de(), de_ref(rng, &r2.theme.noun));
            let np = format!("les {} {first} et {second}", t.pl);
            Some(Draft {
                calls: vec![
                    buffer(&r1.id, &d1, false),
                    buffer(&r2.id, &d2, false),
                    intersect(&target.id, &step(1)),
                    intersect(&step(3), &step(2)),
                ],
                b,
                noun: t,
                np,
            })
        }
        // Trois conditions, cible filtrée, zone et distance, dans l'ordre de la phrase :
        // select(cible), select(zone), buffer(réf), intersect(1, 2), intersect(4, 3).
        4 | 10 => {
            let (_, head, sel, sep, noun) = filtered_target(rng, &mut b, |t| {
                ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
            })?;
            let (zone, sel_zone) = area(rng, &mut b, noun)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let rr = de_ref(rng, &r.noun);
            let link = *rng.pick(&[" ", ", ", " et "]);
            let np = format!("{head}{sep}{zone}{link}{}", near(rng, noun, &d, &rr));
            Some(Draft {
                calls: vec![
                    sel,
                    sel_zone,
                    buffer(&reference.id, &d, false),
                    intersect(&step(1), &step(2)),
                    intersect(&step(4), &step(3)),
                ],
                b,
                noun,
                np,
            })
        }
        // Trois conditions, une zone et deux distances : select(zone), buffer(r1), buffer(r2),
        // intersect(cible, 1), intersect(4, 2), intersect(5, 3).
        5 => {
            let t = pick_theme(rng, &b, |t| {
                ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
            })?;
            let target = b.add(rng, t.key, &[], &[], &[]);
            let (zone, sel) = area(rng, &mut b, &t.noun)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let r1 = b.add(rng, r.key, &[], &[], &[]);
            let r = pick_theme(rng, &b, ordinary)?;
            let r2 = b.add(rng, r.key, &[], &[], &[]);
            let (d1, d2) = (dist(rng), dist(rng));
            let first = format!("à moins {} {}", d1.de(), de_ref(rng, &r1.theme.noun));
            let second = format!("à moins {} {}", d2.de(), de_ref(rng, &r2.theme.noun));
            let np = format!("les {} {zone}, {first} et {second}", t.noun.pl);
            Some(Draft {
                calls: vec![
                    sel,
                    buffer(&r1.id, &d1, false),
                    buffer(&r2.id, &d2, false),
                    intersect(&target.id, &step(1)),
                    intersect(&step(4), &step(2)),
                    intersect(&step(5), &step(3)),
                ],
                b,
                noun: &t.noun,
                np,
            })
        }
        // Cible filtrée et deux distances : select(cible), buffer(r1), buffer(r2),
        // intersect(1, 2), intersect(4, 3).
        6 => {
            let (_, head, sel, sep, noun) = filtered_target(rng, &mut b, ordinary)?;
            let r = pick_theme(rng, &b, ordinary)?;
            let r1 = b.add(rng, r.key, &[], &[], &[]);
            let r = pick_theme(rng, &b, ordinary)?;
            let r2 = b.add(rng, r.key, &[], &[], &[]);
            let (d1, d2) = (dist(rng), dist(rng));
            let rr1 = de_ref(rng, &r1.theme.noun);
            let first = near(rng, noun, &d1, &rr1);
            let second = format!("à moins {} {}", d2.de(), de_ref(rng, &r2.theme.noun));
            let np = format!("{head}{sep}{first} et {second}");
            Some(Draft {
                calls: vec![
                    sel,
                    buffer(&r1.id, &d1, false),
                    buffer(&r2.id, &d2, false),
                    intersect(&step(1), &step(2)),
                    intersect(&step(4), &step(3)),
                ],
                b,
                noun,
                np,
            })
        }
        // Distance et inclusion dans une couche entière (« situées dans une zone humide »),
        // cible parfois filtrée : [select(cible)], buffer(réf), puis les intersections dans
        // l'ordre de la phrase, la couche entière prise telle quelle.
        _ => {
            let pred = |t: &Theme| ordinary(t) && !PERIMETERS.contains(&t.key);
            let (target_ref, head, mut steps, sep, noun): (
                String,
                String,
                Vec<Value>,
                &str,
                &'static Noun,
            ) = if rng.chance(1, 2) {
                let (_, head, sel, sep, noun) = filtered_target(rng, &mut b, pred)?;
                (step(1), head, vec![sel], sep, noun)
            } else {
                let t = pick_theme(rng, &b, pred)?;
                let target = b.add(rng, t.key, &[], &[], &[]);
                (
                    target.id,
                    format!("les {}", t.noun.pl),
                    Vec::new(),
                    " ",
                    &t.noun,
                )
            };
            let p = pick_theme(rng, &b, |t| PERIMETERS.contains(&t.key))?;
            let perimeter = b.add(rng, p.key, &[], &[], &[]);
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let inside = match rng.below(3) {
                0 => format!("dans {}", p.noun.un()),
                1 => format!("{} dans {}", noun.agree("situé"), p.noun.un()),
                _ => format!("{} dans {}", noun.agree("localisé"), p.noun.les()),
            };
            let rr = de_ref(rng, &r.noun);
            let close = near(rng, noun, &d, &rr);
            steps.push(buffer(&reference.id, &d, false));
            let buf = step(steps.len());
            let np = if rng.chance(1, 2) {
                steps.push(intersect(&target_ref, &perimeter.id));
                let k = steps.len();
                steps.push(intersect(&step(k), &buf));
                format!("{head}{sep}{inside} et {close}")
            } else {
                steps.push(intersect(&target_ref, &buf));
                let k = steps.len();
                steps.push(intersect(&step(k), &perimeter.id));
                format!("{head}{sep}{close} et {inside}")
            };
            Some(Draft {
                calls: steps,
                b,
                noun,
                np,
            })
        }
    }
}

/// Plafond d'étapes d'un plan engendré, PDF compris : trois conditions et l'export tiennent
/// en six étapes.
pub(super) const MAX_DRAFT_STEPS: usize = 6;

pub(super) fn conditions_multiples(rng: &mut Rng) -> Option<Example> {
    let mut d = draft_multi(rng)?;
    let with_pdf = d.calls.len() < MAX_DRAFT_STEPS && rng.chance(1, 4);
    let (mut head, q) = open_find(rng, d.noun, &d.np, !with_pdf);
    if with_pdf {
        let (clause, title) = pdf_clause(rng, &d);
        head.push_str(&clause);
        d.calls.push(pdf(&title));
    }
    let request = finish(rng, &head, q, !with_pdf);
    Some(example(
        "conditions_multiples",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}

/// « Constructible » : zone urbaine du standard CNIG, `typezone` égal à `U`. Les zones `AUc`
/// sont aussi constructibles, mais le registre n'a ni `in` ni union : la tournure s'en tient à `U`.
pub(super) fn draft_constructible(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    let parcelles = b.add(rng, "parcelles", &[], &[], &[]);
    let noun = &theme("parcelles").noun;
    let words = *rng.pick(&[
        "constructibles",
        "constructibles du PLU",
        "en zone constructible",
        "{situé} en zone constructible",
        "en zone urbaine du PLU",
        "{situé} en zone U",
        "{classé} en zone U du PLU",
    ]);
    // « zone urbaine » serait ambigu avec un libellé « Zone urbaine » : pas de libellé alors.
    let forbid: &[&str] = if words.contains("urbaine") {
        &["libelle"]
    } else {
        &[]
    };
    let zonage = b.add(rng, "zonage", &["zone"], forbid, &[("zone", "U")]);
    let zone_field = zonage.field("zone")?;
    let words = fill(words, noun, "");
    let sel = select(&zonage.id, &zone_field.name, "eq", "U");
    written_condition();
    if rng.chance(1, 4) {
        return Some(Draft {
            calls: vec![sel, intersect(&parcelles.id, &step(1))],
            b,
            noun,
            np: format!("les parcelles {words}"),
        });
    }
    let r = pick_theme(rng, &b, |t| {
        ordinary(t) && matches!(t.geom, Geom::Point | Geom::Line)
    })?;
    let reference = b.add(rng, r.key, &[], &[], &[]);
    let d = dist(rng);
    let rr = de_ref(rng, &r.noun);
    let np = format!("les parcelles {words} {}", near(rng, noun, &d, &rr));
    Some(Draft {
        calls: vec![
            sel,
            buffer(&reference.id, &d, false),
            intersect(&parcelles.id, &step(1)),
            intersect(&step(3), &step(2)),
        ],
        b,
        noun,
        np,
    })
}

pub(super) fn constructible(rng: &mut Rng) -> Option<Example> {
    let mut d = draft_constructible(rng)?;
    let with_pdf = rng.chance(1, 3);
    let (mut body, q) = open_find(rng, d.noun, &d.np, !with_pdf);
    if with_pdf {
        let (clause, title) = pdf_clause(rng, &d);
        body.push_str(&clause);
        d.calls.push(pdf(&title));
    }
    let request = finish(rng, &body, q, false);
    Some(example("constructible", d.b, rng, request, calls(d.calls)))
}

// -- export PDF ------------------------------------------------------------
