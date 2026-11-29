//! Familles d'export PDF, de carroyage, de styles et de mise en page.

use super::*;

/// Proposition qui demande le PDF, et le titre attendu (donné par l'utilisateur ou déduit).
pub(super) fn pdf_clause(rng: &mut Rng, d: &Draft) -> (String, String) {
    if rng.chance(1, 3) {
        let title = (*rng.pick(USER_TITLES)).to_string();
        let clause = match rng.below(3) {
            0 => format!(" et exporte la carte en PDF avec le titre « {title} »"),
            1 => format!(", puis sors un PDF intitulé « {title} »"),
            _ => format!(" et fais une carte PDF titrée « {title} »"),
        };
        return (clause, title);
    }
    let clause = *rng.pick(&[
        " et sors-moi la carte en PDF",
        ", puis exporte la carte en PDF",
        " et fais-en une carte en PDF",
        ", puis sors le résultat en PDF",
        " et exporte la carte au format PDF",
        ", puis produis un PDF de la carte",
        " et mets-moi ça dans un PDF",
    ]);
    (clause.to_string(), d.title())
}

/// Dénominateurs d'échelle courants (ticket 5.38).
pub(super) const SCALES: [u64; 12] = [
    1000, 2000, 2500, 5000, 10000, 15000, 20000, 25000, 50000, 100000, 200000, 250000,
];

/// L'échelle telle qu'on l'écrit : « au 1:25 000 », « au 1/25000 », « au 25 000e »,
/// « à l'échelle 1/25 000 », « au 1:25000 », « au 1 : 25 000 », « au 25 000ème »,
/// « au 1:25k » (multiple de 1 000 seulement).
pub(super) fn scale_text(rng: &mut Rng, scale: u64) -> String {
    let forms = if scale.is_multiple_of(1000) { 8 } else { 7 };
    match rng.below(forms) {
        0 => format!("au 1:{}", thousands(scale)),
        1 => format!("au 1/{scale}"),
        2 => format!("au {}e", thousands(scale)),
        3 => format!("à l'échelle 1/{}", thousands(scale)),
        4 => format!("au 1:{scale}"),
        5 => format!("au 1 : {}", thousands(scale)),
        6 => format!("au {}ème", thousands(scale)),
        _ => format!("au 1:{}k", scale / 1000),
    }
}

