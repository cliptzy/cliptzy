use super::{AnalysisSegment, EmotionAnalyzer, EmotionLabel};
use crate::ai::onnx::{ensure_model_downloaded, OnnxModelManager};
use crate::error::CliptzyError;
use crate::orchestrator::pipeline::ProgressEvent;
use log::info;
use ndarray::Array2;
use std::path::Path;
use tokenizers::Tokenizer;
use tokio::sync::broadcast::Sender;
use tokio_util::sync::CancellationToken;

pub struct TextSentimentAnalyzer {
    model: OnnxModelManager,
}

impl TextSentimentAnalyzer {
    pub fn new() -> Self {
        let model_info = crate::ai::onnx::find_model("text");
        let file = model_info.map(|m| m.file).unwrap_or("thymos_emotion_int8.onnx");
        let url = model_info.map(|m| m.url).unwrap_or("");
        Self {
            model: OnnxModelManager::new(file, url),
        }
    }

    async fn ensure_assets(
        &self,
        _progress: &Sender<ProgressEvent>,
    ) -> Result<std::path::PathBuf, CliptzyError> {
        self.model.ensure_loaded().await?;

        let tokenizer_info = crate::ai::onnx::find_model("text_tokenizer");
        let tok_file = tokenizer_info
            .map(|m| m.file)
            .unwrap_or("thymos_tokenizer.json");
        let tok_url = tokenizer_info.map(|m| m.url).unwrap_or("");

        let tokenizer_path = ensure_model_downloaded(tok_file, tok_url).await?;
        Ok(tokenizer_path)
    }
}

/// Threshold terkalibrasi per label GoEmotions dari `labels.json` upstream
/// (urutan: admiration, amusement, anger, annoyance, approval, caring, confusion,
/// curiosity, desire, disappointment, disapproval, disgust, embarrassment,
/// excitement, fear, gratitude, grief, joy, love, nervousness, optimism, pride,
/// realization, relief, remorse, sadness, surprise, neutral).
const GOEMOTIONS_THRESHOLDS: [f32; 28] = [
    0.3300, 0.2365, 0.1763, 0.1569, 0.1552, 0.2100, 0.2494, 0.1762, 0.2545, 0.1533, 0.1837,
    0.2100, 0.2850, 0.1962, 0.2665, 0.4717, 0.1996, 0.2738, 0.4381, 0.2550, 0.2777, 0.2380,
    0.1725, 0.1841, 0.2835, 0.2024, 0.2178, 0.2491,
];

/// Kelompokkan label GoEmotions ke `EmotionLabel` (ekstensi grouping Ekman pada
/// paper GoEmotions; confusion dipetakan ke Confused, curiosity dilewati).
fn goemotions_group(idx: usize) -> Option<EmotionLabel> {
    match idx {
        // anger, annoyance, disapproval, disgust
        2 | 3 | 10 | 11 => Some(EmotionLabel::Angry),
        // admiration, amusement, approval, caring, desire, excitement, gratitude,
        // joy, love, optimism, pride, relief
        0 | 1 | 4 | 5 | 8 | 13 | 15 | 17 | 18 | 20 | 21 | 23 => Some(EmotionLabel::Happy),
        // fear, nervousness
        14 | 19 => Some(EmotionLabel::Fear),
        // disappointment, embarrassment, grief, remorse, sadness
        9 | 12 | 16 | 24 | 25 => Some(EmotionLabel::Sad),
        // realization, surprise
        22 | 26 => Some(EmotionLabel::Shock),
        // confusion
        6 => Some(EmotionLabel::Confused),
        // neutral
        27 => Some(EmotionLabel::Neutral),
        // curiosity (7) tidak dipetakan
        _ => None,
    }
}

