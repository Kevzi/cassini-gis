//! Familles d'analyses vectorielles : décomptes, voisins, longueurs, surfaces, statistiques.

use super::*;

pub(super) fn decompte_par_zone(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let zkey = *rng.pick(&["communes", "quartiers"]);
    // Trois fois sur quatre (une sur trois avant l'analyse après 11.23, une sur deux avant les
    // quatre causes) : le champ de nom se recopie tel quel de l'inventaire, à côté de ses leurres
    // (majuscules, code) ; son nom ne se déduit jamais du thème.
    let labelled = rng.below(4) < 3;
    let require: &[&str] = if labelled { &["nom"] } else { &[] };
    // Une fois sur deux en plus du tirage commun (2026-11-10) : le nom se cherche dans une
    // couche de 15 à 20 champs, comme celle des communes de la BD TOPO (les quartiers n'ont pas
    // de remplissage : le forçage est alors sans effet).
    if labelled && rng.chance(1, 2) {
        b.wide_next();
    }
    let zones = b.add(rng, zkey, require, &[], &[]);
    let z = &zones.theme.noun;
    // Une fois sur cinq : somme pondérée (`weight_field`), sur les parkings dont le champ de
    // capacité se recopie de l'inventaire ; sinon, un simple décompte de points quelconques.
    let weighted = rng.chance(1, 5);
    let p = if weighted {
        theme("parkings")
    } else {
        pick_theme(rng, &b, |t| t.geom == Geom::Point)?
    };
    let points = if weighted {
        b.add(rng, p.key, &["capacite"], &[], &[])
    } else {
        b.add(rng, p.key, &[], &[], &[])
    };
    let pl = p.noun.pl;
    let de_pl = de_plural(pl);
    let (mut body, q) = match rng.below(5) {
        0 => (format!("Compte les {pl} par {}", z.sg), false),
        1 => (
            format!("Combien y a-t-il {de_pl} dans chaque {}", z.sg),
            true,
        ),
        2 => (format!("Nombre {de_pl} par {}", z.sg), false),
        3 => (format!("Fais le décompte des {pl} par {}", z.sg), false),
        _ => (format!("Combien {de_pl} compte chaque {}", z.sg), true),
    };
    if labelled {
        body.push_str(&match rng.below(2) {
            0 => format!(", en affichant le nom de chaque {}", z.sg),
            _ => format!(", avec le nom des {}", z.pl),
        });
    }
    if weighted {
        body.push_str(&match rng.below(2) {
            0 => ", en additionnant leur capacité".to_string(),
            _ => ", avec la somme des capacités".to_string(),
        });
    }
    let request = finish(rng, &body, q, false);
    let mut params = json!({"layer_id": zones.id, "points_layer_id": points.id});
    if labelled {
        params["label_field"] = json!(zones.field("nom")?.name);
    }
    if weighted {
        params["weight_field"] = json!(points.field("capacite")?.name);
    }
    let expected = calls(vec![
        json!({"command": "analysis.count_points_in_polygon", "params": params}),
    ]);
    Some(example("decompte_par_zone", b, rng, request, expected))
}

/// « Pour chaque parcelle, trouve la gare la plus proche » : `analysis.nearest`, la couche qui
/// reçoit le voisin d'abord, la couche des voisins ensuite ; la limite en mètres seulement quand
/// la phrase la donne.
pub(super) fn plus_proche_voisin(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let a = pick_theme(rng, &b, ordinary)?;
    let layer = b.add(rng, a.key, &[], &[], &[]);
    let t = pick_theme(rng, &b, ordinary)?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let (the, closest) = if t.noun.fem {
        ("la", "la plus proche")
    } else {
        ("le", "le plus proche")
    };
    let (a_sg, t_sg) = (a.noun.sg, t.noun.sg);
    let (mut body, q) = match rng.below(4) {
        0 => (
            format!("Pour chaque {a_sg}, trouve {the} {t_sg} {closest}"),
            false,
        ),
        1 => (
            format!("Associe à chaque {a_sg} {the} {t_sg} {closest}, avec la distance"),
            false,
        ),
        2 => (
            format!(
                "Quel{} est {the} {t_sg} {closest} de chaque {a_sg}",
                if t.noun.fem { "le" } else { "" }
            ),
            true,
        ),
        _ => (
            format!("Joins chaque {a_sg} à {the} {t_sg} {closest}"),
            false,
        ),
    };
    let mut params = json!({"layer_id": layer.id, "target_layer_id": target.id});
    if rng.chance(1, 3) {
        let d = dist(rng);
        body.push_str(&format!(", à moins {}", d.de()));
        params["max_distance"] = d.json();
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "analysis.nearest", "params": params}),
    ]);
    Some(example("plus_proche_voisin", b, rng, request, expected))
}

