//! Maieutik — Main entry point
//!
//! Codes de sortie :
//!   0 succès complet (ou arrêt propre demandé par un signal en `--watch`)
//!   1 échec partiel (fichier sans texte, corpus vide, dossier partiel, échec de fichier)
//!   2 usage invalide (clap, `--watch` ou `--mcp-stdio` combiné à une autre commande)
//!   3 `chat` sans générateur configuré (aucune génération possible)
//!   4 environnement indisponible (modèle, index, `Folders` vide, dossiers absents)
//! stdout ne porte que des résultats ; tous les diagnostics vont sur stderr.

use anyhow::Result;
use clap::{Parser, Subcommand};
use maieutik::config;
use maieutik::core::retrieval::SearchMode;
use maieutik::model::{run_model_cmd, ModelManager};
use maieutik::{run_watcher, run_watcher_with_shutdown, AppState};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

const EXIT_USAGE: i32 = 2;
const EXIT_NOT_IMPLEMENTED: i32 = 3;
const EXIT_UNAVAILABLE: i32 = 4;

/// Nom du verrou d'instance unique, surchargeable par
/// `MAIEUTIK_INSTANCE_NAME`.
///
/// Les tests d'intégration s'en servent pour s'isoler : `single-instance`
/// 0.3 lie, sous Linux, un socket abstrait dont le nom est global au réseau
/// (et non plus un fichier relatif au dossier courant comme en 0.1), donc
/// deux bacs à sable qui partageraient le nom par défaut « maieutik » se
/// refuseraient mutuellement.
fn instance_name() -> String {
    std::env::var("MAIEUTIK_INSTANCE_NAME").unwrap_or_else(|_| "maieutik".to_owned())
}

#[derive(Parser)]
#[command(name = "maieutik", version, about = "Local-first notes with AI")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Run MCP server over stdio (for Claude Desktop, etc.)
    #[arg(long = "mcp-stdio")]
    mcp_stdio: bool,

    /// Run MCP server over HTTP (Streamable HTTP + SSE), e.g. 127.0.0.1:8787
    #[cfg(feature = "mcp-http")]
    #[arg(long = "mcp-http", value_name = "ADDR")]
    mcp_http: Option<String>,

    /// Watch folders and re-index on change, until SIGINT/SIGTERM
    #[arg(long = "watch")]
    watch: bool,

    /// Start hidden in tray
    #[arg(long = "tray")]
    start_in_tray: bool,

    /// File to open on startup
    #[arg(long = "file")]
    file: Option<PathBuf>,

    /// Config directory override
    #[arg(long = "config-dir")]
    config_dir: Option<PathBuf>,

    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,
}

