//! Familles d'analyse de terrain : pente, vue, ombrage, coût, points hauts.

use super::*;

/// Le raster de source `source` est dans l'inventaire avec son système.
pub(super) fn raster_has_epsg(inventory: &Value, source: &str) -> bool {
    inventory["layers"].as_array().is_some_and(|layers| {
        layers
            .iter()
            .any(|l| l["kind"] == "raster" && l["source"] == source && l["epsg"].is_u64())
    })
}

// -- terrain ---------------------------------------------------------------

/// Un point en Lambert-93, écrit comme un utilisateur l'écrirait. Pas « le point X / Y
/// (Lambert-93) » : c'est la forme des phrases de terrain des essais réels
/// (`training/tests/recouvrement.rs`).
pub(super) fn lambert_origin(rng: &mut Rng) -> Origin {
    let x = rng.range(60_000, 70_000) * 10;
    let y = rng.range(678_000, 690_000) * 10;
    let (xs, ys) = if rng.chance(1, 2) {
        (thousands(x), thousands(y))
    } else {
        (x.to_string(), y.to_string())
    };
    let crs = *rng.pick(&["Lambert-93", "Lambert 93", "EPSG:2154"]);
    let place = match rng.below(2) {
        0 => format!("le point X = {xs}, Y = {ys} en {crs}"),
        _ => format!("le point ({xs} ; {ys}) en {crs}"),
    };
    Origin {
        point: json!({"x": x, "y": y, "epsg": 2154}),
        coords: format!(" ({xs} ; {ys}, {crs})"),
        place,
    }
}

/// Le système du MNT de l'inventaire d'une demande de terrain. Les familles de terrain y écrivent
/// leurs points ; `terrain_autre_systeme` écrit le sien dans un autre système et le reprojette
/// d'abord par `data.transform_point` (11.12).
pub(super) fn terrain_epsg(rng: &mut Rng) -> u32 {
    match rng.below(4) {
        0 | 1 => 2154,
        2 => 32631,
        _ => 32632,
    }
}

/// Un point écrit dans le système `epsg` du MNT, son système écrit avec lui : le garde-fou
/// demande une occurrence du système par point.
pub(super) fn terrain_point(rng: &mut Rng, epsg: u32) -> Option<Origin> {
    match epsg {
        2154 => Some(lambert_origin(rng)),
        32631 => utm_origin_in(rng, 31),
        _ => utm_origin_in(rng, 32),
    }
}

/// Un point écrit dans un autre système que `epsg`, celui du MNT (5.41, élargi en 11.12) : en
/// WGS84 (latitude, longitude), en UTM d'une autre zone (31N ou 32N sur un MNT en Lambert-93,
/// 32N sur un MNT en 31N et inversement), ou en Lambert-93 sur un MNT en UTM.
pub(super) fn foreign_point(rng: &mut Rng, epsg: u32) -> Option<Origin> {
    let choices = if epsg == 2154 { 2 } else { 3 };
    match rng.below(choices) {
        0 => Some(wgs84_coord(rng, epsg == 32632).origin()),
        1 => {
            let zone = match epsg {
                2154 => *rng.pick(&[31, 32]),
                32631 => 32,
                _ => 31,
            };
            utm_origin_in(rng, zone)
        }
        _ => Some(lambert_origin(rng)),
    }
}

/// « du MNT », « du modèle numérique de terrain », « de la couche « MNT 1 m » », ou rien
/// (« du terrain ») : « du terrain » désigne le MNT, seul raster d'altitude de l'inventaire.
pub(super) fn dem_words(rng: &mut Rng, dem: &Layer) -> String {
    match rng.below(4) {
        0 => "du MNT".to_string(),
        1 => "du modèle numérique de terrain".to_string(),
        2 => format!("de la couche « {} »", dem.name),
        _ => "du terrain".to_string(),
    }
}

