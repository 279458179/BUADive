//! Optional Windows speech. Only the final answer goes to the local process, through stdin.
use crate::install::piper;
use anyhow::{anyhow, ensure, Result};
use buadive_voice::{SpeechFeedbackGuard, VoiceEngine};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{mpsc, watch},
};

/// A single consumer owns the speaker. A new request supersedes the previous answer.
pub struct Speaker {
    pending: watch::Sender<Option<String>>,
    guard: SpeechFeedbackGuard,
}

impl Speaker {
    pub fn start(rt: &tokio::runtime::Runtime, voice: VoiceEngine) -> Self {
        let (pending, mut requests) = watch::channel::<Option<String>>(None);
        let guard = voice.speech_guard().clone();
        rt.spawn(async move {
            while requests.changed().await.is_ok() {
                let Some(text) = requests.borrow_and_update().clone() else {
                    continue;
                };
                let guard = voice.speech_guard();
                let Ok(dir) = piper::directory() else {
                    continue;
                };
                if !piper::ready(&dir) {
                    continue;
                }
                let Some(spoken) = guard.begin_utterance(&text, 0) else {
                    continue;
                };
                // A new task may have replaced the reply during the disk checks.
                if requests.has_changed().unwrap_or(true) {
                    guard.cancel_on_barge_in();
                    continue;
                }
                voice.monitor_feedback();
                crate::notch::wake();
                let (tx, rx) = mpsc::channel(6);
                let active = guard.clone();
                let device =
                    tokio::task::spawn_blocking(move || buadive_voice::play_speech(rx, active));
                let result = tokio::select! {
                    result = synthesize(&dir,&spoken,tx) => result,
                    _ = interrupted(guard) => Ok(()),
                };
                if let Err(e) = result {
                    tracing::warn!("Local speech synthesis failed: {e:#}");
                }
                if let Ok(Err(e)) = device.await {
                    tracing::warn!("Local speech playback failed: {e:#}");
                }
                guard.finish_utterance();
                crate::notch::wake();
            }
        });
        Self { pending, guard }
    }

    pub fn stop(&self) {
        self.pending.send_replace(None);
        self.guard.cancel_on_barge_in();
    }

    pub fn read(&self, answer: &str) {
        if self.guard.mode() != buadive_core::VoiceFeedbackMode::Silent && !answer.trim().is_empty()
        {
            self.pending.send_replace(Some(answer.to_owned()));
        }
    }
}

async fn interrupted(guard: &SpeechFeedbackGuard) {
    while guard.is_speaking() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Feed bounded lines for low time to first audio. Never split UTF-8 inside a code point.
/// Chinese has no spaces, so a line also ends at a sentence break (。！？；) or a soft pause (，、)
/// once the line is long enough for the first audio to feel instant.
fn phrases(text: &str) -> String {
    let mut out = String::new();
    let mut len = 0usize;
    let mut sentence = 0usize;
    for c in text.chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                out.push(' ');
                len += 1;
            }
            continue;
        }
        out.push(c);
        len += 1;
        sentence += 1;
        let sentence_end = matches!(c, '.' | '?' | '!' | '。' | '？' | '！' | '；');
        let clause_end = matches!(c, ',' | '，' | '、' | ';' | '…');
        if sentence_end {
            sentence = 0;
        }
        let brk = len >= 300
            || (sentence_end && (sentence == 0 && len >= 12 || len >= 40))
            || (clause_end && len >= 32)
            || len >= 70;
        if brk {
            out.push('\n');
            len = 0;
            sentence = 0;
        }
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// 把 Piper 输出的 22050 Hz 中文语音线性重采样到播放端使用的 16 kHz。分块流式处理，保留块间插值状态。
struct Resampler {
    step: f64,
    pos: f64,
    prev: i16,
    has_prev: bool,
}

impl Resampler {
    fn new(from_rate: u32, to_rate: u32) -> Self {
        Self {
            step: f64::from(from_rate) / f64::from(to_rate),
            pos: 0.0,
            prev: 0,
            has_prev: false,
        }
    }

    fn push(&mut self, input: &[i16], out: &mut Vec<i16>) {
        if input.is_empty() {
            return;
        }
        let mut buf: Vec<i16> = Vec::with_capacity(input.len() + 1);
        if self.has_prev {
            buf.push(self.prev);
        }
        buf.extend_from_slice(input);
        while (self.pos.floor() as usize) + 1 < buf.len() {
            let i = self.pos.floor() as usize;
            let frac = self.pos - i as f64;
            let s = f64::from(buf[i]) * (1.0 - frac) + f64::from(buf[i + 1]) * frac;
            out.push(s.round() as i16);
            self.pos += self.step;
        }
        self.pos -= (buf.len() - 1) as f64;
        self.prev = *input.last().unwrap();
        self.has_prev = true;
    }
}

