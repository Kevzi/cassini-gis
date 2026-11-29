//! Familles de coordonnées : conversions, reprojections et formats de couche.

use super::*;

/// Un point écrit pour une demande de géométrie : le point attendu, la phrase « le point … »
/// qui le porte avec son système, ses coordonnées nues et son système écrit (pour plusieurs
/// points écrits dans un seul système, nommé une fois).
pub(super) struct Coord {
    pub(super) point: Value,
    pub(super) place: String,
    pub(super) bare: String,
    pub(super) crs: String,
}

impl Coord {
    pub(super) fn origin(self) -> Origin {
        Origin {
            coords: format!(" ({}, {})", self.bare, self.crs),
            point: self.point,
            place: self.place,
        }
    }
}

/// Un point en WGS84, quatre décimales écrites à la virgule : près de Paris (zone UTM 31), ou
/// dans l'Est (`east`, zone 32).
pub(super) fn wgs84_coord(rng: &mut Rng, east: bool) -> Coord {
    let (lon, lat) = if east {
        (rng.range(62_000, 78_000), rng.range(478_000, 490_000))
    } else {
        (rng.range(22_000, 26_000), rng.range(486_000, 490_000))
    };
    let text = |n: u64| format!("{},{:04}", n / 10_000, n % 10_000);
    let (xs, ys) = (text(lon), text(lat));
    let crs = (*rng.pick(&["WGS84", "EPSG:4326", "WGS 84"])).to_string();
    let bare = format!("{ys} N, {xs} E");
    // 10.17 (assouplissement d'AD-19, 2026-11-21) : les degrés décimaux avec lettres d'hémisphère,
    // sans système écrit, se lisent en WGS84 ; la longitude vient parfois avant la latitude.
    let place = match rng.below(5) {
        0 => format!("le point de longitude {xs} et de latitude {ys} ({crs})"),
        1 => format!("le point GPS {bare} ({crs})"),
        2 => format!("le point {bare} ({crs})"),
        3 => format!("le point {xs} E {ys} N"),
        _ => format!("le point {ys}° N, {xs}° E"),
    };
    Coord {
        point: json!({"x": lon as f64 / 10_000.0, "y": lat as f64 / 10_000.0, "epsg": 4326}),
        place,
        bare,
        crs,
    }
}

/// Coordonnées projetées écrites « x / y », « X = x, Y = y » ou « (x ; y) ».
pub(super) fn projected_coord(rng: &mut Rng, x: u64, y: u64, epsg: u32, crs: String) -> Coord {
    let (xs, ys) = if rng.chance(1, 2) {
        (thousands(x), thousands(y))
    } else {
        (x.to_string(), y.to_string())
    };
    let (bare, place) = match rng.below(3) {
        0 => {
            let bare = format!("{xs} / {ys}");
            let place = format!("le point {bare} ({crs})");
            (bare, place)
        }
        1 => {
            let bare = format!("X = {xs}, Y = {ys}");
            let place = format!("le point {bare} en {crs}");
            (bare, place)
        }
        _ => {
            let bare = format!("({xs} ; {ys})");
            let place = format!("le point {bare} en {crs}");
            (bare, place)
        }
    };
    Coord {
        point: json!({"x": x, "y": y, "epsg": epsg}),
        place,
        bare,
        crs,
    }
}

/// Un point en UTM du WGS84, zone nord 31 ou 32, sa zone écrite avec l'hémisphère.
pub(super) fn utm_coord(rng: &mut Rng, zone: u32) -> Coord {
    let x = if zone == 31 {
        rng.range(40_000, 70_000) * 10
    } else {
        rng.range(28_000, 45_000) * 10
    };
    let y = rng.range(530_000, 550_000) * 10;
    let crs = match rng.below(4) {
        0 => format!("UTM {zone}N"),
        1 => format!("UTM {zone} N"),
        2 => format!("UTM zone {zone} Nord"),
        _ => format!("UTM{zone}N"),
    };
    projected_coord(rng, x, y, 32600 + zone, crs)
}

/// Un point en Lambert-93, près de Paris.
pub(super) fn lambert_coord(rng: &mut Rng) -> Coord {
    let x = rng.range(60_000, 70_000) * 10;
    let y = rng.range(678_000, 690_000) * 10;
    let crs = (*rng.pick(&["Lambert-93", "Lambert 93", "EPSG:2154"])).to_string();
    projected_coord(rng, x, y, 2154, crs)
}