/// Une hauteur au-dessus du sol écrite : valeur attendue et forme écrite du nombre.
pub(super) fn height(rng: &mut Rng, values: &[(f64, &'static str)]) -> (Value, &'static str) {
    let (v, text) = *rng.pick(values);
    let value = if v.fract() == 0.0 {
        json!(v as u64)
    } else {
        json!(v)
    };
    (json!({"value": value, "unit": "m"}), text)
}

pub(super) const EYE_HEIGHTS: &[(f64, &str)] = &[
    (1.6, "1,6"),
    (1.8, "1,8"),
    (2.0, "2"),
    (5.0, "5"),
    (10.0, "10"),
    (12.0, "12"),
];
pub(super) const TARGET_HEIGHTS: &[(f64, &str)] = &[
    (2.0, "2"),
    (5.0, "5"),
    (10.0, "10"),
    (15.0, "15"),
    (30.0, "30"),
];

/// La hauteur de l'œil, écrite (« , œil à 2 m »).
pub(super) fn eye_clause(rng: &mut Rng) -> (Value, String) {
    let (h, n) = height(rng, EYE_HEIGHTS);
    let text = match rng.below(4) {
        0 => format!(", œil à {n} m"),
        1 => format!(", observateur à {n} m du sol"),
        2 => format!(" avec une hauteur d'œil de {n} m"),
        _ => format!(", à {n} m de hauteur"),
    };
    (h, text)
}

/// Une même hauteur pour l'observateur et la cible d'une ligne de vue (« , 2 m de hauteur de
/// chaque côté ») : `observer_height` et `target_height` (second essai de 11.23).
pub(super) fn both_heights_clause(rng: &mut Rng) -> (Value, String) {
    let (h, n) = height(rng, BOTH_HEIGHTS);
    let text = match rng.below(6) {
        0 => format!(", {n} m de hauteur de chaque côté"),
        1 => format!(", à {n} m de hauteur des deux côtés"),
        2 => format!(", observateur et cible à {n} m du sol"),
        3 => format!(", {n} m de haut aux deux extrémités"),
        4 => format!(", hauteur de {n} m pour les deux points"),
        _ => format!(" avec {n} m de hauteur de part et d'autre"),
    };
    (h, text)
}

pub(super) const BOTH_HEIGHTS: &[(f64, &str)] = &[
    (1.6, "1,6"),
    (1.8, "1,8"),
    (2.0, "2"),
    (5.0, "5"),
    (10.0, "10"),
];

/// La hauteur de la cible, écrite (« , cible à 10 m du sol »).
pub(super) fn target_clause(rng: &mut Rng, plural: bool) -> (Value, String) {
    let (h, n) = height(rng, TARGET_HEIGHTS);
    let text = match (plural, rng.below(2)) {
        (false, 0) => format!(", cible à {n} m du sol"),
        (false, _) => format!(" pour une cible haute de {n} m"),
        (true, 0) => format!(", cibles à {n} m du sol"),
        (true, _) => format!(" pour des cibles hautes de {n} m"),
    };
    (h, text)
}

/// Le rayon d'un champ de vision : valeur attendue et distance écrite (« 800 m »).
pub(super) fn radius_words(rng: &mut Rng) -> (Value, &'static str) {
    let (value, unit, forms): (Value, &str, &[&str]) = match rng.below(7) {
        0 => (json!(300), "m", &["300 m", "300 mètres"]),
        1 => (json!(500), "m", &["500 m", "500 mètres"]),
        2 => (json!(800), "m", &["800 m"]),
        3 => (json!(1), "km", &["1 km", "un kilomètre"]),
        4 => (json!(1.5), "km", &["1,5 km"]),
        5 => (json!(2), "km", &["2 km", "deux kilomètres"]),
        _ => (json!(3), "km", &["3 km"]),
    };
    (json!({"value": value, "unit": unit}), *rng.pick(forms))
}

/// Le rayon d'un champ de vision, écrit : valeur attendue et forme écrite.
pub(super) fn radius_clause(rng: &mut Rng) -> (Value, String) {
    let (r, d) = radius_words(rng);
    let text = match rng.below(3) {
        0 => format!(" sur {d}"),
        1 => format!(" dans un rayon de {d}"),
        _ => format!(" jusqu'à {d}"),
    };
    (r, text)
}

/// Unité de pente écrite : `degrees` ou `percent`.
pub(super) fn slope_unit(rng: &mut Rng) -> (&'static str, &'static str) {
    match rng.below(6) {
        0 => ("degrees", "en degrés"),
        1 => ("degrees", "exprimée en degrés"),
        2 => ("degrees", "en °"),
        3 => ("percent", "en pourcentage"),
        4 => ("percent", "en %"),
        _ => ("percent", "en pour cent"),
    }
}

// -- formulations de terrain (5.53, livrable 4) ------------------------------
//
// Une notion, une liste, comme pour la géométrie : la tournure sans le verbe, liée à une commande
// de terrain ; les familles l'assemblent avec des verbes. Aucune ne porte de paramètre : les
// réglages (unité, hauteurs, rayon, soleil, nombre) restent écrits à part, chacun par sa clause.

/// La pente, `terrain.slope` (l'unité écrite à part, `slope_unit`).
pub(super) const SLOPE_WORDS: &[&str] =
    &["la pente", "l'inclinaison", "la déclivité", "les pentes"];

/// L'exposition, `terrain.aspect` (aucun paramètre). L'orientation des pentes dite sans nom
/// (« vers où sont orientées les pentes », constat A01) reste aux questions d'`exposition`.
/// `{of}`, quand il y est, place le MNT dans la tournure (« les versants du MNT, à l'adret et à
/// l'ubac ») ; sinon le MNT la suit.
pub(super) const ASPECT_WORDS: &[&str] = &[
    "l'exposition",
    "l'exposition des versants",
    "l'orientation des versants",
    "les versants {of}, à l'adret et à l'ubac",
];

/// L'ombrage, `terrain.hillshade` (soleil et exagération écrits à part). « L'ombrage du relief »
/// prend le MNT après « à partir » (jamais « du relief du MNT »).
pub(super) const HILLSHADE_WORDS: &[&str] = &[
    "l'ombrage",
    "l'estompage",
    "le relief ombré",
    "l'ombrage du relief",
];

/// Les verbes de l'ombrage : « calcule » pour l'ombrage seulement ; un estompage ou un relief
/// ombré se génère ou se produit.
pub(super) fn hillshade_verbs(w: &str) -> &'static [&'static str] {
    if w.starts_with("l'ombrage") {
        &["calcule", "génère", "produis"]
    } else {
        &["génère", "produis", "réalise"]
    }
}

/// Les sommets, `terrain.peaks` (`max_count` seulement s'il est écrit). Jamais « crêtes » ni
/// « points cotés » (`AMBIGUOUS_TERMS`).
pub(super) const PEAK_WORDS: &[&str] = &[
    "les sommets",
    "les points hauts",
    "les points culminants",
    "les points dominants",
];

/// Le champ de vision d'un point, `terrain.viewshed`, suivi de « depuis » et du point.
pub(super) const VIEWSHED_WORDS: &[&str] = &[
    "le champ de vision",
    "les zones visibles",
    "le bassin visuel",
];

/// La ligne de vue entre deux points, `terrain.line_of_sight`, suivie de « entre A et B ».
pub(super) const LINE_OF_SIGHT_WORDS: &[&str] =
    &["la ligne de vue", "l'intervisibilité", "la vue directe"];

/// La visibilité cumulée de plusieurs points, `terrain.viewshed_cumulative`, suivie de
/// « depuis » et des points.
pub(super) const CUMULATIVE_VIEWSHED_WORDS: &[&str] = &[
    "la visibilité cumulée",
    "le bassin visuel cumulé",
    "le champ de vision cumulé",
];

/// Les verbes d'un produit du MNT : `{np}` la tournure et le MNT, `{de}` la même précédée de
/// « de » (« de la pente du MNT », « des pentes du MNT ») ; et s'ils ouvrent une question.
pub(super) const DEM_PRODUCT_VERBS: &[(&str, bool)] = &[
    ("donne-moi {np}", false),
    ("détermine {np}", false),
    ("fais la carte {de}", false),
    ("génère le raster {de}", false),
    ("produis la carte {de}", false),
    ("cartographie {np}", false),
    ("peux-tu calculer {np}", true),
];

/// Un produit du MNT assemblé : un verbe de `DEM_PRODUCT_VERBS`, la tournure `np` et le MNT
/// `of` (à la place de `{of}` s'il y est, après sinon), puis `tail` (l'unité d'une pente). Rend
/// le corps et s'il est interrogatif.
pub(super) fn dem_product(rng: &mut Rng, np: &str, of: &str, tail: &str) -> (String, bool) {
    let np = if np.contains("{of}") {
        np.replace("{of}", of)
    } else {
        format!("{np} {of}")
    };
    let (verb, q) = *rng.pick(DEM_PRODUCT_VERBS);
    let body = verb.replace("{np}", &np).replace("{de}", &de_np(&np));
    (format!("{body}{tail}"), q)
}

/// « Fais la carte des pentes du MNT en pourcentage », « Détermine la déclivité du terrain en
/// degrés » : `terrain.slope` (`SLOPE_WORDS`) sur le `source` du MNT, l'unité telle qu'écrite.
pub(super) fn pente(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let (unit, unit_text) = slope_unit(rng);
    let of = dem_words(rng, &dem);
    // Jamais « Calcule » : « Calcule la pente du terrain en pourcentage » et « Calcule
    // l'inclinaison du MNT en degrés » sont des phrases de mesure (`training/tests/recouvrement.rs`).
    let np = pick_str(rng, SLOPE_WORDS);
    // « les pentes … exprimées en degrés » : le participe s'accorde au pluriel.
    let unit_text = if np.starts_with("les ") {
        unit_text.replace("exprimée", "exprimées")
    } else {
        unit_text.to_string()
    };
    let (body, q) = dem_product(rng, np, &of, &format!(" {unit_text}"));
    // « Donne-moi les pentes … exprimées en … » est une tournure d'une barre (relevé de 5.54,
    // lot 2) : le participe y devient « calculées », sans tirage de plus.
    let body = if body.starts_with("donne-moi les pentes ") {
        body.replace(" exprimées en ", " calculées en ")
    } else {
        body
    };
    let request = finish(rng, &body, q, true);
    let expected = calls(vec![json!({"command": "terrain.slope",
        "params": {"dem": dem.source, "unit": unit}})]);
    Some(example("pente", b, rng, request, expected))
}

/// « Y a-t-il une ligne de vue entre A et B, œil à 2 m » : `terrain.line_of_sight`, deux
/// points écrits (chacun avec son système), hauteurs seulement si elles sont écrites.
/// L'observateur est le point « depuis » ou le premier nommé ; jamais `terrain.viewshed`.
/// Séance 2 de 5.54 (l'« aimant » du champ de vision) : « voit-on B depuis A », « B est-il visible de A », la
/// hauteur de la cible plus souvent écrite, et une fois sur trois l'observateur, la cible ou les
/// deux écrits dans un autre système que le MNT (`foreign_point`), recopiés tels qu'écrits : le
/// noyau les convertit vers le système du MNT (11.22, comme `champ_de_vision_cumule` et
/// `chemin_moindre_cout`).
pub(super) fn ligne_de_vue(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    // Une fois sur trois, l'observateur, la cible ou les deux dans un autre système que le MNT
    // (`foreign_point` : WGS84, autre fuseau UTM, Lambert-93 sur un MNT en UTM).
    let (a, c) = match rng.below(9) {
        0 => (foreign_point(rng, epsg)?, terrain_point(rng, epsg)?),
        1 => (terrain_point(rng, epsg)?, foreign_point(rng, epsg)?),
        2 => (foreign_point(rng, epsg)?, foreign_point(rng, epsg)?),
        _ => (terrain_point(rng, epsg)?, terrain_point(rng, epsg)?),
    };
    if a.point == c.point {
        return None;
    }
    let (pa, pc) = (&a.place, &c.place);
    let du_a = pa.replacen("le point", "du point", 1);
    let w = pick_str(rng, LINE_OF_SIGHT_WORDS);
    let (body, q) = match rng.below(10) {
        6 => (format!("Voit-on {pc} depuis {pa}"), true),
        7 => (format!("{pc} est-il visible {du_a}"), true),
        8 => (format!("Depuis {pa}, voit-on {pc}"), true),
        9 => (format!("{pc} se voit-il depuis {pa}"), true),
        0 => {
            // « une ligne de vue », « une vue directe », « intervisibilité » sans article.
            let some = w.replacen("la ", "une ", 1).replacen("l'", "", 1);
            (format!("Y a-t-il {some} entre {pa} et {pc}"), true)
        }
        1 => (format!("Vérifie si {pc} est visible depuis {pa}"), false),
        2 => {
            let verb = pick_str(rng, &["calcule", "vérifie", "teste", "contrôle"]);
            (format!("{verb} {w} entre {pa} et {pc}"), false)
        }
        3 => (format!("Est-ce qu'on voit {pc} depuis {pa}"), true),
        4 => (format!("Calcule {w} {du_a} vers {pc}"), false),
        _ => (
            format!(
                "Trace le profil de visibilité {du_a} jusqu'au point {}",
                &pc["le point ".len()..]
            ),
            false,
        ),
    };
    let mut body = body;
    let mut params = json!({"dem": dem.source, "observer": a.point, "target": c.point});
    if rng.chance(1, 4) {
        // Une hauteur pour les deux bouts (second essai de 11.23, constat S21 : « 2 m de
        // hauteur de chaque côté » perdait la hauteur de la cible).
        let (h, text) = both_heights_clause(rng);
        body.push_str(&text);
        params["observer_height"] = h.clone();
        params["target_height"] = h;
    } else {
        if rng.chance(1, 2) {
            let (h, text) = eye_clause(rng);
            body.push_str(&text);
            params["observer_height"] = h;
        }
        // La hauteur de la cible une fois sur deux (une sur trois avant la séance 2 de 5.54).
        if rng.chance(1, 2) {
            let (h, text) = target_clause(rng, false);
            body.push_str(&text);
            params["target_height"] = h;
        }
    }
    if rng.chance(1, 4) {
        body.push_str(&format!(
            ", sur {}",
            dem_words(rng, &dem)
                .replacen("du ", "le ", 1)
                .replacen("de la ", "la ", 1)
        ));
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "terrain.line_of_sight", "params": params}),
    ]);
    Some(example("ligne_de_vue", b, rng, request, expected))
}

