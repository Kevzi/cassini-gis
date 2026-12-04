//! Garde-fous des tests : constantes et prédicats sur les refus (tests seulement).

use super::*;

/// Tous les refus que le générateur apprend, en constantes `NO_*` (séance 2 de 5.54) : un refus
/// appris nomme une fonction absente du registre, jamais une phrase écrite en passant. `NO_CURVATURE`
/// n'en est pas un (des tournures de la courbure désactivée).
pub(super) const KNOWN_REFUSALS: &[&str] = &[
    NO_EMAIL,
    NO_FEATURE_DELETION,
    NO_RENAME,
    NO_ROUTE,
    NO_DOWNLOAD,
    NO_PUBLISHING,
    NO_SPREADSHEET,
    NO_3D,
    NO_EDIT,
    NO_FILE_DELETION,
    NO_FRAMING,
    NO_PAGE_SIZE,
    NO_PRINTING,
    NO_CHOSEN_COLOR,
    NO_LAYER_CHOICE,
    NO_VISIBILITY_STATS,
    NO_MULTI_ORIGIN,
    NO_GEOCODING,
    NO_IMAGE_EXPORT,
    NO_FLOOD,
    NO_FLOW,
    NO_WATERSHED,
    NO_CUT_FILL,
    NO_SMOOTHING,
    NO_ROUGHNESS,
    NO_CATEGORIES,
    NO_LABELS,
    NO_OPACITY,
    NO_PROPORTIONAL,
];

/// Les autres refus de `KNOWN_REFUSALS` et leurs mots-clés, absents des identifiants du registre
/// (minuscules ASCII, chiffres permis) : comme `ABSENT_FUNCTIONS`, le jour où une commande les
/// porte, le refus est faux et le test le nomme.
pub(super) const OTHER_REFUSALS: &[(&str, &[&str])] = &[
    (NO_EMAIL, &["mail", "send"]),
    (NO_FEATURE_DELETION, &["delete", "feature"]),
    (NO_RENAME, &["rename"]),
    (NO_ROUTE, &["route"]),
    (NO_DOWNLOAD, &["download", "fetch"]),
    (NO_PUBLISHING, &["publish", "upload"]),
    (NO_SPREADSHEET, &["csv", "excel", "xlsx"]),
    (NO_3D, &["3d", "scene"]),
    (NO_EDIT, &["edit", "attribute_update", "set_field"]),
    (NO_FILE_DELETION, &["delete", "erase"]),
    (NO_FRAMING, &["zoom", "frame"]),
    (NO_PAGE_SIZE, &["a5", "letter"]),
    (NO_PRINTING, &["print"]),
    (NO_CHOSEN_COLOR, &["color", "colour", "single_symbol"]),
    (NO_LAYER_CHOICE, &["visible_layers", "layer_visibility"]),
    (NO_VISIBILITY_STATS, &["visibility_stat", "viewshed_stat"]),
    (NO_MULTI_ORIGIN, &["multi_origin", "isochrones"]),
];

/// Chaque refus de `refus_fonction_absente`, ses mots-clés absents des identifiants du registre
/// (minuscules ASCII) et ses mots français absents de toute description française du registre
/// (minuscules, accents et espaces permis) : un refus qui contredit une commande dont seule la
/// description dit la fonction (la durée d'un trajet, que `network.shortest_path` rend ; bogue 19)
/// est faux, et le test nomme la commande.
pub(super) const ABSENT_FUNCTIONS: &[(&str, &[&str], &[&str])] = &[
    (
        NO_GEOCODING,
        &["single_address", "address_lookup"],
        &["adresse isolée", "adresse seule"],
    ),
    (NO_IMAGE_EXPORT, &["image", "png"], &["image", "png"]),
    (NO_FLOOD, &["flood"], &["crue", "inondation"]),
    (NO_FLOW, &["flow"], &["écoulement"]),
    (NO_WATERSHED, &["watershed", "basin"], &["bassin versant"]),
    (NO_CUT_FILL, &["cut_fill", "volume"], &["déblai", "remblai"]),
    (NO_SMOOTHING, &["smooth", "focal"], &["lissage", "lisse"]),
    (NO_ROUGHNESS, &["rough", "rugos"], &["rugosité"]),
    // « catégorie » seul est dans `analysis.statistics_by_category`, qui compte par catégorie
    // sans rien colorer.
    (
        NO_CATEGORIES,
        &["categorized", "unique_value"],
        &["catégorisé", "couleur par catégorie"],
    ),
    // « étiquette » seul est dans `layout.export_pdf` (les étiquettes du carroyage).
    (NO_LABELS, &["label"], &["étiquetage", "étiquettes sur"]),
    (
        NO_OPACITY,
        &["opacity", "transparen"],
        &["opacité", "transparence"],
    ),
    (NO_PROPORTIONAL, &["proportional"], &["proportionnel"]),
];

