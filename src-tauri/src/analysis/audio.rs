use super::{AnalysisSegment, EmotionAnalyzer, EmotionLabel};
use crate::ai::onnx::OnnxModelManager;
use crate::error::CliptzyError;
use crate::orchestrator::pipeline::ProgressEvent;
use hound::WavReader;
use log::info;
use ndarray::Array2;
use std::collections::HashMap;
use std::path::Path;
use tokio::sync::broadcast::Sender;
use tokio_util::sync::CancellationToken;

pub struct AudioEventAnalyzer {
    model: OnnxModelManager,
}

impl AudioEventAnalyzer {
    pub fn new() -> Self {
        let model_info = crate::ai::onnx::find_model("audio");
        let file = model_info.map(|m| m.file).unwrap_or("dasheng_audioset.onnx");
        let url = model_info.map(|m| m.url).unwrap_or("");
        Self {
            model: OnnxModelManager::new(file, url),
        }
    }

    async fn ensure_model(&self, _progress: &Sender<ProgressEvent>) -> Result<(), CliptzyError> {
        self.model.ensure_loaded().await
    }
}

// Map AudioSet label index to EmotionLabel based on Google AudioSet ontology
fn map_audioset_to_emotion(idx: usize) -> Option<EmotionLabel> {
    match idx {
        // Shouting, yelling, belligerent vocalizations -> Angry
        8 | 9 | 11 | 12 | 13 => Some(EmotionLabel::Angry), // Shout, Bellow, Yell, Battle cry, Children shouting
        39 => Some(EmotionLabel::Angry),                    // Grunt
        396 => Some(EmotionLabel::Angry),                   // Slap, smack

        // Screaming -> Fear
        14 => Some(EmotionLabel::Fear), // Screaming

        // Laughter, joyful vocalizations -> Happy
        10 => Some(EmotionLabel::Happy), // Whoop
        16 | 17 | 18 | 19 | 20 | 21 => Some(EmotionLabel::Happy), // Laughter, Baby laughter, Giggle, Snicker, Belly laugh, Chuckle
        49 | 50 => Some(EmotionLabel::Happy),                     // Cheering, Applause

        // Crying, groaning, sadness -> Sad
        22 | 23 | 24 | 25 | 26 => Some(EmotionLabel::Sad), // Crying/sobbing, Baby cry, Whimper, Wail/moan, Sigh
        38 => Some(EmotionLabel::Sad),                     // Groan

        // Explosive events, gunshots -> Shock
        418 | 419 | 420 | 421 => Some(EmotionLabel::Shock), // Gunshot, Machine gun, Fusillade, Artillery fire
        426 | 427 => Some(EmotionLabel::Shock),             // Explosion, Boom

        _ => None,
    }
}

#[async_trait::async_trait]
impl EmotionAnalyzer for AudioEventAnalyzer {
    fn name(&self) -> &str {
        "Audio Event Analyzer (Dasheng ONNX)"
    }

    async fn analyze(
        &self,
        input_path: &Path,
        cancel: &CancellationToken,
        progress: &Sender<ProgressEvent>,
    ) -> Result<Vec<AnalysisSegment>, CliptzyError> {
        self.ensure_model(progress).await?;

        // 1. Read WAV file
        let mut reader = WavReader::open(input_path).map_err(|e| {
            CliptzyError::Io(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to read WAV at {:?}: {}", input_path, e),
            ))
        })?;

        let spec = reader.spec();
        let sample_rate = spec.sample_rate as usize;

