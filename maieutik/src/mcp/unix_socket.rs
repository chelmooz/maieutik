//! Transport MCP sur socket Unix (Linux uniquement).
//!
//! Regroupe le serveur `UnixListener`, la préparation fail-closed du chemin de
//! socket et le cadrage length-prefixed des trames JSON. Les types de protocole
//! (`RpcRequest`, `RpcResponse`, `MAX_REQUEST_SIZE`) vivent dans `super::protocol`
//! afin de rester disponibles pour stdio, HTTP et les tests sur toutes les
//! plateformes.

use super::protocol::{RpcRequest, RpcResponse, MAX_REQUEST_SIZE};
use super::McpServer;
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;
use tracing::{info, warn};

impl McpServer {
    /// Start server over Unix domain socket (Linux)
    pub async fn run_unix_socket(self: Arc<Self>, socket_path: &str) -> Result<()> {
        info!("Starting MCP server on Unix socket: {}", socket_path);
        // Un reliquat de socket d'une instance précédente peut être retiré ;
        // tout autre fichier existant est une erreur, jamais une suppression.
        let path = Path::new(socket_path);
        framed::ensure_socket_parent(path)?;
        prepare_socket_path(path)?;

        let listener = tokio::net::UnixListener::bind(socket_path)?;
        info!("MCP server listening on Unix socket: {}", socket_path);

        loop {
            let (stream, _) = listener.accept().await?;
            let server = self.clone();
            tokio::spawn(async move {
                if let Err(e) = server.handle_unix_connection(stream).await {
                    warn!("Unix socket connection error: {}", e);
                }
            });
        }
    }

    async fn handle_unix_connection(
        self: Arc<Self>,
        mut stream: tokio::net::UnixStream,
    ) -> Result<()> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        loop {
            // Read length prefix (4 bytes LE)
            let mut len_bytes = [0u8; 4];
            if stream.read_exact(&mut len_bytes).await.is_err() {
                break; // Connection closed
            }
            let len = u32::from_le_bytes(len_bytes) as usize;
            if len > MAX_REQUEST_SIZE {
                return Err(anyhow::anyhow!("Request too large: {} bytes", len));
            }

            // Read JSON payload
            let mut buf = vec![0u8; len];
            stream.read_exact(&mut buf).await?;
            let request: RpcRequest = serde_json::from_slice(&buf)?;

            // Dispatch request
            let response = self.dispatch(request).await;

            // Write response
            let bytes = serde_json::to_vec(&response)?;
            let len_bytes = (bytes.len() as u32).to_le_bytes();
            stream.write_all(&len_bytes).await?;
            stream.write_all(&bytes).await?;
            stream.flush().await?;
        }
        Ok(())
    }
}

