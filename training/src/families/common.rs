//! Briques communes des familles : tirage des mots, distances, brouillon d'exemple.

use super::*;

pub(super) fn select(id: &str, field: &str, op: &str, value: &str) -> Value {
    json!({"command": "analysis.select_by_attribute",
        "params": {"layer_id": id, "field": field, "operator": op, "value": value}})
}

pub(super) fn buffer(id: &str, d: &Dist, dissolve: bool) -> Value {
    if dissolve {
        json!({"command": "analysis.buffer",
            "params": {"layer_id": id, "distance": d.json(), "dissolve": true}})
    } else {
        json!({"command": "analysis.buffer", "params": {"layer_id": id, "distance": d.json()}})
    }
}

pub(super) fn intersect(id: &str, overlay: &str) -> Value {
    json!({"command": "analysis.intersect", "params": {"layer_id": id, "overlay_layer_id": overlay}})
}

pub(super) fn pdf(title: &str) -> Value {
    json!({"command": "layout.export_pdf", "params": {"title": title}})
}

/// Export à une échelle demandée : `scale` est le dénominateur (25000 pour 1:25 000).
pub(super) fn pdf_at(title: &str, scale: u64) -> Value {
    json!({"command": "layout.export_pdf", "params": {"title": title, "scale": scale}})
}

pub(super) fn step(k: usize) -> String {
    format!("step:{k}.layer_id")
}

pub(super) fn calls(list: Vec<Value>) -> Value {
    json!({"kind": "calls", "calls": list})
}

pub(super) fn question(text: String) -> Value {
    json!({"kind": "question", "question": text})
}

pub(super) fn refusal(text: &str) -> Value {
    json!({"kind": "refusal", "reason": text})
}

// -- texte -----------------------------------------------------------------

/// Communes citées comme simple contexte (« à Orly ») : sans effet sur le plan.
pub const COMMUNES: &[&str] = &[
    "Orly",
    "Ablon-sur-Seine",
    "Choisy-le-Roi",
    "Thiais",
    "Vitry-sur-Seine",
    "Athis-Mons",
    "Juvisy-sur-Orge",
    "Draveil",
    "Rungis",
    "Chevilly-Larue",
    "Créteil",
    "Valenton",
    "Montgeron",
    "Annecy",
    "Albi",
    "Colmar",
    "Niort",
    "Vannes",
    "Saumur",
    "Dole",
];

pub(super) const FIND: &[&str] = &[
    "Trouve {np}",
    "Montre-moi {np}",
    "Affiche {np}",
    "Sélectionne {np}",
    "Je cherche {np}",
    "Donne-moi {np}",
    "Isole {np}",
    "Extrais {np}",
    "Repère {np}",
    "Je veux {np}",
    "Il me faut {np}",
    "Cherche {np}",
    "Fais ressortir {np}",
    "Liste {np}",
    "Identifie {np}",
    "Localise {np}",
    "Sors-moi {np}",
    "J'aimerais voir {np}",
];

pub(super) const KEEP: &[&str] = &[
    "Garde seulement {np}",
    "Ne garde que {np}",
    "Conserve uniquement {np}",
    "Conserve seulement {np}",
    "Ne conserve que {np}",
    "Garde uniquement {np}",
];

pub(super) const USER_TITLES: &[&str] = &[
    "Étude de faisabilité",
    "Diagnostic foncier",
    "Synthèse des contraintes",
    "Carte de travail",
    "Annexe 3",
    "Projet d'aménagement",
    "Note au conseil municipal",
    "Repérage terrain",
    "Dossier de concertation",
    "État des lieux",
];