        let mut samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Int => reader
                .samples::<i16>()
                .map(|s| s.unwrap_or(0) as f32 / 32768.0)
                .collect(),
            hound::SampleFormat::Float => {
                reader.samples::<f32>().map(|s| s.unwrap_or(0.0)).collect()
            }
        };

        // Convert stereo to mono if needed
        if spec.channels == 2 {
            let mono: Vec<f32> = samples
                .chunks(2)
                .map(|c| {
                    if c.len() == 2 {
                        (c[0] + c[1]) / 2.0
                    } else {
                        c[0]
                    }
                })
                .collect();
            samples = mono;
        }

        // 2. Resample to 16000 Hz if needed (Dasheng requirement)
        let target_sr = 16000usize;
        let mut resampled = Vec::new();
        if sample_rate != target_sr {
            let ratio = sample_rate as f32 / target_sr as f32;
            let mut i = 0.0;
            while (i as usize) < samples.len() {
                resampled.push(samples[i as usize]);
                i += ratio;
            }
        } else {
            resampled = samples;
        }

        let mut segments = Vec::new();
        if resampled.is_empty() {
            return Ok(segments);
        }

        // 3. Dasheng mengambil waveform mentah 16 kHz (tanpa ekstraksi
        // spectrogram manual). Dipotong per 1 detik agar selaras dengan
        // bucket fusion 1 detik; output graph sudah berupa probabilitas
        // sigmoid 527 kelas AudioSet.
        let mut guard = self.model.get_session()?;
        let session = &mut *guard;
        let input_name = session.inputs()[0].name().to_string();
        let output_name = session.outputs()[0].name().to_string();

        let chunk_samples = target_sr; // 1 detik per inferensi
        let total_chunks = resampled.len().div_ceil(chunk_samples).max(1);
        let total_duration = resampled.len() as f64 / target_sr as f64;

        for (c_idx, chunk) in resampled.chunks(chunk_samples).enumerate() {
            if cancel.is_cancelled() {
                return Err(CliptzyError::Cancelled);
            }

            let _ = progress.send(ProgressEvent {
                stage: "audio_dasheng".into(),
                label: format!("Analyzing audio events: {}/{}", c_idx + 1, total_chunks),
                current: (c_idx as f32 / total_chunks as f32 * 100.0) as u32,
                total: 100,
                detail: None,
            });

            // Pad chunk terakhir dengan nol hingga tepat 1 detik.
            let mut input = vec![0f32; chunk_samples];
            input[..chunk.len()].copy_from_slice(chunk);
            let input_tensor = Array2::from_shape_vec((1, chunk_samples), input)
                .map_err(|e| CliptzyError::Model(format!("Tensor shape error: {}", e)))?;
            let tensor = ort::value::Tensor::from_array(input_tensor)
                .map_err(|e| CliptzyError::Model(format!("Tensor error: {}", e)))?;

            let outputs_res = session.run(ort::inputs![input_name.as_str() => tensor]);

            if let Ok(outputs) = outputs_res {
                if let Ok((_shape, probs)) =
                    outputs[output_name.as_str()].try_extract_tensor::<f32>()
                {
                    // Graph Dasheng hasil konversi kami sudah mengembalikan
                    // probabilitas sigmoid; jaga-jaga bila ternyata logit.
                    let needs_sigmoid = probs.iter().any(|&p| !(0.0..=1.0).contains(&p));
                    let prob_at = |idx: usize| -> f32 {
                        match probs.get(idx) {
                            Some(&v) if needs_sigmoid => 1.0 / (1.0 + (-v).exp()),
                            Some(&v) => v,
                            None => 0.0,
                        }
                    };

                    let mut chunk_emotions: HashMap<EmotionLabel, f32> = HashMap::new();
                    for i in 0..probs.len() {
                        let p = prob_at(i);
                        if p > 0.15 {
                            if let Some(emotion) = map_audioset_to_emotion(i) {
                                let entry = chunk_emotions.entry(emotion).or_insert(0.0);
                                if p > *entry {
                                    *entry = p;
                                }
                            }
                        }
                    }

                    let start_time = c_idx as f64 * (chunk_samples as f64 / target_sr as f64);
                    let end_time = (start_time + (chunk.len() as f64 / target_sr as f64))
                        .min(total_duration);

                    for (emotion, score) in chunk_emotions {
                        segments.push(AnalysisSegment {
                            start_time,
                            end_time,
                            emotion,
                            score,
                            bounding_box: None,
                        });
                    }
                }
            }
        }

        info!("Extracted {} audio events from Dasheng", segments.len());
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_audioset_to_emotion() {
        assert_eq!(map_audioset_to_emotion(8), Some(EmotionLabel::Angry)); // Shout
        assert_eq!(map_audioset_to_emotion(11), Some(EmotionLabel::Angry)); // Yell
        assert_eq!(map_audioset_to_emotion(14), Some(EmotionLabel::Fear)); // Screaming
        assert_eq!(map_audioset_to_emotion(16), Some(EmotionLabel::Happy)); // Laughter
        assert_eq!(map_audioset_to_emotion(22), Some(EmotionLabel::Sad)); // Crying
        assert_eq!(map_audioset_to_emotion(426), Some(EmotionLabel::Shock)); // Explosion
        assert_eq!(map_audioset_to_emotion(999), None);
    }
}
