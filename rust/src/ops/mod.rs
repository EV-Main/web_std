//! Running a service: settings, error monitoring, telemetry, alerts (docs/ARCHITECTURE.md, "Scopes").

#[cfg(all(feature = "accounts_server", not(target_arch = "wasm32")))]
pub mod accounts;

#[cfg(any(feature = "api", feature = "api_docs", feature = "api_gen"))]
pub mod api;

#[cfg(all(feature = "alerts", not(target_arch = "wasm32")))]
pub mod alerts;

#[cfg(feature = "error_monitoring")]
pub mod error_monitoring;

#[cfg(feature = "otel")]
pub mod otel;

#[cfg(feature = "settings")]
pub mod settings;

#[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
pub mod sqlite;

#[cfg(feature = "views")]
pub mod views;