/// « Calcule le champ de vision depuis le point ... (UTM 31N) sur 2 km » :
/// `terrain.viewshed`, le point écrit dans le système du MNT, hauteurs et rayon seulement
/// s'ils sont écrits.
pub(super) fn champ_de_vision(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let o = terrain_point(rng, epsg)?;
    // Constat de 11.16 (S20) : un lieu nommé suivi de ses coordonnées écrites (« le château
    // d'eau de Thiais (652 000 ; 6 862 000, Lambert-93) ») est un point, jamais une question.
    let named = if rng.chance(1, 6) {
        Some(format!("{}{}", named_viewpoint(rng), o.coords))
    } else {
        None
    };
    let p = named.as_ref().unwrap_or(&o.place);
    // 5.41 : le rayon écrit avant le point, « dans un rayon de 800 m autour du point ».
    let early = rng.chance(1, 4).then(|| radius_words(rng));
    let (mut body, q) = if let Some((_, d)) = &early {
        let du_p = de_np(p);
        match rng.below(3) {
            0 => (
                format!("Montre ce qu'on voit dans un rayon de {d} autour {du_p}"),
                false,
            ),
            1 => (
                format!("Calcule la visibilité dans un rayon de {d} autour {du_p}"),
                false,
            ),
            _ => (
                format!("Dans un rayon de {d} autour {du_p}, quelles zones sont visibles"),
                true,
            ),
        }
    } else {
        match rng.below(7) {
            0 => (format!("Quelles zones sont visibles depuis {p}"), true),
            1 => (format!("Qu'est-ce qui est visible depuis {p}"), true),
            2 => (format!("Détermine ce qu'on voit depuis {p}"), false),
            3 => (format!("Fais une analyse de visibilité depuis {p}"), false),
            4 => (format!("Montre la zone vue depuis {p}"), false),
            _ => {
                let w = pick_str(rng, VIEWSHED_WORDS);
                let verb = pick_str(rng, &["calcule", "détermine", "montre", "cartographie"]);
                (format!("{verb} {w} depuis {p}"), false)
            }
        }
    };
    let mut params = json!({"dem": dem.source, "observer": o.point});
    if let Some((r, _)) = early {
        params["radius"] = r;
    }
    if rng.chance(1, 2) {
        let (h, text) = eye_clause(rng);
        body.push_str(&text);
        params["observer_height"] = h;
    }
    if rng.chance(1, 6) {
        let (h, text) = target_clause(rng, true);
        body.push_str(&text);
        params["target_height"] = h;
    }
    if params.get("radius").is_none() && rng.chance(1, 2) {
        let (r, text) = radius_clause(rng);
        body.push_str(&text);
        params["radius"] = r;
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "terrain.viewshed", "params": params}),
    ]);
    Some(example("champ_de_vision", b, rng, request, expected))
}

// -- dérivés du MNT (11.12, lot 2a) -------------------------------------------
//
// Bâtis sur le MNT de l'inventaire synthétique, comme `pente` et `champ_de_vision` : le MNT
// désigné par sa `source`, tout nombre du plan écrit dans la demande, un paramètre facultatif
// seulement s'il est écrit.

/// « Calcule l'exposition des versants du MNT » : `terrain.aspect` sur le `source` du MNT.
pub(super) fn exposition(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let of = dem_words(rng, &dem);
    // Constat de 11.16 (A01) : l'orientation des pentes, dite sans le mot « exposition », est
    // une exposition, jamais une pente reclassée.
    let (body, q) = match rng.below(10) {
        0..=3 => {
            let np = pick_str(rng, ASPECT_WORDS);
            dem_product(rng, np, &of, "")
        }
        4 => (format!("Vers où sont tournés les versants {of}"), true),
        5 => (
            format!("Dans quelle direction regardent les pentes {of}"),
            true,
        ),
        6 => (format!("Vers où sont orientées les pentes {of}"), true),
        7 => (format!("Quelle est l'orientation des pentes {of}"), true),
        _ => (
            format!("Dans quel sens les pentes {of} sont-elles tournées"),
            true,
        ),
    };
    let request = finish(rng, &body, q, true);
    let expected = calls(vec![
        json!({"command": "terrain.aspect", "params": {"dem": dem.source}}),
    ]);
    Some(example("exposition", b, rng, request, expected))
}

/// Les directions d'où vient le soleil, rapportées au nord du quadrillage : nommées avec leur
/// azimut écrit, jamais un azimut à calculer.
pub(super) const SUN_DIRECTIONS: &[(f64, &str)] = &[
    (45.0, "au nord-est"),
    (90.0, "à l'est"),
    (135.0, "au sud-est"),
    (180.0, "au sud"),
    (225.0, "au sud-ouest"),
    (270.0, "à l'ouest"),
    (315.0, "au nord-ouest"),
];
pub(super) const SUN_ALTITUDES: &[f64] = &[20.0, 30.0, 35.0, 45.0, 60.0];
pub(super) const Z_FACTORS: &[(f64, &str)] = &[(1.5, "1,5"), (2.0, "2"), (3.0, "3"), (5.0, "5")];

