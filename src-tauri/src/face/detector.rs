use crate::ai::onnx::OnnxModelManager;
use ndarray::Array4;
use std::cmp::Ordering;

/// Hasil deteksi satu wajah (lepas dari backend detector lama rustface/SeetaFace).
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedFace {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub score: f32,
    /// 5 landmark: mata kanan, mata kiri, ujung hidung, sudut mulut kanan, sudut mulut kiri.
    pub landmarks: [(f32, f32); 5],
}

/// Wrapper detektor wajah berbasis **YuNet** (ONNX, model registry `face`).
///
/// Menggantikan rustface/SeetaFace (frontal-only, tanpa landmark). Decoding
/// mengikuti spesifikasi YuNet di OpenCV (`face_detect.cpp`): output
/// `cls/obj/bbox/kps` per stride 8/16/32, skor = `sqrt(cls*obj)`, lalu NMS.
pub struct FaceDetectorWrapper {
    manager: OnnxModelManager,
}

const SCORE_THRESHOLD: f32 = 0.55;
const NMS_THRESHOLD: f32 = 0.3;
const MIN_FACE_SIDE: f32 = 16.0;
const STRIDES: [usize; 3] = [8, 16, 32];

impl FaceDetectorWrapper {
    pub fn new() -> Result<Self, String> {
        let manager = OnnxModelManager::from_registry("face")
            .map_err(|e| format!("Model detektor wajah tidak terdaftar di registry: {}", e))?;
        Ok(Self { manager })
    }

    pub async fn ensure_loaded(&self) -> Result<(), String> {
        self.manager
            .ensure_loaded()
            .await
            .map_err(|e| e.to_string())
    }

    /// Deteksi wajah pada citra grayscale (row-major, 1 byte/piksel).
    pub fn detect_faces(
        &mut self,
        image_data: &[u8],
        width: u32,
        height: u32,
    ) -> Vec<DetectedFace> {
        let (w, h) = (width as usize, height as usize);
        if w == 0 || h == 0 || image_data.len() < w * h {
            return Vec::new();
        }

        let mut session = match self.manager.get_session() {
            Ok(s) => s,
            Err(e) => {
                log::warn!("Sesi detektor wajah YuNet tidak tersedia: {}", e);
                return Vec::new();
            }
        };

        // YuNet: input RGB nilai piksel mentah 0–255, ukuran dikelipatkan ke 32.
        let pad_w = (w + 31) / 32 * 32;
        let pad_h = (h + 31) / 32 * 32;
        let plane = pad_w * pad_h;
        let mut input = vec![0f32; 3 * plane];
        for y in 0..h {
            let row = &image_data[y * w..y * w + w];
            for (x, &v) in row.iter().enumerate() {
                let idx = y * pad_w + x;
                let f = v as f32;
                input[idx] = f;
                input[plane + idx] = f;
                input[2 * plane + idx] = f;
            }
        }

        let tensor = match Array4::from_shape_vec((1, 3, pad_h, pad_w), input) {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };
        let tensor = match ort::value::Tensor::from_array(tensor) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("Gagal membuat tensor YuNet: {}", e);
                return Vec::new();
            }
        };

        let input_name = session.inputs()[0].name().to_string();
        let outputs = match session.run(ort::inputs![input_name.as_str() => tensor]) {
            Ok(o) => o,
            Err(e) => {
                log::warn!("Inferensi YuNet gagal: {}", e);
                return Vec::new();
            }
        };

        let mut candidates = Vec::new();
        for &stride in &STRIDES {
            let (cols, rows) = (pad_w / stride, pad_h / stride);
            let Some(cls) = extract_tensor(&outputs, &format!("cls_{}", stride)) else {
                continue;
            };
            let Some(obj) = extract_tensor(&outputs, &format!("obj_{}", stride)) else {
                continue;
            };
            let Some(bbox) = extract_tensor(&outputs, &format!("bbox_{}", stride)) else {
                continue;
            };
            let Some(kps) = extract_tensor(&outputs, &format!("kps_{}", stride)) else {
                continue;
            };

            for r in 0..rows {
                for c in 0..cols {
                    let idx = r * cols + c;
                    let score = (clamp01(channel_value(&cls, 0, idx))
                        * clamp01(channel_value(&obj, 0, idx)))
                        .sqrt();
                    if score < SCORE_THRESHOLD {
                        continue;
                    }

                    let cx = (c as f32 + channel_value(&bbox, 0, idx)) * stride as f32;
                    let cy = (r as f32 + channel_value(&bbox, 1, idx)) * stride as f32;
                    let bw = channel_value(&bbox, 2, idx).exp() * stride as f32;
                    let bh = channel_value(&bbox, 3, idx).exp() * stride as f32;
                    if bw < MIN_FACE_SIDE || bh < MIN_FACE_SIDE {
                        continue;
                    }

                    let mut landmarks = [(0.0f32, 0.0f32); 5];
                    for (n, lm) in landmarks.iter_mut().enumerate() {
                        *lm = (
                            (channel_value(&kps, 2 * n, idx) + c as f32) * stride as f32,
                            (channel_value(&kps, 2 * n + 1, idx) + r as f32) * stride as f32,
                        );
                    }

                    candidates.push(DetectedFace {
                        x: (cx - bw / 2.0).round() as i32,
                        y: (cy - bh / 2.0).round() as i32,
                        width: bw.round() as i32,
                        height: bh.round() as i32,
                        score,
                        landmarks,
                    });
                }
            }
        }

        nms(candidates, NMS_THRESHOLD)
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Salin satu tensor output menjadi `(dims, data)` agar tidak meminjam sesi.
fn extract_tensor(
    outputs: &ort::session::SessionOutputs,
    name: &str,
) -> Option<(Vec<usize>, Vec<f32>)> {
    let (shape, data) = outputs[name].try_extract_tensor::<f32>().ok()?;
    Some((
        shape.iter().map(|&d| d as usize).collect(),
        data.to_vec(),
    ))
}

