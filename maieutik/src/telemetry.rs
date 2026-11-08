//! Export OpenTelemetry optionnel (feature `otel`).
//!
//! Activé uniquement si `MAIEUTIK_OTEL=1`. L'endpoint OTLP/HTTP se règle via
//! `OTEL_EXPORTER_OTLP_ENDPOINT` (défaut : `http://localhost:4318`), ce qui
//! permet de brancher Jaeger, VictoriaTraces, Arize Phoenix, etc. sans
//! changer le code.
//!
//! Sans la feature, le module n'est pas compilé et l'application reste sur
//! son subscriber `tracing` habituel (zéro surcoût).

#[cfg(feature = "otel")]
mod imp {
    use anyhow::{Context, Result};
    use opentelemetry_otlp::WithExportConfig;
    use opentelemetry_sdk::trace::TracerProvider as SdkTracerProvider;

    /// Construit un provider OTLP si `MAIEUTIK_OTEL=1`, sinon `None`.
    ///
    /// Le provider doit rester vivant pendant toute la durée du processus :
    /// l'appelant le conserve et appelle `shutdown()` à la fin.
    pub fn init_provider() -> Result<Option<SdkTracerProvider>> {
        if std::env::var("MAIEUTIK_OTEL").ok().as_deref() != Some("1") {
            return Ok(None);
        }

        let endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
            .unwrap_or_else(|_| "http://localhost:4318".to_string());

        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_endpoint(&endpoint)
            .build()
            .context("construction de l'exporteur OTLP")?;

        let resource = opentelemetry_sdk::Resource::new([opentelemetry::KeyValue::new(
            "service.name",
            "maieutik",
        )]);

        let provider = SdkTracerProvider::builder()
            .with_batch_exporter(exporter, opentelemetry_sdk::runtime::Tokio)
            .with_resource(resource)
            .build();

        Ok(Some(provider))
    }
}

#[cfg(feature = "otel")]
pub use imp::init_provider;
