//! Familles qui ouvrent, décrivent ou joignent les données du projet.

use super::*;

/// Les numéros de département dont l'utilisateur peut apporter l'extrait de la BAN.
pub(super) const BAN_DEPARTMENTS: &[&str] = &[
    "74", "94", "92", "75", "91", "69", "38", "13", "33", "31", "35", "44", "67", "06", "59",
];

/// « Géolocalise les adresses de donnees/clients.csv avec la BAN du 92, colonne adresse » :
/// `geocode.ban` sur deux fichiers CSV nommés par leur chemin (le CSV d'adresses, et
/// `donnees/adresses-XX.csv`, l'extrait de la BAN du département ou le fichier que la demande
/// nomme), avec le champ d'adresse, parfois le code postal ou la commune. Une fois sur deux, la
/// demande veut les points sur la carte : `layer.add` suit, tout en `step:1.*`.
pub(super) fn geocodage_ban(rng: &mut Rng) -> Option<Example> {
    let b = Builder::new();
    let stem = *rng.pick(&[
        "clients",
        "fournisseurs",
        "agences",
        "sites_a_visiter",
        "points_de_vente",
        "livraisons",
        "abonnes",
        "adherents",
        "contacts",
    ]);
    let addresses = format!("donnees/{stem}.csv");
    let dep = *rng.pick(BAN_DEPARTMENTS);
    let ban = format!("donnees/adresses-{dep}.csv");
    let ban_text = if rng.chance(2, 5) {
        format!("le fichier {ban}")
    } else {
        match rng.below(3) {
            0 => format!("la Base Adresse Nationale du {dep}"),
            1 => format!("la BAN du département {dep}"),
            _ => format!("la base adresse du département {dep}"),
        }
    };
    let address_field = *rng.pick(&["adresse", "adresse_postale", "adr", "adresse_complete"]);
    let mut params = json!({"addresses": addresses, "ban": ban, "address_field": address_field});
    let mut columns = format!("l'adresse est dans la colonne {address_field}");
    match rng.below(5) {
        0 | 1 => {
            let f = *rng.pick(&["cp", "code_postal", "codepostal"]);
            params["postcode_field"] = json!(f);
            columns.push_str(&format!(", le code postal dans {f}"));
        }
        2 => {
            let f = *rng.pick(&["ville", "commune", "localite"]);
            params["city_field"] = json!(f);
            columns.push_str(&format!(", la commune dans {f}"));
        }
        _ => {}
    }
    let on_map = rng.chance(1, 2);
    let show = if on_map {
        *rng.pick(&[
            " et ajoute le résultat à la carte",
            ", puis place les points sur la carte",
            " et affiche les points obtenus",
        ])
    } else {
        ""
    };
    let body = match rng.below(6) {
        0 => format!("Géolocalise les adresses de {addresses} avec {ban_text} ({columns}){show}"),
        1 => format!(
            "Attribue des coordonnées aux adresses de {addresses} grâce à {ban_text} ; {columns}{show}"
        ),
        2 => format!(
            "Associe un point de {ban_text} à chaque ligne de {addresses} ({columns}){show}"
        ),
        3 => format!("Passe {addresses} au géocodage avec {ban_text} : {columns}{show}"),
        4 => format!(
            "Convertis en points les adresses de {addresses} d'après {ban_text}, {columns}{show}"
        ),
        _ => format!("Localise sur {ban_text} les adresses de {addresses} ({columns}){show}"),
    };
    let request = finish(rng, &body, false, false);
    let mut list = vec![json!({"command": "geocode.ban", "params": params})];
    if on_map {
        list.push(json!({"command": "layer.add", "params": {
            "path": "step:1.path", "crs": "step:1.crs",
            "x_field": "step:1.x_field", "y_field": "step:1.y_field"}}));
    }
    Some(example("geocodage_ban", b, rng, request, calls(list)))
}

