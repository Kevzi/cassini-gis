//! Familles de gros projets et de couches proches ou jumelles.

use super::*;

/// Un exemple d'une autre famille, tirée selon les poids, posé dans un projet de 20 à 60 couches
/// (`big`).
pub(super) fn gros_projet(rng: &mut Rng) -> Option<Example> {
    let family = draw(rng, |f| f.name != "gros_projet")?;
    let base = (family.make)(rng)?;
    let total = rng.range(BIG_MIN_LAYERS as u64, BIG_MAX_LAYERS as u64) as usize;
    big(rng, base, total)
}

/// L'exemple `base` dans un gros projet de `total` couches : son inventaire traduit en sortie
/// brute de QGIS, complété de couches de remplissage (`big_project`), puis rendu **par la vue
/// triée du noyau** (`sorted_view`, réglages par défaut, sans fichier de travail ni dernier plan)
/// avec la demande. Les identifiants du plan, de la sortie rejetée d'une redemande, de ses écarts
/// et des couches utiles sont réécrits en identifiants courts montrés. `unloaded_files` reste
/// celui de l'exemple : le noyau n'en connaît pas, la famille peut en avoir posé un. `None` si une
/// couche raster utile n'est pas détaillée (l'index n'en montre pas la source).
pub(crate) fn big(rng: &mut Rng, base: Example, total: usize) -> Option<Example> {
    let (raw, qgis) = big_project(rng, &base.inventory, &base.request, total)?;
    let (view, ids) = sorted_view(
        &raw,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        &base.request,
        &ViewLimits::default(),
    );
    let shown: HashMap<String, String> = qgis
        .into_iter()
        .map(|(id, full)| {
            let one = ids.shorten(json!({"layers": [{"layer_id": full}]}));
            let short = one["layers"][0]["layer_id"].as_str().unwrap_or(&full);
            (id, short.to_string())
        })
        .collect();
    let mut inventory = view.inventory;
    inventory["unloaded_files"] = base
        .inventory
        .get("unloaded_files")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let focus: Vec<String> = base
        .focus
        .iter()
        .map(|id| shown.get(id).cloned().unwrap_or_else(|| id.clone()))
        .collect();
    // Un raster utile resté dans l'index n'a pas de source à recopier : `validate` l'écarte, et
    // le compte (« raster absent » ou « couche utile montrée réduite »).
    let mut expected = base.expected;
    rename_ids(&mut expected, &shown);
    let retry = base.retry.map(|r| Retry {
        rejected: renamed(&r.rejected, &shown),
        errors: r.errors.iter().map(|e| renamed(e, &shown)).collect(),
    });
    let listed = base.listed.map(|l| Listed {
        layer_id: shown.get(&l.layer_id).cloned().unwrap_or(l.layer_id),
        ..l
    });
    Some(Example {
        family: "gros_projet",
        inventory,
        request: base.request,
        expected,
        retry,
        focus,
        listed,
    })
}

/// `text` où chaque identifiant de `ids`, écrit comme un mot entier (suite de lettres, chiffres
/// et soulignés), est remplacé par son identifiant montré. Un seul passage : un identifiant
/// montré n'est jamais retraduit.
pub(super) fn renamed(text: &str, ids: &HashMap<String, String>) -> String {
    let is_id = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once('\0')) {
        if is_id(c) {
            word.push(c);
            continue;
        }
        out.push_str(ids.get(&word).map_or(&word, |s| s));
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// Réécrit, à toute profondeur, les identifiants de `ids` dans les textes de `value`.
pub(super) fn rename_ids(value: &mut Value, ids: &HashMap<String, String>) {
    match value {
        Value::String(text) => *text = renamed(text, ids),
        Value::Array(items) => items.iter_mut().for_each(|v| rename_ids(v, ids)),
        Value::Object(map) => map.values_mut().for_each(|v| rename_ids(v, ids)),
        _ => {}
    }
}

/// Qualificatifs de deux couches proches : millésimes, producteurs, ou une copie.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Twins {
    Years,
    Sources,
    Copy,
}

