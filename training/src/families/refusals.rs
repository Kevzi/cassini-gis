//! Refus : demandes hors registre et constantes de refus.

use super::*;

/// Un tableur (Excel, CSV) n'est pas un format de `data.convert` (10.9) : le refus nomme ce que
/// la conversion écrit, sans dire qu'aucune commande n'écrit de couche dans un fichier.
pub(super) const NO_SPREADSHEET: &str = "Aucune commande du catalogue n'écrit de tableur (Excel ou CSV) : la conversion d'une couche écrit un fichier GeoPackage, Shapefile ou GeoJSON.";

/// Un sous-ensemble d'une couche dit par un de ses champs texte (« de type U », « de la ligne
/// D ») : le groupe qui suit « les {pl} ». `None` si le thème n'a aucun champ texte.
pub(super) fn subset_phrase(rng: &mut Rng, t: &Theme) -> Option<String> {
    let fields = text_fields(t);
    if fields.is_empty() {
        return None;
    }
    let def = *rng.pick(&fields);
    let Kind::Text { values, phrases } = &def.kind else {
        return None;
    };
    let val = rng.pick(values);
    Some(fill(pick_str(rng, phrases), &t.noun, val.v))
}

// Les refus de `refus`, en constantes : `KNOWN_REFUSALS` (tests) les liste tous.
pub(super) const NO_EMAIL: &str = "Aucune commande du catalogue n'envoie de courriel.";
pub(super) const NO_FEATURE_DELETION: &str = "Aucune commande du catalogue ne supprime d'entités dans une couche : les analyses créent de nouvelles couches.";
pub(super) const NO_RENAME: &str = "Aucune commande du catalogue ne renomme une couche.";
pub(super) const NO_ROUTE: &str = "Aucune commande du catalogue ne calcule d'itinéraire entre deux objets d'une couche désignés par leur nom : le plus court chemin sur un réseau demande deux points en coordonnées.";
pub(super) const NO_DOWNLOAD: &str = "Aucune commande du catalogue ne télécharge de données : le projet utilise les fichiers de l'utilisateur.";
pub(super) const NO_PUBLISHING: &str = "Aucune commande du catalogue ne publie de carte en ligne.";
pub(super) const NO_3D: &str = "Aucune commande du catalogue n'affiche de vue en 3D.";
pub(super) const NO_EDIT: &str =
    "Aucune commande du catalogue ne modifie les attributs d'une couche.";

/// Refus d'effacer un fichier de l'utilisateur (principe 6) : `layer.remove` retire la couche du
/// projet, jamais son fichier (10.27).
pub(super) const NO_FILE_DELETION: &str = "Aucune commande du catalogue n'efface de fichier du disque : les fichiers de l'utilisateur ne sont jamais modifiés.";

/// But ou destinataire d'un tableur demandé (« pour mon rapport », « pour l'envoyer à la
/// DDT ») : un tableur reste un refus, quel que soit son usage.
pub(super) fn spreadsheet_purpose(rng: &mut Rng, who: &str) -> String {
    match rng.below(5) {
        0 => format!(" pour l'envoyer {who}"),
        1 => " pour mon rapport".to_string(),
        2 => " pour faire un tableau de suivi".to_string(),
        3 => format!(", je dois le transmettre {who}"),
        _ => String::new(),
    }
}

