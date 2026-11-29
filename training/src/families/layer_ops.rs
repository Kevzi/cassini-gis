//! Familles de retrait de couche et de reprojection avant analyse.

use super::*;

pub(super) fn remove_call(id: &str) -> Value {
    json!({"command": "layer.remove", "params": {"layer_id": id}})
}

/// « Retire la couche « Routes » du projet », « enlève les gares de la carte » : une étape
/// `layer.remove` (10.27). La couche quitte le projet ; son fichier reste. La couche se désigne
/// par son nom entre guillemets ou par « les <pluriel> », jamais par « la couche des <pluriel> »
/// suivi de « du projet ».
///
/// Après les quatre causes (2026-11-10), trois formes de plus : un raster (« retire le MNT du
/// projet »), plusieurs couches d'un coup (une étape par couche, dans l'ordre de la phrase), et
/// le verbe seul, sans « du projet » ni « de la carte » (« supprime les gares ») : il peut viser
/// le fichier ou les entités, donc une question demande si l'on veut retirer la couche du projet.
pub(super) fn retrait_couche(rng: &mut Rng) -> Option<Example> {
    match rng.below(10) {
        0..=3 => retrait_une_couche(rng),
        4 | 5 => retrait_raster(rng),
        6 | 7 => retrait_plusieurs(rng),
        _ => retrait_verbe_seul(rng),
    }
}

pub(super) fn removal_from(rng: &mut Rng) -> &'static str {
    let from: &&'static str = rng.pick(&["du projet", "du projet", "de la carte"]);
    from
}

/// « Retire {what} {from} » et ses variantes ; `what` désigne la ou les couches.
pub(super) fn removal_body(rng: &mut Rng, what: &str, from: &str) -> (String, bool) {
    match rng.below(7) {
        0 | 1 => (format!("Retire {what} {from}"), false),
        // « Enlève les … de la carte » est une tournure d'une barre (relevé de 5.54, lot 2) :
        // devant « les … », la tête devient « Enlève-moi ».
        2 if what.starts_with("les ") => (format!("Enlève-moi {what} {from}"), false),
        2 => (format!("Enlève {what} {from}"), false),
        3 => (format!("Supprime {what} {from}"), false),
        4 => (format!("Ôte {what} {from}"), false),
        5 => (format!("Retire {from} {what}"), false),
        _ => (format!("Peux-tu retirer {what} {from}"), true),
    }
}

pub(super) fn retrait_une_couche(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, vector)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let name = layer.name.clone();
    let pl = t.noun.pl;
    let from = removal_from(rng);
    let what = if rng.chance(1, 4) {
        format!("les {pl}")
    } else {
        format!("la couche « {name} »")
    };
    let (body, q) = match rng.below(9) {
        0..=6 => removal_body(rng, &what, from),
        7 => (
            format!("J'ai fini avec la couche « {name} », retire-la {from}"),
            false,
        ),
        _ => (
            format!("Range le projet : enlève la couche « {name} »"),
            false,
        ),
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "retrait_couche",
        b,
        rng,
        request,
        calls(vec![remove_call(&layer.id)]),
    ))
}

pub(super) fn retrait_raster(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, |t| t.geom == Geom::Raster)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let name = layer.name.clone();
    let what = match (t.key, rng.below(3)) {
        ("mnt", 0) => "le MNT".to_string(),
        ("mnt", 1) => "le modèle numérique de terrain".to_string(),
        (_, 0) => format!("{} {}", if t.noun.fem { "la" } else { "le" }, t.noun.sg),
        _ => format!("la couche « {name} »"),
    };
    let from = removal_from(rng);
    let (body, q) = removal_body(rng, &what, from);
    let request = finish(rng, &body, q, false);
    Some(example(
        "retrait_couche",
        b,
        rng,
        request,
        calls(vec![remove_call(&layer.id)]),
    ))
}

