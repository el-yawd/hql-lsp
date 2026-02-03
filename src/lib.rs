pub mod completion;
pub mod definition;
pub mod diagnostics;
pub mod document;
pub mod hover;
pub mod parser;
pub mod semantic;
pub mod server;

pub use server::run_server;