/// Opérations qu'aucune commande du catalogue ne fait : le refus est une phrase
/// affirmative, jamais une question.
///
/// Essais GPU après 11.23 : la vue 3D d'une partie d'une couche, et l'export en tableur d'un
/// sous-ensemble filtré (avec un but ou un destinataire), sont des refus entiers, jamais une
/// sélection suivie d'un refus ; la modification d'attributs et la suppression d'entités se
/// disent de plusieurs façons.
pub(super) fn refus(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let t = pick_theme(rng, &b, ordinary)?;
    let layer = b.add(rng, t.key, &[], &[], &[]);
    let pl = t.noun.pl;
    let name = layer.name.clone();
    let who = *rng.pick(&[
        "au maire",
        "à mon chef de projet",
        "au service urbanisme",
        "à la DDT",
        "à mes collègues",
    ]);
    let commune = *rng.pick(COMMUNES);
    let subset = subset_phrase(rng, t);
    let (body, reason): (String, &str) = match rng.below(17) {
        0 => (
            format!("Envoie la couche « {name} » par courriel {who}"),
            NO_EMAIL,
        ),
        1 => (format!("Envoie le résultat par mail {who}"), NO_EMAIL),
        // Retirer une couche du projet n'est plus un refus depuis 10.27 : `layer.remove`
        // (`retrait_couche`). Effacer son fichier du disque en reste un (principe 6).
        2 => (
            format!("Supprime le fichier de la couche « {name} » du disque"),
            NO_FILE_DELETION,
        ),
        3 => (
            format!("Efface du disque le fichier des {pl}"),
            NO_FILE_DELETION,
        ),
        4 => match &subset {
            Some(phrase) => {
                let body = match rng.below(4) {
                    0 => format!("Supprime de la couche les {pl} {phrase}"),
                    1 => format!("Efface les {pl} {phrase} de la couche"),
                    2 => format!("Enlève de la table attributaire les {pl} {phrase}"),
                    _ => {
                        format!("Supprime définitivement les {pl} {phrase} de la couche « {name} »")
                    }
                };
                (body, NO_FEATURE_DELETION)
            }
            None => (
                format!("Efface toutes les {pl} de la couche"),
                NO_FEATURE_DELETION,
            ),
        },
        // La reprojection d'une couche n'est plus un refus depuis 10.7 : `data.reproject`
        // (`reprojection_couche`, `reprojection_avant_analyse`). L'export d'une couche en
        // GeoPackage, Shapefile ou GeoJSON non plus depuis 10.9 : `data.convert`
        // (`conversion_format`) ; un tableur reste un refus, même d'un sous-ensemble filtré.
        5 => (format!("Exporte les {pl} en CSV"), NO_SPREADSHEET),
        6 => (
            format!("Enregistre les {pl} dans un fichier Excel"),
            NO_SPREADSHEET,
        ),
        13 | 14 => {
            let purpose = spreadsheet_purpose(rng, who);
            let what = match &subset {
                Some(phrase) => format!("les {pl} {phrase}"),
                None => format!("la couche « {name} »"),
            };
            let of = match what.strip_prefix("les ") {
                Some(rest) => format!("des {rest}"),
                None => format!("de {what}"),
            };
            let body = match rng.below(5) {
                0 => format!("Exporte {what} en CSV{purpose}"),
                1 => format!("Sors-moi un fichier Excel {of}{purpose}"),
                2 => format!("Fais un tableur {of}{purpose}"),
                3 => format!("Enregistre {what} dans un tableau CSV{purpose}"),
                _ => format!("Mets {what} dans un fichier .xlsx{purpose}"),
            };
            (body, NO_SPREADSHEET)
        }
        7 => (
            format!(
                "Renomme la couche « {name} » en « {} »",
                rng.pick(USER_TITLES)
            ),
            NO_RENAME,
        ),
        // Le style d'une couche n'est plus un refus depuis 11.20 (`map.topographic_style`,
        // `map.graduated_style`, familles `style_topographique` et `style_degrade`) ; seule une
        // couleur choisie à la main n'a pas de commande (11.23).
        8 => (
            format!("Mets les {pl} en rouge sur la carte"),
            NO_CHOSEN_COLOR,
        ),
        9 => (
            format!("Calcule l'itinéraire le plus court entre deux {pl}"),
            NO_ROUTE,
        ),
        10 => (
            format!("Télécharge le cadastre {}", de_place(commune)),
            NO_DOWNLOAD,
        ),
        // Ce que l'export PDF ne fait pas (format hors liste, impression) vit dans
        // `refus_hors_registre` ; format, orientation et carroyage sont des plans
        // (`export_pdf_format`, 11.12, lot 3).
        11 => ("Publie la carte sur internet".to_string(), NO_PUBLISHING),
        12 => {
            let field = layer.fields.first().map(|f| f.name.clone());
            let new_value = *rng.pick(&["inconnu", "à vérifier", "0", "oui"]);
            let body = match (rng.below(4), field) {
                (1, Some(f)) => format!("Change le champ « {f} » de toutes les {pl} en « {new_value} »"),
                (2, Some(f)) => match &subset {
                    Some(phrase) => format!("Mets à jour l'attribut « {f} » des {pl} {phrase}"),
                    None => format!("Mets à jour l'attribut « {f} » des {pl}"),
                },
                (3, Some(f)) => format!("Remplace la valeur du champ « {f} » par « {new_value} » dans la table des {pl}"),
                _ => format!("Modifie la valeur d'un champ pour toutes les {pl}"),
            };
            (body, NO_EDIT)
        }
        // La vue 3D, de la carte ou d'une partie d'une couche (essais GPU après 11.23).
        _ => {
            let body = match rng.below(5) {
                0 => "Affiche la carte en 3D".to_string(),
                1 => format!("Affiche les {pl} en 3D"),
                2 => format!("Montre la couche « {name} » en trois dimensions"),
                3 => match &subset {
                    Some(phrase) => format!("Fais une vue 3D des {pl} {phrase}"),
                    None => format!("Fais une vue en 3D des {pl}"),
                },
                _ => match &subset {
                    Some(phrase) => format!("Montre seulement les {pl} {phrase} en 3D"),
                    None => format!("Visualise {} en 3D", t.the_layer),
                },
            };
            (body, NO_3D)
        }
    };
    let request = finish(rng, &body, false, false);
    Some(example("refus", b, rng, request, refusal(reason)))
}

// -- hors registre ---------------------------------------------------------

