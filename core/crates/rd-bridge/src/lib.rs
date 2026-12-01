//! flutter_rust_bridge API surface: thin wrappers and DTOs over rd-core.
//! Everything under `api` is exported to Dart; `backend`, `core_backend` and
//! `demo` are internal.

// Bridge DTOs are copied across FFI; boxing large enum variants gains nothing here.
#![allow(clippy::large_enum_variant)]

#[cfg(any(target_os = "android", test))]
mod android;
pub mod api;
mod backend;
mod core_backend;
mod demo;
mod downloads_backend;
#[allow(clippy::all, unused_qualifications)]
mod frb_generated;
mod game_backend;
mod home_backend;
mod input;
mod library_backend;
mod setup_backend;
mod shell_backend;