/// La forme écrite d'un qualificatif après le groupe nominal (« des gares 2024 »).
pub(super) fn qualifier_words(rng: &mut Rng, kind: Twins, q: &str) -> String {
    match (kind, q) {
        (Twins::Years, y) => match rng.below(3) {
            0 => y.to_string(),
            1 => format!("de {y}"),
            _ => format!("du millésime {y}"),
        },
        (Twins::Sources, "OSM") => (*rng.pick(&["d'OSM", "OSM", "issues d'OSM"])).to_string(),
        (Twins::Sources, s) => {
            (*rng.pick(&["de la BD TOPO", "BD TOPO", "issues de la BD TOPO"])).replace("BD TOPO", s)
        }
        (Twins::Copy, _) => String::new(),
    }
}

/// Deux couches d'un même thème qui ne diffèrent que par un qualificatif (« Gares 2019 » et
/// « Gares 2024 », « Gares BD TOPO » et « Gares OSM », « Gares » et « Gares copie ») : une
/// demande qui ne le dit pas donne une question qui nomme les deux ; une demande qui le dit (un
/// tiers) donne le plan sur la bonne couche. Le mot de la demande désigne les deux noms, pour
/// que la vue triée d'un gros projet les détaille toutes deux.
pub(super) fn couches_proches(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, ordinary)?;
    let label = cap(t.noun.pl);
    let kind = *rng.pick(&[Twins::Years, Twins::Years, Twins::Sources, Twins::Copy]);
    let (first, second) = match kind {
        Twins::Years => {
            let a = rng.range(2012, 2023);
            let c = rng.range(a + 1, 2025);
            (a.to_string(), c.to_string())
        }
        Twins::Sources => {
            if rng.chance(1, 2) {
                ("BD TOPO".to_string(), "OSM".to_string())
            } else {
                ("OSM".to_string(), "BD TOPO".to_string())
            }
        }
        Twins::Copy => (String::new(), "copie".to_string()),
    };
    let (a, c) = b.add_twins(rng, t.key, &label, &first, &second, kind == Twins::Copy);
    let qualified = rng.chance(1, 3);
    // La couche dite : l'une ou l'autre, la copie quand c'en est une.
    let (chosen, q) = if kind == Twins::Copy || rng.chance(1, 2) {
        (&c, second.as_str())
    } else {
        (&a, first.as_str())
    };
    // Les deux couches dites ensemble, ou celle que le qualificatif désigne.
    let reference = |rng: &mut Rng, singular: bool| -> String {
        if !qualified {
            return match rng.below(3) {
                0 if singular => t.noun.dun(),
                0 | 1 => t.noun.des(),
                _ => format!("de {}", t.the_layer),
            };
        }
        match kind {
            Twins::Copy => match rng.below(2) {
                0 => format!("de la copie {}", t.noun.des()),
                _ => format!("de la couche « {} »", chosen.name),
            },
            _ => match rng.below(4) {
                0 => format!("de la couche « {} »", chosen.name),
                _ => format!("{} {}", t.noun.des(), qualifier_words(rng, kind, q)),
            },
        }
    };
    let d = dist(rng);
    let (body, plan) = if rng.chance(1, 2) {
        let around = reference(rng, false);
        let body = tampon_head(rng, &d, &around);
        (body, vec![buffer(&chosen.id, &d, false)])
    } else {
        let s = pick_theme(rng, &b, ordinary)?;
        let target = b.add(rng, s.key, &[], &[], &[]);
        let r = reference(rng, true);
        let np = format!(
            "les {} {}",
            s.noun.pl,
            near(rng, &target.theme.noun, &d, &r)
        );
        let (head, _) = open_find(rng, &s.noun, &np, false);
        (
            head,
            vec![
                buffer(&chosen.id, &d, false),
                intersect(&target.id, &step(1)),
            ],
        )
    };
    let request = finish(rng, &body, false, false);
    let expected = if qualified {
        calls(plan)
    } else {
        let (x, y) = if rng.chance(1, 2) {
            (&a.name, &c.name)
        } else {
            (&c.name, &a.name)
        };
        question(match rng.below(4) {
            0 => format!(
                "Deux couches peuvent correspondre aux {} : « {x} » et « {y} ». Laquelle faut-il \
                 utiliser ?",
                t.noun.pl
            ),
            1 => format!(
                "Le projet contient deux couches {} : « {x} » et « {y} ». Laquelle veux-tu \
                 utiliser ?",
                t.of_none
            ),
            2 => format!(
                "Quelle couche {} faut-il prendre : « {x} » ou « {y} » ?",
                t.of_none
            ),
            _ => format!(
                "« {x} » et « {y} » peuvent toutes deux convenir. Sur laquelle faut-il \
                 travailler ?"
            ),
        })
    };
    Some(example("couches_proches", b, rng, request, expected))
}

