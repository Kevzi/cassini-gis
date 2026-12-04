//! Canal local (AD-2, AD-3, AD-4, AD-12) : JSON-RPC 2.0 sur l'entrée et la sortie
//! standard, un message par ligne, dans les deux sens.
//!
//! Un fil ne fait que lire l'entrée et passer les lignes ; la boucle principale
//! est seule à écrire. `session.hello` ouvre la session du projet et rend le
//! catalogue ; `command.run` exécute une commande par `Session::call`. Une
//! commande `qgis` annoncée part en ordre `order.execute` vers l'extension : en
//! attendant sa réponse, le noyau continue de lire (annulation, requêtes
//! refusées `session.busy`). `request.cancel` annule la requête en vol.
//! `plan.propose`, `plan.execute` et `plan.reject` portent les plans de l'agent
//! (voir le sous-module `plans`) ; `agent.models` rend les modèles que l'agent peut prendre.
//! `session.external` ouvre ou ferme le canal d'IA externe (AD-29, sous-module `external`) :
//! les fils lecteurs de ses relais versent dans la même file que l'entrée les seuls appels qui
//! exigent la boucle, exécutés par le sous-module `calls`. Un seul état d'occupation vaut pour
//! l'extension et les relais : qui trouve l'exécutant pris reçoit `session.busy` aussitôt.

mod calls;
mod external;
mod plans;

pub use plans::Composer;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::commands::layer_open_raster::OPEN_RASTER;
use crate::commands::layer_open_vector::OPEN_VECTOR;
use crate::error::ErrorReport;
use crate::exec::{Executor, Router};
pub use crate::external::ChannelName;
use crate::journal::{ChainState, JournalError, Mode, Replay, Session};
use crate::registry::{Registry, RegistryError, RunsIn, PROTOCOL_VERSION};

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const APPLICATION_ERROR: i64 = -32000;

/// Temps laissé à l'extension, après une annulation, pour répondre à l'ordre
/// avant que le noyau nettoie les sorties de l'étape.
pub const CANCEL_GRACE: Duration = Duration::from_secs(5);

/// Temps laissé à l'utilisateur pour accorder ou refuser l'appel d'un relais, quand la case « Me
/// demander avant chaque appel » est cochée (AD-29) : au-delà, l'appel n'est pas exécuté.
pub const APPROVE_TIMEOUT: Duration = Duration::from_secs(120);

/// Une erreur prête à être mise dans une réponse.
struct RpcError {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl RpcError {
    fn protocol(code: i64, message: &str) -> Self {
        RpcError {
            code,
            message: message.to_string(),
            data: None,
        }
    }

    fn business(report: ErrorReport) -> Self {
        RpcError {
            code: APPLICATION_ERROR,
            message: report.message.clone(),
            data: Some(serde_json::to_value(&report).expect("une erreur se sérialise")),
        }
    }

    fn coded(code: &str, message: String) -> Self {
        RpcError::business(ErrorReport::new(code, message))
    }
}

/// D'où vient une ligne : l'extension (entrée standard) ou un relais du canal d'IA externe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Extension,
    External(u64),
}

/// Ce que les fils de lecture transmettent à la boucle, par une file unique.
enum Msg {
    /// Une ligne de l'extension (entrée standard).
    Line(String),
    /// Entrée standard fermée.
    Eof,
    /// Entrée standard illisible.
    Failed(io::Error),
    /// Un relais s'est débranché.
    Detached(u64),
    /// Un appel d'un relais qui exige la boucle, versé par son fil lecteur.
    Relay(u64, RelayCall),
}

/// Ce qu'un fil lecteur de relais verse dans la file : le reste, il y répond lui-même.
enum RelayCall {
    /// Un `command.run` dont le fil lecteur a réservé l'occupation : la boucle doit la libérer.
    Run { id: Value, params: Option<Value> },
    /// Un `request.cancel`, requête ou notification.
    Cancel {
        id: Option<Value>,
        params: Option<Value>,
    },
}

/// L'appel en cours, que `request.cancel` peut viser : un `command.run` ou un `plan.execute` de
/// l'extension (par son `id`), ou un appel d'un relais (par son `id` depuis sa connexion, par son
/// `call_id` depuis l'extension).
struct Current {
    source: Source,
    id: Option<Value>,
    call_id: Option<String>,
}

impl Current {
    /// `target`, reçu de `requester`, désigne-t-il cet appel ?
    fn answers(&self, requester: Source, target: &Value) -> bool {
        match (requester, self.source) {
            (Source::Extension, Source::Extension) => self.id.as_ref() == Some(target),
            (Source::Extension, Source::External(_)) => {
                self.call_id.is_some() && target.as_str() == self.call_id.as_deref()
            }
            (Source::External(a), Source::External(b)) => {
                a == b && self.id.as_ref() == Some(target)
            }
            (Source::External(_), Source::Extension) => false,
        }
    }
}

/// Taille maximale d'une ligne de l'entrée : au-delà, la ligne est écartée sans être gardée en
/// mémoire (une ligne sans fin ne doit pas faire grossir le noyau sans limite).
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Ligne de remplacement d'une ligne trop longue : `classify` y répond par une erreur.
const OVERSIZED_LINE: &str = "\u{0}ligne-trop-longue";

/// Le fil de lecture : il ne fait que lire des lignes et les passer.
fn read_lines(input: &mut impl BufRead, tx: Sender<Msg>) {
    read_bounded_lines(input, tx, MAX_LINE_BYTES);
}

