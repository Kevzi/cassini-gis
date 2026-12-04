//! Tests de `ouvrir_fichier_liste` (story 25) : un fichier de `unloaded_files` désigné par un mot
//! de son nom.

use super::*;

/// Les fichiers listés : chemin et sorte (`vector` ou `raster`).
fn unloaded(e: &Example) -> Vec<(&str, &str)> {
    e.inventory["unloaded_files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["path"].as_str().unwrap(), f["kind"].as_str().unwrap()))
        .collect()
}

/// Le nom d'un chemin, sans dossier ni extension.
fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap();
    name.split('.').next().unwrap()
}

/// Ce que la demande écrit pour désigner `path` : « MNT nord » pour `mnt_nord.tif`, le pluriel
/// du thème (et le millésime) pour un vecteur.
fn designation(path: &str) -> String {
    let stem = stem(path);
    if let Some(q) = stem.strip_prefix("mnt_") {
        return format!("MNT {q}");
    }
    if stem == "mnt" {
        return "MNT".into();
    }
    let (base, year) = match stem.rsplit_once('_') {
        Some((b, y)) if y.chars().all(|c| c.is_ascii_digit()) => (b, Some(y)),
        _ => (stem, None),
    };
    let t = THEMES
        .iter()
        .find(|t| t.files.contains(&base))
        .unwrap_or_else(|| panic!("{path} sans thème"));
    match year {
        Some(y) => format!("{} {y}", t.noun.pl),
        None => t.noun.pl.to_string(),
    }
}

#[test]
fn a_listed_file_named_by_a_word_opens_on_its_exact_path_in_the_order_of_the_request() {
    let (mut vector, mut raster, mut two, mut twin_target) = (0, 0, 0, 0);
    for e in valid(ouvrir_fichier_liste, 1500) {
        let files = unloaded(&e);
        assert!((2..=5).contains(&files.len()), "{}", e.request);
        if e.expected["kind"] != "calls" {
            continue;
        }
        let calls = e.expected["calls"].as_array().unwrap();
        assert!((1..=2).contains(&calls.len()), "{}", e.request);
        let mut last = 0;
        for c in calls {
            assert_eq!(c["command"], "layer.add", "{}", e.request);
            let params = c["params"].as_object().unwrap();
            assert_eq!(params.len(), 1, "{}", e.request);
            let (key, path) = params.iter().next().unwrap();
            let path = path.as_str().unwrap();
            let kind = files
                .iter()
                .find(|(p, _)| *p == path)
                .unwrap_or_else(|| panic!("chemin inventé {path} : {}", e.request))
                .1;
            match key.as_str() {
                "raster" => {
                    assert_eq!(kind, "raster", "{}", e.request);
                    assert!(path.ends_with(".tif") || path.ends_with(".tiff"));
                    raster += 1;
                }
                "path" => {
                    assert_eq!(kind, "vector", "{}", e.request);
                    vector += 1;
                }
                other => panic!("paramètre {other} : {}", e.request),
            }
            // La désignation est écrite, et dans l'ordre des appels.
            let word = designation(path);
            let at = e
                .request
                .find(&word)
                .unwrap_or_else(|| panic!("« {word} » absent de « {} »", e.request));
            assert!(at >= last, "ordre : {}", e.request);
            last = at;
            if word.ends_with(|c: char| c.is_ascii_digit()) && !word.starts_with("MNT") {
                twin_target += 1;
            }
        }
        if calls.len() == 2 {
            two += 1;
            assert_ne!(calls[0], calls[1], "{}", e.request);
        }
    }
    assert!(
        vector > 200 && raster > 200 && two > 100 && twin_target > 30,
        "{vector} {raster} {two} {twin_target}"
    );
}

#[test]
fn an_ambiguous_or_absent_word_asks_a_question_naming_the_listed_files() {
    let (mut ambiguous, mut absent, mut absent_mnt) = (0, 0, 0);
    for e in valid(ouvrir_fichier_liste, 1500) {
        if e.expected["kind"] != "question" {
            continue;
        }
        let q = e.expected["question"].as_str().unwrap();
        let files = unloaded(&e);
        if q.starts_with("Plusieurs fichiers listés correspondent") {
            ambiguous += 1;
            let named: Vec<_> = files.iter().filter(|(p, _)| q.contains(p)).collect();
            assert!(named.len() >= 2, "{q}");
            // Les fichiers nommés portent tous le mot de la demande, et eux seuls.
            let word = crate::normalize(&designation(named[0].0)).replace(' ', "_");
            let base = word.split('_').next().unwrap();
            for (p, _) in &files {
                assert_eq!(
                    q.contains(p),
                    stem(p).split('_').any(|w| w == base),
                    "{q} / {}",
                    e.request
                );
            }
        } else {
            assert!(
                q.starts_with("Aucun fichier listé ne correspond"),
                "{q} / {}",
                e.request
            );
            absent += 1;
            for (p, _) in &files {
                assert!(q.contains(p), "{q}");
            }
            // Le thème demandé n'est ni listé ni ouvert.
            if e.request.contains("MNT") {
                absent_mnt += 1;
                assert!(files.iter().all(|(_, k)| *k != "raster"), "{q}");
                assert!(!has_theme(&e, "mnt"), "{}", e.request);
            }
        }
    }
    assert!(
        ambiguous > 60 && absent > 60 && absent_mnt > 10,
        "{ambiguous} {absent} {absent_mnt}"
    );
}

#[test]
fn the_requests_of_the_listed_file_family_vary_their_verbs() {
    let verbs = [
        "Ouvre", "Ajoute", "Charge", "Affiche", "Mets", "Peux-tu", "Tu peux",
    ];
    let mut seen = BTreeSet::new();
    for e in valid(ouvrir_fichier_liste, 600) {
        let verb = verbs
            .iter()
            .find(|v| e.request.starts_with(*v))
            .unwrap_or_else(|| panic!("{}", e.request));
        seen.insert(*verb);
    }
    assert_eq!(seen.len(), verbs.len(), "{seen:?}");
}