/// « Donne-moi les distances entre chaque école et chaque gare » : `analysis.distance_matrix`, la
/// couche de départ d'abord, celle d'arrivée ensuite, chacune avec son champ de nom (recopié de
/// l'inventaire). Le nombre de voisins seulement quand la phrase le donne : toujours au moins deux, car
/// « la plus proche » est `analysis.nearest`.
pub(super) fn matrice_de_distances(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let named = |t: &Theme| ordinary(t) && t.geom == Geom::Point && t.field("nom").is_some();
    let a = pick_theme(rng, &b, named)?;
    let start = b.add(rng, a.key, &["nom"], &[], &[]);
    let t = pick_theme(rng, &b, named)?;
    let target = b.add(rng, t.key, &["nom"], &[], &[]);
    let (a_sg, t_sg) = (a.noun.sg, t.noun.sg);
    let (a_les, t_les) = (a.noun.les(), t.noun.les());
    let neighbors = rng.chance(1, 3).then(|| 2 + rng.below(4) as u32);
    let (mut body, q) = match rng.below(5) {
        0 => (
            format!("Donne-moi les distances entre chaque {a_sg} et chaque {t_sg}"),
            false,
        ),
        1 => (
            format!("Calcule la matrice de distances entre {a_les} et {t_les}"),
            false,
        ),
        2 => (
            format!("Quelle est la distance de chaque {a_sg} à chaque {t_sg}"),
            true,
        ),
        3 => (
            format!("Fais un tableau des distances entre {a_les} et {t_les}"),
            false,
        ),
        _ => (
            format!("Mesure les distances de chaque {a_sg} à {t_les}"),
            false,
        ),
    };
    let mut params = json!({
        "layer_id": start.id,
        "label_field": start.field("nom")?.name,
        "target_layer_id": target.id,
        "target_label_field": target.field("nom")?.name,
    });
    if let Some(k) = neighbors {
        body.push_str(&format!(
            ", en gardant les {k} {} les plus proches de chaque {a_sg}",
            t.noun.pl
        ));
        params["neighbors"] = json!(k);
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "analysis.distance_matrix", "params": params}),
    ]);
    Some(example("matrice_de_distances", b, rng, request, expected))
}