// Les champs de Chat ne sont plus lus tant que cette commande
// est non implémentée (code 3).
#[allow(dead_code)]
#[derive(Subcommand)]
enum Commands {
    /// Index watched folders
    Index {
        /// Force full re-index
        #[arg(long)]
        force: bool,
    },
    /// Search notes
    Search {
        query: String,
        /// Nombre maximal de résultats (>= 1)
        #[arg(short, long, default_value = "10", value_parser = parse_limit)]
        limit: usize,
        /// Mode : semantic (dense), lexical (BM25) ou hybrid (fusion RRF)
        #[arg(long, default_value = "hybrid", value_parser = parse_mode)]
        mode: SearchMode,
    },
    /// Chat with notes
    Chat {
        message: String,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Manage models (download, list, remove, status)
    Model {
        #[command(subcommand)]
        action: maieutik::model::ModelCmd,
    },
}

/// `--limit` doit être un entier >= 1 (clap sort en code 2 sinon).
/// `value_parser!(usize).range(..)` n'existe pas dans clap 4 : parseur dédié.
fn parse_limit(raw: &str) -> Result<usize, String> {
    let n: usize = raw.parse().map_err(|e| format!("{e}"))?;
    if n == 0 {
        Err("doit être supérieur ou égal à 1".to_string())
    } else {
        Ok(n)
    }
}

/// `--mode` accepte semantic/dense, lexical/bm25/keyword et hybrid.
fn parse_mode(raw: &str) -> Result<SearchMode, String> {
    raw.parse()
}

/// Journaux sur stderr, couleurs seulement sur un terminal, bruit ORT filtré.
/// `with_log_level` d'ort est sans effet avec la feature `tracing` : le filtre
/// se pose ici, dans le subscriber.
fn init_logging(debug: bool) -> Result<()> {
    let default_filter = if debug {
        "debug,ort=warn"
    } else {
        "info,ort=warn"
    };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));

    #[cfg(feature = "otel")]
    {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;

        let provider = maieutik::telemetry::init_provider()?;
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .with_target(false)
            .compact();

        match provider.as_ref() {
            Some(provider) => {
                use opentelemetry::trace::TracerProvider as _;
                let otel_layer =
                    tracing_opentelemetry::layer().with_tracer(provider.tracer("maieutik"));
                tracing_subscriber::registry()
                    .with(filter)
                    .with(fmt_layer)
                    .with(otel_layer)
                    .try_init()
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
            }
            None => {
                tracing_subscriber::registry()
                    .with(filter)
                    .with(fmt_layer)
                    .try_init()
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
            }
        }
        // Le provider doit survivre au-delà de cette fonction : on le fuit
        // volontairement jusqu'à la fin du processus (le runtime s'arrête avec).
        if let Some(provider) = provider {
            std::mem::forget(provider);
        }
        Ok(())
    }

    #[cfg(not(feature = "otel"))]
    {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .with_target(false)
            .compact()
            .try_init()
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

/// Construit le prompt envoyé au générateur.
///
/// Sans `--file`, le message est utilisé tel quel. Avec `--file`, le contenu
/// du fichier est inséré comme contexte et le message devient la consigne :
/// un fichier illisible est une erreur, jamais un contexte vide silencieux.
fn build_chat_prompt(message: &str, file: Option<&std::path::Path>) -> Result<String> {
    let Some(path) = file else {
        return Ok(message.to_string());
    };

    let context = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Lecture de {} impossible : {e}", path.display()))?;

    Ok(format!(
        "Contexte (fichier {path}):\n\
         ---\n\
         {context}\n\
         ---\n\n\
         {message}",
        path = path.display()
    ))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.debug)?;
    let code = run(cli).await?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

async fn run(cli: Cli) -> Result<i32> {
    // `--watch` est un mode : il ne se combine ni avec une sous-commande ni
    // avec le serveur MCP. Refus explicite avant toute initialisation.
    if cli.watch && (cli.command.is_some() || cli.mcp_stdio) {
        eprintln!("--watch ne se combine pas avec une sous-commande ni avec --mcp-stdio.");
        return Ok(EXIT_USAGE);
    }

    // `--mcp-stdio` est un mode : il ne se combine pas avec une sous-commande.
    if cli.mcp_stdio && cli.command.is_some() {
        eprintln!("--mcp-stdio ne se combine pas avec une sous-commande.");
        return Ok(EXIT_USAGE);
    }

    #[cfg(feature = "mcp-http")]
    {
        if cli.mcp_http.is_some() && (cli.watch || cli.command.is_some() || cli.mcp_stdio) {
            eprintln!(
                "--mcp-http ne se combine pas avec --watch, --mcp-stdio ni une sous-commande."
            );
            return Ok(EXIT_USAGE);
        }
    }

    // Verrou d'instance unique. `SingleInstance::new` réussit même quand le
    // verrou est déjà détenu par un autre processus : seul `is_single()` dit
    // si ce processus est le propriétaire. Le verrou doit rester vivant
    // jusqu'à la fin de `run`, sinon il est libéré immédiatement.
    let instance = instance_name();
    let _lock = match single_instance::SingleInstance::new(&instance) {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("Verrou d'instance indisponible : {e}");
            return Ok(EXIT_UNAVAILABLE);
        }
    };
    if !_lock.is_single() {
        eprintln!("Une autre instance de Maieutik est déjà en cours d'exécution.");
        return Ok(EXIT_UNAVAILABLE);
    }

    // Load settings
    let mut state = match AppState::new().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Environnement indisponible : {e:#}");
            return Ok(EXIT_UNAVAILABLE);
        }
    };
    info!("Maieutik starting...");

    // `Folders` est vérifié AVANT l'initialisation du modèle (coûteuse).
    if matches!(cli.command, Some(Commands::Index { .. }))
        && state.config.settings.read().await.folders.is_empty()
    {
        eprintln!("Aucun dossier à indexer : renseigne `Folders` dans config.json.");
        return Ok(EXIT_UNAVAILABLE);
    }

    // Initialize embedder (ONNX model + matching XLM-RoBERTa tokenizer)
    let model_path = config::store::embedder_model_path()?;
    let tokenizer_path = config::store::embedder_tokenizer_path()?;
    if model_path.exists() && tokenizer_path.exists() {
        if let Err(e) = state
            .initialize_indexer(model_path.clone(), tokenizer_path.clone())
            .await
        {
            warn!("Failed to initialize vector index: {}", e);
        }
    } else {
        info!(
            "Embedding model/tokenizer not found ({} / {})",
            model_path.display(),
            tokenizer_path.display()
        );
    }

    // Mode service explicite : le watcher tourne au premier plan, piloté par
    // le signal d'arrêt (voir `run_watcher_with_shutdown`).
    let state_arc = Arc::new(state);

    // Serveur MCP over HTTP (Streamable HTTP + SSE) : mode service.
    #[cfg(feature = "mcp-http")]
    if let Some(addr) = cli.mcp_http.clone() {
        let server = Arc::new(maieutik::mcp::McpServer::with_state(state_arc.clone()));
        if let Err(e) = server.run_http(&addr).await {
            eprintln!("Erreur serveur MCP HTTP: {e}");
            return Ok(EXIT_UNAVAILABLE);
        }
        return Ok(0);
    }

    // Serveur MCP sur stdio : mode service, avec l'index applicatif branché
    // (recherche dense, lexicale et hybride). Ne retourne que si stdin se ferme.
    if cli.mcp_stdio {
        let server = Arc::new(maieutik::mcp::McpServer::with_state(state_arc.clone()));
        if let Err(e) = server.run_stdio().await {
            eprintln!("Erreur serveur MCP: {e}");
            return Ok(EXIT_UNAVAILABLE);
        }
        return Ok(0);
    }

    if cli.watch {
        return watch_mode(state_arc).await;
    }

    // Start file watcher in background
    let watcher_state = state_arc.clone();
    tokio::spawn(async move {
        if let Err(e) = run_watcher(watcher_state).await {
            tracing::error!("Watcher error: {}", e);
        }
    });

    // Handle CLI commands
    if let Some(cmd) = cli.command {
        return handle_command(cmd, state_arc).await;
    }

    // Default: start UI (headless build logs a warning and exits)
    maieutik::ui::run_ui(state_arc).await?;

    Ok(0)
}

