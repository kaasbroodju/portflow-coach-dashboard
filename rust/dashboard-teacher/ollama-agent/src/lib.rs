//! The AI overview of an evaluation, made by Ollama on this computer (specs 040, 042, 067, 075).
//! Knows no window.

mod agent;
mod collecting;
mod computer;
mod file_text;
mod ollama;
#[cfg(test)]
mod testing;

pub use agent::{Agent, AiState, Download, Parts, Readiness, Work};
pub use collecting::MOST_IMAGES;
pub use computer::{cores, memory_gb, system_name};
pub use ollama::{
    Chat, InstalledModel, LanguageModels, Ollama, OllamaError, PullProgress, Stop, has_model,
    is_on_this_computer,
};