/// « Calcule la longueur de routes par commune » : `analysis.sum_line_lengths`, la couche de
/// polygones d'abord, celle des lignes ensuite ; l'unité seulement quand la phrase en donne une,
/// le champ de nom (recopié de l'inventaire) trois fois sur quatre.
pub(super) fn longueurs_par_zone(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let zkey = *rng.pick(&["communes", "quartiers"]);
    let labelled = rng.below(4) < 3;
    let require: &[&str] = if labelled { &["nom"] } else { &[] };
    let zones = b.add(rng, zkey, require, &[], &[]);
    let z = &zones.theme.noun;
    let l = pick_theme(rng, &b, |t| t.geom == Geom::Line && t.key != "reseau")?;
    let lines = b.add(rng, l.key, &[], &[], &[]);
    let pl = l.noun.pl;
    let de_pl = de_plural(pl);
    // L'unité : dite dans la phrase (km ou m), sinon absente du plan.
    let (mut body, q, unit) = match rng.below(6) {
        0 => (
            format!("Calcule la longueur {de_pl} par {}", z.sg),
            false,
            None,
        ),
        1 => (
            format!("Mesure le linéaire {de_pl} dans chaque {}", z.sg),
            false,
            None,
        ),
        2 => (
            format!("Combien de kilomètres {de_pl} compte chaque {}", z.sg),
            true,
            Some("km"),
        ),
        3 => (
            format!(
                "Pour chaque {}, additionne la longueur {de_pl}, en kilomètres",
                z.sg
            ),
            false,
            Some("km"),
        ),
        4 => (
            format!("Donne, en mètres, la longueur cumulée {de_pl} par {}", z.sg),
            false,
            Some("m"),
        ),
        _ => (
            format!("Dans chaque {}, quel est le linéaire {de_pl}", z.sg),
            true,
            None,
        ),
    };
    if labelled {
        body.push_str(&match rng.below(2) {
            0 => format!(", avec le nom de chaque {}", z.sg),
            _ => format!(", en affichant le nom des {}", z.pl),
        });
    }
    let request = finish(rng, &body, q, false);
    let mut params = json!({"layer_id": zones.id, "lines_layer_id": lines.id});
    if labelled {
        params["label_field"] = json!(zones.field("nom")?.name);
    }
    if let Some(u) = unit {
        params["unit"] = json!(u);
    }
    let expected = calls(vec![
        json!({"command": "analysis.sum_line_lengths", "params": params}),
    ]);
    Some(example("longueurs_par_zone", b, rng, request, expected))
}

/// Les façons de dire le mode d'un trajet de `network.shortest_path` : `walk` ou `car`, avec
/// les mots d'une isochrone et « par la route », qui dit la voiture sans la nommer.
pub(super) fn route_mode(rng: &mut Rng) -> (&'static str, &'static str) {
    if rng.chance(1, 2) {
        ("walk", *rng.pick(&["à pied", "en marchant", "à la marche"]))
    } else {
        (
            "car",
            *rng.pick(&["en voiture", "en auto", "en véhicule", "par la route"]),
        )
    }
}

/// Un point de la phrase : « 452 000 / 5 410 000 (UTM 31N) » sans « le point » devant une fois
/// sur deux quand la tournure le permet, sinon « le point ... ».
pub(super) fn bare_point(rng: &mut Rng, o: &Origin) -> String {
    match o.place.strip_prefix("le point ") {
        Some(rest) if !rest.starts_with("de ") && rng.chance(1, 2) => rest.to_string(),
        _ => o.place.clone(),
    }
}

/// « Trouve l'itinéraire le plus court en voiture entre 452 000 / 5 410 000 (UTM 31N) et
/// 458 500 / 5 404 000 (UTM 31N) » : `network.shortest_path` seul, sur la couche de routes de
/// l'inventaire, avec un mode fermé (`walk` ou `car`) et deux points portant leur code EPSG
/// (UTM 31N ou 32N, Lambert-93, WGS84). Jamais `geo.distance_azimuth` ni un chemin de moindre
/// coût du terrain : la phrase nomme un réseau, pas un relief. « Combien de temps faut-il en
/// voiture pour aller de A à B » est le même plan : la commande rend la durée du trajet avec sa
/// longueur (bogue 19), jamais un refus.
pub(super) fn plus_court_chemin(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let network = network(rng, &mut b);
    let (mode, words) = route_mode(rng);
    let (start, end) = if rng.chance(1, 2) {
        let zone = if rng.chance(1, 2) { 31 } else { 32 };
        (utm_origin_in(rng, zone)?, utm_origin_in(rng, zone)?)
    } else {
        (origin_point(rng)?, origin_point(rng)?)
    };
    if start.point == end.point {
        return None;
    }
    let (a, z) = (bare_point(rng, &start), bare_point(rng, &end));
    let via = if rng.chance(1, 3) {
        format!(" sur la couche « {} »", network.name)
    } else {
        String::new()
    };
    let (body, q) = match rng.below(10) {
        0 => (
            format!("Calcule le chemin le plus court {words} entre {a} et {z}{via}"),
            false,
        ),
        1 => (
            format!("Trouve l'itinéraire le plus court {words} de {a} à {z}{via}"),
            false,
        ),
        2 => (
            format!("Quel est le trajet le plus court {words} entre {a} et {z}{via}"),
            true,
        ),
        3 => (
            format!("Donne le plus court chemin {words} depuis {a} jusqu'à {z}{via}"),
            false,
        ),
        4 => (
            format!("Trace l'itinéraire le plus rapide {words} entre {a} et {z}{via}"),
            false,
        ),
        5 => (
            format!("Je veux aller {words} de {a} à {z}{via} par le chemin le plus court"),
            false,
        ),
        // La durée d'un trajet (bogue 19) : la commande la rend en secondes.
        6 => (
            format!("Combien de temps faut-il {words} pour aller de {a} à {z}{via}"),
            true,
        ),
        7 => (
            format!("En combien de temps relie-t-on {a} et {z} {words}{via}"),
            true,
        ),
        8 => (
            format!("Calcule la durée du trajet {words} entre {a} et {z}{via}"),
            false,
        ),
        _ => (
            format!("Cherche le trajet le plus court {words} entre {a} et {z}{via}"),
            false,
        ),
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![json!({"command": "network.shortest_path", "params": {
        "layer_id": network.id, "start": start.point, "end": end.point, "mode": mode}})]);
    Some(example("plus_court_chemin", b, rng, request, expected))
}

