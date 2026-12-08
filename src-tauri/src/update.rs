use serde::Serialize;
use std::sync::{Arc, Mutex};

/// Snapshot status updater yang dikirim ke frontend.
///
/// Frontend melakukan polling `update_status` (bukan event Tauri) agar
/// perilaku sama seperti upstream Cliptzy/MyLPG: state disimpan di backend
/// dan ditarik saat fase download/install berlangsung.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// idle | checking | up-to-date | available | downloading |
    /// ready | applying | error
    pub phase: String,
    pub current_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub update_ready: bool,
    /// Unix timestamp dalam milidetik.
    pub updated_at: i64,
}

/// `Clone` wajib: store ditangkap oleh closure `FnMut + Send` pada
/// `download_and_install`, jadi tidak bisa meminjam `&AppState`.
#[derive(Clone, Default)]
pub struct UpdateStateStore(Arc<Mutex<Option<UpdateState>>>);

impl UpdateStateStore {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    pub fn get(&self) -> Option<UpdateState> {
        self.0.lock().ok()?.clone()
    }

    pub fn set(&self, state: UpdateState) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = Some(state);
        }
    }
}

pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