/// Les systèmes d'un point de géométrie : WGS84, ou UTM de la zone normale de la région.
pub(super) fn wgs84_or_utm(rng: &mut Rng, east: bool) -> Coord {
    if rng.chance(1, 2) {
        wgs84_coord(rng, east)
    } else {
        utm_coord(rng, if east { 32 } else { 31 })
    }
}

/// Une référence MGRS valide, tirée par `Mgrs::from_lat_lon` d'un point WGS84 de la région :
/// sa forme canonique (celle du plan) et sa forme écrite (espacée, compacte ou mixte).
pub(super) struct MgrsText {
    pub(super) canonical: String,
    pub(super) written: String,
}

pub(super) fn mgrs_ref(rng: &mut Rng, east: bool) -> Option<MgrsText> {
    let c = wgs84_coord(rng, east);
    let (lon, lat) = (c.point["x"].as_f64()?, c.point["y"].as_f64()?);
    let precision = *rng.pick(&[5u8, 5, 4, 3]);
    let m = cassini_core::geodesy::Mgrs::from_lat_lon(lat, lon, precision)?;
    let p = usize::from(precision);
    let (e, n) = (format!("{:0p$}", m.easting), format!("{:0p$}", m.northing));
    let written = match rng.below(3) {
        0 => format!("{}{} {}{} {e} {n}", m.zone, m.band, m.column, m.row),
        1 => m.canonical(),
        _ => format!("{}{}{}{} {e} {n}", m.zone, m.band, m.column, m.row),
    };
    Some(MgrsText {
        canonical: m.canonical(),
        written,
    })
}

/// « le point … » → « du point … », « la référence … » → « de la référence … ».
pub(super) fn de_np(np: &str) -> String {
    if let Some(rest) = np.strip_prefix("le ") {
        format!("du {rest}")
    } else if let Some(rest) = np.strip_prefix("les ") {
        format!("des {rest}")
    } else {
        de_word(np)
    }
}

/// « le point … » → « au point … ».
pub(super) fn a_np(np: &str) -> String {
    match np.strip_prefix("le ") {
        Some(rest) => format!("au {rest}"),
        None => format!("à {np}"),
    }
}

pub(super) fn transform_call(point: Value, target: u32) -> Value {
    json!({"command": "data.transform_point",
        "params": {"point": point, "target_epsg": target}})
}

/// Un azimut écrit, toujours avec son unité : degrés (« 45° », « 45 degrés ») ou grades
/// (« 50 gr », « 50 grades ») ; `lo` et `hi` bornent la valeur en degrés.
pub(super) fn azimuth_words(rng: &mut Rng, gon: bool, lo: u64, hi: u64) -> (Value, String) {
    if gon {
        let n = rng.range(lo * 10 / 9 + 1, hi * 10 / 9);
        let unit = *rng.pick(&["gr", "grades"]);
        (json!({"value": n, "unit": "gon"}), format!("{n} {unit}"))
    } else {
        let n = rng.range(lo, hi);
        let text = if rng.chance(1, 2) {
            format!("{n}°")
        } else {
            format!("{n} degrés")
        };
        (json!({"value": n, "unit": "deg"}), text)
    }
}

/// L'azimut `degrees` (dans [0, 360)) écrit arrondi à l'unité, en degrés ou en grades, avec son
/// unité, comme `azimuth_words`.
pub(super) fn angle_words(rng: &mut Rng, gon: bool, degrees: f64) -> (Value, String) {
    if gon {
        let n = ((degrees * 400.0 / 360.0).round() as u64) % 400;
        let unit = *rng.pick(&["gr", "grades"]);
        (json!({"value": n, "unit": "gon"}), format!("{n} {unit}"))
    } else {
        let n = (degrees.round() as u64) % 360;
        let text = if rng.chance(1, 2) {
            format!("{n}°")
        } else {
            format!("{n} degrés")
        };
        (json!({"value": n, "unit": "deg"}), text)
    }
}

