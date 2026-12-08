use crate::processing::ffmpeg::filters::{FilterGraph, FilterNode};

pub fn apply_vfx(
    graph: &mut FilterGraph,
    input_v: &str,
    input_idx: &mut usize,
    start_time: f64,
    end_time: f64,
) -> (String, String) {
    let vfx_keyed_name = format!("vfx_keyed_{}", input_idx);
    let vfx_input = format!("{}:v", input_idx);
    let vfx_delayed_name = format!("vfx_delayed_{}", input_idx);

    let setpts = FilterNode::new("setpts")
        .param("expr", &format!("PTS-STARTPTS+{}/TB", start_time))
        .inputs(&[vfx_input.as_str()])
        .outputs(&[vfx_delayed_name.as_str()]);

    let chromakey = FilterNode::new("chromakey")
        .param("color", "0x00FF00")
        .param("similarity", "0.2")
        .inputs(&[vfx_delayed_name.as_str()])
        .outputs(&[vfx_keyed_name.as_str()]);

    let output_name = format!("v_vfx_{}", input_idx);
    let enable_param = if end_time > start_time {
        format!("'between(t,{:.2},{:.2})'", start_time, end_time)
    } else {
        format!("'gte(t,{:.2})'", start_time)
    };

    let overlay = FilterNode::new("overlay")
        .param("x", "(W-w)/2")
        .param("y", "(H-h)/2")
        .param("eof_action", "pass")
        .param("enable", &enable_param)
        .inputs(&[input_v, vfx_keyed_name.as_str()])
        .outputs(&[output_name.as_str()]);

    graph.add_node(setpts);
    graph.add_node(chromakey);
    graph.add_node(overlay);

    let a_input = format!("{}:a", input_idx);
    let a_delayed = format!("a_vfx_delayed_{}", input_idx);
    let start_ms = (start_time * 1000.0).round() as u64;
    let adelay = FilterNode::new("adelay")
        .param("delays", &format!("{}|{}", start_ms, start_ms))
        .inputs(&[a_input.as_str()])
        .outputs(&[a_delayed.as_str()]);

    graph.add_node(adelay);

    *input_idx += 1;
    (output_name, a_delayed)
}

/// SFX murni audio (MP3 dari MyInstants): tidak ada overlay video,
/// cukup delay agar berbunyi tepat di timestamp yang dijadwalkan.
pub fn apply_sfx_audio(
    graph: &mut FilterGraph,
    input_idx: &mut usize,
    start_time: f64,
    end_time: f64,
) -> String {
    let a_input = format!("{}:a", input_idx);
    let trim_output = format!("a_sfx_trim_{}", input_idx);
    let output = format!("a_sfx_{}", input_idx);
    let start_ms = (start_time * 1000.0).round() as u64;
    let segment_duration = (end_time - start_time).max(0.1);

    // Potong di ujung segmen agar SFX yang lebih panjang tidak bocor ke audio berikutnya.
    let atrim = FilterNode::new("atrim")
        .param("end", &format!("{:.2}", segment_duration))
        .inputs(&[a_input.as_str()])
        .outputs(&[trim_output.as_str()]);
    graph.add_node(atrim);

    let adelay = FilterNode::new("adelay")
        .param("delays", &format!("{}|{}", start_ms, start_ms))
        .inputs(&[trim_output.as_str()])
        .outputs(&[output.as_str()]);

    graph.add_node(adelay);
    *input_idx += 1;
    output
}