pub(super) fn retrait_plusieurs(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let n = if rng.chance(1, 4) { 3 } else { 2 };
    let mut layers = Vec::new();
    for _ in 0..n {
        let t = pick_theme(rng, &b, vector)?;
        layers.push(b.add(rng, t.key, &[], &[], &[]));
    }
    let by_name = rng.chance(1, 2);
    let items: Vec<String> = layers
        .iter()
        .map(|l| {
            if by_name {
                format!("« {} »", l.name)
            } else {
                format!("les {}", l.theme.noun.pl)
            }
        })
        .collect();
    let list = match items.as_slice() {
        [a, b] => format!("{a} et {b}"),
        [a, b, c] => format!("{a}, {b} et {c}"),
        _ => return None,
    };
    let what = if by_name {
        format!("les couches {list}")
    } else {
        list
    };
    let from = removal_from(rng);
    let (body, q) = removal_body(rng, &what, from);
    let request = finish(rng, &body, q, false);
    let steps = layers.iter().map(|l| remove_call(&l.id)).collect();
    Some(example("retrait_couche", b, rng, request, calls(steps)))
}

pub(super) fn retrait_verbe_seul(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, ordinary)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let name = layer.name.clone();
    let pl = t.noun.pl;
    let (body, q) = match rng.below(4) {
        0 => (format!("Supprime les {pl}"), false),
        1 => (format!("Supprime la couche « {name} »"), false),
        2 => (format!("Efface les {pl}"), false),
        _ => (format!("Peux-tu supprimer les {pl}"), true),
    };
    let request = finish(rng, &body, q, false);
    let text = match rng.below(3) {
        0 => format!(
            "Son fichier ne sera pas effacé : faut-il retirer la couche « {name} » du projet ?"
        ),
        1 => format!(
            "Aucune commande n'efface de fichier, il reste sur le disque : veux-tu retirer la \
             couche « {name} » du projet ?"
        ),
        _ => format!(
            "Je peux retirer la couche « {name} » du projet, sans effacer son fichier : est-ce \
             bien ce qu'il faut faire ?"
        ),
    };
    Some(example("retrait_couche", b, rng, request, question(text)))
}