// -- tables de la BD TOPO : jumeaux, valeurs, couche principale (5.58) -------------------------

/// Une désignation de table dans la demande : au pluriel (« des routes ») et au singulier
/// (« d'une route »).
pub(super) struct Said {
    pub(super) des: &'static str,
    pub(super) dun: &'static str,
}

/// Deux tables de la BD TOPO qui se disputent un mot (« routes » : `troncon_de_route` et
/// `route_numerotee_ou_nommee`), et de quoi dire chacune seule.
pub(super) struct TablePair {
    pub(super) a: &'static str,
    pub(super) b: &'static str,
    /// Le mot partagé, après « de » : « routes », « voies ferrées ».
    pub(super) pl: &'static str,
    pub(super) shared: Said,
    pub(super) only_a: &'static [Said],
    pub(super) only_b: &'static [Said],
}

pub(super) const TABLE_PAIRS: &[TablePair] = &[
    TablePair {
        a: "troncon_de_route",
        b: "route_numerotee_ou_nommee",
        pl: "routes",
        shared: Said {
            des: "des routes",
            dun: "d'une route",
        },
        only_a: &[Said {
            des: "des tronçons de route",
            dun: "d'un tronçon de route",
        }],
        only_b: &[
            Said {
                des: "des routes numérotées",
                dun: "d'une route numérotée",
            },
            Said {
                des: "des routes nommées",
                dun: "d'une route nommée",
            },
            Said {
                des: "des routes numérotées ou nommées",
                dun: "d'une route numérotée ou nommée",
            },
        ],
    },
    TablePair {
        a: "troncon_de_voie_ferree",
        b: "voie_ferree_nommee",
        pl: "voies ferrées",
        shared: Said {
            des: "des voies ferrées",
            dun: "d'une voie ferrée",
        },
        only_a: &[Said {
            des: "des tronçons de voie ferrée",
            dun: "d'un tronçon de voie ferrée",
        }],
        only_b: &[Said {
            des: "des voies ferrées nommées",
            dun: "d'une voie ferrée nommée",
        }],
    },
];

/// Une demande de proximité sur la couche `chosen`, que la demande dit `plural` (« des routes »)
/// ou `singular` (« d'une route ») : un tampon, ou des objets d'un thème civil à moins d'une
/// distance d'elle. Rend la phrase et le plan. `None` si aucun thème n'est libre.
pub(super) fn proximity(
    rng: &mut Rng,
    b: &mut Builder,
    chosen: &str,
    plural: &str,
    singular: &str,
) -> Option<(String, Vec<Value>)> {
    let d = dist(rng);
    if rng.chance(1, 2) {
        let body = tampon_head(rng, &d, plural);
        return Some((body, vec![buffer(chosen, &d, false)]));
    }
    let s = pick_theme(rng, b, ordinary)?;
    let target = b.add(rng, s.key, &[], &[], &[]);
    let reference = if rng.chance(1, 3) { singular } else { plural };
    let np = format!(
        "les {} {}",
        s.noun.pl,
        near(rng, &target.theme.noun, &d, reference)
    );
    let (head, _) = open_find(rng, &s.noun, &np, false);
    Some((
        head,
        vec![buffer(chosen, &d, false), intersect(&target.id, &step(1))],
    ))
}

/// La question qui nomme les deux couches entre « ».
pub(super) fn which_of_two(rng: &mut Rng, pl: &str, x: &str, y: &str) -> Value {
    question(match rng.below(4) {
        0 => format!(
            "Deux couches peuvent correspondre aux {pl} : « {x} » et « {y} ». Laquelle faut-il \
             utiliser ?"
        ),
        1 => format!(
            "Le projet contient deux couches de {pl} : « {x} » et « {y} ». Laquelle veux-tu \
             utiliser ?"
        ),
        2 => format!("Quelle couche de {pl} faut-il prendre : « {x} » ou « {y} » ?"),
        _ => format!(
            "« {x} » et « {y} » peuvent toutes deux convenir. Sur laquelle faut-il travailler ?"
        ),
    })
}

