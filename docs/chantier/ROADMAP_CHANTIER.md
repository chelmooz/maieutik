# ROADMAP CHANTIER — Maieutik

Base lue : `main` `20c4e59` (lecture statique, rien compilé).
Règle : une case à la fois. `⛔` = arrêt, décision du propriétaire.

## M0 — Assainissement

- [x] **M0.1 Inventaire (lecture seule)**
  - Pourquoi : savoir ce que contient le dossier avant d'y toucher.
  - Faire : relever `git remote -v`, `git log -1`, `git status --ignored`, `git stash list`, `git branch -a`, `Get-ChildItem -Force`, versions de `cargo`, `clang`, `cmake`, `jq`.
  - Gate : inventaire dans la conversation. Seul `loop.md` (hors dépôt) est créé ou modifié.
  - ⛔ Travail local non poussé, ou dossier qui n'est pas un clone : STOP.
- [x] **M0.2 Sauvegarde**
  - Pourquoi : rendre le nettoyage réversible.
  - Faire : copie complete hors depot, puis `git bundle create <bundle> --all`.
  - Gate : `git bundle verify <bundle>` et presence de `Cargo.toml` dans la copie
- [x] **M0.3 Supprimer les artefacts suivis par git** ⛔ `GO NETTOYAGE`
  - Pourquoi : retirer ce qui distrait ou induit le worker en erreur.
  - Faire : créer la branche `chantier`, puis `git rm` sur la table A, après avoir prouvé par `grep` que rien ne les référence.
  - Gate :
    ```powershell
    $paths = "maieutik/mcp-search-ULsVhl","cpp_modules","maieutik/cpp_modules","create_rtoc_p0.sh","clean_branches_v2.sh","gates-p1-15.sh","scripts/validate_p0.sh","docs/README_PLACEHOLDER.md","maieutik/.cargo/audit.toml","maieutik-web/src/counter.ts","maieutik-web/src/assets"
    foreach ($p in $paths) { if (Test-Path $p) { throw "RED: $p" } }
    cargo check --locked --features cpp-modules --workspace --all-targets
    if ($LASTEXITCODE -ne 0) { throw "RED: check" }
    Push-Location maieutik-web; npm ci; if ($LASTEXITCODE -eq 0) { npm run build }; $code = $LASTEXITCODE; Pop-Location
    if ($code -ne 0) { throw "RED: web" }
    ```
- [x] **M0.4 Nettoyer le non suivi en local** ⛔ liste à valider
  - Pourquoi : même raison, hors git.
  - Faire : `git clean -ndX` et `git clean -nd` (simulation), proposer la liste. Conserver `models/`, `.env*`, clés.
  - Gate : seuls les chemins approuvés ont disparu.
- [x] **M0.5 Arbitrer la documentation** ⛔ tableau garder / fusionner / archiver
  - Pourquoi : une seule source de vérité.
  - Faire : traiter la table B. Rien n'est supprimé sans ligne approuvée.
  - Gate : aucun lien Markdown local cassé, aucun doublon entre `docs/` et `maieutik/docs/`.
- [ ] **M0.6 Baseline**
  - Pourquoi : distinguer l'existant des régressions.
  - Faire : gate commune + `cargo deny check`, sorties brutes dans `docs/chantier/fait.md`.
  - Gate : sorties consignées. Un échec existant devient une micro-tâche M0.6.x.
- [ ] **M0.7 CI verte**
  - Pourquoi : preuve indépendante du poste local.
  - Faire : vérifier `components: jq` (suspect), lancer la CI sur `chantier`.
  - Gate : tous les jobs verts.

### Table A — suppression proposée

| Chemin | Motif constaté |
|---|---|
| `maieutik/mcp-search-ULsVhl/` | base sled de test, suivie malgré `.gitignore` |
| `cpp_modules/`, `maieutik/cpp_modules/` | `build.rs` compile `maieutik/src/cpp_modules` |
| `create_rtoc_p0.sh`, `scripts/validate_p0.sh`, `clean_branches_v2.sh`, `gates-p1-15.sh` | scripts ponctuels |
| `docs/README_PLACEHOLDER.md` | remplissage |
| `maieutik/.cargo/audit.toml` | copie identique de la racine |
| `maieutik-web/src/counter.ts`, `src/assets/` | restes du gabarit Vite, aucun import trouvé |

### Table B — à arbitrer

| Chemin | Question |
|---|---|
| `docs/{DEPENDENCIES,INSTALLATION,UTILISATION}.md` et `maieutik/docs/` | versions différentes, laquelle est juste ? |
| `clippy-baseline.txt`, `release.sh` | en double identique, quel emplacement ? |
| `docs/{RTOC_P0,COT_P0,RTOC_COT_PRODUCTION}.md`, `docs/guides/` | décrivent-ils le code réel ? |
| `ROADMAP.md`, `README_WEB.md`, `karpathy-wiki-comparison.md`, `diagrams/`, images | encore utiles ? |
| `maieutik/examples/test_*.rs`, `scripts/autoinstall.sh`, `gates-ui.sh` | encore exécutés ? |