/// Prépare le chemin d'un socket Unix avant bind. Fail-closed : seule une
/// entrée qui est elle-même un socket (reliquat d'une instance précédente)
/// peut être retirée ; tout autre fichier existant est une erreur, jamais une
/// suppression aveugle. Une entrée absente est normale.
pub fn prepare_socket_path(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            use std::os::unix::fs::FileTypeExt;
            if meta.file_type().is_socket() {
                match std::os::unix::net::UnixStream::connect(path) {
                    Ok(_) => anyhow::bail!("socket already in use: {}", path.display()),
                    Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
                        std::fs::remove_file(path)?;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        return Ok(());
                    }
                    Err(error) => {
                        return Err(error).with_context(|| {
                            format!("checking existing socket {}", path.display())
                        });
                    }
                }
                return Ok(());
            }
            Err(anyhow::anyhow!(
                "le chemin du socket existe et n'est pas un socket : {}",
                path.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Length-prefixed JSON framing for the local socket protocol.
pub mod framed {
    use anyhow::{Context, Result};
    use std::os::unix::fs::PermissionsExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::UnixStream;

    pub use super::super::protocol::{RpcRequest, RpcResponse, MAX_REQUEST_SIZE};

    /// Résout un répertoire privé : runtime en priorité, cache sinon.
    pub fn socket_dir_for(
        runtime: Option<std::path::PathBuf>,
        cache: Option<std::path::PathBuf>,
    ) -> Result<std::path::PathBuf> {
        let dir = match runtime {
            Some(runtime) => runtime,
            None => cache
                .map(|cache| cache.join("maieutik"))
                .ok_or_else(|| anyhow::anyhow!("no user runtime or cache directory available"))?,
        };
        validate_socket_dir(&dir)?;
        Ok(dir)
    }

    /// Répertoire hôte du socket, créé en privé si absent.
    pub fn ensure_socket_dir() -> Result<std::path::PathBuf> {
        let dir = socket_dir()?;
        create_private_socket_dir(&dir)?;
        Ok(dir)
    }

    pub fn ensure_socket_parent(socket_path: &std::path::Path) -> Result<()> {
        let dir = socket_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        let dir = socket_dir_for(Some(dir.to_path_buf()), None)?;
        create_private_socket_dir(&dir)
    }

    fn create_private_socket_dir(dir: &std::path::Path) -> Result<()> {
        validate_socket_dir(dir)?;
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        Ok(())
    }

    fn validate_socket_dir(dir: &std::path::Path) -> Result<()> {
        let mut current = Some(dir);
        let mut found_existing_ancestor = false;
        while let Some(path) = current {
            match std::fs::metadata(path) {
                Ok(metadata) => {
                    found_existing_ancestor = true;
                    if !metadata.is_dir() {
                        anyhow::bail!(
                            "socket directory component is not a directory: {}",
                            path.display()
                        );
                    }
                    if metadata.permissions().mode() & 0o002 != 0 {
                        anyhow::bail!(
                            "socket directory has a world-writable component: {}",
                            path.display()
                        );
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("checking socket directory {}", path.display()));
                }
            }
            current = path.parent();
        }
        if !found_existing_ancestor {
            anyhow::bail!("socket directory has no existing parent: {}", dir.display());
        }
        Ok(())
    }

    fn socket_dir() -> Result<std::path::PathBuf> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
        socket_dir_for(runtime, dirs::cache_dir())
    }

    pub fn socket_path_for(
        socket_override: Option<std::path::PathBuf>,
        runtime: Option<std::path::PathBuf>,
        cache: Option<std::path::PathBuf>,
    ) -> Result<std::path::PathBuf> {
        if let Some(path) = socket_override {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."));
            socket_dir_for(Some(parent.to_path_buf()), None)?;
            return Ok(path);
        }
        Ok(socket_dir_for(runtime, cache)?.join("maieutik_mcp.sock"))
    }

    pub fn socket_path() -> Result<std::path::PathBuf> {
        socket_path_for(
            std::env::var_os("MAIEUTIK_MCP_SOCKET").map(std::path::PathBuf::from),
            std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from),
            dirs::cache_dir(),
        )
    }

    pub async fn connect() -> Result<UnixStream> {
        UnixStream::connect(socket_path()?)
            .await
            .map_err(Into::into)
    }

    pub async fn read_request(stream: &mut UnixStream) -> Result<Option<RpcRequest>> {
        let mut len_bytes = [0u8; 4];
        if stream.read_exact(&mut len_bytes).await.is_err() {
            return Ok(None);
        }
        let len = u32::from_le_bytes(len_bytes) as usize;
        if len > MAX_REQUEST_SIZE {
            return Err(anyhow::anyhow!("Request too large: {} bytes", len));
        }
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).await?;
        let req: RpcRequest = serde_json::from_slice(&buf)?;
        Ok(Some(req))
    }

    pub async fn write_response(stream: &mut UnixStream, resp: &RpcResponse) -> Result<()> {
        let bytes = serde_json::to_vec(resp)?;
        let len = (bytes.len() as u32).to_le_bytes();
        stream.write_all(&len).await?;
        stream.write_all(&bytes).await?;
        stream.flush().await?;
        Ok(())
    }

    pub async fn write_request(stream: &mut UnixStream, req: &RpcRequest) -> Result<()> {
        let bytes = serde_json::to_vec(req)?;
        let len = (bytes.len() as u32).to_le_bytes();
        stream.write_all(&len).await?;
        stream.write_all(&bytes).await?;
        stream.flush().await?;
        Ok(())
    }

    pub async fn read_response(stream: &mut UnixStream) -> Result<Option<RpcResponse>> {
        let mut len_bytes = [0u8; 4];
        if stream.read_exact(&mut len_bytes).await.is_err() {
            return Ok(None);
        }
        let len = u32::from_le_bytes(len_bytes) as usize;
        if len > MAX_REQUEST_SIZE {
            return Err(anyhow::anyhow!("Response too large: {} bytes", len));
        }
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).await?;
        let resp: RpcResponse = serde_json::from_slice(&buf)?;
        Ok(Some(resp))
    }

    /// Send a request to the local MCP bridge and read the framed response.
    pub async fn send_request(request: RpcRequest) -> Result<RpcResponse> {
        let mut stream = connect().await?;
        write_request(&mut stream, &request).await?;
        read_response(&mut stream)
            .await?
            .ok_or_else(|| anyhow::anyhow!("MCP server closed the connection without a response"))
    }
}

