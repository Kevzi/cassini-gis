//! Familles de filtres sur un champ, de zones tampons et de distances à une couche.

use super::*;

pub(super) fn draft_filter_eq(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    // Après 11.23 : les zones du PLU d'une catégorie dite en mots (« les zones agricoles du
    // PLU ») → une sélection sur `typezone`, égal au code ou commençant par lui.
    if rng.chance(1, 8) {
        let (_, pl, sel) = zone_category_select(rng, &mut b)?;
        let t = theme("zonage");
        let np = match rng.below(3) {
            0 => format!("les zones {pl} du PLU"),
            1 => format!("les zones {pl}"),
            _ => format!("les zones {pl} de {}", t.the_layer),
        };
        return Some(Draft {
            calls: vec![sel],
            b,
            noun: &t.noun,
            np,
        });
    }
    let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
    let def = *rng.pick(&text_fields(t));
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let val = *rng.pick(&field.values);
    let np = if rng.chance(1, 7) {
        format!(
            "les entités de la couche « {} » dont le champ {} vaut {}",
            layer.name, field.name, val.v
        )
    } else {
        qualified(rng, &t.noun, def, val, Det::Les)
    };
    Some(Draft {
        calls: vec![select(&layer.id, &field.name, "eq", val.v)],
        b,
        noun: &t.noun,
        np,
    })
}

pub(super) fn filtre_egalite(rng: &mut Rng) -> Option<Example> {
    let d = draft_filter_eq(rng)?;
    let (head, q) = open_find(rng, d.noun, &d.np, true);
    let request = finish(rng, &head, q, true);
    Some(example("filtre_egalite", d.b, rng, request, calls(d.calls)))
}

pub(super) fn draft_filter_numeric(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
    let def = *rng.pick(&number_fields(t));
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let (op, value, phrase) = numeric(rng, def);
    Some(Draft {
        calls: vec![select(&layer.id, &field.name, op, &value)],
        b,
        noun: &t.noun,
        np: format!("les {} {phrase}", t.noun.pl),
    })
}

