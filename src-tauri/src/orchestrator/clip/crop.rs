use super::models::ClipPayload;
use super::ClipVideoUseCase;
use crate::error::CliptzyError;
use crate::orchestrator::job_cache::{cache_file, write_json_cache};
use crate::orchestrator::pipeline::{emit_progress, ProgressEvent};
use crate::processing::cropper::{create_crop_strategy, OutputConfig};
use std::path::{Path, PathBuf};

impl ClipVideoUseCase {
    pub(super) async fn crop_phase(
        &self,
        payload: &ClipPayload,
        source_video: &Path,
        cropped_video: &Path,
        total_duration: f64,
    ) -> Result<PathBuf, CliptzyError> {
        if payload.crop_mode == "none" {
            emit_progress(
                &self.ctx.app_handle, self.ctx.job_id.as_deref(),
                &ProgressEvent {
                    stage: "crop".into(),
                    label: "Mempertahankan resolusi asli (tanpa crop)...".into(),
                    current: 50,
                    total: 100,
                    detail: None,
                },
            );
            log::info!(
                "crop_mode=none, melewati proses crop untuk {:?}",
                source_video
            );
            return Ok(source_video.to_path_buf());
        }

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "crop".into(),
                label: "Memotong & menyesuaikan rasio video...".into(),
                current: 40,
                total: 100,
                detail: None,
            },
        );

        let keyframes = self.resolve_face_keyframes(payload, source_video).await;

        let hw_accel =
            crate::processing::ffmpeg::hwaccel::HwAccel::detect(Some(&self.ctx.config.hw_accel));
        let crop_out_config = OutputConfig {
            hw_accel: hw_accel.clone(),
            debug_ass_path: None, // Debug OSD (MSI Afterburner style) is burned post-crop in subtitle phase
            broll_dir: self.ctx.config.broll_dir.clone(),
            ..OutputConfig::default()
        };

        // B-Roll bisa dimatikan terpisah: mode Split B-Roll jatuh ke crop default.
        let effective_crop_mode = if payload.crop_mode == "split_broll"
            && !self.ctx.config.ai.use_broll
        {
            log::warn!("Aset B-Roll nonaktif — memakai crop default sebagai pengganti Split B-Roll");
            "default"
        } else {
            payload.crop_mode.as_str()
        };
        let cropper = create_crop_strategy(effective_crop_mode);
        let handle_clone = self.ctx.app_handle.clone();
        let job_id_clone = self.ctx.job_id.clone();

        let crop_cmd = cropper
            .build_command(
                source_video,
                cropped_video,
                &crop_out_config,
                keyframes.as_deref(),
            )?
            .on_progress(move |prog| {
                if let Some(time) = prog.time {
                    let current_sec = time.as_secs_f64();
                    if total_duration > 0.0 {
                        let mut pct = (current_sec / total_duration) * 100.0;
                        if pct > 99.9 {
                            pct = 99.9;
                        }
                        emit_progress(
                            &handle_clone,
                            job_id_clone.as_deref(),
                            &ProgressEvent {
                                stage: "crop".into(),
                                label: format!(
                                    "Memotong & menyesuaikan rasio video... ({:.1}%)",
                                    pct
                                ),
                                current: pct as u32,
                                total: 100,
                                detail: None,
                            },
                        );
                    }
                }
            });

        let crop_process = crop_cmd.spawn().await.map_err(|e| CliptzyError::FFmpeg {
            code: -1,
            message: format!("Spawn failed: {}", e),
        })?;

        // Jalankan wait() di task terpisah: wait() wajib dipakai agar stderr
        // FFmpeg terkuras oleh progress reader internal (tanpa itu pipe penuh
        // dan FFmpeg terblokir selamanya — penyebab hang setelah deteksi wajah).
        let mut wait_handle = tokio::spawn(async move { crop_process.wait().await });
        tokio::select! {
            biased;
            result = &mut wait_handle => {
                match result {
                    Ok(Ok(_output)) => {}
                    Ok(Err(e)) => {
                        return Err(CliptzyError::FFmpeg {
                            code: -1,
                            message: format!("Crop failed: {}", e),
                        });
                    }
                    Err(e) => {
                        return Err(CliptzyError::FFmpeg {
                            code: -1,
                            message: format!("Crop task gagal: {}", e),
                        });
                    }
                }
            }
            _ = self.ctx.cancel_token.cancelled() => {
                log::warn!("Membatalkan proses crop untuk job ini saja...");
                wait_handle.abort();
                kill_ffmpeg_for_output(cropped_video);
                return Err(CliptzyError::Config(
                    "Proses crop dibatalkan oleh pengguna".into(),
                ));
            }
        }

        Ok(cropped_video.to_path_buf())
    }

    async fn resolve_face_keyframes(
        &self,
        payload: &ClipPayload,
        source_video: &Path,
    ) -> Option<Vec<crate::face::models::FaceKeyframe>> {
        // Determine which crop modes need face tracking.
        let needs_tracking = matches!(
            payload.crop_mode.as_str(),
            "full_face" | "center_face" | "multi_face" | "split_face"
        );
        if !needs_tracking {
            return None;
        }

        emit_progress(
            &self.ctx.app_handle, self.ctx.job_id.as_deref(),
            &ProgressEvent {
                stage: "crop".into(),
                label: "Menganalisa wajah (AI Tracking)...".into(),
                current: 45,
                total: 100,
                detail: None,
            },
        );

        let tracking_mode = self.ctx.config.face_tracking_mode.clone();

        // Multi‑face mode uses the dedicated detector returning two sets of keyframes.
        if payload.crop_mode == "multi_face" {
            // Attempt to load cached multi‑face data first.
            let cache_path = cache_file(
                &self.ctx.job_dir,
                &format!("multi_face_{}.json", payload.segment_index),
            );

            // If a cached file exists we will use it; otherwise we compute and cache.
            if cache_path.exists() {
                match crate::orchestrator::job_cache::read_json_cache::<
                    crate::face::models::MultiFaceData,
                >(&cache_path)
                {
                    Some(cached) => {
                        let mut combined = cached.face_1_keyframes;
                        combined.extend(cached.face_2_keyframes);
                        return Some(combined);
                    }
                    None => {
                        // Cache miss – will compute below.
                    }
                }
            }

            match crate::face::tracker::get_two_faces_normalized_centers(
                source_video,
                1.0,
                tracking_mode,
                Some(self.ctx.app_handle.clone()),
                self.ctx.job_id.clone(),
                self.ctx.cancel_token.clone(),
                None,
            )
            .await
            {
                Ok((multi_data, _)) => {
                    // Cache the multi‑face result for future runs.
                    let _ = write_json_cache(&cache_path, &multi_data);
                    let mut combined = multi_data.face_1_keyframes;
                    combined.extend(multi_data.face_2_keyframes);
                    Some(combined)
                }
                Err(e) => {
                    log::warn!("Multi‑face tracking failed: {}. Fallback to center.", e);
                    None
                }
            }
        } else {
            // Existing single‑face path.
            match crate::face::tracker::get_face_keyframes(
                source_video,
                1.0,
                tracking_mode,
                Some(self.ctx.app_handle.clone()),
                self.ctx.job_id.clone(),
                self.ctx.cancel_token.clone(),
                None,
            )
            .await
            {
                Ok((kfs, _)) => Some(kfs),
                Err(e) => {
                    log::warn!("Face tracking failed: {}. Fallback to center.", e);
                    None
                }
            }
        }
    }

    #[allow(dead_code)]
    async fn resolve_debug_ass_path(&self, source_video: &Path, idx: u32) -> Option<String> {
        if !self.ctx.config.debug_mode {
            return None;
        }

        let emotion_cache_path = cache_file(&self.ctx.job_dir, &format!("emotions_{}.json", idx));
        let whisper_model = if self.ctx.config.subtitle.whisper_model.is_empty() {
            "tiny".to_string()
        } else {
            self.ctx.config.subtitle.whisper_model.clone()
        };
        let ass_out = self.ctx.job_dir.join(format!(
            "debug_boxes_{}_{}.ass",
            idx,
            crate::orchestrator::job_cache::sanitize_cache_token(&whisper_model)
        ));

        crate::transcription::ass_writer::try_generate_emotion_debug_ass(
            source_video,
            &emotion_cache_path,
            &ass_out,
        )
        .await
        .map(|p| p.to_string_lossy().to_string())
    }
}

/// Bunuh proses ffmpeg yang command line-nya memuat nama file output ini saja
/// (tidak membunuh ffmpeg milik job/program lain).
fn kill_ffmpeg_for_output(output: &Path) {
    let Some(file_name) = output.file_name().map(|n| n.to_string_lossy().to_string()) else {
        return;
    };
    #[cfg(windows)]
    {
        let script = format!(
            "Get-CimInstance Win32_Process -Filter \"Name='ffmpeg.exe'\" | Where-Object {{ $_.CommandLine -like '*{file_name}*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}",
            file_name = file_name.replace('\'', "''")
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("pkill").args(["-f", &file_name]).status();
    }
}
