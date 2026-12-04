//! Rejeu d'un journal : relecture ligne à ligne, résolution des références, comparaison.

use super::*;

/// Paramètres d'un appel, tels que journalisés et tels que donnés à l'exécutant.
pub(super) struct Resolved {
    pub(super) logged: Value,
    pub(super) exec: Value,
    pub(super) inputs: Vec<Value>,
}

/// Résolution unique des chemins et des sorties d'un appel, partagée par
/// l'exécution d'origine et le rejeu (AD-11).
pub(super) struct Resolver<'a> {
    pub(super) registry: &'a Registry,
    pub(super) project_dir: &'a Path,
    /// Dossier où l'exécutant écrit ses sorties : le dossier de travail, ou celui du
    /// rejeu (`replay/`, ou un repli `replay-<n>/` si `replay/` ne se vide pas).
    pub(super) out_dir: &'a Path,
}

impl Resolver<'_> {
    /// `prior` : ids des étapes précédentes, l'étape 1 en premier.
    pub(super) fn resolve_call(
        &self,
        id: &str,
        spec: &crate::registry::CommandSpec,
        step: usize,
        params: Value,
        prior: &[String],
    ) -> Result<Resolved, ErrorReport> {
        let prior = &prior[..prior.len().min(step.saturating_sub(1))];
        // L'extension suit le format demandé quand la commande en a un (`data.convert`) : le
        // noyau nomme le fichier, jamais l'exécutant (AD-10).
        let ext = spec.output_ext_for(&params).to_string();
        let mut logged = params.clone();
        let mut exec = params;
        for name in &spec.output_params {
            let file = output_file(step, id, &spec.output_params, name, &ext);
            if let (Some(l), Some(e)) = (logged.as_object_mut(), exec.as_object_mut()) {
                l.insert(name.clone(), Value::String(file.clone()));
                e.insert(
                    name.clone(),
                    Value::String(self.out_dir.join(&file).to_string_lossy().into_owned()),
                );
            }
        }
        self.registry.validate_params(id, &logged)?;

        let mut inputs = Vec::new();
        for name in &spec.path_params {
            match name.split_once('.') {
                None => {
                    if let (Some(l), Some(e)) = (logged.get_mut(name), exec.get_mut(name)) {
                        self.resolve_param(l, e, &mut inputs, prior)?;
                    }
                }
                // `liste.champ` : le champ de chaque objet du tableau, dans l'ordre (ticket 11.9).
                Some((list, field)) => {
                    if let (Some(Value::Array(ls)), Some(Value::Array(es))) =
                        (logged.get_mut(list), exec.get_mut(list))
                    {
                        for (l, e) in ls.iter_mut().zip(es.iter_mut()) {
                            if let (Some(l), Some(e)) = (l.get_mut(field), e.get_mut(field)) {
                                self.resolve_param(l, e, &mut inputs, prior)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(Resolved {
            logged,
            exec,
            inputs,
        })
    }

    /// Remplace, dans la copie journalisée, un chemin par sa forme relative au
    /// projet, et dans la copie exécutée par sa forme absolue. Une chaîne ou un
    /// tableau de chaînes ; toute autre valeur est laissée à la validation.
    /// Un repère `out:<k>.<n>` reste tel quel dans le journal.
    fn resolve_param(
        &self,
        logged: &mut Value,
        exec: &mut Value,
        inputs: &mut Vec<Value>,
        prior: &[String],
    ) -> Result<(), JournalError> {
        match (logged, exec) {
            (Value::String(l), Value::String(e)) => {
                if l.starts_with("out:") {
                    let absolute = self.resolve_reference(l, prior)?;
                    *e = absolute.to_string_lossy().into_owned();
                } else {
                    let (relative, absolute, portable) = self.resolve_path(l)?;
                    inputs.push(input_entry(&relative, &absolute, portable));
                    *l = relative;
                    *e = absolute.to_string_lossy().into_owned();
                }
            }
            (Value::Array(ls), Value::Array(es)) => {
                for (l, e) in ls.iter_mut().zip(es.iter_mut()) {
                    self.resolve_param(l, e, inputs, prior)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Chemin absolu de la sortie `n` de l'étape `k` désignée par `out:<k>.<n>`.
    pub(super) fn resolve_reference(
        &self,
        reference: &str,
        prior: &[String],
    ) -> Result<PathBuf, JournalError> {
        let file = reference_file(self.registry, reference, prior)
            .ok_or_else(|| JournalError::BadReference(reference.to_string()))?;
        Ok(self.out_dir.join(file))
    }

    /// Forme relative POSIX, forme absolue et portabilité d'un chemin d'entrée.
    pub(super) fn resolve_path(&self, raw: &str) -> Result<(String, PathBuf, bool), JournalError> {
        let given = Path::new(raw);
        let absolute = if given.is_absolute() {
            normalize(given)
        } else {
            normalize(&self.project_dir.join(given))
        };
        let relative =
            relative_to(self.project_dir, &absolute).ok_or(JournalError::PathUnrepresentable)?;
        let portable = !relative
            .components()
            .any(|c| matches!(c, Component::ParentDir));
        Ok((posix(&relative), absolute, portable))
    }
}

/// Bilan d'un rejeu réussi.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ReplayReport {
    /// Nombre d'étapes rejouées.
    pub steps: usize,
    /// Toujours vrai pour un rejeu réussi : le premier écart l'arrête. Les avertissements de
    /// premier niveau d'un résultat (`warnings` d'un export PDF) ne comptent pas comme un écart :
    /// s'ils diffèrent du journal, ils sont dits dans `warnings` (bogue 22).
    pub identical: bool,
    /// Avertissements du rejeu (entrées non portables, version de chaîne changée, avertissements
    /// d'une étape autres que ceux du journal) : le rejeu va au bout malgré eux. Absent du JSON
    /// quand il n'y en a pas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Rejeu d'un journal : même résolution, même `Router`, comparaison à ce que le
/// journal a gardé. N'écrit pas le journal ; ses sorties vont sous `replay/`, ou sous
/// un repli `replay-<n>/` quand `replay/` ne se vide pas (fichier tenu par QGIS).
pub struct Replay<'a> {
    registry: &'a Registry,
    project_dir: PathBuf,
    work_dir: PathBuf,
    replay_dir: PathBuf,
    lines: Vec<Value>,
    ids: Vec<String>,
    warnings: Vec<String>,
    /// Commandes que l'exécutant QGIS du rejeu annonce. Une ligne de mise en forme dont les
    /// gestes n'y sont pas s'arrête sur `style.unavailable` (entrée 11.20). Vide par défaut :
    /// sans QGIS (CLI `replay`), aucune mise en forme ne se rejoue.
    gestures: HashSet<String>,
    /// Formes de `StyleSpec` que l'exécutant du rejeu annonce. Une ligne `layer.set_style` de
    /// forme `result_ramp` s'arrête sur `style.unavailable` si elle n'y est pas.
    style_kinds: HashSet<String>,
    /// Version de chaîne de chaque commande que l'exécutant du rejeu annonce. Une ligne dont
    /// `versions.chain` diffère donne un avertissement, jamais un échec (AD-25, AD-11).
    chain_versions: BTreeMap<String, u64>,
}

impl<'a> Replay<'a> {
    /// Relit le journal du projet et fait les contrôles préalables : journal
    /// présent, toutes les commandes connues du registre. Rien n'est exécuté.
    pub fn load(registry: &'a Registry, project: &Path) -> Result<Self, ErrorReport> {
        let (project_dir, work_dir) = locate(project)?;
        let text = match fs::read_to_string(work_dir.join(JOURNAL_FILE)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(JournalError::NoJournal.into())
            }
            Err(e) => return Err(io_error(e).into()),
        };
        let mut lines = Vec::new();
        for (i, raw) in content_lines(&text).enumerate() {
            let line = serde_json::from_str::<Value>(raw)
                .map_err(|_| JournalError::UnreadableLine { step: i + 1 })?;
            lines.push(line);
        }
        if lines.is_empty() {
            return Err(JournalError::NoJournal.into());
        }
        let mut ids = Vec::new();
        let mut warnings = Vec::new();
        // Une chaîne rompue est signalée avant la première étape, sans refuser le rejeu : ce
        // contrôle ne lit que les octets, le rejeu ne lit jamais `prev` ni `chain`.
        if let ChainState::Broken { line, reason } = verify_chain_bytes(text.as_bytes()) {
            warnings.push(format!(
                "Le journal a été modifié depuis son écriture : la chaîne d'empreintes est rompue à la ligne {line} ({}) ; le rejeu continue.",
                reason.as_str()
            ));
        }
        for (i, line) in lines.iter().enumerate() {
            let step = i + 1;
            let id = line
                .get("id")
                .and_then(Value::as_str)
                .ok_or(JournalError::UnreadableLine { step })?;
            if registry.spec(id).is_none() {
                return Err(
                    ErrorReport::from(crate::registry::RegistryError::UnknownCommand(
                        id.to_string(),
                    ))
                    .at_step(step),
                );
            }
            ids.push(id.to_string());
            for input in line
                .get("inputs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if input.get("portable") == Some(&Value::Bool(false)) {
                    let path = input.get("path").and_then(Value::as_str).unwrap_or("?");
                    warnings.push(format!(
                        "Étape {step} : l'entrée « {path} » est hors du projet (non portable) ; le rejeu continue avec ce chemin."
                    ));
                }
            }
        }
        let replay_dir = work_dir.join("replay");
        Ok(Replay {
            registry,
            project_dir,
            work_dir,
            replay_dir,
            lines,
            ids,
            warnings,
            gestures: HashSet::new(),
            style_kinds: HashSet::new(),
            chain_versions: BTreeMap::new(),
        })
    }

    /// Dit quelle version de chaîne l'exécutant du rejeu annonce pour chaque commande déléguée.
    pub fn with_chain_versions(mut self, announced: BTreeMap<String, u64>) -> Self {
        self.chain_versions = announced;
        self
    }

    /// Avertissements de version : une ligne qui porte `versions.chain` différente de la version
    /// annoncée. Une ligne sans `versions.chain` (journal ancien) n'est pas comparée.
    fn chain_warnings(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut warnings = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            let Some(logged) = line
                .get("versions")
                .and_then(|v| v.get("chain"))
                .and_then(Value::as_u64)
            else {
                continue;
            };
            let id = self.ids[i].as_str();
            let Some(now) = self.chain_versions.get(id) else {
                continue;
            };
            if logged != *now && seen.insert((id, logged)) {
                warnings.push(format!(
                    "Étape {} : la chaîne de {id} est en version {now}, le journal l'a enregistrée en version {logged} ; le rejeu continue, le résultat peut différer.",
                    i + 1
                ));
            }
        }
        warnings
    }

    /// Dit quelles formes de `StyleSpec` l'exécutant du rejeu sait appliquer.
    pub fn with_style_kinds<I: IntoIterator<Item = String>>(mut self, announced: I) -> Self {
        self.style_kinds = announced.into_iter().collect();
        self
    }

    /// Dit quelles commandes l'exécutant QGIS du rejeu annonce (entrée 11.20).
    pub fn with_gestures<I: IntoIterator<Item = String>>(mut self, announced: I) -> Self {
        self.gestures = announced.into_iter().collect();
        self
    }

    /// Gestes qu'une ligne de mise en forme demande : ceux de la commande, ou la commande dictée
    /// elle-même (`layer.set_style`, `layer.arrange`). Vide pour toute autre ligne.
    fn styling_gestures<'s>(&self, spec: &'s crate::registry::CommandSpec) -> Vec<&'s str> {
        let mut gestures = spec.required_gestures();
        // Une commande dictée par une mise en forme, ou `layer.set_style` que la session dicte
        // après l'ouverture d'un raster de résultat (bogue du fond noir, 2026-11-09).
        let dictated = self.registry.specs().any(|s| s.dictates.contains(&spec.id))
            || (spec.id == SET_STYLE && self.registry.specs().any(|s| s.result_style.is_some()));
        if dictated {
            gestures.push(spec.id.as_str());
        }
        gestures
    }

    /// Radical du fichier de sortie de chaque couche posée avant la ligne `i`, par id de couche du
    /// journal : le nom qu'elle portait avant le bogue 12.
    fn produced_stems(&self, i: usize) -> HashMap<String, String> {
        produced_steps(self.registry, &self.lines[..i])
            .into_iter()
            .filter_map(|(layer_id, k)| {
                let line = self.lines.get(k - 1)?;
                let id = line.get("id")?.as_str()?;
                let spec = self.registry.spec(id)?;
                let first = spec.output_params.first()?;
                let ext = spec.output_ext_for(line.get("params").unwrap_or(&Value::Null));
                let file = output_file(k, id, &spec.output_params, first, ext);
                let stem = Path::new(&file).file_stem()?.to_string_lossy().into_owned();
                Some((layer_id, stem))
            })
            .collect()
    }

    /// Avertissements relevés avant la première étape (entrées non portables).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Les fichiers d'entrée sont-ils ceux que le journal a vus ? Relit `size` et
    /// `modified` (les valeurs absentes du journal ne sont pas contrôlées) ; un
    /// fichier modifié ou disparu arrête le rejeu à cette étape.
    fn check_inputs(
        &self,
        resolver: &Resolver,
        line: &Value,
        step: usize,
    ) -> Result<(), ErrorReport> {
        let entries = line.get("inputs").and_then(Value::as_array);
        for input in entries.into_iter().flatten() {
            let Some(path) = input.get("path").and_then(Value::as_str) else {
                continue;
            };
            let (size, modified) = (input.get("size"), input.get("modified"));
            if size.is_none_or(Value::is_null) && modified.is_none_or(Value::is_null) {
                continue;
            }
            let absolute = resolver
                .resolve_path(path)
                .map_err(|e| ErrorReport::from(e).at_step(step))?
                .1;
            let now = input_entry(path, &absolute, true);
            let unchanged = |key: &str, kept: Option<&Value>| {
                kept.is_none_or(Value::is_null) || kept == now.get(key)
            };
            if !(unchanged("size", size) && unchanged("modified", modified)) {
                return Err(ErrorReport::from(JournalError::Diverged {
                    step,
                    why: format!(
                        "l'entrée « {path} » a changé ou disparu depuis la journalisation"
                    ),
                }));
            }
        }
        Ok(())
    }

    /// Dossier de sortie du rejeu, vide : `replay/` s'il se vide, sinon le premier
    /// repli `replay-<n>/` (n = 2 à `REPLAY_FALLBACKS + 1`) absent ou vidable. Un
    /// fichier tenu par un autre programme (QGIS sous Windows) n'est ainsi jamais
    /// dans le dossier où le rejeu écrit et relit. Seul le dossier qu'on s'apprête à
    /// utiliser est vidé. Si aucun ne convient : `replay.output_locked`, qui nomme un
    /// fichier resté dans `replay/`.
    fn fresh_replay_dir(&self) -> Result<PathBuf, ErrorReport> {
        let fallbacks =
            (2..=REPLAY_FALLBACKS + 1).map(|n| self.work_dir.join(format!("replay-{n}")));
        let mut last_error = None;
        for dir in std::iter::once(self.replay_dir.clone()).chain(fallbacks) {
            match empty_dir(&dir) {
                Ok(()) => return Ok(dir),
                Err(e) => last_error = Some(e),
            }
        }
        if let Some(file) = first_file(&self.replay_dir) {
            let relative = relative_to(&self.work_dir, &file)
                .map(|r| posix(&r))
                .unwrap_or_else(|| "replay".to_string());
            return Err(JournalError::OutputLocked(relative).into());
        }
        let kind = last_error.map_or(std::io::ErrorKind::Other, |e| e.kind());
        Err(JournalError::Io(kind.to_string()).into())
    }

    /// Ordre de la légende vu par la ligne `i` à l'origine (ids du journal), gardé sous
    /// `replay.legend`. Un journal plus ancien ne le garde pas : à défaut, l'ordre des couches
    /// nommées (`layer_id`) par les ordres dictés qui suivent la ligne, eux-mêmes donnés dans
    /// l'ordre de l'inventaire ; les couches qu'ils ne nomment pas gardent leur place.
    fn legend_at(&self, i: usize, spec: &crate::registry::CommandSpec) -> Vec<String> {
        let ids = |v: &Value| -> Vec<String> {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        // Une clé mal formée (pas une liste de textes) compte comme absente.
        let kept = self.lines[i].get("replay").and_then(|r| r.get(LEGEND_KEY));
        if let Some(kept) =
            kept.filter(|k| k.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
        {
            return ids(kept);
        }
        // Seuls les `layer.set_style` dictés avant le rangement : au-delà, ce n'est plus cette
        // mise en forme.
        self.lines[i + 1..]
            .iter()
            .zip(&self.ids[i + 1..])
            .take_while(|(_, id)| *id != "layer.arrange" && spec.dictates.iter().any(|d| d == *id))
            .filter(|(_, id)| *id == "layer.set_style")
            .filter_map(|(line, _)| line.get("params")?.get("layer_id")?.as_str())
            .map(str::to_string)
            .collect()
    }

    /// Réexécute chaque étape par `router`, dans l'ordre ; s'arrête au premier écart.
    ///
    /// `replayed_layers` : ids des couches posées par les rejeux précédents dans la même
    /// session de l'appelant (ensemble vide s'il n'en garde pas la mémoire). Avec les ids du
    /// journal, ils sont passés au paramètre `leave_out_param` d'une commande qui le déclare :
    /// la carte du rejeu ne montre que ce que l'exécution d'origine montrait (ticket 5.36).
    /// Les ids des couches posées par ce rejeu y sont ajoutés, qu'il réussisse ou non.
    pub fn run(
        &self,
        router: &Router,
        replayed_layers: &mut HashSet<String>,
    ) -> Result<ReplayReport, ErrorReport> {
        // Couches d'une exécution précédente : session d'origine (ids du journal) et rejeux
        // antérieurs. Figé avant la première étape : jamais les ids de ce rejeu.
        let leave_out: Vec<Value> = self
            .lines
            .iter()
            .filter_map(|line| line.get("layer_id").and_then(Value::as_str))
            .chain(replayed_layers.iter().map(String::as_str))
            .collect::<BTreeSet<&str>>()
            .into_iter()
            .map(|id| json!(id))
            .collect();
        let leave_out = Value::Array(leave_out);
        // Un rejeu précédent ne doit pas laisser de fichier qu'un autre pourrait reprendre.
        let out_dir = self.fresh_replay_dir()?;
        let resolver = Resolver {
            registry: self.registry,
            project_dir: &self.project_dir,
            out_dir: &out_dir,
        };
        let mut replayed = 0;
        // Ids de couche de la session d'origine -> ids obtenus par ce rejeu. Sert dans les
        // deux sens : ancien -> neuf dans les paramètres, neuf -> ancien dans les résultats
        // (un inventaire liste les couches créées plus tôt), avant de les comparer.
        let mut bound: HashMap<String, String> = HashMap::new();
        // Étapes dont les avertissements diffèrent du journal : dites au bilan (bogue 22).
        let mut warnings_changed: Vec<String> = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            let step = i + 1;
            // Une étape annulée n'a ni résultat ni erreur : on la saute (AD-12).
            if line.get("cancelled") == Some(&Value::Bool(true)) {
                continue;
            }
            replayed += 1;
            self.check_inputs(&resolver, line, step)?;
            let id = self.ids[i].as_str();
            let spec = self
                .registry
                .spec(id)
                .ok_or_else(|| crate::registry::RegistryError::UnknownCommand(id.to_string()))
                .map_err(|e| ErrorReport::from(e).at_step(step))?;
            // Une mise en forme sans ses gestes s'arrête net, nommée, à cette étape.
            if !self
                .styling_gestures(spec)
                .iter()
                .all(|g| self.gestures.contains(*g))
            {
                return Err(ErrorReport::from(crate::style::unavailable()).at_step(step));
            }
            // Un style de raster de résultat demande que l'exécutant sache appliquer sa forme.
            let kind = (id == SET_STYLE)
                .then(|| line.get("params")?.get("style")?.get("kind")?.as_str())
                .flatten();
            if kind == Some(RESULT_RAMP_KIND) && !self.style_kinds.contains(RESULT_RAMP_KIND) {
                return Err(ErrorReport::from(crate::style::unavailable()).at_step(step));
            }
            let mut params = line.get("params").cloned().unwrap_or_else(|| json!({}));
            substitute(&mut params, &bound);
            // Après la substitution : les ids du journal ne doivent pas devenir ceux de ce rejeu.
            if let Value::Object(map) = &mut params {
                if let Some(name) = &spec.leave_out_param {
                    map.insert(name.clone(), leave_out.clone());
                }
                // Ce que l'exécution d'origine a décidé (le centre d'un export à l'échelle) est
                // repassé tel que journalisé : le rejeu reproduit, il ne redécide pas (AD-11).
                // Lu sous la clé réservée `replay` de la ligne, qui survit au résumé du résultat.
                if let Some((name, _)) = &spec.replay_param {
                    map.remove(name);
                    if let Some(kept) = line.get("replay").and_then(|r| r.get(name)) {
                        map.insert(name.clone(), kept.clone());
                    }
                }
                // Le paramètre rempli par la commande (M4) : la valeur journalisée sous `replay`
                // remplace celle de la ligne ; sans clé `replay` (journal ancien, ou résultat
                // sans ce champ), les paramètres de la ligne sont rejoués tels quels.
                if let Some((name, _)) = &spec.filled_param {
                    if let Some(kept) = line.get("replay").and_then(|r| r.get(name)) {
                        map.insert(name.clone(), kept.clone());
                    }
                }
            }
            // Le système de calcul est repassé tel que journalisé (AD-11) ; une ligne qui ne le
            // porte pas (couche en mètres, ou ligne d'avant l'entrée 9.16) se rejoue sans lui :
            // le tampon seul, comme à l'origine (amendement RA06). De même pour la mise en
            // évidence du résultat d'un export de plan (entrée 7.9) : relue telle que journalisée,
            // ses ids liés aux neufs par la substitution ci-dessus, jamais recalculée ; une ligne
            // qui ne la porte pas se rejoue sans elle.
            // Une ligne d'avant le contrat de réseau (AD-28), sans `network` ou avec un contrat
            // partiel, reçoit les valeurs par défaut du mode, sans lecture auprès de QGIS ; une
            // ligne déjà résolue reste telle que journalisée.
            if let Some((name, mode)) = &spec.network_param {
                resolve_network(&mut params, name, mode);
            }
            let resolved = resolver
                .resolve_call(id, spec, step, params, &self.ids[..i])
                .map_err(|e| e.at_step(step))?;
            let mut exec = resolved.exec;
            // La ligne d'une mise en forme relit l'inventaire, sans les couches d'une exécution
            // précédente, mais ne dicte rien : ses ordres sont les lignes qui la suivent (11.20).
            // Ses couches y sont remises dans l'ordre de la légende d'origine : un `layer.arrange`
            // déjà joué dans la session QGIS a pu la remanier, et le résultat suit cet ordre.
            if let Some(name) = &spec.inventory_param {
                let inventory =
                    read_inventory(router).map_err(|e| ErrorReport::from(e).at_step(step))?;
                let legend: Vec<String> = self
                    .legend_at(i, spec)
                    .into_iter()
                    .map(|old| bound.get(&old).cloned().unwrap_or(old))
                    .collect();
                let inventory = in_legend_order(without_layers(inventory, &leave_out), &legend);
                if let Value::Object(map) = &mut exec {
                    map.insert(name.clone(), inventory);
                }
            }
            // Le nom et le style par défaut de la couche posée, recomposés comme à l'origine,
            // d'après les paramètres et les lignes du journal ; jamais comparés (bogues 12 et 13).
            // Ids d'origine liés aux neufs, dans la ligne comme dans les lignes d'avant : une couche
            // posée par une étape se reconnaît, une couche de l'utilisateur se lit à l'inventaire.
            let mut placed = PlacedLayer::default();
            if spec.runs_in == Some(crate::registry::RunsIn::Qgis) {
                let mut logged = line.get("params").cloned().unwrap_or_else(|| json!({}));
                substitute(&mut logged, &bound);
                let earlier = || {
                    self.lines[..i]
                        .iter()
                        .map(|l| {
                            let mut l = l.clone();
                            substitute(&mut l, &bound);
                            l
                        })
                        .collect()
                };
                placed = placed_layer_of(self.registry, id, &logged, step, earlier, || {
                    naming_inventory(router, id)
                })
                .map_err(|e| ErrorReport::from(e).at_step(step))?;
            }
            let outcome = router
                .call_placing(id, exec, placed)
                .and_then(|value| take_orders(spec, value).map(|(value, _)| value));
            // La couche est dans le projet même si l'étape diverge : on s'en souvient.
            if let Some(new) = outcome
                .as_ref()
                .ok()
                .filter(|_| !spec.output_none)
                .and_then(|v| v.get("layer_id"))
                .and_then(Value::as_str)
            {
                replayed_layers.insert(new.to_string());
            }
            if let Err(e @ crate::registry::RegistryError::Unavailable(_)) = &outcome {
                return Err(ErrorReport::from(e).at_step(step));
            }
            let diverged = |why: String| ErrorReport::from(JournalError::Diverged { step, why });
            let same = match (&outcome, line.get("result"), line.get("error")) {
                (Ok(value), Some(kept), None) => {
                    // Chaque neuf vient d'une étape distincte : la table inverse est sûre.
                    let back: HashMap<String, String> = bound
                        .iter()
                        .map(|(old, new)| (new.clone(), old.clone()))
                        .collect();
                    let mut again = relativize(value, &out_dir);
                    substitute(&mut again, &back);
                    // Un journal d'avant le bogue 12 cite une couche posée par son radical : le
                    // rejeu, qui la nomme lisiblement, retente la comparaison avec ce radical.
                    let mut verdict = compare_result(&again, kept);
                    if verdict == Sameness::Different {
                        let stems = self.produced_stems(i);
                        if !stems.is_empty() {
                            with_stem_names(&mut again, &stems);
                            verdict = compare_result(&again, kept);
                        }
                    }
                    // Les avertissements ne se comparent pas (bogue 22) : leur écart va au bilan.
                    // Une liste gardée vide et un rejeu sans avertissement disent la même chose.
                    if verdict == Sameness::WarningsAside
                        && kept_warnings(kept).is_none_or(|old| old != warnings_of(&again))
                    {
                        warnings_changed.push(warnings_change(step, id, kept, &again));
                    }
                    verdict != Sameness::Different
                }
                (Err(e), None, Some(Value::String(code))) => e.code() == code,
                _ => false,
            };
            if !same {
                // Une lecture qui voit une couche d'une exécution précédente : le projet n'est
                // plus dans l'état de son ouverture. On en dit la cause et le remède.
                let stale = outcome
                    .as_ref()
                    .ok()
                    .and_then(|value| earlier_layer(value, &leave_out));
                return Err(diverged(match stale {
                    Some(layer) => format!(
                        "la commande {id} voit la couche « {layer} », posée par une exécution \
                         précédente : le projet n'est plus dans l'état où le journal l'a \
                         trouvé. Rouvrez le projet tel qu'il était avant ces étapes, sans \
                         l'enregistrer, puis rejouez"
                    ),
                    None => format!(
                        "la commande {id} ne redonne pas le même résultat ou la même erreur"
                    ),
                }));
            }
            if let (Ok(value), Some(old), false) = (
                &outcome,
                line.get("layer_id").and_then(Value::as_str),
                spec.output_none,
            ) {
                if let Some(new) = value.get("layer_id").and_then(Value::as_str) {
                    bound.insert(old.to_string(), new.to_string());
                }
            }
            // Une étape QGIS qui redonne la même erreur n'a pas de sortie à exiger : seul son
            // code d'erreur compte. Une commande du noyau garde la comparaison des octets.
            if outcome.is_err() && spec.runs_in == Some(crate::registry::RunsIn::Qgis) {
                continue;
            }
            let ext = spec.output_ext_for(line.get("params").unwrap_or(&Value::Null));
            for name in &spec.output_params {
                let file = output_file(step, id, &spec.output_params, name, ext);
                let again = fs::read(out_dir.join(&file)).ok();
                if spec.runs_in == Some(crate::registry::RunsIn::Qgis) {
                    // GeoPackage et PDF portent dates et identifiants : la fidélité d'une
                    // sortie de QGIS tient au résultat typé, pas aux octets.
                    if again.is_none_or(|bytes| bytes.is_empty()) {
                        return Err(diverged(format!(
                            "la sortie « {name} » de la commande {id} est absente ou vide"
                        )));
                    }
                } else if fs::read(self.work_dir.join(&file)).ok() != again {
                    return Err(diverged(format!(
                        "la sortie « {name} » de la commande {id} n'a pas les mêmes octets"
                    )));
                }
            }
        }
        let mut warnings = self.warnings.clone();
        warnings.extend(self.chain_warnings());
        warnings.extend(warnings_changed);
        Ok(ReplayReport {
            steps: replayed,
            identical: true,
            warnings,
        })
    }
}

/// Phrase du bilan pour une étape dont seuls les avertissements diffèrent du journal : ce que
/// portait la ligne (« (résumé) » quand elle est résumée) et ce que rend le rejeu (bogue 22).
fn warnings_change(step: usize, id: &str, kept: &Value, again: &Value) -> String {
    let list = |warnings: Vec<String>| {
        if warnings.is_empty() {
            "aucun".to_string()
        } else {
            warnings
                .iter()
                .map(|w| format!("« {w} »"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let logged = kept_warnings(kept).map_or_else(|| "(résumé)".to_string(), list);
    let now = list(warnings_of(again));
    format!(
        "Étape {step} : les avertissements de {id} diffèrent du journal (journal : {logged} ; rejeu : {now}) ; le rejeu continue, ils ne sont pas comparés."
    )
}

/// Pose, dans tout objet de `value` dont le `layer_id` est dans `stems`, son `name` au radical
/// du fichier de sa sortie (comparaison d'un journal d'avant le bogue 12).
pub(super) fn with_stem_names(value: &mut Value, stems: &HashMap<String, String>) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| with_stem_names(v, stems)),
        Value::Object(map) => {
            let stem = map
                .get("layer_id")
                .and_then(Value::as_str)
                .and_then(|id| stems.get(id));
            if let (Some(stem), true) = (stem.cloned(), map.contains_key("name")) {
                map.insert("name".into(), Value::String(stem));
            }
            map.values_mut().for_each(|v| with_stem_names(v, stems));
        }
        _ => {}
    }
}

/// Premier id de `leave_out` (couches d'une exécution précédente) que nomme le résultat brut
/// `value` d'une étape : la lecture voit une couche qu'aucune étape de ce rejeu n'a posée (les
/// ids de ce rejeu sont neufs). `None` pour une vraie divergence.
pub(super) fn earlier_layer(value: &Value, leave_out: &Value) -> Option<String> {
    fn strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
        match value {
            Value::String(s) => out.push(s),
            Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
            Value::Object(map) => map.values().for_each(|v| strings(v, out)),
            _ => {}
        }
    }
    let earlier: HashSet<&str> = leave_out
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut seen = Vec::new();
    strings(value, &mut seen);
    seen.into_iter()
        .find(|s| earlier.contains(s))
        .map(str::to_string)
}

/// L'inventaire sans les couches dont l'id est dans `leave_out` (un tableau d'ids) : au rejeu, la
/// mise en forme ne voit que ce que l'exécution d'origine voyait (ticket 5.36, entrée 11.20).
pub(super) fn without_layers(mut inventory: Value, leave_out: &Value) -> Value {
    let gone: HashSet<&str> = leave_out
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(layers) = inventory.get_mut("layers").and_then(Value::as_array_mut) {
        layers.retain(|l| {
            l.get("layer_id")
                .and_then(Value::as_str)
                .is_none_or(|id| !gone.contains(id))
        });
    }
    inventory
}

/// L'inventaire dont les couches nommées par `legend` (ids de ce rejeu) reprennent, entre elles,
/// l'ordre de `legend`, aux places qu'elles occupent ; les autres ne bougent pas. Seul l'ordre
/// change : une couche en plus ou en moins reste un écart, que la comparaison du résultat voit.
pub(super) fn in_legend_order(mut inventory: Value, legend: &[String]) -> Value {
    let mut rank: HashMap<&str, usize> = HashMap::new();
    for (k, id) in legend.iter().enumerate() {
        rank.entry(id.as_str()).or_insert(k);
    }
    if let Some(layers) = inventory.get_mut("layers").and_then(Value::as_array_mut) {
        let rank_of = |l: &Value| {
            l.get("layer_id")
                .and_then(Value::as_str)
                .and_then(|id| rank.get(id).copied())
        };
        let slots: Vec<usize> = (0..layers.len())
            .filter(|&k| rank_of(&layers[k]).is_some())
            .collect();
        let mut ranked: Vec<Value> = slots.iter().map(|&k| layers[k].clone()).collect();
        ranked.sort_by_key(|l| rank_of(l));
        for (slot, layer) in slots.into_iter().zip(ranked) {
            layers[slot] = layer;
        }
    }
    inventory
}

/// Nombre de dossiers de repli `replay-<n>/` essayés après `replay/` : un plafond,
/// pour ne jamais boucler sans fin.
pub(super) const REPLAY_FALLBACKS: usize = 20;

/// Vide `dir` (ou le crée) et vérifie qu'il ne reste rien dedans.
pub(super) fn empty_dir(dir: &Path) -> std::io::Result<()> {
    // Absent (NotFound) ou suppression partielle : le contrôle de vide qui suit tranche.
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir)?;
    if fs::read_dir(dir)?.next().is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::DirectoryNotEmpty,
            "dossier de sortie non vide",
        ));
    }
    Ok(())
}

