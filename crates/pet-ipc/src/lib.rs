//! pet-ipc: hook 프로세스와 앱 사이의 로컬 Unix 소켓 통신.

mod client;
mod path;
mod protocol;
mod server;

pub use client::send;
pub use path::{prepare_socket_dir, socket_path};
pub use protocol::{
    FORWARDED_ENV, HOOK_BUDGET_MS, HookReply, HookRequest, PROTOCOL_VERSION, TERMINAL_ENV,
    decode_reply, decode_request, encode_reply, encode_request,
};
pub use server::{Server, ServerHandle};
