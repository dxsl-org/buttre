//! Shared cross-platform code
//!
//! This module contains code that is used across all platforms,
//! including UI components, keyboard management, and IPC.

pub mod candidates;
pub mod config_watcher;
pub mod engine_bridge;
pub mod input;
pub mod learning_sync;
pub mod learning_writer;
pub mod macro_sync;
pub mod method_menu;
pub mod method_owner;
pub mod method_sync;
pub mod observers;
/// IPC with the Windows TSF DLL — nothing to serve elsewhere.
#[cfg(windows)]
pub mod pipe_server;
pub mod ui;
pub mod us_keys;

// Re-export commonly used types
pub use config_watcher::{ConfigChangeEvent, ConfigWatcher};
pub use input::{KeyboardManager, MethodInfo, MethodRegistry, MethodSource};
pub use observers::{KeyboardObserver, MainUICallback, UIEvent, UIObserver};
#[cfg(not(target_os = "linux"))]
pub use ui::{build_menu, create_tray_icon, MenuItems};