fn read_bounded_lines(input: &mut impl BufRead, tx: Sender<Msg>, max: usize) {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match input
            .by_ref()
            .take(max as u64 + 1)
            .read_until(b'\n', &mut buf)
        {
            Ok(0) => {
                let _ = tx.send(Msg::Eof);
                return;
            }
            Ok(_) => {
                let oversized = buf.len() > max && buf.last() != Some(&b'\n');
                if oversized {
                    // Le reste de la ligne est jeté jusqu'à son terme.
                    loop {
                        buf.clear();
                        match input.by_ref().take(max as u64).read_until(b'\n', &mut buf) {
                            Ok(0) => break,
                            Ok(_) if buf.last() == Some(&b'\n') => break,
                            Ok(_) => {}
                            Err(e) => {
                                let _ = tx.send(Msg::Failed(e));
                                return;
                            }
                        }
                    }
                }
                let text = String::from_utf8_lossy(&buf);
                let line = if oversized {
                    OVERSIZED_LINE
                } else {
                    text.trim()
                };
                if !line.is_empty() && tx.send(Msg::Line(line.to_string())).is_err() {
                    return;
                }
            }
            Err(e) => {
                let _ = tx.send(Msg::Failed(e));
                return;
            }
        }
    }
}

/// Les deux bouts du canal, partagés par la boucle et l'exécutant des ordres.
struct Link<'a> {
    registry: &'a Registry,
    rx: Receiver<Msg>,
    out: RefCell<&'a mut dyn Write>,
    grace: Duration,
    /// Délai de la demande d'accord `external.approve` (`APPROVE_TIMEOUT` hors des tests).
    approve_timeout: Duration,
    next_order: Cell<u64>,
    /// L'appel en cours d'exécution, et sa source (pour `request.cancel`).
    current: RefCell<Option<Current>>,
    /// Première panne d'entrée ou de sortie rencontrée pendant un ordre.
    failure: RefCell<Option<io::Error>>,
    /// L'entrée standard s'est fermée (la fin a pu être lue pendant un ordre). La file ne se
    /// ferme pas d'elle-même : le canal d'IA externe en tient une entrée.
    input_closed: Cell<bool>,
    /// La lecture d'inventaire du préchauffage est en vol (ticket 34) : l'ordre vient du noyau, pas
    /// de l'utilisateur, donc une demande de l'extension reçue pendant ce temps attend au lieu
    /// d'être refusée `session.busy`.
    warming: Cell<bool>,
    /// Les lignes de l'extension mises en attente pendant le préchauffage, rendues à la boucle
    /// avant toute nouvelle lecture.
    deferred: RefCell<std::collections::VecDeque<String>>,
    /// Le canal d'IA externe et ses relais.
    external: external::Hub,
}

impl Link<'_> {
    /// Le relais de l'appel en cours a-t-il disparu (débranché, ou coupé par l'interrupteur) ?
    fn caller_lost(&self) -> bool {
        match self.current.borrow().as_ref().map(|c| c.source) {
            Some(Source::External(conn)) => !self.external.has_conn(conn),
            _ => false,
        }
    }

    /// Le `request.cancel` d'un relais : la réponse lui revient, par sa connexion.
    fn relay_cancel(
        &self,
        conn: u64,
        id: Option<Value>,
        params: Option<&Value>,
        in_flight: Option<InFlight<'_>>,
    ) {
        let outcome = request_cancel(self, Source::External(conn), params, in_flight);
        if let Some(response) = respond(id, outcome) {
            self.external.send(conn, &response);
        }
    }

    fn send(&self, message: &Value) -> io::Result<()> {
        let mut out = self.out.borrow_mut();
        out.write_all(&line_of(message))?;
        out.flush()
    }

    /// Écrit en gardant la panne pour la boucle ; vrai si l'écriture a réussi.
    fn send_or_fail(&self, message: &Value) -> bool {
        match self.send(message) {
            Ok(()) => true,
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    fn fail(&self, e: io::Error) {
        self.failure.borrow_mut().get_or_insert(e);
    }
}

/// État de la connexion : la session n'existe qu'après un `session.hello` accepté.
struct State<'a> {
    registry: &'a Registry,
    link: Rc<Link<'a>>,
    session: Option<Session<'a>>,
    announced: HashSet<String>,
    /// Formes de `StyleSpec` annoncées à `session.hello` (`style_kinds`), pour le rejeu.
    style_kinds: HashSet<String>,
    /// Version de QGIS annoncée à `session.hello` (`qgis_version`), facultative (AD-25).
    qgis_version: Option<String>,
    /// Version de chaîne de chaque commande annoncée (`chain_versions`), facultative (AD-25).
    chain_versions: BTreeMap<String, u64>,
    /// Chemin du projet de la session, tel que reçu à `session.hello`.
    project: Option<String>,
    /// Compositeur de plans, absent si le noyau n'en a pas (`agent.unavailable`).
    composer: Option<&'a dyn Composer>,
    /// Le plan proposé qui attend sa validation ; un seul à la fois.
    pending: Option<plans::Pending>,
    /// Compteur des plans proposés, pour les identifiants `plan-<n>`.
    next_plan: u64,
    /// Compteur des appels des relais, pour les identifiants `external-<n>`.
    next_call: u64,
    /// Ids des couches posées par les `journal.replay` de ce processus (ticket 5.36) : un rejeu
    /// suivant les laisse hors de sa carte. En mémoire seulement, perdue à la relance du noyau.
    replayed_layers: HashSet<String>,
    /// `session.hello` vient d'être accepté : le préchauffage du modèle part après sa réponse.
    warm_due: bool,
    /// Le fil de préchauffage lancé pendant la session (ticket 17 du backlog), attendu quand
    /// l'état est détruit, à la fin de `serve`.
    warmups: Warmups,
}

/// Les fils de préchauffage d'une session (ticket 17 du backlog). Ils sont attendus quand l'état
/// est détruit : à la fin normale de `serve`, sur une erreur du canal, et aussi quand un panic
/// défait la boucle. Ainsi le processus ne se termine jamais pendant qu'un fil est encore dans le
/// moteur du modèle, ce qui le faisait mourir par SIGSEGV. Un préchauffage qui a paniqué ne
/// change pas l'issue de la session.
#[derive(Default)]
struct Warmups(Vec<thread::JoinHandle<()>>);

impl Drop for Warmups {
    fn drop(&mut self) {
        for handle in self.0.drain(..) {
            let _ = handle.join();
        }
    }
}