/// « Regroupe les zones du PLU de même destination » : `analysis.dissolve` sur un ou deux
/// champs texte de la couche, recopiés de l'inventaire.
pub(super) fn fusion_par_champ(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| {
        t.geom == Geom::Polygon && !text_fields(t).is_empty()
    })?;
    let mut others: Vec<&'static FieldDef> = text_fields(t);
    let first = *rng.pick(&others);
    others.retain(|f| f.role != first.role);
    let second = if !others.is_empty() && rng.chance(1, 4) {
        Some(*rng.pick(&others))
    } else {
        None
    };
    let mut require = vec![first.role];
    if let Some(s) = second {
        require.push(s.role);
    }
    let layer = b.add(rng, t.key, &require, &[], &[]);
    let say = |d: &FieldDef| {
        d.label
            .strip_prefix("de ")
            .or_else(|| d.label.strip_prefix("d'"))
            .unwrap_or(d.label)
            .to_string()
    };
    let (pl, sg) = (t.noun.pl, t.noun.sg);
    let what = match second {
        Some(s) => format!("{} et {}", say(first), say(s)),
        None => say(first),
    };
    let body = match rng.below(5) {
        0 => format!("Rassemble les {pl} ayant la même valeur dans le champ {what}"),
        1 => format!("Dissous la couche {} par {what}", layer.name),
        2 => format!("Fais une seule entité par {what} parmi les {pl}"),
        3 => format!("Agrège les {pl} qui ont la même valeur dans le champ {what}"),
        _ => format!("Réunis chaque {sg} de même {what} en une seule"),
    };
    let request = finish(rng, &body, false, false);
    let mut fields = vec![json!(layer.field(first.role)?.name)];
    if let Some(s) = second {
        fields.push(json!(layer.field(s.role)?.name));
    }
    let expected = calls(vec![json!({"command": "analysis.dissolve",
        "params": {"layer_id": layer.id, "fields": fields}})]);
    Some(example("fusion_par_champ", b, rng, request, expected))
}

// -- sept commandes sans famille (essai réel `base-22-1`, 2026-11-22) ---------

/// Un thème polygone dont aucun champ ne dit déjà la surface : sur lui, « plus de 2 ha » ne peut
/// viser que le champ que `analysis.area` ajoute, jamais un champ de la couche.
pub(super) fn without_area_field(t: &Theme) -> bool {
    t.fields.iter().all(|f| {
        !f.names.iter().any(|n| {
            let n = n.to_lowercase();
            n.contains("surf") || n.contains("superf") || n.contains("area") || n.contains("conten")
        })
    })
}