pub(super) const NO_FRAMING: &str = "Aucune commande du catalogue ne cadre ni ne zoome la carte.";
/// Décision 2 du propriétaire (2026-11-07) : ce que l'export PDF ne fait pas. Le format, hors
/// de la série du catalogue ; jamais un format ni une orientation qu'il connaît.
pub(super) const NO_PAGE_SIZE: &str = "L'export PDF du catalogue ne propose pas ce format de page : ni l'A5, ni les formats américains comme la lettre US.";
/// L'impression et le nombre d'exemplaires restent hors du produit.
pub(super) const NO_PRINTING: &str = "L'export PDF du catalogue écrit un fichier PDF : il n'envoie rien à une imprimante et ne fixe aucun nombre d'exemplaires.";
/// Une couleur choisie à la main pour une couche (« mets les gares en rouge ») : le catalogue ne
/// sait que les couleurs topographiques et le dégradé selon un champ numérique (11.20). Le refus
/// « aucune commande ne change le style d'une couche » est faux depuis (11.23).
pub const NO_CHOSEN_COLOR: &str = "Le catalogue ne pose pas une couleur choisie sur une couche : il met les couches aux couleurs topographiques, ou colore une couche en dégradé selon un champ numérique.";
/// Constat de 11.16 (S18) : l'export met en page la carte affichée, sans choisir ses couches.
pub(super) const NO_LAYER_CHOICE: &str = "L'export PDF du catalogue met en page la carte telle qu'elle est affichée : il ne choisit pas les couches à y montrer.";
/// Ticket 12 : `raster.zonal_statistics` rend l'altitude d'un MNT ou une pente par zone, avec
/// leur unité ; la moyenne d'un champ de vision par zone (une part visible, sans unité) reste
/// refusée.
pub(super) const NO_VISIBILITY_STATS: &str = "Le catalogue ne rend des statistiques par zone que pour les altitudes d'un MNT et sa pente : la moyenne d'un calcul de visibilité par zone n'a pas d'unité qu'il sache écrire.";
/// Décision du propriétaire (2026-10-23, option a) : « de chaque gare », « de toutes les
/// gares », « des gares » ; l'isochrone du catalogue part d'un seul point en coordonnées.
pub const NO_MULTI_ORIGIN: &str = "L'isochrone du catalogue part d'un seul point donné en coordonnées : elle ne se calcule pas depuis plusieurs lieux à la fois.";

/// Ce que le registre ne sait pas encore faire : un refus affirmatif, jamais un plan de
/// substitution. Les statistiques sur un raster n'y sont plus depuis le ticket 12 de l'epic 10
/// (`statistiques_raster_par_zone`). Le point de
/// terrain écrit dans un autre système que le MNT n'y est plus depuis 11.12 :
/// `data.transform_point` le reprojette (`terrain_autre_systeme`). Le seuil sur la pente non
/// plus depuis 11.12, lot 2a : `raster.reclassify` le fait (`pente_seuil`). Ni le format A3, A0
/// ou portrait depuis 11.12, lot 3 (`export_pdf_format`) : seuls un format hors de la série du
/// catalogue et l'impression restent refusés.
pub(super) fn refus_hors_registre(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    // Essais GPU après 11.23 : le PDF qui choisit ses couches (1 sur 12 avant) a plus de poids.
    // Après 5.49, la statistique sur un raster (2 sur 6) est sortie du refus : les quatre
    // branches restantes, une sur quatre au poids 6, gardent chacune leur compte.
    let roll = match rng.below(4) {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 5,
    };
    let (body, q, reason): (String, bool, &str) = match roll {
        0 => {
            let t = pick_theme(rng, &b, ordinary)?;
            let layer = b.add(rng, t.key, &[], &[], &[]);
            let body = match rng.below(5) {
                0 => format!("Zoome sur {}", t.the_layer),
                1 => format!("Place {} au milieu de l'écran", t.noun.les()),
                2 => format!("Recadre la vue sur la couche « {} »", layer.name),
                3 => format!("Fais un zoom sur l'emprise des {}", t.noun.pl),
                _ => format!(
                    "Ajuste l'affichage pour voir {} les {}",
                    if t.noun.fem { "toutes" } else { "tous" },
                    t.noun.pl
                ),
            };
            (body, false, NO_FRAMING)
        }
        // Constat de 11.16 (S18) : un PDF qui nomme les couches à montrer reste un refus, même
        // avec un format, une orientation ou un titre que l'export connaît.
        5 => {
            let t1 = pick_theme(rng, &b, ordinary)?;
            b.add(rng, t1.key, &[], &[], &[]);
            let t2 = pick_theme(rng, &b, ordinary)?;
            b.add(rng, t2.key, &[], &[], &[]);
            let size = if rng.chance(1, 2) {
                Some(rng.pick(&PAGE_SIZES).1)
            } else {
                None
            };
            let portrait = if rng.chance(1, 2) {
                Some(rng.chance(1, 2))
            } else {
                None
            };
            let page = page_words(rng, size, portrait);
            let (l1, l2) = (t1.noun.les(), t2.noun.les());
            let only = if t1.noun.fem && t2.noun.fem {
                "seules"
            } else {
                "seuls"
            };
            let mut body = match rng.below(5) {
                0 => format!(
                    "Fais une carte PDF{page} {} et {}",
                    t1.noun.des(),
                    t2.noun.des()
                ),
                1 => format!("Exporte en PDF{page} une carte qui ne montre que {l1} et {l2}"),
                2 => format!("Sors un PDF{page} avec {l1} et {l2} {only}"),
                3 => format!("Fais un PDF{page} où on ne voit que {l1} et {l2}"),
                _ => format!(
                    "Produis une carte en PDF{page} {} et {}, sans les autres couches",
                    t1.noun.des(),
                    t2.noun.des()
                ),
            };
            if rng.chance(1, 3) {
                let title = rng.pick(USER_TITLES);
                body.push_str(&match rng.below(2) {
                    0 => format!(", titre « {title} »"),
                    _ => format!(", avec le titre « {title} »"),
                });
            }
            (body, false, NO_LAYER_CHOICE)
        }
        1 => {
            b.distract(rng, 1, vector);
            let copies = rng.range(2, 10);
            let (body, reason) = match rng.below(7) {
                0 => (
                    "Exporte la carte en PDF au format A5".to_string(),
                    NO_PAGE_SIZE,
                ),
                1 => ("Sors la carte en A5".to_string(), NO_PAGE_SIZE),
                2 => (
                    "Fais un PDF de la carte au format lettre US".to_string(),
                    NO_PAGE_SIZE,
                ),
                3 => (
                    format!(
                        "Produis la carte en PDF A5, titre « {} »",
                        rng.pick(USER_TITLES)
                    ),
                    NO_PAGE_SIZE,
                ),
                4 => (
                    format!("Imprime la carte en {copies} exemplaires"),
                    NO_PRINTING,
                ),
                5 => ("Envoie la carte à l'imprimante".to_string(), NO_PRINTING),
                _ => (
                    format!("Exporte la carte en PDF et imprime-la en {copies} exemplaires"),
                    NO_PRINTING,
                ),
            };
            (body, false, reason)
        }
        // Un trajet depuis plusieurs lieux : refus, jamais un plan ni une question.
        3 => {
            network(rng, &mut b);
            let p = pick_theme(rng, &b, |t| ordinary(t) && t.geom == Geom::Point)?;
            b.add(rng, p.key, &[], &[], &[]);
            let n = &p.noun;
            let from = match rng.below(3) {
                0 => format!("chaque {}", n.sg),
                1 => format!("{} les {}", if n.fem { "toutes" } else { "tous" }, n.pl),
                _ => n.les(),
            };
            let tr = travel(rng);
            let (duration, mode) = (&tr.duration, tr.mode);
            let (body, q) = match rng.below(4) {
                0 => (
                    format!("Calcule l'isochrone {} {mode} depuis {from}", tr.de()),
                    false,
                ),
                1 => (
                    format!("Montre la zone accessible {mode} en {duration} depuis {from}"),
                    false,
                ),
                _ => {
                    let t = pick_theme(rng, &b, |t| ordinary(t) && t.geom != Geom::Line)?;
                    b.add(rng, t.key, &[], &[], &[]);
                    let np = format!(
                        "les {} {}",
                        t.noun.pl,
                        travel_clause(rng, &t.noun, &tr, &from)
                    );
                    open_find(rng, &t.noun, &np, true)
                }
            };
            (body, q, NO_MULTI_ORIGIN)
        }
        _ => unreachable!("tirage hors des quatre branches"),
    };
    let request = finish(rng, &body, q, false);
    Some(example(
        "refus_hors_registre",
        b,
        rng,
        request,
        refusal(reason),
    ))
}