/// Ambil nilai channel `c` pada posisi spasial `idx`, mendukung layout
/// `(1, C, H, W)` (channel-major) maupun `(1, H*W, C)` (location-major).
fn channel_value(tensor: &(Vec<usize>, Vec<f32>), c: usize, idx: usize) -> f32 {
    let (dims, data) = tensor;
    match dims.len() {
        4 => {
            let hw = dims[2] * dims[3];
            data.get(c * hw + idx).copied().unwrap_or(0.0)
        }
        3 => {
            let channels = dims[2];
            data.get(idx * channels + c).copied().unwrap_or(0.0)
        }
        2 => {
            let channels = dims[1];
            data.get(idx * channels + c).copied().unwrap_or(0.0)
        }
        _ => 0.0,
    }
}

fn iou(a: &DetectedFace, b: &DetectedFace) -> f32 {
    let x1 = a.x.max(b.x) as f32;
    let y1 = a.y.max(b.y) as f32;
    let x2 = (a.x + a.width).min(b.x + b.width) as f32;
    let y2 = (a.y + a.height).min(b.y + b.height) as f32;
    let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let area_a = (a.width * a.height).max(0) as f32;
    let area_b = (b.width * b.height).max(0) as f32;
    let union = area_a + area_b - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn nms(mut dets: Vec<DetectedFace>, iou_threshold: f32) -> Vec<DetectedFace> {
    dets.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));
    let mut keep: Vec<DetectedFace> = Vec::new();
    for det in dets {
        if keep.iter().all(|k| iou(k, &det) <= iou_threshold) {
            keep.push(det);
        }
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(x: i32, y: i32, w: i32, h: i32, score: f32) -> DetectedFace {
        DetectedFace {
            x,
            y,
            width: w,
            height: h,
            score,
            landmarks: [(0.0, 0.0); 5],
        }
    }

    #[test]
    fn test_nms_suppresses_overlapping_lower_score() {
        let kept = nms(
            vec![
                face(0, 0, 100, 100, 0.70),
                face(10, 10, 100, 100, 0.95),
                face(300, 300, 80, 80, 0.80),
            ],
            0.3,
        );
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].x, 10); // skor tertinggi dipertahankan pertama
        assert_eq!(kept[1].x, 300);
    }

    #[test]
    fn test_channel_value_layouts() {
        // (1, C=2, H=2, W=2) channel-major: channel 1, idx 3 -> elemen ke-7
        let chw = (
            vec![1, 2, 2, 2],
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        );
        assert_eq!(channel_value(&chw, 1, 3), 7.0);
        assert_eq!(channel_value(&chw, 0, 2), 2.0);

        // (1, N=4, C=2) location-major: idx 3, channel 1 -> elemen ke-7
        let nhwc = (
            vec![1, 4, 2],
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        );
        assert_eq!(channel_value(&nhwc, 1, 3), 7.0);
        assert_eq!(channel_value(&nhwc, 0, 1), 2.0);
    }
}