/// Deux tables jumelles de la BD TOPO (`troncon_de_route` et `route_numerotee_ou_nommee`) : une
/// demande qui ne garde que le mot partagé (« les routes ») donne une question qui nomme les
/// deux ; une demande qui lève l'ambiguïté (« les routes nommées ») donne le plan sur la bonne
/// table (un tiers). Le noyau n'écrit aucune question (décision du 2026-11-10, point 4) : le
/// modèle la compose.
pub(super) fn jumeaux_bdtopo(rng: &mut Rng) -> Option<Example> {
    let pair = rng.pick(TABLE_PAIRS);
    let mut b = Builder::new();
    let (ta, tb) = (bdtopo(pair.a), bdtopo(pair.b));
    // Le nom de la table, ou son libellé : la couche s'appelle comme le fichier ou comme un humain.
    let style = rng.below(2);
    let la = b.add_table(rng, pair.a, Some(ta.names[style]), &[], &[]);
    let lb = b.add_table(rng, pair.b, Some(tb.names[style]), &[], &[]);
    let qualified = rng.chance(1, 3);
    let pick_a = rng.chance(1, 2);
    let (chosen, other, only) = if pick_a {
        (&la, &lb, rng.pick(pair.only_a))
    } else {
        (&lb, &la, rng.pick(pair.only_b))
    };
    if qualified {
        b.mark_decoy(&other.id);
    }
    let (plural, singular) = if !qualified {
        (pair.shared.des.to_string(), pair.shared.dun.to_string())
    } else if rng.chance(1, 4) {
        let by_name = format!("de la couche « {} »", chosen.name);
        (by_name.clone(), by_name)
    } else {
        (only.des.to_string(), only.dun.to_string())
    };
    let (body, plan) = proximity(rng, &mut b, &chosen.id, &plural, &singular)?;
    let request = finish(rng, &body, false, false);
    let expected = if qualified {
        calls(plan)
    } else if rng.chance(1, 2) {
        which_of_two(rng, pair.pl, &la.name, &lb.name)
    } else {
        which_of_two(rng, pair.pl, &lb.name, &la.name)
    };
    Some(example("jumeaux_bdtopo", b, rng, request, expected))
}

/// Une valeur d'un champ `nature` que la demande dit sans nommer la table : « les lacs » sont les
/// entités `Lac` de `plan_d_eau`. `also` : une seconde table qui porte la même valeur (ambiguë).
pub(super) struct ValueFact {
    pub(super) table: &'static str,
    pub(super) value: &'static str,
    pub(super) sg: &'static str,
    pub(super) pl: &'static str,
    pub(super) fem: bool,
    pub(super) also: Option<&'static str>,
}

pub(super) const fn fact(
    table: &'static str,
    value: &'static str,
    sg: &'static str,
    pl: &'static str,
    fem: bool,
) -> ValueFact {
    ValueFact {
        table,
        value,
        sg,
        pl,
        fem,
        also: None,
    }
}

