# Journal du chantier — faits et sorties brutes

Dépôt public : aucun chemin local, secret, modèle, base ni document personnel n'est consigné ici.
Les chemins absolus de la machine de travail sont remplacés par `<racine>`, `<copie>`, `<bundle>`, `<llvm>`.

## M0.1 — Inventaire (lecture seule)

Commandes :

```powershell
git remote -v
git log -1
git status --ignored
git stash list
git branch -a
Get-ChildItem -Force
# versions de cargo, clang, cmake, jq
```

Sorties brutes (extraits utiles) :

```text
origin	https://github.com/chelmooz/maieutik.git (fetch)
origin	https://github.com/chelmooz/maieutik.git (push)
EXIT=0
```

```text
commit 20c4e59ef5717a5892e94196173c7f68e3dd1db4
Author: chelmooz <chelmooz@users.noreply.github.com>
Date:   Sun Nov 8 13:17:18 2026 +0100

    feat(mcp): transport MCP over HTTP + OpenTelemetry + image distroless
EXIT=0
```

```text
On branch main
Your branch is up to date with 'origin/main'.

nothing to commit, working tree clean
EXIT=0
# git stash list : vide, EXIT=0
* main
  remotes/origin/HEAD -> origin/main
  remotes/origin/main
EXIT=0
```

```text
cargo : cargo 1.100.1 (3acc79c0c 2026-11-05)
clang : INTROUVABLE
cmake : INTROUVABLE
jq : INTROUVABLE
```

Point d'arrêt M0.1 non déclenché : clone avec `origin`, `main` à jour, arbre propre, aucun stash.

## M0.2 — Sauvegarde

```powershell
Copy-Item -Recurse -Force . <copie>
git bundle create <bundle> --all
git bundle verify <bundle>
Test-Path <copie>\Cargo.toml
Test-Path <copie>\.git
```

Sortie brute :

```text
BUNDLE_CREATE=0
<bundle> is okay
The bundle contains these 6 refs:
20c4e59ef5717a5892e94196173c7f68e3dd1db4 refs/heads/main
20c4e59ef5717a5892e94196173c7f68e3dd1db4 refs/remotes/origin/HEAD
20c4e59ef5717a5892e94196173c7f68e3dd1db4 refs/remotes/origin/main
382fad1291b55601a604492c750806e7d17bbe2c refs/tags/archive/doc-readme-v1
b89fa2a2b83c8a4b02b0460361eb1ac0072819ef refs/tags/v0.2.0-p3-complete
20c4e59ef5717a5892e94196173c7f68e3dd1db4 HEAD
The bundle records a complete history.
The bundle uses this hash algorithm: sha1
BUNDLE_VERIFY=0
BACKUP_CARGO_TOML=True
BACKUP_DOT_GIT=True
```

La copie ayant ensuite disparu de l'espace de travail, elle a été recréée et revérifiée au début de GO NETTOYAGE avec le même résultat.

## M0.2b — Diagnostic outillage et `cargo check` (remplacé)

Versions relevées :

```text
cmake : cmake version 4.5.2 / CMake suite maintained and supported by Kitware (kitware.com/cmake).
clang : clang version 23.1.7 (https://github.com/llvm/llvm-project 6532c21545b74e8dbc62183785d397da73e2442e) / Target: x86_64-pc-windows-msvc / Thread model: posix / InstalledDir: <llvm>\bin / Build config: +alloc:rpmalloc
jq : jq-1.8.2
LIBCLANG_PATH=[<llvm>\bin]
```

Commande :

```powershell
cargo check --locked --features cpp-modules --workspace --all-targets
"LASTEXITCODE=$LASTEXITCODE"
```

Sortie brute (erreurs complètes, chemins absolus locaux remplacés par `<...>`) :

