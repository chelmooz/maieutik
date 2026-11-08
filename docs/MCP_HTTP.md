# MCP over HTTP — LibreChat, Cherry Studio & observabilité

Ce document couvre le transport **MCP over HTTP** (feature `mcp-http`) et
l'export **OpenTelemetry** (feature `otel`). Les deux sont optionnels : le
build par défaut reste inchangé.

## Pourquoi un transport HTTP

Le transport `stdio` lance Maieutik comme sous-processus du client. C'est
parfait en développement, mais en déploiement il couple le binaire Rust au
conteneur du frontend, empêche le partage entre plusieurs clients et complique
les mises à jour à chaud. Le transport HTTP découple les deux : Maieutik reste
un démon, le frontend peut redémarrer sans perdre l'index ni les verrous.

## Démarrage

```sh
# Streamable HTTP (recommandé) + legacy SSE, sur le port 8787
cargo run -p maieutik --features mcp-http -- --mcp-http 127.0.0.1:8787
```

Endpoints :

| Méthode | Chemin      | Rôle |
|---------|-------------|------|
| `POST`  | `/mcp`      | Streamable HTTP : une requête JSON-RPC, une réponse JSON |
| `GET`   | `/sse`      | Legacy SSE : événement `endpoint` puis flux `message` |
| `POST`  | `/messages` | Legacy SSE : requêtes du client (`?sessionId=…`) |
| `GET`   | `/health`   | Liveness |

## Protocole

Le serveur expose le protocole MCP standard attendu par les clients :

- `initialize` — annonce `protocolVersion`, `capabilities.tools`, `serverInfo`
- `notifications/initialized` — notification, sans corps de réponse
- `ping`
- `tools/list`
- `tools/call`

Outils exposés :

| Outil | Méthode interne | Description |
|-------|-----------------|-------------|
| `search_semantic` | `search.semantic` | Recherche dense (HNSW) |
| `search_keyword`  | `search.keyword`  | Recherche BM25 |
| `search_hybrid`   | `search.hybrid`   | Fusion dense + BM25 |
| `chat_complete`   | `chat.complete`   | Génération via Ollama |
| `health_check`    | `health.check`    | Liveness |

Les méthodes internes (`search.semantic`, `chat.complete`, …) restent
appelables directement pour la compatibilité du pont existant.

## LibreChat

Un exemple complet est fourni à la racine : [`librechat.yaml.example`](../librechat.yaml.example).

```yaml
mcpServers:
  maieutik:
    type: streamable-http
    url: "http://host.docker.internal:8787/mcp"
    timeout: 60000

interface:
  mcpServers:
    maieutik:
      - search_semantic
      - search_keyword
      - search_hybrid
      - chat_complete
      - health_check
```

Pour un client plus ancien, utiliser `type: sse` et `url: .../sse`.

## Cherry Studio (poste de développement)

Aucun déploiement : brancher le binaire compilé en `stdio` (`--mcp-stdio`)
pour valider un nouvel outil en quelques secondes, puis pousser sur le
serveur HTTP pour la recette.

## Observabilité — OpenTelemetry

```sh
cargo run -p maieutik --features otel -- --mcp-http 127.0.0.1:8787
# export OTLP/HTTP (Jaeger, VictoriaTraces, Arize Phoenix…)
MAIEUTIK_OTEL=1 \
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318 \
  cargo run -p maieutik --features otel -- --mcp-http 127.0.0.1:8787
```

Sans `MAIEUTIK_OTEL=1`, le subscriber `tracing` habituel est utilisé et aucun
export réseau n'a lieu. Les spans couvrent les appels d'outils MCP et les
appels LLM ; les logs restent sur `stderr`.

## Sécurité

Maieutik écoute en clair et sans authentification intégrée. En exposition
réseau, placez-le derrière Caddy/Traefik (TLS + jeton) et reportez le jeton
dans les en-têtes du client MCP. En usage local mono-utilisateur, écouter sur
`127.0.0.1` suffit.

## Image minimale

Voir [`Dockerfile.distroless`](../Dockerfile.distroless). L'image utilise
`gcr.io/distroless/cc-debian12` : `ort` charge `libonnxruntime.so` à
l'exécution (`load-dynamic`), donc une image `scratch` statique est
impossible tant que l'embedding ONNX est actif.