pub(super) const VALUE_FACTS: &[ValueFact] = &[
    fact("plan_d_eau", "Lac", "lac", "lacs", false),
    fact("plan_d_eau", "Lagune", "lagune", "lagunes", true),
    fact("plan_d_eau", "Bassin", "bassin", "bassins", false),
    fact(
        "equipement_de_transport",
        "Gare routière",
        "gare routière",
        "gares routières",
        true,
    ),
    fact("equipement_de_transport", "Péage", "péage", "péages", false),
    fact(
        "equipement_de_transport",
        "Station de métro",
        "station de métro",
        "stations de métro",
        true,
    ),
    fact(
        "construction_ponctuelle",
        "Éolienne",
        "éolienne",
        "éoliennes",
        true,
    ),
    fact("construction_ponctuelle", "Phare", "phare", "phares", false),
    fact(
        "construction_ponctuelle",
        "Clocher",
        "clocher",
        "clochers",
        false,
    ),
    fact(
        "zone_d_activite_ou_d_interet",
        "Camping",
        "camping",
        "campings",
        false,
    ),
    fact("zone_d_activite_ou_d_interet", "Zoo", "zoo", "zoos", false),
    fact("lieu_dit_non_habite", "Col", "col", "cols", false),
    fact("lieu_dit_non_habite", "Grotte", "grotte", "grottes", true),
    fact("lieu_dit_non_habite", "Sommet", "sommet", "sommets", false),
    // La même valeur dans deux tables : la demande ne dit pas laquelle.
    ValueFact {
        also: Some("zone_d_activite_ou_d_interet"),
        ..fact("equipement_de_transport", "Port", "port", "ports", false)
    },
    ValueFact {
        also: Some("construction_ponctuelle"),
        ..fact("plan_d_eau", "Réservoir", "réservoir", "réservoirs", false)
    },
];

/// Une couche que la demande ne désigne que par une valeur de champ : « sélectionne les lacs »,
/// sans couche nommée « lac ». Le plan est la sélection `nature = Lac` sur la table qui porte la
/// valeur (cherchée dans les valeurs listées de l'inventaire) ; si deux tables la portent, c'est
/// une question qui les nomme. Une ou deux tables à `nature` sans la valeur sont posées à côté.
pub(super) fn couche_par_valeur(rng: &mut Rng) -> Option<Example> {
    let f = rng.pick(VALUE_FACTS);
    let noun = Noun {
        sg: f.sg,
        pl: f.pl,
        fem: f.fem,
    };
    let mut b = Builder::new();
    let style = rng.below(2);
    let force = [("nature", f.value)];
    let main = b.add_table(
        rng,
        f.table,
        Some(bdtopo(f.table).names[style]),
        &["nature"],
        &force,
    );
    let second = f.also.map(|key| {
        b.add_table(
            rng,
            key,
            Some(bdtopo(key).names[style]),
            &["nature"],
            &force,
        )
    });
    if second.is_none() {
        // Les tables à `nature` dont aucune valeur ne dit le mot de la demande, ni leur nom.
        let said = crate::inventories::plain_words(&format!("{} {}", f.pl, f.value));
        let home = bdtopo(f.table).group;
        let mut candidates: Vec<&'static Theme> = BDTOPO
            .iter()
            .filter(|t| t.key != f.table && t.group != home)
            .filter(|t| {
                t.field("nature").is_some_and(|d| match &d.kind {
                    Kind::Text { values, .. } => values
                        .iter()
                        .all(|v| crate::inventories::plain_words(v.v).is_disjoint(&said)),
                    _ => false,
                })
            })
            .filter(|t| {
                t.names
                    .iter()
                    .all(|n| crate::inventories::plain_words(n).is_disjoint(&said))
            })
            .collect();
        for _ in 0..rng.range(1, 2) {
            if candidates.is_empty() {
                break;
            }
            let t = candidates.remove(rng.below(candidates.len()));
            candidates.retain(|c| c.group != t.group);
            let decoy = b.add_table(rng, t.key, Some(t.names[style]), &["nature"], &[]);
            b.mark_decoy(&decoy.id);
        }
    }
    // Un modèle d'élévation à côté (recette v3, GN07 : « Trouve les cols. » partait sur le
    // raster et demandait son « champ de type ») : la valeur se cherche dans les tables à champs.
    if rng.chance(1, 3) {
        b.add(rng, "mnt", &[], &[], &[]);
    }
    let field = main.field("nature")?.name.clone();
    let tampon = second.is_none() && rng.chance(1, 4);
    let (body, interrogative, plan) = if tampon {
        let d = dist(rng);
        let body = tampon_head(rng, &d, &format!("des {}", f.pl));
        (
            body,
            false,
            vec![
                select(&main.id, &field, "eq", f.value),
                buffer(&step(1), &d, false),
            ],
        )
    } else {
        let np = format!("{} {}", rng.pick(&["les", "les", "tous les"]), f.pl);
        // « Sélectionne les lacs. » est une phrase de la recette 5.50 : cette tête n'est jamais
        // écrite ici (recouvrement.rs), les autres têtes de recherche disent la même demande.
        // Même règle pour « Trouve les cols. » (GN07, recette v3), que la valeur `Col` engendrerait
        // à l'identique ; les autres têtes la disent aussi (5.59).
        let mut found = None;
        for _ in 0..64 {
            let (head, q) = open_find(rng, &noun, &np, true);
            let bar_head = if f.value == "Col" {
                "Trouve "
            } else {
                "Sélectionne "
            };
            if !head.starts_with("Sélectionne ") && !head.starts_with(bar_head) {
                found = Some((head, q));
                break;
            }
        }
        let (head, q) = found?;
        (head, q, vec![select(&main.id, &field, "eq", f.value)])
    };
    let request = finish(rng, &body, interrogative, false);
    let expected = match &second {
        None => calls(plan),
        Some(other) => {
            let (x, y) = if rng.chance(1, 2) {
                (&main.name, &other.name)
            } else {
                (&other.name, &main.name)
            };
            question(match rng.below(4) {
                0 => format!(
                    "Les {} figurent dans deux couches : « {x} » et « {y} ». Laquelle faut-il \
                     utiliser ?",
                    f.pl
                ),
                1 => format!(
                    "Deux couches contiennent des {} : « {x} » et « {y} ». Laquelle veux-tu \
                     utiliser ?",
                    f.pl
                ),
                2 => format!(
                    "Faut-il chercher les {} dans « {x} » ou dans « {y} » ?",
                    f.pl
                ),
                _ => format!(
                    "« {x} » et « {y} » portent toutes deux des {}. Sur laquelle faut-il \
                     travailler ?",
                    f.pl
                ),
            })
        }
    };
    Some(example("couche_par_valeur", b, rng, request, expected))
}

