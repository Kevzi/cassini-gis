//! Familles sur les rasters : statistiques par zone, courbes de niveau, reclassement.

use super::*;

/// Statistique d'un raster demandée, adjectif au féminin (« l'altitude moyenne »). La commande rend
/// toujours la moyenne, le minimum et le maximum de chaque zone (`raster.zonal_statistics`) : la
/// phrase en demande une, deux ou les trois, le plan est le même. Aucune médiane, que la commande
/// ne calcule pas.
pub(super) const RASTER_STATS: &[&str] = &["moyenne", "maximale", "minimale"];

/// « de chaque commune », « par commune », « pour chaque commune », « dans chaque commune ».
pub(super) fn per_zone(rng: &mut Rng, z: &Noun) -> String {
    match rng.below(4) {
        0 => format!("par {}", z.sg),
        1 => format!("pour chaque {}", z.sg),
        2 => format!("dans chaque {}", z.sg),
        _ => format!("de chaque {}", z.sg),
    }
}

/// Ticket 12 (epic 10) : moyenne, minimum et maximum d'un raster par polygone,
/// `raster.zonal_statistics`. Remplace `refus_stats_raster` (après 5.49), dont les demandes
/// (S15, S23 de `plan_reel`) sont désormais des plans. Le raster est un `RasterPath` : le
/// `source` du MNT recopié de l'inventaire pour une altitude, `step:1` pour la pente, calculée par
/// `terrain.slope` à l'étape d'avant, son unité (`degrees` ou `percent`) écrite dans la demande et
/// redite par `unit` (« ° » ou « % »). Les zones sont les communes ou les quartiers ; leur champ
/// de nom se recopie de l'inventaire quand la demande l'affiche. Jamais « Donne-moi l'altitude … »
/// ni « Calcule la pente … puis sa moyenne par … » ni « moyenne et maximale » : les tournures
/// de S15 et S23, mesurées à part.
pub(super) fn statistiques_raster_par_zone(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let zkey = *rng.pick(&["communes", "quartiers"]);
    // Trois fois sur quatre, comme `decompte_par_zone` : le champ de nom se recopie de
    // l'inventaire, à côté de ses leurres.
    let labelled = rng.below(4) < 3;
    let require: &[&str] = if labelled { &["nom"] } else { &[] };
    if labelled && rng.chance(1, 2) {
        b.wide_next();
    }
    let zones = b.add(rng, zkey, require, &[], &[]);
    let z = &zones.theme.noun;
    let stat = *rng.pick(RASTER_STATS);
    let per = per_zone(rng, z);
    let of = dem_words(rng, &dem);
    // La pente écrite (unité de `terrain.slope`), pour les branches qui la demandent.
    let (slope_unit_value, unit_text) = slope_unit(rng);
    let mut slope = false;
    let mut refused = false;
    let (mut body, q) = match rng.below(13) {
        // Une statistique d'altitude, une proposition : la forme dominante.
        0 => (format!("Calcule l'altitude {stat} {per}"), false),
        1 => (format!("Quelle est l'altitude {stat} {per}"), true),
        2 => match rng.below(3) {
            0 => (format!("Donne l'altitude {stat} {per}"), false),
            1 => (format!("Altitude {stat} {per}"), false),
            _ => (format!("Je voudrais l'altitude {stat} {per}"), false),
        },
        3 => match rng.below(3) {
            0 => (format!("Fais les statistiques du MNT {per}"), false),
            1 => (format!("Statistiques d'altitude {per}"), false),
            _ => (
                format!("Donne l'altitude {stat} du terrain dans {}", z.les()),
                false,
            ),
        },
        // Deux statistiques à la fois ; jamais « moyenne et maximale » (S15).
        4 | 5 => {
            let (a, c) = *rng.pick(&[
                ("minimale", "maximale"),
                ("moyenne", "minimale"),
                ("maximale", "minimale"),
            ]);
            match rng.below(5) {
                0 => (format!("Calcule l'altitude {a} et {c} {per}"), false),
                1 => (format!("Quelles sont les altitudes {a} et {c} {per}"), true),
                2 => (format!("Altitude {a} et {c} {per}"), false),
                3 => (
                    format!("Je veux l'altitude {a} et l'altitude {c} {per}"),
                    false,
                ),
                _ => (
                    format!("Donne l'altitude {a} et {c} de chaque {}", z.sg),
                    false,
                ),
            }
        }
        // L'altitude, le MNT dit autrement.
        6 => match rng.below(3) {
            0 => (
                format!("Calcule l'altitude {stat} {per} à partir {of}"),
                false,
            ),
            1 => (
                format!("Peux-tu me donner l'altitude {stat} {of} {per}"),
                true,
            ),
            _ => (format!("Quelle est l'altitude {stat} {of} {per}"), true),
        },
        // La pente d'un trait : `terrain.slope` puis la statistique de la pente (`step:1`).
        7 | 8 => {
            slope = true;
            match rng.below(3) {
                0 => (format!("Calcule la pente {stat} {per} {unit_text}"), false),
                1 => (
                    format!("Quelle est la pente {stat} {per} {unit_text}"),
                    true,
                ),
                _ => (format!("Pente {stat} {per} {unit_text}"), false),
            }
        }
        // La pente, puis sa statistique, dites en deux temps (jamais « Calcule la pente … puis sa
        // moyenne par … », la phrase S23).
        9 | 10 => {
            slope = true;
            match rng.below(3) {
                0 => (
                    format!(
                        "Fais la carte des pentes {unit_text}, puis donne la pente {stat} de chaque {}",
                        z.sg
                    ),
                    false,
                ),
                1 => (
                    format!(
                        "Calcule la pente du MNT {unit_text} et sa valeur {stat} par {}",
                        z.sg
                    ),
                    false,
                ),
                _ => (
                    format!(
                        "Pour chaque {}, donne la pente {stat} du MNT {unit_text}",
                        z.sg
                    ),
                    false,
                ),
            }
        }
        11 => (
            format!("Quelle est l'altitude minimale, maximale et moyenne {per}"),
            true,
        ),
        // La forme de S24 : un champ de vision depuis un point écrit, puis sa moyenne par zone.
        // Refus entier : le raster de visibilité n'a pas d'unité (`NO_VISIBILITY_STATS`).
        _ => {
            refused = true;
            let o = lambert_origin(rng);
            let p = if rng.chance(1, 3) {
                let x = o.point["x"].as_u64().unwrap();
                let y = o.point["y"].as_u64().unwrap();
                let (xs, ys) = if rng.chance(1, 2) {
                    (thousands(x), thousands(y))
                } else {
                    (x.to_string(), y.to_string())
                };
                let crs = *rng.pick(&["Lambert-93", "Lambert 93", "EPSG:2154"]);
                format!("le point {xs} / {ys} ({crs})")
            } else {
                o.place
            };
            let mut body = format!("Calcule le champ de vision depuis {p}");
            if rng.chance(2, 3) {
                body.push_str(&eye_clause(rng).1);
            }
            if rng.chance(2, 3) {
                body.push_str(&radius_clause(rng).1);
            }
            body.push_str(&match rng.below(3) {
                0 => format!(", puis la part visible de chaque {}", z.sg),
                1 => format!(", puis sa valeur {stat} par {}", z.sg),
                _ => format!(", puis calcule la valeur {stat} pour chaque {}", z.sg),
            });
            (body, false)
        }
    };
    if labelled && !refused {
        body.push_str(&match rng.below(2) {
            0 => format!(", en affichant le nom de chaque {}", z.sg),
            _ => format!(", avec le nom des {}", z.pl),
        });
    }
    let request = finish(rng, &body, q, false);
    if refused {
        return Some(example(
            "statistiques_raster_par_zone",
            b,
            rng,
            request,
            refusal(NO_VISIBILITY_STATS),
        ));
    }
    let mut params = json!({"raster": dem.source, "layer_id": zones.id});
    if labelled {
        params["label_field"] = json!(zones.field("nom")?.name);
    }
    let mut steps = Vec::new();
    if slope {
        steps.push(json!({"command": "terrain.slope",
            "params": {"dem": dem.source, "unit": slope_unit_value}}));
        params["raster"] = json!("step:1");
        params["unit"] = json!(if slope_unit_value == "degrees" {
            "°"
        } else {
            "%"
        });
    }
    steps.push(json!({"command": "raster.zonal_statistics", "params": params}));
    Some(example(
        "statistiques_raster_par_zone",
        b,
        rng,
        request,
        calls(steps),
    ))
}

