//! Familles de tournures : chacune tire un inventaire, écrit une demande française à partir
//! de gabarits à emplacements, et construit le plan attendu (ou la question, ou le refus).
//! Les règles de chaînage sont celles du prompt de `ai/src/plan.rs` : le filtre sur un champ
//! avant le tampon ou l'intersection, le tampon sur la couche de référence, puis des
//! intersections successives dont la première porte la couche cherchée.
//!
//! Vocabulaire civil seulement (CLAUDE.md §2.9). Une phrase mal comprise par le modèle devient
//! une famille ou une tournure ici, jamais une règle de prompt.

use std::collections::{HashMap, HashSet};

use cassini_core::agent_inventory::{sorted_view, LastPlan, ViewLimits};
use serde_json::{json, Value};

use crate::inventories::{
    bdtopo, big_project, theme, Builder, FieldDef, Geom, Kind, Layer, Noun, Theme, Val, BDTOPO,
    BIG_MAX_LAYERS, BIG_MIN_LAYERS, CATEGORIES, CRITERIA, MASKS, NAMED_PLACES, RAW_RASTERS, THEMES,
};
use crate::rng::Rng;

/// Un exemple engendré, avant validation.
#[derive(Debug, Clone)]
pub struct Example {
    pub family: &'static str,
    pub inventory: Value,
    pub request: String,
    pub expected: Value,
    /// Exemple de redemande : la sortie rejetée et ses écarts, que le prompt montre avant la
    /// réponse attendue. `None` pour un premier essai.
    pub retry: Option<Retry>,
    /// Identifiants des couches « utiles » de l'inventaire, celles que la famille a posées (ses
    /// distractions exclues) : dans un gros projet, chacune doit être montrée en détail, sauf
    /// une couche qu'un plan d'appels ne cite que comme géométrie (5.47).
    pub focus: Vec<String>,
    /// Le champ à valeurs dont une question de valeur absente nomme les valeurs (5.54,
    /// séance 3) : `validate` écarte l'exemple si l'inventaire montré ne le porte plus avec
    /// toutes ses valeurs (la vue triée d'un gros projet peut ôter un champ). `None` ailleurs.
    pub listed: Option<Listed>,
}

/// Un champ à valeurs tel qu'une question le cite : couche, nom du champ, valeurs listées (triées).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub layer_id: String,
    pub field: String,
    pub values: Vec<String>,
}

/// Le tour de redemande d'un exemple : la sortie rejetée par `check_plan`, telle que le
/// modèle l'aurait écrite, et les écarts au texte exact du jugement de `cassini-ai`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retry {
    pub rejected: String,
    pub errors: Vec<String>,
}

/// Une famille : nom stable, poids de tirage, fabrique.
pub struct Family {
    pub name: &'static str,
    pub weight: u64,
    pub make: fn(&mut Rng) -> Option<Example>,
}