/// Les tournures d'un champ texte qui s'accordent à « les {pl} » (« situées en section {v} »).
pub(super) fn text_phrases(def: &'static FieldDef) -> &'static [&'static str] {
    match &def.kind {
        Kind::Text { phrases, .. } => phrases,
        _ => &[],
    }
}

/// « Produis un atlas PDF des communes, une page pour chaque commune » : `layout.export_atlas`
/// sur une couche de polygones ou de points, de titre « Atlas des communes » ou celui que la
/// demande donne, avec `label_field` quand la demande met le nom dans le titre de chaque page.
/// Une fois sur quatre, la couverture est un sous-ensemble : `analysis.select_by_attribute`
/// d'abord, puis l'atlas sur `step:1.layer_id`.
pub(super) fn atlas_pdf(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let subset = rng.chance(1, 4);
    let t = pick_theme(rng, &b, |t| {
        matches!(t.geom, Geom::Polygon | Geom::Point)
            && t.field("nom").is_some()
            && (!subset || text_fields(t).iter().any(|f| !text_phrases(f).is_empty()))
    })?;
    let labelled = rng.chance(2, 3);
    let mut require: Vec<&str> = Vec::new();
    if labelled {
        require.push("nom");
    }
    let chosen = if subset {
        let usable: Vec<&'static FieldDef> = text_fields(t)
            .into_iter()
            .filter(|f| !text_phrases(f).is_empty())
            .collect();
        let f = *rng.pick(&usable);
        require.push(f.role);
        Some(f)
    } else {
        None
    };
    let layer = b.add(rng, t.key, &require, &[], &[]);
    let (pl, sg) = (t.noun.pl, t.noun.sg);
    let mut list = Vec::new();
    let mut scope = String::new();
    let coverage = if let Some(f) = chosen {
        let inst = layer.field(f.role)?;
        let value = *rng.pick(&inst.values);
        let phrases = text_phrases(f);
        let template = phrases[rng.below(phrases.len())];
        scope = format!(" {}", fill(template, &t.noun, value.v));
        list.push(select(&layer.id, &inst.name, "eq", value.v));
        step(1)
    } else {
        layer.id.clone()
    };
    let title = if rng.chance(1, 3) {
        pick_str(rng, USER_TITLES).to_string()
    } else {
        format!("Atlas des {pl}")
    };
    let user_title = !title.starts_with("Atlas des ");
    let name_part = if labelled {
        *rng.pick(&[
            ", avec le nom dans le titre de chaque page",
            ", le nom de l'entité en titre de page",
        ])
    } else {
        ""
    };
    let title_part = if user_title {
        let t = &title;
        match rng.below(3) {
            0 => format!(", intitulé « {t} »"),
            1 => format!(", titré « {t} »"),
            _ => format!(" avec le titre « {t} »"),
        }
    } else {
        String::new()
    };
    let body = match rng.below(6) {
        0 => format!(
            "Produis un atlas PDF des {pl}{scope}, une page pour chaque {sg}{name_part}{title_part}"
        ),
        1 => format!(
            "Exporte en PDF un atlas où chaque {sg}{scope} a sa page{name_part}{title_part}"
        ),
        2 => format!(
            "Génère l'atlas des {pl}{scope} : un PDF avec une page par {sg}{name_part}{title_part}"
        ),
        3 => format!(
            "Je voudrais un atlas des {pl}{scope} en PDF, une feuille par {sg}{name_part}{title_part}"
        ),
        4 => format!(
            "Sors l'atlas PDF de la couche « {} »{scope}, une page par entité{name_part}{title_part}",
            layer.name
        ),
        _ => format!(
            "Crée un PDF de type atlas pour les {pl}{scope}, une page par {sg}{name_part}{title_part}"
        ),
    };
    let request = finish(rng, &body, false, false);
    let mut params = json!({"title": title, "coverage_layer_id": coverage});
    if labelled {
        params["label_field"] = json!(layer.field("nom")?.name);
    }
    list.push(json!({"command": "layout.export_atlas", "params": params}));
    Some(example("atlas_pdf", b, rng, request, calls(list)))
}

/// « Prépare le réseau avant un calcul d'itinéraire » : `network.prepare` sur la couche de
/// routes ; avec une tolérance en mètres quand la demande l'écrit ; une fois sur trois suivi
/// d'une isochrone sur la couche préparée (`step:1.layer_id`).
pub(super) fn preparation_reseau(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let network = network(rng, &mut b);
    let tolerance = if rng.chance(1, 2) {
        Some(*rng.pick(&[2u64, 3, 5, 10, 15, 20, 50]))
    } else {
        None
    };
    let name = &network.name;
    let base = match (tolerance, rng.below(5)) {
        (None, 0) => format!("Prépare la couche « {name} » pour l'analyse de réseau"),
        (None, 1) => {
            "Répare la topologie du réseau : nœuds aux croisements, doublons retirés".to_string()
        }
        (None, 2) => format!("Rends « {name} » prêt pour un calcul d'itinéraire"),
        (None, 3) => format!(
            "Raccorde les extrémités proches et découpe aux intersections la couche « {name} »"
        ),
        (None, _) => "Prépare le réseau de voies avant les calculs de parcours".to_string(),
        (Some(n), 0) => {
            format!("Prépare « {name} » pour l'analyse de réseau, avec une tolérance de {n} m")
        }
        (Some(n), 1) => format!(
            "Relie les extrémités à moins de {n} mètres l'une de l'autre sur « {name} » et découpe aux croisements"
        ),
        (Some(n), 2) => format!(
            "Rends le réseau de « {name} » propre : extrémités accrochées à {n} m, doublons retirés"
        ),
        (Some(n), 3) => format!(
            "Répare la topologie de « {name} » en acceptant {n} mètres d'écart entre extrémités"
        ),
        (Some(n), _) => format!("Prépare le réseau avec {n} m de tolérance d'accrochage"),
    };
    let mut params = json!({"layer_id": network.id});
    if let Some(n) = tolerance {
        params["tolerance"] = json!({"value": n, "unit": "m"});
    }
    let mut list = vec![json!({"command": "network.prepare", "params": params})];
    let mut body = base;
    if rng.chance(1, 3) {
        let tr = travel(rng);
        let origin = origin_point(rng)?;
        body.push_str(&format!(
            ", puis calcule l'isochrone {} {} depuis {}",
            tr.de(),
            tr.mode,
            origin.place
        ));
        list.push(isochrone_call(&step(1), &origin.point, &tr));
    }
    let request = finish(rng, &body, false, false);
    Some(example("preparation_reseau", b, rng, request, calls(list)))
}

/// « Retire des parcelles la partie recouverte par les zones inondables » : `analysis.difference`
/// entre deux couches de polygones de l'inventaire ; ou, une fois sur trois, avec les zones du
/// PLU d'un type donné comme couche à retrancher (sélection d'abord, puis `step:1.layer_id`).
pub(super) fn difference_de_couches(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let from = pick_theme(rng, &b, |t| {
        t.geom == Geom::Polygon && t.group != "zonage" && !matches!(t.key, "communes" | "quartiers")
    })?;
    let first = b.add(rng, from.key, &[], &[], &[]);
    let (pl, sg) = (from.noun.pl, from.noun.sg);
    let mut list = Vec::new();
    let (overlay, body) = if rng.chance(1, 3) {
        let zoning = b.add(rng, "zonage", &["zone"], &[], &[]);
        let inst = zoning.field("zone")?;
        let value = *rng.pick(&inst.values);
        list.push(select(&zoning.id, &inst.name, "eq", value.v));
        let body = match rng.below(4) {
            0 => format!(
                "Garde la part des {pl} qui n'est pas dans les zones {} du PLU",
                value.v
            ),
            1 => format!(
                "Retranche les zones {} du PLU de la couche « {} »",
                value.v, first.name
            ),
            2 => format!(
                "Enlève des {pl} tout ce qui tombe en zone {} du PLU",
                value.v
            ),
            _ => format!(
                "Découpe les {pl} en laissant de côté les zones {} du PLU",
                value.v
            ),
        };
        (step(1), body)
    } else {
        let other = pick_theme(rng, &b, |t| t.geom == Geom::Polygon && t.group != "zonage")?;
        let second = b.add(rng, other.key, &[], &[], &[]);
        let target = if rng.chance(1, 2) {
            format!("la couche « {} »", second.name)
        } else {
            other.the_layer.to_string()
        };
        let body = match rng.below(5) {
            0 => format!("Retire des {pl} la partie recouverte par {target}"),
            1 => format!(
                "Calcule la différence entre la couche « {} » et {target}",
                first.name
            ),
            2 => format!("Garde de chaque {sg} la part qui n'est pas sous {target}"),
            3 => format!("Soustrais {target} aux {pl}"),
            _ => format!("Que reste-t-il des {pl} une fois {target} enlevée"),
        };
        (second.id.clone(), body)
    };
    let q = body.starts_with("Que reste");
    let request = finish(rng, &body, q, false);
    list.push(json!({"command": "analysis.difference", "params": {
        "layer_id": first.id, "overlay_layer_id": overlay}}));
    Some(example(
        "difference_de_couches",
        b,
        rng,
        request,
        calls(list),
    ))
}

/// Un tableau que l'utilisateur joint à une couche : la couche (thème et champ clé), les noms
/// possibles de la colonne clé du tableau, et les tableaux (nom, fichier, colonnes de données).
pub(super) struct JoinCase {
    pub(super) theme: &'static str,
    pub(super) role: &'static str,
    pub(super) table_keys: &'static [&'static str],
    pub(super) tables: &'static [(&'static str, &'static str, &'static [&'static str])],
}

pub(super) const JOIN_CASES: &[JoinCase] = &[
    JoinCase {
        theme: "parcelles",
        role: "id",
        table_keys: &["id_parcelle", "idu", "parcelle_id"],
        tables: &[
            (
                "Prix des mutations",
                "prix_mutations",
                &["prix_eur", "annee", "nature"],
            ),
            ("Taxe foncière", "taxe_fonciere", &["montant_taxe", "annee"]),
            (
                "Propriétaires",
                "proprietaires",
                &["proprietaire", "type_proprietaire"],
            ),
            (
                "Occupation déclarée",
                "occupation",
                &["occupation", "date_declaration"],
            ),
        ],
    },
    JoinCase {
        theme: "communes",
        role: "insee",
        table_keys: &["CODGEO", "code_insee", "INSEE_COM"],
        tables: &[
            ("Revenus", "revenus", &["revenu_median", "taux_pauvrete"]),
            (
                "Population historique",
                "population_historique",
                &["pop_2015", "pop_2020"],
            ),
            (
                "Logements vacants",
                "logements_vacants",
                &["nb_vacants", "part_vacants"],
            ),
            ("Emplois", "emplois", &["nb_emplois", "secteur"]),
        ],
    },
];

/// « Joins le tableau « Prix des mutations » aux parcelles avec le champ id_parcelle » :
/// `analysis.join_table` entre une couche et un tableau CSV sans géométrie de l'inventaire, avec
/// le champ clé de la couche et celui du tableau (parfois de noms différents), recopiés de
/// l'inventaire.
pub(super) fn jointure_de_tableau(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let case = rng.pick(JOIN_CASES);
    let t = theme(case.theme);
    let layer = b.add(rng, case.theme, &[case.role], &[], &[]);
    let (table_name, file, extras) = *rng.pick(case.tables);
    let field = layer.field(case.role)?.name.clone();
    let table_key = if rng.chance(1, 2) {
        field.clone()
    } else {
        (*rng.pick(case.table_keys)).to_string()
    };
    let mut columns = vec![table_key.as_str()];
    columns.extend(extras.iter().copied());
    rng.shuffle(&mut columns);
    let table_id = b.add_table_csv(rng, table_name, file, file, &columns);
    let key = if field == table_key {
        format!("le champ {field}")
    } else {
        format!("{field} côté couche et {table_key} côté tableau")
    };
    let (pl, sg) = (t.noun.pl, t.noun.sg);
    let body = match rng.below(6) {
        0 => format!("Joins le tableau « {table_name} » aux {pl} avec {key}"),
        1 => {
            format!("Complète les {pl} avec les colonnes de « {table_name} », en rapprochant {key}")
        }
        2 => format!(
            "Fais une jointure entre la couche « {} » et le tableau « {table_name} » sur {key}",
            layer.name
        ),
        3 => format!(
            "Rattache à chaque {sg} la ligne correspondante du tableau « {table_name} » ({key})"
        ),
        4 => format!("Enrichis les {pl} avec « {table_name} » : la clé est {key}"),
        _ => format!("Je veux les colonnes de « {table_name} » sur les {pl}, jointes par {key}"),
    };
    let request = finish(rng, &body, false, false);
    let expected = calls(vec![json!({"command": "analysis.join_table", "params": {
        "layer_id": layer.id, "table_layer_id": table_id,
        "field": field, "table_field": table_key}})]);
    Some(example("jointure_de_tableau", b, rng, request, expected))
}

// -- ouverture et description ----------------------------------------------

pub(super) fn ouverture(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    if rng.chance(1, 4) {
        // CSV à coordonnées : le système et les colonnes sont dits, donc posés.
        let t = pick_theme(rng, &b, |t| t.geom == Geom::Point)?;
        let path = b.add_file(rng, t.key, Some("csv"));
        let (xf, yf, crs, crs_text) = match rng.below(4) {
            0 => ("X", "Y", "EPSG:2154", "en Lambert-93"),
            1 => ("x", "y", "EPSG:2154", "en EPSG:2154"),
            2 => ("lon", "lat", "EPSG:4326", "en WGS84"),
            _ => ("longitude", "latitude", "EPSG:4326", "en EPSG:4326"),
        };
        let body = match rng.below(2) {
            0 => format!("Ajoute le fichier {path}, colonnes {xf} et {yf}, coordonnées {crs_text}"),
            _ => format!(
                "Ouvre {path} : les coordonnées sont dans les colonnes {xf} et {yf}, {crs_text}"
            ),
        };
        let request = finish(rng, &body, false, false);
        let expected = calls(vec![json!({"command": "layer.add",
            "params": {"path": path, "crs": crs, "x_field": xf, "y_field": yf}})]);
        other_file(rng, &mut b);
        return Some(example("ouverture", b, rng, request, expected));
    }
    let t = pick_theme(rng, &b, vector)?;
    let path = b.add_file(rng, t.key, None);
    let body = match rng.below(6) {
        0 => format!("Ouvre le fichier {path}"),
        1 => format!("Ajoute {path} au projet"),
        2 => format!("Charge la couche {path}"),
        // « la couche des captages », « la couche du zonage » : forme déjà accordée.
        3 => format!("Ajoute {} au projet", t.the_layer),
        4 => format!("Ouvre le fichier de {}", t.the_layer),
        _ => format!("Importe {path}"),
    };
    let request = finish(rng, &body, false, false);
    let expected = calls(vec![
        json!({"command": "layer.add", "params": {"path": path}}),
    ]);
    other_file(rng, &mut b);
    Some(example("ouverture", b, rng, request, expected))
}

/// Parfois un second fichier non ouvert, d'un autre thème, que la demande ne nomme pas : seul
/// le fichier demandé s'ouvre.
pub(super) fn other_file(rng: &mut Rng, b: &mut Builder) {
    if rng.chance(1, 3) {
        let free = b.free(|t| t.geom != Geom::Raster);
        if !free.is_empty() {
            let t = *rng.pick(&free);
            b.add_file(rng, t.key, None);
        }
    }
}

// -- ouverture d'un fichier listé (story 25) --------------------------------

/// Un fichier listé dans `unloaded_files` et la façon dont une demande le désigne : « les gares
/// 2024 », « le MNT nord ». `word` est la désignation repliée (`gares_2024`, `mnt_nord`), dont
/// chaque mot est un mot du nom du fichier.
struct Listed {
    key: &'static str,
    path: String,
    raster: bool,
    /// Groupe nominal sans article : « gares 2024 », « MNT nord ».
    rest: String,
    plural: bool,
    word: String,
}

impl Listed {
    fn np(&self) -> String {
        format!("{} {}", if self.plural { "les" } else { "le" }, self.rest)
    }
    fn de(&self) -> String {
        format!("{} {}", if self.plural { "des" } else { "du" }, self.rest)
    }
    fn a(&self) -> String {
        format!("{} {}", if self.plural { "aux" } else { "au" }, self.rest)
    }
    fn call(&self) -> Value {
        if self.raster {
            json!({"command": "layer.add", "params": {"raster": self.path}})
        } else {
            json!({"command": "layer.add", "params": {"path": self.path}})
        }
    }
}

/// Sous-dossiers où l'utilisateur range ses fichiers.
const VECTOR_FOLDERS: &[&str] = &[
    "donnees",
    "limites",
    "vecteurs",
    "sig",
    "couches",
    "donnees/vecteur",
];
const RASTER_FOLDERS: &[&str] = &["donnees", "rasters", "altimetrie", "mnt", "donnees/mnt"];
/// Qualificatifs d'une dalle de MNT (`mnt_nord.tif`, « le MNT nord »).
const MNT_QUALIFIERS: &[&str] = &[
    "nord", "sud", "est", "ouest", "centre", "amont", "aval", "2019", "2024",
];
/// Millésimes de deux fichiers vecteur d'un même thème (`gares_2019.gpkg`, `gares_2024.gpkg`).
const YEARS: &[&str] = &["2018", "2019", "2021", "2023", "2024"];

/// Un texte replié en mot de fichier : « pistes cyclables » → `pistes_cyclables`.
fn folded(text: &str) -> String {
    crate::normalize(text).replace(' ', "_")
}

/// Vrai si chaque mot de `word` est un mot du nom de fichier `stem` (mots séparés par `_`).
fn names(stem: &str, word: &str) -> bool {
    let parts: Vec<&str> = stem.split('_').collect();
    word.split('_').all(|w| parts.contains(&w))
}

/// Un thème vecteur désignable libre (groupe absent de `groups`) et l'un de ses noms de fichier
/// qui porte son pluriel (« gares » → `gares_rer`) : seuls ceux-là se désignent « par un mot de
/// leur nom ». Le groupe du thème entre dans `groups`.
fn pick_designable(
    rng: &mut Rng,
    groups: &mut Vec<&'static str>,
) -> Option<(&'static Theme, &'static str)> {
    let pool: Vec<(&'static Theme, Vec<&'static str>)> = THEMES
        .iter()
        .filter(|t| t.geom != Geom::Raster && !groups.contains(&t.group))
        .filter_map(|t| {
            let word = folded(t.noun.pl);
            let stems: Vec<&'static str> = t
                .files
                .iter()
                .copied()
                .filter(|s| names(s, &word))
                .collect();
            (!stems.is_empty()).then_some((t, stems))
        })
        .collect();
    if pool.is_empty() {
        return None;
    }
    let (t, stems) = &pool[rng.below(pool.len())];
    groups.push(t.group);
    Some((t, *rng.pick(stems)))
}

/// Un fichier vecteur du thème `t`, au nom `stem`, avec un millésime facultatif.
fn vector_of(rng: &mut Rng, t: &'static Theme, stem: &str, year: Option<&str>) -> Listed {
    let folder = *rng.pick(VECTOR_FOLDERS);
    let ext = *rng.pick(&["gpkg", "gpkg", "shp", "geojson", "parquet"]);
    let (suffix, rest) = match year {
        Some(y) => (format!("_{y}"), format!("{} {y}", t.noun.pl)),
        None => (String::new(), t.noun.pl.to_string()),
    };
    Listed {
        key: t.key,
        path: format!("{folder}/{stem}{suffix}.{ext}"),
        raster: false,
        word: folded(&rest),
        rest,
        plural: true,
    }
}

/// Un fichier vecteur d'un thème désignable libre, sans millésime.
fn vector_file(rng: &mut Rng, groups: &mut Vec<&'static str>) -> Option<Listed> {
    let (t, stem) = pick_designable(rng, groups)?;
    Some(vector_of(rng, t, stem, None))
}

/// Une dalle de MNT en GeoTIFF : `mnt_<qualificatif>.tif`, ou `mnt.tif` seule (« le MNT »).
fn mnt_file(rng: &mut Rng, qualifier: Option<&str>) -> Listed {
    let folder = *rng.pick(RASTER_FOLDERS);
    let ext = if rng.chance(1, 6) { "tiff" } else { "tif" };
    let (stem, rest) = match qualifier {
        Some(q) => (format!("mnt_{q}"), format!("MNT {q}")),
        None => ("mnt".to_string(), "MNT".to_string()),
    };
    Listed {
        key: "mnt",
        path: format!("{folder}/{stem}.{ext}"),
        raster: true,
        word: folded(&rest),
        rest,
        plural: false,
    }
}

/// Deux éléments distincts de `items`.
fn two_of(rng: &mut Rng, items: &'static [&'static str]) -> (&'static str, &'static str) {
    let a = *rng.pick(items);
    let others: Vec<&'static str> = items.iter().copied().filter(|q| *q != a).collect();
    (a, *rng.pick(&others))
}