fn index_unavailable() -> i32 {
    eprintln!(
        "Index indisponible : modèle d'embedding introuvable ou illisible (voir les journaux)."
    );
    EXIT_UNAVAILABLE
}

/// Mode service (`maieutik --watch`) : garde le processus vivant, réindexe à
/// chaque changement et sort en 0 sur SIGINT/SIGTERM après avoir vidé les
/// événements en attente — c'est le seul appelant de
/// `run_watcher_with_shutdown` dans le binaire.
///
/// Refus avant démarrage quand le service n'aurait rien à faire : sans
/// dossier, ou sans index (impossible de réindexer sans modèle).
async fn watch_mode(state: Arc<AppState>) -> Result<i32> {
    let folders = state.config.settings.read().await.folders.clone();
    if folders.is_empty() {
        eprintln!("Aucun dossier à surveiller : renseigne `Folders` dans config.json.");
        return Ok(EXIT_UNAVAILABLE);
    }
    if state.vector_index.is_none() {
        return Ok(index_unavailable());
    }

    // Réconciliation de démarrage : les fichiers disparus pendant que le
    // service était arrêté sont purgés avant de commencer à surveiller.
    if let Some(idx) = &state.vector_index {
        let settings = state.config.settings.read().await.clone();
        match maieutik::core::scan::reconcile_startup(idx, &settings).await {
            Ok(report) => {
                for path in &report.kept_unreadable {
                    warn!("Réconciliation : métadonnées illisibles, entrée conservée : {path}");
                }
                for path in &report.kept_unverified {
                    warn!(
                        "Réconciliation : empreinte inconnue, entrée conservée : {path} \
                         (réindexée au prochain 'maieutik index')"
                    );
                }
                for (path, err) in &report.failed {
                    warn!("Réconciliation : purge impossible {path} : {err}");
                }
                if !report.removed.is_empty() {
                    info!(
                        "Réconciliation : {} fichier(s) disparu(s) purgé(s) de l'index.",
                        report.removed.len()
                    );
                }
                if !report.reindexed.is_empty() {
                    info!(
                        "Réconciliation : {} fichier(s) modifié(s) pendant l'arrêt réindexé(s).",
                        report.reindexed.len()
                    );
                }
            }
            // Une réconciliation ratée est signalée mais n'empêche pas de
            // surveiller : c'est une amélioration, pas un prérequis.
            Err(e) => warn!("Réconciliation impossible : {e:#}"),
        }
    }

    info!(
        "Surveillance de {} dossier(s) ; SIGINT ou SIGTERM pour arrêter.",
        folders.len()
    );
    run_watcher_with_shutdown(state, shutdown_signal()).await?;
    info!("Arrêt propre terminé.");

    Ok(0)
}

