use std::cmp::Ordering;
use std::fs;
use std::path::Path;

use rten::{Model, NodeId, Value, ValueOrView, ValueView};

use crate::i18n::{self, UiLocale};
use crate::ocr::OcrEngineBackend;
use crate::ocr::manifest::{ModelFileRole, PreprocessConfig};
use crate::ocr::storage::InstalledModelConfig;

const DEFAULT_MANGA_TARGET_SIZE: u32 = 224;
const MIN_MANGA_TARGET_SIZE: u32 = 32;
const BLANK_IMAGE_LUMA_RANGE_THRESHOLD: u8 = 4;

const DEFAULT_BOS_TOKEN_ID: i32 = 2;
const DEFAULT_EOS_TOKEN_ID: i32 = 3;
const DEFAULT_MAX_TOKENS: usize = 300;
const MIN_MAX_TOKENS: usize = 2;
const HARD_MAX_TOKENS: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub enum PreprocessOutcome {
    BlankImage,
    Ready {
        target_h: usize,
        target_w: usize,
        tensor_nchw: Vec<f32>,
    },
}

/// Parses a `vocab.txt` UTF-8 vocabulary while preserving exact 0-based line -> token-ID alignment
/// across LF, CRLF, and optional leading UTF-8 BOM inputs.
#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_manga_ocr_vocab(raw_utf8: &str) -> Result<Vec<String>, String> {
    parse_manga_ocr_vocab_locale(raw_utf8, UiLocale::Ja)
}

pub fn parse_manga_ocr_vocab_locale(
    raw_utf8: &str,
    locale: UiLocale,
) -> Result<Vec<String>, String> {
    let body = raw_utf8.strip_prefix('\u{FEFF}').unwrap_or(raw_utf8);
    if body.is_empty() {
        return Err(i18n::ocr_manga_vocab_empty_err(locale).to_string());
    }

    let mut lines: Vec<String> = body
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    if body.ends_with('\n') && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }

    if lines.len() < 10 {
        return Err(i18n::format_ocr_manga_vocab_too_few_entries(
            lines.len(),
            locale,
        ));
    }
    Ok(lines)
}

/// Precomputes normalized 1D contributor `(start_idx, weights)` taps for Pillow-compatible
/// antialiased triangle (bilinear/tent) resampling (`PIL.Image.Resampling.BILINEAR`).
///
/// When upscaling (`scale <= 1.0`), `filter_scale == 1.0` reduces to standard center-aligned
/// 2-tap linear interpolation. When downscaling (`scale > 1.0`), the triangle support expands by
/// `filter_scale = src_len / dst_len` so all covered source pixels are smoothly integrated.
pub fn compute_antialiased_triangle_taps(
    src_len: usize,
    dst_len: usize,
) -> Vec<(usize, Vec<f32>)> {
    assert!(
        src_len > 0 && dst_len > 0,
        "src_len and dst_len must be non-zero"
    );
    let scale = src_len as f32 / dst_len as f32;
    let filter_scale = scale.max(1.0);
    let support = filter_scale;

    let mut taps = Vec::with_capacity(dst_len);
    for dst_i in 0..dst_len {
        let center = (dst_i as f32 + 0.5) * scale;
        let left = ((center - support).floor() as isize).max(0) as usize;
        let right = ((center + support).ceil() as isize).clamp(0, src_len as isize) as usize;

        let mut first_non_zero: Option<usize> = None;
        let mut weights: Vec<f32> = Vec::with_capacity(right.saturating_sub(left));
        for s in left..right {
            let dist = ((s as f32 + 0.5) - center) / filter_scale;
            let w = (1.0 - dist.abs()).max(0.0);
            if w > 0.0 {
                if first_non_zero.is_none() {
                    first_non_zero = Some(s);
                }
                weights.push(w);
            } else if first_non_zero.is_some() {
                weights.push(0.0);
            }
        }
        while weights.last().is_some_and(|&w| w <= 0.0) {
            weights.pop();
        }

        let sum_w: f32 = weights.iter().sum();
        if let Some(start_idx) = first_non_zero
            && sum_w > 1e-6
        {
            let inv_sum = 1.0 / sum_w;
            for w in &mut weights {
                *w *= inv_sum;
            }
            taps.push((start_idx, weights));
        } else {
            let clamped =
                ((center - 0.5).round() as isize).clamp(0, (src_len as isize) - 1) as usize;
            taps.push((clamped, vec![1.0]));
        }
    }

    taps
}

/// Resizes an 8-bit Luma grayscale plane to `(dst_w, dst_h)` using a 2-pass separable
/// Pillow-compatible antialiased triangle filter (`f32` intermediate horizontal buffer,
/// rounded `u8` vertical output).
pub fn resize_luma_antialiased_bilinear(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: usize,
    dst_h: usize,
) -> Vec<u8> {
    let sw = src_w as usize;
    let sh = src_h as usize;
    debug_assert_eq!(src.len(), sw * sh);
    if sw == dst_w && sh == dst_h {
        return src.to_vec();
    }

    let x_taps = compute_antialiased_triangle_taps(sw, dst_w);
    let y_taps = compute_antialiased_triangle_taps(sh, dst_h);

    // Pass 1 (Horizontal): `sw -> dst_w` across `sh` rows, retaining full `f32` precision.
    let mut horiz = vec![0.0_f32; sh * dst_w];
    for sy in 0..sh {
        let src_row = &src[sy * sw..(sy + 1) * sw];
        let dst_row = &mut horiz[sy * dst_w..(sy + 1) * dst_w];
        for (dx, (start_x, weights)) in x_taps.iter().enumerate() {
            let mut acc = 0.0_f32;
            for (&px, &w) in src_row[*start_x..*start_x + weights.len()]
                .iter()
                .zip(weights.iter())
            {
                acc += (px as f32) * w;
            }
            dst_row[dx] = acc;
        }
    }

    // Pass 2 (Vertical): `sh -> dst_h` across contiguous `dst_w` rows, rounding final pixels to `u8`.
    let mut out = vec![0_u8; dst_h * dst_w];
    let mut row_acc = vec![0.0_f32; dst_w];
    for (dy, (start_y, weights)) in y_taps.iter().enumerate() {
        row_acc.fill(0.0);
        for (k, &wy) in weights.iter().enumerate() {
            let h_row = &horiz[(start_y + k) * dst_w..(start_y + k + 1) * dst_w];
            for (acc, &val) in row_acc.iter_mut().zip(h_row.iter()) {
                *acc += val * wy;
            }
        }
        let out_row = &mut out[dy * dst_w..(dy + 1) * dst_w];
        for (dst_px, &acc) in out_row.iter_mut().zip(row_acc.iter()) {
            *dst_px = acc.clamp(0.0, 255.0).round() as u8;
        }
    }

    out
}

/// Resolves the effective border padding for an installed `MangaOcr` configuration.
/// Ensures pre-existing `manga-ocr-2025` (`v2025.1.0`) installs on disk with `"border_pad_px": 4`
/// immediately use upstream `0 px` padding without requiring a 140.4 MB re-download.
pub fn resolve_effective_border_pad_px(config: &InstalledModelConfig) -> u32 {
    if config.id == "manga-ocr-2025" && config.version == "2025.1.0" {
        0
    } else {
        config.preprocess.border_pad_px
    }
}

/// Converts RGBA user crop into ITU-R BT.601 Luma grayscale, short-circuits flat blank regions,
/// applies optional median-perimeter padding (`border_pad_px`), Pillow-compatible 2-pass separable
/// antialiased triangle resizing (`224 x 224`), and 3-channel RGB Luma replication normalized by
/// `(luma_f32 - mean[c]) / std[c]`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn preprocess_manga_ocr_tensor(
    width: u32,
    height: u32,
    rgba: &[u8],
    preprocess: &PreprocessConfig,
    border_pad_px: u32,
) -> Result<PreprocessOutcome, String> {
    preprocess_manga_ocr_tensor_locale(
        width,
        height,
        rgba,
        preprocess,
        border_pad_px,
        UiLocale::Ja,
    )
}

