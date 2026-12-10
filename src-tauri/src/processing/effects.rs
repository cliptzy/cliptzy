use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use std::path::Path;

fn enabled_by_default() -> bool { true }
fn source_manual() -> String { "manual".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoEffect {
    pub name: String,
    pub file: String,
    #[serde(rename = "type")]
    pub effect_type: String,
    pub key_color: String,
    pub audio_filter: String,
    pub emotions: Vec<String>,
    /// ID unik untuk aset buatan user (mis. id MyInstants).
    #[serde(default)]
    pub id: Option<String>,
    /// Apakah aset ini ikut dipertimbangkan auto-selection.
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    /// Asal aset: manual | myinstants | reaction-meme-server | ...
    #[serde(default = "source_manual")]
    pub source: String,
    /// Deskripsi semantik dari katalog/provider (menggantikan peta hardcoded).
    #[serde(default)]
    pub description: String,
    /// Tag dari provider, dipakai untuk memetakan emosi.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Durasi tersimpan (detik), diisi dari DB/probe. `None` = probe saat dipakai.
    #[serde(default)]
    pub duration_sec: Option<f64>,
    /// Jumlah job berbeda yang pernah memakai aset ini (untuk rotasi).
    #[serde(default)]
    pub use_count: u32,
    /// Waktu terakhir dipakai, epoch millis (0 = belum pernah).
    #[serde(default)]
    pub last_used_at: i64,
}

/// Probe durasi media (video maupun audio) via ffprobe.
pub fn probe_duration(path: &Path) -> Option<f64> {
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v", "error", "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() { return None; }
    String::from_utf8(output.stdout).ok()?.trim().parse::<f64>().ok()
}

impl VideoEffect {
    pub fn resolve_path(&self) -> std::path::PathBuf {
        let app = crate::paths::app_data_dir().join("assets");
        let primary = if self.effect_type == "sfx" {
            app.join("sfx").join(&self.file)
        } else {
            app.join("video_effects").join(&self.file)
        };
        if primary.exists() {
            primary
        } else if self.effect_type != "sfx" {
            app.join(&self.file)
        } else {
            primary
        }
    }

    pub fn is_audio(&self) -> bool {
        self.effect_type == "sfx"
    }

    /// Durasi efektif: nilai tersimpan bila ada, jika tidak probe file.
    pub fn duration(&self) -> f64 {
        self.duration_sec
            .unwrap_or_else(|| probe_duration(&self.resolve_path()).unwrap_or(2.50))
    }

    /// Mengembalikan durasi asli file video meme dalam detik untuk sinkronisasi OSD & overlay
    pub fn get_duration(&self) -> f64 {
        let path = self.resolve_path();
        probe_duration(&path).unwrap_or(2.50)
    }
}

pub struct EffectsManager {
    effects: Vec<VideoEffect>,
}

impl EffectsManager {
    pub fn new() -> Self {
        // Katalog efektif = katalog VFX (overlay bundled/user) + SFX aktif.
        // File AppData meng-override katalog bawaan; fallback tetap aman.
        let effects = crate::assets::catalog::all_active();
        Self { effects }
    }

    pub fn get_effect(&self, emotion: &str) -> Option<&VideoEffect> {
        let matching: Vec<&VideoEffect> = self
            .effects
            .iter()
            .filter(|e| e.emotions.iter().any(|emo| emo == emotion) && e.resolve_path().exists())
            .collect();

        let mut rng = rand::rng();
        matching.choose(&mut rng).copied()
    }

    pub fn get_effect_by_name(&self, name: &str) -> Option<&VideoEffect> {
        self.effects.iter().find(|e| e.name == name)
    }

    pub fn all_effects(&self) -> &[VideoEffect] {
        &self.effects
    }

    pub fn get_effects_for_timeline(
        &self,
        timeline: &crate::analysis::fusion::EmotionTimeline,
    ) -> Vec<ScheduledEffect> {
        let mut scheduled: Vec<ScheduledEffect> = Vec::new();

        for seg in &timeline.segments {
            // Hanya jadwalkan efek untuk emosi non-neutral dengan score memadai
            if seg.emotion != crate::analysis::EmotionLabel::Neutral && seg.score >= 0.60 {
                let start_t = seg.start_time;

                // Penumpukan VFX: Izinkan hingga maksimal 2 efek bersamaan
                let active_count = scheduled
                    .iter()
                    .filter(|e| e.start_time <= start_t && e.end_time > start_t)
                    .count();

                if active_count < 2 {
                    // Jeda awal antar efek minimal 1.0s agar tidak bertabrakan persis di frame yang sama
                    let too_close_start = scheduled
                        .iter()
                        .any(|e| (e.start_time - start_t).abs() < 1.0);

                    if !too_close_start {
                        let emo_str = format!("{:?}", seg.emotion).to_lowercase();
                        if let Some(effect) = self.get_effect(&emo_str) {
                            // Hindari efek identik dalam jarak 4 detik
                            let same_recently = scheduled.iter().any(|e| {
                                e.effect.name == effect.name && (e.start_time - start_t).abs() < 4.0
                            });

                            if !same_recently {
                                let end_t = start_t + effect.get_duration();
                                scheduled.push(ScheduledEffect {
                                    effect: effect.clone(),
                                    start_time: start_t,
                                    end_time: end_t,
                                });
                            }
                        }
                    }
                }
            }
        }

        scheduled
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEffect {
    pub effect: VideoEffect,
    pub start_time: f64,
    pub end_time: f64,
}

impl Default for EffectsManager {
    fn default() -> Self {
        Self::new()
    }
}