/// « Garde seulement / ne garde que / conserve » : une sélection, jamais une suppression.
pub(super) fn garde_seulement(rng: &mut Rng) -> Option<Example> {
    if rng.chance(1, 4) {
        // « Dans la couche des parcelles, ne garde que celles de la section AB. »
        let mut b = Builder::new();
        let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
        let def = *rng.pick(&text_fields(t));
        let layer = b.add(rng, t.key, &[def.role], &[], &[]);
        let field = layer.field(def.role)?;
        let val = *rng.pick(&field.values);
        let Kind::Text { phrases, .. } = &def.kind else {
            return None;
        };
        let phrase = fill(pick_str(rng, phrases), &t.noun, val.v);
        let verb = rng.pick(KEEP).replace(" {np}", "").to_lowercase();
        let body = format!("Dans {}, {verb} {} {phrase}", t.the_layer, t.noun.ceux());
        let request = finish(rng, &body, false, false);
        let expected = calls(vec![select(&layer.id, &field.name, "eq", val.v)]);
        return Some(example("garde_seulement", b, rng, request, expected));
    }
    let d = if rng.chance(2, 3) {
        draft_filter_eq(rng)?
    } else {
        draft_filter_numeric(rng)?
    };
    let head = rng.pick(KEEP).replace("{np}", &d.np);
    let request = finish(rng, &head, false, true);
    Some(example(
        "garde_seulement",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}

pub(super) fn filtre_numerique(rng: &mut Rng) -> Option<Example> {
    let d = draft_filter_numeric(rng)?;
    let (mut head, q) = open_find(rng, d.noun, &d.np, true);
    // « Sélectionne les bâtiments de plus de N m de haut » nu est la tournure d'une phrase des
    // essais réels (RA04 de la recette d'Annecy, `training/tests/recouvrement.rs`) : « Sélectionne-moi »,
    // sans tirage de plus, que le reste du jeu ne bouge pas.
    if d.np.contains(" m de haut") {
        if let Some(rest) = head.strip_prefix("Sélectionne ") {
            head = format!("Sélectionne-moi {rest}");
        }
    }
    // « Montre-moi les … de plus de N m² » nu est une tournure d'une barre (relevé de 5.54, lot 2,
    // famille tirée seule à `FOCUS_SEED`) : « sur la carte » s'y ajoute, sans tirage de plus.
    if d.np.contains(" m²") {
        if let Some(rest) = head.strip_prefix("Montre-moi ") {
            head = format!("Montre-moi sur la carte {rest}");
        }
    }
    let request = finish(rng, &head, q, true);
    Some(example(
        "filtre_numerique",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}

pub(super) fn filtre_texte(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| {
        ordinary(t) && t.fields.iter().any(|f| matches!(f.kind, Kind::Name { .. }))
    })?;
    let def = t
        .fields
        .iter()
        .find(|f| matches!(f.kind, Kind::Name { .. }))?;
    let Kind::Name { fragments } = &def.kind else {
        return None;
    };
    let fragment = *rng.pick(fragments);
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let (op, phrase) = name_phrase(rng, fragment);
    let np = format!("les {} {phrase}", t.noun.pl);
    let (head, q) = open_find(rng, &t.noun, &np, true);
    let request = finish(rng, &head, q, false);
    let expected = calls(vec![select(&layer.id, &field.name, op, fragment)]);
    Some(example("filtre_texte", b, rng, request, expected))
}

/// Un filtre sur le nom : (opérateur, tournure) avec le fragment placé.
pub(super) fn name_phrase(rng: &mut Rng, fragment: &str) -> (&'static str, String) {
    let (op, p) = if rng.chance(1, 2) {
        let p = *rng.pick(&[
            "dont le nom contient « {f} »",
            "dont le nom comporte {f}",
            "avec « {f} » dans le nom",
            "dont le nom contient le mot {f}",
        ]);
        ("contains", p)
    } else {
        let p = *rng.pick(&[
            "dont le nom commence par « {f} »",
            "dont le nom débute par {f}",
            "dont le nom commence par {f}",
        ]);
        ("begins_with", p)
    };
    (op, p.replace("{f}", fragment))
}

/// « Les parcelles qui ne sont pas en section AB » : groupe nominal d'un filtre `ne`.
/// `chained` : la phrase porte une autre condition après, la tournure en « sauf celles ... »
/// la rattacherait à l'exception ; elle est laissée.
pub(super) fn different_np(
    rng: &mut Rng,
    noun: &Noun,
    field: &str,
    v: &str,
    phrase: &str,
    chained: bool,
) -> String {
    let roll = if chained {
        *rng.pick(&[0, 2])
    } else {
        rng.below(3)
    };
    match roll {
        0 => format!("les {} qui ne sont pas {phrase}", noun.pl),
        1 => format!(
            "{} les {} sauf {} {phrase}",
            if noun.fem { "toutes" } else { "tous" },
            noun.pl,
            noun.ceux()
        ),
        _ => format!("les {} dont le champ {field} est différent de {v}", noun.pl),
    }
}

pub(super) fn filtre_different(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
    let def = *rng.pick(&text_fields(t));
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let val = *rng.pick(&field.values);
    let Kind::Text { phrases, .. } = &def.kind else {
        return None;
    };
    let phrase = fill(pick_str(rng, phrases), &t.noun, val.v);
    let np = different_np(rng, &t.noun, &field.name, val.v, &phrase, false);
    let (head, q) = open_find(rng, &t.noun, &np, false);
    let request = finish(rng, &head, q, true);
    let expected = calls(vec![select(&layer.id, &field.name, "ne", val.v)]);
    Some(example("filtre_different", b, rng, request, expected))
}

// -- tampons ---------------------------------------------------------------

pub(super) const DISSOLVE: &[&str] = &[
    ", fusionné en une seule zone",
    " en fusionnant les zones",
    ", d'un seul tenant",
    " et fusionne les zones qui se touchent",
];

/// Analyse après 11.23 : la fusion dite dans une proposition à part, après la tête du tampon,
/// était perdue (`DISSOLVE` n'avait que des compléments collés à la tête).
pub(super) const DISSOLVE_APART: &[&str] = &[
    ", puis fusionne le résultat",
    " et fusionne le résultat",
    ", et regroupe le résultat en une seule zone",
    ". Fusionne ensuite les zones obtenues",
    " ; regroupe ensuite l'ensemble en une seule entité",
    ", puis fusionne l'ensemble",
];

/// Complément de fusion d'un tampon : collé à la tête, ou dans une proposition à part.
pub(super) fn dissolve_words(rng: &mut Rng) -> &'static str {
    if rng.chance(1, 2) {
        pick_str(rng, DISSOLVE_APART)
    } else {
        pick_str(rng, DISSOLVE)
    }
}

pub(super) fn tampon_head(rng: &mut Rng, d: &Dist, around: &str) -> String {
    match rng.below(8) {
        // « Fais-moi », pas « Fais une zone tampon ... autour des ... » : cette tournure nue est
        // celle de phrases des essais réels (`training/tests/recouvrement.rs`).
        0 => format!("Fais-moi une zone tampon {} autour {around}", d.de()),
        1 => format!("Crée un tampon {} autour {around}", d.de()),
        2 => format!("Trace un périmètre {} autour {around}", d.de()),
        3 => format!("Génère une zone {} autour {around}", d.de()),
        4 => format!("Tampon {} autour {around}", d.de()),
        // Après 5.49 : les têtes de `question_tampon_sans_distance` ont aussi leur plan, distance
        // écrite ; aucune tête n'appelle seule la question.
        5 => format!("Ajoute un tampon {} autour {around}", d.de()),
        6 => format!("Génère une zone tampon {} autour {around}", d.de()),
        _ => format!("Dessine une zone tampon {} autour {around}", d.de()),
    }
}

pub(super) fn tampon(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, vector)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let d = dist(rng);
    let around = match rng.below(4) {
        0 => format!("de la couche « {} »", layer.name),
        1 => format!("de {}", t.the_layer),
        _ => t.noun.des(),
    };
    let dissolve = rng.chance(1, 5);
    // Après 5.49 : la tête interrogative de `question_tampon_sans_distance`, distance écrite.
    let q = rng.chance(1, 8);
    let mut body = if q {
        format!("Peux-tu faire une zone tampon {} autour {around}", d.de())
    } else {
        tampon_head(rng, &d, &around)
    };
    if dissolve {
        body.push_str(dissolve_words(rng));
    }
    let request = finish(rng, &body, q, false);
    let expected = calls(vec![buffer(&layer.id, &d, dissolve)]);
    Some(example("tampon", b, rng, request, expected))
}

/// Champs texte d'un thème dont au moins deux valeurs ont un adjectif (classes de routes).
pub(super) fn adjective_fields(t: &Theme) -> Vec<&'static FieldDef> {
    text_fields(t)
        .into_iter()
        .filter(|f| match &f.kind {
            Kind::Text { values, .. } => values.iter().filter(|v| v.adj.is_some()).count() >= 2,
            _ => false,
        })
        .collect()
}