/// Équidistances des courbes de niveau demandées, en mètres.
pub(super) const CONTOUR_INTERVALS: &[u64] = &[1, 2, 5, 10, 20, 25, 50, 100];

/// Ticket 26 (epic 10) : courbes de niveau d'un MNT, `raster.contour`. Le MNT se désigne par son
/// `source`, recopié de l'inventaire ; l'équidistance est toujours écrite dans la demande, en mètres
/// (ou en kilomètres pour une équidistance très large). Aucune demande sans équidistance : la valeur
/// ne se devine pas.
pub(super) fn courbes_de_niveau(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let of = dem_words(rng, &dem);
    let n = *rng.pick(CONTOUR_INTERVALS);
    let (interval, text) = if n == 100 && rng.chance(1, 2) {
        (
            json!({"value": 0.1, "unit": "km"}),
            (*rng.pick(&["0,1 km", "0.1 km"])).to_string(),
        )
    } else {
        let text = match rng.below(3) {
            0 => format!("{n} m"),
            1 => format!("{n} mètres"),
            _ => format!("{n}m"),
        };
        (json!({"value": n, "unit": "m"}), text)
    };
    let (body, q) = match rng.below(9) {
        0 => (
            format!("Génère les courbes de niveau {of} tous les {text}"),
            false,
        ),
        1 => (
            format!("Dessine les isolignes d'altitude {of} avec une équidistance de {text}"),
            false,
        ),
        2 => (
            format!("Fais les lignes de niveau {of}, une tous les {text}"),
            false,
        ),
        3 => (
            format!("Extrais les courbes de niveau {of} à {text} d'intervalle"),
            false,
        ),
        4 => (
            format!("Produis des courbes d'altitude à partir {of} tous les {text}"),
            false,
        ),
        5 => (format!("Trace les courbes de niveau {of} à {text}"), false),
        6 => (
            format!("Courbes de niveau {of}, équidistance {text}"),
            false,
        ),
        7 => (
            format!("Peux-tu tracer les courbes de niveau {of} tous les {text}"),
            true,
        ),
        _ => (
            format!("Ajoute les courbes de niveau {of} avec un pas de {text}"),
            false,
        ),
    };
    let request = finish(rng, &body, q, false);
    let step = json!({"command": "raster.contour",
        "params": {"raster": dem.source, "interval": interval}});
    Some(example(
        "courbes_de_niveau",
        b,
        rng,
        request,
        calls(vec![step]),
    ))
}