/// Sert le canal jusqu'à la fermeture de l'entrée. Rend une erreur si la sortie
/// n'accepte plus d'écriture ou si l'entrée est illisible.
pub fn serve(
    registry: &Registry,
    input: impl BufRead + Send,
    output: impl Write,
) -> io::Result<()> {
    serve_with(
        registry,
        None,
        None,
        input,
        output,
        CANCEL_GRACE,
        APPROVE_TIMEOUT,
    )
}

/// Comme `serve`, avec un compositeur de plans pour `plan.propose`.
pub fn serve_with_composer(
    registry: &Registry,
    composer: &dyn Composer,
    input: impl BufRead + Send,
    output: impl Write,
) -> io::Result<()> {
    serve_with(
        registry,
        Some(composer),
        None,
        input,
        output,
        CANCEL_GRACE,
        APPROVE_TIMEOUT,
    )
}

/// Comme `serve_with_composer`, avec un nom de canal d'IA externe imposé (tests : un nom par
/// test, voir `ChannelName::tagged`) et le délai de la demande d'accord `external.approve`
/// (`APPROVE_TIMEOUT` hors des tests, plus court pour les tester).
pub fn serve_with_channel(
    registry: &Registry,
    composer: Option<&dyn Composer>,
    channel: ChannelName,
    approve_timeout: Duration,
    input: impl BufRead + Send,
    output: impl Write,
) -> io::Result<()> {
    serve_with(
        registry,
        composer,
        Some(channel),
        input,
        output,
        CANCEL_GRACE,
        approve_timeout,
    )
}

fn serve_with<'a>(
    registry: &'a Registry,
    composer: Option<&'a dyn Composer>,
    channel: Option<ChannelName>,
    mut input: impl BufRead + Send,
    mut output: impl Write,
    grace: Duration,
    approve_timeout: Duration,
) -> io::Result<()> {
    let (tx, rx) = mpsc::channel();
    let hub = external::Hub::new(channel, tx.clone());
    thread::scope(|scope| {
        let input = &mut input;
        scope.spawn(move || read_lines(input, tx));
        let link = Rc::new(Link {
            registry,
            rx,
            out: RefCell::new(&mut output),
            grace,
            approve_timeout,
            next_order: Cell::new(0),
            current: RefCell::new(None),
            failure: RefCell::new(None),
            input_closed: Cell::new(false),
            warming: Cell::new(false),
            deferred: RefCell::new(Default::default()),
            external: hub,
        });
        let mut state = State {
            registry,
            link: link.clone(),
            session: None,
            announced: HashSet::new(),
            style_kinds: HashSet::new(),
            qgis_version: None,
            chain_versions: BTreeMap::new(),
            project: None,
            composer,
            pending: None,
            next_plan: 0,
            next_call: 0,
            replayed_layers: HashSet::new(),
            warm_due: false,
            warmups: Warmups::default(),
        };
        let outcome = loop {
            // Entrée fermée pendant un ordre : la fin a déjà été lue.
            if link.input_closed.get() {
                break Ok(());
            }
            // Une demande arrivée pendant le préchauffage passe avant toute nouvelle lecture.
            let deferred = link.deferred.borrow_mut().pop_front();
            let msg = match deferred {
                Some(line) => Msg::Line(line),
                None => match link.rx.recv() {
                    Ok(msg) => msg,
                    Err(_) => break Ok(()),
                },
            };
            let line = match msg {
                Msg::Line(line) => line,
                Msg::Failed(e) => break Err(e),
                Msg::Eof => break Ok(()),
                Msg::Detached(conn) => {
                    link.external.detached(conn);
                    continue;
                }
                // Aucun appel en vol : rien à annuler.
                Msg::Relay(conn, RelayCall::Cancel { id, params }) => {
                    link.relay_cancel(conn, id, params.as_ref(), None);
                    continue;
                }
                Msg::Relay(conn, RelayCall::Run { id, params }) => {
                    calls::run(&mut state, conn, id, params);
                    if let Some(e) = link.failure.borrow_mut().take() {
                        break Err(e);
                    }
                    continue;
                }
            };
            if let Some(response) = handle_line(&mut state, &line) {
                if let Err(e) = link.send(&response) {
                    break Err(e);
                }
            }
            // Après la réponse à `session.hello` : l'extension a sa poignée de main (ticket 34).
            if std::mem::take(&mut state.warm_due) {
                if let Some(handle) = plans::warm(&state) {
                    state.warmups.0.push(handle);
                }
            }
            if let Some(e) = link.failure.borrow_mut().take() {
                break Err(e);
            }
        };
        // Fin de session, quelle qu'en soit la cause : les relais sont prévenus, le canal fermé.
        link.external.close(external::Lost::SessionEnded);
        // Puis l'état est détruit, et avec lui les préchauffages en cours sont attendus (`Warmups`,
        // ticket 17 du backlog) avant que `serve` rende la main.
        drop(state);
        outcome
    })
}

/// Un message du canal, sérialisé d'un bloc et suivi de sa fin de ligne (AD-3) : il part en une
/// seule écriture. Formaté sur la sortie, il partait en milliers de petits morceaux ; la sortie
/// standard les regroupe, mais un écrivain sans tampon les reçoit un à un, et l'écrivain des
/// tests y passait 3,4 s par réponse à `session.hello` (le catalogue entier, ticket 5.44).
fn line_of(message: &Value) -> Vec<u8> {
    let mut line = serde_json::to_vec(message).expect("une valeur JSON se sérialise toujours");
    line.push(b'\n');
    line
}

