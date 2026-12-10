use super::models::{ClipPayload, SegmentTranscriptCacheEntry};
use super::ClipVideoUseCase;
use crate::error::CliptzyError;
use crate::orchestrator::job_cache::{
    cache_file, fingerprint, is_fingerprint_valid, read_json_cache, sanitize_cache_token,
    write_json_cache,
};
use crate::orchestrator::pipeline::{emit_progress, ProgressEvent};
use crate::processing::cropper::OutputConfig;
use crate::transcription::models::SubtitleConfig;
use std::path::{Path, PathBuf};

impl ClipVideoUseCase {
    pub(super) async fn subtitle_phase(
        &self,
        payload: &ClipPayload,
        current_video: &Path,
        idx: u32,
        hw_accel: &crate::processing::ffmpeg::hwaccel::HwAccel,
        out_config: &OutputConfig,
        total_duration: f64,
    ) -> Result<PathBuf, CliptzyError> {
        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "subtitle".into(),
                label: "Menambahkan efek visual/teks ke video...".into(),
                current: 60,
                total: 100,
                detail: None,
            },
        );

        let mut ass_path_opt = None;
        let mut sub_config_opt = None;

        if self.ctx.config.burn_subtitle {
            let (ass_path, sub_config) = self
                .prepare_subtitles(payload, current_video, idx, out_config)
                .await?;
            ass_path_opt = Some(ass_path);
            sub_config_opt = Some(sub_config);
        }

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "subtitle".into(),
                label: "Mempersiapkan proses rendering efek...".into(),
                current: 78,
                total: 100,
                detail: None,
            },
        );

        let subbed_video = self.ctx.job_dir.join(format!("subbed_{}.mp4", idx));
        let watermark_path = if self.ctx.config.burn_watermark {
            self.ctx.config.watermark_image.clone()
        } else {
            None
        };
        // Scheduled VFX effects based on Emotion timeline
        let emotion_cache_path = crate::orchestrator::job_cache::cache_file(
            &self.ctx.job_dir,
            &format!("emotions_{}.json", idx),
        );
        let emotion_cache: Option<crate::orchestrator::clip::models::EmotionCacheEntry> =
            crate::orchestrator::job_cache::read_json_cache(&emotion_cache_path).unwrap_or(None);

        let mut scheduled_effects = Vec::new();
        let mut scheduled_builtin_effects = Vec::new();
        if let Some(ref cache) = emotion_cache {
            if !cache.scheduled_effects.is_empty() {
                scheduled_effects = cache.scheduled_effects.clone();
            } else {
                let timeline = crate::analysis::fusion::EmotionTimeline {
                    segments: cache.segments.clone(),
                    dominant_emotion: crate::analysis::EmotionLabel::Neutral,
                    emotion_distribution: std::collections::HashMap::new(),
                    visual: cache.visual.clone(),
                    audio: cache.audio.clone(),
                    voice: cache.voice.clone(),
                    text: cache.text.clone(),
                    scheduled_effects: vec![],
                    scheduled_builtin_effects: vec![],
                };
                let effects_manager = crate::processing::effects::EffectsManager::new();
                scheduled_effects = effects_manager.get_effects_for_timeline(&timeline);
            }
            scheduled_builtin_effects = cache.scheduled_builtin_effects.clone();
        }

        // SFX (audio) dan VFX (video) kini bisa dimatikan terpisah.
        // Setiap efek yang dipilih/dilewati dicatat ke log job (stage effect/effect-skip)
        // agar bisa diinspeksi pengguna di halaman Library.
        for effect in &scheduled_effects {
            let is_audio = effect.effect.is_audio();
            let keep = if is_audio {
                self.ctx.config.ai.use_sfx
            } else {
                self.ctx.config.ai.use_add_meme
            };
            let kind_label = if is_audio { "SFX" } else { "VFX" };
            emit_progress(
                &self.ctx.app_handle,
                self.ctx.job_id.as_deref(),
                &ProgressEvent {
                    stage: if keep { "effect" } else { "effect-skip" }.into(),
                    label: if keep {
                        format!(
                            "{} terpilih: {} @{}s ({:.1}s)",
                            kind_label,
                            effect.effect.name,
                            effect.start_time,
                            effect.end_time - effect.start_time
                        )
                    } else {
                        format!(
                            "{} dilewati (toggle nonaktif): {}",
                            kind_label, effect.effect.name
                        )
                    },
                    current: 70,
                    total: 100,
                    detail: Some(format!("durasi {:.1}s", effect.end_time - effect.start_time)),
                },
            );
        }

        let effective_scheduled_effects: Vec<_> = scheduled_effects
            .into_iter()
            .filter(|effect| {
                if effect.effect.is_audio() {
                    self.ctx.config.ai.use_sfx
                } else {
                    self.ctx.config.ai.use_add_meme
                }
            })
            .collect();

        // Catat pemakaian aset per job (idempoten) sebagai dasar rotasi
        // SFX/VFX pada job-job berikutnya.
        if let Some(job_id) = self.ctx.job_id.as_deref() {
            for effect in &effective_scheduled_effects {
                if let Some(id) = effect.effect.id.as_deref() {
                    crate::assets::usage::record(id, job_id);
                }
            }
        }

        if !self.ctx.config.ai.use_builtin_fx && !scheduled_builtin_effects.is_empty() {
            emit_progress(
                &self.ctx.app_handle,
                self.ctx.job_id.as_deref(),
                &ProgressEvent {
                    stage: "effect-skip".into(),
                    label: format!(
                        "Efek kamera bawaan dilewati (toggle nonaktif): {} efek",
                        scheduled_builtin_effects.len()
                    ),
                    current: 70,
                    total: 100,
                    detail: None,
                },
            );
        }

        let effective_builtin_effects = if self.ctx.config.ai.use_builtin_fx {
            scheduled_builtin_effects
        } else {
            vec![]
        };

        let debug_ass_path = if self.ctx.config.debug_mode {
            let whisper_model = if self.ctx.config.subtitle.whisper_model.is_empty() {
                "tiny".to_string()
            } else {
                self.ctx.config.subtitle.whisper_model.clone()
            };
            let transcript_cache_path = cache_file(
                &self.ctx.job_dir,
                &format!(
                    "transcript_{}_{}.json",
                    idx,
                    sanitize_cache_token(&whisper_model)
                ),
            );
            let transcript_cache: Option<SegmentTranscriptCacheEntry> =
                read_json_cache(&transcript_cache_path);

            let osd_out = self.ctx.job_dir.join(format!(
                "debug_osd_{}_{}.ass",
                idx,
                sanitize_cache_token(&whisper_model)
            ));
            crate::transcription::ass_writer::generate_msi_afterburner_osd(
                current_video,
                &emotion_cache_path,
                &effective_scheduled_effects,
                &self.ctx.config,
                hw_accel,
                transcript_cache.as_ref().map(|c| c.segments.as_slice()),
                total_duration,
                &osd_out,
            )
            .await
            .map(|p| p.to_string_lossy().to_string())
        } else {
            None
        };

        let burn_config = crate::processing::burner::VideoBurnerConfig {
            ass_path: ass_path_opt,
            scheduled_effects: effective_scheduled_effects,
            scheduled_builtin_effects: effective_builtin_effects,
            normalize_audio: true,
            config: sub_config_opt,
            watermark_path,
            watermark_position: self.ctx.config.watermark_position.clone(),
            hw_accel: hw_accel.clone(),
            debug_ass_path,
            job_id: self.ctx.job_id.clone(),
        };
        crate::processing::burner::burn_video_effects(
            current_video,
            &subbed_video,
            &burn_config,
            Some((&self.ctx.app_handle, total_duration)),
        )
        .await?;

        Ok(subbed_video)
    }

    async fn prepare_subtitles(
        &self,
        payload: &ClipPayload,
        current_video: &Path,
        idx: u32,
        out_config: &OutputConfig,
    ) -> Result<(String, SubtitleConfig), CliptzyError> {
        let whisper_model = if self.ctx.config.subtitle.whisper_model.is_empty() {
            "tiny".to_string()
        } else {
            self.ctx.config.subtitle.whisper_model.clone()
        };
        let transcript_cache_path = cache_file(
            &self.ctx.job_dir,
            &format!(
                "transcript_{}_{}.json",
                idx,
                sanitize_cache_token(&whisper_model)
            ),
        );
        // Nama ASS menyertakan model Whisper: ganti model harus menghasilkan
        // file baru, bukan memakai ulang subtitle dari model lama.
        let ass_path = self.ctx.job_dir.join(format!(
            "subtitles_{}_{}.ass",
            idx,
            sanitize_cache_token(&whisper_model)
        ));

        let source_video = self.ctx.job_dir.join(format!("source_{}.mp4", idx));
        let video_for_transcript = if source_video.exists() {
            &source_video
        } else {
            current_video
        };

        let transcript = self
            .load_or_transcribe_segment(
                payload,
                video_for_transcript,
                idx,
                &whisper_model,
                &transcript_cache_path,
            )
            .await?;

        if ass_path.exists() {
            log::info!("Menggunakan subtitle ASS dari cache: {:?}", ass_path);
            emit_progress(
                &self.ctx.app_handle, self.ctx.job_id.as_deref(),
                &ProgressEvent {
                    stage: "subtitle".into(),
                    label: "Menggunakan subtitle dari cache...".into(),
                    current: 75,
                    total: 100,
                    detail: None,
                },
            );
        } else {
            emit_progress(
                &self.ctx.app_handle, self.ctx.job_id.as_deref(),
                &ProgressEvent {
                    stage: "subtitle".into(),
                    label: "Menyusun format Subtitle (ASS)...".into(),
                    current: 75,
                    total: 100,
                    detail: None,
                },
            );
            let sub_config = crate::transcription::ass_writer::build_render_config(
                &self.ctx.config.subtitle,
                out_config.height,
            );
            // Try to load emotion timeline if exists
            let emotion_cache_path = crate::orchestrator::job_cache::cache_file(
                &self.ctx.job_dir,
                &format!("emotions_{}.json", idx),
            );
            let emotion_cache: Option<crate::orchestrator::clip::models::EmotionCacheEntry> =
                crate::orchestrator::job_cache::read_json_cache(&emotion_cache_path)
                    .unwrap_or(None);

            let timeline = emotion_cache.map(|c| crate::analysis::fusion::EmotionTimeline {
                segments: c.segments,
                dominant_emotion: crate::analysis::EmotionLabel::Neutral, // Dummy
                emotion_distribution: std::collections::HashMap::new(),
                visual: c.visual,
                audio: c.audio,
                voice: c.voice,
                text: c.text,
                scheduled_effects: c.scheduled_effects,
                scheduled_builtin_effects: c.scheduled_builtin_effects,
            });

            crate::transcription::ass_writer::generate_ass_file(
                &transcript,
                &ass_path,
                &sub_config,
                (out_config.width, out_config.height),
                timeline.as_ref(),
            )?;
            return Ok((ass_path.to_string_lossy().to_string(), sub_config));
        }

        let sub_config = crate::transcription::ass_writer::build_render_config(
            &self.ctx.config.subtitle,
            out_config.height,
        );
        Ok((ass_path.to_string_lossy().to_string(), sub_config))
    }

    pub(super) async fn load_or_transcribe_segment(
        &self,
        payload: &ClipPayload,
        current_video: &Path,
        idx: u32,
        whisper_model: &str,
        transcript_cache_path: &Path,
    ) -> Result<Vec<crate::transcription::models::TranscriptionSegment>, CliptzyError> {
        if let (Some(cached), Some(_)) = (
            read_json_cache::<SegmentTranscriptCacheEntry>(transcript_cache_path),
            fingerprint(current_video),
        ) {
            if cached.whisper_model == whisper_model
                && is_fingerprint_valid(&cached.source_fingerprint, current_video)
            {
                log::info!(
                    "Menggunakan transkripsi segmen dari cache: {:?}",
                    transcript_cache_path
                );
                emit_progress(
                    &self.ctx.app_handle, self.ctx.job_id.as_deref(),
                    &ProgressEvent {
                        stage: "subtitle".into(),
                        label: "Menggunakan transkripsi dari cache...".into(),
                        current: 68,
                        total: 100,
                        detail: None,
                    },
                );
                return Ok(cached.segments);
            }
        }

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "subtitle".into(),
                label: "Mengekstrak audio untuk AI Transcription...".into(),
                current: 62,
                total: 100,
                detail: None,
            },
        );

        let audio_wav = self.ctx.job_dir.join(format!("audio_16k_{}.wav", idx));
        let duration = payload.end - payload.start;

        if !audio_wav.exists() {
            crate::transcription::audio::extract_audio_segment(
                &current_video.to_string_lossy(),
                0.0,
                duration,
                &audio_wav,
                None,
                &self.ctx.deps.ytdlp,
            )
            .await?;
        } else {
            log::info!("Menggunakan audio segmen dari cache: {:?}", audio_wav);
        }

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "subtitle".into(),
                label: "Menyiapkan AI Whisper...".into(),
                current: 65,
                total: 100,
                detail: None,
            },
        );

        let model_path = crate::transcription::whisper::ensure_model_exists(whisper_model).await?;
        let transcriber = crate::transcription::whisper::WhisperTranscriber::new(&model_path)?;

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "subtitle".into(),
                label: "Menjalankan Transkripsi Teks (Whisper)...".into(),
                current: 70,
                total: 100,
                detail: None,
            },
        );
        let segments = transcriber.transcribe(&audio_wav).await?;

        if let Some(source_fp) = fingerprint(current_video) {
            let _ = write_json_cache(
                transcript_cache_path,
                &SegmentTranscriptCacheEntry {
                    whisper_model: whisper_model.to_string(),
                    source_fingerprint: source_fp,
                    segments: segments.clone(),
                },
            );
            // Buang transcript model lain untuk segmen ini (housekeeping).
            crate::orchestrator::job_cache::prune_other_transcripts(
                &self.ctx.job_dir,
                idx,
                &transcript_cache_path.to_string_lossy(),
            );
        }

        Ok(segments)
    }
}