async fn synthesize(dir: &Path, text: &str, audio: mpsc::Sender<Vec<i16>>) -> Result<()> {
    let model = piper::model_for(text);
    let rate = piper::sample_rate(model);
    let mut child = tokio::process::Command::new(dir.join("piper/piper.exe"))
        .current_dir(dir)
        .args(["--model", model, "--output_raw"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("Missing Piper input"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Missing Piper audio"))?;
    let write = async move {
        stdin.write_all(phrases(text).as_bytes()).await?;
        drop(stdin);
        Ok::<_, anyhow::Error>(())
    };
    let read = async move {
        let mut buf = [0u8; 4096];
        let mut spare = 0;
        let mut received = false;
        let mut resampler = (rate != 16_000).then(|| Resampler::new(rate, 16_000));
        loop {
            let n = tokio::time::timeout(Duration::from_secs(30), stdout.read(&mut buf[spare..]))
                .await??;
            if n == 0 {
                break;
            }
            let used = spare + n;
            let pcm: Vec<i16> = buf[..used]
                .chunks_exact(2)
                .map(|s| i16::from_le_bytes([s[0], s[1]]))
                .collect();
            let pcm = match resampler.as_mut() {
                Some(r) => {
                    let mut out = Vec::with_capacity(pcm.len() * 3 / 4 + 4);
                    r.push(&pcm, &mut out);
                    out
                }
                None => pcm,
            };
            spare = used % 2;
            if spare != 0 {
                buf[0] = buf[used - 1];
            }
            if used >= 2 && !pcm.is_empty() {
                audio
                    .send(pcm)
                    .await
                    .map_err(|_| anyhow!("Playback closed"))?;
                received = true;
            }
        }
        ensure!(
            received && spare == 0,
            "Missing or incomplete speech samples"
        );
        Ok::<_, anyhow::Error>(())
    };
    tokio::try_join!(write, read)?;
    ensure!(child.wait().await?.success(), "Piper exited with an error");
    Ok(())
}

#[test]
fn long_replies_keep_all_words_and_bound_the_first_chunk() {
    let text = format!("{}{}", "A short sentence. ".repeat(42), "語".repeat(601));
    let split = phrases(&text);
    assert!(split.lines().count() > 4);
    assert!(split.lines().all(|line| line.chars().count() <= 340));
    assert_eq!(
        text.split_whitespace().collect::<String>(),
        split.split_whitespace().collect::<String>()
    );
}

#[test]
fn chinese_replies_break_into_short_lines_and_keep_every_character() {
    let text = "好的，已经帮你打开了计算器。接下来我会输入十二加三十四，然后读取屏幕上的结果并告诉你。如果还需要别的操作，直接告诉我就可以。";
    let split = phrases(text);
    let lines: Vec<&str> = split.lines().collect();
    assert!(lines.len() >= 2, "expected several short lines, got {split:?}");
    assert!(lines.iter().all(|l| l.chars().count() <= 70));
    let strip: String = split.chars().filter(|c| !c.is_whitespace()).collect();
    let orig: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(strip, orig);
}

#[test]
fn chinese_voice_choice_follows_the_reply_script() {
    assert_eq!(piper::model_for("已打开记事本"), piper::ZH_MODEL);
    assert_eq!(piper::model_for("Opened Notepad"), piper::MODEL);
    assert_eq!(piper::sample_rate(piper::ZH_MODEL), 22050);
    assert_eq!(piper::sample_rate(piper::MODEL), 16000);
}

#[test]
fn resampler_turns_22050_into_16000_without_gaps_or_clicks() {
    let input: Vec<i16> = (0..22_050).map(|i| (((i as f32) / 22_050.0 * std::f32::consts::TAU).sin() * 10_000.0) as i16).collect();
    let mut r = Resampler::new(22_050, 16_000);
    let mut out = Vec::new();
    for chunk in input.chunks(1234) {
        r.push(chunk, &mut out);
    }
    assert!((out.len() as i32 - 16_000).abs() <= 3, "got {} samples", out.len());
    // No jump larger than the signal's own slope between neighbours.
    assert!(out.windows(2).all(|w| (w[0] as i32 - w[1] as i32).abs() < 6_000));
}

#[tokio::test]
#[ignore = "Downloads pinned Windows Piper voices (English + Chinese) into a test folder and synthesizes without playing audio"]
async fn verify_local_voice() -> Result<()> {
    let dir = std::env::var_os("BUADIVE_PIPER_TEST_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("buadive-piper-{}", std::process::id()))
        });
    piper::install(dir.clone(), |_| {}).await?;
    ensure!(piper::ready(&dir));
    let (tx, mut rx) = mpsc::channel(6);
    let consume = async {
        let mut samples: Vec<i16> = Vec::new();
        while let Some(block) = rx.recv().await {
            samples.extend(block);
        }
        ensure!(samples.len() > 8000 && samples.iter().any(|s| s.unsigned_abs() > 500));
        println!("Received {} real 16 kHz samples", samples.len());
        Ok::<_, anyhow::Error>(())
    };
    tokio::try_join!(
        synthesize(&dir, "Hello, this is a local voice test.", tx),
        consume
    )?;
    let (tx, mut rx) = mpsc::channel(6);
    let consume_zh = async {
        let mut samples: Vec<i16> = Vec::new();
        while let Some(block) = rx.recv().await {
            samples.extend(block);
        }
        ensure!(samples.len() > 8000 && samples.iter().any(|s| s.unsigned_abs() > 300));
        println!("Received {} real 16 kHz samples from the Chinese voice", samples.len());
        Ok::<_, anyhow::Error>(())
    };
    tokio::try_join!(synthesize(&dir, "你好，我是 BUA Dive，已经帮你打开了计算器。", tx), consume_zh)?;
    Ok(())
}