```text
   Compiling maieutik v0.1.0 (<racine>/maieutik)
    Checking laya-primitives v0.1.0 (<racine>/laya-primitives)
warning: maieutik@0.1.0: cl : Ligne de commande warning D9002 : option '-std=c++17' inconnue ignorée
warning: maieutik@0.1.0: cl : Ligne de commande warning D9002 : option '-fPIC' inconnue ignorée
warning: maieutik@0.1.0: ToolExecError: command did not execute successfully (status code exit code: 2): "<msvc>\cl.exe" "-nologo" "-MD" "-Z7" "-Brepro" "-W4" "-std=c++17" "-fPIC" "-Fo<target>/out/file_service.o" "-c" "<racine>/maieutik/src/cpp_modules/file_service.cpp"
error: failed to run custom build command for `maieutik v0.1.0 (<racine>/maieutik)`

Caused by:
  process didn't exit successfully: `<target>/out/build_script_build` (exit code: 1)
  --- stdout
  cargo:rerun-if-changed=<racine>/maieutik/src/cpp_modules
  cargo:rerun-if-env-changed=CC_FORCE_DISABLE
  CC_FORCE_DISABLE = None
  cargo:rerun-if-env-changed=CC_PREFER_CLANG_CL_OVER_MSVC
  CC_PREFER_CLANG_CL_OVER_MSVC = None
  cargo:rerun-if-env-changed=VCINSTALLDIR
  VCINSTALLDIR = None
  cargo:rerun-if-env-changed=VSTEL_MSBuildProjectFullPath
  VSTEL_MSBuildProjectFullPath = None
  cargo:rerun-if-env-changed=VCToolsVersion
  VCToolsVersion = None
  cargo:rerun-if-env-changed=VSCMD_ARG_VCVARS_SPECTRE
  VSCMD_ARG_VCVARS_SPECTRE = None
  cargo:rerun-if-env-changed=WindowsSdkDir
  WindowsSdkDir = None
  cargo:rerun-if-env-changed=WindowsSDKVersion
  WindowsSDKVersion = None
  cargo:rerun-if-env-changed=LIB
  LIB = None
  PATH = Some(<chemins systeme>)
  cargo:rerun-if-env-changed=INCLUDE
  INCLUDE = None
  VCToolsVersion = None
  VSCMD_ARG_VCVARS_SPECTRE = None
  WindowsSdkDir = None
  WindowsSDKVersion = None
  LIB = None
  PATH = Some(<chemins systeme>)
  INCLUDE = None
  cargo:rerun-if-env-changed=CXX_x86_64-pc-windows-msvc
  CXX_x86_64-pc-windows-msvc = None
  cargo:rerun-if-env-changed=CXX_x86_64_pc_windows_msvc
  CXX_x86_64_pc_windows_msvc = None
  cargo:rerun-if-env-changed=HOST_CXX
  HOST_CXX = None
  cargo:rerun-if-env-changed=CXX
  CXX = None
  cargo:rerun-if-env-changed=EXTERNAL_INCLUDE
  cargo:rerun-if-env-changed=CL
  cargo:rerun-if-env-changed=_CL_
  cargo:rerun-if-env-changed=LIBPATH
  cargo:rerun-if-env-changed=CRATE_CC_NO_DEFAULTS
  CRATE_CC_NO_DEFAULTS = None
  cargo:rerun-if-env-changed=CXXFLAGS
  CXXFLAGS = None
  cargo:rerun-if-env-changed=HOST_CXXFLAGS
  HOST_CXXFLAGS = None
  cargo:rerun-if-env-changed=CXXFLAGS_x86_64_pc_windows_msvc
  CXXFLAGS_x86_64_pc_windows_msvc = None
  cargo:rerun-if-env-changed=CXXFLAGS_x86_64-pc-windows-msvc
  CXXFLAGS_x86_64-pc-windows-msvc = None
  cargo:rerun-if-env-changed=CC_ENABLE_DEBUG_OUTPUT
  file_service.cpp
  wiki_links.cpp
  cargo:warning=cl : Ligne de commande warning D9002 : option '-std=c++17' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-fPIC' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-std=c++17' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-fPIC' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-std=c++17' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-fPIC' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-std=c++17' inconnue ignorée
  cargo:warning=cl : Ligne de commande warning D9002 : option '-fPIC' inconnue ignorée
  <msvc>\include\filesystem(12): warning STL4038: The contents of <filesystem> are available only with C++17 or later.
  <racine>/maieutik/src/cpp_modules/markdown_tables.cpp(30): warning C4996: 'strcpy': This function or variable may be unsafe. Consider using strcpy_s instead. To disable deprecation, use _CRT_SECURE_NO_WARNINGS. See online help for details.
  <racine>/maieutik/src/cpp_modules/file_service.cpp(8): error C2039: 'filesystem' n'est pas membre de 'std'
  <msvc>\include\mutex(29): note: voir la déclaration de 'std'
  <racine>/maieutik/src/cpp_modules/file_service.cpp(8): error C2878: 'filesystem' : espace de noms ou nom de classe inexistant
  <racine>/maieutik/src/cpp_modules/file_service.cpp(17): error C2653: 'fs' : n'est pas un nom de classe ni d'espace de noms
  <racine>/maieutik/src/cpp_modules/file_service.cpp(17): error C2146: erreur de syntaxe : absence de ';' avant l'identificateur 'folder'
  <racine>/maieutik/src/cpp_modules/file_service.cpp(17): error C3861: 'folder' : identificateur introuvable
  <racine>/maieutik/src/cpp_modules/file_service.cpp(18): error C2653: 'fs' : n'est pas un nom de classe ni d'espace de noms
  <racine>/maieutik/src/cpp_modules/file_service.cpp(18): error C2065: 'folder' : identificateur non déclaré
  <racine>/maieutik/src/cpp_modules/file_service.cpp(18): error C3861: 'exists' : identificateur introuvable
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C2653: 'fs' : n'est pas un nom de classe ni d'espace de noms
  <msvc>\include\__msvc_ostream.hpp(777): warning C4530: Gestionnaire d'exceptions C++ utilisé, mais les sémantiques de déroulement n'ont pas été activées. Spécifiez /EHsc
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C2530: 'e' : les références doivent être initialisées
  <msvc>\include\__msvc_ostream.hpp(777): note: le contexte d’instanciation du modèle (le plus ancien) est
  <racine>/maieutik/src/cpp_modules/markdown_tables.cpp(30): note: voir la référence à l'instanciation de la fonction modèle « std::basic_ostream<char,std::char_traits<char>> &std::operator <<<std::char_traits<char>>(std::basic_ostream<char,std::char_traits<char>> &,const char *) » ou la spécialisation en cours de compilation
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C3531: 'e' : un symbole dont le type contient 'auto' doit avoir un initialiseur
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C2143: erreur de syntaxe : absence de ';' avant ':'
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C2065: 'folder' : identificateur non déclaré
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C3861: 'directory_iterator' : identificateur introuvable
  <racine>/maieutik/src/cpp_modules/file_service.cpp(20): error C2143: erreur de syntaxe : absence de ';' avant ')'
  <racine>/maieutik/src/cpp_modules/file_service.cpp(39): warning C4996: 'strcpy': This function or variable may be unsafe. Consider using strcpy_s instead. To disable deprecation, use _CRT_SECURE_NO_WARNINGS. See online help for details.
  cargo:warning=ToolExecError: command did not execute successfully (status code exit code: 2): "<msvc>\cl.exe" ... "-c" "<racine>/maieutik/src/cpp_modules/file_service.cpp"
  <racine>/maieutik/src/cpp_modules/wiki_links.cpp(23): warning C4996: 'strcpy': This function or variable may be unsafe. Consider using strcpy_s instead. To disable deprecation, use _CRT_SECURE_NO_WARNINGS. See online help for details.

  --- stderr


  error occurred in cc-rs: command did not execute successfully (status code exit code: 2): "<msvc>\cl.exe" ... "-c" "<racine>/maieutik/src/cpp_modules/file_service.cpp"


warning: build failed, waiting for other jobs to finish...
warning: unused dependency `anyhow` --> laya-primitives\Cargo.toml:10:1
warning: unused dependency `bincode` --> laya-primitives\Cargo.toml:12:1
warning: unused dependency `blake3` --> laya-primitives\Cargo.toml:15:1
warning: unused dependency `chrono` --> laya-primitives\Cargo.toml:14:1
warning: unused dependency `uuid` --> laya-primitives\Cargo.toml:13:1
warning: `laya-primitives` (manifest) generated 5 warnings
LASTEXITCODE=101
```