/// « Calcule la surface des parcelles en hectares » : `analysis.area` seul, avec une unité
/// fermée (`m2` ou `ha`) ; ou, une fois sur deux, suivi d'un filtre sur le champ qu'il ajoute
/// (`area_m2` ou `area_ha`, seuil dans la même unité), sur une couche sans champ de surface à elle.
pub(super) fn surface_des_entites(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let filtered = rng.chance(1, 2);
    let t = pick_theme(rng, &b, |t| {
        t.geom == Geom::Polygon && (!filtered || without_area_field(t))
    })?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let (pl, sg) = (t.noun.pl, t.noun.sg);
    let hectares = rng.chance(1, 2);
    let (unit, field) = if hectares {
        ("ha", "area_ha")
    } else {
        ("m2", "area_m2")
    };
    let first = json!({"command": "analysis.area", "params": {"layer_id": layer.id, "unit": unit}});
    if !filtered {
        let words = if hectares {
            *rng.pick(&["en hectares", "en ha"])
        } else {
            *rng.pick(&["en mètres carrés", "en m²"])
        };
        let (body, q) = match rng.below(6) {
            0 => (format!("Calcule la surface des {pl} {words}"), false),
            1 => (
                format!(
                    "Ajoute un champ de surface {words} à la couche « {} »",
                    layer.name
                ),
                false,
            ),
            2 => (format!("Mesure l'aire de chaque {sg} {words}"), false),
            3 => (format!("Quelle est la superficie des {pl} {words}"), true),
            4 => (format!("Je veux la surface {words} des {pl}"), false),
            _ => (format!("Donne-moi l'aire des {pl}, {words}"), false),
        };
        let request = finish(rng, &body, q, false);
        let expected = calls(vec![first]);
        return Some(example("surface_des_entites", b, rng, request, expected));
    }
    let n: u64 = if hectares {
        *rng.pick(&[2, 5, 10, 20, 50])
    } else {
        *rng.pick(&[500, 1000, 2000, 5000, 10000, 20000])
    };
    let shown = if n >= 1000 && rng.chance(1, 2) {
        thousands(n)
    } else {
        n.to_string()
    };
    let u = match (hectares, rng.chance(1, 2)) {
        (true, true) => "ha",
        (true, false) => "hectares",
        (false, true) => "m²",
        (false, false) => "mètres carrés",
    };
    let (op, size) = match rng.below(4) {
        0 => ("gt", format!("de plus de {shown} {u}")),
        1 => ("lt", format!("de moins de {shown} {u}")),
        2 => ("gte", format!("d'au moins {shown} {u}")),
        _ => ("lte", format!("d'au plus {shown} {u}")),
    };
    let np = format!("les {pl} {size}");
    let (body, q) = match rng.below(5) {
        0 => (
            format!("Ne garde que {np}, d'après leur surface calculée"),
            false,
        ),
        1 => (format!("Parmi les {pl}, lesquelles sont {size}"), true),
        2 => (
            format!("Calcule la surface des {pl} puis garde {np}"),
            false,
        ),
        3 => (format!("Sélectionne {np}"), false),
        _ => (format!("Je cherche {np}"), false),
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![first, select(&step(1), field, op, &n.to_string())]);
    Some(example("surface_des_entites", b, rng, request, expected))
}