/// « Ombrage du MNT, soleil à l'ouest (azimut 270°), hauteur du soleil 30° » :
/// `terrain.hillshade`, azimut, hauteur et exagération seulement s'ils sont écrits, en degrés ou
/// en grades (tous les angles d'une demande dans la même unité).
pub(super) fn ombrage(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let of = dem_words(rng, &dem);
    let (mut body, q) = if rng.chance(1, 6) {
        (format!("Peux-tu ombrer le relief {of}"), true)
    } else {
        let w = pick_str(rng, HILLSHADE_WORDS);
        let verb = pick_str(rng, hillshade_verbs(w));
        if w.ends_with(" du relief") {
            (format!("{verb} {w} à partir {of}"), false)
        } else {
            (format!("{verb} {w} {of}"), false)
        }
    };
    let gon = rng.chance(1, 4);
    let mut params = json!({"dem": dem.source});
    if rng.chance(1, 2) {
        let (deg, dir) = *rng.pick(SUN_DIRECTIONS);
        let (angle, t) = angle_words(rng, gon, deg);
        body.push_str(&match rng.below(3) {
            0 => format!(", soleil {dir} (azimut {t})"),
            1 => format!(", lumière venant de l'azimut {t}"),
            _ => format!(", éclairage à l'azimut {t}"),
        });
        params["sun_azimuth"] = angle;
    }
    if rng.chance(1, 2) {
        let deg = *rng.pick(SUN_ALTITUDES);
        let (angle, t) = angle_words(rng, gon, deg);
        body.push_str(&match rng.below(3) {
            0 => format!(", soleil à {t} au-dessus de l'horizon"),
            1 => format!(", hauteur du soleil {t}"),
            _ => format!(" avec un soleil élevé de {t}"),
        });
        params["sun_altitude"] = angle;
    }
    if rng.chance(1, 3) {
        let (z, t) = *rng.pick(Z_FACTORS);
        body.push_str(&match rng.below(3) {
            0 => format!(", exagération verticale de {t}"),
            1 => format!(", facteur z de {t}"),
            _ => format!(" avec une exagération du relief de {t}"),
        });
        params["z_factor"] = if z.fract() == 0.0 {
            json!(z as u64)
        } else {
            json!(z)
        };
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "terrain.hillshade", "params": params}),
    ]);
    Some(example("ombrage", b, rng, request, expected))
}

/// « A, B et C » : des lieux énumérés, le dernier après « et ».
pub(super) fn enumerate(places: &[String]) -> String {
    match places.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, head)) => format!("{} et {last}", head.join(", ")),
        None => String::new(),
    }
}

/// « Combien de ces points voient chaque endroit : A, B et C » : `terrain.viewshed_cumulative`,
/// deux à six points écrits dans le système du MNT (chacun avec son système ; deux à quatre avant
/// 5.54, lot 2), hauteurs et rayon seulement s'ils sont écrits, comme `champ_de_vision`. Depuis
/// 5.54, lot 2 (leçon de la remesure), plus de tournures de décompte (« pour chaque endroit,
/// depuis combien de points… », « le nombre d'observateurs qui voient chaque zone »).
pub(super) fn champ_de_vision_cumule(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let n = rng.range(2, 6) as usize;
    // Une fois sur cinq, les points sont écrits dans un autre système : recopiés tels quels, le
    // noyau convertit chacun (11.22 ; la question du système de 11.12 est retirée en 11.23).
    let foreign = rng.chance(1, 5);
    let mut points = Vec::with_capacity(n);
    let mut places = Vec::with_capacity(n);
    for _ in 0..n {
        let o = if foreign {
            foreign_point(rng, epsg)?
        } else {
            terrain_point(rng, epsg)?
        };
        points.push(o.point);
        places.push(o.place);
    }
    let pts = enumerate(&places);
    let (mut body, q) = match rng.below(10) {
        0 => (
            format!("Combien de ces points voient chaque endroit : {pts}"),
            true,
        ),
        6 => (
            format!(
                "Pour chaque endroit du terrain, indique depuis combien de points il est visible \
                 parmi {pts}"
            ),
            false,
        ),
        7 => (
            format!("Fais le décompte, cellule par cellule, des points d'où chaque endroit est visible, parmi {pts}"),
            false,
        ),
        8 => (
            format!("Donne le nombre de points qui voient chaque zone, parmi {pts}"),
            false,
        ),
        9 => (
            format!("Depuis combien de ces points voit-on chaque endroit : {pts}"),
            true,
        ),
        1 | 2 => {
            let w = pick_str(rng, CUMULATIVE_VIEWSHED_WORDS);
            let verb = pick_str(rng, &["calcule", "fais", "détermine", "cartographie"]);
            (format!("{verb} {w} depuis {pts}"), false)
        }
        3 => (
            format!(
                "Compte, pour chaque endroit du terrain, combien de points le voient parmi {pts}"
            ),
            false,
        ),
        4 => (
            format!("Quelles zones sont vues depuis {pts}, et par combien de ces points"),
            true,
        ),
        _ => (
            format!("Superpose les champs de vision depuis {pts}"),
            false,
        ),
    };
    let mut params = json!({"dem": dem.source, "observers": points});
    if rng.chance(1, 2) {
        let (h, text) = eye_clause(rng);
        body.push_str(&text);
        params["observer_height"] = h;
    }
    if rng.chance(1, 6) {
        let (h, text) = target_clause(rng, true);
        body.push_str(&text);
        params["target_height"] = h;
    }
    if rng.chance(1, 2) {
        let (r, text) = radius_clause(rng);
        body.push_str(&text);
        params["radius"] = r;
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "terrain.viewshed_cumulative", "params": params}),
    ]);
    Some(example("champ_de_vision_cumule", b, rng, request, expected))
}

/// Un champ de vision cumulé depuis une référence MGRS, puis l'export PDF carroyé (5.61, tiré de
/// la démonstration de 11.14) : `coord.convert` (MGRS vers WGS84), `data.transform_point` (le
/// point WGS84 vers le système du MNT), `terrain.viewshed_cumulative` (`observers` =
/// `["step:2.point"]`, le point reprojeté, jamais une couche : `data.reproject` n'est pas la
/// bonne commande) et `layout.export_pdf` (A3, carroyage projeté d'un kilomètre). Les tournures
/// ne reprennent aucune phrase des recettes tenues.
pub(super) fn mgrs_vers_vision_cumulee_pdf(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let mut steps = Vec::new();
    let (place, observer) = foreign_terrain_point(rng, epsg, true, &mut steps)?;
    // L'observateur : la référence, reprojetée sur le système du MNT avant le calcul.
    let w = pick_str(rng, CUMULATIVE_VIEWSHED_WORDS);
    // Deux fois sur trois, la phrase dit elle-même la conversion puis la reprojection du point
    // (5.61, lot 3) : « reprojette-le » désigne un point, donc `data.transform_point`, jamais la
    // reprojection d'une couche (`data.reproject`), que le modèle choisissait.
    let mut body = if rng.chance(2, 3) {
        let head = match rng.below(6) {
            0 => format!("Passe {place} en WGS84, puis reprojette-le dans le système du MNT"),
            1 => format!("Convertis {place} en WGS84 et reprojette ce point vers le système de coordonnées du MNT"),
            2 => format!("Transforme {place} en WGS84, reprojette ensuite le point sur le système du MNT"),
            3 => format!("Écris {place} en WGS84 puis reprojette-le dans le système du MNT"),
            4 => format!("Convertis {place} en degrés WGS84, puis reprojette ce point dans le système de la couche MNT"),
            _ => format!("Prends {place}, convertis-le en WGS84 puis reprojette-le vers le système du MNT"),
        };
        let then = match rng.below(4) {
            0 => format!("établis {w} depuis ce point"),
            1 => format!("trace {w} à partir de ce point"),
            2 => format!("prépare {w} avec ce point comme observateur"),
            _ => format!("détermine {w} depuis ce point"),
        };
        format!("{head}, {then}")
    } else {
        match rng.below(6) {
            0 => format!("Établis {w} à partir de {place}"),
            1 => format!("Trace {w} pour un observateur situé sur {place}"),
            2 => format!("Je veux {w} d'un observateur placé sur {place}"),
            3 => format!("Prépare {w} en partant de {place}"),
            4 => format!("Pour {place}, détermine {w}"),
            _ => format!("Donne-moi {w} dont l'observateur est {a}", a = a_np(&place)),
        }
    };
    let mut params = json!({"dem": dem.source, "observers": [observer]});
    if rng.chance(1, 2) {
        let (h, text) = eye_clause(rng);
        body.push_str(&text);
        params["observer_height"] = h;
    }
    if rng.chance(1, 2) {
        let (r, text) = radius_clause(rng);
        body.push_str(&text);
        params["radius"] = r;
    }
    let code = b.project_utm(rng, true)?;
    let tail = match rng.below(5) {
        0 => ", puis exporte la carte en PDF A3 avec un carroyage UTM kilométrique",
        1 => " et sors-en une carte PDF en A3 avec un quadrillage UTM au kilomètre",
        2 => ", ensuite imprime la carte en PDF au format A3 avec une grille UTM de 1 km",
        3 => " ; fais-en un PDF A3 carroyé en UTM tous les 1 km",
        _ => ", et génère le PDF de la carte en A3 avec un carroyage UTM tous les kilomètres",
    };
    body.push_str(tail);
    let request = finish(rng, &body, false, false);
    steps.push(json!({"command": "terrain.viewshed_cumulative", "params": params}));
    steps.push(json!({"command": "layout.export_pdf", "params": {
        "title": "Carte du projet",
        "page_size": "a3",
        "grid": {"kind": "projected", "epsg": code, "interval": {"value": 1, "unit": "km"}}}}));
    Some(example(
        "mgrs_vers_vision_cumulee_pdf",
        b,
        rng,
        request,
        calls(steps),
    ))
}

