//! Local captcha OCR for the HFUT unified-authentication (Kaptcha) login page.
//!
//! The bundled model is a trimmed / fp16-compressed version of the MIT-licensed
//! `ddddocr` `common.onnx` model. The 8210-class output layer is reduced to the
//! 37 classes we need (blank + `a-z` + `0-9`) and the two large LSTM weight
//! tensors are stored as float16. See `models/captcha/README.md`.
//!
//! Inference is pure Rust (tract), so recognition works fully offline.

use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tract_onnx::prelude::*;

const MODEL_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/model.z"));

fn unpack_model() -> std::io::Result<Vec<u8>> {
    let mut decoder = flate2::read::ZlibDecoder::new(MODEL_BYTES);
    let size = env!("MODEL_SIZE").parse::<usize>().expect("build-time model length");
    let mut model = vec![0; size];
    let mut block = vec![0; 16384];
    for lane in 0..4 {
        for chunk in model[lane..].chunks_mut(block.len() * 4) {
            let data = &mut block[..chunk.len().div_ceil(4)];
            decoder.read_exact(data)?;
            for (dst, src) in chunk.iter_mut().step_by(4).zip(data.iter()) {
                *dst = *src;
            }
        }
    }
    if decoder.read(&mut [0])? != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "model length mismatch"));
    }
    Ok(model)
}
const CHARSET_JSON: &str = include_str!("../models/captcha/charset.json");

/// Kaptcha's default character set (see Kaptcha `Config`). The HFUT captcha
/// uses this subset of `a-z0-9`; restricting decoding to it improves accuracy.
const KAPTCHA_CHARS: &str = "abcde2345678gfynmnpwx";
const EXPECTED_LEN: usize = 4;
const INPUT_HEIGHT: u32 = 64;

type Model = Arc<TypedRunnableModel>;

struct Engine {
    model: Model,
    charset: Vec<String>,
}

/// The loaded model with the time of its last use, or `None` after an idle sweep.
static ENGINE: Mutex<Option<(Engine, Instant)>> = Mutex::new(None);

/// OCR only runs while a WebVPN login is in progress. Once the model has been
/// idle this long its weights are dropped instead of staying resident all day.
pub const ENGINE_IDLE_LIMIT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub text: String,
    pub confidence: f64,
}

fn init_engine() -> Result<Engine, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(CHARSET_JSON).map_err(|e| format!("OCR 字符集解析失败: {e}"))?;
    let charset: Vec<String> = parsed
        .get("charset")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "OCR 字符集格式无效".to_string())?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();
    if charset.len() != 37 || charset.first().map(String::as_str) != Some("") {
        return Err("OCR 字符集与模型不匹配".to_string());
    }

    let model = {
        let bytes = unpack_model().map_err(|e| format!("解压 OCR 模型失败: {e}"))?;
        tract_onnx::onnx()
            .model_for_read(&mut Cursor::new(bytes))
            .map_err(|e| format!("解析 OCR 模型失败: {e}"))?
    };
    let model = model
        .into_optimized()
        .map_err(|e| format!("优化 OCR 模型失败: {e}"))?
        .into_runnable()
        .map_err(|e| format!("加载 OCR 模型失败: {e}"))?;

    Ok(Engine { model, charset })
}

/// Free the resident model when it has been idle for at least `limit`.
/// Returns true only when a model was dropped; an in-flight recognition
/// keeps it loaded and is simply revisited by the next sweep.
pub fn release_if_idle(limit: Duration) -> bool {
    let mut slot = match ENGINE.try_lock() {
        Ok(slot) => slot,
        Err(_) => return false,
    };
    let idle = match slot.as_ref() {
        Some((_, last_used)) => last_used.elapsed() >= limit,
        None => false,
    };
    idle && slot.take().is_some()
}