/// Latitude et longitude d'un point de géométrie, en WGS84 ou en UTM nord.
pub(super) fn lat_lon(c: &Coord) -> Option<(f64, f64)> {
    let (x, y) = (c.point["x"].as_f64()?, c.point["y"].as_f64()?);
    let epsg = u32::try_from(c.point["epsg"].as_u64()?).ok()?;
    if epsg == 4326 {
        return Some((y, x));
    }
    let (zone, north) = cassini_core::geodesy::Utm::zone_of_epsg(epsg)?;
    Some(cassini_core::geodesy::from_utm(
        &cassini_core::geodesy::Utm {
            zone,
            north,
            easting: x,
            northing: y,
        },
    ))
}

/// Une distance géodésique écrite en chiffres : la `Distance` attendue et sa forme écrite.
pub(super) fn geo_distance(rng: &mut Rng) -> (Value, String) {
    match rng.below(4) {
        0 => {
            let n = rng.range(4, 60) * 50;
            let unit = *rng.pick(&["m", "mètres"]);
            (
                json!({"value": n, "unit": "m"}),
                format!("{} {unit}", thousands(n)),
            )
        }
        1 => {
            let (v, text) = *rng.pick(&[(1.5, "1,5"), (2.5, "2,5"), (3.2, "3,2"), (7.5, "7,5")]);
            (json!({"value": v, "unit": "km"}), format!("{text} km"))
        }
        _ => {
            let n = rng.range(2, 25);
            let unit = *rng.pick(&["km", "kilomètres"]);
            (json!({"value": n, "unit": "km"}), format!("{n} {unit}"))
        }
    }
}

/// Le résultat demandé en MGRS : la phrase et l'étape `coord.convert` sur le point de l'étape
/// `k`, la précision seulement si elle est écrite.
pub(super) fn mgrs_result(rng: &mut Rng, k: usize) -> (String, Value) {
    let mut params = json!({"point": format!("step:{k}.point"), "to": ["mgrs"]});
    let text = if rng.chance(1, 3) {
        let p = rng.range(1, 5);
        params["mgrs_precision"] = json!(p);
        format!(", résultat en MGRS à {p} chiffres")
    } else {
        (*rng.pick(&[
            ", et donne le résultat en MGRS",
            ", résultat en référence MGRS",
            ", puis rends-le en MGRS",
        ]))
        .to_string()
    };
    (text, json!({"command": "coord.convert", "params": params}))
}

/// Ce qu'une conversion demande, écrit : (« en UTM », « les coordonnées UTM »).
pub(super) fn convert_words(
    rng: &mut Rng,
    target: &str,
    precision: Option<u64>,
    zone: Option<u64>,
) -> (String, String) {
    match target {
        "wgs84" => match rng.below(5) {
            0 => (
                "en latitude et longitude".into(),
                "la latitude et la longitude".into(),
            ),
            1 => ("en WGS84".into(), "les coordonnées WGS84".into()),
            2 => (
                "en degrés décimaux".into(),
                "les coordonnées en degrés décimaux".into(),
            ),
            3 => (
                "en coordonnées GPS (WGS84)".into(),
                "les coordonnées GPS (WGS84)".into(),
            ),
            _ => (
                "en coordonnées géographiques".into(),
                "les coordonnées géographiques".into(),
            ),
        },
        "utm" => {
            let (en, noun) = if rng.chance(1, 2) {
                ("en UTM", "les coordonnées UTM")
            } else {
                ("en coordonnées UTM", "les coordonnées UTM")
            };
            match zone {
                Some(z) => {
                    let place = match rng.below(5) {
                        0 | 1 => format!("dans le fuseau {z}"),
                        2 => format!("dans la zone {z}"),
                        3 => format!("fuseau {z}"),
                        _ => format!("dans le fuseau UTM {z}"),
                    };
                    match rng.below(4) {
                        // « en UTM zone 32 », « vers l'UTM 32N » : le fuseau collé au système.
                        0 => (
                            format!("en UTM zone {z}"),
                            format!("les coordonnées UTM zone {z}"),
                        ),
                        1 => (
                            format!("vers l'UTM {z}N"),
                            format!("les coordonnées en UTM {z}N"),
                        ),
                        _ => (format!("{en} {place}"), format!("{noun} {place}")),
                    }
                }
                None => (en.into(), noun.into()),
            }
        }
        _ => {
            // USNG : la même grille que le MGRS sur le WGS84, écrite à l'américaine.
            let (en, noun) = match rng.below(5) {
                0 | 1 => ("en MGRS", "la référence MGRS"),
                2 => ("en référence MGRS", "la référence MGRS"),
                3 => ("en coordonnées MGRS", "les coordonnées MGRS"),
                _ => ("en référence USNG", "la référence USNG"),
            };
            match precision {
                Some(p) => (
                    format!("{en} à {p} chiffres"),
                    format!("{noun} à {p} chiffres"),
                ),
                None => (en.into(), noun.into()),
            }
        }
    }
}