pub(super) const PROMINENCES: &[u64] = &[5, 10, 20, 30, 50];
pub(super) const PEAK_SPACINGS: &[(u64, &str)] = &[
    (100, "m"),
    (200, "m"),
    (250, "m"),
    (500, "m"),
    (1, "km"),
    (2, "km"),
];

/// « Les 10 sommets les plus hauts du MNT, proéminence d'au moins 20 m » : `terrain.peaks`,
/// nombre de sommets, proéminence et écart seulement s'ils sont écrits.
pub(super) fn points_hauts(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let of = dem_words(rng, &dem);
    let mut params = json!({"dem": dem.source});
    let (mut body, q) = if rng.chance(1, 2) {
        // De 2 à 100 : « le sommet le plus haut » ne dirait pas le nombre 1.
        let n = if rng.chance(1, 5) {
            *rng.pick(&[50u64, 75, 100])
        } else {
            rng.range(2, 30)
        };
        params["max_count"] = json!(n);
        let w = pick_str(rng, PEAK_WORDS);
        // « les 10 sommets les plus hauts », jamais « les 10 points les plus hauts » (PK2).
        let counted = if w == "les sommets" && rng.chance(1, 2) {
            format!("les {n} sommets les plus hauts")
        } else {
            w.replacen("les ", &format!("les {n} "), 1)
        };
        match rng.below(4) {
            0 => (format!("Quels sont {counted} {of}"), true),
            _ => {
                let verb = pick_str(rng, &["trouve", "liste", "repère", "localise"]);
                (format!("{verb} {counted} {of}"), false)
            }
        }
    } else {
        let w = pick_str(rng, PEAK_WORDS);
        match rng.below(4) {
            0 => (format!("Quels sont {w} {of}"), true),
            _ => {
                let verb = pick_str(rng, &["trouve", "liste", "repère", "localise"]);
                (format!("{verb} {w} {of}"), false)
            }
        }
    };
    if rng.chance(1, 2) {
        let p = *rng.pick(PROMINENCES);
        body.push_str(&match rng.below(3) {
            0 => format!(", proéminence d'au moins {p} m"),
            1 => format!(" dont la proéminence dépasse {p} m"),
            _ => format!(" avec une proéminence minimale de {p} m"),
        });
        params["min_prominence"] = json!({"value": p, "unit": "m"});
    }
    if rng.chance(1, 3) {
        let (d, unit) = *rng.pick(PEAK_SPACINGS);
        body.push_str(&match rng.below(3) {
            0 => format!(", espacés d'au moins {d} {unit}"),
            1 => format!(", distants d'au moins {d} {unit} les uns des autres"),
            _ => format!(", séparés d'au moins {d} {unit}"),
        });
        params["min_distance"] = json!({"value": d, "unit": unit});
    }
    let request = finish(rng, &body, q, true);
    let expected = calls(vec![json!({"command": "terrain.peaks", "params": params})]);
    Some(example("points_hauts", b, rng, request, expected))
}

/// « Où la pente dépasse-t-elle 15 % » : `terrain.slope` dans l'unité du seuil, puis
/// `raster.reclassify` sur `step:1`. « dépasse, plus de n » → `{min: n, value: 1}` ; « sous,
/// moins de n » → `{max: n, value: 1}` (une cellule hors classe devient NoData : c'est la
/// sélection). Deux ou trois classes : valeurs 1, 2, 3 dans l'ordre, bornes contiguës.
pub(super) fn pente_seuil(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let degrees = rng.chance(1, 2);
    let unit = if degrees { "degrees" } else { "percent" };
    let sym = if !degrees {
        " %"
    } else if rng.chance(1, 2) {
        "°"
    } else {
        " degrés"
    };
    let u = |n: u64| format!("{n}{sym}");
    let values: &[u64] = if degrees {
        &[5, 10, 15, 20, 30, 35, 45]
    } else {
        &[2, 5, 10, 15, 20, 30, 50]
    };
    let of = if rng.chance(1, 2) {
        format!(" {}", dem_words(rng, &dem))
    } else {
        String::new()
    };
    let (body, q, classes) = match rng.below(3) {
        0 => {
            let n = *rng.pick(values);
            let t = u(n);
            let (body, q) = match rng.below(5) {
                // `training/tests/recouvrement.rs` a relevé une collision de ce gabarit avec
                // une phrase des essais réels : le terrain s'y dit « du MNT » (11.23).
                0 if of == " du terrain" => {
                    (format!("Où la pente du MNT dépasse-t-elle {t}"), true)
                }
                0 => (format!("Où la pente{of} dépasse-t-elle {t}"), true),
                1 => (
                    format!("Montre les zones où la pente{of} est supérieure à {t}"),
                    false,
                ),
                2 => (
                    format!("Garde seulement les secteurs dont la pente fait plus de {t}"),
                    false,
                ),
                3 => (
                    format!("Quelles surfaces{of} ont une pente de plus de {t}"),
                    true,
                ),
                _ => (
                    format!("Repère les terrains en pente de plus de {t}"),
                    false,
                ),
            };
            (body, q, json!([{"min": n, "value": 1}]))
        }
        1 => {
            let n = *rng.pick(values);
            let t = u(n);
            let (body, q) = match rng.below(4) {
                0 => (
                    format!("Sélectionne les endroits{of} où la pente reste sous {t}"),
                    false,
                ),
                1 => (format!("Où la pente{of} est-elle inférieure à {t}"), true),
                2 => (format!("Montre les zones de pente de moins de {t}"), false),
                _ => (
                    format!("Garde seulement les secteurs{of} dont la pente est sous {t}"),
                    false,
                ),
            };
            (body, q, json!([{"max": n, "value": 1}]))
        }
        _ => {
            let i = rng.below(values.len() - 1);
            let a = values[i];
            if rng.chance(1, 2) {
                let (ta, body) = (u(a), rng.below(3));
                let body = match body {
                    0 => format!(
                        "Classe les pentes{of} en deux catégories : moins de {ta} et plus de {ta}"
                    ),
                    1 => {
                        format!("Sépare les pentes{of} de moins de {ta} de celles de plus de {ta}")
                    }
                    _ => format!(
                        "Reclasse la pente{of} en deux classes, sous {ta} et au-dessus de {ta}"
                    ),
                };
                (
                    body,
                    false,
                    json!([{"max": a, "value": 1}, {"min": a, "value": 2}]),
                )
            } else {
                let c = values[rng.range((i + 1) as u64, (values.len() - 1) as u64) as usize];
                let (ta, tc) = (u(a), u(c));
                let body = match rng.below(3) {
                    0 => format!("Classe les pentes{of} en moins de {ta}, de {ta} à {tc} et plus de {tc}"),
                    1 => format!("Reclasse la pente{of} en trois classes : sous {ta}, entre {ta} et {tc}, au-delà de {tc}"),
                    _ => format!("Découpe la pente{of} en trois catégories : moins de {ta}, {ta} à {tc}, plus de {tc}"),
                };
                (
                    body,
                    false,
                    json!([{"max": a, "value": 1}, {"min": a, "max": c, "value": 2},
                        {"min": c, "value": 3}]),
                )
            }
        }
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![
        json!({"command": "terrain.slope", "params": {"dem": dem.source, "unit": unit}}),
        json!({"command": "raster.reclassify",
            "params": {"raster": "step:1", "classes": classes}}),
    ]);
    Some(example("pente_seuil", b, rng, request, expected))
}