fn error_response(id: Value, e: RpcError) -> Value {
    let mut error = Map::new();
    error.insert("code".into(), json!(e.code));
    error.insert("message".into(), json!(e.message));
    if let Some(data) = e.data {
        error.insert("data".into(), data);
    }
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

/// Un message reçu, une fois lu.
enum Incoming {
    /// Requête (avec `id`) ou notification (sans).
    Call {
        id: Option<Value>,
        method: String,
        params: Option<Value>,
    },
    /// Réponse à un ordre du noyau : `Ok(result)` ou `Err(objet error)`.
    Reply {
        id: Value,
        outcome: Result<Value, Value>,
    },
}

/// Lit une ligne. `Err` porte la réponse d'erreur à écrire telle quelle.
fn classify(line: &str) -> Result<Incoming, Value> {
    if line == OVERSIZED_LINE {
        return Err(error_response(
            Value::Null,
            RpcError::protocol(
                INVALID_REQUEST,
                "Requête invalide : la ligne dépasse la taille maximale.",
            ),
        ));
    }
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Err(error_response(
            Value::Null,
            RpcError::protocol(PARSE_ERROR, "Message illisible : ce n'est pas du JSON."),
        ));
    };
    let Some(object) = message.as_object() else {
        return Err(error_response(
            Value::Null,
            RpcError::protocol(
                INVALID_REQUEST,
                "Requête invalide : un objet JSON est attendu.",
            ),
        ));
    };
    let id_value = match object.get("id") {
        None => None,
        Some(v) if v.is_string() || v.is_number() || v.is_null() => Some(v.clone()),
        Some(_) => {
            return Err(error_response(
                Value::Null,
                RpcError::protocol(INVALID_REQUEST, "Requête invalide : identifiant inattendu."),
            ))
        }
    };
    let jsonrpc_ok = object.get("jsonrpc") == Some(&json!("2.0"));
    let method = object.get("method").and_then(Value::as_str);
    if method.is_none() && jsonrpc_ok {
        if let Some(id) = &id_value {
            match (object.get("result"), object.get("error")) {
                (Some(result), None) => {
                    return Ok(Incoming::Reply {
                        id: id.clone(),
                        outcome: Ok(result.clone()),
                    })
                }
                (None, Some(error)) if error.is_object() => {
                    return Ok(Incoming::Reply {
                        id: id.clone(),
                        outcome: Err(error.clone()),
                    })
                }
                _ => {}
            }
        }
    }
    let well_formed =
        jsonrpc_ok && method.is_some() && object.get("params").is_none_or(|p| p.is_object());
    if !well_formed {
        // Une requête malformée sans identifiant reçoit une erreur à identifiant nul (JSON-RPC 2.0).
        return Err(error_response(
            id_value.unwrap_or(Value::Null),
            RpcError::protocol(
                INVALID_REQUEST,
                "Requête invalide : jsonrpc 2.0, method et params (objet) sont attendus.",
            ),
        ));
    }
    Ok(Incoming::Call {
        id: id_value,
        method: method.expect("vérifié ci-dessus").to_string(),
        params: object.get("params").cloned(),
    })
}

/// Réponse à une requête ; une notification bien formée n'en reçoit aucune, même en erreur.
fn respond(id: Option<Value>, outcome: Result<Value, RpcError>) -> Option<Value> {
    let id = id?;
    Some(match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(e) => error_response(id, e),
    })
}

fn handle_line(state: &mut State<'_>, line: &str) -> Option<Value> {
    match classify(line) {
        Err(response) => Some(response),
        // Une réponse sans ordre en vol : id inconnu ou déjà soldé, ignorée.
        Ok(Incoming::Reply { .. }) => None,
        Ok(Incoming::Call { id, method, params }) => {
            // Un seul état d'occupation (AD-29) : un appel de relais réservé, même encore en file,
            // passe avant l'extension, qui reçoit `session.busy`.
            let occupies = occupies_executor(&method);
            let link = state.link.clone();
            if occupies && !link.external.reserve(Source::Extension) {
                return respond(id, Err(busy()));
            }
            if method == "plan.reject" && link.external.is_busy() {
                return respond(id, Err(busy()));
            }
            // `plan.execute` comme `command.run` : `request.cancel` vise l'étape en vol.
            let is_run = method == "command.run" || method == "plan.execute";
            if is_run {
                *link.current.borrow_mut() = Some(Current {
                    source: Source::Extension,
                    id: id.clone(),
                    call_id: None,
                });
            }
            let outcome = dispatch(state, &method, params.as_ref());
            if is_run {
                *link.current.borrow_mut() = None;
            }
            // Un plan proposé non tranché occupe pour les relais seulement : il est noté avant
            // la libération, pour qu'aucun relais ne réserve entre les deux.
            link.external.set_plan_pending(state.pending.is_some());
            if occupies {
                link.external.release();
            }
            respond(id, outcome)
        }
    }
}

fn dispatch(
    state: &mut State<'_>,
    method: &str,
    params: Option<&Value>,
) -> Result<Value, RpcError> {
    if method == "request.cancel" {
        // Aucun ordre en vol : rien à annuler.
        return request_cancel(&state.link, Source::Extension, params, None);
    }
    if state.session.is_none() && method != "session.hello" {
        return Err(RpcError::coded(
            "session.not_started",
            "La session n'est pas ouverte : la première requête doit être session.hello."
                .to_string(),
        ));
    }
    match method {
        "session.hello" => hello(state, params),
        "command.run" => command_run(state, params),
        "journal.replay" => journal_replay(state),
        "plan.propose" => plans::propose(state, params),
        "plan.execute" => plans::execute(state, params),
        "plan.reject" => plans::reject(state, params),
        "agent.models" => plans::models(state),
        "session.external" => external::session_external(&state.link.external, params),
        _ => Err(RpcError::protocol(METHOD_NOT_FOUND, "Méthode inconnue.")),
    }
}

fn invalid_params(why: &str) -> RpcError {
    RpcError::protocol(INVALID_PARAMS, &format!("Paramètres invalides : {why}"))
}

/// Les méthodes de l'extension qui prennent l'exécutant (AD-29).
fn occupies_executor(method: &str) -> bool {
    matches!(
        method,
        "command.run" | "plan.propose" | "plan.execute" | "journal.replay"
    )
}