// Les refus de `refus_fonction_absente` : chacun nomme la fonction absente du registre, jamais une
// commande voisine en substitut. `ABSENT_FUNCTIONS` (tests) donne pour chacun des mots-clés
// qu'aucun identifiant du registre ne contient : le jour où une commande les porte, le refus est
// faux et le test le nomme.
// `geocode.ban` (ticket 16) géocode un fichier CSV d'adresses, jamais une adresse isolée : le refus
// ne vise plus que l'adresse seule. Famille à revoir au ré-entraînement (ticket 17).
pub(super) const NO_GEOCODING: &str =
    "Aucune commande du catalogue ne place une adresse isolée ; le géocodage ne traite qu'un fichier CSV d'adresses.";
pub(super) const NO_IMAGE_EXPORT: &str =
    "Aucune commande du catalogue n'exporte la carte en image, ni en PNG ni en JPEG.";
pub(super) const NO_TRAVEL_TIME: &str =
    "Aucune commande du catalogue ne calcule la durée d'un trajet entre deux points.";
pub(super) const NO_FLOOD: &str = "Aucune commande du catalogue ne simule l'extension d'une crue.";
pub(super) const NO_FLOW: &str =
    "Aucune commande du catalogue ne calcule l'accumulation des écoulements.";
pub(super) const NO_WATERSHED: &str = "Aucune commande du catalogue ne délimite de bassin versant.";
pub(super) const NO_CUT_FILL: &str =
    "Aucune commande du catalogue ne calcule de volume de déblai ou de remblai.";
pub(super) const NO_SMOOTHING: &str = "Aucune commande du catalogue ne lisse un raster.";
pub(super) const NO_ROUGHNESS: &str =
    "Aucune commande du catalogue ne calcule la rugosité du terrain.";
pub(super) const NO_CATEGORIES: &str =
    "Aucune commande du catalogue ne colore une couche par catégories d'un champ texte.";
pub(super) const NO_LABELS: &str =
    "Aucune commande du catalogue n'affiche d'étiquettes sur une couche.";
pub(super) const NO_OPACITY: &str = "Aucune commande du catalogue ne règle l'opacité d'une couche.";
pub(super) const NO_PROPORTIONAL: &str =
    "Aucune commande du catalogue ne représente une couche par des symboles proportionnels.";