/// Premier fichier trouvé sous `dir`, en descendant dans les vrais sous-dossiers
/// (les liens symboliques ne sont pas suivis, mais un lien compte comme fichier) ;
/// `None` s'il n'y en a aucun.
pub(super) fn first_file(dir: &Path) -> Option<PathBuf> {
    let mut entries: Vec<(PathBuf, bool)> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| {
            let e = e.ok()?;
            Some((e.path(), e.file_type().ok()?.is_dir()))
        })
        .collect();
    entries.sort();
    entries.into_iter().find_map(|(path, is_dir)| {
        if is_dir {
            first_file(&path)
        } else {
            Some(path)
        }
    })
}

/// Remplace, dans toutes les chaînes entières de `value`, une clé de `bound` par sa valeur
/// (ancien id de couche par le neuf, ou l'inverse avec la table retournée).
pub(super) fn substitute(value: &mut Value, bound: &HashMap<String, String>) {
    match value {
        Value::String(s) => {
            if let Some(new) = bound.get(s.as_str()) {
                *s = new.clone();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| substitute(v, bound)),
        Value::Object(map) => map.values_mut().for_each(|v| substitute(v, bound)),
        _ => {}
    }
}

pub(super) fn input_entry(relative: &str, absolute: &Path, portable: bool) -> Value {
    let meta = fs::metadata(absolute).ok();
    let size = meta.as_ref().map(|m| json!(m.len())).unwrap_or(Value::Null);
    let modified = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| json!(d.as_millis() as u64))
        .unwrap_or(Value::Null);
    json!({"path": relative, "portable": portable, "size": size, "modified": modified})
}

/// Écrit dans `params[name]` le contrat de réseau résolu d'après le mode lu dans `params[mode]`
/// (`NetworkOptions::resolve`). Idempotent ; sans mode lisible, ne touche à rien.
pub(super) fn resolve_network(params: &mut Value, name: &str, mode: &str) {
    let Some(mode) = params.get(mode).and_then(Value::as_str).map(str::to_string) else {
        return;
    };
    let given: crate::commands::network_options::NetworkOptions = match params.get(name) {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).unwrap_or_default(),
        _ => Default::default(),
    };
    if let Value::Object(map) = params {
        if let Ok(resolved) = serde_json::to_value(given.resolve(&mode)) {
            map.insert(name.to_string(), resolved);
        }
    }
}
