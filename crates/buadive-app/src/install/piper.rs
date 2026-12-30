//! Verified Piper x64 runtime, en_US-lessac-low (16 kHz) and zh_CN-huayan-medium (22.05 kHz, 普通话, espeak cmn 音素).
use super::{download_pinned_set, models_folder, PinnedFile};
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};

pub const MODEL: &str = "en_US-lessac-low.onnx";
/// 中文（普通话）音色：zh_CN-huayan-medium，22050 Hz，pinyin 音素。回复里含汉字时自动选用。
pub const ZH_MODEL: &str = "zh_CN-huayan-medium.onnx";
const FILES: [PinnedFile; 7] = [
    ("runtime.zip", "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip",
        22477236, "f3c58906402b24f3a96d92145f58acba6d86c9b5db896d207f78dc80811efcea"),
    (MODEL, concat!("https://huggingface.co/rhasspy/piper-voices/resolve/b35e8d70c72a6e090b48d2886a80bce91d8a9593/en/en_US/lessac/low/en_US-lessac-low.onnx"),
        63201294, "f7d01dde371555732c4c314111ac79672b1a5ce2fc19266ab42178fd8df7f375"),
    ("en_US-lessac-low.onnx.json", concat!("https://huggingface.co/rhasspy/piper-voices/resolve/b35e8d70c72a6e090b48d2886a80bce91d8a9593/en/en_US/lessac/low/en_US-lessac-low.onnx.json"),
        4882, "45754dfdebb3b8661c3fc564713772deec6e064feeb5b4e9594857dc7305193a"),
    ("MODEL_CARD", concat!("https://huggingface.co/rhasspy/piper-voices/resolve/b35e8d70c72a6e090b48d2886a80bce91d8a9593/en/en_US/lessac/low/MODEL_CARD"),
        345, "f4f5b5ab354ab71dd2c71b571bcd0879b259ddfabaa5169b968a60427d0b73f3"),
    // 固定到 pinyin 重训之前的版本：phoneme_type = espeak、voice = cmn，随包 piper 2023.11.14-2 的 espeak-ng 词典（cmn_dict）可直接合成普通话。
    // （2026-12-28 之后重训的 huayan 改为 pinyin 音素，需要更新的 piper 运行时，会报 `"ai" is not a single codepoint`。）
    (ZH_MODEL, "https://huggingface.co/rhasspy/piper-voices/resolve/6992629d6fdfcf57cbf19cae34e747a532a390f6/zh/zh_CN/huayan/medium/zh_CN-huayan-medium.onnx",
        63201294, "9929917bf8cabb26fd528ea44d3a6699c11e87317a14765312420be230be0f3d"),
    ("zh_CN-huayan-medium.onnx.json", "https://huggingface.co/rhasspy/piper-voices/resolve/6992629d6fdfcf57cbf19cae34e747a532a390f6/zh/zh_CN/huayan/medium/zh_CN-huayan-medium.onnx.json",
        4822, "d521dc45504a8ccc99e325822b35946dd701840bfb07e3dbb31a40929ed6a82b"),
    ("ZH_MODEL_CARD", "https://huggingface.co/rhasspy/piper-voices/resolve/6992629d6fdfcf57cbf19cae34e747a532a390f6/zh/zh_CN/huayan/medium/MODEL_CARD",
        276, "25d7d8f7a03e9382e629c5c4f074176e7ca84e08be12a873022e91fcac98c2c7"),
];

/// 回复文本含汉字时用中文音色，否则用英文音色。
pub fn model_for(text: &str) -> &'static str {
    if buadive_core::chinese::has_chinese(text) { ZH_MODEL } else { MODEL }
}

/// 音色的原生采样率（播放端固定按 16 kHz 播放，其他采样率需要重采样）。
pub fn sample_rate(model: &str) -> u32 {
    if model == ZH_MODEL { 22050 } else { 16000 }
}

pub fn directory() -> Result<PathBuf> {
    Ok(models_folder()?.join("piper-lessac-2023.11.14-2"))
}

pub fn ready(dir: &Path) -> bool {
    dir.join("installed").is_file() && complete(dir)
}

fn complete(dir: &Path) -> bool {
    [
        "piper/piper.exe",
        "piper/onnxruntime.dll",
        "piper/piper_phonemize.dll",
        "piper/espeak-ng.dll",
        "piper/espeak-ng-data/en_dict",
    ]
    .iter()
    .all(|file| dir.join(file).is_file())
        && FILES[1..].iter().all(|(name, _, size, _)| {
            dir.join(name)
                .metadata()
                .is_ok_and(|meta| meta.len() == *size)
        })
}

pub async fn install(dir: PathBuf, mut progress: impl FnMut(u8) + Send) -> Result<()> {
    download_pinned_set(&dir, &FILES, |p| progress(p.min(98))).await?;
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(dir.join("runtime.zip"))?)?;
        archive.extract(&dir)?;
        ensure!(
            complete(&dir),
            "Incomplete Piper voice. Please retry the download."
        );
        std::fs::write(dir.join("installed"), FILES[0].3)?;
        Ok(())
    })
    .await??;
    progress(100);
    Ok(())
}