pub fn preprocess_manga_ocr_tensor_locale(
    width: u32,
    height: u32,
    rgba: &[u8],
    preprocess: &PreprocessConfig,
    border_pad_px: u32,
    locale: UiLocale,
) -> Result<PreprocessOutcome, String> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| i18n::ocr_err_invalid_image_dimensions(locale).to_string())?;
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Err(i18n::ocr_err_empty_or_invalid_image_buffer(locale).to_string());
    }

    let w = width as usize;
    let h = height as usize;
    let mut luma_buf = Vec::with_capacity(w * h);
    let mut min_luma = u8::MAX;
    let mut max_luma = u8::MIN;

    for px in rgba.as_chunks::<4>().0 {
        let r0 = px[0] as u32;
        let g0 = px[1] as u32;
        let b0 = px[2] as u32;
        let a = px[3] as u32;
        let (r, g, b) = if a == 255 {
            (r0, g0, b0)
        } else if a == 0 {
            (255, 255, 255)
        } else {
            let inv = 255 - a;
            (
                (r0 * a + 255 * inv + 127) / 255,
                (g0 * a + 255 * inv + 127) / 255,
                (b0 * a + 255 * inv + 127) / 255,
            )
        };
        let luma = ((r * 19595 + g * 38470 + b * 7471 + 32768) >> 16) as u8;
        min_luma = min_luma.min(luma);
        max_luma = max_luma.max(luma);
        luma_buf.push(luma);
    }

    if max_luma.saturating_sub(min_luma) < BLANK_IMAGE_LUMA_RANGE_THRESHOLD {
        return Ok(PreprocessOutcome::BlankImage);
    }

    let pad = border_pad_px.min(width.min(height) / 2) as usize;
    let (src_w, src_h, src_luma) = if pad > 0 {
        let perim_cap = (w * 2 + h * 2).max(4);
        let mut perim = Vec::with_capacity(perim_cap);
        for x in 0..w {
            perim.push(luma_buf[x]);
            if h > 1 {
                perim.push(luma_buf[(h - 1) * w + x]);
            }
        }
        if h > 2 {
            for y in 1..(h - 1) {
                perim.push(luma_buf[y * w]);
                if w > 1 {
                    perim.push(luma_buf[y * w + (w - 1)]);
                }
            }
        }
        perim.sort_unstable();
        let median_luma = perim[perim.len() / 2];

        let pw = w + pad * 2;
        let ph = h + pad * 2;
        let mut padded = vec![median_luma; pw * ph];
        for y in 0..h {
            let src_row = &luma_buf[y * w..(y + 1) * w];
            let dst_start = (y + pad) * pw + pad;
            padded[dst_start..dst_start + w].copy_from_slice(src_row);
        }
        (pw as u32, ph as u32, padded)
    } else {
        (width, height, luma_buf)
    };

    let target_w = preprocess
        .target_width
        .unwrap_or(DEFAULT_MANGA_TARGET_SIZE)
        .max(MIN_MANGA_TARGET_SIZE) as usize;
    let target_h = preprocess
        .target_height
        .unwrap_or(DEFAULT_MANGA_TARGET_SIZE)
        .max(MIN_MANGA_TARGET_SIZE) as usize;

    let resized_luma =
        resize_luma_antialiased_bilinear(&src_luma, src_w, src_h, target_w, target_h);

    let resolve_param = |vals: &[f32], c: usize, default_val: f32| -> f32 {
        vals.get(c)
            .or_else(|| vals.first())
            .copied()
            .unwrap_or(default_val)
    };
    let means = [
        resolve_param(&preprocess.mean, 0, 0.5),
        resolve_param(&preprocess.mean, 1, 0.5),
        resolve_param(&preprocess.mean, 2, 0.5),
    ];
    let stds = [
        resolve_param(&preprocess.std, 0, 0.5).max(1e-6),
        resolve_param(&preprocess.std, 1, 0.5).max(1e-6),
        resolve_param(&preprocess.std, 2, 0.5).max(1e-6),
    ];

    let plane_len = target_h * target_w;
    let mut tensor_nchw = vec![0.0_f32; 3 * plane_len];

    for (idx, &px) in resized_luma.iter().enumerate() {
        let luma_f32 = (px as f32) / 255.0;
        tensor_nchw[idx] = (luma_f32 - means[0]) / stds[0];
        tensor_nchw[plane_len + idx] = (luma_f32 - means[1]) / stds[1];
        tensor_nchw[2 * plane_len + idx] = (luma_f32 - means[2]) / stds[2];
    }

    Ok(PreprocessOutcome::Ready {
        target_h,
        target_w,
        tensor_nchw,
    })
}

/// Detects runaway autoregressive repetition loops on the generated token slice (excluding `bos_id`):
/// 1. `>= 12` identical trailing single tokens -> truncates the last `6` tokens (preserving 6 copies) and returns `true`.
/// 2. `>= 5` identical trailing `n`-gram cycles (`n` in `2..=4`, non-uniform pattern) -> truncates `3 * n` tokens (preserving 2 cycles) and returns `true`.
pub fn trim_and_detect_runaway_tail(generated_tokens: &mut Vec<i32>) -> bool {
    let len = generated_tokens.len();
    if len >= 12 {
        let tail12 = &generated_tokens[len - 12..];
        let last_tok = tail12[11];
        if tail12.iter().all(|&t| t == last_tok) {
            generated_tokens.truncate(len - 6);
            return true;
        }
    }

    for n in 2..=4 {
        let span = n * 5;
        if len >= span {
            let window = &generated_tokens[len - span..];
            let pattern = &window[..n];
            // Uniform 1-token repeats (e.g. `[あ, あ]`) are handled exclusively by the 12x single-token guard above.
            if pattern.iter().all(|&t| t == pattern[0]) {
                continue;
            }
            if n == 4 && pattern[..2] == pattern[2..] {
                continue;
            }
            if window.chunks_exact(n).skip(1).all(|chunk| chunk == pattern) {
                generated_tokens.truncate(len - 3 * n);
                return true;
            }
        }
    }

    false
}

fn map_halfwidth_katakana_base(ch: char) -> Option<char> {
    let mapped = match ch {
        '\u{FF61}' => '。',
        '\u{FF62}' => '「',
        '\u{FF63}' => '」',
        '\u{FF64}' => '、',
        '\u{FF65}' => '・',
        '\u{FF66}' => 'ヲ',
        '\u{FF67}' => 'ァ',
        '\u{FF68}' => 'ィ',
        '\u{FF69}' => 'ゥ',
        '\u{FF6A}' => 'ェ',
        '\u{FF6B}' => 'ォ',
        '\u{FF6C}' => 'ャ',
        '\u{FF6D}' => 'ュ',
        '\u{FF6E}' => 'ョ',
        '\u{FF6F}' => 'ッ',
        '\u{FF70}' => 'ー',
        '\u{FF71}' => 'ア',
        '\u{FF72}' => 'イ',
        '\u{FF73}' => 'ウ',
        '\u{FF74}' => 'エ',
        '\u{FF75}' => 'オ',
        '\u{FF76}' => 'カ',
        '\u{FF77}' => 'キ',
        '\u{FF78}' => 'ク',
        '\u{FF79}' => 'ケ',
        '\u{FF7A}' => 'コ',
        '\u{FF7B}' => 'サ',
        '\u{FF7C}' => 'シ',
        '\u{FF7D}' => 'ス',
        '\u{FF7E}' => 'セ',
        '\u{FF7F}' => 'ソ',
        '\u{FF80}' => 'タ',
        '\u{FF81}' => 'チ',
        '\u{FF82}' => 'ツ',
        '\u{FF83}' => 'テ',
        '\u{FF84}' => 'ト',
        '\u{FF85}' => 'ナ',
        '\u{FF86}' => 'ニ',
        '\u{FF87}' => 'ヌ',
        '\u{FF88}' => 'ネ',
        '\u{FF89}' => 'ノ',
        '\u{FF8A}' => 'ハ',
        '\u{FF8B}' => 'ヒ',
        '\u{FF8C}' => 'フ',
        '\u{FF8D}' => 'ヘ',
        '\u{FF8E}' => 'ホ',
        '\u{FF8F}' => 'マ',
        '\u{FF90}' => 'ミ',
        '\u{FF91}' => 'ム',
        '\u{FF92}' => 'メ',
        '\u{FF93}' => 'モ',
        '\u{FF94}' => 'ヤ',
        '\u{FF95}' => 'ユ',
        '\u{FF96}' => 'ヨ',
        '\u{FF97}' => 'ラ',
        '\u{FF98}' => 'リ',
        '\u{FF99}' => 'ル',
        '\u{FF9A}' => 'レ',
        '\u{FF9B}' => 'ロ',
        '\u{FF9C}' => 'ワ',
        '\u{FF9D}' => 'ン',
        '\u{FF9E}' => '゛',
        '\u{FF9F}' => '゜',
        _ => return None,
    };
    Some(mapped)
}

