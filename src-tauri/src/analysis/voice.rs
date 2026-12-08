use super::{AnalysisSegment, EmotionAnalyzer, EmotionLabel};
use crate::ai::onnx::OnnxModelManager;
use crate::error::CliptzyError;
use crate::orchestrator::pipeline::ProgressEvent;
use hound::WavReader;
use log::info;
use ndarray::Array2;
use std::path::Path;
use tokio::sync::broadcast::Sender;
use tokio_util::sync::CancellationToken;

pub struct VoiceEmotionAnalyzer {
    model: OnnxModelManager,
}

impl VoiceEmotionAnalyzer {
    pub fn new() -> Self {
        let model_info = crate::ai::onnx::find_model("voice");
        Self {
            model: OnnxModelManager::new(
                model_info.map(|m| m.file).unwrap_or("emotion2vec_plus_base.onnx"),
                model_info.map(|m| m.url).unwrap_or(""),
            ),
        }
    }

    async fn ensure_model(&self, _progress: &Sender<ProgressEvent>) -> Result<(), CliptzyError> {
        self.model.ensure_loaded().await
    }
}

/// Linear classification head emotion2vec+ (file sidecar `voice_head` di registry).
#[derive(serde::Deserialize)]
struct Emotion2VecHead {
    labels: Vec<String>,
    weight: Vec<Vec<f32>>,
    bias: Vec<f32>,
}

// Map label emotion2vec+ (angry, disgusted, fearful, happy, neutral, other, sad,
// surprised, unknown) ke EmotionLabel. `other`/`unknown` tidak menghasilkan segmen.
fn map_emotion2vec_label(label: &str) -> Option<EmotionLabel> {
    match label.to_lowercase().as_str() {
        "angry" => Some(EmotionLabel::Angry),
        "disgusted" => Some(EmotionLabel::Angry),
        "fearful" => Some(EmotionLabel::Fear),
        "happy" => Some(EmotionLabel::Happy),
        "neutral" => Some(EmotionLabel::Neutral),
        "sad" => Some(EmotionLabel::Sad),
        "surprised" => Some(EmotionLabel::Shock),
        _ => None,
    }
}

/// Mean-pool fitur frame emotion2vec+ menjadi satu vektor utterance.
/// Mendukung layout `(1, frames, 768)` maupun `(1, 768, frames)`.
fn mean_pool_features(shape: &[usize], data: &[f32], dim: usize) -> Vec<f32> {
    let mut pooled = vec![0f32; dim];
    if shape.len() == 3 && shape[2] == dim {
        let frames = shape[1];
        for (i, &v) in data.iter().enumerate() {
            pooled[i % dim] += v;
        }
        if frames > 0 {
            for v in pooled.iter_mut() {
                *v /= frames as f32;
            }
        }
    } else if shape.len() == 3 && shape[1] == dim {
        let frames = shape[2];
        for (i, &v) in data.iter().enumerate() {
            pooled[i / frames.max(1)] += v;
        }
        if frames > 0 {
            for v in pooled.iter_mut() {
                *v /= frames as f32;
            }
        }
    }
    pooled
}

// Simple Audio Resampling Helper
fn resample(samples: &[f32], from_sr: usize, to_sr: usize) -> Vec<f32> {
    if from_sr == to_sr {
        return samples.to_vec();
    }
    let ratio = from_sr as f32 / to_sr as f32;
    let mut resampled = Vec::with_capacity((samples.len() as f32 / ratio) as usize + 1);
    let mut i = 0.0;
    while (i as usize) < samples.len() {
        resampled.push(samples[i as usize]);
        i += ratio;
    }
    resampled
}

// Voice Activity Detection (Energy-based)
fn run_vad(samples: &[f32], sample_rate: usize, threshold: f32) -> Vec<(usize, usize)> {
    let window_size = sample_rate / 10; // 100ms
    let mut chunks = Vec::new();
    let mut in_speech = false;
    let mut start_idx = 0;

    for (i, window) in samples.chunks(window_size).enumerate() {
        let energy: f32 = window.iter().map(|&x| x.powi(2)).sum::<f32>() / window.len() as f32;
        let is_speech = energy > threshold;

        if is_speech && !in_speech {
            in_speech = true;
            start_idx = i * window_size;
        } else if !is_speech && in_speech {
            in_speech = false;
            let end_idx = i * window_size;
            if end_idx - start_idx > sample_rate / 2 {
                // min 0.5s duration
                chunks.push((start_idx, end_idx));
            }
        }
    }

    if in_speech {
        let end_idx = samples.len();
        if end_idx - start_idx > sample_rate / 2 {
            chunks.push((start_idx, end_idx));
        }
    }

    chunks
}

