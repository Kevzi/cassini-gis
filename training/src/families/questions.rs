//! Familles de questions posées à l'utilisateur quand la demande est incomplète.

use super::*;

pub(super) fn missing_layer_question(rng: &mut Rng, of_none: &str) -> String {
    match rng.below(4) {
        0 => format!("Aucune couche {of_none} dans le projet : laquelle faut-il utiliser ?"),
        1 => format!(
            "Je ne trouve aucune couche {of_none} dans le projet. Laquelle dois-je utiliser ?"
        ),
        2 => format!(
            "Le projet ne contient pas de couche {of_none} : quelle couche faut-il prendre ?"
        ),
        _ => format!(
            "Aucune couche {of_none} n'est dans le projet. Quelle couche faut-il utiliser ?"
        ),
    }
}

pub(super) fn missing_field_question(rng: &mut Rng, layer: &str, label: &str) -> String {
    match rng.below(3) {
        0 => {
            format!("La couche « {layer} » n'a aucun champ {label} : quel champ faut-il utiliser ?")
        }
        1 => format!("Aucun champ {label} dans la couche « {layer} » : lequel faut-il utiliser ?"),
        _ => format!(
            "Je ne vois pas de champ {label} dans la couche « {layer} ». Lequel dois-je prendre ?"
        ),
    }
}

/// La demande nomme une couche dont aucun nom de couche ni aucun fichier ne parle.
pub(super) fn question_couche_absente(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    if rng.chance(1, 6) {
        // « Constructible » sans zonage du PLU.
        b.exclude("zonage");
        b.add(rng, "parcelles", &[], &[], &[]);
        let r = pick_theme(rng, &b, |t| ordinary(t) && t.geom == Geom::Point)?;
        b.add(rng, r.key, &[], &[], &[]);
        let d = dist(rng);
        let rr = de_ref(rng, &r.noun);
        let np = format!(
            "les parcelles constructibles {}",
            near(rng, &theme("parcelles").noun, &d, &rr)
        );
        let (head, q) = open_find(rng, &theme("parcelles").noun, &np, true);
        let request = finish(rng, &head, q, false);
        let expected = question(missing_layer_question(rng, theme("zonage").of_none));
        return Some(example(
            "question_couche_absente",
            b,
            rng,
            request,
            expected,
        ));
    }
    let absent = *rng.pick(&THEMES.iter().filter(|t| ordinary(t)).collect::<Vec<_>>());
    b.exclude(absent.key);
    let p = pick_theme(rng, &b, ordinary)?;
    let present = b.add(rng, p.key, &[], &[], &[]);
    let a = &absent.noun;
    let d = dist(rng);
    let (body, q) = match rng.below(5) {
        0 => (tampon_head(rng, &d, &a.des()), false),
        1 => {
            let r = de_ref(rng, a);
            let np = format!("les {} {}", p.noun.pl, near(rng, &p.noun, &d, &r));
            open_find(rng, &p.noun, &np, true)
        }
        2 => {
            let np = format!(
                "les {} {}",
                a.pl,
                near(rng, a, &d, &present.theme.noun.des())
            );
            open_find(rng, a, &np, true)
        }
        3 => match text_fields(absent).first() {
            Some(def) => {
                let Kind::Text { values, .. } = &def.kind else {
                    return None;
                };
                let val = rng.pick(values);
                let np = qualified(rng, a, def, val, Det::Les);
                open_find(rng, a, &np, true)
            }
            None => (format!("Décris-moi {}", absent.the_layer), false),
        },
        _ => (format!("Décris-moi {}", absent.the_layer), false),
    };
    let request = finish(rng, &body, q, false);
    let expected = question(missing_layer_question(rng, absent.of_none));
    Some(example(
        "question_couche_absente",
        b,
        rng,
        request,
        expected,
    ))
}

