//! Familles de temps de trajet : isochrones et leurs origines.

use super::*;

/// Un trajet : mode et durée, tels qu'écrits et tels qu'attendus.
pub(super) struct Travel {
    pub(super) walk: bool,
    pub(super) mode: &'static str,
    pub(super) value: u64,
    pub(super) unit: &'static str,
    pub(super) duration: String,
}

impl Travel {
    /// « de 10 minutes », « d'un quart d'heure ».
    pub(super) fn de(&self) -> String {
        de_word(&self.duration)
    }
}

/// « de 10 minutes », « d'une gare », « d'un quart d'heure ».
/// « de gares », mais « d'écoles », « d'hôpitaux », « d'arrêts » : élision devant une voyelle,
/// accentuée ou non, et devant un h muet ; jamais devant un h aspiré (« de haies »).
pub(super) fn de_plural(pl: &str) -> String {
    const H_ASPIRE: &[&str] = &[
        "haie", "halle", "halte", "hameau", "hangar", "hauteur", "héron",
    ];
    let vowel = pl.starts_with([
        'a', 'à', 'â', 'e', 'é', 'è', 'ê', 'ë', 'i', 'î', 'ï', 'o', 'ô', 'u', 'û', 'ù', 'y',
    ]);
    let h_muet = pl.starts_with(['h']) && !H_ASPIRE.iter().any(|w| pl.starts_with(w));
    if vowel || h_muet {
        format!("d'{pl}")
    } else {
        format!("de {pl}")
    }
}

pub(super) fn de_word(s: &str) -> String {
    if s.starts_with("un ") || s.starts_with("une ") {
        format!("d'{s}")
    } else {
        format!("de {s}")
    }
}

pub(super) fn travel(rng: &mut Rng) -> Travel {
    let walk = rng.chance(1, 2);
    let mode = if walk {
        *rng.pick(&["à pied", "en marchant", "à la marche"])
    } else {
        *rng.pick(&["en voiture", "en auto", "en véhicule"])
    };
    let (value, unit, duration): (u64, &str, String) = if rng.chance(1, 6) {
        let s = *rng.pick(&[90u64, 120, 180, 300]);
        let text = if rng.chance(1, 2) {
            format!("{s} secondes")
        } else {
            format!("{s} s")
        };
        (s, "s", text)
    } else {
        let m = *rng.pick(&[5u64, 8, 10, 12, 15, 20, 25, 30, 45]);
        let text = match (m, rng.below(3)) {
            (15, 0) => "un quart d'heure".to_string(),
            (30, 0) => "une demi-heure".to_string(),
            (_, 1) => format!("{m} min"),
            _ => format!("{m} minutes"),
        };
        (m, "min", text)
    };
    Travel {
        walk,
        mode,
        value,
        unit,
        duration,
    }
}

/// Un point de départ donné en coordonnées : le point attendu, et « le point ... ».
pub(super) struct Origin {
    pub(super) point: Value,
    pub(super) place: String,
    /// Les mêmes coordonnées, à accoler à un lieu nommé : « la gare de X (652 000 /
    /// 6 862 000, Lambert-93) », « l'école Jean Moulin, X = ..., Y = ... en EPSG:2154 ».
    pub(super) coords: String,
}

pub(super) fn origin_point(rng: &mut Rng) -> Option<Origin> {
    if rng.chance(1, 5) {
        let lon = rng.range(22_000, 26_000);
        let lat = rng.range(486_000, 489_000);
        let (xs, ys) = (
            format!("{}.{:04}", lon / 10_000, lon % 10_000),
            format!("{}.{:04}", lat / 10_000, lat % 10_000),
        );
        let x: f64 = xs.parse().ok()?;
        let y: f64 = ys.parse().ok()?;
        let crs = *rng.pick(&["WGS84", "EPSG:4326", "WGS 84"]);
        // Degrés décimaux et lettres d'hémisphère, sans système écrit (10.17, AD-19 assoupli).
        let place = if rng.chance(1, 3) {
            format!("le point {xs} E {ys} N")
        } else {
            format!("le point de longitude {xs} et de latitude {ys} ({crs})")
        };
        return Some(Origin {
            point: json!({"x": x, "y": y, "epsg": 4326}),
            place,
            coords: format!(" (longitude {xs}, latitude {ys}, {crs})"),
        });
    }
    let x = rng.range(60_000, 70_000) * 10;
    let y = rng.range(678_000, 690_000) * 10;
    let (xs, ys) = if rng.chance(1, 2) {
        (thousands(x), thousands(y))
    } else {
        (x.to_string(), y.to_string())
    };
    let crs = *rng.pick(&["Lambert-93", "Lambert 93", "EPSG:2154"]);
    let roll = rng.below(3);
    let place = match roll {
        0 => format!("le point {xs} / {ys} ({crs})"),
        1 => format!("le point X = {xs}, Y = {ys} en {crs}"),
        _ => format!("le point ({xs} ; {ys}), {crs}"),
    };
    let coords = if roll == 1 {
        format!(", X = {xs}, Y = {ys} en {crs}")
    } else {
        format!(" ({xs} / {ys}, {crs})")
    };
    Some(Origin {
        point: json!({"x": x, "y": y, "epsg": 2154}),
        place,
        coords,
    })
}