#[async_trait::async_trait]
impl EmotionAnalyzer for VoiceEmotionAnalyzer {
    fn name(&self) -> &str {
        "Voice Emotion Analyzer (Wav2Vec2 SER ONNX)"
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
                format!("Failed to read WAV: {}", e),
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

        if spec.channels == 2 {
            samples = samples
                .chunks(2)
                .map(|c| {
                    if c.len() == 2 {
                        (c[0] + c[1]) / 2.0
                    } else {
                        c[0]
                    }
                })
                .collect();
        }

        // 2. Resample to 16kHz
        let target_sr = 16000;
        let resampled = resample(&samples, sample_rate, target_sr);

        let mut segments = Vec::new();
        if resampled.is_empty() {
            return Ok(segments);
        }

        // 3. VAD
        let speech_chunks = run_vad(&resampled, target_sr, 0.0005); // threshold empirically determined

        // Linear head emotion2vec+ (sidecar registry `voice_head`): backbone ONNX
        // hanya mengeluarkan fitur per-frame; klasifikasi dilakukan manual di sini.
        let head_info = crate::ai::onnx::find_model("voice_head");
        let head_path = crate::ai::onnx::ensure_model_downloaded(
            head_info
                .map(|m| m.file)
                .unwrap_or("emotion2vec_head.json"),
            head_info.map(|m| m.url).unwrap_or(""),
        )
        .await?;
        let head_content = std::fs::read_to_string(&head_path).map_err(CliptzyError::Io)?;
        let head: Emotion2VecHead = serde_json::from_str(&head_content).map_err(|e| {
            CliptzyError::Model(format!("Gagal parse head emotion2vec: {}", e))
        })?;

        let mut guard = self.model.get_session()?;
        let session = &mut *guard;
        let input_name = session.inputs()[0].name().to_string();
        let output_name = session.outputs()[0].name().to_string();

        for (i, &(start_idx, end_idx)) in speech_chunks.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(CliptzyError::Cancelled);
            }

            if i % 2 == 0 {
                let _ = progress.send(ProgressEvent {
                    stage: "voice_ser".into(),
                    label: format!("Analyzing voice emotion: {}/{}", i + 1, speech_chunks.len()),
                    current: (i as f32 / speech_chunks.len() as f32 * 100.0) as u32,
                    total: 100,
                    detail: None,
                });
            }

            let chunk = &resampled[start_idx..end_idx];
            let max_len = target_sr * 10; // 10 seconds max input to avoid OOM
            let input_len = chunk.len().min(max_len);

            // Input shape: (batch_size, sequence_length)
            let mut input_tensor = Array2::<f32>::zeros((1, input_len));
            for j in 0..input_len {
                input_tensor[[0, j]] = chunk[j];
            }

            let tensor = ort::value::Tensor::from_array(input_tensor)
                .map_err(|e| CliptzyError::Model(format!("Tensor error: {}", e)))?;

            let outputs_res = session.run(ort::inputs![input_name.as_str() => tensor]);

            if let Ok(outputs) = outputs_res {
                if let Ok((shape, feats)) =
                    outputs[output_name.as_str()].try_extract_tensor::<f32>()
                {
                    let dims: Vec<usize> = shape.iter().map(|&d| d as usize).collect();
                    let dim = head.weight.first().map(|w| w.len()).unwrap_or(768);
                    let pooled = mean_pool_features(&dims, feats, dim);

                    // logits = W·pooled + b, lalu softmax
                    let mut logits = vec![0f32; head.bias.len()];
                    for (li, (row, &b)) in head
                        .weight
                        .iter()
                        .zip(head.bias.iter())
                        .enumerate()
                    {
                        logits[li] =
                            row.iter().zip(pooled.iter()).map(|(w, x)| w * x).sum::<f32>() + b;
                    }

                    let max_logit = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
                    let exp_sum: f32 = logits.iter().map(|&x| (x - max_logit).exp()).sum();

                    let mut max_prob = 0.0;
                    let mut best_emotion = None;
                    for (c, &logit) in logits.iter().enumerate() {
                        let prob = (logit - max_logit).exp() / exp_sum;
                        if prob > max_prob {
                            max_prob = prob;
                            best_emotion = head
                                .labels
                                .get(c)
                                .and_then(|l| map_emotion2vec_label(l));
                        }
                    }

                    if let Some(emotion) = best_emotion {
                        segments.push(AnalysisSegment {
                            start_time: start_idx as f64 / target_sr as f64,
                            end_time: end_idx as f64 / target_sr as f64,
                            emotion,
                            score: max_prob,
                            bounding_box: None,
                        });
                    }
                }
            }
        }

        info!(
            "Extracted {} voice emotion segments from emotion2vec+",
            segments.len()
        );
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_emotion2vec_label() {
        assert_eq!(
            map_emotion2vec_label("angry"),
            Some(EmotionLabel::Angry)
        );
        assert_eq!(
            map_emotion2vec_label("disgusted"),
            Some(EmotionLabel::Angry)
        );
        assert_eq!(
            map_emotion2vec_label("fearful"),
            Some(EmotionLabel::Fear)
        );
        assert_eq!(
            map_emotion2vec_label("happy"),
            Some(EmotionLabel::Happy)
        );
        assert_eq!(
            map_emotion2vec_label("neutral"),
            Some(EmotionLabel::Neutral)
        );
        assert_eq!(map_emotion2vec_label("sad"), Some(EmotionLabel::Sad));
        assert_eq!(
            map_emotion2vec_label("surprised"),
            Some(EmotionLabel::Shock)
        );
        // Kelas non-emosi tidak menghasilkan segmen.
        assert_eq!(map_emotion2vec_label("other"), None);
        assert_eq!(map_emotion2vec_label("unknown"), None);
    }

    #[test]
    fn test_mean_pool_features_layouts() {
        // (1, frames=2, dim=3): mean per dimensi fitur
        let pooled = mean_pool_features(&[1, 2, 3], &[1.0, 2.0, 3.0, 3.0, 4.0, 5.0], 3);
        assert_eq!(pooled, vec![2.0, 3.0, 4.0]);

        // (1, dim=3, frames=2): layout transpos
        let pooled_t = mean_pool_features(&[1, 3, 2], &[1.0, 3.0, 2.0, 4.0, 3.0, 5.0], 3);
        assert_eq!(pooled_t, vec![2.0, 3.0, 4.0]);
    }
}