/// Qualificatifs invariables d'une seconde couche au nom plus long (« Gares hors service »).
pub(super) const LONG_QUALIFIERS: &[&str] = &[
    "hors service",
    "en projet",
    "de réserve",
    "temporaires",
    "à vérifier",
];

/// Deux couches dont le nom de l'une contient celui de l'autre (`commune` et
/// `commune_associee_ou_deleguee`, « Gares » et « Gares hors service ») : la demande qui dit le
/// nom court (« les communes ») vise la couche au nom exact, sans question ; un cinquième des
/// demandes dit le qualificatif de la longue, qui est alors la bonne.
pub(super) fn couche_principale(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let qualified = rng.chance(1, 5);
    let (short, long, plural, singular, long_plural, long_singular) = if rng.chance(1, 2) {
        let style = rng.below(2);
        let short = b.add_table(
            rng,
            "commune",
            Some(bdtopo("commune").names[style]),
            &[],
            &[],
        );
        let long_table = bdtopo("commune_associee_ou_deleguee");
        let long = b.add_table(rng, long_table.key, Some(long_table.names[style]), &[], &[]);
        let (lp, ls) = match rng.below(3) {
            0 => ("des communes associées", "d'une commune associée"),
            1 => ("des communes déléguées", "d'une commune déléguée"),
            _ => (
                "des communes associées ou déléguées",
                "d'une commune associée ou déléguée",
            ),
        };
        (
            short,
            long,
            "des communes".to_string(),
            "d'une commune".to_string(),
            lp.to_string(),
            ls.to_string(),
        )
    } else {
        let t = pick_theme(rng, &b, ordinary)?;
        let q = *rng.pick(LONG_QUALIFIERS);
        let (short, long) = b.add_twins(rng, t.key, &cap(t.noun.pl), "", q, false);
        (
            short,
            long,
            t.noun.des(),
            t.noun.dun(),
            format!("{} {q}", t.noun.des()),
            format!("{} {q}", t.noun.dun()),
        )
    };
    let (chosen, other) = if qualified {
        (&long, &short)
    } else {
        (&short, &long)
    };
    b.mark_decoy(&other.id);
    let (p, s) = if qualified {
        (long_plural, long_singular)
    } else {
        (plural, singular)
    };
    let (body, plan) = proximity(rng, &mut b, &chosen.id, &p, &s)?;
    let request = finish(rng, &body, false, false);
    Some(example("couche_principale", b, rng, request, calls(plan)))
}