/// « Donne la référence MGRS du point 48,8566 N, 2,3522 E (WGS84) », « Convertis
/// 31U DQ 52000 12000 en latitude et longitude » : `coord.convert` entre WGS84, UTM et MGRS,
/// `mgrs_precision` et `utm_zone` seulement s'ils sont écrits. Un point en Lambert-93 passe
/// d'abord par `data.transform_point` vers le WGS84 (deux étapes).
pub(super) fn conversion_coordonnees(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    let normal_zone: u64 = if east { 32 } else { 31 };
    let roll = rng.below(4);
    // Le point à convertir, ou l'étape de reprojection d'un point en Lambert-93.
    let (np, mut params, offered, first): (String, Value, [&str; 2], Option<Value>) = match roll {
        0 => {
            let c = wgs84_coord(rng, east);
            (c.place, json!({"point": c.point}), ["utm", "mgrs"], None)
        }
        1 => {
            let c = utm_coord(rng, normal_zone as u32);
            (c.place, json!({"point": c.point}), ["wgs84", "mgrs"], None)
        }
        2 => {
            let m = mgrs_ref(rng, east)?;
            let np = match rng.below(3) {
                0 => m.written.clone(),
                1 => format!("la référence MGRS {}", m.written),
                _ => format!("le point MGRS {}", m.written),
            };
            (np, json!({"mgrs": m.canonical}), ["wgs84", "utm"], None)
        }
        _ => {
            let c = lambert_coord(rng);
            let first = transform_call(c.point, 4326);
            (
                c.place,
                json!({"point": "step:1.point"}),
                ["utm", "mgrs"],
                Some(first),
            )
        }
    };
    // Report de 11.16 : d'un fuseau UTM à l'autre (« … (UTM 31N) en UTM dans le fuseau 32 »),
    // `coord.convert` vers `utm`, le fuseau écrit.
    // Essais GPU après 11.23 (zone d'arrivée mal écrite) : une fois sur deux au lieu d'une
    // sur quatre.
    let to_other_zone = roll == 1 && rng.chance(1, 2);
    let mut targets: Vec<&str> = if to_other_zone {
        vec!["utm"]
    } else if rng.chance(1, 3) {
        offered.to_vec()
    } else {
        vec![*rng.pick(&offered)]
    };
    if targets.len() == 2 && rng.chance(1, 2) {
        targets.reverse();
    }
    let precision = (targets.contains(&"mgrs") && rng.chance(1, 3)).then(|| rng.range(1, 5));
    // Le fuseau imposé reste à une zone de celle du point (`coord.out_of_range` au-delà).
    let zone = if to_other_zone {
        Some(if normal_zone == 31 { 32 } else { 31 })
    } else {
        (targets.contains(&"utm") && roll != 3 && rng.chance(1, 4)).then(|| {
            if rng.chance(1, 2) {
                normal_zone + 1
            } else {
                normal_zone - 1
            }
        })
    };
    let (mut en, mut noun) = (Vec::new(), Vec::new());
    for t in &targets {
        let (e, n) = convert_words(rng, t, precision, zone);
        en.push(e);
        noun.push(n);
    }
    let (en, noun) = (en.join(" et "), noun.join(" et "));
    let (body, q) = match rng.below(5) {
        0 => (format!("Convertis {np} {en}"), false),
        1 => (format!("Donne {noun} {}", de_np(&np)), false),
        2 => (format!("Exprime {np} {en}"), false),
        3 => (format!("Peux-tu convertir {np} {en}"), true),
        _ => (format!("Traduis {np} {en}"), false),
    };
    // « Convertis le point … en coordonnées UTM » est une tournure d'une barre (relevé du jeu
    // complet après 5.54, lot 2) : la tête devient « Convertis-moi », sans tirage de plus.
    let body = if en == "en coordonnées UTM" {
        body.replacen("Convertis ", "Convertis-moi ", 1)
    } else {
        body
    };
    params["to"] = json!(targets);
    if let Some(p) = precision {
        params["mgrs_precision"] = json!(p);
    }
    if let Some(z) = zone {
        params["utm_zone"] = json!(z);
    }
    let convert = json!({"command": "coord.convert", "params": params});
    let list = match first {
        Some(call) => vec![call, convert],
        None => vec![convert],
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "conversion_coordonnees",
        b,
        rng,
        request,
        calls(list),
    ))
}