/// L'exécutant est pris (AD-29) : refus immédiat, rien n'est mis en file.
fn busy() -> RpcError {
    RpcError::coded(
        "session.busy",
        "Une commande est en cours d'exécution : attendez sa fin ou annulez-la.".to_string(),
    )
}

/// La réponse à une méthode de l'extension pendant que l'exécutant est tenu (ordre en vol, demande
/// d'accord) : `session.busy` pour celles qui l'exigent, « méthode inconnue » pour les autres.
fn refused_while_held(method: &str) -> RpcError {
    match method {
        "session.hello" | "command.run" | "journal.replay" | "plan.propose" | "plan.execute"
        | "plan.reject" | "agent.models" => busy(),
        _ => RpcError::protocol(METHOD_NOT_FOUND, "Méthode inconnue."),
    }
}

fn is_cancellable(registry: &Registry, command: &str) -> bool {
    registry
        .spec(command)
        .is_some_and(|s| s.cancellable == Some(true))
}

/// Ordre en vol : sa commande, l'identifiant de son ordre et l'état de l'annulation.
struct InFlight<'c> {
    command: &'c str,
    order_id: &'c str,
    cancelling: &'c mut Option<Instant>,
}

/// `request.cancel` reçu de `requester`, comme requête ou comme notification. `in_flight` vaut
/// `None` hors d'un ordre : aucune requête n'est alors annulable. Un relais ne vise que l'appel de
/// sa connexion, par son `id` ; l'extension vise le sien par son `id`, celui d'un relais par son
/// `call_id`.
fn request_cancel(
    link: &Link<'_>,
    requester: Source,
    params: Option<&Value>,
    in_flight: Option<InFlight<'_>>,
) -> Result<Value, RpcError> {
    let target = params
        .and_then(|p| p.get("id"))
        .filter(|v| v.is_string() || v.is_number())
        .ok_or_else(|| invalid_params("id est requis."))?;
    let unknown = || {
        RpcError::coded(
            "request.unknown",
            "Aucune requête en cours ne porte cet identifiant : rien n'est annulé.".to_string(),
        )
    };
    let Some(flight) = in_flight else {
        return Err(unknown());
    };
    let aimed = link
        .current
        .borrow()
        .as_ref()
        .is_some_and(|c| c.answers(requester, target));
    if !aimed {
        return Err(unknown());
    }
    if !is_cancellable(link.registry, flight.command) {
        return Err(RpcError::coded(
            "request.not_cancellable",
            format!(
                "La commande « {} » ne peut pas être annulée : rien n'est changé.",
                flight.command
            ),
        ));
    }
    if flight.cancelling.is_none() {
        // L'annulation n'est armée que si sa notification est partie ; la panne reste tenue par
        // `Link` et la boucle en sort.
        if !link.send_or_fail(&cancel_notification(flight.order_id)) {
            return Err(RpcError::coded(
                "request.not_sent",
                "L'annulation n'a pas pu être envoyée à l'extension.".to_string(),
            ));
        }
        *flight.cancelling = Some(Instant::now() + link.grace);
    }
    Ok(json!({"cancelled": true}))
}

fn cancel_notification(order_id: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "request.cancel", "params": {"id": order_id}})
}

/// Exécutant des commandes `qgis` : un ordre `order.execute` vers l'extension,
/// puis l'attente de sa réponse en continuant d'écouter le canal.
struct Channel<'a> {
    link: Rc<Link<'a>>,
}

impl Channel<'_> {
    /// Une requête reçue pendant un ordre : une seule étape à la fois (AD-5).
    fn answer_during_order(
        &self,
        flight: InFlight<'_>,
        id: Option<Value>,
        method: &str,
        params: Option<&Value>,
    ) -> Option<Value> {
        let outcome = match method {
            "request.cancel" => request_cancel(&self.link, Source::Extension, params, Some(flight)),
            // L'interrupteur n'exige pas l'exécutant : il est servi pendant l'ordre.
            "session.external" => external::session_external(&self.link.external, params),
            other => Err(refused_while_held(other)),
        };
        respond(id, outcome)
    }
}