Aucune correction appliquée. Cause : `build.rs` passe des drapeaux GCC (`-std=c++17`, `-fPIC`) à `cl.exe` MSVC, qui les ignore (`D9002`) ; `<filesystem>` n'est alors pas disponible.

## GO NETTOYAGE (remplace M0.2b, M0.3, M0.5)

Étapes exécutées :

1. M0.2 revérifiée : `BUNDLE_CREATE=0`, `BUNDLE_VERIFY=0`, `BACKUP_CARGO_TOML=True`, `BACKUP_DOT_GIT=True`.
2. `git switch -c chantier` → `SWITCH_EXIT=0`, branche `chantier`.
3. `git rm -r` sur les 34 chemins de la liste fermée → `RM_EXIT=0` (53 fichiers retirés).
4. Retrait des seuls liens et sections pointant vers un fichier supprimé ou inexistant dans `README.md`, `ARCHITECTURE.md`, `maieutik/docs/INSTALLATION.md`, `maieutik/docs/UTILISATION.md`.
5. Copie assainie de `PROMPT_WORKER.md` et `ROADMAP_CHANTIER.md` dans `docs/chantier/`, création de `fait.md`, cases M0.1 à M0.5 cochées.

Gate :

```text
REMAINING=0
MD_FILES=11
BROKEN_LINKS=0
GATE_M0.3=GREEN
```

Audit avant nettoyage des liens :

```text
MD_FILES=9
BROKEN=16
```

## Parking