/// Ce que le registre ne fait pas (leçon de la remesure : les refus neufs des barres élargies) :
/// géocodage, export en image, durée de trajet,
/// crue, écoulements, bassin versant, déblai et remblai, lissage, rugosité, couleurs par catégories,
/// étiquettes, opacité, symboles proportionnels. Un refus affirmatif, aucun appel, jamais une
/// commande voisine en substitut. Les étiquettes ne se refusent que sur une couche seule : « le
/// nombre par commune avec son nom » reste un plan (`decompte_par_zone`) ; une couleur par valeur
/// d'un champ texte se refuse, la mise aux couleurs topographiques reste un plan.
pub(super) fn refus_fonction_absente(rng: &mut Rng) -> Option<Example> {
    // Une fois sur deux (une sur trois avant la séance 2 de 5.54, où les refus devenaient des
    // réflexes), un « presque refus » : une demande voisine qui est un plan, pour que les refus
    // n'apprennent pas à refuser leurs voisines valides.
    if rng.chance(1, 2) {
        return presque_refus(rng);
    }
    let mut b = Builder::new();
    // La branche 0 (courbes de niveau) a disparu avec `raster.contour` (ticket 26), et la branche 2
    // (plus court chemin) avec `network.shortest_path` (ticket 13) : les autres gardent leur numéro.
    // Le tirage garde ses 14 issues (le flux du générateur ne bouge pas) : la 2 retombe sur la 1.
    let branch = match 1 + rng.below(14) {
        2 => 1,
        n => n,
    };
    // Les fonctions du terrain ont un MNT dans l'inventaire : le refus n'est pas celui d'un MNT
    // absent.
    let of = if matches!(branch, 5..=10) {
        let epsg = terrain_epsg(rng);
        let dem = b.add_dem(rng, epsg);
        dem_words(rng, &dem)
    } else {
        String::new()
    };
    let (body, q, reason): (String, bool, &str) = match branch {
        1 => {
            b.distract(rng, 2, vector);
            let commune = *rng.pick(COMMUNES);
            let number = rng.range(1, 60);
            let street = *rng.pick(&[
                "rue des Lilas",
                "avenue Jean Jaurès",
                "place de la Mairie",
                "chemin des Vignes",
                "boulevard Victor Hugo",
            ]);
            let (body, q) = match rng.below(5) {
                0 => (
                    format!(
                        "Place l'adresse {number} {street} {} sur la carte",
                        de_place(commune)
                    ),
                    false,
                ),
                1 => (format!("Géocode l'adresse « {number} {street} »"), false),
                2 => (
                    format!(
                        "Où se trouve le {number} {street} {} sur la carte",
                        de_place(commune)
                    ),
                    true,
                ),
                3 => (
                    format!("Retrouve les coordonnées de l'adresse {number} {street}"),
                    false,
                ),
                _ => (format!("Place le {number} {street} sur la carte"), false),
            };
            (body, q, NO_GEOCODING)
        }
        3 => {
            b.distract(rng, 2, vector);
            let body = match rng.below(5) {
                0 => "Exporte la carte en PNG".to_string(),
                1 => "Sors la carte en image JPEG".to_string(),
                2 => "Enregistre la carte au format PNG pour ma présentation".to_string(),
                3 => "Fais une image de la carte en JPEG".to_string(),
                _ => format!(
                    "Exporte une image PNG de la carte {}",
                    scale_text(rng, 25000)
                ),
            };
            (body, false, NO_IMAGE_EXPORT)
        }
        4 => {
            network(rng, &mut b);
            let a = lambert_origin(rng);
            let c = lambert_origin(rng);
            if a.point == c.point {
                return None;
            }
            let (pa, pc) = (&a.place, &c.place);
            let (body, q) = match rng.below(4) {
                0 => (
                    format!(
                        "Combien de temps dure le trajet routier {} {}",
                        de_np(pa),
                        a_np(pc)
                    ),
                    true,
                ),
                1 => (
                    format!("Calcule la durée de parcours par la route entre {pa} et {pc}"),
                    false,
                ),
                2 => (
                    format!(
                        "Donne le temps nécessaire pour rouler {} jusqu'{}",
                        de_np(pa),
                        a_np(pc)
                    ),
                    false,
                ),
                _ => (
                    format!("En combien de minutes relie-t-on {pa} et {pc} par le réseau routier"),
                    true,
                ),
            };
            (body, q, NO_TRAVEL_TIME)
        }
        5 => {
            let (body, q) = match rng.below(4) {
                0 => (format!("Simule l'extension d'une crue à partir {of}"), false),
                1 => (format!("Modélise la propagation d'une inondation à partir {of}"), false),
                2 => (
                    format!("Cartographie l'emprise d'une crue d'après les altitudes {of}"),
                    false,
                ),
                _ => (format!("Quelles zones seraient inondées lors d'une crue, d'après les altitudes {of}"), true),
            };
            (body, q, NO_FLOOD)
        }
        6 => {
            let (body, q) = match rng.below(4) {
                0 => (
                    format!("Calcule l'accumulation des écoulements {of}"),
                    false,
                ),
                1 => (
                    format!("Trace le réseau d'écoulement des eaux à partir {of}"),
                    false,
                ),
                2 => (
                    format!("Où l'eau s'accumule-t-elle en ruisselant, d'après les altitudes {of}"),
                    true,
                ),
                _ => (
                    format!("Donne les axes de ruissellement à partir {of}"),
                    false,
                ),
            };
            (body, q, NO_FLOW)
        }
        7 => {
            let (body, q) = match rng.below(4) {
                0 => (format!("Découpe en bassins versants à partir {of}"), false),
                1 => (format!("Calcule les bassins versants {of}"), false),
                2 => (format!("Quels sont les bassins versants {of}"), true),
                _ => (format!("Trace les limites de partage des eaux {of}"), false),
            };
            (body, q, NO_WATERSHED)
        }
        8 => {
            let (body, q) = match rng.below(4) {
                0 => (
                    format!(
                        "Calcule les volumes de déblai et de remblai pour aplanir le terrain, d'après les altitudes {of}"
                    ),
                    false,
                ),
                1 => (
                    format!("Donne la cubature des terrassements à partir {of}"),
                    false,
                ),
                2 => (
                    format!(
                        "Combien de mètres cubes faut-il déblayer pour niveler le terrain, d'après les altitudes {of}"
                    ),
                    true,
                ),
                _ => (
                    format!("Estime le volume de terre à remblayer d'après les altitudes {of}"),
                    false,
                ),
            };
            (body, q, NO_CUT_FILL)
        }
        9 => {
            let (body, q) = match rng.below(4) {
                0 => (format!("Lisse les altitudes {of}"), false),
                1 => (
                    format!("Applique un filtre de lissage aux valeurs {of}"),
                    false,
                ),
                2 => (
                    format!("Adoucis le relief {of} par une moyenne glissante"),
                    false,
                ),
                _ => (
                    format!("Peux-tu atténuer le bruit des altitudes {of} par un lissage"),
                    true,
                ),
            };
            (body, q, NO_SMOOTHING)
        }
        10 => {
            let (body, q) = match rng.below(4) {
                0 => (format!("Calcule la rugosité {of}"), false),
                1 => (format!("Mesure les irrégularités du relief {of}"), false),
                2 => (format!("Quelle est la rugosité du relief {of}"), true),
                _ => (
                    format!("Cartographie l'indice de rugosité à partir {of}"),
                    false,
                ),
            };
            (body, q, NO_ROUGHNESS)
        }
        11 => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && !text_fields(t).is_empty())?;
            let def = *rng.pick(&text_fields(t));
            let layer = b.add(rng, t.key, &[def.role], &[], &[]);
            let field = layer.field(def.role)?.name.clone();
            let pl = t.noun.pl;
            let body = match rng.below(4) {
                0 => format!(
                    "Colore {} avec une couleur par valeur du champ {field}",
                    t.the_layer
                ),
                1 => format!("Donne une couleur différente aux {pl} selon leur champ « {field} »"),
                2 => format!("Représente les {pl} par catégories du champ {field}"),
                _ => format!(
                    "Mets une teinte par catégorie de {field} sur la couche « {} »",
                    layer.name
                ),
            };
            (body, false, NO_CATEGORIES)
        }
        12 => {
            let t = pick_theme(rng, &b, ordinary)?;
            let layer = b.add(rng, t.key, &[], &[], &[]);
            let n = &t.noun;
            let body = match rng.below(4) {
                0 => format!("Affiche les noms des {} en étiquettes sur la carte", n.pl),
                1 => format!("Étiquette les {} avec leur nom", n.pl),
                2 => format!("Ajoute des étiquettes à la couche « {} »", layer.name),
                _ => format!("Écris sur la carte le nom de chaque {}", n.sg),
            };
            (body, false, NO_LABELS)
        }
        13 => {
            let t = pick_theme(rng, &b, ordinary)?;
            let layer = b.add(rng, t.key, &[], &[], &[]);
            let pct = *rng.pick(&[20u64, 30, 40, 50, 60, 70]);
            let body = match rng.below(4) {
                0 => format!("Rends la couche « {} » transparente à {pct} %", layer.name),
                1 => format!("Mets l'opacité des {} à {pct} %", t.noun.pl),
                2 => format!("Rends {} semi-transparente", t.the_layer),
                _ => format!("Baisse l'opacité de la couche « {} »", layer.name),
            };
            (body, false, NO_OPACITY)
        }
        _ => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
            let def = *rng.pick(&number_fields(t));
            b.add(rng, t.key, &[def.role], &[], &[]);
            let subject = def
                .label
                .strip_prefix("de ")
                .or_else(|| def.label.strip_prefix("d'"))?;
            let pl = t.noun.pl;
            let body = match rng.below(4) {
                0 => format!("Représente les {pl} par des cercles proportionnels à leur {subject}"),
                1 => format!(
                    "Fais une carte en symboles proportionnels des {pl} selon leur {subject}"
                ),
                2 => format!(
                    "Dessine les {pl} par des ronds de taille proportionnelle à leur {subject}"
                ),
                _ => {
                    format!("Affiche les {pl} avec des symboles dont la taille suit leur {subject}")
                }
            };
            (body, false, NO_PROPORTIONAL)
        }
    };
    b.distract(rng, 1, vector);
    let request = finish(rng, &body, q, false);
    Some(example(
        "refus_fonction_absente",
        b,
        rng,
        request,
        refusal(reason),
    ))
}