/// Décale de `by` chaque référence d'étape (`step:k`, `step:k.champ`) d'un plan.
pub(super) fn shift_steps(value: &mut Value, by: usize) {
    match value {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix("step:") {
                let (k, tail) = rest.split_at(rest.find('.').unwrap_or(rest.len()));
                if let Ok(k) = k.parse::<usize>() {
                    *s = format!("step:{}{tail}", k + by);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| shift_steps(v, by)),
        Value::Object(map) => map.values_mut().for_each(|v| shift_steps(v, by)),
        _ => {}
    }
}

/// Une analyse en mètres (tampon, recherche à distance) sur une couche en degrés
/// (EPSG:4326) : `data.reproject` d'abord, puis l'analyse sur `step:1.layer_id` (10.7). La
/// demande ne parle pas de reprojection : seul l'`epsg` de l'inventaire la commande. Le
/// système d'arrivée est celui des autres couches vecteur en mètres de l'inventaire
/// (Lambert-93, UTM 31N ou 32N) ; quand toutes sont en degrés, celui du projet, en mètres
/// (Lambert-93 ou UTM : aucun projet réel n'est en EPSG:4326). Une reprojection est toujours une
/// étape visible du plan, jamais insérée en silence par le noyau.
///
/// Recette d'Annecy du 2026-11-09 (tampon autour de gares en `.csv` et en 4326, sans
/// `data.reproject`) : l'inventaire porte souvent une seconde couche en degrés qu'aucun plan ne
/// cite (elle n'est pas reprojetée), la couche analysée vient parfois d'un CSV à coordonnées, et
/// l'inventaire est parfois long (une dizaine de couches).
pub(super) fn reprojection_avant_analyse(rng: &mut Rng) -> Option<Example> {
    let (others, target, project) = match rng.below(20) {
        0..=11 => (2154, 2154, None),
        12..=14 => (32632, 32632, None),
        15 | 16 => (32631, 32631, None),
        _ => {
            let p = *rng.pick(&[2154, 2154, 32631, 32632]);
            (4326, p, Some(p))
        }
    };
    let (mut b, body, q, mut steps) = metric_analysis(rng, others)?;
    if let Some(p) = project {
        b.project_system(p);
    }
    // L'analyse en mètres porte sur la couche de la première étape : c'est elle qui est en
    // degrés, et elle seule est reprojetée.
    let degrees = steps[0]["params"]["layer_id"].as_str()?.to_string();
    b.set_epsg(&degrees, 4326);
    if rng.chance(1, 2) {
        b.as_csv(&degrees);
    }
    if others != 4326 && rng.chance(2, 3) && !b.distract_in_degrees(rng) {
        return None;
    }
    if rng.chance(1, 2) {
        b.long_inventory(rng.range(4, 6) as usize);
    }
    for s in &mut steps {
        shift_steps(s, 1);
    }
    steps[0]["params"]["layer_id"] = json!(step(1));
    let mut plan = vec![reproject_call(&degrees, target)];
    plan.extend(steps);
    let request = finish(rng, &body, q, true);
    Some(example(
        "reprojection_avant_analyse",
        b,
        rng,
        request,
        calls(plan),
    ))
}

/// Le contraire de `reprojection_avant_analyse` (second essai de 11.23, constat S07) : la même
/// analyse en mètres, sur une couche déjà dans un système en mètres (Lambert-93, UTM 31N ou
/// 32N), dans un inventaire qui porte aussi une couche en degrés qu'aucun plan ne cite. Le plan
/// est l'analyse seule : une couche en mètres n'est jamais reprojetée, quelle que soit la
/// présence d'autres couches en degrés.
pub(super) fn analyse_couche_metrique(rng: &mut Rng) -> Option<Example> {
    let others = match rng.below(20) {
        0..=13 => 2154,
        14..=16 => 32632,
        _ => 32631,
    };
    let (mut b, body, q, steps) = metric_analysis(rng, others)?;
    // Une couche en mètres peut aussi venir d'un CSV à coordonnées : l'extension ne dit pas le
    // système, seul l'`epsg` compte.
    if rng.chance(1, 4) {
        let first = steps[0]["params"]["layer_id"].as_str()?.to_string();
        b.as_csv(&first);
    }
    if !b.distract_in_degrees(rng) {
        return None;
    }
    if rng.chance(1, 3) {
        b.long_inventory(rng.range(4, 6) as usize);
    }
    let request = finish(rng, &body, q, true);
    Some(example(
        "analyse_couche_metrique",
        b,
        rng,
        request,
        calls(steps),
    ))
}

/// Une analyse en mètres (tampon, ou recherche à distance) sur des couches vecteur toutes dans
/// le système `others` : l'inventaire, la phrase, sa forme interrogative et les étapes.
pub(super) fn metric_analysis(
    rng: &mut Rng,
    others: u32,
) -> Option<(Builder, String, bool, Vec<Value>)> {
    Some(if rng.chance(1, 2) {
        let mut b = Builder::new();
        b.vector_system(others);
        let t = pick_theme(rng, &b, vector)?;
        let layer = b.add(rng, t.key, &[], &[], &[]);
        let d = dist(rng);
        let around = match rng.below(4) {
            0 => format!("de la couche « {} »", layer.name),
            1 => format!("de {}", t.the_layer),
            _ => t.noun.des(),
        };
        let dissolve = rng.chance(1, 5);
        let mut body = tampon_head(rng, &d, &around);
        if dissolve {
            body.push_str(dissolve_words(rng));
        }
        (b, body, false, vec![buffer(&layer.id, &d, dissolve)])
    } else {
        let mut d = draft_distance(rng)?;
        d.b.vector_system(others);
        let (head, q) = open_find(rng, d.noun, &d.np, true);
        (d.b, head, q, d.calls)
    })
}

// -- formulations de géométrie (5.53, livrable 4) ---------------------------
//
// Une notion, une liste : chaque liste porte la tournure sans le verbe (forme de `TOPO_WORDS`),
// liée à une commande et à ses paramètres ; les familles l'assemblent avec des listes de verbes,
// jamais en phrases entières. Une tournure de nord porte le `north` de sa liste, et une demande
// ne parle que d'un nord. Vocabulaire civil : topographie (IGN, carte au 1:25 000), géomètres,
// course d'orientation, randonnée, enseignement. Les tournures ambiguës sont rassemblées dans
// `AMBIGUOUS_TERMS`, qu'aucune demande du jeu ne contient.