fn compose_dakuten(hw_base: char) -> Option<char> {
    let composed = match hw_base {
        '\u{FF66}' => 'ヺ',
        '\u{FF73}' => 'ヴ',
        '\u{FF76}' => 'ガ',
        '\u{FF77}' => 'ギ',
        '\u{FF78}' => 'グ',
        '\u{FF79}' => 'ゲ',
        '\u{FF7A}' => 'ゴ',
        '\u{FF7B}' => 'ザ',
        '\u{FF7C}' => 'ジ',
        '\u{FF7D}' => 'ズ',
        '\u{FF7E}' => 'ゼ',
        '\u{FF7F}' => 'ゾ',
        '\u{FF80}' => 'ダ',
        '\u{FF81}' => 'ヂ',
        '\u{FF82}' => 'ヅ',
        '\u{FF83}' => 'デ',
        '\u{FF84}' => 'ド',
        '\u{FF8A}' => 'バ',
        '\u{FF8B}' => 'ビ',
        '\u{FF8C}' => 'ブ',
        '\u{FF8D}' => 'ベ',
        '\u{FF8E}' => 'ボ',
        '\u{FF9C}' => 'ヷ',
        _ => return None,
    };
    Some(composed)
}

fn compose_handakuten(hw_base: char) -> Option<char> {
    let composed = match hw_base {
        '\u{FF8A}' => 'パ',
        '\u{FF8B}' => 'ピ',
        '\u{FF8C}' => 'プ',
        '\u{FF8D}' => 'ペ',
        '\u{FF8E}' => 'ポ',
        _ => return None,
    };
    Some(composed)
}

fn is_special_vocab_token(tok: &str) -> bool {
    matches!(tok, "[PAD]" | "[UNK]" | "[CLS]" | "[SEP]" | "[MASK]")
        || (tok.starts_with("<unused") && tok.ends_with('>'))
}

fn fold_fullwidth_ascii_alnum_or_percent(ch: char) -> char {
    match ch {
        '\u{FF21}'..='\u{FF3A}' => char::from_u32(ch as u32 - 0xFF21 + b'A' as u32).unwrap_or(ch),
        '\u{FF41}'..='\u{FF5A}' => char::from_u32(ch as u32 - 0xFF41 + b'a' as u32).unwrap_or(ch),
        '\u{FF10}'..='\u{FF19}' => char::from_u32(ch as u32 - 0xFF10 + b'0' as u32).unwrap_or(ch),
        '％' => '%',
        _ => ch,
    }
}

/// Policy 2-A practical Japanese post-processor:
/// 1. Filters special tokens & merges optional WordPiece `##` prefixes.
/// 2. Strips all whitespace characters.
/// 3. Composes halfwidth Katakana (`U+FF61..=U+FF9F`) + dakuten/handakuten into fullwidth Katakana.
/// 4. Folds fullwidth ASCII alphanumerics/`％` to halfwidth, normalizes `>= 2` middle-dot (`・`) or
///    period (`.`/`．`) runs into `'…'`, preserves single `'・'`, and normalizes inline single `'．'`
///    adjacent to ASCII alphanumerics into halfwidth `'.'` (e.g. `Lv.5`, `Ver.1.2`, `100%`).
pub fn postprocess_manga_ocr_tokens(
    token_ids: &[i32],
    vocab: &[String],
    bos_id: i32,
    eos_id: i32,
) -> String {
    let mut raw = String::new();
    for &id in token_ids {
        if id <= 0 || id == bos_id || id == eos_id {
            continue;
        }
        let Ok(idx) = usize::try_from(id) else {
            continue;
        };
        let Some(tok) = vocab.get(idx).map(String::as_str) else {
            continue;
        };
        if is_special_vocab_token(tok) {
            continue;
        }
        let piece = if tok.len() > 2 && tok.starts_with("##") {
            &tok[2..]
        } else {
            tok
        };
        for ch in piece.chars() {
            if !ch.is_whitespace() {
                raw.push(ch);
            }
        }
    }

    if raw.is_empty() {
        return String::new();
    }

    // Step 3 + Step 4a: Halfwidth Katakana composition & fullwidth ASCII alphanumeric/percent folding
    let raw_chars: Vec<char> = raw.chars().collect();
    let mut stage = Vec::with_capacity(raw_chars.len());
    let mut idx = 0usize;
    while idx < raw_chars.len() {
        let ch = raw_chars[idx];
        if idx + 1 < raw_chars.len() {
            let next = raw_chars[idx + 1];
            if next == '\u{FF9E}'
                && let Some(voiced) = compose_dakuten(ch)
            {
                stage.push(voiced);
                idx += 2;
                continue;
            }
            if next == '\u{FF9F}'
                && let Some(semi_voiced) = compose_handakuten(ch)
            {
                stage.push(semi_voiced);
                idx += 2;
                continue;
            }
        }

        if let Some(fw_kana) = map_halfwidth_katakana_base(ch) {
            stage.push(fw_kana);
        } else {
            stage.push(fold_fullwidth_ascii_alnum_or_percent(ch));
        }
        idx += 1;
    }

    // Step 4b: Ellipsis normalization for `>= 2` middle-dot / period runs & inline single-dot folding
    let mut out = String::with_capacity(raw.len());
    let mut pos = 0usize;
    while pos < stage.len() {
        let ch = stage[pos];
        if ch == '・' {
            let mut run_end = pos + 1;
            while run_end < stage.len() && stage[run_end] == '・' {
                run_end += 1;
            }
            let k = run_end - pos;
            if k >= 2 {
                let ellipsis_count = k.div_ceil(3).max(1);
                for _ in 0..ellipsis_count {
                    out.push('…');
                }
            } else {
                out.push('・');
            }
            pos = run_end;
        } else if ch == '.' || ch == '．' {
            let mut run_end = pos + 1;
            while run_end < stage.len() && (stage[run_end] == '.' || stage[run_end] == '．') {
                run_end += 1;
            }
            let k = run_end - pos;
            if k >= 2 {
                let ellipsis_count = k.div_ceil(3).max(1);
                for _ in 0..ellipsis_count {
                    out.push('…');
                }
            } else if ch == '．' {
                let prev_alnum = pos > 0 && stage[pos - 1].is_ascii_alphanumeric();
                let next_alnum = pos + 1 < stage.len() && stage[pos + 1].is_ascii_alphanumeric();
                if prev_alnum || next_alnum {
                    out.push('.');
                } else {
                    out.push('．');
                }
            } else {
                out.push('.');
            }
            pos = run_end;
        } else {
            out.push(ch);
            pos += 1;
        }
    }

    out
}

fn argmax_finite_preferred(row: &[f32]) -> usize {
    let mut best_idx = 0usize;
    let mut best_val = f32::NEG_INFINITY;
    let mut found_non_nan = false;
    for (idx, &val) in row.iter().enumerate() {
        if val.is_nan() {
            continue;
        }
        if !found_non_nan || val.total_cmp(&best_val) == Ordering::Greater {
            best_val = val;
            best_idx = idx;
            found_non_nan = true;
        }
    }
    best_idx
}