/// Pilih emosi grup dengan probabilitas tertinggi yang melewati threshold
/// terkalibrasi labelnya. Output ONNX thymos sudah berupa probabilitas
/// (sigmoid di dalam graph); bila nilai di luar [0,1] diasumsikan logit.
fn grouped_goemotions_emotion(raw: &[f32]) -> Option<(EmotionLabel, f32)> {
    let needs_sigmoid = raw.iter().any(|&v| !(0.0..=1.0).contains(&v));
    let prob = |idx: usize| -> f32 {
        match raw.get(idx) {
            Some(&v) if needs_sigmoid => 1.0 / (1.0 + (-v).exp()),
            Some(&v) => v,
            None => 0.0,
        }
    };

    let mut best: Option<(EmotionLabel, f32)> = None;
    for idx in 0..GOEMOTIONS_THRESHOLDS.len() {
        let Some(group) = goemotions_group(idx) else {
            continue;
        };
        let p = prob(idx);
        if p >= GOEMOTIONS_THRESHOLDS[idx]
            && best.as_ref().map(|(_, bp)| p > *bp).unwrap_or(true)
        {
            best = Some((group, p));
        }
    }
    best
}

#[derive(serde::Deserialize)]
struct TranscriptSegment {
    start: f64,
    end: f64,
    text: String,
}

#[derive(serde::Deserialize)]
struct TranscriptWrapper {
    #[serde(default)]
    segments: Vec<TranscriptSegment>,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum TranscriptData {
    Wrapped(TranscriptWrapper),
    Direct(Vec<TranscriptSegment>),
}

/// Bentuk cache transkrip di SQLite (`cache_entries`): `SegmentTranscriptCacheEntry`
/// dengan field `segments` (field lain diabaikan).
#[derive(serde::Deserialize)]
struct DbTranscriptEntry {
    #[serde(default)]
    segments: Vec<TranscriptSegment>,
}

/// Muat segmen transkrip dari cache SQLite terlebih dahulu (jalur pipeline saat ini),
/// dengan fallback ke file fisik untuk cache lama sebelum migrasi SQLite.
fn load_transcript_segments(input_path: &Path) -> Result<Vec<TranscriptSegment>, CliptzyError> {
    if let Some(entry) =
        crate::orchestrator::job_cache::read_json_cache::<DbTranscriptEntry>(input_path)
    {
        return Ok(entry.segments);
    }

    let file_content = std::fs::read_to_string(input_path).map_err(|e| {
        CliptzyError::Io(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("Failed to read transcript at {:?}: {}", input_path, e),
        ))
    })?;

    match serde_json::from_str::<TranscriptData>(&file_content) {
        Ok(TranscriptData::Wrapped(w)) => Ok(w.segments),
        Ok(TranscriptData::Direct(d)) => Ok(d),
        Err(e) => Err(CliptzyError::Model(format!(
            "Failed to parse transcript JSON at {:?}: {}",
            input_path, e
        ))),
    }
}

#[async_trait::async_trait]
impl EmotionAnalyzer for TextSentimentAnalyzer {
    fn name(&self) -> &str {
        "Multilingual Text Emotion Analyzer (Thymos ONNX)"
    }

    async fn analyze(
        &self,
        input_path: &Path,
        cancel: &CancellationToken,
        progress: &Sender<ProgressEvent>,
    ) -> Result<Vec<AnalysisSegment>, CliptzyError> {
        // Muat transkrip terlebih dahulu (dari SQLite, fallback file lama)
        // agar gagal cepat sebelum memuat model ONNX.
        let transcript = load_transcript_segments(input_path)?;

        let tokenizer_path = self.ensure_assets(progress).await?;

        let tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| CliptzyError::Model(format!("Failed to load tokenizer: {}", e)))?;

        if transcript.is_empty() {
            info!("Transcript is empty, returning 0 text emotions");
            return Ok(vec![]);
        }

        let mut guard = self.model.get_session()?;
        let session = &mut *guard;
        let has_token_type_ids = session.inputs().iter().any(|inp| inp.name() == "token_type_ids");
        let output_name = session
            .outputs()
            .first()
            .map(|o| o.name().to_string())
            .unwrap_or_else(|| "logits".to_string());

        let mut segments = Vec::new();