/// « Reprojette le point … (Lambert-93) en WGS84 », « Donne les coordonnées du point … (UTM 31N)
/// en Lambert-93 » : dès qu'un système hors WGS84, UTM et MGRS est en jeu, une seule étape
/// `data.transform_point`, le système d'arrivée écrit.
pub(super) fn reprojection_point(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let east = rng.chance(1, 3);
    const TO_LAMBERT: &[&str] = &[
        "en Lambert-93",
        "en Lambert 93",
        "vers l'EPSG:2154",
        "en RGF93 / Lambert-93",
    ];
    let (np, point, target, words): (String, Value, u32, String) = match rng.below(4) {
        0 => {
            let c = lambert_coord(rng);
            let w = *rng.pick(&[
                "en WGS84",
                "en latitude et longitude WGS84",
                "vers l'EPSG:4326",
                "en coordonnées GPS (WGS84)",
            ]);
            (c.place, c.point, 4326, w.to_string())
        }
        1 => {
            let c = wgs84_coord(rng, east);
            (c.place, c.point, 2154, rng.pick(TO_LAMBERT).to_string())
        }
        2 => {
            let c = utm_coord(rng, if east { 32 } else { 31 });
            (c.place, c.point, 2154, rng.pick(TO_LAMBERT).to_string())
        }
        _ => {
            let c = wgs84_or_utm(rng, east);
            let (target, w) = *rng.pick(&[
                (27572, "en Lambert II étendu (EPSG:27572)"),
                (3857, "en Web Mercator (EPSG:3857)"),
                (27572, "vers l'EPSG:27572"),
                (3857, "vers l'EPSG:3857"),
            ]);
            (c.place, c.point, target, w.to_string())
        }
    };
    let (body, q) = match rng.below(5) {
        0 => (format!("Reprojette {np} {words}"), false),
        1 => (format!("Convertis {np} {words}"), false),
        2 => (
            format!("Donne les coordonnées {} {words}", de_np(&np)),
            false,
        ),
        3 => (format!("Transforme {np} {words}"), false),
        _ => (
            format!("Quelles sont les coordonnées {} {words}", de_np(&np)),
            true,
        ),
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "reprojection_point",
        b,
        rng,
        request,
        calls(vec![transform_call(point, target)]),
    ))
}

pub(super) fn reproject_call(id: &str, target: u32) -> Value {
    json!({"command": "data.reproject", "params": {"layer_id": id, "target_epsg": target}})
}

/// Système d'arrivée d'une reprojection de couche et ses formes écrites.
pub(crate) const LAYER_TARGETS: &[(u32, &[&str])] = &[
    (
        2154,
        &[
            "en Lambert-93",
            "en Lambert 93",
            "vers l'EPSG:2154",
            "en RGF93 / Lambert-93",
            "dans le système Lambert-93 (EPSG:2154)",
        ],
    ),
    (
        4326,
        &[
            "en WGS84",
            "en WGS 84",
            "vers l'EPSG:4326",
            "en latitude et longitude WGS84",
            "en coordonnées GPS (WGS84)",
        ],
    ),
    (
        32631,
        &["en UTM 31N", "en UTM zone 31 Nord", "vers l'EPSG:32631"],
    ),
    (
        32632,
        &["en UTM 32N", "en UTM zone 32 Nord", "vers l'EPSG:32632"],
    ),
    (3857, &["en Web Mercator (EPSG:3857)", "vers l'EPSG:3857"]),
    (
        27572,
        &["en Lambert II étendu (EPSG:27572)", "vers l'EPSG:27572"],
    ),
];