/// La couche existe, mais aucun de ses champs ne porte le critère de la demande. 5.54,
/// séance 3 : une fois sur quatre, le champ manque à une demande à plusieurs conditions (cible
/// filtrée et distance, ou constructible et distance) ; une fois sur quatre, la même demande avec
/// le champ présent donne le plan (contraste) ; la moitié reste la question courte d'avant.
pub(super) fn question_champ_absent(rng: &mut Rng) -> Option<Example> {
    match rng.below(4) {
        0 => {
            let constructible = rng.chance(1, 3);
            return long_field_case(rng, constructible, false).map(|(e, _)| e);
        }
        1 => {
            let constructible = rng.chance(1, 3);
            return long_field_case(rng, constructible, true).map(|(e, _)| e);
        }
        _ => {}
    }
    let mut b = Builder::new();
    if rng.chance(1, 5) {
        // « Constructible » avec un zonage sans champ de type de zone.
        b.add(rng, "parcelles", &[], &[], &[]);
        // Sans libellé non plus : « Zone urbaine » contredirait la question.
        let z = b.add(rng, "zonage", &[], &["zone", "libelle"], &[]);
        let np = format!(
            "les parcelles {}",
            rng.pick(&[
                "constructibles",
                "en zone constructible",
                "constructibles du PLU"
            ])
        );
        let (head, q) = open_find(rng, &theme("parcelles").noun, &np, true);
        let request = finish(rng, &head, q, false);
        let label = theme("zonage").field("zone")?.label;
        let expected = question(missing_field_question(rng, &z.name, label));
        return Some(example("question_champ_absent", b, rng, request, expected));
    }
    let t = pick_theme(rng, &b, |t| {
        ordinary(t)
            && t.fields
                .iter()
                .any(|f| matches!(f.kind, Kind::Text { .. } | Kind::Number { .. }))
    })?;
    let defs: Vec<&FieldDef> = t
        .fields
        .iter()
        .filter(|f| matches!(f.kind, Kind::Text { .. } | Kind::Number { .. }))
        .collect();
    let def = *rng.pick(&defs);
    let layer = b.add(rng, t.key, &[], &[def.role], &[]);
    let np = match &def.kind {
        Kind::Number { .. } => {
            let (_, _, phrase) = numeric(rng, def);
            format!("les {} {phrase}", t.noun.pl)
        }
        Kind::Text { values, .. } => {
            let val = rng.pick(values);
            qualified(rng, &t.noun, def, val, Det::Les)
        }
        _ => return None,
    };
    let (head, q) = open_find(rng, &t.noun, &np, true);
    let request = finish(rng, &head, q, true);
    let expected = question(missing_field_question(rng, &layer.name, def.label));
    Some(example("question_champ_absent", b, rng, request, expected))
}