pub struct MangaOcrBackend {
    model_id: String,
    config: InstalledModelConfig,
    effective_border_pad_px: u32,
    encoder: Model,
    enc_input_id: NodeId,
    enc_output_id: NodeId,
    decoder: Model,
    dec_input_ids_id: NodeId,
    dec_enc_hidden_id: NodeId,
    dec_attn_mask_id: Option<NodeId>,
    dec_logits_id: NodeId,
    vocab: Vec<String>,
}

impl MangaOcrBackend {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn from_installed(model_dir: &Path, config: &InstalledModelConfig) -> Result<Self, String> {
        Self::from_installed_locale(model_dir, config, UiLocale::Ja)
    }

    pub fn from_installed_locale(
        model_dir: &Path,
        config: &InstalledModelConfig,
        locale: UiLocale,
    ) -> Result<Self, String> {
        let enc_path = config
            .file_path(model_dir, ModelFileRole::EncoderOnnx)
            .ok_or_else(|| i18n::format_ocr_manga_missing_encoder_def(&config.id, locale))?;
        let dec_path = config
            .file_path(model_dir, ModelFileRole::DecoderOnnx)
            .ok_or_else(|| i18n::format_ocr_manga_missing_decoder_def(&config.id, locale))?;
        let vocab_path = config
            .file_path(model_dir, ModelFileRole::VocabTxt)
            .ok_or_else(|| i18n::format_ocr_manga_missing_vocab_def(&config.id, locale))?;

        let encoder = Model::load_file(&enc_path).map_err(|e| {
            i18n::format_ocr_manga_encoder_init_err(&enc_path.display(), &e, locale)
        })?;
        let decoder = Model::load_file(&dec_path).map_err(|e| {
            i18n::format_ocr_manga_decoder_init_err(&dec_path.display(), &e, locale)
        })?;
        let vocab_raw = fs::read_to_string(&vocab_path).map_err(|e| {
            i18n::format_ocr_manga_vocab_read_err(&vocab_path.display(), &e, locale)
        })?;
        let vocab = parse_manga_ocr_vocab_locale(&vocab_raw, locale)?;

        let enc_input_id = config
            .tensors
            .encoder_input_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|name| encoder.find_node(name))
            .or_else(|| encoder.find_node("pixel_values"))
            .or_else(|| encoder.input_ids().first().copied())
            .ok_or_else(|| i18n::ocr_manga_encoder_no_input_node(locale).to_string())?;
        let enc_output_id = encoder
            .find_node("last_hidden_state")
            .or_else(|| encoder.output_ids().first().copied())
            .ok_or_else(|| i18n::ocr_manga_encoder_no_output_node(locale).to_string())?;

        let dec_input_ids_id = config
            .tensors
            .decoder_input_names
            .iter()
            .map(|s| s.trim())
            .find(|s| s.contains("input_ids"))
            .and_then(|name| decoder.find_node(name))
            .or_else(|| decoder.find_node("input_ids"))
            .or_else(|| decoder.input_ids().first().copied())
            .ok_or_else(|| i18n::ocr_manga_decoder_no_input_ids_node(locale).to_string())?;

        let dec_enc_hidden_id = config
            .tensors
            .decoder_input_names
            .iter()
            .map(|s| s.trim())
            .find(|s| s.contains("encoder_hidden_states"))
            .and_then(|name| decoder.find_node(name))
            .or_else(|| decoder.find_node("encoder_hidden_states"))
            .or_else(|| decoder.input_ids().get(1).copied())
            .ok_or_else(|| i18n::ocr_manga_decoder_no_enc_hidden_node(locale).to_string())?;

        let dec_attn_mask_id = decoder.input_ids().iter().copied().find(|&id| {
            id != dec_input_ids_id
                && id != dec_enc_hidden_id
                && decoder
                    .node_info(id)
                    .and_then(|info| info.name())
                    .is_some_and(|name| {
                        name == "decoder_attention_mask" || name == "attention_mask"
                    })
        });

        let dec_logits_id = decoder
            .find_node("logits")
            .or_else(|| decoder.output_ids().first().copied())
            .ok_or_else(|| i18n::ocr_manga_decoder_no_logits_node(locale).to_string())?;

        let effective_border_pad_px = resolve_effective_border_pad_px(config);

        Ok(Self {
            model_id: config.id.clone(),
            config: config.clone(),
            effective_border_pad_px,
            encoder,
            enc_input_id,
            enc_output_id,
            decoder,
            dec_input_ids_id,
            dec_enc_hidden_id,
            dec_attn_mask_id,
            dec_logits_id,
            vocab,
        })
    }

    #[cfg(test)]
    pub fn effective_border_pad_px(&self) -> u32 {
        self.effective_border_pad_px
    }
}