/// Analyse après 11.23 : une valeur dite par son adjectif au pluriel (« des routes
/// départementales ») parmi des valeurs voisines du même champ, elles aussi à adjectif, était
/// confondue avec une voisine. La couche porte la valeur dite et au moins une voisine ; rend la
/// couche, le champ, la valeur et le groupe « des routes départementales ».
pub(super) fn adjective_plural(
    rng: &mut Rng,
    b: &mut Builder,
    pred: impl Fn(&Theme) -> bool,
) -> Option<(Layer, &'static FieldDef, &'static Val, String)> {
    let t = pick_theme(rng, b, |t| pred(t) && !adjective_fields(t).is_empty())?;
    let def = *rng.pick(&adjective_fields(t));
    let Kind::Text { values, .. } = &def.kind else {
        return None;
    };
    let adj: Vec<&'static Val> = values.iter().filter(|v| v.adj.is_some()).collect();
    let val = *rng.pick(&adj);
    let others: Vec<&'static Val> = adj.iter().copied().filter(|v| v.v != val.v).collect();
    let other = *rng.pick(&others);
    let layer = b.add(
        rng,
        t.key,
        &[def.role],
        &[],
        &[(def.role, val.v), (def.role, other.v)],
    );
    let (_, pl) = val.adj?;
    Some((layer, def, val, format!("des {} {pl}", t.noun.pl)))
}