// -- coût de déplacement (11.12, lot 2b-1) ----------------------------------
//
// Le raster de coût est apporté par l'utilisateur : un raster `cout` de l'inventaire, cité par
// sa `source` comme le MNT. Jamais le MNT ni un de ses dérivés pris comme coût : sans raster de
// coût, on le demande. Les points sont écrits dans le système du raster, chacun avec le sien.

/// « sur le raster de coût », « sur la couche « Friction » » : le raster de coût est désigné,
/// jamais « le terrain » (le MNT peut être là en distraction).
pub(super) fn cost_words(rng: &mut Rng, cost: &Layer) -> String {
    match rng.below(4) {
        0 => "sur le raster de coût".to_string(),
        1 => format!("sur la couche « {} »", cost.name),
        2 => "avec le raster de coût".to_string(),
        _ => "sur le raster de coût de déplacement".to_string(),
    }
}

/// Le raster de coût cité, dans le système `epsg`, et parfois le MNT en distraction.
pub(super) fn cost_inventory(rng: &mut Rng, b: &mut Builder, epsg: u32) -> Layer {
    if rng.chance(1, 3) {
        b.add(rng, "mnt", &[], &[], &[]);
    }
    b.add_raster(rng, "cout", epsg)
}

/// « Calcule le coût de déplacement cumulé depuis A, B et C sur le raster de coût » :
/// `terrain.cost_distance`, une à trois sources écrites dans le système du raster de coût,
/// dans l'ordre écrit. Un lieu nommé sans coordonnées devient la question du point.
pub(super) fn cout_cumule(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let cost = cost_inventory(rng, &mut b, epsg);
    let on = cost_words(rng, &cost);
    let named = rng.chance(1, 6);
    // Sans lieu nommé, une fois sur cinq, les sources sont dans un autre système : recopiées
    // telles quelles, le noyau convertit chacune (11.22 ; plus de question depuis 11.23).
    let foreign = !named && rng.chance(1, 5);
    let n = rng.range(1, 3) as usize;
    let mut points = Vec::with_capacity(n);
    let mut places = Vec::with_capacity(n + 1);
    for _ in 0..n {
        let o = if foreign {
            foreign_point(rng, epsg)?
        } else {
            terrain_point(rng, epsg)?
        };
        points.push(o.point);
        places.push(o.place);
    }
    let place = named.then(|| named_viewpoint(rng));
    if let Some(p) = &place {
        // Le lieu nommé seul, ou parmi des points écrits : aucun plan ne le devine.
        if rng.chance(1, 2) {
            places.clear();
        }
        let at = rng.below(places.len() + 1);
        places.insert(at, p.clone());
    }
    let pts = enumerate(&places);
    let (body, q) = match rng.below(6) {
        0 => (
            format!("Calcule le coût de déplacement cumulé depuis {pts} {on}"),
            false,
        ),
        1 => (
            format!("Fais la carte du coût cumulé depuis {pts}, {on}"),
            false,
        ),
        2 => (
            format!("Quel est l'effort cumulé pour rejoindre chaque endroit depuis {pts}, {on}"),
            true,
        ),
        3 => (
            format!("Calcule la distance de coût depuis {pts} {on}"),
            false,
        ),
        4 => (
            format!("Produis le raster de coût cumulé {on}, avec pour départ {pts}"),
            false,
        ),
        _ => (
            format!(
                "Combien coûte, en friction cumulée, l'accès à chaque cellule depuis {pts} {on}"
            ),
            true,
        ),
    };
    let request = finish(rng, &body, q, false);
    let expected = match &place {
        Some(p) => question(point_question(rng, p)),
        None => calls(vec![json!({"command": "terrain.cost_distance",
            "params": {"cost": cost.source, "sources": points}})]),
    };
    Some(example("cout_cumule", b, rng, request, expected))
}

/// « Trace le chemin de moindre coût du point A au point B sur le raster de coût » :
/// `terrain.least_cost_path`, départ et arrivée écrits dans le système du raster de coût, dans
/// l'ordre écrit. Un seul point écrit, l'autre nommé : la question du point. Aucun raster de
/// coût dans l'inventaire (le MNT seul, ou rien) : la question du raster, jamais le MNT.
pub(super) fn chemin_moindre_cout(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let roll = rng.below(6);
    if roll == 0 {
        return cout_absent(rng, b, epsg);
    }
    let cost = cost_inventory(rng, &mut b, epsg);
    let on = cost_words(rng, &cost);
    let a = terrain_point(rng, epsg)?;
    let c = terrain_point(rng, epsg)?;
    let place = (roll == 1).then(|| named_viewpoint(rng));
    // Sans lieu nommé, une fois sur trois, le départ est écrit dans un autre système, et
    // l'arrivée aussi une fois sur deux : recopiés tels qu'écrits, le noyau les convertit
    // (11.22). Une référence MGRS (une fois sur quatre, alors pour les deux points) garde
    // `coord.convert` puis `data.transform_point`, et la commande prend `step:k.point`.
    let mut steps = Vec::new();
    let (mut a_place, mut start, mut c_place, mut end) = (
        a.place.clone(),
        a.point.clone(),
        c.place.clone(),
        c.point.clone(),
    );
    if place.is_none() && rng.chance(1, 3) {
        let mgrs = rng.chance(1, 4);
        (a_place, start) = foreign_terrain_point(rng, epsg, mgrs, &mut steps)?;
        if mgrs || rng.chance(1, 2) {
            (c_place, end) = foreign_terrain_point(rng, epsg, mgrs, &mut steps)?;
        }
    }
    let (pa, pc) = match &place {
        // Le lieu nommé au départ ou à l'arrivée.
        Some(p) if rng.chance(1, 2) => (p.clone(), c_place.clone()),
        Some(p) => (a_place.clone(), p.clone()),
        None => (a_place.clone(), c_place.clone()),
    };
    let from = de_np(&pa);
    let to = a_np(&pc);
    let (body, q) = match rng.below(6) {
        0 => (
            format!("Trace le chemin de moindre coût {from} {to}, {on}"),
            false,
        ),
        1 => (
            format!("Quel est le chemin le moins coûteux pour aller {from} {to}, {on}"),
            true,
        ),
        2 => (
            format!("Depuis {pa}, trouve le trajet de moindre effort jusqu'{to} {on}"),
            false,
        ),
        3 => (
            format!("Cherche le passage le moins coûteux {from} {to} {on}"),
            false,
        ),
        4 => (
            format!("Relie {pa} {to} par le chemin de moindre coût, {on}"),
            false,
        ),
        _ => (
            format!(
                "Calcule le chemin de moindre friction en partant {from} pour arriver {to} {on}"
            ),
            false,
        ),
    };
    let request = finish(rng, &body, q, false);
    // Une conversion MGRS au plan : son système d'arrivée se lit dans l'inventaire.
    let converted = !steps.is_empty();
    let expected = match &place {
        Some(p) => question(point_question(rng, p)),
        None => {
            steps.push(json!({"command": "terrain.least_cost_path",
                "params": {"cost": cost.source, "start": start, "end": end}}));
            calls(steps)
        }
    };
    let cost_source = cost.source.clone();
    let e = example("chemin_moindre_cout", b, rng, request, expected);
    // Le système d'arrivée se lit dans l'inventaire (celui du raster de coût).
    (!converted || raster_has_epsg(&e.inventory, &cost_source)).then_some(e)
}