#[cfg(test)]
mod tests {
    use super::framed;
    use super::prepare_socket_path;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    static SOCKET_ENV_LOCK: Mutex<()> = Mutex::new(());

    fn project_tempdir() -> tempfile::TempDir {
        tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("test")
    }

    #[test]
    fn socket_dir_requires_a_user_directory() {
        assert!(framed::socket_dir_for(None, None).is_err());
    }

    #[test]
    fn socket_dir_rejects_world_writable_parent_without_chmod() {
        let dir = project_tempdir();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o777)).expect("test");

        let result = framed::socket_dir_for(None, Some(dir.path().to_path_buf()));

        assert!(result.is_err(), "world-writable parents must be rejected");
        let mode = std::fs::metadata(dir.path())
            .expect("test")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o777, "the unsafe parent must not be chmod-ed");
    }

    #[test]
    fn socket_path_is_stable_and_has_no_process_id() {
        let dir = project_tempdir();
        let first =
            framed::socket_path_for(None, Some(dir.path().to_path_buf()), None).expect("test");
        let second =
            framed::socket_path_for(None, Some(dir.path().to_path_buf()), None).expect("test");

        assert_eq!(first, second);
        assert_eq!(first.file_name().expect("test"), "maieutik_mcp.sock");
    }

    #[test]
    fn socket_path_uses_environment_override() {
        let _guard = SOCKET_ENV_LOCK.lock().expect("test");
        let dir = project_tempdir();
        let override_path = dir.path().join("custom.sock");
        let previous = std::env::var_os("MAIEUTIK_MCP_SOCKET");
        std::env::set_var("MAIEUTIK_MCP_SOCKET", &override_path);

        let result = framed::socket_path();

        match previous {
            Some(value) => std::env::set_var("MAIEUTIK_MCP_SOCKET", value),
            None => std::env::remove_var("MAIEUTIK_MCP_SOCKET"),
        }

        assert_eq!(result.expect("test"), override_path);
    }

    #[test]
    fn prepare_accepts_a_missing_path() {
        let dir = tempfile::tempdir().expect("test");
        let missing = dir.path().join("absent.sock");
        prepare_socket_path(&missing).expect("test");
    }

    #[test]
    fn prepare_refuses_and_keeps_a_regular_file() {
        let dir = tempfile::tempdir().expect("test");
        let file = dir.path().join("pas-un-socket.sock");
        std::fs::write(&file, "contenu à préserver").expect("test");

        let err = prepare_socket_path(&file).expect_err("un fichier ordinaire doit être refusé");
        assert!(
            err.to_string().contains("n'est pas un socket"),
            "message : {err:#}"
        );
        assert_eq!(
            std::fs::read_to_string(&file).expect("test"),
            "contenu à préserver",
            "le fichier ne doit pas être supprimé"
        );
    }

    #[test]
    fn prepare_removes_a_stale_socket() {
        let dir = tempfile::tempdir().expect("test");
        let stale = dir.path().join("reliquat.sock");
        // Un bind Unix crée l'entrée socket ; le drop du listener la laisse
        // en place (reliquat d'une instance précédente).
        let listener = std::os::unix::net::UnixListener::bind(&stale).expect("test");
        drop(listener);
        assert!(stale.exists());

        prepare_socket_path(&stale).expect("test");
        assert!(!stale.exists(), "le socket mort doit être retiré");
    }

    #[test]
    fn prepare_refuses_to_unlink_a_live_socket() {
        let dir = project_tempdir();
        let active = dir.path().join("actif.sock");
        let listener = std::os::unix::net::UnixListener::bind(&active).expect("test");

        let err = prepare_socket_path(&active).expect_err("un socket actif doit être préservé");

        assert!(err.to_string().contains("already in use"), "{err:#}");
        assert!(active.exists(), "le socket actif ne doit pas être supprimé");
        drop(listener);
    }

    #[test]
    fn socket_path_is_never_in_shared_tmp() {
        let _guard = SOCKET_ENV_LOCK.lock().expect("test");
        let path = framed::socket_path().expect("test");
        assert!(
            !path.starts_with("/tmp"),
            "le socket ne doit plus vivre sous /tmp : {}",
            path.display()
        );
        assert!(
            path.to_string_lossy().contains("maieutik"),
            "chemin hors projet : {}",
            path.display()
        );
    }
}