/// Toutes les familles, dans un ordre fixe (reproductibilité).
pub static FAMILIES: &[Family] = &[
    Family {
        name: "filtre_egalite",
        weight: 10,
        make: filtre_egalite,
    },
    Family {
        name: "garde_seulement",
        weight: 6,
        make: garde_seulement,
    },
    Family {
        name: "filtre_numerique",
        weight: 8,
        make: filtre_numerique,
    },
    Family {
        name: "filtre_texte",
        weight: 4,
        make: filtre_texte,
    },
    Family {
        name: "filtre_different",
        weight: 4,
        make: filtre_different,
    },
    Family {
        name: "tampon",
        weight: 7,
        make: tampon,
    },
    // Après 5.49 (RA09 d'Annecy) : un tampon sans distance recevait une distance inventée.
    // `tampon` reste le contrepoids : mêmes verbes, distance écrite, un plan.
    Family {
        name: "question_tampon_sans_distance",
        weight: 3,
        make: question_tampon_sans_distance,
    },
    Family {
        name: "tampon_filtre",
        // 5 → 6 après 11.23 : valeur au pluriel parmi des valeurs voisines du même champ.
        weight: 6,
        make: tampon_filtre,
    },
    Family {
        name: "distance",
        weight: 9,
        make: distance,
    },
    Family {
        name: "distance_reference_filtree",
        weight: 6,
        make: distance_reference_filtree,
    },
    Family {
        name: "dans_une_zone",
        weight: 5,
        make: dans_une_zone,
    },
    Family {
        name: "intersection",
        weight: 4,
        make: intersection,
    },
    Family {
        name: "toutes_zones_confondues",
        // Analyse après 11.23 : couche de zones entière, « toutes catégories confondues ».
        weight: 4,
        make: toutes_zones_confondues,
    },
    Family {
        name: "conditions_multiples",
        // Relevé en 5.17 : les plans à plusieurs conditions perdaient des étapes.
        weight: 13,
        make: conditions_multiples,
    },
    Family {
        name: "constructible",
        weight: 7,
        make: constructible,
    },
    Family {
        name: "export_pdf",
        weight: 6,
        make: export_pdf,
    },
    Family {
        name: "export_pdf_scale",
        weight: 3,
        make: export_pdf_scale,
    },
    Family {
        name: "export_pdf_format",
        weight: 4,
        make: export_pdf_format,
    },
    // Le carroyage UTM au fuseau du projet (`project.utm_epsg`, 2026-11-08), appris en 11.23 :
    // sa propre famille, `export_pdf_format` n'en donnant qu'une poignée au jeu par défaut.
    // Second essai de 11.23 (constat F03) : poids 3 → 4, et deux questions pour trois recopies.
    // 5.54, lot 2 : 4 → 6, le tirage déplacé par les familles neuves laissait moins d'une question
    // pour deux recopies au jeu graine 1. Séance 2 de 5.54 : 6 → 9, pour la même raison (35
    // questions pour 71 recopies après les poids de la séance, 36 pour 76 à 8).
    Family {
        name: "carroyage_utm_projet",
        weight: 9,
        make: carroyage_utm_projet,
    },
    Family {
        name: "isochrone",
        weight: 4,
        make: isochrone,
    },
    Family {
        name: "isochrone_utm",
        weight: 3,
        make: isochrone_utm,
    },
    Family {
        name: "isochrone_vers_cible",
        weight: 5,
        make: isochrone_vers_cible,
    },
    Family {
        // Après les quatre causes (2026-11-10, nom des communes inventé à Annecy) : 4 → 8, et le
        // nom des zones trois fois sur quatre, pour bien plus d'exemples de `label_field`.
        name: "decompte_par_zone",
        weight: 8,
        make: decompte_par_zone,
    },
    // Entrée 10.10 : `analysis.nearest`, la jointure au plus proche voisin (limite en mètres
    // une fois sur trois).
    Family {
        name: "plus_proche_voisin",
        weight: 4,
        make: plus_proche_voisin,
    },
    // Entrée 10.36 : `analysis.distance_matrix`, les distances entre deux couches de points (les
    // `neighbors` plus proches de chaque départ une fois sur trois). Elle remplace le refus
    // « matrice de distances » de `refus_fonction_absente`, faux depuis que la commande existe.
    Family {
        name: "matrice_de_distances",
        weight: 4,
        make: matrice_de_distances,
    },
    // Ticket 17 : commandes de l'epic 10 sans exemple, relevees par le diagnostic de
    // `docs/couverture-phrases-reelles.md` (CV04 longueurs par zone, CV09 fusion par champ).
    Family {
        name: "longueurs_par_zone",
        weight: 4,
        make: longueurs_par_zone,
    },
    Family {
        name: "fusion_par_champ",
        weight: 4,
        make: fusion_par_champ,
    },
    // Essai réel `echelle_utm_reel` (EU34, EU13) : `network.shortest_path` n'avait aucune famille
    // (le modèle composait distance et chemin de moindre coût), et un titre qui nomme une couche
    // (« Réseau routier ») était refusé comme un choix de couches.
    Family {
        name: "plus_court_chemin",
        weight: 4,
        make: plus_court_chemin,
    },
    Family {
        name: "export_pdf_titre_thematique",
        weight: 4,
        make: export_pdf_titre_thematique,
    },
    // Essai réel `base-22-1` (2026-11-22) : sept commandes du registre n'avaient aucune famille,
    // donc le modèle ne savait pas les écrire (`analysis.area`, `analysis.statistics_by_category`,
    // `geocode.ban`, `layout.export_atlas`, `network.prepare`, `analysis.difference`,
    // `analysis.join_table`). Le test `training/tests/couverture.rs` interdit d'y revenir.
    Family {
        name: "surface_des_entites",
        weight: 4,
        make: surface_des_entites,
    },
    Family {
        name: "statistiques_par_categorie",
        weight: 4,
        make: statistiques_par_categorie,
    },
    Family {
        name: "geocodage_ban",
        weight: 3,
        make: geocodage_ban,
    },
    Family {
        name: "atlas_pdf",
        weight: 3,
        make: atlas_pdf,
    },
    Family {
        name: "preparation_reseau",
        weight: 3,
        make: preparation_reseau,
    },
    Family {
        name: "difference_de_couches",
        weight: 4,
        make: difference_de_couches,
    },
    Family {
        name: "jointure_de_tableau",
        weight: 3,
        make: jointure_de_tableau,
    },
    Family {
        name: "ouverture",
        weight: 4,
        make: ouverture,
    },
    // Story 25 : un fichier de `unloaded_files` désigné par un mot de son nom (« ouvre le MNT
    // nord », « ajoute les gares »), GeoTIFF compris, ou deux, ou un mot ambigu ou absent (une
    // question). Poids modeste, à côté d'`ouverture`.
    Family {
        name: "ouvrir_fichier_liste",
        weight: 3,
        make: ouvrir_fichier_liste,
    },
    Family {
        name: "description",
        weight: 4,
        make: description,
    },
    Family {
        name: "question_couche_absente",
        weight: 7,
        make: question_couche_absente,
    },
    // 5.54, séance 3 (plan au lieu d'une question, au long plan d'urbanisme) : 5 → 10, une
    // demande à plusieurs conditions dont le champ manque (1/4), et son contraste (1/4) ; la
    // question courte d'avant garde la moitié, soit son poids de 5.
    Family {
        name: "question_champ_absent",
        weight: 10,
        make: question_champ_absent,
    },
    // 5.54, séance 3 : la valeur demandée manque aux valeurs connues d'un champ (clé `values`)
    // → une question qui les nomme ; un tiers de contraste, la valeur listée → le plan.
    Family {
        name: "question_valeur_absente",
        weight: 5,
        make: question_valeur_absente,
    },
    // Essais GPU après 11.23 (refus manqués : 3D partielle, tableur filtré) : 7 → 8, et trois
    // branches de plus.
    Family {
        name: "refus",
        weight: 8,
        make: refus,
    },
    // Essais GPU après 11.23 : 7 → 9, le PDF qui choisit ses couches et la statistique
    // d'altitude par zone y prenant plus de place. Après 5.49 : 9 → 6, la statistique sur un
    // raster sortie dans sa propre famille (aujourd'hui `statistiques_raster_par_zone`) ; les
    // autres branches gardent leur compte.
    Family {
        name: "refus_hors_registre",
        weight: 6,
        make: refus_hors_registre,
    },
    // Ticket 12 (epic 10) : `raster.zonal_statistics`. Reprend le poids de `refus_stats_raster`
    // (5), la famille de refus que cette commande rend fausse : altitude par zone sur le MNT,
    // pente par zone en deux étapes (`terrain.slope`, puis `step:1`).
    Family {
        name: "statistiques_raster_par_zone",
        weight: 5,
        make: statistiques_raster_par_zone,
    },
    // Ticket 26 (epic 10) : `raster.contour`. Reprend la place du refus des courbes de niveau
    // (`refus_fonction_absente`, branche 0), que cette commande rend faux.
    Family {
        name: "courbes_de_niveau",
        weight: 3,
        make: courbes_de_niveau,
    },
    // Ticket 37 (epic 10) : `raster.polygonize`. Aucune famille de refus n'était à reprendre :
    // « transforme ce raster en polygones » restait sans plan (poids 3, comme `courbes_de_niveau`).
    Family {
        name: "vectorisation_raster",
        weight: 3,
        make: vectorisation_raster,
    },
    // Ticket 38 (epic 10) : `raster.align`. Aucune famille de refus n'était à reprendre : « aligne ce
    // raster sur le MNT » restait sans plan (poids 3, comme `courbes_de_niveau`).
    Family {
        name: "alignement_raster",
        weight: 3,
        make: alignement_raster,
    },
    // Les trois commandes de terrain (4.6) : MNT désigné par sa source, points écrits.
    Family {
        name: "pente",
        weight: 4,
        make: pente,
    },
    Family {
        name: "ligne_de_vue",
        weight: 4,
        make: ligne_de_vue,
    },
    Family {
        name: "champ_de_vision",
        weight: 4,
        make: champ_de_vision,
    },
    Family {
        name: "question_terrain",
        weight: 4,
        make: question_terrain,
    },
    Family {
        name: "appartenance_commune",
        weight: 5,
        make: appartenance_commune,
    },
    Family {
        name: "question_isochrone",
        weight: 4,
        make: question_isochrone,
    },
    Family {
        name: "etape_unique",
        weight: 5,
        make: etape_unique,
    },
    // Géométrie de l'epic 11 (11.12, lot 1) : une famille par commande, et le point de terrain
    // d'un autre système reprojeté avant la commande de terrain.
    Family {
        name: "conversion_coordonnees",
        weight: 5,
        make: conversion_coordonnees,
    },
    Family {
        name: "reprojection_point",
        weight: 4,
        make: reprojection_point,
    },
    // Reprojection d'une couche entière (10.7) : demandée, ou avant une analyse en mètres sur
    // une couche en degrés. Remplace le refus « aucune commande ne reprojette une couche ».
    Family {
        name: "reprojection_couche",
        weight: 4,
        make: reprojection_couche,
    },
    // Recette d'Annecy du 2026-11-09 (reprojection manquée) : poids 4 → 6, au-dessus
    // d'`analyse_couche_metrique`. Après les quatre causes (2026-11-10, plans avec reprojection
    // tombés de 318 à 294) : 6 → 8.
    Family {
        name: "reprojection_avant_analyse",
        weight: 8,
        make: reprojection_avant_analyse,
    },
    // Second essai de 11.23 (constat S07) : la même analyse sur une couche déjà en mètres,
    // à côté d'une couche en degrés, ne reprojette rien. Après les quatre causes (2026-11-10) :
    // 4 → 5, contrepoids de `reprojection_avant_analyse` passé à 8.
    Family {
        name: "analyse_couche_metrique",
        weight: 5,
        make: analyse_couche_metrique,
    },
    // Conversion de format d'une couche (10.9) : GeoPackage, Shapefile ou GeoJSON. Remplace le
    // refus « aucune commande n'exporte une couche vers un fichier ».
    // Après 11.23 (le modèle installé ne connaît pas `data.convert`) : 4 → 5.
    Family {
        name: "conversion_format",
        weight: 5,
        make: conversion_format,
    },
    // Retrait d'une couche du projet (10.27) : jamais de son fichier. Remplace le refus
    // « aucune commande ne retire de couche du projet ». Après les quatre causes (2026-11-10) :
    // 3 → 6, avec le raster, plusieurs couches et le verbe seul (question).
    Family {
        name: "retrait_couche",
        weight: 6,
        make: retrait_couche,
    },
    Family {
        name: "distance_azimut",
        weight: 4,
        make: distance_azimut,
    },
    Family {
        name: "point_projete",
        weight: 4,
        make: point_projete,
    },
    // Gisement (10.28) : azimut compté depuis le nord du quadrillage UTM, `north: "grid"`, sur
    // les deux commandes ; `utm_zone` seulement si la zone du quadrillage est écrite.
    Family {
        name: "gisement",
        // Après 5.49 (D5, essai QGIS du 2026-11-11 : gisement entre deux lieux nommés en WGS84
        // rendu sans `north: "grid"`) : 3 → 5.
        weight: 5,
        make: gisement,
    },
    // Azimut magnétique (10.29) : azimut lu à la boussole, `north: "magnetic"`, sur les deux
    // commandes ; `date` seulement si la date est écrite.
    Family {
        name: "azimut_magnetique",
        weight: 3,
        make: azimut_magnetique,
    },
    Family {
        name: "recoupement",
        weight: 4,
        make: recoupement,
    },
    Family {
        name: "terrain_autre_systeme",
        weight: 4,
        make: terrain_autre_systeme,
    },
    // Dérivés du MNT (11.12, lot 2a) : une famille par commande, et le seuil sur la pente
    // (`terrain.slope` puis `raster.reclassify`), qui remplace l'ancien refus.
    Family {
        name: "exposition",
        weight: 3,
        make: exposition,
    },
    Family {
        name: "ombrage",
        weight: 3,
        make: ombrage,
    },
    // 5.54, lot 2 (leçon de la remesure) : 4 → 6, tournures de décompte, deux à six points.
    // Séance 2 : 6 → 3, l'« aimant » du champ de vision (contre la ligne de vue).
    Family {
        name: "champ_de_vision_cumule",
        weight: 3,
        make: champ_de_vision_cumule,
    },
    // 5.61 : la chaîne MGRS, reprojection du point, champ de vision cumulé, PDF carroyé.
    Family {
        name: "mgrs_vers_vision_cumulee_pdf",
        weight: 4,
        make: mgrs_vers_vision_cumulee_pdf,
    },
    Family {
        name: "points_hauts",
        weight: 4,
        make: points_hauts,
    },
    Family {
        name: "pente_seuil",
        weight: 4,
        make: pente_seuil,
    },
    // Coût de déplacement (11.12, lot 2b-1) : un raster de coût apporté par l'utilisateur,
    // jamais le MNT.
    Family {
        name: "cout_cumule",
        weight: 4,
        make: cout_cumule,
    },
    Family {
        name: "chemin_moindre_cout",
        weight: 4,
        make: chemin_moindre_cout,
    },
    // Critères, masques et superposition (11.12, lot 2b-2) : des rasters apportés par
    // l'utilisateur, cités par leur `source`, jamais une étape en liste.
    Family {
        name: "superposition_ponderee",
        weight: 4,
        make: superposition_ponderee,
    },
    Family {
        name: "reclassement_raster",
        weight: 4,
        make: reclassement_raster,
    },
    // Style des couches (11.20, appris en 11.23) : remplace le refus « aucune commande ne change
    // le style d'une couche ».
    Family {
        name: "style_topographique",
        weight: 3,
        make: style_topographique,
    },
    Family {
        name: "style_degrade",
        weight: 4,
        make: style_degrade,
    },
    // Conversion d'un raster en GeoTIFF (epic 10, entrée 30, apprise au ré-entraînement groupé
    // 5.49) : un MNT livré en ASCII Grid, ERDAS, JPEG 2000 ou VRT, converti seul ou avant une
    // commande de terrain (`step:k`).
    Family {
        name: "conversion_raster",
        weight: 4,
        make: conversion_raster,
    },
    // Mise en page de l'entrée 31 de l'epic 10 (apprises au ré-entraînement groupé 5.49) : le
    // carroyage MGRS étiqueté des cartes de secours (grille USNG), et l'en-tête et le pied de page
    // libres des bureaux d'études. La ligne des sources détaillée est automatique : pas de famille.
    Family {
        name: "carroyage_mgrs",
        weight: 4,
        make: carroyage_mgrs,
    },
    Family {
        name: "entete_pied_de_page",
        weight: 4,
        make: entete_pied_de_page,
    },
    // Les leçons de la remesure du 2026-11-11, familles de la première séance continue (5.54,
    // lot 2) : le format gardé avec l'échelle, les fonctions absentes du registre, les options
    // écrites, le point en Lambert-93 vers `geo.*` ou `coord.convert`, le nord écrit avant l'est.
    Family {
        name: "export_pdf_echelle_format",
        weight: 4,
        make: export_pdf_echelle_format,
    },
    // Séance 2 de 5.54 : 6 → 3, des refus devenus réflexes (un presque refus sur deux).
    Family {
        name: "refus_fonction_absente",
        weight: 3,
        make: refus_fonction_absente,
    },
    Family {
        name: "options_ecrites",
        weight: 5,
        make: options_ecrites,
    },
    Family {
        name: "point_lambert_vers_geo",
        weight: 4,
        make: point_lambert_vers_geo,
    },
    Family {
        name: "ordre_nord_est",
        weight: 4,
        make: ordre_nord_est,
    },
    // Environ 5 % du jeu : un exemple d'une autre famille, vu au tour de redemande. Le poids
    // compte les tirages laissés (corruption acceptée par `check_plan`, premier essai qui
    // n'est pas un plan d'appels) : un sur deux environ. Relevé de 20 à 24 en 4.6 : les plans
    // de terrain, sans couche ni référence d'étape, ne se corrompent pas. Relevé de 24 à 36 en
    // 11.12 : les plans de géométrie à une étape ne se corrompent pas non plus. Relevé de 36 à
    // 44 en 11.12, lot 2b-1 : les plans de coût, à une étape, pas davantage (3,9 % sinon).
    // Relevé de 44 à 52 en 11.23 : les familles de style et de carroyage, et les points recopiés
    // sans conversion, ne laissaient que 3,9 %. Relevé de 52 à 58 en 5.47 : les gros projets
    // diluent les petits et écartent davantage de redemandes (prompt plus long), 3,9 % sinon.
    // Relevé de 58 à 76 en 5.54, lot 2 : garder la part des redemandes au-dessus de 4,5 % après
    // l'ajout des familles de la première séance, qui la diluent (3,7 % à 58).
    Family {
        name: "redemande",
        weight: 76,
        make: redemande,
    },
    // Deux couches d'un même thème qui ne diffèrent que par un qualificatif (5.47) : environ 2 %
    // du jeu, deux questions pour un plan.
    Family {
        name: "couches_proches",
        weight: 7,
        make: couches_proches,
    },
    // Trois familles tirées des ratés de la recette 5.50 (5.58), sur un petit catalogue de tables
    // de la BD TOPO : deux tables qui se disputent un mot (question), une couche que la demande ne
    // dit que par une valeur de champ (plan, ou question si deux tables la portent), et la
    // couche au nom exact quand le nom de l'autre le contient (plan). Poids de 6, 6 et 4.
    Family {
        name: "jumeaux_bdtopo",
        weight: 6,
        make: jumeaux_bdtopo,
    },
    Family {
        name: "couche_par_valeur",
        weight: 6,
        make: couche_par_valeur,
    },
    Family {
        name: "couche_principale",
        weight: 4,
        make: couche_principale,
    },
    // Environ 25 % du jeu (décision du propriétaire du 2026-11-10) : un exemple d'une autre
    // famille, tirée selon les poids, posé dans un projet de 20 à 60 couches et rendu par la vue
    // triée du noyau. Chaque famille garde ainsi son compte, petits et gros projets ensemble.
    // Relevé de 128 à 148 en 5.54, lot 2, avec les familles de la première séance (22,5 % sinon ;
    // 25,8 % au jeu graine 1). Entrée 10.10 (`plus_proche_voisin`, poids 4) : 148 → 152, pour rester
    // au-dessus de 23 % (22,6 % à 148). Essai réel `base-22-1` (sept familles de poids 24 au
    // total) : 152 → 172, 1 922 gros projets sur 8 600 (22,3 %) à 152.
    Family {
        name: "gros_projet",
        weight: 172,
        make: gros_projet,
    },
];

// -- plans -----------------------------------------------------------------

// Les sous-modules se partagent leurs éléments par `pub(super)` et par ce `use` : chacun
// reprend le tout par `use super::*`. Seuls les éléments déjà `pub` ou `pub(crate)` sortent.

mod analysis;
mod big_projects;
mod common;
mod coords;
mod export;
mod filters;
mod geodesy;
mod layer_ops;
mod project_data;
mod questions;
mod raster;
mod refusals;
mod retry;
mod terrain;
mod travel;
mod zones;

use self::analysis::*;
pub(crate) use self::big_projects::*;
pub use self::common::*;
pub(crate) use self::coords::*;
pub(crate) use self::export::*;
use self::filters::*;
pub use self::geodesy::*;
use self::layer_ops::*;
use self::project_data::*;
use self::questions::*;
use self::raster::*;
pub use self::refusals::*;
use self::retry::*;
use self::terrain::*;
use self::travel::*;
use self::zones::*;

#[cfg(test)]
mod guards;
#[cfg(test)]
pub(crate) use self::guards::*;

#[cfg(test)]
mod tests;