/// Export PDF à une échelle écrite dans la demande : la carte seule, ou au bout d'une
/// recherche. Le plan porte `scale`, l'entier écrit.
pub(super) fn export_pdf_scale(rng: &mut Rng) -> Option<Example> {
    let scale = *rng.pick(&SCALES);
    let at = scale_text(rng, scale);
    if rng.chance(2, 3) {
        // La carte seule.
        let mut b = Builder::new();
        b.distract(rng, 2, vector);
        let titled = rng.chance(1, 2);
        let title = if titled {
            (*rng.pick(USER_TITLES)).to_string()
        } else {
            "Carte du projet".to_string()
        };
        // 5.40 : une demande à l'échelle sans le mot « PDF » est un export, jamais un refus de
        // format (ceux-là nomment un papier ou une orientation). Jamais la tête exacte
        // « Exporte la carte {at} », phrase E01 d'`echelle_utm_reel`.
        let head = match rng.below(10) {
            0 => format!("Exporte la carte en PDF {at}"),
            1 => format!("Sors la carte {at} en PDF"),
            2 => format!("Fais-moi un PDF de la carte {at}"),
            3 => format!("Produis la carte {at} au format PDF"),
            4 => format!("Génère un PDF de la carte {at}"),
            5 => format!("Imprime la carte {at}"),
            6 => format!("Sors-moi la carte {at}"),
            7 => format!("Exporte-moi la carte {at}"),
            8 => format!("Fais une mise en page de la carte {at}"),
            _ => format!("Imprime-moi la carte du projet {at}"),
        };
        let body = if titled {
            match rng.below(2) {
                0 => format!("{head} avec le titre « {title} »"),
                _ => format!("{head}, intitulé « {title} »"),
            }
        } else {
            head
        };
        let request = finish(rng, &body, false, false);
        return Some(example(
            "export_pdf_scale",
            b,
            rng,
            request,
            calls(vec![pdf_at(&title, scale)]),
        ));
    }
    let mut d = match rng.below(3) {
        0 => draft_filter_eq(rng)?,
        1 => draft_distance(rng)?,
        _ => draft_zone(rng)?,
    };
    if d.calls.len() >= MAX_DRAFT_STEPS {
        return None;
    }
    let (mut body, _) = open_find(rng, d.noun, &d.np, false);
    let (clause, title) = if rng.chance(1, 3) {
        let title = (*rng.pick(USER_TITLES)).to_string();
        (
            format!(", puis sors un PDF {at} intitulé « {title} »"),
            title,
        )
    } else {
        let clause = match rng.below(5) {
            0 => format!(" et sors-moi la carte en PDF {at}"),
            1 => format!(", puis exporte la carte {at} en PDF"),
            2 => format!(" et fais-en une carte en PDF {at}"),
            // 5.40 : sans le mot « PDF ».
            3 => format!(" et imprime la carte {at}"),
            _ => format!(", puis sors la carte {at}"),
        };
        (clause, d.title())
    };
    body.push_str(&clause);
    d.calls.push(pdf_at(&title, scale));
    let request = finish(rng, &body, false, false);
    Some(example(
        "export_pdf_scale",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}

/// Formats de page du catalogue : valeur du plan et forme écrite (11.12, lot 3).
pub(super) const PAGE_SIZES: [(&str, &str); 5] = [
    ("a4", "A4"),
    ("a3", "A3"),
    ("a2", "A2"),
    ("a1", "A1"),
    ("a0", "A0"),
];

/// Intervalles d'un graticule en degrés, tels qu'écrits à la française (« 0,01 »).
pub(super) const DEG_STEPS: [f64; 8] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0];
/// Intervalles d'un graticule en grades.
pub(super) const GON_STEPS: [f64; 5] = [0.5, 1.0, 5.0, 10.0, 20.0];
/// Intervalles d'un quadrillage projeté : valeur et unité du registre.
pub(super) const GRID_STEPS: [(u64, &str); 9] = [
    (100, "m"),
    (200, "m"),
    (250, "m"),
    (500, "m"),
    (1000, "m"),
    (1, "km"),
    (2, "km"),
    (5, "km"),
    (10, "km"),
];

/// Un nombre décimal écrit à la française : « 0,01 », « 5 ».
pub(super) fn decimal_fr(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

/// Valeur JSON d'un intervalle : entière si elle l'est (`1`, pas `1.0`).
pub(super) fn number_json(v: f64) -> Value {
    if v.fract() == 0.0 {
        json!(v as u64)
    } else {
        json!(v)
    }
}

/// Un carroyage demandé, tel que la demande l'écrit.
pub(super) enum GridAsk {
    /// Système nommé : le `grid` du plan.
    Written(Value),
    /// « UTM » sans fuseau : l'intervalle écrit ; le fuseau vient de l'inventaire
    /// (`project.utm_epsg`), ou une question quand il n'y en a pas.
    UtmWithoutZone(Value),
    /// Aucun système (« quadrillage tous les 500 m ») : une question (décision 1 du
    /// propriétaire, 2026-11-07), Lambert-93 et UTM étant tous deux possibles.
    NoSystem,
}

/// Un carroyage demandé : la proposition écrite (espace en tête) et ce qu'elle nomme.
pub(super) fn grid_words(rng: &mut Rng, with_system: bool) -> (String, GridAsk) {
    if !with_system {
        let km = |v: u64| json!({"value": v, "unit": "km"});
        return match rng.below(6) {
            0 | 1 => (
                " avec un carroyage UTM au kilomètre".to_string(),
                GridAsk::UtmWithoutZone(km(1)),
            ),
            2 => {
                let v = *rng.pick(&[1, 1, 2, 5]);
                (
                    format!(
                        " avec un carroyage UTM tous les {}",
                        distance_step_text(rng, v, "km")
                    ),
                    GridAsk::UtmWithoutZone(km(v)),
                )
            }
            3 => (
                format!(
                    " avec un quadrillage tous les {}",
                    distance_step_text(rng, 500, "m")
                ),
                GridAsk::NoSystem,
            ),
            4 => (
                format!(" avec une grille de {}", distance_step_text(rng, 1, "km")),
                GridAsk::NoSystem,
            ),
            _ => (
                " avec un carroyage kilométrique".to_string(),
                GridAsk::NoSystem,
            ),
        };
    }
    if rng.chance(1, 3) {
        // Graticule, en degrés ou en grades.
        let gon = rng.chance(1, 3);
        let v = if gon {
            *rng.pick(&GON_STEPS)
        } else {
            *rng.pick(&DEG_STEPS)
        };
        let n = decimal_fr(v);
        let iv = if gon {
            match rng.below(2) {
                0 => format!("{n} gr"),
                _ if v >= 2.0 => format!("{n} grades"),
                _ => format!("{n} grade"),
            }
        } else {
            match rng.below(3) {
                0 | 1 => format!("{n}°"),
                _ if v >= 2.0 => format!("{n} degrés"),
                _ => format!("{n} degré"),
            }
        };
        let text = match rng.below(5) {
            0 => format!(" avec un graticule tous les {iv}"),
            1 => format!(" avec un graticule de {iv}"),
            2 => format!(" avec un carroyage géographique tous les {iv}"),
            3 => format!(" avec les méridiens et parallèles tous les {iv}"),
            _ => format!(" avec un quadrillage géographique de {iv}"),
        };
        let unit = if gon { "gon" } else { "deg" };
        let grid = json!({"kind": "degrees",
            "interval": {"value": number_json(v), "unit": unit}});
        return (text, GridAsk::Written(grid));
    }
    let (epsg, sys) = if rng.chance(1, 2) {
        (2154, (*rng.pick(&["Lambert-93", "Lambert 93"])).to_string())
    } else {
        let zone = rng.range(30, 32);
        let sys = match rng.below(4) {
            0 => format!("UTM {zone}N"),
            1 => format!("UTM {zone} N"),
            2 => format!("UTM zone {zone} nord"),
            _ => format!("UTM {zone} Nord"),
        };
        (32600 + zone as u32, sys)
    };
    let (value, unit) = *rng.pick(&GRID_STEPS);
    let iv = distance_step_text(rng, value, unit);
    let text = match rng.below(4) {
        0 => format!(" avec un carroyage {sys} tous les {iv}"),
        1 => format!(" avec un quadrillage {sys} de {iv}"),
        2 => format!(" avec une grille {sys} tous les {iv}"),
        _ => format!(" avec un carroyage {sys} de {iv}"),
    };
    let grid = json!({"kind": "projected", "epsg": epsg,
        "interval": {"value": value, "unit": unit}});
    (text, GridAsk::Written(grid))
}

/// Le `grid` du plan pour ce que la demande nomme, l'inventaire de `b` en main : un carroyage
/// UTM sans fuseau prend celui du projet (`project.utm_epsg`, présent trois fois sur quatre),
/// fixé dans l'inventaire ; `None` quand il faut demander le système.
pub(super) fn grid_for(rng: &mut Rng, b: &mut Builder, ask: GridAsk) -> Option<Value> {
    match ask {
        GridAsk::Written(grid) => Some(grid),
        GridAsk::UtmWithoutZone(interval) => {
            let present = rng.chance(3, 4);
            let epsg = b.project_utm(rng, present)?;
            Some(json!({"kind": "projected", "epsg": epsg, "interval": interval}))
        }
        GridAsk::NoSystem => None,
    }
}

/// Un intervalle de quadrillage écrit avec son unité : « 1 000 m », « 500 mètres », « 2 km ».
pub(super) fn distance_step_text(rng: &mut Rng, value: u64, unit: &str) -> String {
    let n = thousands(value);
    match (unit, rng.below(2)) {
        ("m", 0) => format!("{n} m"),
        ("m", _) => format!("{n} mètres"),
        (_, 0) => format!("{n} km"),
        _ if value >= 2 => format!("{n} kilomètres"),
        _ => format!("{n} kilomètre"),
    }
}

/// Format et orientation écrits (espace en tête) ; `portrait` : `Some(true)` portrait,
/// `Some(false)` paysage.
pub(super) fn page_words(rng: &mut Rng, size: Option<&str>, portrait: Option<bool>) -> String {
    let o = |p: bool| if p { "portrait" } else { "paysage" };
    match (size, portrait) {
        (Some(f), None) => match rng.below(4) {
            0 => format!(" au format {f}"),
            1 => format!(" en {f}"),
            2 => format!(" sur une feuille {f}"),
            _ => format!(" en format {f}"),
        },
        (None, Some(p)) => match rng.below(4) {
            0 => format!(" en {}", o(p)),
            1 => (if p {
                " à la française"
            } else {
                " à l'italienne"
            })
            .to_string(),
            2 => format!(" en format {}", o(p)),
            _ => format!(" en mode {}", o(p)),
        },
        (Some(f), Some(p)) => match rng.below(4) {
            0 => format!(" au format {f} {}", o(p)),
            1 => format!(" en {f} {}", o(p)),
            2 => format!(" sur une feuille {f} {}", o(p)),
            _ => format!(
                " en {f}{}",
                if p {
                    " à la française"
                } else {
                    " à l'italienne"
                }
            ),
        },
        (None, None) => String::new(),
    }
}

/// Question quand le carroyage demandé ne nomme pas son système.
pub(crate) const GRID_SYSTEM_QUESTION: &str = "Dans quel système veux-tu le carroyage : Lambert-93, UTM avec sa zone (30N, 31N ou 32N), ou un graticule en degrés ou en grades ?";

/// Export PDF au format, à l'orientation et/ou avec le carroyage écrits dans la demande
/// (11.12, lot 3) : la carte seule, ou au bout d'une recherche une fois sur trois. Un
/// paramètre n'est au plan que si la demande le nomme ; jamais `scale` (`export_pdf_scale`).
/// Un carroyage sans système écrit (une fois sur six) mène à une question, sauf un carroyage
/// « UTM » sans fuseau quand l'inventaire porte le fuseau du projet (`project.utm_epsg`) : il
/// est recopié. Un fuseau écrit l'emporte toujours sur celui de l'inventaire.
pub(super) fn export_pdf_format(rng: &mut Rng) -> Option<Example> {
    let unnamed = rng.chance(1, 6);
    // Au moins un des trois ; le carroyage toujours quand il manque son système.
    let mask = if unnamed {
        4 | rng.below(4)
    } else {
        1 + rng.below(7)
    };
    let size = (mask & 1 != 0).then(|| *rng.pick(&PAGE_SIZES));
    let portrait = (mask & 2 != 0).then(|| rng.chance(1, 2));
    let pw = page_words(rng, size.map(|s| s.1), portrait);
    let (gw, ask) = if mask & 4 != 0 {
        let (gw, ask) = grid_words(rng, !unnamed);
        (gw, Some(ask))
    } else {
        (String::new(), None)
    };
    let params = |title: &str, grid: &Option<Value>| {
        let mut p = json!({"title": title});
        if let Some((v, _)) = size {
            p["page_size"] = json!(v);
        }
        if let Some(port) = portrait {
            p["orientation"] = json!(if port { "portrait" } else { "landscape" });
        }
        if let Some(g) = grid {
            p["grid"] = g.clone();
        }
        json!({"command": "layout.export_pdf", "params": p})
    };
    if rng.chance(2, 3) {
        // La carte seule.
        let mut b = Builder::new();
        b.distract(rng, 2, vector);
        let grid = ask.map(|a| grid_for(rng, &mut b, a));
        let asks = matches!(grid, Some(None));
        let grid = grid.flatten();
        let titled = rng.chance(1, 2);
        let title = if titled {
            (*rng.pick(USER_TITLES)).to_string()
        } else {
            "Carte du projet".to_string()
        };
        let head = *rng.pick(&[
            "Exporte la carte en PDF",
            "Sors la carte",
            "Fais un PDF de la carte",
            "Produis la carte en PDF",
            "Génère un PDF de la carte",
            "Sors-moi la carte en PDF",
            // « Exporte la carte » seul suivi du format et de l'orientation rendait F01
            // d'`epic11_reel` (recouvrement, après 11.23) : la tête prend « -moi ».
            "Exporte-moi la carte",
        ]);
        // « Fais un PDF de la carte » suivi du seul carroyage UTM rendait F03 d'`epic11_reel`
        // (recouvrement, 2026-11-10) : devant un carroyage, la tête prend « -moi ».
        let head = if head == "Fais un PDF de la carte" && gw.contains("carroyage") {
            "Fais-moi un PDF de la carte"
        } else {
            head
        };
        let mut body = format!("{head}{pw}{gw}");
        if titled {
            match rng.below(2) {
                0 => body.push_str(&format!(", avec le titre « {title} »")),
                _ => body.push_str(&format!(", intitulée « {title} »")),
            }
        }
        let request = finish(rng, &body, false, false);
        let expected = if asks {
            question(GRID_SYSTEM_QUESTION.to_string())
        } else {
            calls(vec![params(&title, &grid)])
        };
        return Some(example("export_pdf_format", b, rng, request, expected));
    }
    let mut d = match rng.below(3) {
        0 => draft_filter_eq(rng)?,
        1 => draft_distance(rng)?,
        _ => draft_zone(rng)?,
    };
    if d.calls.len() >= MAX_DRAFT_STEPS {
        return None;
    }
    let grid = ask.map(|a| grid_for(rng, &mut d.b, a));
    let asks = matches!(grid, Some(None));
    let grid = grid.flatten();
    let (mut body, _) = open_find(rng, d.noun, &d.np, false);
    let (clause, title) = if rng.chance(1, 3) {
        let title = (*rng.pick(USER_TITLES)).to_string();
        (
            format!(", puis sors un PDF{pw}{gw} intitulé « {title} »"),
            title,
        )
    } else {
        let clause = match rng.below(3) {
            0 => format!(" et sors-moi la carte en PDF{pw}{gw}"),
            1 => format!(", puis exporte la carte{pw}{gw}"),
            _ => format!(" et fais-en une carte en PDF{pw}{gw}"),
        };
        (clause, d.title())
    };
    body.push_str(&clause);
    let request = finish(rng, &body, false, false);
    let expected = if asks {
        question(GRID_SYSTEM_QUESTION.to_string())
    } else {
        d.calls.push(params(&title, &grid));
        calls(d.calls)
    };
    Some(example("export_pdf_format", d.b, rng, request, expected))
}

/// Intervalles d'un carroyage UTM : valeur et unité du registre.
pub(super) const UTM_GRID_STEPS: [(u64, &str); 6] = [
    (1, "km"),
    (2, "km"),
    (5, "km"),
    (10, "km"),
    (500, "m"),
    (1000, "m"),
];

/// Le carroyage UTM d'un export, le fuseau du projet en main (`project.utm_epsg`, plan
/// `plan-fuseau-utm-depuis-l-emprise.md`, appris en 11.23) : sa propre famille, parce qu'au jeu
/// par défaut `export_pdf_format` n'en donnait qu'une poignée.
/// - « carroyage UTM » sans fuseau, l'inventaire le porte : `grid` sur `utm_epsg`, recopié ;
/// - le même sans `utm_epsg` : la question du système, jamais un fuseau deviné (deux questions
///   pour trois recopies depuis le second essai de 11.23) ;
/// - un fuseau écrit l'emporte, même quand l'inventaire en porte un autre, dans les deux sens
///   (« UTM 31N » avec `utm_epsg = 32632`, « UTM 32N » avec 32631) ;
/// - aucun système (« quadrillage tous les 500 m ») : la question, jamais un refus (constat F03
///   de 11.16), que l'inventaire porte un fuseau ou non.
///
/// Jamais la tête « Fais un PDF de la carte » : c'est celle de F03 (`epic11_reel`).
pub(super) fn carroyage_utm_projet(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    b.distract(rng, 2, vector);
    let roll = rng.below(8);
    let (value, unit) = *rng.pick(&UTM_GRID_STEPS);
    let iv = distance_step_text(rng, value, unit);
    let interval = json!({"value": value, "unit": unit});
    let (gw, grid) = match roll {
        // « UTM » sans fuseau : celui de l'inventaire, recopié (trois fois sur huit), ou la
        // question quand il manque (deux fois sur huit). Au premier essai de 11.23 (quatre
        // recopies pour une question), le modèle inventait un fuseau absent de l'inventaire
        // (constat F03) : les questions font désormais plus de la moitié des recopies.
        0..=4 => {
            let present = roll < 3;
            let code = b.project_utm(rng, present);
            let (gw, interval) = match rng.below(6) {
                0 => (format!(" avec un carroyage UTM tous les {iv}"), interval),
                1 => (format!(" avec une grille UTM de {iv}"), interval),
                2 => (format!(" avec un quadrillage UTM tous les {iv}"), interval),
                3 => (format!(" carroyée en UTM tous les {iv}"), interval),
                4 => (
                    pick_str(
                        rng,
                        &[
                            " avec un carroyage UTM kilométrique",
                            " avec un quadrillage kilométrique UTM",
                        ],
                    )
                    .to_string(),
                    json!({"value": 1, "unit": "km"}),
                ),
                _ => (
                    " avec un quadrillage UTM au kilomètre".to_string(),
                    json!({"value": 1, "unit": "km"}),
                ),
            };
            let grid =
                code.map(|epsg| json!({"kind": "projected", "epsg": epsg, "interval": interval}));
            (gw, grid)
        }
        // Un fuseau écrit, autre que celui de l'inventaire : le fuseau écrit.
        5 | 6 => {
            let code = b.project_utm(rng, true)?;
            let others: Vec<u32> = [30, 31, 32]
                .into_iter()
                .filter(|z| 32600 + z != code)
                .collect();
            let zone = *rng.pick(&others);
            let sys = match rng.below(4) {
                0 => format!("UTM {zone}N"),
                1 => format!("UTM {zone} N"),
                2 => format!("UTM zone {zone} nord"),
                _ => format!("UTM{zone}N"),
            };
            let gw = match rng.below(3) {
                0 => format!(" avec un carroyage {sys} tous les {iv}"),
                1 => format!(" avec une grille {sys} de {iv}"),
                _ => format!(" avec un quadrillage {sys} tous les {iv}"),
            };
            let grid = json!({"kind": "projected", "epsg": 32600 + zone, "interval": interval});
            (gw, Some(grid))
        }
        // Aucun système : la question, même quand l'inventaire porte un fuseau.
        _ => {
            let present = rng.chance(1, 2);
            b.project_utm(rng, present);
            let gw = match rng.below(4) {
                0 => format!(" avec un quadrillage tous les {iv}"),
                1 => format!(" avec un carroyage de {iv}"),
                2 => " avec une grille kilométrique".to_string(),
                _ => format!(" avec des lignes de quadrillage tous les {iv}"),
            };
            (gw, None)
        }
    };
    let size = if rng.chance(1, 3) {
        Some(*rng.pick(&PAGE_SIZES))
    } else {
        None
    };
    let portrait = if rng.chance(1, 4) {
        Some(rng.chance(1, 2))
    } else {
        None
    };
    let pw = page_words(rng, size.map(|s| s.1), portrait);
    let head = *rng.pick(&[
        "Exporte la carte en PDF",
        "Sors la carte en PDF",
        "Produis la carte en PDF",
        "Génère un PDF de la carte",
        "Imprime la carte",
        "Exporte la carte",
        "Sors-moi la carte",
    ]);
    let titled = rng.chance(1, 3);
    let title = if titled {
        (*rng.pick(USER_TITLES)).to_string()
    } else {
        "Carte du projet".to_string()
    };
    let mut body = format!("{head}{pw}{gw}");
    if titled {
        body.push_str(&format!(", avec le titre « {title} »"));
    }
    let request = finish(rng, &body, false, false);
    let expected = match grid {
        Some(grid) => {
            let mut p = json!({"title": title, "grid": grid});
            if let Some((v, _)) = size {
                p["page_size"] = json!(v);
            }
            if let Some(port) = portrait {
                p["orientation"] = json!(if port { "portrait" } else { "landscape" });
            }
            calls(vec![json!({"command": "layout.export_pdf", "params": p})])
        }
        None => question(GRID_SYSTEM_QUESTION.to_string()),
    };
    Some(example("carroyage_utm_projet", b, rng, request, expected))
}

// -- style des couches (11.20, appris en 11.23) ----------------------------
//
// `map.topographic_style` met les couches aux couleurs topographiques (IGN, CNIG pour le PLU) ;
// `map.graduated_style` colore une couche vecteur en dégradé selon un champ numérique. Un
// paramètre facultatif n'est au plan que s'il est écrit. Une couleur choisie à la main reste un
// refus (`NO_CHOSEN_COLOR`), jamais « aucune commande ne change le style ».

/// Les tournures de la mise en forme topographique, sans le verbe.
pub(super) const TOPO_WORDS: &[&str] = &[
    "aux couleurs topographiques",
    "aux couleurs d'une carte topographique",
    "aux couleurs de l'IGN",
    "avec la sémiologie de l'IGN",
    "dans le style d'une carte topographique",
    "aux couleurs conventionnelles des cartes topographiques",
];

/// « Mets les couches aux couleurs topographiques » : `map.topographic_style` sans paramètre
/// (toutes les couches) ; « mets les routes et les rivières aux couleurs de l'IGN » : `layers`,
/// les identifiants des couches nommées, dans l'ordre écrit.
pub(super) fn style_topographique(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let n = rng.range(2, 4) as usize;
    let mut layers = Vec::with_capacity(n);
    for _ in 0..n {
        let t = pick_theme(rng, &b, vector)?;
        layers.push(b.add(rng, t.key, &[], &[], &[]));
    }
    if rng.chance(1, 3) {
        let epsg = terrain_epsg(rng);
        b.add_dem(rng, epsg);
    }
    let how = *rng.pick(TOPO_WORDS);
    let subset = rng.chance(1, 3);
    let (body, params) = if subset {
        let k = if layers.len() > 2 && rng.chance(1, 2) {
            2
        } else {
            1
        };
        let named = &layers[..k];
        let ids: Vec<&str> = named.iter().map(|l| l.id.as_str()).collect();
        let les: Vec<String> = named.iter().map(|l| l.theme.noun.les()).collect();
        let aux: Vec<String> = named
            .iter()
            .map(|l| format!("aux {}", l.theme.noun.pl))
            .collect();
        let body = match rng.below(4) {
            0 => format!("Mets {} {how}", les.join(" et ")),
            1 => format!("Applique la sémiologie topographique {}", aux.join(" et ")),
            2 if k == 1 => format!("Mets {} {how}", named[0].theme.the_layer),
            _ => format!("Donne {} leurs couleurs topographiques", aux.join(" et ")),
        };
        (body, json!({"layers": ids}))
    } else {
        let body = match rng.below(6) {
            0 => format!("Mets les couches {how}"),
            1 => format!("Mets toute la carte {how}"),
            2 => format!("Habille les couches du projet {how}"),
            3 => "Applique un style de carte topographique à toutes les couches".to_string(),
            4 => "Donne à la carte les couleurs d'une carte IGN".to_string(),
            _ => format!("Rends la carte lisible en mettant les couches {how}"),
        };
        (body, json!({}))
    };
    let request = finish(rng, &body, false, false);
    let expected = calls(vec![
        json!({"command": "map.topographic_style", "params": params}),
    ]);
    Some(example("style_topographique", b, rng, request, expected))
}

/// Méthode des seuils écrite : forme écrite et valeur du registre. Depuis le second essai de
/// 11.23 (constat ST08 : « à intervalles égaux » perdu), plus de tournures, aussi entre
/// virgules, et une méthode écrite une fois sur deux.
pub(super) const GRADUATED_METHODS: &[(&str, &str)] = &[
    (" en quantiles", "quantile"),
    (" par quantiles", "quantile"),
    (", par quantiles", "quantile"),
    (" avec des classes de même effectif", "quantile"),
    (" en intervalles égaux", "equal_interval"),
    (" à intervalles égaux", "equal_interval"),
    (", à intervalles égaux", "equal_interval"),
    (" par intervalles égaux", "equal_interval"),
    (" avec des classes d'égale amplitude", "equal_interval"),
    (" par seuils naturels", "jenks"),
    (", par seuils naturels", "jenks"),
    (" selon les seuils naturels", "jenks"),
    (" par ruptures naturelles", "jenks"),
    (" par la méthode de Jenks", "jenks"),
];

/// Dégradé écrit : forme écrite et dégradé nommé du registre.
pub(super) const GRADUATED_RAMPS: &[(&str, &str)] = &[
    (" en bleus", "blues"),
    (" dans un dégradé de bleus", "blues"),
    (" en verts", "greens"),
    (" dans un dégradé de verts", "greens"),
    (" en rouges", "reds"),
    (" en violets", "purples"),
    (" en niveaux de gris", "greys"),
    (" du jaune au rouge", "yellow_red"),
    (" du rouge au bleu", "red_blue"),
    // Essais GPU après 11.23 (dégradé nommé perdu à côté de la méthode) : plus de tournures.
    (" avec un dégradé de bleus", "blues"),
    (" en dégradé de rouges", "reds"),
    (" dans des tons de gris", "greys"),
    (" en dégradé du jaune au rouge", "yellow_red"),
    (" dans un dégradé de violets", "purples"),
    (", dégradé du rouge au bleu", "red_blue"),
];

/// « Colore les communes selon leur population » : `map.graduated_style` sur la couche et son
/// champ numérique ; méthode, nombre de classes et dégradé seulement s'ils sont écrits. Une fois
/// sur six, la couche n'a pas le champ : la question du champ, jamais un champ voisin deviné.
pub(super) fn style_degrade(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
    let def = *rng.pick(&number_fields(t));
    let missing = rng.chance(1, 6);
    let layer = if missing {
        b.add(rng, t.key, &[], &[def.role], &[])
    } else {
        b.add(rng, t.key, &[def.role], &[], &[])
    };
    // « de population » → « population », « de nombre d'étages » → « nombre d'étages ».
    let subject = def
        .label
        .strip_prefix("de ")
        .or_else(|| def.label.strip_prefix("d'"))?;
    let pl = t.noun.pl;
    let mut body = match rng.below(6) {
        0 => format!("Colore les {pl} selon leur {subject}"),
        1 => format!("Fais une carte en dégradé des {pl} selon leur {subject}"),
        2 => format!("Représente les {pl} par classes de {subject}"),
        3 => format!("Fais une carte choroplèthe des {pl} d'après leur {subject}"),
        4 => format!("Teinte les {pl} en fonction de leur {subject}"),
        _ => format!("Colore {} en dégradé selon leur {subject}", t.the_layer),
    };
    let mut params = json!({"layer_id": layer.id});
    if !missing {
        let field = layer.field(def.role)?;
        params["field"] = json!(field.name);
        let mut clauses: Vec<String> = Vec::new();
        let with_method = rng.chance(1, 2);
        if with_method {
            let (w, m) = *rng.pick(GRADUATED_METHODS);
            clauses.push(w.to_string());
            params["method"] = json!(m);
        }
        if rng.chance(1, 3) {
            let n = rng.range(2, 12);
            clauses.push(format!(" en {n} classes"));
            params["class_count"] = json!(n);
        }
        // Essais GPU après 11.23 : le dégradé nommé se perdait à côté de la méthode ; il
        // l'accompagne une fois sur deux, et les précisions se disent dans tous les ordres.
        if rng.chance(1, if with_method { 2 } else { 3 }) {
            let (w, r) = *rng.pick(GRADUATED_RAMPS);
            clauses.push(w.to_string());
            params["ramp"] = json!(r);
        }
        if clauses.len() > 1 && rng.chance(1, 2) {
            rng.shuffle(&mut clauses);
        }
        for c in &clauses {
            body.push_str(c);
        }
    }
    let request = finish(rng, &body, false, true);
    let expected = if missing {
        question(missing_field_question(rng, &layer.name, def.label))
    } else {
        calls(vec![
            json!({"command": "map.graduated_style", "params": params}),
        ])
    };
    Some(example("style_degrade", b, rng, request, expected))
}

pub(super) fn export_pdf(rng: &mut Rng) -> Option<Example> {
    if rng.chance(1, 3) {
        // La carte seule.
        let mut b = Builder::new();
        b.distract(rng, 2, vector);
        let titled = rng.chance(1, 2);
        let title = if titled {
            (*rng.pick(USER_TITLES)).to_string()
        } else {
            "Carte du projet".to_string()
        };
        let head = *rng.pick(&[
            "Sors la carte en PDF",
            "Exporte la carte en PDF",
            "Fais-moi un PDF de la carte",
            "Produis la carte au format PDF",
            "Exporte la carte actuelle en PDF",
            "Génère un PDF de la carte",
        ]);
        let body = if titled {
            match rng.below(3) {
                0 => format!("{head} avec le titre « {title} »"),
                1 => format!("{head}, intitulé « {title} »"),
                _ => format!("{head}, titre : {title}"),
            }
        } else {
            head.to_string()
        };
        let request = finish(rng, &body, false, false);
        return Some(example(
            "export_pdf",
            b,
            rng,
            request,
            calls(vec![pdf(&title)]),
        ));
    }
    let mut d = match rng.below(5) {
        0 => draft_filter_eq(rng)?,
        1 => draft_distance(rng)?,
        2 => draft_zone(rng)?,
        3 => draft_distance_ref(rng)?,
        _ => draft_multi(rng)?,
    };
    if d.calls.len() >= MAX_DRAFT_STEPS {
        return None;
    }
    let (mut body, _) = open_find(rng, d.noun, &d.np, false);
    let (clause, title) = pdf_clause(rng, &d);
    body.push_str(&clause);
    d.calls.push(pdf(&title));
    let request = finish(rng, &body, false, false);
    Some(example("export_pdf", d.b, rng, request, calls(d.calls)))
}

// -- isochrone, décompte ---------------------------------------------------

/// Titres de carte qui nomment une couche ou un thème (« Réseau routier communal ») : un titre
/// n'est pas un choix de couches. Jamais « Réseau routier » seul, titre de la phrase EU13 de
/// `echelle_utm_reel` (garde `recouvrement.rs`). La clé est la couche du titre, s'il y en a une.
pub(super) const THEMATIC_TITLES: &[(&str, Option<&str>)] = &[
    ("Réseau routier communal", Some("routes")),
    ("Réseau routier principal", Some("routes")),
    ("Routes et chemins", Some("routes")),
    ("Réseau hydrographique", Some("rivieres")),
    ("Les rivières du territoire", Some("rivieres")),
    ("Implantation des gares", Some("gares")),
    ("Plan des communes", Some("communes")),
    ("Parcelles et bâtiments", Some("parcelles")),
    ("Zones inondables", Some("inondables")),
    ("Carte des écoles", Some("ecoles")),
    ("Bâtiments du quartier", Some("batiments")),
    ("Occupation du sol", None),
    ("Réseaux et équipements", None),
];

/// « Exporte un PDF de la carte au 1:25 000, intitulé « Réseau routier communal » » :
/// `layout.export_pdf` avec `title`, et `scale` quand la phrase donne une échelle. Le titre peut
/// nommer une couche : ce n'est pas un choix de couches à montrer (refus `NO_LAYER_CHOICE`, qui
/// vise « une carte qui ne montre que les gares et les routes »).
pub(super) fn export_pdf_titre_thematique(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (title, key) = *rng.pick(THEMATIC_TITLES);
    if let Some(key) = key {
        if rng.chance(2, 3) {
            b.add(rng, key, &[], &[], &[]);
        }
    }
    b.distract(rng, 1, vector);
    let scale = if rng.chance(2, 3) {
        Some(*rng.pick(&SCALES))
    } else {
        None
    };
    let at = scale.map(|s| format!(" {}", scale_text(rng, s)));
    let sc = at.as_deref().unwrap_or("");
    let body = match rng.below(6) {
        0 => format!("Exporte un PDF de la carte{sc}, intitulé « {title} »"),
        1 => format!("Sors la carte en PDF{sc} sous le titre « {title} »"),
        2 => format!("Fais un PDF de la carte{sc}, titré « {title} »"),
        3 => format!("Génère la carte en PDF{sc} avec « {title} » comme titre"),
        4 => format!("Produis un PDF de la carte{sc} dont le titre est « {title} »"),
        _ => format!("Exporte la carte en PDF{sc}, titre : « {title} »"),
    };
    let request = finish(rng, &body, false, false);
    let call = match scale {
        Some(s) => pdf_at(title, s),
        None => pdf(title),
    };
    Some(example(
        "export_pdf_titre_thematique",
        b,
        rng,
        request,
        calls(vec![call]),
    ))
}

/// Intervalles d'un carroyage MGRS, et leurs formes écrites.
pub(super) const MGRS_STEPS: &[(u64, &[&str])] = &[
    (
        1,
        &[
            "au kilomètre",
            "de 1 km",
            "tous les 1 km",
            "kilométrique",
            "tous les kilomètres",
        ],
    ),
    (1, &["de 1 km", "au kilomètre"]),
    (10, &["de 10 km", "tous les 10 km", "de 10 kilomètres"]),
    (100, &["de 100 km", "tous les 100 km"]),
];

/// « Exporte la carte en PDF avec le carroyage MGRS au kilomètre » : `layout.export_pdf` avec
/// `grid` `mgrs` et l'intervalle écrit ; un format de page seulement s'il est écrit.
pub(super) fn carroyage_mgrs(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    b.distract(rng, 2, vector);
    // Le fuseau de l'inventaire n'importe pas : le noyau tire la zone de l'emprise.
    let present = rng.chance(1, 2);
    b.project_utm(rng, present);
    let (km, forms) = *rng.pick(MGRS_STEPS);
    let step = *rng.pick(forms);
    let grid_words = match rng.below(7) {
        0 => format!(" avec un carroyage MGRS {step}"),
        1 => format!(" avec la grille MGRS {step}"),
        2 => format!(" avec un quadrillage MGRS étiqueté {step}"),
        6 => format!(" avec un quadrillage MGRS {step}"),
        3 => format!(" avec la grille USNG {step}"),
        4 => format!(" carroyée en MGRS {step}"),
        _ => format!(" avec un carroyage MGRS (USNG) {step}"),
    };
    let size = if rng.chance(1, 3) {
        Some(*rng.pick(&PAGE_SIZES[..3]))
    } else {
        None
    };
    let pw = page_words(rng, size.map(|s| s.1), None);
    let head = *rng.pick(&[
        "Exporte la carte en PDF",
        "Sors la carte en PDF",
        "Imprime la carte du secteur de recherche",
        "Prépare la carte pour l'équipe de recherche",
        "Fais la carte de recherche en PDF",
        "Produis la carte d'intervention en PDF",
        "Génère un PDF de la carte",
    ]);
    let titled = rng.chance(1, 3);
    let title = if titled {
        (*rng.pick(&[
            "Secteur de recherche",
            "Zone de battue",
            "Recherche de personne",
            "Carte d'intervention",
            "Secteur nord",
        ]))
        .to_string()
    } else {
        "Carte du projet".to_string()
    };
    // « Sors la carte en PDF avec un carroyage MGRS de N km » est une tournure d'une barre
    // (relevé de 5.54, lot 2) : la tête devient « Sors-moi », sans tirage de plus.
    let head = if head == "Sors la carte en PDF" {
        "Sors-moi la carte en PDF"
    } else {
        head
    };
    let mut body = format!("{head}{pw}{grid_words}");
    if titled {
        body.push_str(&format!(", avec le titre « {title} »"));
    }
    let request = finish(rng, &body, false, false);
    let mut params = json!({"title": title,
        "grid": {"kind": "mgrs", "interval": {"value": km, "unit": "km"}}});
    if let Some((v, _)) = size {
        params["page_size"] = json!(v);
    }
    Some(example(
        "carroyage_mgrs",
        b,
        rng,
        request,
        calls(vec![
            json!({"command": "layout.export_pdf", "params": params}),
        ]),
    ))
}

/// Textes d'en-tête et de pied de page d'un bureau d'études ou d'une collectivité.
pub(super) const MARGIN_TEXTS: &[&str] = &[
    "Document de travail",
    "Version provisoire",
    "Ne pas diffuser",
    "Confidentiel — usage du client",
    "Bureau d'études Lac et Monts",
    "Cabinet Géo-Conseil, 12 rue des Alpes",
    "Commune de Seynod — service urbanisme",
    "Dossier PLU, phase 2",
    "Étude d'impact, annexe 3",
    "Brouillon soumis à validation",
    "Réunion de concertation du 14 mars",
    "Pièce n° 4 du dossier",
];

/// « Exporte la carte en PDF avec l'en-tête « Document de travail » » : `header`, `footer` ou les
/// deux, recopiés tels qu'écrits entre guillemets ; le titre seulement s'il est donné.
pub(super) fn entete_pied_de_page(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    b.distract(rng, 2, vector);
    let which = rng.below(3); // 0 : en-tête, 1 : pied, 2 : les deux
    let header = (which != 1).then(|| *rng.pick(MARGIN_TEXTS));
    let footer = (which != 0).then(|| loop {
        let t = *rng.pick(MARGIN_TEXTS);
        if Some(t) != header {
            break t;
        }
    });
    let head = *rng.pick(&[
        "Exporte la carte en PDF",
        "Sors la carte en PDF",
        "Génère un PDF de la carte",
        "Produis la carte en PDF",
        "Exporte la carte",
    ]);
    let mut parts = Vec::new();
    if let Some(h) = header {
        parts.push(match rng.below(4) {
            0 => format!("avec l'en-tête « {h} »"),
            1 => format!("avec « {h} » en en-tête"),
            2 => format!("avec la mention « {h} » en haut de page"),
            _ => format!("en-tête : « {h} »"),
        });
    }
    if let Some(f) = footer {
        parts.push(match rng.below(4) {
            0 => format!("avec le pied de page « {f} »"),
            1 => format!("avec « {f} » en pied de page"),
            2 => format!("avec la mention « {f} » en bas de page"),
            _ => format!("pied de page : « {f} »"),
        });
    }
    let titled = rng.chance(1, 3);
    let title = if titled {
        (*rng.pick(USER_TITLES)).to_string()
    } else {
        "Carte du projet".to_string()
    };
    if titled {
        parts.push(format!("avec le titre « {title} »"));
        rng.shuffle(&mut parts);
    }
    let body = format!("{head}, {}", parts.join(", "));
    let request = finish(rng, &body, false, false);
    let mut params = json!({"title": title});
    if let Some(h) = header {
        params["header"] = json!(h);
    }
    if let Some(f) = footer {
        params["footer"] = json!(f);
    }
    Some(example(
        "entete_pied_de_page",
        b,
        rng,
        request,
        calls(vec![
            json!({"command": "layout.export_pdf", "params": params}),
        ]),
    ))
}

// -- appartenance à une commune --------------------------------------------

/// Un format écrit à côté d'une échelle : les formes de `page_words`, et « sur un A3 ».
pub(super) fn scaled_page_words(
    rng: &mut Rng,
    size: Option<&str>,
    portrait: Option<bool>,
) -> String {
    match (size, portrait) {
        (Some(f), None) if rng.chance(1, 3) => {
            (*rng.pick(&[" sur un {f}", " sur papier {f}", " format {f}"])).replace("{f}", f)
        }
        _ => page_words(rng, size, portrait),
    }
}

/// « Exporte la carte au 1:25 000 sur un A3 », « … en A1 paysage au 1/10 000 » : un seul
/// `layout.export_pdf` qui porte `scale` **et** `page_size` et/ou `orientation` (leçon de la
/// remesure : `page_size` perdu quand l'export porte aussi une échelle). La carte seule, ou au bout
/// d'une recherche ; le titre seulement s'il est donné. Jamais un refus.
pub(super) fn export_pdf_echelle_format(rng: &mut Rng) -> Option<Example> {
    let scale = *rng.pick(&SCALES);
    let at = scale_text(rng, scale);
    // Le format seul, l'orientation seule, ou les deux.
    let mask = 1 + rng.below(3);
    let size = (mask & 1 != 0).then(|| *rng.pick(&PAGE_SIZES));
    let portrait = (mask & 2 != 0).then(|| rng.chance(1, 2));
    let pw = scaled_page_words(rng, size.map(|s| s.1), portrait);
    let tail = if rng.chance(1, 2) {
        format!(" {at}{pw}")
    } else {
        format!("{pw} {at}")
    };
    let params = |title: &str| {
        let mut p = json!({"title": title, "scale": scale});
        if let Some((v, _)) = size {
            p["page_size"] = json!(v);
        }
        if let Some(port) = portrait {
            p["orientation"] = json!(if port { "portrait" } else { "landscape" });
        }
        json!({"command": "layout.export_pdf", "params": p})
    };
    if rng.chance(3, 5) {
        // La carte seule.
        let mut b = Builder::new();
        b.distract(rng, 2, vector);
        let titled = rng.chance(1, 3);
        let title = if titled {
            (*rng.pick(USER_TITLES)).to_string()
        } else {
            "Carte du projet".to_string()
        };
        let head = *rng.pick(&[
            "Exporte la carte en PDF{t}",
            "Sors-moi la carte{t}",
            "Imprime la carte{t}",
            "Fais-moi un PDF de la carte{t}",
            "Génère-moi la carte en PDF{t}",
            "Mets la carte en page{t}",
            "Prépare un PDF de la carte{t}",
            "Je voudrais la carte en PDF{t}",
            "Produis une planche de la carte{t}",
        ]);
        let mut body = head.replace("{t}", &tail);
        if titled {
            body.push_str(&match rng.below(2) {
                0 => format!(", avec le titre « {title} »"),
                _ => format!(", titrée « {title} »"),
            });
        }
        let request = finish(rng, &body, false, false);
        return Some(example(
            "export_pdf_echelle_format",
            b,
            rng,
            request,
            calls(vec![params(&title)]),
        ));
    }
    let mut d = match rng.below(3) {
        0 => draft_filter_eq(rng)?,
        1 => draft_distance(rng)?,
        _ => draft_zone(rng)?,
    };
    if d.calls.len() >= MAX_DRAFT_STEPS {
        return None;
    }
    let (mut body, _) = open_find(rng, d.noun, &d.np, false);
    let (clause, title) = if rng.chance(1, 4) {
        let title = (*rng.pick(USER_TITLES)).to_string();
        (
            format!(", puis sors un PDF{tail} intitulé « {title} »"),
            title,
        )
    } else {
        let clause = match rng.below(4) {
            0 => format!(" et exporte la carte en PDF{tail}"),
            1 => format!(", puis imprime la carte{tail}"),
            2 => format!(" et sors la carte du résultat en PDF{tail}"),
            _ => format!(", puis mets la carte en page{tail}"),
        };
        (clause, d.title())
    };
    body.push_str(&clause);
    d.calls.push(params(&title));
    let request = finish(rng, &body, false, false);
    Some(example(
        "export_pdf_echelle_format",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}