/// Un point donné en UTM du WGS84, zone 31N ou 32N (la France métropolitaine) : le garde-fou
/// lit la zone avec son hémisphère (« UTM 31N » : 32631). Pas de zone sud au générateur.
pub(super) fn utm_origin(rng: &mut Rng) -> Option<Origin> {
    let zone = if rng.chance(1, 2) { 31 } else { 32 };
    utm_origin_in(rng, zone)
}

/// Un point en UTM du WGS84, dans la zone nord `zone` (31 ou 32).
pub(super) fn utm_origin_in(rng: &mut Rng, zone: u32) -> Option<Origin> {
    let x = if zone == 31 {
        rng.range(40_000, 70_000) * 10
    } else {
        rng.range(28_000, 45_000) * 10
    };
    let y = rng.range(530_000, 550_000) * 10;
    let (xs, ys) = if rng.chance(1, 2) {
        (thousands(x), thousands(y))
    } else {
        (x.to_string(), y.to_string())
    };
    let crs = match rng.below(4) {
        0 => format!("UTM {zone}N"),
        1 => format!("UTM {zone} N"),
        2 => format!("UTM zone {zone} Nord"),
        _ => format!("UTM{zone}N"),
    };
    let place = match rng.below(3) {
        0 => format!("le point {xs} / {ys} ({crs})"),
        1 => format!("le point X = {xs}, Y = {ys} en {crs}"),
        _ => format!("le point ({xs} ; {ys}), {crs}"),
    };
    Some(Origin {
        point: json!({"x": x, "y": y, "epsg": 32600 + zone}),
        coords: format!(" ({xs} / {ys}, {crs})"),
        place,
    })
}

/// Le réseau d'une isochrone : une seule couche de lignes, qu'il ne soit pas ambigu.
pub(super) fn network(rng: &mut Rng, b: &mut Builder) -> Layer {
    let key = *rng.pick(&["routes", "reseau"]);
    let layer = b.add(rng, key, &[], &[], &[]);
    for other in ["pistes", "lignes_elec", "canalisations", "rivieres"] {
        b.exclude(other);
    }
    layer
}

pub(super) fn isochrone_call(network: &str, origin: &Value, tr: &Travel) -> Value {
    json!({"command": "analysis.isochrone", "params": {
        "layer_id": network, "origin": origin,
        "mode": if tr.walk { "walk" } else { "car" },
        "duration": {"value": tr.value, "unit": tr.unit}}})
}

/// Une cible définie par un trajet : « à 10 min à pied de la gare de X », « accessibles en
/// 10 min à pied depuis le point ... ». `from` est le lieu tel qu'après « depuis » (« la gare
/// de X », « le point ... », « chaque gare »).
pub(super) fn travel_clause(rng: &mut Rng, noun: &Noun, tr: &Travel, from: &str) -> String {
    let de_from = if let Some(rest) = from.strip_prefix("le ") {
        format!("du {rest}")
    } else if let Some(rest) = from.strip_prefix("les ") {
        format!("des {rest}")
    } else {
        de_word(from)
    };
    let (d, mode) = (&tr.duration, tr.mode);
    let mut roll = rng.below(6);
    // « à N minutes à pied de ... » nu est la tournure d'une phrase des essais réels
    // (`training/tests/recouvrement.rs`) : il passe alors par « situées à ».
    if roll < 2 && d.ends_with("minutes") && mode == "à pied" {
        roll = 2;
    }
    let t = match roll {
        0 | 1 => format!("à {d} {mode} {de_from}"),
        2 => format!("{{situé}} à {d} {mode} {de_from}"),
        3 => format!("à moins {} {mode} {de_from}", tr.de()),
        4 => format!("accessibles en {d} {mode} depuis {from}"),
        _ => format!("qu'on rejoint en {d} {mode} depuis {from}"),
    };
    fill(&t, noun, "")
}