/// Une demande à plusieurs conditions dont un critère porte sur un champ (5.54, séance 3) : la
/// cible filtrée par un champ texte ou numérique à une distance d'une référence, ou les parcelles
/// constructibles (champ de type de zone du zonage) à une distance d'une référence, avec un PDF
/// une fois sur quatre. Champ absent (`present` faux) : la question du champ manquant ; présent :
/// le plan du brouillon. Rend aussi la définition du champ (tests).
pub(super) fn long_field_case(
    rng: &mut Rng,
    constructible: bool,
    present: bool,
) -> Option<(Example, &'static FieldDef)> {
    let mut b = Builder::new();
    let (noun, np, owner, def, plan): (
        &'static Noun,
        String,
        String,
        &'static FieldDef,
        Vec<Value>,
    ) = if constructible {
        let parcelles = b.add(rng, "parcelles", &[], &[], &[]);
        let noun = &theme("parcelles").noun;
        let def = theme("zonage").field("zone")?;
        // Sans libellé : « Zone urbaine » contredirait la question, ou appellerait une
        // sélection sur ce champ.
        let zonage = if present {
            b.add(rng, "zonage", &["zone"], &["libelle"], &[("zone", "U")])
        } else {
            b.add(rng, "zonage", &[], &["zone", "libelle"], &[])
        };
        let words = *rng.pick(&[
            "constructibles",
            "constructibles du PLU",
            "en zone constructible",
        ]);
        let r = pick_theme(rng, &b, |t| {
            ordinary(t) && matches!(t.geom, Geom::Point | Geom::Line)
        })?;
        let reference = b.add(rng, r.key, &[], &[], &[]);
        let d = dist(rng);
        let rr = de_ref(rng, &r.noun);
        let np = format!("les parcelles {words} {}", near(rng, noun, &d, &rr));
        let plan = match zonage.field("zone") {
            Some(f) => vec![
                select(&zonage.id, &f.name, "eq", "U"),
                buffer(&reference.id, &d, false),
                intersect(&parcelles.id, &step(1)),
                intersect(&step(3), &step(2)),
            ],
            None => Vec::new(),
        };
        (noun, np, zonage.name.clone(), def, plan)
    } else {
        let t = pick_theme(rng, &b, |t| {
            ordinary(t)
                && t.fields
                    .iter()
                    .any(|f| matches!(f.kind, Kind::Text { .. } | Kind::Number { .. }))
        })?;
        let defs: Vec<&'static FieldDef> = t
            .fields
            .iter()
            .filter(|f| matches!(f.kind, Kind::Text { .. } | Kind::Number { .. }))
            .collect();
        let def = *rng.pick(&defs);
        let layer = if present {
            b.add(rng, t.key, &[def.role], &[], &[])
        } else {
            b.add(rng, t.key, &[], &[def.role], &[])
        };
        let field = layer.field(def.role).cloned();
        let (head, sel) = match &def.kind {
            Kind::Number { .. } => {
                let (op, value, phrase) = numeric(rng, def);
                let sel = field
                    .as_ref()
                    .map(|f| select(&layer.id, &f.name, op, &value));
                (format!("les {} {phrase}", t.noun.pl), sel)
            }
            Kind::Text { values, .. } => {
                let val: &'static Val = match &field {
                    Some(f) => f.values[rng.below(f.values.len())],
                    None => rng.pick(values),
                };
                // Champ absent : aucun autre champ de la couche ne liste la valeur, qu'un plan
                // prendrait à bon droit.
                if field.is_none()
                    && layer
                        .fields
                        .iter()
                        .any(|f| f.values.iter().any(|l| same_value(l.v, val)))
                {
                    return None;
                }
                let sel = field
                    .as_ref()
                    .map(|f| select(&layer.id, &f.name, "eq", val.v));
                (qualified(rng, &t.noun, def, val, Det::Les), sel)
            }
            _ => return None,
        };
        let r = pick_theme(rng, &b, ordinary)?;
        let reference = b.add(rng, r.key, &[], &[], &[]);
        let d = dist(rng);
        let rr = de_ref(rng, &r.noun);
        let np = format!("{head} {}", near(rng, &t.noun, &d, &rr));
        let plan = match sel {
            Some(sel) => vec![
                sel,
                buffer(&reference.id, &d, false),
                intersect(&step(1), &step(2)),
            ],
            None => Vec::new(),
        };
        (&t.noun, np, layer.name.clone(), def, plan)
    };
    if present == plan.is_empty() {
        return None;
    }
    let mut d = Draft {
        b,
        noun,
        np,
        calls: plan,
    };
    let with_pdf = rng.chance(1, 4);
    let (mut head, q) = open_find(rng, d.noun, &d.np, !with_pdf);
    if with_pdf {
        let (clause, title) = pdf_clause(rng, &d);
        head.push_str(&clause);
        d.calls.push(pdf(&title));
    }
    let request = finish(rng, &head, q, !with_pdf);
    let expected = if present {
        calls(d.calls)
    } else {
        question(missing_field_question(rng, &owner, def.label))
    };
    Some((
        example("question_champ_absent", d.b, rng, request, expected),
        def,
    ))
}

