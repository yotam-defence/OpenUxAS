//! LMCP network socket addresses
//! (`UxAS.Common.String_Constant.Lmcp_Network_Socket_Address`).
//!
//! As in the Ada version, the two message hub addresses can be replaced at
//! run time (typically from the `LmcpObjectNetworkPublishPullBridge` entry of
//! the XML configuration) so that this process can talk to a separate UxAS
//! process over TCP instead of using the `inproc` defaults. The remaining
//! addresses are constants.

use std::sync::{PoisonError, RwLock};

/// Thread control address.
pub const IN_PROC_THREAD_CONTROL: &str = "inproc://thread_control";
/// Default address for messages coming from the message hub (the "pub" side).
pub const DEFAULT_IN_PROC_FROM_MESSAGE_HUB: &str = "inproc://from_message_hub";
/// Default address for messages going to the message hub (the "pull" side).
pub const DEFAULT_IN_PROC_TO_MESSAGE_HUB: &str = "inproc://to_message_hub";
/// Configuration hub address.
pub const IN_PROC_CONFIGURATION_HUB: &str = "inproc://configuration_hub";
/// Manager thread control address.
pub const IN_PROC_MANAGER_THREAD_CONTROL: &str = "inproc://manager_thread_control";

static FROM_MESSAGE_HUB: RwLock<Option<String>> = RwLock::new(None);
static TO_MESSAGE_HUB: RwLock<Option<String>> = RwLock::new(None);

fn read(slot: &RwLock<Option<String>>, default: &str) -> String {
    let guard = slot.read().unwrap_or_else(PoisonError::into_inner);
    guard.as_deref().unwrap_or(default).to_owned()
}

fn write(slot: &RwLock<Option<String>>, value: &str) {
    let mut guard = slot.write().unwrap_or_else(PoisonError::into_inner);
    *guard = Some(value.to_owned());
}

/// Current address for messages coming from the message hub.
///
/// Defaults to [`DEFAULT_IN_PROC_FROM_MESSAGE_HUB`].
pub fn in_proc_from_message_hub() -> String {
    read(&FROM_MESSAGE_HUB, DEFAULT_IN_PROC_FROM_MESSAGE_HUB)
}

/// Replace the address for messages coming from the message hub.
pub fn set_in_proc_from_message_hub(address: &str) {
    write(&FROM_MESSAGE_HUB, address);
}

/// Current address for messages going to the message hub.
///
/// Defaults to [`DEFAULT_IN_PROC_TO_MESSAGE_HUB`].
pub fn in_proc_to_message_hub() -> String {
    read(&TO_MESSAGE_HUB, DEFAULT_IN_PROC_TO_MESSAGE_HUB)
}

/// Replace the address for messages going to the message hub.
pub fn set_in_proc_to_message_hub(address: &str) {
    write(&TO_MESSAGE_HUB, address);
}