/// Les « presque refus » de `refus_fonction_absente` : une demande voisine d'une fonction absente,
/// qui est un plan d'une commande du registre. Des classes ou des tranches d'altitude
/// (`raster.reclassify` sur le MNT, voisines des courbes de niveau), la zone atteinte en N minutes
/// depuis un point écrit (`analysis.isochrone`, voisine de la durée d'un trajet), la pente ou
/// l'exposition (`terrain.slope`, `terrain.aspect`, voisines des écoulements et de la rugosité), les
/// couleurs topographiques ou un dégradé selon un champ numérique (`map.topographic_style`,
/// `map.graduated_style`, voisins des catégories et des symboles proportionnels).
///
/// Séance 2 de 5.54 (refus devenus réflexes) : le chemin de moindre coût entre deux points écrits
/// (`terrain.least_cost_path`, voisin du plus court chemin sur les routes et de la durée d'un
/// trajet), un dégradé selon un champ numérique dit par d'autres verbes, le nombre de classes seul
/// une fois sur deux (`class_count`, voisin des symboles proportionnels et des catégories), le
/// décompte par zone avec le nom de chaque zone (`analysis.count_points_in_polygon` et `label_field`,
/// voisin des étiquettes), et les questions sur le poste (`model.list`, `system.about`).
pub(super) fn presque_refus(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let (body, q, list): (String, bool, Vec<Value>) = match rng.below(8) {
        0 => {
            let epsg = terrain_epsg(rng);
            let dem = b.add_dem(rng, epsg);
            let of = dem_words(rng, &dem);
            let steps: &[u64] = &[200, 300, 500, 800, 1000, 1500];
            let i = rng.below(steps.len() - 1);
            let a = steps[i];
            let c = steps[rng.range((i + 1) as u64, (steps.len() - 1) as u64) as usize];
            let (body, q, classes) = match rng.below(3) {
                0 => (
                    format!("Classe les altitudes {of} en moins de {a} m, de {a} à {c} m et plus de {c} m"),
                    false,
                    json!([{"max": a, "value": 1}, {"min": a, "max": c, "value": 2},
                        {"min": c, "value": 3}]),
                ),
                1 => (
                    format!("Découpe {} en tranches d'altitude : sous {a} m, de {a} à {c} m, au-dessus de {c} m",
                        of.replacen("du ", "le ", 1).replacen("de la ", "la ", 1)),
                    false,
                    json!([{"max": a, "value": 1}, {"min": a, "max": c, "value": 2},
                        {"min": c, "value": 3}]),
                ),
                _ => (
                    format!("Où l'altitude {of} dépasse-t-elle {a} m"),
                    true,
                    json!([{"min": a, "value": 1}]),
                ),
            };
            (
                body,
                q,
                vec![json!({"command": "raster.reclassify",
                    "params": {"raster": dem.source, "classes": classes}})],
            )
        }
        1 => {
            let network = network(rng, &mut b);
            let o = lambert_origin(rng);
            let tr = travel(rng);
            let (d, mode, p) = (&tr.duration, tr.mode, &o.place);
            let (body, q) = match rng.below(3) {
                0 => (format!("Jusqu'où va-t-on en {d} {mode} depuis {p}"), true),
                1 => (
                    format!("Montre la zone qu'on atteint en {d} {mode} depuis {p}"),
                    false,
                ),
                _ => (
                    format!("Quelle zone peut-on rejoindre {mode} en {d} depuis {p}"),
                    true,
                ),
            };
            (body, q, vec![isochrone_call(&network.id, &o.point, &tr)])
        }
        2 => {
            let epsg = terrain_epsg(rng);
            let dem = b.add_dem(rng, epsg);
            let of = dem_words(rng, &dem);
            if rng.chance(1, 2) {
                let (unit, unit_text) = slope_unit(rng);
                let unit_text = unit_text.replace("exprimée", "exprimées");
                (
                    format!("Cartographie les pentes {of} {unit_text}"),
                    false,
                    vec![json!({"command": "terrain.slope",
                        "params": {"dem": dem.source, "unit": unit}})],
                )
            } else {
                (
                    format!("Cartographie l'exposition des versants {of}"),
                    false,
                    vec![json!({"command": "terrain.aspect", "params": {"dem": dem.source}})],
                )
            }
        }
        4 => {
            let epsg = terrain_epsg(rng);
            let cost = cost_inventory(rng, &mut b, epsg);
            let on = cost_words(rng, &cost);
            let a = terrain_point(rng, epsg)?;
            let c = terrain_point(rng, epsg)?;
            if a.point == c.point {
                return None;
            }
            let (pa, pc) = (&a.place, &c.place);
            let (from, to) = (de_np(pa), a_np(pc));
            let (body, q) = match rng.below(4) {
                0 => (
                    format!("Trouve le trajet le plus économique entre {pa} et {pc}, {on}"),
                    false,
                ),
                1 => (
                    format!("Quel itinéraire coûte le moins pour aller {from} {to}, {on}"),
                    true,
                ),
                2 => (
                    format!("Calcule le parcours le moins pénible {from} {to}, {on}"),
                    false,
                ),
                _ => (
                    format!("Par où passer pour relier {pa} et {pc} au moindre coût, {on}"),
                    true,
                ),
            };
            (
                body,
                q,
                vec![json!({"command": "terrain.least_cost_path",
                    "params": {"cost": cost.source, "start": a.point, "end": c.point}})],
            )
        }
        5 => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
            let def = *rng.pick(&number_fields(t));
            let layer = b.add(rng, t.key, &[def.role], &[], &[]);
            let subject = def
                .label
                .strip_prefix("de ")
                .or_else(|| def.label.strip_prefix("d'"))?;
            let field = layer.field(def.role)?.name.clone();
            let pl = t.noun.pl;
            let mut body = match rng.below(5) {
                0 => format!("Représente les {pl} selon leur {subject}"),
                1 => format!("Teinte les {pl} d'après leur {subject}"),
                2 => format!("Nuance la couleur des {pl} selon leur {subject}"),
                3 => format!("Fais varier la couleur des {pl} avec leur {subject}"),
                _ => format!("Mets les {pl} en dégradé d'après leur {subject}"),
            };
            let mut params = json!({"layer_id": layer.id, "field": field});
            // Le nombre de classes seul, une fois sur deux : ni méthode ni dégradé au plan.
            if rng.chance(1, 2) {
                let n = rng.range(3, 9);
                body.push_str(
                    &(*rng.pick(&[" en {n} classes", ", {n} classes", " avec {n} classes"]))
                        .replace("{n}", &n.to_string()),
                );
                params["class_count"] = json!(n);
            }
            (
                body,
                false,
                vec![json!({"command": "map.graduated_style", "params": params})],
            )
        }
        6 => {
            // Comme `decompte_par_zone` : le champ de nom à côté de ses leurres, une fois sur deux
            // dans une couche de 15 à 20 champs.
            let zkey = *rng.pick(&["communes", "quartiers"]);
            if rng.chance(1, 2) {
                b.wide_next();
            }
            let zones = b.add(rng, zkey, &["nom"], &[], &[]);
            let z = &zones.theme.noun;
            let p = pick_theme(rng, &b, |t| t.geom == Geom::Point)?;
            let points = b.add(rng, p.key, &[], &[], &[]);
            let pl = p.noun.pl;
            let de_pl = de_plural(pl);
            let (zs, zp) = (z.sg, z.pl);
            let (body, q) = match rng.below(4) {
                0 => (
                    format!("Donne le nombre {de_pl} dans chaque {zs}, avec son nom"),
                    false,
                ),
                1 => (
                    format!("Pour chaque {zs}, donne son nom et le nombre {de_pl}"),
                    false,
                ),
                2 => (
                    format!("Liste chaque {zs} par son nom, avec son nombre {de_pl}"),
                    false,
                ),
                _ => (
                    format!("Combien {de_pl} par {zs}, en nommant les {zp}"),
                    true,
                ),
            };
            let params = json!({"layer_id": zones.id, "points_layer_id": points.id,
                "label_field": zones.field("nom")?.name});
            (
                body,
                q,
                vec![json!({"command": "analysis.count_points_in_polygon", "params": params})],
            )
        }
        7 => {
            // Les questions sur le poste, verbe, objet et ordre tirés (jamais les tournures de
            // `description`) ; Cassini nommé, pour ne pas se lire comme une question sur QGIS.
            let models = rng.chance(1, 2);
            let object = if models {
                *rng.pick(&[
                    "les modèles d'IA installés sur ce poste",
                    "les modèles de langue que Cassini peut charger",
                    "les modèles locaux de Cassini",
                    "les modèles d'IA présents sur cet ordinateur",
                ])
            } else {
                *rng.pick(&[
                    "le numéro de version de Cassini",
                    "la version du noyau de Cassini",
                    "la version de Cassini installée sur ce poste",
                ])
            };
            let (body, q) = match rng.below(5) {
                0 => (format!("Donne-moi {object}"), false),
                1 => (format!("Affiche {object}"), false),
                2 => (format!("Peux-tu m'indiquer {object}"), true),
                3 => (format!("Je voudrais voir {object}"), false),
                _ => (
                    format!(
                        "{} {object}",
                        if models { "Quels sont" } else { "Quel est" }
                    )
                    .replace("Quel est la", "Quelle est la"),
                    true,
                ),
            };
            let command = if models { "model.list" } else { "system.about" };
            (body, q, vec![json!({"command": command, "params": {}})])
        }
        _ => {
            let t = pick_theme(rng, &b, |t| ordinary(t) && !number_fields(t).is_empty())?;
            let def = *rng.pick(&number_fields(t));
            let layer = b.add(rng, t.key, &[def.role], &[], &[]);
            if rng.chance(1, 2) {
                let body = (*rng.pick(&[
                    "Mets la carte aux couleurs topographiques",
                    "Applique les couleurs topographiques à toutes les couches",
                ]))
                .to_string();
                (
                    body,
                    false,
                    vec![json!({"command": "map.topographic_style", "params": {}})],
                )
            } else {
                let subject = def
                    .label
                    .strip_prefix("de ")
                    .or_else(|| def.label.strip_prefix("d'"))?;
                let field = layer.field(def.role)?.name.clone();
                (
                    format!("Colore les {} en dégradé selon leur {subject}", t.noun.pl),
                    false,
                    vec![json!({"command": "map.graduated_style",
                        "params": {"layer_id": layer.id, "field": field}})],
                )
            }
        }
    };
    b.distract(rng, 1, vector);
    let request = finish(rng, &body, q, false);
    Some(example(
        "refus_fonction_absente",
        b,
        rng,
        request,
        calls(list),
    ))
}