/// Deux valeurs voisines : la forme normalisée de l'une contient l'autre (« N » et « Nh »,
/// « mixte » et « mixte dense »). Une valeur voisine d'une valeur listée n'est jamais « absente ».
pub(super) fn overlapping(a: &str, b: &str) -> bool {
    let (a, b) = (crate::normalize(a), crate::normalize(b));
    a.contains(&b) || b.contains(&a)
}

/// Les mots d'un texte normalisé.
pub(super) fn norm_words(text: &str) -> Vec<String> {
    crate::normalize(text)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// `inner` est une suite de mots entière de `outer` (formes normalisées).
pub(super) fn has_words(outer: &str, inner: &str) -> bool {
    let (o, i) = (norm_words(outer), norm_words(inner));
    !i.is_empty() && o.windows(i.len()).any(|w| w == i.as_slice())
}

/// Une valeur `listed` d'un autre champ ou d'une autre couche désigne la valeur demandée : mêmes
/// mots, l'une dans l'autre, la valeur ou ses formes d'adjectif (« nationale », « nationales »).
pub(super) fn same_value(listed: &str, val: &Val) -> bool {
    let forms = std::iter::once(val.v).chain(val.adj.into_iter().flat_map(|(sg, pl)| [sg, pl]));
    forms
        .into_iter()
        .any(|f| has_words(listed, f) || has_words(f, listed))
}

/// Une valeur demandée que l'inventaire rendu liste ailleurs que dans le champ visé (autre champ
/// de la couche, cible, référence ou distraction) : la question serait fausse.
pub(super) fn listed_elsewhere(inventory: &Value, layer_id: &str, field: &str, val: &Val) -> bool {
    inventory["layers"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|l| {
            l["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |f| (l, f))
        })
        .filter(|(l, f)| l["layer_id"] != layer_id || f["name"] != field)
        .flat_map(|(_, f)| f["values"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .any(|v| same_value(v, val))
}

/// Un champ texte dont le noyau montrerait toutes les valeurs (clé `values`) : au plus
/// `MAX_VALUES` valeurs distinctes, et au moins deux pour qu'une reste listée quand une manque.
pub(super) fn listable(def: &FieldDef) -> bool {
    matches!(&def.kind, Kind::Text { values, .. }
        if (2..=cassini_core::agent_inventory::MAX_VALUES).contains(&values.len()))
}

/// La question d'une valeur absente des valeurs connues d'un champ : la couche, le champ, la
/// valeur demandée et les valeurs listées, pour que l'utilisateur réponde d'un mot.
pub(super) fn missing_value_question(
    rng: &mut Rng,
    layer: &str,
    field: &str,
    value: &str,
    listed: &[&str],
) -> String {
    let list = listed.join(", ");
    match rng.below(4) {
        0 => format!(
            "Le champ {field} de la couche « {layer} » n'a pas de valeur « {value} » (valeurs : \
             {list}) : laquelle faut-il prendre ?"
        ),
        1 => format!(
            "La couche « {layer} » n'a aucune valeur « {value} » dans son champ {field} \
             (valeurs : {list}). Laquelle dois-je utiliser ?"
        ),
        2 => format!(
            "Je ne trouve pas la valeur « {value} » dans le champ {field} de la couche \
             « {layer} », dont les valeurs sont {list}. Laquelle faut-il retenir ?"
        ),
        _ => format!(
            "Aucune valeur « {value} » au champ {field} de la couche « {layer} » (valeurs : \
             {list}) : laquelle veux-tu ?"
        ),
    }
}

/// 5.54, séance 3 (plan au lieu d'une question) : la valeur demandée manque aux valeurs connues
/// d'un champ. Trois branches : le filtre seul, la cible filtrée à une distance d'une référence
/// (PDF une fois sur quatre), le zonage « en zone {code} ». Deux fois sur trois la valeur manque
/// (question), une fois sur trois elle est listée (le plan, même phrase). Une fois sur six, la
/// valeur porte sur un champ de nom, montré sans clé `values` : le plan avec la valeur écrite,
/// jamais une question.
pub(super) fn question_valeur_absente(rng: &mut Rng) -> Option<Example> {
    if rng.chance(1, 6) {
        return unlisted_name_plan(rng);
    }
    let branch = rng.below(3);
    let ask = rng.chance(2, 3);
    missing_value_case(rng, branch, ask)
}

/// Contraste de `question_valeur_absente` : un nom cherché dans un champ de nom, que l'inventaire
/// montre sans valeurs (trop variées) → `contains` ou `begins_with` sur le fragment écrit.
pub(super) fn unlisted_name_plan(rng: &mut Rng) -> Option<Example> {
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
    let request = finish(rng, &head, q, true);
    let plan = calls(vec![select(&layer.id, &field.name, op, fragment)]);
    Some(example("question_valeur_absente", b, rng, request, plan))
}

/// Une branche de `question_valeur_absente` : 0 filtre seul, 1 cible filtrée et distance, 2
/// zonage. `ask` : la valeur manque (question) ; sinon elle est listée (plan).
pub(super) fn missing_value_case(rng: &mut Rng, branch: usize, ask: bool) -> Option<Example> {
    let mut b = Builder::new();
    // `asked` : la valeur demandée ; `value` : sa forme écrite dans la demande, que la question
    // cite.
    let (noun, np, sel, layer_id, layer_name, field_name, value, listed, asked): (
        &'static Noun,
        String,
        Value,
        String,
        String,
        String,
        String,
        Vec<&'static Val>,
        Val,
    );
    let mut calls_after: Vec<Value> = Vec::new();
    if branch == 2 {
        // Le zonage : « en zone AU » est présent dès qu'une valeur est de la catégorie (le code,
        // ou le code suivi d'un indice en minuscule : `in_zone_category`) ; absent sinon. « Zone A »
        // demandée à côté de `AUc` est absente.
        let (_, _, code, category) = *rng.pick(ZONE_CATEGORIES);
        let t = pick_theme(rng, &b, |t| {
            ordinary(t) && !AREAS.iter().any(|a| a.key == t.key)
        })?;
        let target = b.add(rng, t.key, &[], &[], &[]);
        let (zonage, shown) = if ask {
            let z = b.add(rng, "zonage", &["zone"], &["libelle"], &[]);
            let shown: Vec<&'static Val> = z
                .field("zone")?
                .values
                .iter()
                .copied()
                .filter(|v| !in_zone_category(code, v.v))
                .collect();
            if shown.is_empty() {
                return None;
            }
            b.set_values(&z.id, "zone", &shown)?;
            (z, shown)
        } else {
            let forced = *rng.pick(category);
            let z = b.add(rng, "zonage", &["zone"], &["libelle"], &[("zone", forced)]);
            let mut shown = z.field("zone")?.values.clone();
            // Le code lui-même forcé : aucune sous-zone de la catégorie (`zone_category_select`).
            if forced == code {
                shown.retain(|v| v.v == code || !in_zone_category(code, v.v));
                b.set_values(&z.id, "zone", &shown)?;
            }
            (z, shown)
        };
        let field = zonage.field("zone")?.name.clone();
        let op = zone_operator(code, shown.iter().map(|v| v.v));
        let words = match rng.below(4) {
            0 | 1 => format!("en zone {code}"),
            2 => format!("{} en zone {code}", t.noun.agree("situé")),
            _ => format!("{} en zone {code} du PLU", t.noun.agree("classé")),
        };
        sel = select(&zonage.id, &field, op, code);
        if rng.chance(1, 2) {
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let rr = de_ref(rng, &r.noun);
            np = format!("les {} {words} {}", t.noun.pl, near(rng, &t.noun, &d, &rr));
            calls_after = vec![
                buffer(&reference.id, &d, false),
                intersect(&target.id, &step(1)),
                intersect(&step(3), &step(2)),
            ];
        } else {
            np = format!("les {} {words}", t.noun.pl);
            calls_after = vec![intersect(&target.id, &step(1))];
        }
        noun = &t.noun;
        layer_id = zonage.id.clone();
        layer_name = zonage.name.clone();
        field_name = field;
        value = code.to_string();
        listed = shown;
        asked = Val { v: code, adj: None };
    } else {
        let t = pick_theme(rng, &b, |t| {
            ordinary(t) && text_fields(t).into_iter().any(listable)
        })?;
        let defs: Vec<&'static FieldDef> =
            text_fields(t).into_iter().filter(|d| listable(d)).collect();
        let def = *rng.pick(&defs);
        let Kind::Text { values, .. } = &def.kind else {
            return None;
        };
        let layer = b.add(rng, t.key, &[def.role], &[], &[]);
        let field = layer.field(def.role)?.clone();
        let mut shown = field.values.clone();
        let val: &'static Val = if ask {
            let free: Vec<&'static Val> = values
                .iter()
                .filter(|v| shown.iter().all(|l| !overlapping(v.v, l.v)))
                .collect();
            if free.is_empty() {
                // Toutes listées (ou voisines d'une listée) : on en retire une, voisine d'aucune
                // des autres.
                let removable: Vec<&'static Val> = shown
                    .iter()
                    .copied()
                    .filter(|v| {
                        shown
                            .iter()
                            .filter(|l| l.v != v.v)
                            .all(|l| !overlapping(v.v, l.v))
                    })
                    .collect();
                if removable.is_empty() {
                    return None;
                }
                let val = *rng.pick(&removable);
                shown.retain(|l| l.v != val.v);
                b.set_values(&layer.id, def.role, &shown)?;
                val
            } else {
                free[rng.below(free.len())]
            }
        } else {
            shown[rng.below(shown.len())]
        };
        // Aucun champ de nom de la couche (montré sans valeurs) ne porterait la valeur : un
        // `contains` y serait un plan.
        if ask
            && layer.fields.iter().any(|f| match &f.def.kind {
                Kind::Name { fragments } => fragments.iter().any(|g| same_value(g, val)),
                _ => false,
            })
        {
            return None;
        }
        let head = qualified(rng, &t.noun, def, val, Det::Les);
        // La valeur telle que la demande l'écrit : le code, ou sa forme d'adjectif.
        let forms = std::iter::once(val.v).chain(val.adj.into_iter().flat_map(|(sg, pl)| [pl, sg]));
        let written = forms
            .into_iter()
            .find(|f| has_words(&head, f))
            .unwrap_or(val.v);
        sel = select(&layer.id, &field.name, "eq", val.v);
        if branch == 1 {
            let r = pick_theme(rng, &b, ordinary)?;
            let reference = b.add(rng, r.key, &[], &[], &[]);
            let d = dist(rng);
            let rr = de_ref(rng, &r.noun);
            np = format!("{head} {}", near(rng, &t.noun, &d, &rr));
            calls_after = vec![
                buffer(&reference.id, &d, false),
                intersect(&step(1), &step(2)),
            ];
        } else {
            np = head;
        }
        noun = &t.noun;
        layer_id = layer.id.clone();
        layer_name = layer.name.clone();
        field_name = field.name.clone();
        value = written.to_string();
        listed = shown;
        asked = Val {
            v: val.v,
            adj: val.adj,
        };
    }
    let mut plan = vec![sel];
    plan.extend(calls_after);
    let mut d = Draft {
        b,
        noun,
        np,
        calls: plan,
    };
    let with_pdf = branch == 1 && rng.chance(1, 4);
    let (mut head, q) = open_find(rng, d.noun, &d.np, !with_pdf);
    if with_pdf {
        let (clause, title) = pdf_clause(rng, &d);
        head.push_str(&clause);
        d.calls.push(pdf(&title));
    }
    let request = finish(rng, &head, q, !with_pdf);
    if !ask {
        return Some(example(
            "question_valeur_absente",
            d.b,
            rng,
            request,
            calls(d.calls),
        ));
    }
    let names: Vec<&str> = listed.iter().map(|v| v.v).collect();
    let expected = question(missing_value_question(
        rng,
        &layer_name,
        &field_name,
        &value,
        &names,
    ));
    let mut e = example("question_valeur_absente", d.b, rng, request, expected);
    // Une autre couche ou un autre champ du rendu (cible, référence, distraction) qui liste la
    // valeur : la question serait fausse.
    if listed_elsewhere(&e.inventory, &layer_id, &field_name, &asked) {
        return None;
    }
    e.listed = Some(Listed {
        layer_id,
        field: field_name,
        values: names.iter().map(|v| v.to_string()).collect(),
    });
    Some(e)
}

// -- refus -----------------------------------------------------------------

/// « à partir de l'accessibilité » / « à partir de la couche « X » » : le sujet d'un raster après
/// « à partir ».
pub(super) fn s_de(subject: &str) -> String {
    format!("de {subject}")
        .replace("de le ", "du ")
        .replace("de les ", "des ")
}

/// Après 5.49 (RA09 d'Annecy, « tampon autour des routes » sans distance : 10 m inventés) : un
/// tampon dont la demande n'écrit aucune distance → la question de la distance, jamais une
/// distance devinée. Mêmes verbes que `tampon`, son contrepoids ; jamais la tête « Fais un
/// tampon autour », celle de RA09.
pub(super) fn question_tampon_sans_distance(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    // Jamais le réseau routier : « Crée un tampon autour des routes » serait à un mot de RA09.
    let t = pick_theme(rng, &b, |t| vector(t) && t.group != "voirie")?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    // Aucun chiffre dans la demande : un nom de couche qui en porte (« ZNIEFF de type 1 et 2 »)
    // n'y est pas recopié, pour qu'aucun nombre ne passe pour une distance.
    let named = !layer.name.chars().any(|c| c.is_ascii_digit());
    let around = match rng.below(4) {
        0 if named => format!("de la couche « {} »", layer.name),
        1 => format!("de {}", t.the_layer),
        _ => t.noun.des(),
    };
    let (mut body, q) = match rng.below(8) {
        0 => (format!("Fais-moi une zone tampon autour {around}"), false),
        1 => (format!("Crée un tampon autour {around}"), false),
        2 => (format!("Trace un périmètre autour {around}"), false),
        3 => (format!("Génère une zone tampon autour {around}"), false),
        4 => (format!("Tampon autour {around}"), false),
        5 => (format!("Dessine une zone tampon autour {around}"), false),
        6 => (
            format!("Peux-tu faire une zone tampon autour {around}"),
            true,
        ),
        _ => (format!("Ajoute un tampon autour {around}"), false),
    };
    if rng.chance(1, 6) {
        body.push_str(dissolve_words(rng));
    }
    let request = finish(rng, &body, q, false);
    let text = match rng.below(3) {
        0 => format!(
            "Quelle distance faut-il pour le tampon autour de la couche « {} » ?",
            layer.name
        ),
        1 => format!(
            "De quelle distance faut-il faire le tampon autour de la couche « {} » (en m ou en km) ?",
            layer.name
        ),
        _ => format!(
            "La demande ne donne pas de distance : quelle largeur faut-il au tampon autour de la couche « {} » ?",
            layer.name
        ),
    };
    Some(example(
        "question_tampon_sans_distance",
        b,
        rng,
        request,
        question(text),
    ))
}

/// Une isochrone dont l'origine est un lieu nommé, sans coordonnées : aucune commande ne
/// trouve un point à partir d'un nom, la réponse est une question qui demande le point. La
/// couche du lieu est le plus souvent dans l'inventaire (depuis 5.17) : c'est là que le modèle
/// inventait l'origine. « D'une gare », sans dire laquelle, est une question aussi.
pub(super) fn question_isochrone(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    network(rng, &mut b);
    let commune = *rng.pick(COMMUNES);
    // L'origine : un lieu, le plus souvent présent comme couche (la couche ne donne pas le
    // point), parfois un lieu sans couche.
    let (origin, theme_key) = if rng.chance(5, 6) {
        let (origin, key) = place_with_layer(rng);
        (origin, Some(key))
    } else {
        let origin = match rng.below(3) {
            0 => format!("la mairie {}", de_place(commune)),
            1 => "la place du marché".to_string(),
            _ => format!("l'église {}", de_place(commune)),
        };
        (origin, None)
    };
    let mut present = None;
    if let Some(k) = theme_key {
        if rng.chance(5, 6) && b.free(|t| t.key == k).len() == 1 {
            b.add(rng, k, &[], &[], &[]);
            present = Some(theme(k));
        }
    }
    // « D'une gare » : la couche est là, la demande ne dit pas laquelle.
    let indefinite = present.filter(|_| rng.chance(1, 5));
    let origin = match indefinite {
        Some(t) => t.noun.un(),
        None => origin,
    };
    let tr = travel(rng);
    let (duration, mode) = (&tr.duration, tr.mode);
    let (body, q) = match rng.below(8) {
        0 => (
            format!("Calcule l'isochrone {} {mode} depuis {origin}", tr.de()),
            false,
        ),
        1 => (
            format!("Quelle zone atteint-on en {duration} {mode} depuis {origin}"),
            true,
        ),
        2 => (
            format!("Montre la zone accessible {mode} en {duration} depuis {origin}"),
            false,
        ),
        3 => (
            format!(
                "Jusqu'où peut-on aller {mode} en {duration} en partant {}",
                de_word(&origin)
            ),
            true,
        ),
        // La cible citée : « les parcelles à 10 min à pied de la gare de X ».
        _ => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && t.geom != Geom::Line)?;
            b.add(rng, t.key, &[], &[], &[]);
            let np = format!(
                "les {} {}",
                t.noun.pl,
                travel_clause(rng, &t.noun, &tr, &origin)
            );
            open_find(rng, &t.noun, &np, true)
        }
    };
    let request = finish(rng, &body, q, false);
    let expected = question(match indefinite {
        Some(t) => match rng.below(2) {
            0 => format!(
                "Depuis {} {} faut-il partir : quelles sont ses coordonnées X et Y, avec leur système ?",
                if t.noun.fem { "quelle" } else { "quel" },
                t.noun.sg
            ),
            _ => format!(
                "{} {} faut-il prendre pour départ, et quelles sont ses coordonnées (X, Y et système) ?",
                if t.noun.fem { "Quelle" } else { "Quel" },
                t.noun.sg
            ),
        },
        None => match rng.below(4) {
            0 => format!(
                "Je n'ai pas les coordonnées de {origin} : peux-tu donner le point de départ en X et Y, avec son système de coordonnées ?"
            ),
            1 => "Quelles sont les coordonnées du point de départ (X, Y et système, par exemple Lambert-93) ?".to_string(),
            2 => format!(
                "Depuis quel point exact faut-il partir : quelles sont les coordonnées de {origin} et leur système (Lambert-93 ou WGS84) ?"
            ),
            _ => cassini_core::point::GUARD_QUESTION.to_string(),
        },
    });
    Some(example("question_isochrone", b, rng, request, expected))
}

// -- une seule étape -------------------------------------------------------