impl OcrEngineBackend for MangaOcrBackend {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn recognize_rgba_locale(
        &self,
        width: u32,
        height: u32,
        rgba: &[u8],
        locale: UiLocale,
    ) -> Result<String, String> {
        let (target_h, target_w, tensor_nchw) = match preprocess_manga_ocr_tensor_locale(
            width,
            height,
            rgba,
            &self.config.preprocess,
            self.effective_border_pad_px,
            locale,
        )? {
            PreprocessOutcome::BlankImage => return Ok(String::new()),
            PreprocessOutcome::Ready {
                target_h,
                target_w,
                tensor_nchw,
            } => (target_h, target_w, tensor_nchw),
        };

        let pixel_values = Value::from_shape([1, 3, target_h, target_w], tensor_nchw)
            .map_err(|e| i18n::format_ocr_manga_vit_input_err(&e, locale))?;

        let [enc_hidden_val] = self
            .encoder
            .run_n(
                vec![(self.enc_input_id, pixel_values.into())],
                [self.enc_output_id],
                None,
            )
            .map_err(|e| i18n::format_ocr_manga_vit_run_err(&e, locale))?;

        let mut partial_leaves = self
            .decoder
            .partial_run(
                vec![(
                    self.dec_enc_hidden_id,
                    ValueOrView::View(enc_hidden_val.as_view()),
                )],
                &[self.dec_logits_id],
                None,
            )
            .ok()
            .filter(|leaves| {
                !leaves.is_empty()
                    && !leaves.iter().any(|(nid, _)| *nid == self.dec_logits_id)
            });

        let bos_id = self
            .config
            .decode
            .bos_token_id
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(DEFAULT_BOS_TOKEN_ID);
        let eos_id = self
            .config
            .decode
            .eos_token_id
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(DEFAULT_EOS_TOKEN_ID);
        let max_total_len = self
            .config
            .decode
            .max_tokens
            .unwrap_or(DEFAULT_MAX_TOKENS)
            .clamp(MIN_MAX_TOKENS, HARD_MAX_TOKENS);

        let mut generated_tokens: Vec<i32> = Vec::with_capacity(max_total_len.min(64));
        let mut step_input_ids: Vec<i32> = Vec::with_capacity(max_total_len.min(64));
        let mut mask_ones: Vec<i32> = if self.dec_attn_mask_id.is_some() {
            vec![1_i32; max_total_len]
        } else {
            Vec::new()
        };

        while 1 + generated_tokens.len() < max_total_len {
            step_input_ids.clear();
            step_input_ids.push(bos_id);
            step_input_ids.extend_from_slice(&generated_tokens);
            let cur_len = step_input_ids.len();

            if self.dec_attn_mask_id.is_some() && mask_ones.len() < cur_len {
                mask_ones.resize(cur_len, 1_i32);
            }

            let run_step = |leaves_opt: Option<&[(NodeId, Value)]>| -> Result<Value, String> {
                let ids_view = ValueView::from_shape([1, cur_len], step_input_ids.as_slice())
                    .map_err(|e| i18n::format_ocr_manga_dec_input_ids_err(&e, locale))?;
                let extra_cap = leaves_opt.map_or(1, <[_]>::len);
                let mut inputs = Vec::with_capacity(2 + extra_cap);
                inputs.push((self.dec_input_ids_id, ValueOrView::View(ids_view)));
                if let Some(mask_id) = self.dec_attn_mask_id {
                    let mask_view = ValueView::from_shape([1, cur_len], &mask_ones[..cur_len])
                        .map_err(|e| i18n::format_ocr_manga_dec_attn_mask_err(&e, locale))?;
                    inputs.push((mask_id, ValueOrView::View(mask_view)));
                }
                if let Some(leaves) = leaves_opt {
                    for (nid, val) in leaves {
                        inputs.push((*nid, ValueOrView::View(val.as_view())));
                    }
                } else {
                    inputs.push((
                        self.dec_enc_hidden_id,
                        ValueOrView::View(enc_hidden_val.as_view()),
                    ));
                }

                let mut outputs = self
                    .decoder
                    .run(inputs, &[self.dec_logits_id], None)
                    .map_err(|e| i18n::format_ocr_manga_bert_run_err(&e, locale))?;
                outputs
                    .pop()
                    .ok_or_else(|| i18n::ocr_manga_bert_no_logits_err(locale).to_string())
            };

            let logits_val = match partial_leaves.as_deref() {
                Some(leaves) => match run_step(Some(leaves)) {
                    Ok(val) => val,
                    Err(_) => {
                        partial_leaves = None;
                        run_step(None)?
                    }
                },
                None => run_step(None)?,
            };

            let ([batch, seq_out, vocab_dim], logits_data) = logits_val
                .into_shape_vec::<f32, 3>()
                .map_err(|e| i18n::format_ocr_manga_logits_unpack_err(&e, locale))?;
            if batch != 1 || seq_out == 0 || vocab_dim == 0 {
                return Err(i18n::format_ocr_manga_logits_invalid_shape(
                    batch, seq_out, vocab_dim, locale,
                ));
            }

            let row_start = (seq_out - 1) * vocab_dim;
            let row = &logits_data[row_start..row_start + vocab_dim];
            let next_id = i32::try_from(argmax_finite_preferred(row))
                .map_err(|_| i18n::ocr_manga_token_id_out_of_range(locale).to_string())?;

            if next_id == eos_id {
                break;
            }
            generated_tokens.push(next_id);

            if trim_and_detect_runaway_tail(&mut generated_tokens) {
                break;
            }
        }

        Ok(postprocess_manga_ocr_tokens(
            &generated_tokens,
            &self.vocab,
            bos_id,
            eos_id,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::manifest::ChannelOrder;

    fn sample_vocab_16() -> Vec<String> {
        vec![
            "[PAD]",
            "[UNK]",
            "[CLS]",
            "[SEP]",
            "[MASK]",
            "<unused0>",
            " ",
            "漫",
            "画",
            "あ",
            "う",
            "わ",
            "！",
            "？",
            "##テスト",
            "語",
        ]
        .into_iter()
        .map(String::from)
        .collect()
    }

    #[test]
    fn vocab_parser_handles_lf_crlf_bom_and_preserves_exact_token_indices() {
        let base_tokens = [
            "[PAD]",
            "[UNK]",
            "[CLS]",
            "[SEP]",
            "[MASK]",
            "<unused0>",
            "、",
            "。",
            "あ",
            "漢",
            "字",
            "漫",
        ];
        let lf_payload = format!("{}\n", base_tokens.join("\n"));
        let crlf_payload = format!("{}\r\n", base_tokens.join("\r\n"));
        let bom_crlf_no_trailing = format!("\u{FEFF}{}", base_tokens.join("\r\n"));

        for payload in [&lf_payload, &crlf_payload, &bom_crlf_no_trailing] {
            let parsed = parse_manga_ocr_vocab(payload).unwrap();
            assert_eq!(parsed.len(), 12);
            assert_eq!(parsed[0], "[PAD]");
            assert_eq!(parsed[1], "[UNK]");
            assert_eq!(parsed[2], "[CLS]");
            assert_eq!(parsed[3], "[SEP]");
            assert_eq!(parsed[4], "[MASK]");
            assert_eq!(parsed[5], "<unused0>");
            assert_eq!(parsed[8], "あ");
            assert_eq!(parsed[9], "漢");
            assert_eq!(parsed[10], "字");
            assert_eq!(parsed[11], "漫");
        }

        assert!(parse_manga_ocr_vocab("").is_err());
        assert!(parse_manga_ocr_vocab("\u{FEFF}").is_err());
        assert!(parse_manga_ocr_vocab("[PAD]\n[UNK]\n[CLS]\n").is_err());
    }

    #[test]
    fn postprocess_policy_2a_normalizes_halfwidth_kana_ellipses_and_keeps_alphanumerics_halfwidth()
    {
        let mut vocab = sample_vocab_16();
        let push_tok = |v: &mut Vec<String>, s: &str| -> i32 {
            let id = v.len() as i32;
            v.push(s.to_string());
            id
        };

        // 1. Special token stripping, whitespace removal, and `##` subword merge
        assert_eq!(
            postprocess_manga_ocr_tokens(&[0, 1, 2, 5, 6, 7, 6, 8, 14, 3, 4], &vocab, 2, 3),
            "漫画テスト"
        );

        // 2. Halfwidth katakana + dakuten / handakuten composition
        let hw_id = push_tok(&mut vocab, "ｶﾞﾝﾊﾞﾚﾊﾟｰﾃｨｰｳﾞｧ");
        assert_eq!(
            postprocess_manga_ocr_tokens(&[hw_id], &vocab, 2, 3),
            "ガンバレパーティーヴァ"
        );

        // 3. Policy 2-A halfwidth alphanumeric preservation & fullwidth ASCII folding + inline decimal dot
        let fw_game = push_tok(&mut vocab, "Ｌｖ．５でダメージ１００％");
        let hw_game = push_tok(&mut vocab, "Lv.5でダメージ100%");
        let fw_ver = push_tok(&mut vocab, "Ｖｅｒ．１．２");
        assert_eq!(
            postprocess_manga_ocr_tokens(&[fw_game], &vocab, 2, 3),
            "Lv.5でダメージ100%"
        );
        assert_eq!(
            postprocess_manga_ocr_tokens(&[hw_game], &vocab, 2, 3),
            "Lv.5でダメージ100%"
        );
        assert_eq!(
            postprocess_manga_ocr_tokens(&[fw_ver], &vocab, 2, 3),
            "Ver.1.2"
        );

        // 4. Multi-dot ellipsis conversion vs single nakaguro preservation
        let ell_1 = push_tok(&mut vocab, "ジョン・スミスは・・・だめだ...");
        let ell_2 = push_tok(&mut vocab, "まさか・・・・・・");
        let ell_fw = push_tok(&mut vocab, "．．．．．．");
        assert_eq!(
            postprocess_manga_ocr_tokens(&[ell_1], &vocab, 2, 3),
            "ジョン・スミスは…だめだ…"
        );
        assert_eq!(
            postprocess_manga_ocr_tokens(&[ell_2], &vocab, 2, 3),
            "まさか……"
        );
        assert_eq!(
            postprocess_manga_ocr_tokens(&[ell_fw], &vocab, 2, 3),
            "……"
        );
    }

    #[test]
    fn luma_preprocessor_replicates_bt601_grayscale_to_rgb_224_and_short_circuits_flat_blank_crops()
    {
        let cfg = PreprocessConfig {
            channel_order: ChannelOrder::Rgb,
            target_height: Some(224),
            target_width: Some(224),
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 4,
        };

        // 1. Flat / near-uniform solid snip (`max_luma - min_luma < 4`) short-circuits to `BlankImage`
        let mut flat_rgba = vec![0u8; 32 * 24 * 4];
        for (i, px) in flat_rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let jitter = (i % 3) as u8;
            *px = [240 + jitter, 240 + jitter, 240 + jitter, 255];
        }
        assert_eq!(
            preprocess_manga_ocr_tensor(32, 24, &flat_rgba, &cfg, cfg.border_pad_px).unwrap(),
            PreprocessOutcome::BlankImage
        );

        // 2. Colored synthetic speech-bubble crop converts to BT.601 Luma and replicates 3 identical channels
        let w = 48_u32;
        let h = 36_u32;
        let mut colored_rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                if (12..24).contains(&y) && (10..38).contains(&x) {
                    // Vivid crimson-blue ink stroke with partial alpha
                    colored_rgba[idx..idx + 4].copy_from_slice(&[210, 25, 140, 220]);
                } else {
                    // Warm cream bubble background
                    colored_rgba[idx..idx + 4].copy_from_slice(&[252, 246, 225, 255]);
                }
            }
        }

        let outcome =
            preprocess_manga_ocr_tensor(w, h, &colored_rgba, &cfg, cfg.border_pad_px).unwrap();
        let PreprocessOutcome::Ready {
            target_h,
            target_w,
            tensor_nchw,
        } = outcome
        else {
            panic!("Expected Ready tensor for non-blank colored speech-bubble crop");
        };

        assert_eq!((target_h, target_w), (224, 224));
        let plane = 224 * 224;
        assert_eq!(tensor_nchw.len(), 3 * plane);

        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        for i in 0..plane {
            let c0 = tensor_nchw[i];
            let c1 = tensor_nchw[plane + i];
            let c2 = tensor_nchw[2 * plane + i];
            assert_eq!(
                c0.to_bits(),
                c1.to_bits(),
                "Channel 0 and Channel 1 must be bit-identical at pixel {i}"
            );
            assert_eq!(
                c0.to_bits(),
                c2.to_bits(),
                "Channel 0 and Channel 2 must be bit-identical at pixel {i}"
            );
            assert!(
                (-1.0..=1.0).contains(&c0),
                "Normalized value {c0} out of [-1.0, 1.0]"
            );
            min_val = min_val.min(c0);
            max_val = max_val.max(c0);
        }
        assert!(
            max_val - min_val > 0.4,
            "Expected distinct ink vs background contrast after resize, got [{min_val}, {max_val}]"
        );
    }