/// Ticket 37 (epic 10) : polygonisation d'un raster, `raster.polygonize`. Trois formes : un raster
/// désigné par sa `source` (la bande 1 par défaut, jamais écrite) ; une bande écrite (« bande 2 »),
/// recopiée dans `band` ; un raster que la demande vient de classer (`raster.reclassify`, puis
/// `step:1`). Un raster nommé absent de l'inventaire : la question du raster, jamais un plan.
pub(super) fn vectorisation_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    raster_distractors(rng, &mut b);
    let key = *rng.pick(&RAW_RASTERS);
    let raster = if rng.chance(1, 8) {
        b.exclude(key);
        None
    } else {
        Some(b.add_raster(rng, key, 2154))
    };
    let s = raster_words(rng, key, raster.as_ref());
    let kind = rng.below(5);
    let (body, q, band, classes) = match kind {
        0 | 1 => {
            let (body, q) = match rng.below(6) {
                0 => (format!("Transforme {s} en polygones"), false),
                1 => (format!("Vectorise {s}"), false),
                2 => (format!("Convertis {s} en couche de polygones"), false),
                3 => (
                    format!("Polygonise {s}, un polygone par zone de même valeur"),
                    false,
                ),
                4 => (format!("Peux-tu transformer {s} en polygones"), true),
                _ => (format!("Fais des polygones à partir {}", s_de(&s)), false),
            };
            (body, q, None, None)
        }
        2 => {
            let n = rng.range(2, 4);
            let body = match rng.below(3) {
                0 => format!("Transforme la bande {n} de {s} en polygones"),
                1 => format!("Vectorise la bande {n} de {s}"),
                _ => format!("Polygonise {s}, bande {n}"),
            };
            (body, false, Some(n), None)
        }
        _ => {
            let noise = key == "bruit";
            let values: &[u64] = if noise {
                &[45, 50, 55, 60, 65, 70, 75]
            } else {
                &[50, 100, 150, 200, 300, 500, 1000]
            };
            let n = *rng.pick(values);
            let t = if noise {
                format!("{n} dB")
            } else {
                format!("{} m", thousands(n))
            };
            let body = match rng.below(3) {
                0 => format!("Classe {s} en deux catégories : moins de {t} et plus de {t}, puis transforme le résultat en polygones"),
                1 => format!("Reclasse {s} en deux classes, sous {t} et au-dessus de {t}, et vectorise-les"),
                _ => format!("Découpe {s} en deux classes : moins de {t}, plus de {t}, puis polygonise le raster obtenu"),
            };
            let classes = json!([{"max": n, "value": 1}, {"min": n, "value": 2}]);
            (body, false, None, Some(classes))
        }
    };
    let request = finish(rng, &body, q, false);
    let expected = match &raster {
        Some(r) => {
            let mut steps = Vec::new();
            let mut params = serde_json::Map::new();
            match classes {
                Some(classes) => {
                    steps.push(json!({"command": "raster.reclassify",
                        "params": {"raster": r.source, "classes": classes}}));
                    params.insert("raster".into(), json!("step:1"));
                }
                None => {
                    params.insert("raster".into(), json!(r.source));
                }
            }
            if let Some(band) = band {
                params.insert("band".into(), json!(band));
            }
            steps.push(json!({"command": "raster.polygonize", "params": params}));
            calls(steps)
        }
        None => question(missing_raster_question(rng, key)),
    };
    Some(example("vectorisation_raster", b, rng, request, expected))
}