/// Une demande de coût sans raster de coût dans l'inventaire : le MNT seul, ou aucun raster.
/// On demande d'ouvrir ou de nommer le raster de coût ; le MNT n'en tient jamais lieu.
pub(super) fn cout_absent(rng: &mut Rng, mut b: Builder, epsg: u32) -> Option<Example> {
    b.exclude("cout");
    if rng.chance(1, 2) {
        b.add_dem(rng, epsg);
    }
    let a = terrain_point(rng, epsg)?;
    let body = if rng.chance(1, 2) {
        let c = terrain_point(rng, epsg)?;
        match rng.below(2) {
            0 => format!(
                "Trace le chemin de moindre coût {} {}",
                de_np(&a.place),
                a_np(&c.place)
            ),
            _ => format!(
                "Cherche le passage le moins coûteux entre {} et {}",
                a.place, c.place
            ),
        }
    } else {
        match rng.below(2) {
            0 => format!("Calcule le coût de déplacement cumulé depuis {}", a.place),
            _ => format!("Fais la carte du coût cumulé depuis {}", a.place),
        }
    };
    let text = match rng.below(3) {
        0 => "Aucun raster de coût de déplacement n'est ouvert dans le projet : quel fichier de coût faut-il ouvrir ?".to_string(),
        1 => "Le projet ne contient pas de raster de coût. Peux-tu ouvrir le raster de coût de déplacement à utiliser, ou me dire lequel prendre ?".to_string(),
        _ => missing_layer_question(rng, theme("cout").of_none),
    };
    let request = finish(rng, &body, false, false);
    Some(example(
        "chemin_moindre_cout",
        b,
        rng,
        request,
        question(text),
    ))
}

// -- critères, masques et superposition (11.12, lot 2b-2) -------------------
//
// Les critères notés, les masques et les rasters bruts sont apportés par l'utilisateur : des
// rasters de l'inventaire, cités par leur `source` comme le MNT. Jamais le MNT, le raster de
// coût ni un dérivé du MNT comme critère ou masque, jamais une étape (`step:k`) en liste.

/// Lieux nommés sans coordonnées, d'où partirait une vue : aucune commande ne trouve un point
/// à partir d'un nom.
pub(super) fn named_viewpoint(rng: &mut Rng) -> String {
    let commune = *rng.pick(COMMUNES);
    match rng.below(5) {
        0 => format!("le clocher {}", de_place(commune)),
        1 => format!("le château d'eau {}", de_place(commune)),
        2 => format!("la mairie {}", de_place(commune)),
        3 => "le sommet de la colline".to_string(),
        _ => "le belvédère du parc".to_string(),
    }
}

/// La question qui demande le point manquant, en X, Y et système.
pub(super) fn point_question(rng: &mut Rng, place: &str) -> String {
    // « du clocher », « de la mairie » : jamais « de le ».
    let of_place = match place.strip_prefix("le ") {
        Some(rest) => format!("du {rest}"),
        None => format!("de {place}"),
    };
    match rng.below(4) {
        0 => format!(
            "Je n'ai pas les coordonnées {of_place} : peux-tu donner ce point en X et Y, avec son système de coordonnées ?"
        ),
        1 => format!(
            "Quelles sont les coordonnées {of_place} (X, Y et système, par exemple Lambert-93) ?"
        ),
        2 => "Il me faut le point en coordonnées : quelles sont ses valeurs X et Y, et dans quel système ?".to_string(),
        _ => cassini_core::point::GUARD_QUESTION.to_string(),
    }
}

/// Ce qui manque à une demande de terrain devient une question, jamais un plan deviné : le MNT
/// absent de l'inventaire, un point sans coordonnées, l'unité d'une pente.
pub(super) fn question_terrain(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let roll = rng.below(4);
    let (body, q, text) = if roll == 0 {
        // Aucun MNT (un raster de coût peut venir en distraction) : on demande d'ouvrir ou de
        // nommer le MNT.
        b.exclude("mnt");
        let epsg = terrain_epsg(rng);
        let (body, q) = match rng.below(3) {
            0 => {
                let (_, unit) = slope_unit(rng);
                (format!("Calcule les pentes du terrain {unit}"), false)
            }
            1 => {
                let p = terrain_point(rng, epsg)?;
                (
                    format!("Calcule le champ de vision depuis {}", p.place),
                    false,
                )
            }
            _ => {
                let (a, c) = (terrain_point(rng, epsg)?, terrain_point(rng, epsg)?);
                (
                    format!("Y a-t-il une ligne de vue entre {} et {}", a.place, c.place),
                    true,
                )
            }
        };
        let text = match rng.below(3) {
            0 => "Aucun modèle numérique de terrain n'est ouvert dans le projet : quel fichier MNT faut-il ouvrir ?".to_string(),
            1 => "Le projet ne contient pas de MNT. Peux-tu ouvrir le modèle numérique de terrain à utiliser, ou me dire lequel prendre ?".to_string(),
            _ => missing_layer_question(rng, theme("mnt").of_none),
        };
        (body, q, text)
    } else if roll == 1 {
        // Pente sans unité : degrés ou pourcentage, jamais une unité devinée.
        let epsg = terrain_epsg(rng);
        let dem = b.add_dem(rng, epsg);
        let of = dem_words(rng, &dem);
        let body = match rng.below(3) {
            0 => format!("Fais la carte des pentes {of}"),
            1 => format!("Calcule la pente {of}"),
            _ => format!("Génère un raster de pente à partir {of}"),
        };
        let text = match rng.below(2) {
            0 => "Dans quelle unité faut-il calculer la pente : en degrés ou en pourcentage ?",
            _ => "La pente en degrés ou en pourcentage ?",
        };
        (body, false, text.to_string())
    } else {
        // Un point sans coordonnées : un lieu nommé, ou une ligne de vue avec un seul point.
        let epsg = terrain_epsg(rng);
        b.add_dem(rng, epsg);
        let place = named_viewpoint(rng);
        let (body, q) = if roll == 2 {
            match rng.below(3) {
                0 => (format!("Calcule le champ de vision depuis {place}"), false),
                1 => (format!("Quelles zones sont visibles depuis {place}"), true),
                _ => (
                    format!("Fais une analyse de visibilité depuis {place}"),
                    false,
                ),
            }
        } else {
            let a = terrain_point(rng, epsg)?;
            match rng.below(3) {
                0 => (
                    format!("Y a-t-il une ligne de vue entre {} et {place}", a.place),
                    true,
                ),
                1 => (
                    format!("Vérifie si {place} est visible depuis {}", a.place),
                    false,
                ),
                _ => (
                    format!("Est-ce qu'on voit {} depuis {place}", a.place),
                    true,
                ),
            }
        };
        (body, q, point_question(rng, &place))
    };
    let request = finish(rng, &body, q, false);
    Some(example("question_terrain", b, rng, request, question(text)))
}