/// « Reprojette la couche « Gares » en Lambert-93 », « convertis les écoles en WGS84 » : une
/// étape `data.reproject`, le système d'arrivée écrit (10.7). La couche est tirée dans un autre
/// système que la cible : en degrés (EPSG:4326) vers un système en mètres, ou en Lambert-93
/// vers le WGS84 ou un autre système. Un point en coordonnées reste `reprojection_point`.
pub(super) fn reprojection_couche(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (target, forms) = *rng.pick(LAYER_TARGETS);
    let source = if target == 2154 || target == 32631 || target == 32632 {
        4326
    } else {
        2154
    };
    b.vector_system(if rng.chance(1, 2) { source } else { 2154 });
    let t = pick_theme(rng, &b, vector)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    b.set_epsg(&layer.id, source);
    let words = *rng.pick(forms);
    let what = match rng.below(4) {
        0 | 1 => format!("la couche « {} »", layer.name),
        2 => t.the_layer.to_string(),
        _ => format!("les {}", t.noun.pl),
    };
    let (body, q) = match rng.below(7) {
        0 | 1 => (format!("Reprojette {what} {words}"), false),
        2 => (format!("Convertis {what} {words}"), false),
        // « Passe la couche des … en … » est une tournure d'une barre (relevé de 5.54, lot 2) :
        // devant « la couche des … », la tête devient « Fais passer ».
        3 if what == t.the_layer => (format!("Fais passer {what} {words}"), false),
        3 => (format!("Passe {what} {words}"), false),
        4 => (format!("Transforme {what} {words}"), false),
        5 => (format!("Peux-tu reprojeter {what} {words}"), true),
        _ => {
            let of = match what.strip_prefix("les ") {
                Some(rest) => format!("des {rest}"),
                None => format!("de {what}"),
            };
            (format!("Fais une copie {of} {words}"), false)
        }
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "reprojection_couche",
        b,
        rng,
        request,
        calls(vec![reproject_call(&layer.id, target)]),
    ))
}

pub(super) fn convert_call(id: &str, format: &str) -> Value {
    json!({"command": "data.convert", "params": {"layer_id": id, "format": format}})
}

/// Format d'une conversion de couche et ses formes écrites (10.9).
pub(super) const CONVERT_FORMATS: &[(&str, &[&str])] = &[
    (
        "gpkg",
        &[
            "en GeoPackage",
            "en gpkg",
            "au format GeoPackage",
            "dans un GeoPackage",
            "en fichier .gpkg",
        ],
    ),
    (
        "shp",
        &[
            "en shapefile",
            "en Shapefile",
            "en shp",
            "au format Shapefile",
            "en fichier .shp",
        ],
    ),
    (
        "geojson",
        &[
            "en GeoJSON",
            "en geojson",
            "au format GeoJSON",
            "en fichier .geojson",
        ],
    ),
];

/// « Exporte les gares en shapefile », « convertis la couche « Écoles » en GeoPackage » : une
/// étape `data.convert`, le format écrit (10.9). Le format se dit toujours par son nom ou son
/// extension, jamais par un système de coordonnées (ça, c'est `reprojection_couche`).
pub(super) fn conversion_format(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, vector)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let (format, forms) = *rng.pick(CONVERT_FORMATS);
    let words = *rng.pick(forms);
    let what = match rng.below(4) {
        0 | 1 => format!("la couche « {} »", layer.name),
        2 => t.the_layer.to_string(),
        _ => format!("les {}", t.noun.pl),
    };
    let (body, q) = match rng.below(8) {
        // « Exporte les … en GeoPackage » rendait S09 de `plan_reel` (recouvrement, 2026-11-10) :
        // devant « les … », la tête devient « Exporte-moi ».
        0 | 1 if what.starts_with("les ") => (format!("Exporte-moi {what} {words}"), false),
        0 | 1 => (format!("Exporte {what} {words}"), false),
        2 => (format!("Convertis {what} {words}"), false),
        // « Enregistre la couche des gares au format GeoJSON » est DC1 (recouvrement, 5.61 : la
        // famille ajoutée a déplacé les tirages) : devant « la couche des … », « Enregistre-moi ».
        3 if what.starts_with("la couche des ") => {
            (format!("Enregistre-moi {what} {words}"), false)
        }
        3 => (format!("Enregistre {what} {words}"), false),
        4 => (format!("Sors-moi {what} {words}"), false),
        5 => (format!("Écris {what} {words}"), false),
        6 => (format!("Peux-tu exporter {what} {words}"), true),
        _ => {
            let of = match what.strip_prefix("les ") {
                Some(rest) => format!("des {rest}"),
                None => format!("de {what}"),
            };
            (format!("Fais une copie {of} {words}"), false)
        }
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "conversion_format",
        b,
        rng,
        request,
        calls(vec![convert_call(&layer.id, format)]),
    ))
}