/// Ticket 38 (epic 10) : alignement d'un raster sur la grille du MNT, `raster.align`. Les deux
/// rasters se désignent par leur `source`, recopiée de l'inventaire (le raster à aligner, puis le MNT
/// pour `reference`). `resampling` n'est posé que si la demande écrit la méthode (« bilinéaire »,
/// « au plus proche voisin ») ; sinon le défaut du noyau s'applique. Un raster nommé absent de
/// l'inventaire : la question du raster, jamais un plan.
pub(super) fn alignement_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let dem = b.add_dem(rng, 2154);
    let key = *rng.pick(&RAW_RASTERS);
    let raster = if rng.chance(1, 8) {
        b.exclude(key);
        None
    } else {
        Some(b.add_raster(rng, key, 2154))
    };
    let s = raster_words(rng, key, raster.as_ref());
    let of = dem_words(rng, &dem);
    let on = match rng.below(4) {
        0 => "le MNT".to_string(),
        1 => "le modèle numérique de terrain".to_string(),
        2 => format!("la couche « {} »", dem.name),
        _ => "le terrain".to_string(),
    };
    let (body, q) = match rng.below(5) {
        0 => (format!("Aligne {s} sur la grille {of}"), false),
        1 => (format!("Mets {s} sur la même grille {of}"), false),
        2 => (format!("Rééchantillonne {s} sur la grille {of}"), false),
        3 => (format!("Peux-tu aligner {s} sur {on}"), true),
        _ => (
            format!("Aligne {s} sur {on}, pour pouvoir les combiner"),
            false,
        ),
    };
    let method = match rng.below(4) {
        0 => Some((
            "bilinear",
            *rng.pick(&[", par interpolation bilinéaire", ", en bilinéaire"]),
        )),
        1 => Some((
            "nearest",
            *rng.pick(&[", au plus proche voisin", ", sans interpoler"]),
        )),
        _ => None,
    };
    let body = match method {
        Some((_, text)) => format!("{body}{text}"),
        None => body,
    };
    let request = finish(rng, &body, q, false);
    let expected = match &raster {
        Some(r) => {
            let mut params = serde_json::Map::new();
            params.insert("raster".into(), json!(r.source));
            params.insert("reference".into(), json!(dem.source));
            if let Some((name, _)) = method {
                params.insert("resampling".into(), json!(name));
            }
            calls(vec![json!({"command": "raster.align", "params": params})])
        }
        None => question(missing_raster_question(rng, key)),
    };
    Some(example("alignement_raster", b, rng, request, expected))
}