        for (i, t_seg) in transcript.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(CliptzyError::Cancelled);
            }

            let text = t_seg.text.trim();
            if text.is_empty() {
                continue;
            }

            if i % 10 == 0 {
                let _ = progress.send(ProgressEvent {
                    stage: "text_sentiment".into(),
                    label: format!("Analyzing text sentiment: {}/{}", i + 1, transcript.len()),
                    current: (i as f32 / transcript.len() as f32 * 100.0) as u32,
                    total: 100,
                    detail: None,
                });
            }

            let encoding = tokenizer
                .encode(text, true)
                .map_err(|e| CliptzyError::Model(format!("Tokenizer encode failed: {}", e)))?;

            let input_ids = encoding.get_ids().to_vec();
            let attention_mask = encoding.get_attention_mask().to_vec();

            // Handle chunking (konteks training thymos: 96 token termasuk BOS/EOS)
            let max_tokens = 96;
            let chunks_count = (input_ids.len() + max_tokens - 1) / max_tokens;
            if chunks_count == 0 {
                continue;
            }

            let chunk_duration = (t_seg.end - t_seg.start) / chunks_count as f64;

            for c in 0..chunks_count {
                let start_idx = c * max_tokens;
                let end_idx = (start_idx + max_tokens).min(input_ids.len());
                let slice_ids = &input_ids[start_idx..end_idx];
                let slice_mask = &attention_mask[start_idx..end_idx];

                let seq_len = slice_ids.len();
                let mut input_ids_tensor = Array2::<i64>::zeros((1, seq_len));
                let mut mask_tensor = Array2::<i64>::zeros((1, seq_len));

                for j in 0..seq_len {
                    input_ids_tensor[[0, j]] = slice_ids[j] as i64;
                    mask_tensor[[0, j]] = slice_mask[j] as i64;
                }

                let ids_ort = ort::value::Tensor::from_array(input_ids_tensor)
                    .map_err(|e| CliptzyError::Model(format!("Tensor error: {}", e)))?;
                let mask_ort = ort::value::Tensor::from_array(mask_tensor)
                    .map_err(|e| CliptzyError::Model(format!("Tensor error: {}", e)))?;

                let outputs_res = if has_token_type_ids {
                    let type_ids = Array2::<i64>::zeros((1, seq_len));
                    let type_ort = ort::value::Tensor::from_array(type_ids)
                        .map_err(|e| CliptzyError::Model(format!("Tensor error: {}", e)))?;
                    session.run(ort::inputs![
                        "input_ids" => ids_ort,
                        "attention_mask" => mask_ort,
                        "token_type_ids" => type_ort
                    ])
                } else {
                    session.run(ort::inputs![
                        "input_ids" => ids_ort,
                        "attention_mask" => mask_ort
                    ])
                };

                if let Ok(outputs) = outputs_res {
                    if let Ok((_shape, probs)) =
                        outputs[output_name.as_str()].try_extract_tensor::<f32>()
                    {
                        // Output thymos adalah probabilitas sigmoid per label
                        // (multi-label); kelompokkan ke Ekman dengan threshold
                        // terkalibrasi per label.
                        if let Some((emotion, score)) = grouped_goemotions_emotion(probs) {
                            segments.push(AnalysisSegment {
                                start_time: t_seg.start + (c as f64 * chunk_duration),
                                end_time: t_seg.start + ((c + 1) as f64 * chunk_duration),
                                emotion,
                                score,
                                bounding_box: None,
                            });
                        }
                    }
                }
            }
        }

        info!(
            "Extracted {} text emotions from Thymos (GoEmotions)",
            segments.len()
        );
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grouped_goemotions_emotion() {
        // Urutan label: 0 admiration, 1 amusement, 2 anger, 3 annoyance, 4 approval,
        // 5 caring, 6 confusion, 7 curiosity, 8 desire, 9 disappointment,
        // 10 disapproval, 11 disgust, 12 embarrassment, 13 excitement, 14 fear,
        // 15 gratitude, 16 grief, 17 joy, 18 love, 19 nervousness, 20 optimism,
        // 21 pride, 22 realization, 23 relief, 24 remorse, 25 sadness,
        // 26 surprise, 27 neutral.
        let mut probs = vec![0.05f32; 28];
        probs[2] = 0.80; // anger -> Angry
        probs[17] = 0.60; // joy -> Happy (lebih rendah dari anger)
        let (label, score) = grouped_goemotions_emotion(&probs).unwrap();
        assert_eq!(label, EmotionLabel::Angry);
        assert!((score - 0.80).abs() < 1e-6);

        // Di bawah threshold terkalibrasi labelnya -> tidak ada segmen.
        let mut weak = vec![0.05f32; 28];
        weak[2] = 0.10; // anger threshold 0,1763
        assert!(grouped_goemotions_emotion(&weak).is_none());

        // curiosity tidak dipetakan ke grup mana pun.
        let mut curious = vec![0.05f32; 28];
        curious[7] = 0.90;
        assert!(grouped_goemotions_emotion(&curious).is_none());

        // disgust (11) masuk grup Angry.
        let mut disgust = vec![0.05f32; 28];
        disgust[11] = 0.55;
        assert_eq!(
            grouped_goemotions_emotion(&disgust).unwrap().0,
            EmotionLabel::Angry
        );

        // Nilai di luar [0,1] diperlakukan sebagai logit (sigmoid).
        let mut logits = vec![-3.0f32; 28];
        logits[26] = 2.0; // surprise -> Shock, sigmoid(2)≈0,88 > 0,2178
        assert_eq!(
            grouped_goemotions_emotion(&logits).unwrap().0,
            EmotionLabel::Shock
        );
    }

    #[test]
    fn test_deserialize_transcript_formats() {
        // Flat array
        let flat_json = r#"[{"start": 1.0, "end": 2.5, "text": "Ampun bang!"}]"#;
        let res: TranscriptData = serde_json::from_str(flat_json).unwrap();
        match res {
            TranscriptData::Direct(d) => {
                assert_eq!(d.len(), 1);
                assert_eq!(d[0].text, "Ampun bang!");
            }
            _ => panic!("Expected Direct variant"),
        }

        // Wrapped cache object
        let wrapped_json = r#"{
            "whisper_model": "large-v3-turbo",
            "segments": [
                {"id": 0, "start": 0.0, "end": 2.0, "text": "Lorong kematian"}
            ]
        }"#;
        let res2: TranscriptData = serde_json::from_str(wrapped_json).unwrap();
        match res2 {
            TranscriptData::Wrapped(w) => {
                assert_eq!(w.segments.len(), 1);
                assert_eq!(w.segments[0].text, "Lorong kematian");
            }
            _ => panic!("Expected Wrapped variant"),
        }
    }

    #[test]
    fn test_deserialize_db_transcript_entry_shape() {
        // Bentuk payload `SegmentTranscriptCacheEntry` di tabel `cache_entries` SQLite.
        let json = r#"{"whisper_model":"small","source_fingerprint":{"size":123,"modified_secs":456},"segments":[{"id":0,"text":"Ampun bang!","start":0.5,"end":2.0,"words":[{"word":"Ampun","start":0.5,"end":1.0,"probability":0.9}]}]}"#;
        let entry: DbTranscriptEntry = serde_json::from_str(json).unwrap();
        assert_eq!(entry.segments.len(), 1);
        assert_eq!(entry.segments[0].text, "Ampun bang!");
        assert_eq!(entry.segments[0].start, 0.5);
        assert_eq!(entry.segments[0].end, 2.0);
    }

    #[test]
    fn test_load_real_tokenizer_if_present() {
        let path = crate::paths::app_data_dir()
            .join("models")
            .join("thymos_tokenizer.json");
        if path.exists() {
            let tok = tokenizers::Tokenizer::from_file(&path).expect("Failed to load tokenizer");
            let encoding = tok
                .encode("Ampun bang, jangan bunuh saya!", true)
                .expect("Failed to encode Indonesian text");
            assert!(!encoding.get_ids().is_empty());
            println!("Tokens: {:?}", encoding.get_tokens());
        }
    }
}