/// Vrai pour un code que l'extension a le droit de porter : `qgis.` puis une minuscule, puis des
/// minuscules, chiffres ou `_`, 64 caractères au plus. Les codes du noyau (`registry.cancelled`,
/// `session.busy`...) en sont exclus.
fn is_extension_code(code: &str) -> bool {
    let Some(rest) = code.strip_prefix("qgis.") else {
        return false;
    };
    code.len() <= 64
        && rest.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Borne un texte reçu à `max` caractères.
fn clipped(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// L'erreur d'une réponse d'extension, avec son code et son message gardés. Un code qui n'est pas
/// de la forme `qgis.*` devient `order.failed`, le code reçu restant cité dans le message.
fn delegated_error(error: &Value) -> RegistryError {
    let data = error.get("data");
    let mut message = data
        .and_then(|d| d.get("message"))
        .or_else(|| error.get("message"))
        .and_then(Value::as_str)
        .unwrap_or("L'extension a répondu à l'ordre par une erreur.")
        .to_string();
    let code = match data.and_then(|d| d.get("code")) {
        None => "order.failed".to_string(),
        Some(Value::String(c)) if is_extension_code(c) => c.clone(),
        Some(received) => {
            let shown = match received {
                Value::String(c) => clipped(c, 200),
                other => clipped(&other.to_string(), 200),
            };
            message = format!("{message} (code reçu de l'extension : « {shown} »)");
            "order.failed".to_string()
        }
    };
    RegistryError::Delegated { code, message }
}

/// Vrai si `line` est une réponse (sans `method`) qui porte l'id de l'ordre mais aucune issue
/// valide : `classify` l'a refusée.
fn is_malformed_reply_to(line: &str, order_id: &str) -> bool {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .is_some_and(|o| {
            o.get("method").and_then(Value::as_str).is_none()
                && o.get("id") == Some(&json!(order_id))
        })
}

impl Executor for Channel<'_> {
    fn execute(&self, id: &str, params: Value) -> Result<Value, RegistryError> {
        let link = &*self.link;
        let n = link.next_order.get() + 1;
        link.next_order.set(n);
        let order_id = format!("core-{n}");
        let order = json!({
            "jsonrpc": "2.0", "id": order_id, "method": "order.execute",
            "params": {"command": id, "params": params},
        });
        if !link.send_or_fail(&order) {
            return Err(RegistryError::Unavailable(id.to_string()));
        }
        let cancelled = || RegistryError::Cancelled(id.to_string());
        let mut cancelling: Option<Instant> = None;
        let mut lost = false;
        loop {
            // Une panne de sortie déjà tenue (par exemple une annulation non écrite) : plus rien à
            // attendre, la boucle de session la rendra.
            if link.failure.borrow().is_some() {
                return Err(cancelled());
            }
            // Le relais de l'appel en cours a disparu (débranché, interrupteur coupé) : l'ordre est
            // annulé s'il est annulable, sinon il finit et l'étape est journalisée (AD-29, AD-12).
            if !lost && link.caller_lost() {
                lost = true;
                if cancelling.is_none()
                    && is_cancellable(link.registry, id)
                    && link.send_or_fail(&cancel_notification(&order_id))
                {
                    cancelling = Some(Instant::now() + link.grace);
                }
            }
            // La file ne se ferme pas avec l'entrée (les relais en tiennent une entrée) : une
            // entrée déjà fermée vaut une file fermée.
            let received = match cancelling {
                _ if link.input_closed.get() => Err(RecvTimeoutError::Disconnected),
                None => link.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(deadline) => link
                    .rx
                    .recv_timeout(deadline.saturating_duration_since(Instant::now())),
            };
            // Les relais sont servis pendant l'ordre ; seule l'extension peut y répondre.
            let line = match received {
                Ok(Msg::Line(line)) => line,
                Ok(Msg::Detached(conn)) => {
                    link.external.detached(conn);
                    continue;
                }
                Ok(Msg::Relay(
                    conn,
                    RelayCall::Cancel {
                        id: cancel_id,
                        params,
                    },
                )) => {
                    let flight = InFlight {
                        command: id,
                        order_id: &order_id,
                        cancelling: &mut cancelling,
                    };
                    link.relay_cancel(conn, cancel_id, params.as_ref(), Some(flight));
                    continue;
                }
                // Impossible tant que l'ordre tient l'exécutant ; refusé par prudence. Un appel en
                // file tient sa propre réservation : elle est libérée, sans toucher à celle d'un
                // autre.
                Ok(Msg::Relay(conn, RelayCall::Run { id: run_id, .. })) => {
                    link.external.release_for(Source::External(conn));
                    if let Some(response) = respond(Some(run_id), Err(busy())) {
                        link.external.send(conn, &response);
                    }
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => return Err(cancelled()),
                // Entrée fermée ou illisible : plus rien à attendre, l'étape est annulée.
                other => {
                    match other {
                        Ok(Msg::Failed(e)) => link.fail(e),
                        _ => link.input_closed.set(true),
                    }
                    if cancelling.is_none() {
                        link.send_or_fail(&cancel_notification(&order_id));
                    }
                    return Err(cancelled());
                }
            };
            match classify(&line) {
                Err(response) => {
                    // Une réponse qui nomme l'ordre sans issue valide solde l'étape : sinon
                    // l'ordre attendrait sans fin. L'annulation en cours prime.
                    if is_malformed_reply_to(&line, &order_id) {
                        if cancelling.is_some() {
                            return Err(cancelled());
                        }
                        return Err(RegistryError::Delegated {
                            code: "order.malformed_reply".to_string(),
                            message: "L'extension a répondu à l'ordre sans résultat ni erreur \
                                      valides."
                                .to_string(),
                        });
                    }
                    if !link.send_or_fail(&response) {
                        return Err(cancelled());
                    }
                }
                Ok(Incoming::Reply {
                    id: reply_id,
                    outcome,
                }) => {
                    if reply_id == json!(order_id) {
                        // Une réponse arrivée après l'annulation ne change pas l'issue.
                        if cancelling.is_some() {
                            return Err(cancelled());
                        }
                        // Le résultat de l'extension est confronté au schéma de sortie de la
                        // commande avant toute journalisation (AD-27). `Channel` est le seul
                        // exécutant qui reçoit un résultat de l'extension : la ligne de commande
                        // et le MCP autonome n'ont que le bouchon, le relais d'IA externe passe
                        // par cet exécutant.
                        return match outcome {
                            Ok(result) => {
                                link.registry.validate_output(id, &result).map(|()| result)
                            }
                            Err(error) => Err(delegated_error(&error)),
                        };
                    }
                }
                Ok(Incoming::Call {
                    id: call_id,
                    method,
                    params,
                }) => {
                    // Préchauffage : la demande de l'utilisateur attend la fin de la lecture.
                    if link.warming.get() && occupies_executor(&method) {
                        link.deferred.borrow_mut().push_back(line);
                        continue;
                    }
                    let flight = InFlight {
                        command: id,
                        order_id: &order_id,
                        cancelling: &mut cancelling,
                    };
                    if let Some(response) =
                        self.answer_during_order(flight, call_id, &method, params.as_ref())
                    {
                        if !link.send_or_fail(&response) {
                            return Err(cancelled());
                        }
                    }
                }
            }
        }
    }
}

/// Nombre d'étapes passées que `session.hello` rend au panneau.
const HISTORY_LIMIT: usize = 200;

/// `journal_chain` de `session.hello` : `state` (`intact`, `unchained` ou `broken`), `line` (la
/// ligne de la rupture ; la dernière ligne ancienne, non chaînée, d'un journal `unchained` ou d'un
/// ancien journal prolongé `intact` ; sinon `null`) et
/// `reason` (motif d'une rupture, sinon `null`).
fn journal_chain_json(chain: &ChainState) -> Value {
    match chain {
        ChainState::Intact { unchained_upto } => {
            // Un ancien journal prolongé reste `intact` : `line` garde sa part non chaînée.
            let line = (*unchained_upto > 0).then_some(*unchained_upto);
            json!({"state": "intact", "line": line, "reason": null})
        }
        ChainState::Unchained { upto } => {
            json!({"state": "unchained", "line": upto, "reason": null})
        }
        ChainState::Broken { line, reason } => {
            json!({"state": "broken", "line": line, "reason": reason.as_str()})
        }
    }
}

fn hello(state: &mut State<'_>, params: Option<&Value>) -> Result<Value, RpcError> {
    if state.session.is_some() {
        return Err(RpcError::coded(
            "session.already_started",
            "La session est déjà ouverte : session.hello ne s'envoie qu'une fois.".to_string(),
        ));
    }
    let params = params
        .ok_or_else(|| invalid_params("protocol_version, commands et project sont requis."))?;
    let version = params
        .get("protocol_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_params("protocol_version doit être un entier."))?;
    let expected = u64::from(PROTOCOL_VERSION);
    if version < expected {
        return Err(RpcError::coded(
            "session.protocol_mismatch",
            format!(
                "L'extension parle le protocole {version}, le noyau le {expected} : mettez à jour l'extension Cassini."
            ),
        ));
    }
    if version > expected {
        return Err(RpcError::coded(
            "session.protocol_mismatch",
            format!(
                "L'extension parle le protocole {version}, le noyau le {expected} : mettez à jour le paquet du noyau Cassini."
            ),
        ));
    }
    let commands = params
        .get("commands")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<HashSet<String>>>()
        })
        .ok_or_else(|| invalid_params("commands doit être une liste d'identifiants."))?;
    // Formes de style que l'extension sait appliquer : un ajout compatible, absent d'une
    // extension plus ancienne (décision du propriétaire, 2026-11-09).
    let style_kinds = match params.get("style_kinds") {
        None | Some(Value::Null) => HashSet::new(),
        Some(v) => v
            .as_array()
            .and_then(|a| {
                a.iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect::<Option<HashSet<String>>>()
            })
            .ok_or_else(|| invalid_params("style_kinds doit être une liste de noms de formes."))?,
    };
    // Version de QGIS et versions de chaîne : ajouts compatibles (AD-25), absents d'une extension
    // plus ancienne ; une version de chaîne est un entier au moins égal à 1.
    let qgis_version = match params.get("qgis_version") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| invalid_params("qgis_version doit être un texte."))?,
        ),
    };
    let chain_versions = match params.get("chain_versions") {
        None | Some(Value::Null) => BTreeMap::new(),
        Some(v) => v
            .as_object()
            .and_then(|o| {
                o.iter()
                    .map(|(id, n)| n.as_u64().filter(|n| *n >= 1).map(|n| (id.clone(), n)))
                    .collect::<Option<BTreeMap<String, u64>>>()
            })
            .ok_or_else(|| {
                invalid_params(
                    "chain_versions doit associer un identifiant à un entier au moins égal à 1.",
                )
            })?,
    };
    let project = params
        .get("project")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("project doit être un chemin."))?;
    if !Path::new(project).is_absolute() {
        return Err(invalid_params("project doit être un chemin absolu."));
    }
    let session = Session::open(state.registry, Path::new(project))
        .map_err(|e| RpcError::business(ErrorReport::from(e)))?
        .with_qgis(Channel {
            link: state.link.clone(),
        })
        // L'extension sait ouvrir un raster du noyau : la session le lui dicte (ticket 4.9).
        .with_raster_opening(commands.contains(OPEN_RASTER))
        // De même pour un GeoJSON du noyau (AD-30, ticket 11.8).
        .with_vector_opening(commands.contains(OPEN_VECTOR))
        // Une mise en forme n'est exécutée que si l'extension annonce ses gestes (entrée 11.20).
        .with_gestures(commands.iter().cloned())
        // Le style d'un raster de résultat demande la forme `result_ramp` (2026-11-09).
        .with_style_kinds(style_kinds.iter().cloned())
        // Versions journalisées sous `versions.qgis` et `versions.chain` (AD-25, AD-11).
        .with_versions(qgis_version.clone(), chain_versions.clone());
    // La session dit dès la poignée de main si elle est en lecture seule : l'extension
    // n'a plus à lancer une commande pour le découvrir (ticket 5.32).
    let read_only = session.mode() == Mode::ReadOnly;
    // Les dernières étapes du journal, pour le panneau à la réouverture du projet : un ajout
    // compatible de la réponse, comme `read_only` ; rien n'est exécuté ni journalisé.
    let history = session.history(HISTORY_LIMIT);
    // État de la chaîne d'empreintes du journal, relu en lecture seule : un ajout compatible
    // de la réponse, rien n'est écrit même quand la session est en lecture seule.
    let journal_chain = journal_chain_json(&session.chain_state());
    state.session = Some(session);
    state.project = Some(project.to_string());
    state.announced = commands;
    state.style_kinds = style_kinds;
    state.qgis_version = qgis_version;
    state.chain_versions = chain_versions;
    // Les relais ne voient que les commandes disponibles, sans aucun chemin (AD-25, AD-9).
    // Le système de calcul en mètres est choisi par le noyau (entrée 9.16) : l'outil du relais ne
    // le montre pas, comme le modèle et le formulaire.
    let available = catalogue(state)
        .into_iter()
        .filter(|entry| entry["available"] == json!(true))
        .map(|entry| without_core_filled(state.registry, entry))
        .collect();
    state.link.external.set_catalogue(available);
    // Le modèle se charge pendant que l'utilisateur tape (ticket 34) : la boucle lance le
    // préchauffage une fois cette réponse écrite.
    state.warm_due = true;
    let program = state.registry.program();
    let mut result = json!({
        "protocol_version": PROTOCOL_VERSION,
        "core_version": crate::VERSION,
        "program_name": program.name,
        "program_version": program.version,
        "added_commands": state.registry.added_commands(),
        "read_only": read_only,
        "commands": catalogue(state),
        "history": history,
        "journal_chain": journal_chain,
    });
    if read_only {
        result["message"] = json!(JournalError::ReadOnly.to_string());
    }
    Ok(result)
}

