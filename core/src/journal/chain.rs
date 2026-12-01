//! Chaîne d'empreintes du journal : chaque ligne écrite porte l'empreinte de la précédente.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

pub(super) const PREV_KEY: &str = "prev";
/// Clé du marqueur de chaîne ; sa valeur est la version du chaînage.
pub(super) const CHAIN_KEY: &str = "chain";
pub(super) const CHAIN_VERSION: u64 = 1;

/// État de la chaîne d'empreintes d'un journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainState {
    /// Toutes les lignes chaînées se suivent ; `unchained_upto` compte les lignes anciennes, sans
    /// chaînage, qui les précèdent (0 pour un journal entièrement neuf ou vide).
    Intact { unchained_upto: usize },
    /// Journal ancien : aucune ligne ne porte `chain` ; `upto` est sa dernière ligne.
    Unchained { upto: usize },
    /// Première rupture, à la ligne `line` (à partir de 1).
    Broken { line: usize, reason: ChainBreak },
}

/// Motif d'une rupture de chaîne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainBreak {
    /// `prev` ne correspond pas aux octets de la ligne précédente (modifiée, retirée, insérée).
    PrevMismatch,
    /// Une ligne sans `prev` ni `chain` après le début de la chaîne.
    PrevMissing,
    /// La ligne n'est pas un objet JSON lisible (ligne tronquée comprise).
    Unreadable,
}

impl ChainBreak {
    /// Nom stable du motif, tel que `session.hello` le rend.
    pub fn as_str(self) -> &'static str {
        match self {
            ChainBreak::PrevMismatch => "prev_mismatch",
            ChainBreak::PrevMissing => "prev_missing",
            ChainBreak::Unreadable => "unreadable",
        }
    }
}

/// SHA-256 hexadécimal (minuscule) d'octets.
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Lignes écrites d'un journal, en octets et sans leur saut de ligne : les lignes blanches sont
/// ignorées, la dernière tronquée comprise. `\r\n` vaut un saut de ligne (un journal passé en
/// CRLF par un éditeur ou git reste intact) : un seul `\r` final est retiré avant le hachage.
pub(super) fn written_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .split(|b| *b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .filter(|l| !String::from_utf8_lossy(l).trim().is_empty())
}

/// Relit le journal `path` et vérifie sa chaîne d'empreintes, sans rien écrire. Un journal absent
/// ou vide est `Intact`. La première rupture est rendue ; la modification de la toute dernière
/// ligne ne se voit pas sans successeur.
pub fn verify_chain(path: &Path) -> ChainState {
    match fs::read(path) {
        Ok(bytes) => verify_chain_bytes(&bytes),
        Err(_) => ChainState::Intact { unchained_upto: 0 },
    }
}

pub(super) fn verify_chain_bytes(bytes: &[u8]) -> ChainState {
    let mut previous: Option<&[u8]> = None;
    let mut chained = false;
    let mut unchained_upto = 0;
    for (i, raw) in written_lines(bytes).enumerate() {
        let n = i + 1;
        let broken = |reason| ChainState::Broken { line: n, reason };
        let Ok(Value::Object(row)) = serde_json::from_slice::<Value>(raw) else {
            return broken(ChainBreak::Unreadable);
        };
        if !chained && !row.contains_key(CHAIN_KEY) {
            unchained_upto = n;
            previous = Some(raw);
            continue;
        }
        if !row.contains_key(PREV_KEY) {
            return broken(ChainBreak::PrevMissing);
        }
        chained = true;
        let expected = previous.map_or(Value::Null, |p| json!(sha256_hex(p)));
        if row[PREV_KEY] != expected {
            return broken(ChainBreak::PrevMismatch);
        }
        previous = Some(raw);
    }
    if chained || unchained_upto == 0 {
        ChainState::Intact { unchained_upto }
    } else {
        ChainState::Unchained {
            upto: unchained_upto,
        }
    }
}
