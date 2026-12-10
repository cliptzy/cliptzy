use crate::analysis::AnalysisSegment;
use crate::orchestrator::job_cache::FileFingerprint;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct SegmentTranscriptCacheEntry {
    pub whisper_model: String,
    pub source_fingerprint: FileFingerprint,
    pub segments: Vec<crate::transcription::models::TranscriptionSegment>,
}

/// Versi skema/hasil analisis emosi yang tersimpan di cache.
/// Naikkan setiap kali model analisis diganti besar-besaran (upgrade model ONNX)
/// agar cache lama tidak dipakai ulang oleh model baru.
pub const CURRENT_ANALYSIS_VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EmotionCacheEntry {
    pub source_fingerprint: FileFingerprint,
    pub segments: Vec<AnalysisSegment>,
    #[serde(default)]
    pub visual: Vec<AnalysisSegment>,
    #[serde(default)]
    pub audio: Vec<AnalysisSegment>,
    #[serde(default)]
    pub voice: Vec<AnalysisSegment>,
    #[serde(default)]
    pub text: Vec<AnalysisSegment>,
    #[serde(default)]
    pub scheduled_effects: Vec<crate::processing::effects::ScheduledEffect>,
    #[serde(default)]
    pub scheduled_builtin_effects: Vec<crate::processing::burner::builtin::ScheduledBuiltinEffect>,
    /// Versi analisis yang menghasilkan entry ini (0 = sebelum upgrade model).
    #[serde(default)]
    pub analysis_version: u32,
    /// Model Whisper yang dipakai saat transkrip dianalisis. Field lama tanpa
    /// nilai ini dianggap "unknown" dan akan dianalisis ulang.
    #[serde(default)]
    pub whisper_model: String,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ClipPayload {
    pub url: String,
    pub video_id: String,
    pub title: String,
    pub start: f64,
    pub end: f64,
    pub crop_mode: String,
    pub use_subtitle: bool,
    pub cookies_path: Option<String>,
    pub segment_index: u32,
}

#[derive(Serialize, Clone, Debug)]
pub struct ClipResult {
    pub success: bool,
    pub output_path: String,
    pub thumbnail_path: String,
}

pub(crate) struct ClipPaths {
    pub source: PathBuf,
    pub cropped: PathBuf,
    pub final_video: PathBuf,
    pub thumb: PathBuf,
}