/// Formats d'un raster que la conversion lit : extension et forme écrite dans la demande.
/// L'ASCII Grid compte deux fois : c'est le format de livraison des MNT de l'IGN.
pub(super) const FOREIGN_RASTERS: &[(&str, &[&str])] = &[
    ("asc", &["ASCII Grid", "ASC", "ASCII"]),
    ("asc", &["ASCII Grid", "ASC", "ASCII"]),
    ("img", &["ERDAS Imagine", "IMG"]),
    ("jp2", &["JPEG 2000", "JP2"]),
    ("vrt", &["VRT", "raster virtuel"]),
];

/// Système déclaré d'une source qui n'en a pas, et ses formes écrites (celles de la
/// reprojection d'une couche, `LAYER_TARGETS`, pour le Lambert-93 et l'UTM).
pub(super) const ASSIGNED_SYSTEMS: &[(u32, &[&str])] = &[
    (
        2154,
        &[
            "il est en Lambert-93",
            "son système est le Lambert-93 (EPSG:2154)",
            "il n'a pas de .prj, c'est du Lambert-93",
            "en EPSG:2154",
        ],
    ),
    (
        32631,
        &["il est en UTM 31N", "son système est l'EPSG:32631"],
    ),
    (
        32632,
        &["il est en UTM 32N", "son système est l'EPSG:32632"],
    ),
];

pub(super) fn convert_raster_call(raster: &str, assign: Option<u32>) -> Value {
    let mut params = json!({"raster": raster});
    if let Some(code) = assign {
        params["assign_epsg"] = json!(code);
    }
    json!({"command": "data.convert_raster", "params": params})
}

pub(super) fn conversion_raster(rng: &mut Rng) -> Option<Example> {
    match rng.below(10) {
        0..=3 => conversion_fichier_raster(rng),
        4 | 5 => conversion_couche_raster(rng),
        6 | 7 => conversion_puis_terrain(rng, true),
        _ => conversion_puis_terrain(rng, false),
    }
}

/// « Convertis donnees/mnt.asc en GeoTIFF, il est en Lambert-93 » : un fichier non ouvert du
/// dossier, cité par son chemin ; le système déclaré seulement s'il est écrit.
pub(super) fn conversion_fichier_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (ext, names) = *rng.pick(FOREIGN_RASTERS);
    let path = b.add_file(rng, "mnt", Some(ext));
    let format = *rng.pick(names);
    let (assign, said) = if rng.chance(1, 2) {
        let (code, forms) = *rng.pick(ASSIGNED_SYSTEMS);
        (Some(code), format!(", {}", rng.pick(forms)))
    } else {
        (None, String::new())
    };
    let tif = *rng.pick(&["en GeoTIFF", "en GeoTIFF", "en TIFF", "au format GeoTIFF"]);
    let (body, q) = match rng.below(7) {
        0 | 1 => (format!("Convertis le fichier {path} {tif}{said}"), false),
        2 => (format!("Transforme {path} {tif}{said}"), false),
        3 => (format!("Mets le MNT {path} {tif}{said}"), false),
        4 => (
            format!("J'ai reçu le MNT {path} en {format} : convertis-le {tif}{said}"),
            false,
        ),
        5 => (format!("Écris le raster {path} {tif}{said}"), false),
        _ => (format!("Peux-tu convertir {path} {tif}{said}"), true),
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "conversion_raster",
        b,
        rng,
        request,
        calls(vec![convert_raster_call(&path, assign)]),
    ))
}

