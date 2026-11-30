//! Adapters that let `rd-sync` (which does no HTTP and knows no emulator)
//! work with the real RomM client and the emulator catalog.

pub mod locator;
pub mod save_server;

pub use locator::EmuSaveLocator;
pub use save_server::RommSaveServer;
