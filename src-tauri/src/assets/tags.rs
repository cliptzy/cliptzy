/// Pemetaan keyword generik → emosi. Dipakai untuk tag dari provider
/// (VFX/SFX) tanpa bergantung pada nama efek tertentu.
pub fn tags_to_emotions(text: &str, extra: &[String]) -> Vec<String> {
    const RULES: &[(&str, &str)] = &[
        ("boom", "shock"),
        ("shock", "shock"),
        ("scare", "fear"),
        ("scream", "fear"),
        ("laugh", "happy"),
        ("haha", "happy"),
        ("funny", "happy"),
        ("cry", "sad"),
        ("sad", "sad"),
        ("disappoint", "sad"),
        ("confused", "confused"),
        ("what", "confused"),
        ("huh", "confused"),
        ("angry", "angry"),
        ("rage", "angry"),
        ("slam", "angry"),
        ("surrender", "fear"),
        ("menyerah", "fear"),
    ];

    let haystack = text.to_lowercase();
    let mut found: Vec<String> = Vec::new();
    for (keyword, emotion) in RULES {
        if haystack.contains(keyword) && !found.iter().any(|e| e == emotion) {
            found.push((*emotion).to_string());
        }
    }
    for emotion in extra {
        if !found.iter().any(|e| e.eq_ignore_ascii_case(emotion)) {
            found.push(emotion.clone());
        }
    }
    if found.is_empty() {
        found.push("neutral".to_string());
    }
    found
}