/// Les sujets d'un raster noté ou brut, article compris : « l'accessibilité », « le bruit ».
pub(super) fn raster_subjects(key: &str) -> &'static [&'static str] {
    match key {
        "accessibilite" => &["l'accessibilité", "la note d'accessibilité"],
        "ensoleillement" => &["l'ensoleillement", "la note d'ensoleillement"],
        "proximite_services" => &["la proximité des services", "l'accès aux services"],
        "calme" => &["le calme", "la note de calme"],
        "distance_routes" => &["la distance aux routes", "l'éloignement des routes"],
        "bruit" => &["le bruit", "le niveau de bruit", "le niveau sonore"],
        _ => panic!("raster sans sujet : {key}"),
    }
}

/// Un raster désigné par son sujet, ou une fois sur quatre par le nom de sa couche (quand elle
/// est dans l'inventaire).
pub(super) fn raster_words(rng: &mut Rng, key: &str, layer: Option<&Layer>) -> String {
    match layer {
        Some(l) if rng.chance(1, 4) => format!("la couche « {} »", l.name),
        _ => pick_str(rng, raster_subjects(key)).to_string(),
    }
}

/// Les mots d'un masque d'exclusion, article compris.
pub(super) fn mask_words(rng: &mut Rng, key: &str) -> &'static str {
    match key {
        "masque_inondable" => pick_str(
            rng,
            &[
                "les zones inondables",
                "les secteurs inondables",
                "les zones à risque d'inondation",
            ],
        ),
        "masque_protege" => pick_str(
            rng,
            &[
                "les espaces protégés",
                "les espaces naturels protégés",
                "les secteurs protégés",
            ],
        ),
        _ => panic!("masque sans mots : {key}"),
    }
}

/// La question d'un raster nommé par la demande et absent de l'inventaire : l'ouvrir ou le
/// nommer, jamais un plan.
pub(super) fn missing_raster_question(rng: &mut Rng, key: &str) -> String {
    let of_none = theme(key).of_none;
    match rng.below(3) {
        0 => format!(
            "Aucun raster {of_none} n'est ouvert dans le projet : quel fichier faut-il ouvrir ?"
        ),
        1 => format!(
            "Le projet ne contient pas de raster {of_none}. Peux-tu l'ouvrir ou me dire lequel prendre ?"
        ),
        _ => missing_layer_question(rng, of_none),
    }
}

/// Le MNT ou le raster de coût, parfois, en distraction : ni l'un ni l'autre n'est un critère.
pub(super) fn raster_distractors(rng: &mut Rng, b: &mut Builder) {
    if rng.chance(1, 4) {
        b.add(rng, "mnt", &[], &[], &[]);
    }
    if rng.chance(1, 6) {
        b.add(rng, "cout", &[], &[], &[]);
    }
}