/// Un refus qui dit qu'aucune commande ne reprojette un point : faux depuis
/// `data.transform_point` (11.12). Sert de garde-fou aux tests.
pub(crate) fn reprojects_no_point(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"]
            .as_str()
            // Toute tournure qui parle de reprojection et de point (« ne reprojette pas de point »,
            // « aucune reprojection d'un point ») ; le refus de reprojeter une couche n'en parle pas.
            .is_some_and(|r| {
                let r = r.to_lowercase();
                r.contains("reproj") && r.contains("point")
            })
}

/// Un refus qui dit qu'aucune commande ne reprojette une couche : faux depuis `data.reproject`
/// (10.7). Sert de garde-fou aux tests.
pub(crate) fn reprojects_no_layer(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            r.contains("reproj") && r.contains("couche")
        })
}

/// Un refus qui dit qu'aucune commande n'exporte ou n'écrit une couche dans un fichier : faux
/// depuis `data.convert` (10.9). Sert de garde-fou aux tests.
pub(crate) fn exports_no_layer(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            (r.contains("export") || r.contains("écri") || r.contains("enregistr"))
                && r.contains("couche")
                && r.contains("fichier")
                && !(r.contains("geopackage") && r.contains("shapefile"))
        })
}

/// Un refus qui dit qu'aucune commande ne retire une couche du projet ou de la carte : faux
/// depuis `layer.remove` (10.27). Sert de garde-fou aux tests.
pub(crate) fn removes_no_layer(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            (r.contains("retir") || r.contains("enlève") || r.contains("supprim"))
                && r.contains("couche")
                && (r.contains("projet") || r.contains("carte"))
        })
}

/// Un refus qui dit qu'aucune commande ne sélectionne les cellules d'un raster par leur
/// valeur : faux depuis `raster.reclassify` (11.9, famille `pente_seuil` en 11.12, lot 2a).
/// Sert de garde-fou aux tests.
pub(crate) fn selects_no_cell(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            (r.contains("sélectionn") || r.contains("seuil")) && r.contains("cellule")
        })
}

/// Un refus qui cite un format, une orientation ou un carroyage que l'export connaît
/// (« seulement une page A4 paysage », A3, portrait, quadrillage) : faux depuis `page_size`,
/// `orientation` et `grid` (11.11, famille
/// `export_pdf_format` en 11.12, lot 3). Sert de garde-fou aux tests.
pub(crate) fn refuses_a_known_page(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            [
                "a4",
                "a3",
                "a2",
                "a1",
                "a0",
                "portrait",
                "paysage",
                "orientation",
                "carroyage",
                "quadrillage",
                "graticule",
            ]
            .iter()
            .any(|w| r.contains(w))
        })
}

/// Un refus qui dit qu'aucune commande ne change le style d'une couche : faux depuis
/// `map.topographic_style` et `map.graduated_style` (11.20, familles `style_topographique` et
/// `style_degrade` en 11.23). Sert de garde-fou aux tests.
pub(crate) fn styles_no_layer(expected: &Value) -> bool {
    expected["kind"] == "refusal"
        && expected["reason"].as_str().is_some_and(|r| {
            let r = r.to_lowercase();
            r.contains("style") || r.contains("symbolog")
        })
}
