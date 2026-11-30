//! flutter_rust_bridge API surface: thin wrappers and DTOs over rd-core.
//! Everything under `api` is exported to Dart; `backend` and `demo` are internal.

// Bridge DTOs are copied across FFI; boxing large enum variants gains nothing here.
#![allow(clippy::large_enum_variant)]

pub mod api;
mod backend;
mod demo;
#[allow(clippy::all, unused_qualifications)]
mod frb_generated;
mod input;