/// « Combine l'accessibilité (poids 2) et le calme (poids 1), en excluant les zones
/// inondables » : `raster.weighted_overlay`, deux à quatre critères notés dans l'ordre écrit,
/// leurs poids recopiés quand ils sont écrits (une fois sur deux), sinon tous à 1 ; zéro à
/// deux masques écrits, dans l'ordre écrit. Un critère nommé absent de l'inventaire : la
/// question du raster.
pub(super) fn superposition_ponderee(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    raster_distractors(rng, &mut b);
    let n = rng.range(2, 4) as usize;
    let mut keys = CRITERIA.to_vec();
    rng.shuffle(&mut keys);
    keys.truncate(n);
    let absent = rng.chance(1, 8).then(|| rng.below(n));
    let mut subjects = Vec::with_capacity(n);
    let mut sources = Vec::with_capacity(n);
    for (i, key) in keys.iter().enumerate() {
        if absent == Some(i) {
            b.exclude(key);
            subjects.push(raster_words(rng, key, None));
            sources.push(String::new());
        } else {
            let layer = b.add_raster(rng, key, 2154);
            subjects.push(raster_words(rng, key, Some(&layer)));
            sources.push(layer.source);
        }
    }
    let mut masks = MASKS.to_vec();
    rng.shuffle(&mut masks);
    masks.truncate(rng.below(3));
    let mut mask_sources = Vec::with_capacity(masks.len());
    let mut mask_texts = Vec::with_capacity(masks.len());
    for key in &masks {
        mask_sources.push(b.add_raster(rng, key, 2154).source);
        mask_texts.push(mask_words(rng, key).to_string());
    }
    // Poids écrits une fois sur deux : dans la liste, après elle, ou « compte double ».
    let mut weights = vec![1u64; n];
    let (list, tail) = if rng.chance(1, 2) {
        match rng.below(4) {
            0 | 1 => {
                let inline = rng.chance(1, 2);
                let items: Vec<String> = subjects
                    .iter()
                    .zip(weights.iter_mut())
                    .map(|(s, w)| {
                        *w = rng.range(1, 5);
                        if inline {
                            format!("{s} (poids {w})")
                        } else {
                            format!("{s} avec un poids de {w}")
                        }
                    })
                    .collect();
                (enumerate(&items), String::new())
            }
            2 => {
                let parts: Vec<String> = subjects
                    .iter()
                    .zip(weights.iter_mut())
                    .enumerate()
                    .map(|(i, (s, w))| {
                        *w = rng.range(1, 5);
                        if i == 0 {
                            format!("avec un poids de {w} pour {s}")
                        } else {
                            format!("de {w} pour {s}")
                        }
                    })
                    .collect();
                (enumerate(&subjects), format!(", {}", enumerate(&parts)))
            }
            _ => {
                let d = rng.below(n);
                weights[d] = 2;
                let tail = if rng.chance(1, 2) {
                    format!(", {} comptant double", subjects[d])
                } else {
                    format!(", en comptant double {}", subjects[d])
                };
                (enumerate(&subjects), tail)
            }
        }
    } else {
        let tail = pick_str(
            rng,
            &[
                "",
                "",
                " à poids égaux",
                " avec le même poids pour chacun",
                ", tous au même poids",
            ],
        );
        (enumerate(&subjects), tail.to_string())
    };
    let excl = if mask_texts.is_empty() {
        String::new()
    } else {
        let m = enumerate(&mask_texts);
        match rng.below(4) {
            0 => format!(", en excluant {m}"),
            1 => {
                let bare: Vec<String> = mask_texts
                    .iter()
                    .map(|t| t.strip_prefix("les ").unwrap_or(t).to_string())
                    .collect();
                format!(", hors {}", enumerate(&bare))
            }
            2 => format!(" en écartant {m}"),
            _ => format!(", sans {m}"),
        }
    };
    let (body, q) = match rng.below(6) {
        0 => (format!("Combine {list}{tail}{excl}"), false),
        1 => (format!("Superpose {list}{tail}{excl}"), false),
        2 => (
            format!("Fais une superposition pondérée des critères suivants : {list}{tail}{excl}"),
            false,
        ),
        3 => (
            format!("Calcule un score d'aptitude en combinant {list}{tail}{excl}"),
            false,
        ),
        4 => (
            format!("Croise {list} dans une analyse multicritère{tail}{excl}"),
            false,
        ),
        _ => (
            format!("Quelles zones ressortent quand on combine {list}{tail}{excl}"),
            true,
        ),
    };
    let request = finish(rng, &body, q, false);
    let expected = match absent {
        Some(i) => question(missing_raster_question(rng, keys[i])),
        None => {
            let criteria: Vec<Value> = sources
                .iter()
                .zip(&weights)
                .map(|(s, w)| json!({"raster": s, "weight": w}))
                .collect();
            let mut params = json!({"criteria": criteria});
            if !mask_sources.is_empty() {
                params["exclusions"] = json!(mask_sources);
            }
            calls(vec![
                json!({"command": "raster.weighted_overlay", "params": params}),
            ])
        }
    };
    Some(example("superposition_ponderee", b, rng, request, expected))
}

