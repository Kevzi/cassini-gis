//! Projet de test partagé par les suites d'intégration : un dossier neuf et unique sous le
//! dossier temporaire, et le chemin du projet qu'il contient (barres obliques, sur Windows aussi).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Dossier neuf et unique, nommé d'après `prefix`, le processus et un compteur.
pub fn temp_dir(prefix: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Chemin du projet `p.qgz` d'un dossier.
pub fn project_in(dir: &std::path::Path) -> String {
    dir.join("p.qgz").to_string_lossy().replace('\\', "/")
}
