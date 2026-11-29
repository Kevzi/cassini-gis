//! Exemples de redemande : sortie rejetée et plan corrigé.

use super::*;

// -- redemande -------------------------------------------------------------

thread_local! {
    pub(super) static REGISTRY: cassini_core::registry::Registry = cassini_core::registry::Registry::standard();
}

/// Paramètres qui désignent une couche (ou une étape précédente).
pub(super) const LAYER_KEYS: [&str; 3] = ["layer_id", "overlay_layer_id", "points_layer_id"];

/// Un exemple d'une autre famille vu au tour de redemande : son plan corrompu comme un modèle
/// le corromprait, rejeté par `check_plan`, puis les écarts au texte exact du jugement de
/// `cassini-ai` (`judge` : « étape k : message »). La réponse attendue reste le plan juste.
/// Une corruption que `check_plan` accepte (un identifiant de couche inconnu, que le
/// registre ne peut pas voir) n'apprend rien : l'exemple est laissé, pas écrit.
pub(super) fn redemande(rng: &mut Rng) -> Option<Example> {
    // Ni elle-même, ni un gros projet : `gros_projet` emballe déjà des redemandes.
    let family = draw(rng, |f| !matches!(f.name, "redemande" | "gros_projet"))?;
    let base = (family.make)(rng)?;
    let calls = base.expected["calls"].as_array()?.clone();
    let corrupted = corrupt(rng, &calls)?;
    let plan: cassini_core::plan::Plan =
        serde_json::from_value(json!({"kind": "calls", "calls": corrupted})).ok()?;
    let error = REGISTRY.with(|r| r.check_plan(&plan)).err()?;
    let rejected = serde_json::to_string(&plan).ok()?;
    Some(Example {
        family: "redemande",
        retry: Some(Retry {
            rejected,
            errors: vec![format!("étape {} : {}", error.step, error.message)],
        }),
        ..base
    })
}

/// Une famille tirée selon les poids parmi celles qui vérifient `keep`.
pub(super) fn draw(rng: &mut Rng, keep: impl Fn(&Family) -> bool) -> Option<&'static Family> {
    let bases: Vec<&'static Family> = FAMILIES.iter().filter(|f| keep(f)).collect();
    let total: u64 = bases.iter().map(|f| f.weight).sum();
    let mut roll = rng.below(total as usize) as u64;
    bases.into_iter().find(|f| {
        if roll < f.weight {
            true
        } else {
            roll -= f.weight;
            false
        }
    })
}

/// Corrompt un plan juste d'une des trois façons d'un modèle : identifiant de couche inconnu,
/// référence `step:k` hors plage, étape retirée qui casse une référence.
pub(super) fn corrupt(rng: &mut Rng, calls: &[Value]) -> Option<Vec<Value>> {
    let mut out = calls.to_vec();
    match rng.below(3) {
        0 => {
            let (i, key) = layer_param(rng, &out, |v| !v.starts_with("step:"))?;
            let id = out[i]["params"][key].as_str()?.to_string();
            let cut = id.find('_').map_or(id.len(), |p| p + 1);
            out[i]["params"][key] = json!(format!("{}{}", &id[..cut], rng.hex(4)));
        }
        1 => {
            let (i, key) = layer_param(rng, &out, |_| true)?;
            // `step:0` (on compte à partir de 1), l'étape elle-même ou une suivante : jamais une
            // étape déjà exécutée.
            let k = match rng.below(3) {
                0 => 0,
                n => i + n,
            };
            out[i]["params"][key] = json!(step(k));
        }
        _ => {
            if out.len() < 2 {
                return None;
            }
            let j = rng.below(out.len() - 1);
            out.remove(j);
        }
    }
    Some(out)
}

/// Une étape et un de ses paramètres de couche dont la valeur vérifie `pred`.
pub(super) fn layer_param(
    rng: &mut Rng,
    calls: &[Value],
    pred: impl Fn(&str) -> bool,
) -> Option<(usize, &'static str)> {
    let mut found = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        for key in LAYER_KEYS {
            if call["params"][key].as_str().is_some_and(&pred) {
                found.push((i, key));
            }
        }
    }
    if found.is_empty() {
        None
    } else {
        Some(*rng.pick(&found))
    }
}