// -- conversion d'un raster (epic 10, entrée 30) ----------------------------
//
// `data.convert_raster` écrit en GeoTIFF un raster d'un autre format, que les commandes de
// terrain ne lisent pas sinon (AD-20). `assign_epsg` n'est posé que si la demande écrit le
// système (un ASCII Grid livré sans `.prj`) ; jamais une reprojection. Un MNT ouvert dans un
// autre format est converti avant la commande de terrain demandée, qui lit `step:1`.

/// La courbure terrestre écrite, désactivée : `curvature: false`.
pub(super) const NO_CURVATURE: &[&str] = &[
    ", sans tenir compte de la courbure",
    " sans tenir compte de la courbure terrestre",
    ", en ignorant la courbure de la Terre",
    ", courbure de la Terre ignorée",
    " sans correction de courbure",
    ", sans la courbure terrestre",
];

/// Coefficients de réfraction écrits (jamais celui par défaut, 0,13) : valeur et forme écrite.
pub(super) const REFRACTIONS: &[(f64, &str)] = &[
    (0.07, "0,07"),
    (0.1, "0,1"),
    (0.15, "0,15"),
    (0.2, "0,2"),
    (0.25, "0,25"),
];

/// Une réfraction écrite : valeur attendue et proposition. `with_curvature` : la courbure est dite
/// avec elle (« en tenant compte de la courbure et d'une réfraction de 0,2 ») et vaut `true`.
pub(super) fn refraction_clause(rng: &mut Rng, with_curvature: bool) -> (Value, String) {
    let (v, t) = *rng.pick(REFRACTIONS);
    let text = if with_curvature {
        match rng.below(2) {
            0 => format!(", en tenant compte de la courbure et d'une réfraction de {t}"),
            _ => format!(", avec la courbure terrestre et un coefficient de réfraction de {t}"),
        }
    } else {
        match rng.below(3) {
            0 => format!(", coefficient de réfraction {t}"),
            1 => format!(" avec une réfraction atmosphérique de {t}"),
            _ => format!(", réfraction {t}"),
        }
    };
    (json!(v), text)
}

/// Options écrites (leçon de la remesure : les options non par défaut écrites dans la phrase
/// étaient perdues). Un dégradé qui écrit au moins une option parmi sa méthode, son nombre de
/// classes et son dégradé (le nombre de classes seul depuis la séance 2 de 5.54 : « en 5 classes »
/// devenait un refus) ; ou un champ de vision qui écrit au moins deux réglages parmi les hauteurs, le
/// rayon, la courbure (« sans tenir compte de la courbure » → `curvature: false`) et la réfraction.
/// Toute option écrite est au plan, aucune autre.
pub(super) fn options_ecrites(rng: &mut Rng) -> Option<Example> {
    if rng.chance(1, 2) {
        options_degrade(rng)
    } else {
        options_champ_de_vision(rng)
    }
}

pub(super) fn options_degrade(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
    let def = *rng.pick(&number_fields(t));
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?.name.clone();
    let subject = def
        .label
        .strip_prefix("de ")
        .or_else(|| def.label.strip_prefix("d'"))?;
    let pl = t.noun.pl;
    let mut body = match rng.below(5) {
        0 => format!("Fais une carte en dégradé des {pl} d'après leur {subject}"),
        1 => format!("Colore la couche « {} » selon le champ {field}", layer.name),
        2 => format!("Mets les {pl} en dégradé de couleurs selon leur {subject}"),
        3 => format!("Applique un dégradé sur les {pl} en fonction de leur {subject}"),
        _ => format!("Classe les {pl} par {subject} et colore-les"),
    };
    // Au moins une option sur trois : méthode, nombre de classes, dégradé ; une seule, alors le
    // nombre de classes (`mask` 2, séance 2 de 5.54), sinon au moins deux.
    let mask = *rng.pick(&[2usize, 3, 5, 6, 7]);
    let mut params = json!({"layer_id": layer.id, "field": field});
    let mut clauses: Vec<String> = Vec::new();
    if mask & 1 != 0 {
        let (w, m) = *rng.pick(GRADUATED_METHODS);
        clauses.push(w.to_string());
        params["method"] = json!(m);
    }
    if mask & 2 != 0 {
        let n = rng.range(3, 9);
        clauses.push(
            (*rng.pick(&[" en {n} classes", ", {n} classes", " avec {n} classes"]))
                .replace("{n}", &n.to_string()),
        );
        params["class_count"] = json!(n);
    }
    if mask & 4 != 0 {
        let (w, r) = *rng.pick(GRADUATED_RAMPS);
        clauses.push(w.to_string());
        params["ramp"] = json!(r);
    }
    rng.shuffle(&mut clauses);
    // La première option collée à la tête, les suivantes séparées par une virgule (« … en bleus,
    // en quantiles, en 5 classes »).
    for (i, c) in clauses.iter().enumerate() {
        let c = c.trim_start_matches(',').trim();
        body.push_str(if i == 0 { " " } else { ", " });
        body.push_str(c);
    }
    let request = finish(rng, &body, false, true);
    Some(example(
        "options_ecrites",
        b,
        rng,
        request,
        calls(vec![
            json!({"command": "map.graduated_style", "params": params}),
        ]),
    ))
}

pub(super) fn options_champ_de_vision(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let dem = b.add_dem(rng, epsg);
    let o = terrain_point(rng, epsg)?;
    let p = &o.place;
    let (mut body, q) = match rng.below(5) {
        0 => (format!("Calcule le champ de vision depuis {p}"), false),
        1 => (format!("Quelles zones sont visibles depuis {p}"), true),
        2 => (format!("Détermine le bassin visuel depuis {p}"), false),
        3 => (format!("Fais l'analyse de visibilité depuis {p}"), false),
        _ => (format!("Montre ce qu'on voit depuis {p}"), false),
    };
    let mut params = json!({"dem": dem.source, "observer": o.point});
    // Courbure désactivée une fois sur deux ; sinon, une réfraction écrite, avec ou sans la
    // courbure dite. Au moins deux réglages écrits en tout.
    let curvature_off = rng.chance(1, 2);
    let refraction = !curvature_off && rng.chance(2, 3);
    let mut clauses: Vec<String> = Vec::new();
    if curvature_off {
        clauses.push((*rng.pick(NO_CURVATURE)).to_string());
        params["curvature"] = json!(false);
    }
    // La courbure dite seule (« en tenant compte de la courbure terrestre ») : `curvature: true`.
    if !curvature_off && !refraction && rng.chance(1, 2) {
        clauses.push(
            (*rng.pick(&[
                ", en tenant compte de la courbure terrestre",
                " avec la courbure de la Terre",
            ]))
            .to_string(),
        );
        params["curvature"] = json!(true);
    }
    if refraction {
        let with_curvature = rng.chance(1, 3);
        let (r, text) = refraction_clause(rng, with_curvature);
        clauses.push(text);
        params["refraction"] = r;
        if with_curvature {
            params["curvature"] = json!(true);
        }
    }
    let mut eye = rng.chance(1, 2);
    let mut radius = rng.chance(1, 2);
    let target = rng.chance(1, 4);
    if clauses.len() + usize::from(eye) + usize::from(radius) + usize::from(target) < 2 {
        eye = true;
        radius = true;
    }
    if eye {
        let (h, text) = eye_clause(rng);
        clauses.push(text);
        params["observer_height"] = h;
    }
    if target {
        let (h, text) = target_clause(rng, false);
        clauses.push(text);
        params["target_height"] = h;
    }
    if radius {
        let (r, text) = radius_clause(rng);
        clauses.push(text);
        params["radius"] = r;
    }
    rng.shuffle(&mut clauses);
    for c in &clauses {
        body.push_str(c);
    }
    let request = finish(rng, &body, q, false);
    Some(example(
        "options_ecrites",
        b,
        rng,
        request,
        calls(vec![
            json!({"command": "terrain.viewshed", "params": params}),
        ]),
    ))
}
