use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
    Sfx,
    Vfx,
    Broll,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sfx => "sfx",
            Self::Vfx => "vfx",
            Self::Broll => "broll",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value.to_lowercase().as_str() {
            "sfx" => Some(Self::Sfx),
            "vfx" => Some(Self::Vfx),
            "broll" | "b-roll" => Some(Self::Broll),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetItem {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    pub file: String,
    pub exists: bool,
    pub enabled: bool,
    pub emotions: Vec<String>,
    pub duration_sec: Option<f64>,
    pub size_bytes: Option<u64>,
    pub source: String,
    pub builtin: bool,
}

/// Satu hasil pencarian MyInstants.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyInstantsSound {
    #[serde(default)]
    pub id: String,
    #[serde(default, alias = "name")]
    pub title: String,
    /// URL MP3. API alternatif memakai field `url` (dinormalisasi saat parse).
    #[serde(default)]
    pub mp3: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyInstantsResponse {
    #[serde(default)]
    pub data: Vec<MyInstantsSound>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadFailure {
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadSummary {
    pub downloaded: usize,
    pub skipped: usize,
    pub failed: Vec<DownloadFailure>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetDownloadProgress {
    pub step: String,
    pub progress: f32,
}