/// Une commande est offerte si elle s'exécute dans le noyau ou si l'extension l'annonce ; une
/// commande dictée par le noyau seul (ticket 4.9) ne l'est jamais : ni au catalogue des relais, ni
/// à un plan, ni à `command.run`.
fn is_available(state: &State<'_>, id: &str, runs_in: Option<RunsIn>) -> bool {
    if state.registry.spec(id).is_some_and(|s| s.dictated_by_core) {
        return false;
    }
    // Une mise en forme du noyau n'est offerte que si l'extension annonce tous ses gestes
    // (`project.inventory`, `layer.set_style`, `layer.arrange` ; AD-25, entrée 11.20).
    if state.registry.spec(id).is_some_and(|s| {
        !s.required_gestures()
            .iter()
            .all(|g| state.announced.contains(*g))
    }) {
        return false;
    }
    runs_in != Some(RunsIn::Qgis) || state.announced.contains(id)
}

/// Une entrée du catalogue des relais sans les paramètres que le noyau remplit seul : le système
/// de calcul (`CommandSpec::work_crs_param`, entrée 9.16) et la mise en évidence du résultat d'un
/// plan (`CommandSpec::focus_param`, entrée 7.9) ; ni dans les propriétés, ni parmi les requis, ni
/// par les définitions que seuls ils employaient.
fn without_core_filled(registry: &Registry, mut entry: Value) -> Value {
    let Some(spec) = entry["id"].as_str().and_then(|id| registry.spec(id)) else {
        return entry;
    };
    let hidden: Vec<String> = spec
        .work_crs_param
        .as_ref()
        .map(|(name, _)| name.clone())
        .into_iter()
        .chain(spec.focus_param.clone())
        .collect();
    if hidden.is_empty() {
        return entry;
    }
    let schema = &mut entry["params_schema"];
    for name in &hidden {
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.remove(name);
        }
        if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
            required.retain(|r| r.as_str() != Some(name.as_str()));
        }
    }
    crate::registry::prune_defs(schema);
    entry
}