pub(super) fn pick_str(rng: &mut Rng, items: &[&'static str]) -> &'static str {
    items[rng.below(items.len())]
}

/// « de Thiais », mais « d'Annecy », « d'Orly ».
pub(super) fn de_place(name: &str) -> String {
    if name.starts_with(['A', 'E', 'É', 'I', 'O', 'U', 'a', 'e', 'é', 'i', 'o', 'u']) {
        format!("d'{name}")
    } else {
        format!("de {name}")
    }
}

pub(super) fn cap(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Remplit un gabarit : `{v}` valeur, `{n}` nombre, participes accordés au nom.
pub(super) fn fill(template: &str, noun: &Noun, v: &str) -> String {
    template
        .replace("{v}", v)
        .replace("{n}", v)
        .replace("{situé}", &noun.agree("situé"))
        .replace("{classé}", &noun.agree("classé"))
        .replace("{localisé}", &noun.agree("localisé"))
}

/// Termine une phrase : contexte de lieu facultatif, politesse, ponctuation.
pub(super) fn finish(rng: &mut Rng, body: &str, interrogative: bool, place: bool) -> String {
    let mut s = body.to_string();
    if place && rng.chance(1, 8) {
        // Seulement « à X » : « sur le territoire de X » est une tournure d'appartenance, qui
        // crée une étape (`appartenance_commune`) ; un quasi-synonyme sans étape la brouillerait.
        s.push_str(&format!(" à {}", rng.pick(COMMUNES)));
    }
    if rng.chance(1, 12) {
        s.push_str(pick_str(
            rng,
            &[", s'il te plaît", " s'il te plaît", ", stp", " svp"],
        ));
    }
    let end = if interrogative {
        *rng.pick(&[" ?", "?", " ?"])
    } else {
        *rng.pick(&[".", ".", ".", ".", "", " !"])
    };
    format!("{}{end}", cap(&s))
}

/// Tête d'une demande de recherche ; rend la phrase et si elle est interrogative.
pub(super) fn open_find(
    rng: &mut Rng,
    noun: &Noun,
    np: &str,
    allow_question: bool,
) -> (String, bool) {
    let roll = rng.below(12);
    if allow_question && roll == 0 {
        return (format!("Peux-tu me montrer {np}"), true);
    }
    if allow_question && roll == 1 {
        return (format!("{} sont {np}", noun.quels()), true);
    }
    let template = if roll == 2 {
        rng.pick(KEEP)
    } else {
        rng.pick(FIND)
    };
    (template.replace("{np}", np), false)
}

pub(super) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Une distance : valeur JSON, unité du registre, et sa forme écrite.
#[derive(Debug, Clone)]
pub struct Dist {
    pub(super) value: Value,
    pub(super) unit: &'static str,
    pub(super) bare: String,
}

impl Dist {
    pub(super) fn json(&self) -> Value {
        json!({"value": self.value, "unit": self.unit})
    }
    /// « de 500 m », « d'un kilomètre ».
    pub(super) fn de(&self) -> String {
        if self.bare.starts_with("un ") {
            format!("d'{}", self.bare)
        } else {
            format!("de {}", self.bare)
        }
    }
}

pub(super) fn dist(rng: &mut Rng) -> Dist {
    if rng.chance(1, 5) {
        let (value, forms): (Value, &[&str]) = match rng.below(6) {
            0 => (json!(1), &["1 km", "un kilomètre", "1 kilomètre"]),
            1 => (json!(2), &["2 km", "deux kilomètres", "2 kilomètres"]),
            2 => (json!(1.5), &["1,5 km", "1.5 km"]),
            3 => (json!(3), &["3 km", "3 kilomètres"]),
            4 => (json!(5), &["5 km", "cinq kilomètres"]),
            _ => (json!(0.5), &["0,5 km", "0.5 km"]),
        };
        let bare = (*rng.pick(forms)).to_string();
        return Dist {
            value,
            unit: "km",
            bare,
        };
    }
    let n = *rng.pick(&[
        20u64, 25, 30, 50, 50, 75, 100, 100, 120, 150, 150, 200, 200, 250, 300, 300, 350, 400, 500,
        500, 600, 700, 750, 800, 1000, 1200, 1500, 2000,
    ]);
    let number = if n >= 1000 && rng.chance(1, 2) {
        thousands(n)
    } else {
        n.to_string()
    };
    let bare = match rng.below(4) {
        0 => format!("{number} mètres"),
        1 => format!("{number}m"),
        _ => format!("{number} m"),
    };
    Dist {
        value: json!(n),
        unit: "m",
        bare,
    }
}

/// « à moins de 500 m d'une gare » ; `de_ref` vaut « d'une gare » ou « des gares ... ».
pub(super) fn near(rng: &mut Rng, target: &Noun, d: &Dist, de_ref: &str) -> String {
    let autour = format!("autour {de_ref}");
    let t = match rng.below(7) {
        0 | 1 => format!("à moins {} {de_ref}", d.de()),
        2 => format!("{{situé}} à moins {} {de_ref}", d.de()),
        3 => format!("dans un rayon {} {autour}", d.de()),
        4 => format!("à {} maximum {de_ref}", d.bare),
        5 => format!("à {} au plus {de_ref}", d.bare),
        _ => format!("{{localisé}} à moins {} {de_ref}", d.de()),
    };
    fill(&t, target, "")
}

/// Forme d'un nom suivi d'une valeur de champ texte.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Det {
    Les,
    Des,
    /// « d'une route nationale » : seulement quand la valeur a un adjectif ; sinon « des ».
    Dun,
}

pub(super) fn qualified(rng: &mut Rng, noun: &Noun, def: &FieldDef, val: &Val, det: Det) -> String {
    if let Some((sg, pl)) = val.adj {
        if rng.chance(2, 3) {
            return match det {
                Det::Les => format!("les {} {pl}", noun.pl),
                Det::Des => format!("des {} {pl}", noun.pl),
                Det::Dun => format!("{} {sg}", noun.dun()),
            };
        }
    }
    let Kind::Text { phrases, .. } = &def.kind else {
        unreachable!("qualified sur un champ non texte")
    };
    let phrase = fill(pick_str(rng, phrases), noun, val.v);
    match det {
        Det::Les => format!("les {} {phrase}", noun.pl),
        Det::Des | Det::Dun => format!("des {} {phrase}", noun.pl),
    }
}

/// Un nombre et sa tournure pour un champ numérique : (opérateur, valeur, tournure).
pub(super) fn numeric(rng: &mut Rng, def: &FieldDef) -> (&'static str, String, String) {
    let Kind::Number {
        min,
        max,
        step,
        gt,
        lt,
        gte,
        lte,
        ..
    } = &def.kind
    else {
        unreachable!("numeric sur un champ non numérique")
    };
    let n = min + step * rng.range(0, (max - min) / step);
    // 5.54, séance 3 (opérateur faux `<` pour `<=`) : les quatre opérateurs à parts égales,
    // deux tirages chacun ; « au moins », « au plus » sont courants dans un PLU (3:1 avant).
    let (op, list): (&str, &[&str]) = match rng.below(8) {
        0 | 1 => ("gt", gt),
        2 | 3 => ("lt", lt),
        4 | 5 => ("gte", gte),
        _ => ("lte", lte),
    };
    let shown = if n >= 1000 && rng.chance(1, 2) {
        thousands(n)
    } else {
        n.to_string()
    };
    let phrase = rng.pick(list).replace("{n}", &shown);
    (op, n.to_string(), phrase)
}

pub(super) fn text_fields(t: &Theme) -> Vec<&'static FieldDef> {
    t.fields
        .iter()
        .filter(|f| matches!(f.kind, Kind::Text { .. }))
        .collect()
}

pub(super) fn number_fields(t: &Theme) -> Vec<&'static FieldDef> {
    t.fields
        .iter()
        .filter(|f| matches!(f.kind, Kind::Number { .. }))
        .collect()
}

