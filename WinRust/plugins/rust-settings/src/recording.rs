use super::*;
use crate::encoding::*;

const OPTIONS: [(&str, &str, &[u32], u32); 4] = [
    ("Video frame rate", "FrameRate", FPS, 30),
    ("Maximum resolution", "Resolution", SIZE, 1080),
    ("Video bitrate", "Bitrate", RATE, 0),
    ("Video encoder", "Codec", CODEC, 0),
];

pub(crate) fn choices(id: usize) -> (Vec<String>, Option<usize>) {
    let (_, key, values, fallback) = OPTIONS[id];
    let current = value(key, values, fallback);
    let names = values.iter().map(|n| match id {
        0 => format!("{n} fps"),
        1 => format!("{n}p"),
        2 if *n == 0 => "Automatic".into(),
        2 => format!("{n} kbps"),
        _ if *n == 1 => "HEVC (H.265)".into(),
        _ => "H.264 (AVC)".into(),
    }).collect();
    (names, values.iter().position(|n| *n == current))
}

pub(crate) fn row(id: usize) -> Row {
    fn label<const ID: usize>() -> String {
        let (labels, current) = choices(ID);
        labels[current.unwrap_or(0)].clone()
    }
    let values: [fn() -> String; 4] = [label::<0>, label::<1>, label::<2>, label::<3>];
    Row::Cycle(OPTIONS[id].0.into(), values[id], Op::Recording(id))
}

pub(crate) fn apply(id: usize, i: usize) -> bool {
    let Some((_, key, values, _)) = OPTIONS.get(id) else { return false };
    values.get(i).is_some_and(|v| sys::set_hkcu_dword(KEY, key, *v))
}