fn catalogue(state: &State<'_>) -> Vec<Value> {
    state
        .registry
        .specs()
        .map(|spec| {
            let mut entry = serde_json::to_value(spec).expect("une description se sérialise");
            entry["available"] = json!(is_available(state, &spec.id, spec.runs_in));
            entry
        })
        .collect()
}

/// Les paramètres d'un `command.run` : l'identifiant de la commande et ses paramètres (objet).
fn run_params(params: Option<&Value>) -> Result<(String, Value), RpcError> {
    let params = params.ok_or_else(|| invalid_params("command est requis."))?;
    let id = params
        .get("command")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("command doit être un identifiant."))?;
    let args = match params.get("params") {
        None => json!({}),
        Some(p) if p.is_object() => p.clone(),
        Some(_) => return Err(invalid_params("params doit être un objet.")),
    };
    Ok((id.to_string(), args))
}

/// Une commande du registre que l'extension n'a pas annoncée est indisponible (AD-7).
fn check_available(state: &State<'_>, id: &str) -> Result<(), RpcError> {
    if let Some(spec) = state.registry.spec(id) {
        if spec.dictated_by_core {
            return Err(RpcError::coded(
                "registry.dictated",
                format!(
                    "La commande « {id} » n'est appelée que par le noyau, après l'étape qui la \
                     demande : rien n'est exécuté."
                ),
            ));
        }
        if !is_available(state, id, spec.runs_in) {
            // Une mise en forme refusée l'est par `style.unavailable` (entrée 11.20).
            let error = if spec.required_gestures().is_empty() {
                RegistryError::Unavailable(id.to_string())
            } else {
                crate::style::unavailable()
            };
            return Err(RpcError::business(ErrorReport::from(error)));
        }
    }
    Ok(())
}

fn command_run(state: &mut State<'_>, params: Option<&Value>) -> Result<Value, RpcError> {
    let (id, args) = run_params(params)?;
    check_available(state, &id)?;
    let session = state.session.as_mut().expect("session vérifiée");
    session.call(&id, args).map_err(RpcError::business)
}

/// Exécutant QGIS du rejeu : refuse, en la nommant, une commande que l'extension n'a pas annoncée.
struct Announced<E> {
    announced: HashSet<String>,
    inner: E,
}

impl<E: Executor> Executor for Announced<E> {
    fn execute(&self, id: &str, params: Value) -> Result<Value, RegistryError> {
        if !self.announced.contains(id) {
            return Err(RegistryError::Unavailable(id.to_string()));
        }
        self.inner.execute(id, params)
    }
}

/// `journal.replay` : le noyau rejoue le journal du projet par le même routeur et
/// le même canal que l'exécution d'origine (AD-11). Il n'est pas annulable : aucun
/// appel en cours n'est posé, donc `request.cancel` répond `request.unknown`.
fn journal_replay(state: &mut State<'_>) -> Result<Value, RpcError> {
    let project = state.project.clone().expect("session vérifiée");
    let replay = Replay::load(state.registry, Path::new(&project))
        .map_err(RpcError::business)?
        .with_gestures(state.announced.iter().cloned())
        .with_style_kinds(state.style_kinds.iter().cloned())
        .with_chain_versions(state.chain_versions.clone());
    let router = Router::new(state.registry).with_qgis(Announced {
        announced: state.announced.clone(),
        inner: Channel {
            link: state.link.clone(),
        },
    });
    let report = replay
        .run(&router, &mut state.replayed_layers)
        .map_err(RpcError::business)?;
    Ok(serde_json::to_value(report).expect("un bilan se sérialise"))
}

#[cfg(test)]
mod tests;