/// Le nom du fichier sans dossier ni extension.
fn stem_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name)
}

/// Les fichiers listés que la désignation `word` nomme.
fn matching<'a>(files: &'a [Listed], word: &str) -> Vec<&'a Listed> {
    files
        .iter()
        .filter(|f| names(stem_of(&f.path), word))
        .collect()
}

/// Les chemins, triés, en liste française : « a, b et c ».
fn listing(files: &[&Listed]) -> String {
    let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    match paths.split_last() {
        Some((last, [])) => (*last).to_string(),
        Some((last, head)) => format!("{} et {last}", head.join(", ")),
        None => String::new(),
    }
}

/// Une demande d'ouverture : verbe varié autour de la désignation `np`.
fn open_request(rng: &mut Rng, np: &str) -> String {
    let (template, q) = *rng.pick(&[
        ("Ouvre {np}", false),
        ("Ouvre-moi {np}", false),
        ("Ajoute {np}", false),
        ("Ajoute {np} au projet", false),
        ("Ajoute {np} à la carte", false),
        ("Charge {np}", false),
        ("Charge {np} dans le projet", false),
        ("Affiche {np}", false),
        ("Mets {np} sur la carte", false),
        ("Peux-tu ouvrir {np}", true),
        ("Tu peux charger {np}", true),
    ]);
    finish(rng, &template.replace("{np}", np), q, false)
}