pub(super) fn tampon_filtre(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    if rng.chance(1, 3) {
        let (layer, def, val, around) = adjective_plural(rng, &mut b, ordinary)?;
        let field = layer.field(def.role)?;
        let d = dist(rng);
        let mut body = tampon_head(rng, &d, &around);
        let dissolve = rng.chance(1, 8);
        if dissolve {
            body.push_str(dissolve_words(rng));
        }
        let request = finish(rng, &body, false, false);
        let expected = calls(vec![
            select(&layer.id, &field.name, "eq", val.v),
            buffer(&step(1), &d, dissolve),
        ]);
        return Some(example("tampon_filtre", b, rng, request, expected));
    }
    let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
    let def = *rng.pick(&text_fields(t));
    let layer = b.add(rng, t.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let val = *rng.pick(&field.values);
    let d = dist(rng);
    let around = qualified(rng, &t.noun, def, val, Det::Des);
    let dissolve = rng.chance(1, 8);
    let mut body = tampon_head(rng, &d, &around);
    if dissolve {
        body.push_str(dissolve_words(rng));
    }
    let request = finish(rng, &body, false, false);
    let expected = calls(vec![
        select(&layer.id, &field.name, "eq", val.v),
        buffer(&step(1), &d, dissolve),
    ]);
    Some(example("tampon_filtre", b, rng, request, expected))
}

// -- distances -------------------------------------------------------------

/// Cible et référence : deux thèmes ordinaires de groupes différents.
pub(super) fn pair(rng: &mut Rng, b: &mut Builder) -> Option<(Layer, Layer)> {
    let t = pick_theme(rng, b, ordinary)?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let r = pick_theme(rng, b, ordinary)?;
    let reference = b.add(rng, r.key, &[], &[], &[]);
    Some((target, reference))
}

pub(super) fn de_ref(rng: &mut Rng, noun: &Noun) -> String {
    if rng.chance(1, 2) {
        noun.dun()
    } else {
        noun.des()
    }
}

pub(super) fn draft_distance(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    let (target, reference) = pair(rng, &mut b)?;
    let d = dist(rng);
    let r = de_ref(rng, &reference.theme.noun);
    let np = format!(
        "les {} {}",
        target.theme.noun.pl,
        near(rng, &target.theme.noun, &d, &r)
    );
    Some(Draft {
        calls: vec![
            buffer(&reference.id, &d, false),
            intersect(&target.id, &step(1)),
        ],
        b,
        noun: &target.theme.noun,
        np,
    })
}

pub(super) fn distance(rng: &mut Rng) -> Option<Example> {
    let d = draft_distance(rng)?;
    let (head, q) = open_find(rng, d.noun, &d.np, true);
    let request = finish(rng, &head, q, true);
    Some(example("distance", d.b, rng, request, calls(d.calls)))
}

/// Référence filtrée par un champ texte : rend la couche, le groupe « des gares de la ligne D »
/// et le `select` à placer avant le tampon.
pub(super) fn filtered_reference(rng: &mut Rng, b: &mut Builder) -> Option<(Layer, String, Value)> {
    let out = filtered_reference_words(rng, b);
    if out.is_some() {
        written_condition();
    }
    out
}

pub(super) fn filtered_reference_words(
    rng: &mut Rng,
    b: &mut Builder,
) -> Option<(Layer, String, Value)> {
    if rng.chance(1, 4) {
        if let Some(named) = named_reference(rng, b) {
            return Some(named);
        }
    }
    let r = pick_theme(rng, b, |t| ordinary(t) && !text_fields(t).is_empty())?;
    let def = *rng.pick(&text_fields(r));
    let layer = b.add(rng, r.key, &[def.role], &[], &[]);
    let field = layer.field(def.role)?;
    let val = *rng.pick(&field.values);
    let det = if rng.chance(1, 2) { Det::Dun } else { Det::Des };
    let words = qualified(rng, &r.noun, def, val, det);
    let sel = select(&layer.id, &field.name, "eq", val.v);
    Some((layer, words, sel))
}

/// Constat durable après 11.23 : une référence désignée par son nom propre (« de la gare des
/// Ardoines ») perdait sa sélection. La couche liste ce nom et d'autres dans son champ de nom ;
/// rend la couche, « de la gare Les Ardoines » et la sélection sur ce champ.
pub(super) fn named_reference(rng: &mut Rng, b: &mut Builder) -> Option<(Layer, String, Value)> {
    let free: Vec<&(&str, &str, &[Val])> = NAMED_PLACES
        .iter()
        .filter(|(key, ..)| !b.free(|t| t.key == *key).is_empty())
        .collect();
    if free.is_empty() {
        return None;
    }
    let (key, de, names) = **rng.pick(&free);
    let layer = b.add(rng, key, &["nom"], &[], &[]);
    let mut idx: Vec<usize> = (0..names.len()).collect();
    rng.shuffle(&mut idx);
    let k = rng.range(2, names.len().min(4) as u64) as usize;
    let listed: Vec<&'static Val> = idx[..k].iter().map(|&i| &names[i]).collect();
    let name = listed[0].v;
    let field = b.set_values(&layer.id, "nom", &listed)?;
    let sel = select(&layer.id, &field, "eq", name);
    Some((layer, format!("{de} {name}"), sel))
}

pub(super) fn draft_distance_ref(rng: &mut Rng) -> Option<Draft> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, ordinary)?;
    let target = b.add(rng, t.key, &[], &[], &[]);
    let (_, words, sel) = filtered_reference(rng, &mut b)?;
    let d = dist(rng);
    let np = format!("les {} {}", t.noun.pl, near(rng, &t.noun, &d, &words));
    Some(Draft {
        calls: vec![
            sel,
            buffer(&step(1), &d, false),
            intersect(&target.id, &step(2)),
        ],
        b,
        noun: &t.noun,
        np,
    })
}

pub(super) fn distance_reference_filtree(rng: &mut Rng) -> Option<Example> {
    let d = draft_distance_ref(rng)?;
    let (head, q) = open_find(rng, d.noun, &d.np, true);
    let request = finish(rng, &head, q, true);
    Some(example(
        "distance_reference_filtree",
        d.b,
        rng,
        request,
        calls(d.calls),
    ))
}

// -- zones et intersections ------------------------------------------------