/// « Classe la distance aux routes en moins de 100 m, de 100 à 500 m et plus de 500 m » :
/// `raster.reclassify` sur la `source` d'un raster brut (distance aux routes, bruit), sans
/// étape de terrain. Seuil unique (`{min}` ou `{max}`, valeur 1) ou deux à trois classes à
/// bornes contiguës, valeurs 1, 2, 3 dans l'ordre sauf si elles sont écrites (une fois sur
/// trois). Un raster nommé absent de l'inventaire : la question du raster.
pub(super) fn reclassement_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    raster_distractors(rng, &mut b);
    let key = *rng.pick(&RAW_RASTERS);
    let raster = if rng.chance(1, 8) {
        b.exclude(key);
        None
    } else {
        Some(b.add_raster(rng, key, 2154))
    };
    let s = raster_words(rng, key, raster.as_ref());
    let noise = key == "bruit";
    let values: &[u64] = if noise {
        &[45, 50, 55, 60, 65, 70, 75]
    } else {
        &[50, 100, 150, 200, 300, 500, 1000]
    };
    let u = |n: u64| {
        if noise {
            format!("{n} dB")
        } else {
            format!("{} m", thousands(n))
        }
    };
    let (body, q, classes) = match rng.below(3) {
        0 => {
            let n = *rng.pick(values);
            let t = u(n);
            let (body, q) = match rng.below(4) {
                0 => (format!("Montre les zones où {s} dépasse {t}"), false),
                1 => (
                    format!("Garde seulement les cellules où {s} est au-dessus de {t}"),
                    false,
                ),
                2 => (
                    format!("Repère les secteurs où {s} fait plus de {t}"),
                    false,
                ),
                _ => (format!("Où est-ce que {s} dépasse {t}"), true),
            };
            (body, q, json!([{"min": n, "value": 1}]))
        }
        1 => {
            let n = *rng.pick(values);
            let t = u(n);
            let (body, q) = match rng.below(4) {
                0 => (format!("Montre les zones où {s} reste sous {t}"), false),
                1 => (
                    format!("Garde seulement les cellules où {s} est en dessous de {t}"),
                    false,
                ),
                2 => (
                    format!("Sélectionne les secteurs où {s} fait moins de {t}"),
                    false,
                ),
                _ => (format!("Où est-ce que {s} reste sous {t}"), true),
            };
            (body, q, json!([{"max": n, "value": 1}]))
        }
        _ => {
            let i = rng.below(values.len() - 1);
            let a = values[i];
            let three = rng.chance(1, 2);
            let k = if three { 3 } else { 2 };
            // Valeurs écrites une fois sur trois ; sinon 1, 2, 3 dans l'ordre des classes.
            let written: Option<Vec<u64>> = rng.chance(1, 3).then(|| match rng.below(3) {
                0 => (1..=k).rev().collect(),
                1 => (1..=k).map(|v| v * 10).collect(),
                _ => (1..=k).rev().map(|v| v * 10).collect(),
            });
            let vals = written.clone().unwrap_or_else(|| (1..=k).collect());
            let (body, classes) = if three {
                let c = values[rng.range((i + 1) as u64, (values.len() - 1) as u64) as usize];
                let (ta, tc) = (u(a), u(c));
                let body = match rng.below(3) {
                    0 => format!("Classe {s} en moins de {ta}, de {a} à {tc} et plus de {tc}"),
                    1 => format!(
                        "Reclasse {s} en trois classes : sous {ta}, entre {ta} et {tc}, au-delà de {tc}"
                    ),
                    _ => format!(
                        "Découpe {s} en trois catégories : moins de {ta}, {ta} à {tc}, plus de {tc}"
                    ),
                };
                (
                    body,
                    json!([{"max": a, "value": vals[0]}, {"min": a, "max": c, "value": vals[1]},
                        {"min": c, "value": vals[2]}]),
                )
            } else {
                let ta = u(a);
                let body = match rng.below(3) {
                    0 => format!("Classe {s} en deux catégories : moins de {ta} et plus de {ta}"),
                    1 => format!("Reclasse {s} en deux classes, sous {ta} et au-dessus de {ta}"),
                    _ => format!("Découpe {s} en deux classes : moins de {ta}, plus de {ta}"),
                };
                (
                    body,
                    json!([{"max": a, "value": vals[0]}, {"min": a, "value": vals[1]}]),
                )
            };
            let body = match written {
                Some(w) => {
                    let w: Vec<String> = w.iter().map(u64::to_string).collect();
                    let w = enumerate(&w);
                    match rng.below(2) {
                        0 => format!("{body}, notées {w}"),
                        _ => format!("{body}, avec les valeurs {w}"),
                    }
                }
                None => body,
            };
            (body, false, classes)
        }
    };
    let request = finish(rng, &body, q, false);
    let expected = match &raster {
        Some(r) => calls(vec![json!({"command": "raster.reclassify",
            "params": {"raster": r.source, "classes": classes}})]),
        None => question(missing_raster_question(rng, key)),
    };
    Some(example("reclassement_raster", b, rng, request, expected))
}

// -- géométrie (11.12, lot 1) ------------------------------------------------
//
// Règle du catalogue : entre WGS84, UTM et MGRS, `coord.convert` ; dès qu'un autre système
// est en jeu (Lambert-93, ou le système d'un MNT), `data.transform_point`. Une conversion ou
// une reprojection est toujours une étape visible du plan, jamais insérée en silence.
