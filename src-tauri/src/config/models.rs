use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SubtitleConfig {
    pub enabled: bool,
    pub whisper_model: String,
    pub font: String,
    pub fonts_dir: Option<String>,
    pub location: String,
    pub delay: f64,
    pub font_size: u32,
    pub color: String,
    pub bg_color: String,
    pub border_style: u32,
    pub animation: String,
    pub style: String,
    pub max_words: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AIConfig {
    pub provider: String,
    pub ollama_host: String,
    pub ollama_model: String,
    pub gemini_key: String,
    pub gemini_model: String,
    pub openai_key: String,
    pub openai_model: String,
    pub openai_base_url: String,
    pub use_highlight: bool,
    pub use_generate_intro: bool,
    pub use_emotion_detection: bool,
    pub use_voice_analysis: bool,
    pub use_audio_analysis: bool,
    pub use_text_analysis: bool,
    pub use_add_meme: bool,
    pub use_builtin_fx: bool,
    /// Izinkan SFX (efek suara) dari pustaka & unduhan otomatis.
    pub use_sfx: bool,
    /// Izinkan aset B-Roll untuk mode Split B-Roll.
    pub use_broll: bool,
    /// Unduh SFX on-demand dari MyInstants saat tidak ada SFX lokal yang cocok.
    pub auto_fetch_sfx: bool,
    /// Batas jumlah SFX baru yang diunduh otomatis per klip (0 = nonaktif).
    pub max_auto_sfx_per_clip: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct YoutubeConfig {
    pub upload: bool,
    pub session: Option<String>,
    pub client_id: String,
    pub client_secret: String,
    pub visibility: String,
    pub auto_upload: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TikTokConfig {
    pub upload: bool,
    pub session: Option<String>,
    pub privacy: String,
    pub auto_upload: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct InstagramConfig {
    pub upload: bool,
    pub business_id: String,
    pub access_token: String,
    pub session: Option<String>,
    pub auto_upload: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct CompilationConfig {
    /// `meme_shorts` (vertikal) atau `reaction` (horizontal tanpa crop)
    pub compilation_type: String,
    pub ordering: String,
    pub numbering_duration: f64,
    pub use_tts: bool,
    pub tts_template: String,
    pub use_subtitle: bool,
    /// `none` = tanpa crop, pertahankan resolusi asli (mode reaksi)
    pub crop_mode: String,
    /// Batas durasi segmen dalam detik. `0` = tidak terbatas (mode reaksi).
    pub max_segment_duration: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub output_dir: String,
    pub min_duration: u32,
    pub min_score: f64,
    pub max_clips: u32,
    pub padding: i32,
    pub top_height: u32,
    pub bottom_height: u32,

    pub intro_video: Option<String>,
    pub outro_video: Option<String>,
    pub watermark_image: Option<String>,
    pub video_frame: Option<String>,
    pub watermark_position: String,
    pub burn_watermark: bool,
    pub burn_subtitle: bool,

    pub output_ratio: String,
    pub out_width: Option<u32>,
    pub out_height: Option<u32>,

    pub job_dir: String,
    pub crop_mode: String,
    pub face_tracking_mode: String,
    pub merge_clips: bool,
    pub ui_locked: bool,
    pub broll_dir: String,
    pub sfx_dir: String,
    pub vfx_dir: String,
    /// Jumlah render yang boleh berjalan bersamaan (antrean clipping).
    pub render_concurrency: u32,

    pub emotion: EmotionConfig,
    pub upload_interval: f64,
    pub hw_accel: String,
    pub debug_mode: bool,
    pub max_workers: u32,

    pub tts_language: String,
    pub tts_voice: String,
    pub default_hashtags: String,
    pub browser: Option<String>,

    pub subtitle: SubtitleConfig,
    pub ai: AIConfig,
    pub youtube: YoutubeConfig,
    pub tiktok: TikTokConfig,
    pub instagram: InstagramConfig,
    pub compilation: CompilationConfig,
}

/// Mirror memory konfigurasi. SQLite tetap source of truth, tetapi ratusan
/// call site sinkron tidak boleh melakukan I/O DB di hot path.
static CONFIG_CACHE: std::sync::OnceLock<std::sync::RwLock<AppConfig>> =
    std::sync::OnceLock::new();

impl AppConfig {
    pub fn load() -> Result<Self, crate::error::CliptzyError> {
        if let Some(cache) = CONFIG_CACHE.get() {
            return cache
                .read()
                .map(|value| value.clone())
                .map_err(|e| crate::error::CliptzyError::Internal(e.to_string()));
        }

        let value: Option<String> = crate::db::with(|conn| {
            Ok(conn.query_row(
                "SELECT value_json FROM settings WHERE key='app_config'",
                [],
                |row| row.get(0),
            )
            .optional()?)
        })
        .unwrap_or(None);

        let config: AppConfig = value
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();

        let cache = CONFIG_CACHE.get_or_init(|| std::sync::RwLock::new(config.clone()));
        cache
            .read()
            .map(|value| value.clone())
            .map_err(|e| crate::error::CliptzyError::Internal(e.to_string()))
    }

    pub fn save(&self) -> Result<(), crate::error::CliptzyError> {
        let raw = serde_json::to_string_pretty(self)?;
        crate::db::with(|conn| {
            conn.execute(
                "INSERT INTO settings(key,value_json,updated_at) VALUES('app_config',?1,?2)
                 ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_at=excluded.updated_at",
                rusqlite::params![raw, crate::db::now_millis()],
            )?;
            Ok(())
        })?;

        let cache = CONFIG_CACHE.get_or_init(|| std::sync::RwLock::new(self.clone()));
        let mut guard = cache
            .write()
            .map_err(|e| crate::error::CliptzyError::Internal(e.to_string()))?;
        *guard = self.clone();
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct EmotionConfig {
    pub enabled: bool,
    pub enable_visual: bool,
    pub enable_audio: bool,
    pub enable_voice: bool,
    pub enable_text: bool,
}

impl Default for EmotionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            enable_visual: true,
            enable_audio: true,
            enable_voice: true,
            enable_text: true,
        }
    }
}
