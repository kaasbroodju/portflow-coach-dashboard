//! The AI overview of an evaluation (specs 040, 042, 067, 075) and the answers to questions about
//! the data (spec 088) with its search index, the themes (spec 089) and working ahead (spec 090), made by Ollama on this computer.
//! Knows no window.

mod agent;
mod ahead;
mod asking;
mod awake;
mod collecting;
mod computer;
mod file_text;
mod indexing;
mod ollama;
#[cfg(test)]
mod testing;
mod themes;

pub use agent::{Agent, AiState, Download, Parts, Readiness, Work};
pub use ahead::{Ahead, AheadParts, AheadPlan, AheadResult, AheadWorker};
pub use asking::{Asker, AskerParts, Asking, MANY_TEXTS};
pub use collecting::MOST_IMAGES;
pub use computer::{cores, memory_gb, system_name};
pub use indexing::{Indexer, IndexerParts, Indexing};
pub use ollama::{
    Chat, FunctionChat, InstalledModel, LanguageModels, Ollama, OllamaError, PullProgress, Stop,
    has_model, is_on_this_computer,
};
pub use themes::{Checking, ThemeChecker, ThemeCheckerParts};