/// « Convertis le MNT en GeoTIFF » : le MNT ouvert dans le projet depuis un `.asc`, un `.img`,
/// un `.jp2` ou un `.vrt`, cité par sa `source`. Le système que l'inventaire lui donne est
/// déclaré (`assign_epsg`) : un `.asc` de l'IGN sans `.prj` en a besoin pour que le GeoTIFF se
/// lise ensuite par les commandes de terrain, et le geste accepte le même système redéclaré.
pub(super) fn conversion_couche_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let (ext, names) = *rng.pick(FOREIGN_RASTERS);
    let dem = b.add_foreign_dem(rng, epsg, ext);
    let format = *rng.pick(names);
    let what = match rng.below(4) {
        0 => "le MNT".to_string(),
        1 => "le modèle numérique de terrain".to_string(),
        2 => format!("la couche « {} »", dem.name),
        _ => format!("le MNT en {format}"),
    };
    let (body, q) = match rng.below(5) {
        0 | 1 => (format!("Convertis {what} en GeoTIFF"), false),
        2 => (format!("Passe {what} en GeoTIFF"), false),
        3 => (format!("Fais une copie en GeoTIFF de {what}"), false),
        _ => (format!("Peux-tu écrire {what} en GeoTIFF"), true),
    };
    let body = body.replace("de le ", "du ");
    let request = finish(rng, &body, q, false);
    Some(example(
        "conversion_raster",
        b,
        rng,
        request,
        calls(vec![convert_raster_call(&dem.source, Some(dem.epsg))]),
    ))
}

/// Pente, exposition ou ombrage d'un MNT livré dans un autre format : la conversion d'abord,
/// puis la commande de terrain sur `step:1`. `asked` : la demande dit la conversion (« convertis
/// puis calcule ») ; sinon elle ne demande que le terrain, et le plan convertit quand même.
pub(super) fn conversion_puis_terrain(rng: &mut Rng, asked: bool) -> Option<Example> {
    let mut b = Builder::new();
    let epsg = terrain_epsg(rng);
    let (ext, names) = *rng.pick(FOREIGN_RASTERS);
    let dem = b.add_foreign_dem(rng, epsg, ext);
    let format = *rng.pick(names);
    let of = dem_words(rng, &dem);
    let (unit, unit_text) = slope_unit(rng);
    let (terrain, wish) = match rng.below(4) {
        0 | 1 => (
            json!({"command": "terrain.slope", "params": {"dem": "step:1", "unit": unit}}),
            format!("calcule la pente {unit_text}"),
        ),
        2 => (
            json!({"command": "terrain.aspect", "params": {"dem": "step:1"}}),
            "calcule l'exposition des versants".to_string(),
        ),
        _ => (
            json!({"command": "terrain.hillshade", "params": {"dem": "step:1"}}),
            "fais un ombrage du relief".to_string(),
        ),
    };
    let (body, q) = if asked {
        match rng.below(3) {
            0 => (format!("Convertis le MNT en GeoTIFF puis {wish}"), false),
            1 => (
                format!("Le MNT est en {format} : passe-le en GeoTIFF et {wish}"),
                false,
            ),
            _ => {
                let what = match rng.below(3) {
                    0 => "le MNT".to_string(),
                    1 => "le modèle numérique de terrain".to_string(),
                    _ => format!("la couche « {} »", dem.name),
                };
                (format!("Mets {what} en GeoTIFF, ensuite {wish}"), false)
            }
        }
    } else {
        let wish = cap(&wish);
        match rng.below(2) {
            0 => (wish, false),
            _ => (format!("{wish} à partir {of}"), false),
        }
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "conversion_raster",
        b,
        rng,
        request,
        calls(vec![
            convert_raster_call(&dem.source, Some(dem.epsg)),
            terrain,
        ]),
    ))
}

// -- mise en page : carroyage MGRS, en-tête et pied de page (epic 10, entrée 31) --
//
// Le carroyage MGRS (`{"kind": "mgrs", "interval": ...}`) ne porte jamais `epsg` ni `squares` :
// le noyau les fournit d'après l'emprise. L'intervalle est toujours écrit (1, 10 ou 100 km).
// L'en-tête et le pied de page sont recopiés de la demande, entre guillemets, jamais inventés.
