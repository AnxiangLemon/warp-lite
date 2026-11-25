use std::sync::Arc;

use async_trait::async_trait;
use warpui::{Entity, SingletonEntity};

use crate::server::server_api::TranscribeError;

/// Interface for transcribing voice input.
#[async_trait]
pub trait Transcriber: Send + Sync {
    /// Transcribe the given base64 encoded wav file into text.
    ///
    /// `language` is an optional ISO-639-1 code (e.g. `"en"`). When `None`, the
    /// transcription provider auto-detects the spoken language.
    /// This is expected to be async and called off the main thread.
    async fn transcribe(
        &self,
        wav_base64: String,
        language: Option<String>,
    ) -> Result<String, TranscribeError>;
}