    #[test]
    fn runaway_repetition_guard_truncates_12x_single_and_5x_ngram_loops_while_keeping_expressive_6x_kana()
    {
        let vocab = sample_vocab_16();
        // Token IDs in `sample_vocab_16`: 9="あ", 10="う", 11="わ", 12="！", 13="？"

        // 1. Expressive `"うわあああああ！"` (5 `'あ'`s) and 6 `'あ'`s are never truncated
        let mut expressive_5 = vec![10, 11, 9, 9, 9, 9, 9, 12];
        assert!(!trim_and_detect_runaway_tail(&mut expressive_5));
        assert_eq!(
            postprocess_manga_ocr_tokens(&expressive_5, &vocab, 2, 3),
            "うわあああああ！"
        );

        let mut expressive_6 = vec![10, 11, 9, 9, 9, 9, 9, 9];
        assert!(!trim_and_detect_runaway_tail(&mut expressive_6));
        assert_eq!(
            postprocess_manga_ocr_tokens(&expressive_6, &vocab, 2, 3),
            "うわああああああ"
        );

        // 2. Single-token runaway: 10 `'あ'`s must NOT prematurely fire the 2-gram guard; 12 `'あ'`s truncates to 6 `'あ'`s
        let mut loop_single = vec![10, 11];
        let mut triggered_at = None;
        for step in 1..=20 {
            loop_single.push(9);
            if trim_and_detect_runaway_tail(&mut loop_single) {
                triggered_at = Some(step);
                break;
            }
        }
        assert_eq!(triggered_at, Some(12));
        assert_eq!(
            postprocess_manga_ocr_tokens(&loop_single, &vocab, 2, 3),
            "うわああああああ"
        );

        // 3. 2-gram cycle runaway: 5 cycles of `"！？"` (`[12, 13]`) truncates 3 cycles -> leaves 2 cycles `"！？！？"`
        let mut loop_2gram = vec![10, 11];
        let mut ngram_triggered_at = None;
        for cycle in 1..=8 {
            loop_2gram.push(12);
            assert!(!trim_and_detect_runaway_tail(&mut loop_2gram));
            loop_2gram.push(13);
            if trim_and_detect_runaway_tail(&mut loop_2gram) {
                ngram_triggered_at = Some(cycle);
                break;
            }
        }
        assert_eq!(ngram_triggered_at, Some(5));
        assert_eq!(
            postprocess_manga_ocr_tokens(&loop_2gram, &vocab, 2, 3),
            "うわ！？！？"
        );
    }

    fn pb_push_varint(out: &mut Vec<u8>, mut val: u64) {
        while val >= 0x80 {
            out.push(((val as u8) & 0x7F) | 0x80);
            val >>= 7;
        }
        out.push(val as u8);
    }

    fn pb_field_varint(out: &mut Vec<u8>, field_num: u64, val: u64) {
        pb_push_varint(out, field_num << 3);
        pb_push_varint(out, val);
    }

    fn pb_field_bytes(out: &mut Vec<u8>, field_num: u64, data: &[u8]) {
        pb_push_varint(out, (field_num << 3) | 2);
        pb_push_varint(out, data.len() as u64);
        out.extend_from_slice(data);
    }

    fn pb_value_info(name: &str, elem_type: u64, dims: &[Result<u64, &str>]) -> Vec<u8> {
        let mut shape = Vec::new();
        for d in dims {
            let mut dim_msg = Vec::new();
            match d {
                Ok(fixed) => pb_field_varint(&mut dim_msg, 1, *fixed),
                Err(sym) => pb_field_bytes(&mut dim_msg, 2, sym.as_bytes()),
            }
            pb_field_bytes(&mut shape, 1, &dim_msg);
        }
        let mut tensor_ty = Vec::new();
        pb_field_varint(&mut tensor_ty, 1, elem_type);
        pb_field_bytes(&mut tensor_ty, 2, &shape);
        let mut ty = Vec::new();
        pb_field_bytes(&mut ty, 1, &tensor_ty);
        let mut vi = Vec::new();
        pb_field_bytes(&mut vi, 1, name.as_bytes());
        pb_field_bytes(&mut vi, 2, &ty);
        vi
    }