## M1 — Sécurité MCP HTTP

- [ ] **M1.1** Refuser une écoute non loopback sans jeton. Pourquoi : les notes ne doivent pas être lisibles par le réseau. Gate : `cargo test -p maieutik --features mcp-http --test http_bind_guard`
- [ ] **M1.2** Valider `Origin` et `Host`. Pourquoi : bloquer une page web qui viserait le service local. Gate : `... --test http_origin`
- [ ] **M1.3** Exiger le jeton Bearer quand il est configuré. Pourquoi : authentifier les clients. Gate : `... --test http_auth`
- [ ] **M1.4** Adapter `Dockerfile.distroless`, `librechat.yaml.example`, `docs/MCP_HTTP.md`. Pourquoi : le déploiement doit suivre la règle. Gate : conteneur sans jeton refuse de démarrer (sortie dans `fait.md`).

## M2 — RAG réel dans le chat

- [ ] **M2.1** Découper `maieutik/src/mcp/mod.rs`, sans changement de comportement. Pourquoi : rendre les réécritures possibles. Gate : mêmes tests, même nombre, tous verts.
- [ ] **M2.2** Génération derrière un trait, Ollama en adaptateur (réutiliser un trait existant). Pourquoi : tester sans modèle. Gate : `--test chat_generator_port`
- [ ] **M2.3** `chat.complete` utilise la recherche hybride et remplit `sources`. Pourquoi : répondre depuis les notes. Gate : `--test chat_rag_sources`
- [ ] **M2.4** Aucun résultat : réponse « sources insuffisantes », LLM non appelé. Pourquoi : ne rien inventer. Gate : `--test chat_no_source`
- [ ] **M2.5** ⛔ `maieutik-api` : brancher sur le même cas d'usage ou retirer. Pourquoi : un seul pipeline.

## M3 — Provenance

- [ ] **M3.1** Fonction SHA-256 (`sha2`, déjà présent). Gate : vecteurs connus, vide, accents, 1 octet : `--test hashing`
- [ ] **M3.2** Hash et manifeste par document, persistés dans sled. Gate : `--test source_manifest`
- [ ] **M3.3** Hash et offsets (texte extrait) par chunk, identifiant déterministe. Gate : `--test chunk_provenance`
- [ ] **M3.4** Migration par `schema_version` et `needs_reindex`, sans destruction. Gate : `--test schema_migration` sur une base ancienne.
- [ ] **M3.5** Modification, suppression, déplacement, interruption. Gate : `--test reindex_consistency`

Pourquoi M3 : savoir d'où vient chaque passage et détecter s'il a changé.

## M4 — Citations vérifiées

- [ ] **M4.1** Contexte étiqueté `[S1]…`. Pourquoi : relier réponse et passage. Gate : `--test citation_context`
- [ ] **M4.2** Rejeter toute référence inconnue. Pourquoi : ne pas croire le LLM. Gate : `--test citation_validation`
- [ ] **M4.3** Provenance et statut dans `ChatResult`, champs ajoutés seulement. Pourquoi : compatibilité. Gate : `--test chat_result_contract`

## M5 — Vérification indépendante

- [ ] **M5.1** Cas d'usage en lecture seule : vérifié, modifié, introuvable, non indexé, incohérent. Gate : `--test verify_document`
- [ ] **M5.2** `maieutik verify <document>` et `--json`. Gate : `--test verify_cli`
- [ ] **M5.3** Vérification des chunks. Gate : `--test verify_chunks`
- [ ] **M5.4** Outils MCP, après M1. Gate : `--test verify_mcp`

Pourquoi M5 : contrôler l'intégrité sans LLM. Un hash détecte une dérive, il ne prouve ni l'auteur ni la véracité.

## M6 — Production

- [ ] **M6.1** Démo `curl` sur un jeu non sensible. Gate : `scripts/demo_curl.ps1` (avec `curl.exe`) sort en code 0.
- [ ] **M6.2** README, ARCHITECTURE, docs alignés. Gate : chaque « implémenté » cite un test.
- [ ] **M6.3** Essai réel : modèle BGE-M3 et Ollama, tests ignorés lancés. Gate : sorties dans `fait.md`.
- [ ] **M6.4** Clone neuf, gate commune, `cargo deny`, CI. Gate : tout vert.
- [ ] **M6.5** ⛔ Fusion dans `main` et tag.

## Plus tard

`AnswerTrace`, reranker, graphe / LLM Wiki, benchmarks de qualité.