- Erreur `C2039` (`<filesystem>` / drapeaux GCC sous MSVC) : hors périmètre nettoyage, à arbitrer avant la gate commune M0.6.
- M0.6 Baseline et M0.7 CI verte restent à exécuter.
- Avertissements préexistants `laya-primitives` : 5 dépendances inutilisées.
## M0.6a — build MSVC (`gate(M0.6a): build MSVC`, a9641b5)

Un seul fichier : `maieutik/build.rs`, réécrit en entier.

```text
RED  : cargo check --locked --features cpp-modules --workspace --all-targets
       LASTEXITCODE=101, error C2039: 'filesystem' n'est pas membre de 'std'
       (D9002 : options '-std=c++17' et '-fPIC' inconnues ignorées par cl.exe)
 après réécriture :
       LASTEXITCODE=101, error[E0432]: unresolved import `tokio::net::UnixStream`
       (nouvelle erreur d'une autre nature : code Unix compilé pour Windows)
 artefacts C++ produits : cpp_modules.lib / libcpp_modules.a (3709120 octets)
```

`.std("c++17")` remplace `.flag("-std=c++17")`, `.flag("-fPIC")` et les deux
`println!` de liaison sont supprimés, `unwrap()` → `expect()`, commentaires de
bloc en français. Les quatre fichiers C++ sont inchangés.

## M0.6c — isoler le transport socket Unix (crate `maieutik`)

Refactor sans changement de comportement sous Unix :

- `maieutik/src/mcp/unix_socket.rs` (nouveau, `#[cfg(unix)]`) : `run_unix_socket`,
  `handle_unix_connection`, `prepare_socket_path`, `framed` et leurs 9 tests.
- `maieutik/src/mcp/mod.rs` : module privé `protocol` pour les types partagés
  (`RpcRequest`, `RpcResponse`, `MAX_REQUEST_SIZE`, utilisés aussi par stdio,
  HTTP et les tests de sérialisation), `#[cfg(unix)] pub use unix_socket::{framed, prepare_socket_path};`,
  `#[cfg(not(unix))] pub mod framed` limité aux types partagés, et retrait des
  blocs déplacés.
- Tests d'intégration à socket : `#![cfg(unix)]` sur `mcp_health.rs` (3 tests) et
  `mcp_search.rs` (8 tests) ; `#[cfg(unix)]` sur les seuls imports, helpers et
  `files_scan_index_hybrid_search_and_mcp_are_connected` de `e2e_workflow_test.rs`
  (les 2 autres tests restent actifs sous Windows).

Gate :

```text
cargo check -p maieutik --locked --features cpp-modules --all-targets
    Finished `dev` profile [unoptimized + debuginfo] target(s)
CHECK_EXIT=0
```

Tests (`cargo test -p maieutik --locked --features cpp-modules --no-fail-fast`) :

```text
TARGETS=42 PASSED=349 FAILED=19 IGNORED=3
```

Tests exclus sous Windows (21) :

```text
mcp::unix_socket::tests::socket_dir_requires_a_user_directory
mcp::unix_socket::tests::socket_dir_rejects_world_writable_parent_without_chmod
mcp::unix_socket::tests::socket_path_is_stable_and_has_no_process_id
mcp::unix_socket::tests::socket_path_uses_environment_override
mcp::unix_socket::tests::prepare_accepts_a_missing_path
mcp::unix_socket::tests::prepare_refuses_and_keeps_a_regular_file
mcp::unix_socket::tests::prepare_removes_a_stale_socket
mcp::unix_socket::tests::prepare_refuses_to_unlink_a_live_socket
mcp::unix_socket::tests::socket_path_is_never_in_shared_tmp
mcp_health.rs : health_check_answers_ok_over_the_framed_socket,
                unknown_method_is_still_reported_as_not_implemented,
                connection_interruption_handled_gracefully
mcp_search.rs : hybrid_search_returns_the_matching_note,
                keyword_search_matches_literal_terms,
                semantic_search_still_answers,
                folders_filter_excludes_other_notes,
                min_score_filter_is_applied,
                limit_is_bounded_to_the_index_size,
                missing_index_is_reported_not_silently_empty,
                chat_complete_is_wired_and_answers
e2e_workflow_test.rs : files_scan_index_hybrid_search_and_mcp_are_connected
```

19 tests rouges sans lien avec ce lot (non corrigés) : modèle Ollama absent,
`onnxruntime.dll` 1.17.1 incompatible avec `ort 2.0.0-rc.15` (>= 1.31.x),
fingerprints temporaires et chemins de modèles sous Windows. Les 3 tests
`ignored` sont préexistants dans `embedding_search.rs`.