/// La désignation d'un fichier dans la demande : « les gares » ou « le fichier des gares ».
fn mention(rng: &mut Rng, f: &Listed) -> String {
    if rng.chance(1, 5) {
        format!("le fichier {}", f.de())
    } else {
        f.np()
    }
}

/// « Ajoute les gares », « Ouvre le MNT nord », « Ouvre les écoles et le MNT sud » : un
/// inventaire liste 2 à 5 fichiers non ouverts (vecteurs et GeoTIFF, en sous-dossiers, noms tirés
/// des thèmes), et la demande en désigne un ou deux par un mot de leur nom → `layer.add` sur le
/// chemin exact (`path` pour un vecteur, `raster` pour un GeoTIFF), dans l'ordre de la demande.
/// Un mot que portent deux fichiers (« le MNT » devant `mnt_nord.tif` et `mnt_sud.tif`, « les
/// gares » devant `gares_2019` et `gares_2024`) ou qu'aucun ne porte → une question qui nomme les
/// fichiers, jamais un chemin inventé (story 25).
pub(super) fn ouvrir_fichier_liste(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let mut groups: Vec<&'static str> = Vec::new();
    let mut files: Vec<Listed> = Vec::new();
    let mut mnt_used = false;
    // Rangs des fichiers désignés, dans l'ordre de la demande (vide pour une question).
    let mut targets: Vec<usize> = Vec::new();
    // Désignation d'une question : ambiguë (plusieurs fichiers) ou absente (aucun).
    let mut asked: Option<Listed> = None;
    match rng.below(21) {
        // Un vecteur, parfois devant son jumeau d'un autre millésime.
        0..=5 => {
            if rng.chance(1, 4) {
                let (y1, y2) = two_of(rng, YEARS);
                let (t, stem) = pick_designable(rng, &mut groups)?;
                files.push(vector_of(rng, t, stem, Some(y1)));
                files.push(vector_of(rng, t, stem, Some(y2)));
            } else {
                files.push(vector_file(rng, &mut groups)?);
            }
            targets.push(0);
        }
        // Un GeoTIFF : `mnt.tif` seul, ou une dalle qualifiée, parfois devant une autre dalle.
        6..=10 => {
            mnt_used = true;
            if rng.chance(1, 4) {
                files.push(mnt_file(rng, None));
            } else {
                let (q, other) = two_of(rng, MNT_QUALIFIERS);
                files.push(mnt_file(rng, Some(q)));
                if rng.chance(1, 2) {
                    files.push(mnt_file(rng, Some(other)));
                }
            }
            targets.push(0);
        }
        // Deux fichiers : vecteur et dalle, deux vecteurs, ou deux dalles.
        11..=14 => {
            match rng.below(3) {
                0 => {
                    files.push(vector_file(rng, &mut groups)?);
                    let q = *rng.pick(MNT_QUALIFIERS);
                    files.push(mnt_file(rng, Some(q)));
                    mnt_used = true;
                }
                1 => {
                    files.push(vector_file(rng, &mut groups)?);
                    files.push(vector_file(rng, &mut groups)?);
                }
                _ => {
                    let (q, other) = two_of(rng, MNT_QUALIFIERS);
                    files.push(mnt_file(rng, Some(q)));
                    files.push(mnt_file(rng, Some(other)));
                    mnt_used = true;
                }
            }
            targets = if rng.chance(1, 2) {
                vec![0, 1]
            } else {
                vec![1, 0]
            };
        }
        // Ambigu : deux dalles et « le MNT », ou deux millésimes et « les gares ».
        15..=17 => {
            if rng.chance(1, 2) {
                let (q, other) = two_of(rng, MNT_QUALIFIERS);
                files.push(mnt_file(rng, Some(q)));
                files.push(mnt_file(rng, Some(other)));
                mnt_used = true;
                asked = Some(mnt_file(rng, None));
            } else {
                let (y1, y2) = two_of(rng, YEARS);
                let (t, stem) = pick_designable(rng, &mut groups)?;
                files.push(vector_of(rng, t, stem, Some(y1)));
                files.push(vector_of(rng, t, stem, Some(y2)));
                asked = Some(vector_of(rng, t, stem, None));
            }
        }
        // Absent : un thème qu'aucun fichier listé ne porte, ni aucune couche du projet.
        _ => {
            if rng.chance(1, 4) {
                mnt_used = true;
                asked = Some(mnt_file(rng, None));
                b.exclude("mnt");
            } else {
                let missing = vector_file(rng, &mut groups)?;
                b.exclude(missing.key);
                asked = Some(missing);
            }
        }
    }
    // Fichiers que la demande ne nomme pas : 2 à 5 fichiers listés en tout.
    let total = rng.range(2, 5) as usize;
    while files.len() < total {
        if !mnt_used && rng.chance(1, 4) {
            mnt_used = true;
            let q = *rng.pick(MNT_QUALIFIERS);
            files.push(mnt_file(rng, Some(q)));
        } else {
            match vector_file(rng, &mut groups) {
                Some(f) => files.push(f),
                None => break,
            }
        }
    }
    let (request, expected) = match asked {
        None => {
            // Chaque fichier désigné l'est seul.
            if targets
                .iter()
                .any(|&i| matching(&files, &files[i].word).len() != 1)
            {
                return None;
            }
            let parts: Vec<String> = targets.iter().map(|&i| mention(rng, &files[i])).collect();
            let np = match parts.as_slice() {
                [one] => one.clone(),
                [a, z] => format!("{a}{}{z}", rng.pick(&[" et ", " et ", ", puis "])),
                _ => return None,
            };
            let request = open_request(rng, &np);
            let expected = calls(targets.iter().map(|&i| files[i].call()).collect());
            (request, expected)
        }
        Some(a) => {
            let found = matching(&files, &a.word);
            let text = match found.len() {
                0 => {
                    let all: Vec<&Listed> = files.iter().collect();
                    format!(
                        "Aucun fichier listé ne correspond {} (fichiers non ouverts : {}). Quel \
                         fichier faut-il ouvrir ?",
                        a.a(),
                        listing(&all)
                    )
                }
                1 => return None,
                _ => format!(
                    "Plusieurs fichiers listés correspondent {} : {}. Lequel faut-il ouvrir ?",
                    a.a(),
                    listing(&found)
                ),
            };
            let np = mention(rng, &a);
            let request = open_request(rng, &np);
            (request, question(text))
        }
    };
    for f in &files {
        b.add_file_at(f.key, &f.path);
    }
    Some(example("ouvrir_fichier_liste", b, rng, request, expected))
}