/// « Compte les parcelles pour chaque section » : `analysis.statistics_by_category` sur un champ
/// texte de la couche, avec la somme d'un champ numérique de la même couche une fois sur trois.
pub(super) fn statistiques_par_categorie(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    // Une fois sur trois, la somme d'un champ numérique : le thème en porte alors un.
    let summed = rng.chance(1, 3);
    let t = pick_theme(rng, &b, |t| {
        vector(t) && !text_fields(t).is_empty() && (!summed || !number_fields(t).is_empty())
    })?;
    let cat = *rng.pick(&text_fields(t));
    let sum = if summed {
        Some(*rng.pick(&number_fields(t)))
    } else {
        None
    };
    let mut require = vec![cat.role];
    if let Some(s) = sum {
        require.push(s.role);
    }
    let layer = b.add(rng, t.key, &require, &[], &[]);
    let say = |d: &FieldDef| {
        d.label
            .strip_prefix("de ")
            .or_else(|| d.label.strip_prefix("d'"))
            .unwrap_or(d.label)
            .to_string()
    };
    let cat_name = layer.field(cat.role)?.name.clone();
    // Le champ désigné par son libellé (« type de zone ») ou, une fois sur trois, par son nom.
    let by = if rng.chance(1, 3) {
        format!("le champ {cat_name}")
    } else {
        say(cat)
    };
    let pl = t.noun.pl;
    let mut params = json!({"layer_id": layer.id, "category_field": cat_name});
    let (body, q) = match sum {
        None => match rng.below(6) {
            0 => (format!("Compte les {pl} selon {by}"), false),
            1 => (
                format!("Fais un décompte des {pl} pour chaque valeur de {by}"),
                false,
            ),
            2 => (
                format!("Répartis les {pl} par {by} et donne les effectifs"),
                false,
            ),
            3 => (
                format!("Quel est le nombre de {pl} pour chaque valeur de {by}"),
                true,
            ),
            4 => (
                format!("Fais-moi un tableau de statistiques des {pl} par {by}"),
                false,
            ),
            _ => (
                format!("Récapitule les {pl} par {by}, avec leur nombre"),
                false,
            ),
        },
        Some(s) => {
            let sum_name = layer.field(s.role)?.name.clone();
            params["sum_field"] = json!(sum_name);
            let what = if rng.chance(1, 3) {
                format!("le champ {sum_name}")
            } else {
                say(s)
            };
            match rng.below(5) {
                0 => (
                    format!("Additionne {what} des {pl} pour chaque valeur de {by}"),
                    false,
                ),
                1 => (format!("Donne le total de {what} des {pl} par {by}"), false),
                2 => (
                    format!("Calcule la somme de {what} pour les {pl}, par {by}"),
                    false,
                ),
                3 => (
                    format!("Quel est le total de {what} des {pl} pour chaque valeur de {by}"),
                    true,
                ),
                _ => (
                    format!("Fais le cumul de {what} des {pl}, groupé par {by}"),
                    false,
                ),
            }
        }
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "analysis.statistics_by_category", "params": params}),
    ]);
    Some(example(
        "statistiques_par_categorie",
        b,
        rng,
        request,
        expected,
    ))
}

/// Tournure explicite d'appartenance à une commune nommée : seule elle crée une étape. Une
/// commune citée seule (« à Orly », ajoutée par `finish`) reste un contexte, sans effet.
pub(super) fn belonging(rng: &mut Rng, noun: &Noun, commune: &str) -> String {
    let t = match rng.below(5) {
        0 | 1 => format!("qui appartiennent à la commune {}", de_place(commune)),
        2 => format!("{{situé}} sur le territoire {}", de_place(commune)),
        3 => format!("sur le territoire communal {}", de_place(commune)),
        _ => format!(
            "qui se trouvent sur le territoire de la commune {}",
            de_place(commune)
        ),
    };
    fill(&t, noun, "")
}

/// « Les écoles qui appartiennent à la commune de Thiais » : avec une couche de communes,
/// sélection de la commune par son nom, puis intersection ; sans elle, une question ; sans
/// nom de commune, une question aussi.
pub(super) fn appartenance_commune(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let roll = rng.below(10);
    let t = pick_theme(rng, &b, |t| {
        ordinary(t) && t.key != "communes" && t.key != "quartiers"
    })?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let commune = *rng.pick(COMMUNES);
    if roll < 6 {
        // La couche de communes est là, avec un champ de nom.
        let communes = b.add(rng, "communes", &["nom"], &[], &[]);
        let name = communes.field("nom")?.name.clone();
        let np = format!("les {} {}", t.noun.pl, belonging(rng, &t.noun, commune));
        let mut steps = vec![
            select(&communes.id, &name, "eq", commune),
            intersect(&target.id, &step(1)),
        ];
        let with_pdf = rng.chance(1, 5);
        let (mut head, q) = open_find(rng, &t.noun, &np, !with_pdf);
        if with_pdf {
            let draft = Draft {
                b: Builder::new(),
                noun: &t.noun,
                np: np.clone(),
                calls: Vec::new(),
            };
            let (clause, title) = pdf_clause(rng, &draft);
            head.push_str(&clause);
            steps.push(pdf(&title));
        }
        let request = finish(rng, &head, q, false);
        return Some(example(
            "appartenance_commune",
            b,
            rng,
            request,
            calls(steps),
        ));
    }
    if roll < 9 {
        // Aucune couche de communes : rien ne dit où passe la limite.
        b.exclude("communes");
        let np = format!("les {} {}", t.noun.pl, belonging(rng, &t.noun, commune));
        let (head, q) = open_find(rng, &t.noun, &np, true);
        let request = finish(rng, &head, q, false);
        let expected = question(missing_layer_question(rng, theme("communes").of_none));
        return Some(example("appartenance_commune", b, rng, request, expected));
    }
    // La couche est là, mais la demande ne dit pas quelle commune.
    let communes = b.add(rng, "communes", &["nom"], &[], &[]);
    let words = match rng.below(3) {
        0 => "qui appartiennent à la commune",
        1 => "{situé} sur le territoire communal",
        _ => "qui se trouvent sur le territoire de la commune",
    };
    let np = format!("les {} {}", t.noun.pl, fill(words, &t.noun, ""));
    let (head, q) = open_find(rng, &t.noun, &np, true);
    let request = finish(rng, &head, q, false);
    let expected = question(match rng.below(2) {
        0 => format!(
            "Quelle commune faut-il retenir, sous le nom qu'elle porte dans la couche « {} » ?",
            communes.name
        ),
        _ => "Quelle commune faut-il retenir ?".to_string(),
    });
    Some(example("appartenance_commune", b, rng, request, expected))
}