    fn pb_float_initializer(name: &str, dims: &[u64], values: &[f32]) -> Vec<u8> {
        let mut t = Vec::new();
        for &d in dims {
            pb_field_varint(&mut t, 1, d);
        }
        pb_field_varint(&mut t, 2, 1); // FLOAT
        pb_field_bytes(&mut t, 8, name.as_bytes());
        let mut raw = Vec::with_capacity(values.len() * 4);
        for &v in values {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        pb_field_bytes(&mut t, 9, &raw);
        t
    }

    fn pb_node(
        op_type: &str,
        inputs: &[&str],
        outputs: &[&str],
        int_attrs: &[(&str, i64)],
    ) -> Vec<u8> {
        let mut n = Vec::new();
        for &inp in inputs {
            pb_field_bytes(&mut n, 1, inp.as_bytes());
        }
        for &outp in outputs {
            pb_field_bytes(&mut n, 2, outp.as_bytes());
        }
        pb_field_bytes(&mut n, 4, op_type.as_bytes());
        for &(aname, aval) in int_attrs {
            let mut attr = Vec::new();
            pb_field_bytes(&mut attr, 1, aname.as_bytes());
            pb_field_varint(&mut attr, 3, aval as u64);
            pb_field_varint(&mut attr, 20, 2); // INT
            pb_field_bytes(&mut n, 5, &attr);
        }
        n
    }

    fn pb_wrap_model(graph: &[u8], opset: u64) -> Vec<u8> {
        let mut m = Vec::new();
        pb_field_varint(&mut m, 1, 8); // ir_version = 8
        pb_field_bytes(&mut m, 7, graph);
        let mut opset_msg = Vec::new();
        pb_field_varint(&mut opset_msg, 2, opset);
        pb_field_bytes(&mut m, 8, &opset_msg);
        m
    }

    #[test]
    fn manga_ocr_backend_executes_synthetic_vit_and_partial_run_autoregressive_bert_end_to_end() {
        use crate::ocr::manifest::{DecodeConfig, LineJoinMode, OcrEngineType, TensorIoConfig};
        use crate::ocr::storage::{InstalledFileRecord, MODEL_CONFIG_FILENAME};
        use std::sync::atomic::{AtomicU64, Ordering};

        static MANGA_BACKEND_COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = MANGA_BACKEND_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_dir = std::env::temp_dir().join(format!(
            "azure_translator_tool_manga_backend_test_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();
        struct Guard(std::path::PathBuf);
        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _guard = Guard(temp_dir.clone());

        // Build synthetic ViT encoder: `pixel_values: FLOAT [1, 3, 224, 224]` -> `last_hidden_state: FLOAT [1, 2, 4]`
        let mut enc_graph = Vec::new();
        pb_field_bytes(&mut enc_graph, 2, b"test_vit_encoder");
        pb_field_bytes(
            &mut enc_graph,
            5,
            &pb_float_initializer("enc_zeros", &[1, 2, 4], &[0.0; 8]),
        );
        pb_field_bytes(
            &mut enc_graph,
            11,
            &pb_value_info("pixel_values", 1, &[Ok(1), Ok(3), Ok(224), Ok(224)]),
        );
        pb_field_bytes(
            &mut enc_graph,
            12,
            &pb_value_info("last_hidden_state", 1, &[Ok(1), Ok(2), Ok(4)]),
        );
        pb_field_bytes(
            &mut enc_graph,
            1,
            &pb_node("ReduceMean", &["pixel_values"], &["px_mean"], &[("keepdims", 0)]),
        );
        pb_field_bytes(
            &mut enc_graph,
            1,
            &pb_node("Mul", &["px_mean", "enc_zeros"], &["last_hidden_state"], &[]),
        );
        let enc_bytes = pb_wrap_model(&enc_graph, 16);

        // Build synthetic BERT decoder:
        // Transition table emits: `[CLS]=2 -> 7 ("漫") -> 8 ("画") -> 14 ("##テスト") -> 3 ("[SEP]")`
        let mut table = vec![0.0_f32; 16 * 16];
        table[2 * 16 + 7] = 10.0;
        table[7 * 16 + 8] = 10.0;
        table[8 * 16 + 14] = 10.0;
        table[14 * 16 + 3] = 10.0;

        let mut dec_graph = Vec::new();
        pb_field_bytes(&mut dec_graph, 2, b"test_bert_decoder");
        pb_field_bytes(
            &mut dec_graph,
            5,
            &pb_float_initializer("zero_proj", &[4, 16], &[0.0; 64]),
        );
        pb_field_bytes(
            &mut dec_graph,
            5,
            &pb_float_initializer("trans_table", &[16, 16], &table),
        );
        pb_field_bytes(
            &mut dec_graph,
            11,
            &pb_value_info("input_ids", 7, &[Err("batch"), Err("seq")]),
        );
        pb_field_bytes(
            &mut dec_graph,
            11,
            &pb_value_info("encoder_hidden_states", 1, &[Ok(1), Ok(2), Ok(4)]),
        );
        pb_field_bytes(
            &mut dec_graph,
            12,
            &pb_value_info("logits", 1, &[Err("batch"), Err("seq"), Ok(16)]),
        );
        pb_field_bytes(
            &mut dec_graph,
            1,
            &pb_node(
                "MatMul",
                &["encoder_hidden_states", "zero_proj"],
                &["enc_kv"],
                &[],
            ),
        );
        pb_field_bytes(
            &mut dec_graph,
            1,
            &pb_node("ReduceMean", &["enc_kv"], &["enc_scalar"], &[("keepdims", 0)]),
        );
        pb_field_bytes(
            &mut dec_graph,
            1,
            &pb_node(
                "Gather",
                &["trans_table", "input_ids"],
                &["step_logits"],
                &[("axis", 0)],
            ),
        );
        pb_field_bytes(
            &mut dec_graph,
            1,
            &pb_node("Add", &["step_logits", "enc_scalar"], &["logits"], &[]),
        );
        let dec_bytes = pb_wrap_model(&dec_graph, 16);

        let vocab_text = format!("{}\n", sample_vocab_16().join("\n"));
        fs::write(temp_dir.join("encoder_model.onnx"), &enc_bytes).unwrap();
        fs::write(temp_dir.join("decoder_model.onnx"), &dec_bytes).unwrap();
        fs::write(temp_dir.join("vocab.txt"), vocab_text.as_bytes()).unwrap();

        let cfg = InstalledModelConfig {
            id: "manga-ocr-2025".to_string(),
            display_name: "Test Manga OCR 2025".to_string(),
            short_label: "日本語(漫画)".to_string(),
            description: "Synthetic offline test".to_string(),
            version: "2025.1.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::MangaOcr,
            preprocess: PreprocessConfig {
                channel_order: ChannelOrder::Rgb,
                target_height: Some(224),
                target_width: Some(224),
                mean: vec![0.5, 0.5, 0.5],
                std: vec![0.5, 0.5, 0.5],
                border_pad_px: 4,
            },
            tensors: TensorIoConfig {
                encoder_input_name: Some("pixel_values".to_string()),
                decoder_input_names: vec![
                    "input_ids".to_string(),
                    "encoder_hidden_states".to_string(),
                ],
                ..TensorIoConfig::default()
            },
            decode: DecodeConfig {
                bos_token_id: Some(2),
                eos_token_id: Some(3),
                max_tokens: Some(32),
                line_join_mode: LineJoinMode::CjkNoSpace,
                ..DecodeConfig::default()
            },
            installed_files: vec![
                InstalledFileRecord {
                    role: ModelFileRole::EncoderOnnx,
                    filename: "encoder_model.onnx".to_string(),
                    bytes: enc_bytes.len() as u64,
                    sha256: None,
                },
                InstalledFileRecord {
                    role: ModelFileRole::DecoderOnnx,
                    filename: "decoder_model.onnx".to_string(),
                    bytes: dec_bytes.len() as u64,
                    sha256: None,
                },
                InstalledFileRecord {
                    role: ModelFileRole::VocabTxt,
                    filename: "vocab.txt".to_string(),
                    bytes: vocab_text.len() as u64,
                    sha256: None,
                },
            ],
        };
        fs::write(
            temp_dir.join(MODEL_CONFIG_FILENAME),
            serde_json::to_string_pretty(&cfg).unwrap(),
        )
        .unwrap();

        let backend = MangaOcrBackend::from_installed(&temp_dir, &cfg).unwrap();
        assert_eq!(backend.model_id(), "manga-ocr-2025");
        assert_eq!(
            backend.effective_border_pad_px(),
            0,
            "Cached v2025.1.0 manga-ocr-2025 config with border_pad_px=4 must auto-resolve to 0"
        );

        // 1. Blank uniform crop short-circuits immediately to empty string
        let blank_rgba = vec![250_u8; 16 * 16 * 4];
        assert_eq!(backend.recognize_rgba(16, 16, &blank_rgba).unwrap(), "");

        // 2. Non-blank crop runs ViT + `partial_run`-hoisted autoregressive BERT decode -> `"漫画テスト"`
        let mut ink_rgba = vec![255_u8; 24 * 24 * 4];
        for y in 6..18 {
            for x in 6..18 {
                let idx = (y * 24 + x) * 4;
                ink_rgba[idx..idx + 4].copy_from_slice(&[20, 20, 20, 255]);
            }
        }
        assert_eq!(backend.recognize_rgba(24, 24, &ink_rgba).unwrap(), "漫画テスト");
    }

    #[test]
    fn antialiased_triangle_downscale_preserves_fine_stroke_gaps_and_matches_bilinear_upscale() {
        // 1. 4x horizontal downscale (`896 x 224 -> 224 x 224`):
        //    Verify tap normalization, complete source-column coverage, and preservation of 1-2 px white
        //    gaps between tightly packed dark vertical strokes where naive point-sampling (`4*dx + 1.5`)
        //    completely skips columns `4*k + 3` and `4*(k+1) + 0`.
        let src_w = 896_usize;
        let src_h = 224_usize;
        let dst_w = 224_usize;
        let dst_h = 224_usize;

        let x_taps = compute_antialiased_triangle_taps(src_w, dst_w);
        assert_eq!(x_taps.len(), dst_w);
        let mut col_total_weight = vec![0.0_f32; src_w];
        for (dx, (start_idx, weights)) in x_taps.iter().enumerate() {
            assert!(
                weights.len() >= 5 && weights.len() <= 8,
                "Expected ~4x tent support (5..=8 taps) at dx={dx}, got {} taps",
                weights.len()
            );
            let sum: f32 = weights.iter().sum();
            assert!(
                (sum - 1.0).abs() <= 1e-5,
                "Tap weights at dx={dx} must sum to 1.0, got {sum}"
            );
            for (offset, &w) in weights.iter().enumerate() {
                assert!(w > 0.0, "Trimmed tap weight must be strictly positive");
                col_total_weight[start_idx + offset] += w;
            }
        }
        for (sx, &tot_w) in col_total_weight.iter().enumerate() {
            assert!(
                tot_w > 0.1,
                "Source column {sx} was skipped (total contribution {tot_w})"
            );
        }

        // Construct tightly packed vertical dark strokes (`luma = 10`) on columns `[396..428)`
        // separated by 2-px white inter-digit gaps (`luma = 250`) placed specifically at
        // `(4*101 + 3, 4*102 + 0) = (407, 408)` and `(4*103 + 3, 4*104 + 0) = (415, 416)`.
        // Naive 4-neighbor point sampling at `sx = 4*dx + 1.5` samples only `{4*dx+1, 4*dx+2}` and
        // collapses `dx in 100..=105` into dead-flat `[10, 10, 10, 10, 10, 10]` (0 contrast!),
        // whereas our antialiased tent filter (`0.75 * 10 + 0.25 * 250 = 70`) preserves `+60` luma peaks.
        let mut packed_src = vec![250_u8; src_w * src_h];
        for y in 40..184 {
            let row = &mut packed_src[y * src_w..(y + 1) * src_w];
            for (x, px) in row.iter_mut().enumerate().take(428).skip(396) {
                let is_gap = matches!(x, 407 | 408 | 415 | 416);
                *px = if is_gap { 250 } else { 10 };
            }
        }

        // Confirm naive 4-neighbor point-sampled bilinear completely drops both 2-px white gaps:
        let naive_slice: Vec<u8> = (100..=105_usize)
            .map(|dx| {
                let sx = ((dx as f32 + 0.5) * 4.0 - 0.5).clamp(0.0, (src_w - 1) as f32);
                let x0 = sx.floor() as usize;
                let x1 = (x0 + 1).min(src_w - 1);
                let wx = sx - x0 as f32;
                let row = &packed_src[112 * src_w..113 * src_w];
                ((row[x0] as f32) * (1.0 - wx) + (row[x1] as f32) * wx).round() as u8
            })
            .collect();
        assert_eq!(naive_slice, vec![10, 10, 10, 10, 10, 10]);

        let downscaled = resize_luma_antialiased_bilinear(
            &packed_src,
            src_w as u32,
            src_h as u32,
            dst_w,
            dst_h,
        );
        assert_eq!(downscaled.len(), dst_w * dst_h);
        let mid_row = &downscaled[112 * dst_w..113 * dst_w];
        let stroke_core_left = mid_row[100];
        let gap_1_peak = mid_row[101].max(mid_row[102]);
        let stroke_core_right = mid_row[105];
        let gap_2_peak = mid_row[103].max(mid_row[104]);
        assert_eq!(stroke_core_left, 10);
        assert_eq!(stroke_core_right, 10);
        assert_eq!(gap_1_peak, 70);
        assert_eq!(gap_2_peak, 70);
        assert!(
            gap_1_peak.saturating_sub(stroke_core_left) >= 55
                && gap_2_peak.saturating_sub(stroke_core_right) >= 55,
            "Expected >= 55 luma stroke-to-gap contrast modulation, got {:?}",
            &mid_row[100..=105]
        );

        // 2. Upscaling (`64 x 64 -> 224 x 224`, `scale <= 1.0`):
        //    At most 2 non-zero taps per output pixel, matching standard center-aligned 4-neighbor
        //    bilinear interpolation within `<= 1` u8 rounding unit across all 50,176 pixels.
        let up_src_len = 64_usize;
        let up_taps = compute_antialiased_triangle_taps(up_src_len, dst_w);
        assert_eq!(up_taps.len(), dst_w);
        for (dx, (_, weights)) in up_taps.iter().enumerate() {
            assert!(
                (1..=2).contains(&weights.len()),
                "Upscale tap count at dx={dx} must be 1 or 2, got {}",
                weights.len()
            );
            let sum: f32 = weights.iter().sum();
            assert!((sum - 1.0).abs() <= 1e-5);
        }

        let mut up_src = vec![0_u8; up_src_len * up_src_len];
        for y in 0..up_src_len {
            for x in 0..up_src_len {
                let grad = ((x * 3 + y * 2) % 220) as u8;
                let stroke = if (20..44).contains(&x) && (x % 5 != 0) && (16..48).contains(&y) {
                    15_u8
                } else {
                    240_u8
                };
                up_src[y * up_src_len + x] = ((grad as u16 + stroke as u16) / 2) as u8;
            }
        }

        let upscaled = resize_luma_antialiased_bilinear(
            &up_src,
            up_src_len as u32,
            up_src_len as u32,
            dst_w,
            dst_h,
        );

        let scale_up = up_src_len as f32 / dst_w as f32;
        let max_coord = (up_src_len - 1) as f32;
        for dy in 0..dst_h {
            let sy = ((dy as f32 + 0.5) * scale_up - 0.5).clamp(0.0, max_coord);
            let y0 = sy.floor() as usize;
            let y1 = (y0 + 1).min(up_src_len - 1);
            let wy = sy - y0 as f32;
            for dx in 0..dst_w {
                let sx = ((dx as f32 + 0.5) * scale_up - 0.5).clamp(0.0, max_coord);
                let x0 = sx.floor() as usize;
                let x1 = (x0 + 1).min(up_src_len - 1);
                let wx = sx - x0 as f32;

                let p00 = up_src[y0 * up_src_len + x0] as f32;
                let p01 = up_src[y0 * up_src_len + x1] as f32;
                let p10 = up_src[y1 * up_src_len + x0] as f32;
                let p11 = up_src[y1 * up_src_len + x1] as f32;
                let top = p00 + (p01 - p00) * wx;
                let bot = p10 + (p11 - p10) * wx;
                let ref_px = (top + (bot - top) * wy).clamp(0.0, 255.0).round() as u8;
                let got_px = upscaled[dy * dst_w + dx];
                assert!(
                    got_px.abs_diff(ref_px) <= 1,
                    "Upscale mismatch at ({dx}, {dy}): got {got_px} vs bilinear {ref_px}"
                );
            }
        }

        // 3. Built-in `manga-ocr-2025` uses `border_pad_px == 0`, and cached `v2025.1.0` disk configs
        //    with `border_pad_px == 4` resolve to `0` while custom profiles preserve their configured pad.
        let builtin = crate::ocr::manifest::builtin_manga_ocr_2025_entry();
        assert_eq!(builtin.preprocess.border_pad_px, 0);

        let cached_disk_cfg = InstalledModelConfig {
            id: "manga-ocr-2025".to_string(),
            version: "2025.1.0".to_string(),
            preprocess: PreprocessConfig {
                border_pad_px: 4,
                ..builtin.preprocess.clone()
            },
            ..InstalledModelConfig::default()
        };
        assert_eq!(resolve_effective_border_pad_px(&cached_disk_cfg), 0);

        let custom_cfg = InstalledModelConfig {
            id: "custom-manga-ocr".to_string(),
            version: "1.0.0".to_string(),
            preprocess: PreprocessConfig {
                border_pad_px: 6,
                ..builtin.preprocess
            },
            ..InstalledModelConfig::default()
        };
        assert_eq!(resolve_effective_border_pad_px(&custom_cfg), 6);
    }
}