pub(super) fn description(rng: &mut Rng) -> Option<Example> {
    let mut b = Builder::new();
    let roll = rng.below(10);
    if roll < 6 {
        let t = pick_theme(rng, &b, vector)?;
        let layer = b.add(rng, t.key, &[], &[], &[]);
        let which = if rng.chance(1, 2) {
            format!("la couche « {} »", layer.name)
        } else {
            t.the_layer.to_string()
        };
        let (body, q) = match rng.below(5) {
            0 => (format!("Quels sont les champs de {which}"), true),
            // « Décris la couche des ... » nu est une phrase des essais réels : « Décris-moi ».
            1 => (format!("Décris-moi {which}"), false),
            2 => (format!("Donne-moi les caractéristiques de {which}"), false),
            3 => (format!("Combien d'objets contient {which}"), true),
            _ => (
                format!("Quel est le système de coordonnées de {which}"),
                true,
            ),
        };
        let request = finish(rng, &body, q, false);
        let expected = calls(vec![
            json!({"command": "layer.describe", "params": {"layer_id": layer.id}}),
        ]);
        return Some(example("description", b, rng, request, expected));
    }
    b.distract(rng, 1, vector);
    let (body, q, command) = match roll {
        6 | 7 => {
            let (body, q) = *rng.pick(&[
                ("Qu'y a-t-il dans ce projet", true),
                ("Liste les couches du projet", false),
                ("Fais l'inventaire du projet", false),
                ("Quelles couches sont chargées", true),
                ("Dresse l'inventaire des couches ouvertes", false),
            ]);
            (body, q, "project.inventory")
        }
        8 => {
            let (body, q) = *rng.pick(&[
                ("Quelle est la version de Cassini", true),
                ("Donne-moi la version du noyau et du protocole", false),
                ("Quelle version du noyau tourne", true),
            ]);
            (body, q, "system.about")
        }
        _ => {
            let (body, q) = *rng.pick(&[
                ("Quels modèles d'IA sont disponibles", true),
                ("Liste les modèles locaux installés", false),
                ("Quels fichiers GGUF sont installés sur ce poste", true),
            ]);
            (body, q, "model.list")
        }
    };
    let request = finish(rng, body, q, false);
    let expected = calls(vec![json!({"command": command, "params": {}})]);
    Some(example("description", b, rng, request, expected))
}

// -- questions -------------------------------------------------------------