pub(super) fn isochrone(rng: &mut Rng) -> Option<Example> {
    isochrone_from(rng, "isochrone", origin_point)
}

/// L'isochrone depuis un point donné en UTM (« UTM 31N ») : même plan, code 326xx.
pub(super) fn isochrone_utm(rng: &mut Rng) -> Option<Example> {
    isochrone_from(rng, "isochrone_utm", utm_origin)
}

/// Une isochrone depuis un point donné en coordonnées, tiré par `origin`.
pub(super) fn isochrone_from(
    rng: &mut Rng,
    name: &'static str,
    origin: fn(&mut Rng) -> Option<Origin>,
) -> Option<Example> {
    let mut b = Builder::new();
    let network = network(rng, &mut b);
    let tr = travel(rng);
    let origin = origin(rng)?;
    let place = &origin.place;
    let (duration, mode) = (&tr.duration, tr.mode);
    let via = if rng.chance(1, 3) {
        format!(" sur la couche « {} »", network.name)
    } else {
        String::new()
    };
    let (body, q) = match rng.below(4) {
        0 => (
            format!("Quelle zone atteint-on en {duration} {mode} depuis {place}{via}"),
            true,
        ),
        1 => (
            format!("Calcule l'isochrone {} {mode} depuis {place}{via}", tr.de()),
            false,
        ),
        2 => (
            format!(
                "Jusqu'où peut-on aller {mode} en {duration} en partant {}{via}",
                place.replacen("le point", "du point", 1)
            ),
            true,
        ),
        _ => (
            format!("Montre la zone accessible {mode} en {duration} depuis {place}{via}"),
            false,
        ),
    };
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![isochrone_call(&network.id, &origin.point, &tr)]);
    Some(example(name, b, rng, request, expected))
}

/// Lieux qui sont aussi des couches de points : l'origine d'un trajet, et le thème de sa
/// couche. La couche ne donne pas le point : seules des coordonnées le donnent.
pub(super) fn place_with_layer(rng: &mut Rng) -> (String, &'static str) {
    let commune = *rng.pick(COMMUNES);
    match rng.below(8) {
        0..=3 => (format!("la gare {}", de_place(commune)), "gares"),
        4 => ("l'école Jean Moulin".to_string(), "ecoles"),
        5 => (format!("l'hôpital {}", de_place(commune)), "hopitaux"),
        6 => ("l'arrêt Mairie".to_string(), "arrets"),
        _ => ("la pharmacie du centre".to_string(), "pharmacies"),
    }
}

/// « Les parcelles à 10 min à pied du point ... (Lambert-93) » : le point est donné, la cible
/// est croisée avec l'isochrone. C'est le contraire de la question de `question_isochrone` :
/// la couche du lieu est souvent là aussi, mais seules les coordonnées donnent l'origine.
pub(super) fn isochrone_vers_cible(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let network = network(rng, &mut b);
    // Une fois sur trois, le lieu est nommé et ses coordonnées données (« de la gare de X
    // (652 000 / 6 862 000, Lambert-93) ») : ce sont les coordonnées qui font le plan, pas
    // l'absence de nom.
    let named = rng.chance(1, 3);
    let (place, key) = place_with_layer(rng);
    if (named || rng.chance(2, 3)) && b.free(|t| t.key == key).len() == 1 {
        b.add(rng, key, &[], &[], &[]);
    }
    let t = pick_theme(rng, &b, |t| ordinary(t) && t.geom != Geom::Line)?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let tr = travel(rng);
    let origin = origin_point(rng)?;
    let from = if named {
        format!("{place}{}", origin.coords)
    } else {
        origin.place.clone()
    };
    let np = format!(
        "les {} {}",
        t.noun.pl,
        travel_clause(rng, &t.noun, &tr, &from)
    );
    let mut steps = vec![
        isochrone_call(&network.id, &origin.point, &tr),
        intersect(&target.id, &step(1)),
    ];
    let with_pdf = rng.chance(1, 6);
    let (mut head, q) = open_find(rng, &t.noun, &np, !with_pdf);
    if rng.chance(1, 4) {
        head.push_str(&format!(", sur la couche « {} »", network.name));
    }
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
    Some(example(
        "isochrone_vers_cible",
        b,
        rng,
        request,
        calls(steps),
    ))
}