// -- isochrone sans coordonnées --------------------------------------------

/// Met en minuscule la première lettre.
pub(super) fn uncap(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Une seule opération demandée ; une autre couche est citée pour le contexte, sans étape.
pub(super) fn etape_unique(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (op, step_call) = match rng.below(3) {
        0 => {
            let t = pick_theme(rng, &b, vector)?;
            let layer = b.add(rng, t.key, &[], &[], &[]);
            let d = dist(rng);
            (
                tampon_head(rng, &d, &t.noun.des()),
                buffer(&layer.id, &d, false),
            )
        }
        1 => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
            let def = *rng.pick(&text_fields(t));
            let layer = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = layer.field(def.role)?;
            let val = *rng.pick(&field.values);
            let np = qualified(rng, &t.noun, def, val, Det::Les);
            let head = rng.pick(KEEP).replace("{np}", &np);
            (head, select(&layer.id, &field.name, "eq", val.v))
        }
        _ => {
            let t = pick_theme(rng, &b, vector)?;
            let layer = b.add(rng, t.key, &[], &[], &[]);
            (
                format!("Décris la couche « {} »", layer.name),
                json!({"command": "layer.describe", "params": {"layer_id": layer.id}}),
            )
        }
    };
    let o = pick_theme(rng, &b, ordinary)?;
    b.add(rng, o.key, &[], &[], &[]);
    let other = o.noun.pl;
    let body = match rng.below(6) {
        0 => format!("{op}, je m'occuperai des {other} plus tard"),
        1 => format!("Pour mon étude sur les {other}, {}", uncap(&op)),
        2 => format!("Avant de regarder les {other}, {}", uncap(&op)),
        3 => format!("{op} ; ne touche pas aux {other} pour l'instant"),
        4 => format!("{op}, sans t'occuper des {other}"),
        _ => format!(
            "Pour commencer, {} ; on verra les {other} après",
            uncap(&op)
        ),
    };
    let request = finish(rng, &body, false, false);
    Some(example(
        "etape_unique",
        b,
        rng,
        request,
        calls(vec![step_call]),
    ))
}

// -- première séance continue (5.54, lot 2) --------------------------------------------------
//
// Les leçons de la remesure du 2026-11-11 (« Seuils au niveau du modèle installé »,
// `docs/entrainement-du-modele.md`), une famille par leçon, que la séance cible seule
// (`FIRST_SESSION_FAMILIES`) : le format gardé avec l'échelle, le refus des fonctions absentes du
// registre, les options écrites, le point en Lambert-93 donné à `geo.*` ou à `coord.convert`, et
// le nord écrit avant l'est. Une option n'est au plan que si la phrase l'écrit, et toute option
// écrite y est.