fn preprocess(bytes: &[u8]) -> Result<ndarray::Array4<f32>, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("验证码图片解码失败: {e}"))?
        .to_rgb8();
    if img.width() == 0 || img.height() == 0 || img.width() > 800 || img.height() > 800 {
        return Err("验证码图片尺寸异常".to_string());
    }
    let (w, h) = (img.width(), img.height());
    let new_w = ((w as f32 * INPUT_HEIGHT as f32 / h as f32).round() as u32).max(1);
    let resized = image::imageops::resize(
        &img,
        new_w,
        INPUT_HEIGHT,
        image::imageops::FilterType::Lanczos3,
    );
    let luma = image::DynamicImage::ImageRgb8(resized).to_luma8();
    let (w, h) = (luma.width() as usize, luma.height() as usize);
    let mut tensor = ndarray::Array4::<f32>::zeros((1, 1, h, w));
    for y in 0..h {
        for x in 0..w {
            let v = luma.get_pixel(x as u32, y as u32)[0] as f32;
            tensor[[0, 0, y, x]] = (v / 255.0 - 0.5) / 0.5;
        }
    }
    Ok(tensor)
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut exps: Vec<f32> = logits.iter().map(|v| (v - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum > 0.0 {
        for v in exps.iter_mut() {
            *v /= sum;
        }
    }
    exps
}

struct Decoded {
    text: String,
    confidence: f64,
}

/// Greedy CTC decoding. Output layout from the OCR model is `[seq, 1, classes]`.
fn ctc_decode(
    charset: &[String],
    output: &ndarray::ArrayViewD<f32>,
    allowed: Option<&[bool]>,
) -> Decoded {
    let view = output.view();
    let shape = view.shape();
    let (seq_len, classes, batch_axis_second) = match shape.len() {
        3 => {
            if shape[1] == 1 {
                (shape[0], shape[2], true)
            } else if shape[0] == 1 {
                (shape[1], shape[2], false)
            } else {
                return Decoded {
                    text: String::new(),
                    confidence: 0.0,
                };
            }
        }
        2 => (shape[0], shape[1], true),
        _ => {
            return Decoded {
                text: String::new(),
                confidence: 0.0,
            }
        }
    };

    let mut text = String::new();
    let mut prev = usize::MAX;
    let mut conf_sum = 0.0f64;
    let mut conf_count = 0usize;
    let mut row = vec![0f32; classes];

    for t in 0..seq_len {
        for (c, slot) in row.iter_mut().enumerate() {
            *slot = match shape.len() {
                3 if batch_axis_second => view[[t, 0, c]],
                3 => view[[0, t, c]],
                _ => view[[t, c]],
            };
        }
        let probs = softmax(&row);
        let mut best = usize::MAX;
        let mut best_prob = f32::NEG_INFINITY;
        for c in 0..classes {
            if let Some(mask) = allowed {
                if !mask[c] {
                    continue;
                }
            }
            if probs[c] > best_prob {
                best = c;
                best_prob = probs[c];
            }
        }
        if best == usize::MAX {
            continue;
        }
        if best != prev {
            if !charset[best].is_empty() {
                text.push_str(&charset[best]);
                conf_sum += best_prob as f64;
                conf_count += 1;
            }
        }
        prev = best;
    }

    Decoded {
        text,
        confidence: if conf_count > 0 {
            conf_sum / conf_count as f64
        } else {
            0.0
        },
    }
}

fn build_allowed_mask(charset: &[String], allowed_chars: &str) -> Vec<bool> {
    charset
        .iter()
        .map(|c| c.is_empty() || allowed_chars.contains(c.as_str()))
        .collect()
}

fn is_valid_captcha(text: &str) -> bool {
    text.len() == EXPECTED_LEN
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// Recognise a JPEG/PNG captcha image and return the 4-character code.
pub fn recognize(image_bytes: &[u8]) -> Result<OcrResult, String> {
    let tensor = preprocess(image_bytes)?;
    let mut slot = ENGINE.lock().map_err(|_| "OCR 引擎锁异常".to_string())?;
    if slot.is_none() {
        let engine = init_engine()?;
        *slot = Some((engine, Instant::now()));
    }
    // `slot` is populated either just above or by an earlier recognition.
    let (guard, last_used) = match slot.as_mut() {
        Some(engine) => engine,
        None => return Err("OCR 引擎未初始化".to_string()),
    };
    *last_used = Instant::now();

    let outputs = guard
        .model
        .run(tvec!(Tensor::from(tensor).into()))
        .map_err(|e| format!("OCR 推理失败: {e}"))?;
    let output = outputs
        .first()
        .ok_or_else(|| "OCR 模型没有输出".to_string())?
        .to_plain_array_view::<f32>()
        .map_err(|e| format!("OCR 输出解析失败: {e}"))?;

    let restricted_mask = build_allowed_mask(&guard.charset, KAPTCHA_CHARS);
    let restricted = ctc_decode(&guard.charset, &output, Some(&restricted_mask));
    if is_valid_captcha(&restricted.text) {
        return Ok(OcrResult {
            text: restricted.text,
            confidence: restricted.confidence,
        });
    }

    // Fallback for a changed captcha charset: decode over a-z + 0-9.
    let broad = ctc_decode(&guard.charset, &output, None);
    if is_valid_captcha(&broad.text) {
        return Ok(OcrResult {
            text: broad.text,
            confidence: broad.confidence,
        });
    }

    Err("未能识别出 4 位验证码".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both tests share one global engine, so they must not interleave.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn lock_serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn packed_model_is_byte_identical() {
        assert_eq!(unpack_model().unwrap().as_slice(), include_bytes!("../models/captcha/kaptcha.onnx").as_slice());
    }

    #[test]
    fn recognises_bundled_examples() {
        let _serial = lock_serial();
        let examples: [(&str, &[u8]); 4] = [
            ("p854", include_bytes!("../tests/fixtures/captcha_p854.jpg")),
            ("dg2c", include_bytes!("../tests/fixtures/captcha_dg2c.jpg")),
            ("5pfp", include_bytes!("../tests/fixtures/captcha_5pfp.jpg")),
            ("x54a", include_bytes!("../tests/fixtures/captcha_x54a.png")),
        ];
        for (expected, bytes) in examples {
            let result = recognize(bytes).expect("recognize");
            assert_eq!(result.text, expected);
            assert!(result.confidence > 0.5);
        }
    }

    #[test]
    fn idle_engine_is_released_and_reloads() {
        let _serial = lock_serial();
        let sample = include_bytes!("../tests/fixtures/captcha_p854.jpg");
        assert_eq!(recognize(sample).expect("recognize").text, "p854");
        assert!(!release_if_idle(Duration::from_secs(3600)));
        assert!(release_if_idle(Duration::ZERO));
        assert!(!release_if_idle(Duration::ZERO));
        assert_eq!(recognize(sample).expect("recognize after release").text, "p854");
    }
}