/// Attend SIGINT ou SIGTERM. Si aucun gestionnaire ne peut être installé, le
/// futur ne se résout jamais : le signal garde son effet par défaut au lieu
/// de devenir un no-op silencieux.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};

        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = term.recv() => info!("SIGTERM reçu, arrêt propre"),
                    res = tokio::signal::ctrl_c() => match res {
                        Ok(()) => info!("SIGINT reçu, arrêt propre"),
                        Err(e) => {
                            warn!("SIGINT indisponible : {e}");
                            std::future::pending::<()>().await;
                        }
                    },
                }
            }
            Err(e) => {
                warn!("SIGTERM indisponible : {e}");
                match tokio::signal::ctrl_c().await {
                    Ok(()) => info!("SIGINT reçu, arrêt propre"),
                    Err(e) => {
                        warn!("SIGINT indisponible : {e}");
                        std::future::pending::<()>().await;
                    }
                }
            }
        }
    }

    #[cfg(not(unix))]
    {
        match tokio::signal::ctrl_c().await {
            Ok(()) => info!("SIGINT reçu, arrêt propre"),
            Err(e) => {
                warn!("SIGINT indisponible : {e}");
                std::future::pending::<()>().await;
            }
        }
    }
}

async fn handle_command(cmd: Commands, _state: Arc<AppState>) -> Result<i32> {
    match cmd {
        Commands::Index { force } => {
            let Some(idx) = &_state.vector_index else {
                return Ok(index_unavailable());
            };
            let settings = _state.config.settings.read().await.clone();
            let needs_reindex = idx.needs_reindex()?;
            info!(
                "Indexing... (force={}, needs_reindex={})",
                force, needs_reindex
            );
            let report =
                maieutik::core::scan::index_all(idx, &settings, force || needs_reindex).await?;
            if report.exit_code() == 0 {
                idx.clear_needs_reindex()?;
            }
            for (path, msg) in &report.failed {
                eprintln!("échec : {} : {}", path.display(), msg);
            }
            for path in &report.no_text {
                eprintln!("sans texte : {}", path.display());
            }
            if report.is_empty_corpus() {
                eprintln!("Aucun fichier à indexer dans les dossiers configurés (extension ou taille hors limites).");
            }
            println!(
                "{} indexé(s), {} sans texte, {} échec(s)",
                report.indexed,
                report.no_text.len(),
                report.failed.len()
            );
            Ok(report.exit_code())
        }
        Commands::Search { query, limit, mode } => {
            let Some(idx) = &_state.vector_index else {
                return Ok(index_unavailable());
            };
            let results = idx.search_mode(&query, limit, mode).await?;
            for hit in results {
                println!(
                    "{:.3} | {} | {}",
                    hit.score,
                    hit.file_path,
                    hit.text.chars().take(100).collect::<String>()
                );
            }
            Ok(0)
        }
        Commands::Chat { message, file } => {
            // Détecter le mode LLM (Ollama vs local)
            let model_config = std::env::var("MAIEUTIK_LLM_MODEL").unwrap_or_default();

            if !model_config.starts_with("ollama://") {
                // Aucun générateur configuré : ne jamais faire croire à une
                // réponse. Le contrat documenté réserve le code 3 à `chat`.
                eprintln!(
                    "chat : aucun générateur configuré. \
                     Définissez MAIEUTIK_LLM_MODEL=\"ollama://<modèle>\"."
                );
                return Ok(EXIT_NOT_IMPLEMENTED);
            }

            let prompt = build_chat_prompt(&message, file.as_deref())?;

            let model_name = model_config
                .strip_prefix("ollama://")
                .unwrap_or("qwen2.5:7b");
            let client =
                maieutik::llm::ollama::OllamaClient::new("http://localhost:11434", model_name)
                    .map_err(|e| {
                        eprintln!("Erreur client Ollama: {}", e);
                        anyhow::anyhow!("Échec de connexion à Ollama")
                    })?;

            match client
                .chat(vec![maieutik::llm::ollama::ChatMessage {
                    role: "user".to_string(),
                    content: prompt,
                }])
                .await
            {
                Ok(response) => {
                    println!("{}", response);
                    Ok(0)
                }
                Err(e) => {
                    eprintln!("Erreur de génération Ollama: {}", e);
                    Ok(1)
                }
            }
        }
        Commands::Model { action } => {
            let data_dir = config::store::data_dir()?;
            let manager = ModelManager::new(&data_dir)?;
            run_model_cmd(manager, action).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn prompt_without_file_is_the_message() {
        let prompt = build_chat_prompt("Résume ceci", None).expect("test");
        assert_eq!(prompt, "Résume ceci");
    }

    #[test]
    fn prompt_with_file_embeds_the_context() {
        let mut tmp = tempfile::NamedTempFile::new().expect("test");
        write!(tmp, "contenu du document").expect("test");

        let prompt = build_chat_prompt("Résume ceci", Some(tmp.path())).expect("test");

        assert!(prompt.contains("contenu du document"), "{prompt}");
        assert!(prompt.contains("Résume ceci"), "{prompt}");
        assert!(
            prompt.find("contenu du document") < prompt.find("Résume ceci"),
            "le contexte doit précéder la consigne : {prompt}"
        );
    }

    #[test]
    fn unreadable_file_is_an_error_not_an_empty_context() {
        let missing = std::path::Path::new("/nonexistent/maieutik/notes.md");
        let err = build_chat_prompt("Résume ceci", Some(missing)).unwrap_err();
        assert!(err.to_string().contains("notes.md"), "{err}");
    }
}