pub(super) fn vector(t: &Theme) -> bool {
    t.geom != Geom::Raster
}

/// Couche « cherchée » ou « de référence » ordinaire : vecteur, pas un réseau sans attribut,
/// pas le zonage (qui se lit comme une condition, pas comme un objet cherché).
pub(super) fn ordinary(t: &Theme) -> bool {
    vector(t) && t.key != "reseau" && t.key != "zonage"
}

pub(super) fn pick_theme(
    rng: &mut Rng,
    b: &Builder,
    pred: impl Fn(&Theme) -> bool,
) -> Option<&'static Theme> {
    let free = b.free(pred);
    if free.is_empty() {
        None
    } else {
        Some(*rng.pick(&free))
    }
}

pub(super) fn example(
    family: &'static str,
    b: Builder,
    rng: &mut Rng,
    request: String,
    expected: Value,
) -> Example {
    let focus = b.focus_ids();
    let inventory = b.finish(rng);
    Example {
        family,
        inventory,
        request,
        expected,
        retry: None,
        focus,
        listed: None,
    }
}

/// Un plan en cours : de quoi écrire la phrase, et ses appels.
pub(super) struct Draft {
    pub(super) b: Builder,
    pub(super) noun: &'static Noun,
    /// Groupe nominal complet, article compris : « les parcelles de la section AB ».
    pub(super) np: String,
    pub(super) calls: Vec<Value>,
}

impl Draft {
    /// Titre de carte déduit de la demande : le groupe nominal sans l'article.
    pub(super) fn title(&self) -> String {
        cap(self.np.strip_prefix("les ").unwrap_or(&self.np))
    }
}

// -- filtres ---------------------------------------------------------------
