use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::path::Path;

use rten::{Dimension, Model, NodeId, Value};

use crate::i18n::{self, UiLocale};
use crate::ocr::dict_loader::load_paddle_dictionary_file_locale;
use crate::ocr::manifest::{ChannelOrder, ModelFileRole};
use crate::ocr::storage::InstalledModelConfig;
use crate::ocr::{OcrEngineBackend, OcrLineBox, format_ocr_lines_with_mode};

const DET_LIMIT_SIDE_LEN: u32 = 960;
const DET_IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const DET_IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];

const DET_PIXEL_THRESH: f32 = 0.25;
const DET_BOX_SCORE_THRESH: f32 = 0.40;
const DET_MIN_COMPONENT_PIXELS: usize = 9;
const DET_MAX_CANDIDATES: usize = 1000;
const DET_MIN_RECT_SIDE: f32 = 2.2;
const DET_UNCLIP_RATIO: f32 = 1.5;
const DET_UNCLIP_SAFETY_PAD_PX: f32 = 2.0;
const DET_MIN_MAPPED_QUAD_SIDE: f32 = 4.0;

const PADDLE_REC_MIN_PADDED_WIDTH: usize = 320;
const MULTI_BOX_REC_MIN_CONFIDENCE: f32 = 0.35;
const TIGHT_CROP_FALLBACK_MAX_HEIGHT: u32 = 180;
const TIGHT_CROP_FALLBACK_MAX_WIDTH: u32 = 1400;
const TIGHT_CROP_FALLBACK_MAX_AREA: u64 = 180_000;
const TIGHT_CROP_FALLBACK_PAD_PX: u32 = 4;
const TIGHT_CROP_FALLBACK_MIN_CONFIDENCE: f32 = 0.55;

/// Canonical 4-corner quad ordered `[top_left, top_right, bottom_right, bottom_left]`.
pub type QuadPoints = [[f32; 2]; 4];

pub struct PaddleCtcBackend {
    model_id: String,
    config: InstalledModelConfig,
    det_model: Model,
    det_input_id: NodeId,
    det_output_id: NodeId,
    det_output_rank_hint: Option<usize>,
    rec_model: Model,
    rec_input_id: NodeId,
    rec_output_id: NodeId,
    dictionary: Vec<String>,
}

impl PaddleCtcBackend {
    #[allow(dead_code)]
    pub fn from_installed(model_dir: &Path, config: &InstalledModelConfig) -> Result<Self, String> {
        Self::from_installed_locale(model_dir, config, UiLocale::Ja)
    }

    pub fn from_installed_locale(
        model_dir: &Path,
        config: &InstalledModelConfig,
        locale: UiLocale,
    ) -> Result<Self, String> {
        let det_path = config
            .file_path(model_dir, ModelFileRole::DetectionOnnx)
            .ok_or_else(|| i18n::format_ocr_missing_det_onnx_def(&config.id, locale))?;
        let rec_path = config
            .file_path(model_dir, ModelFileRole::RecognitionOnnx)
            .ok_or_else(|| i18n::format_ocr_missing_rec_onnx_def(&config.id, locale))?;
        let dict_path = config
            .file_path(model_dir, ModelFileRole::DictionaryTxt)
            .ok_or_else(|| i18n::format_ocr_missing_dict_def(&config.id, locale))?;

        let det_model = Model::load_file(&det_path).map_err(|e| {
            i18n::format_ocr_det_onnx_init_err(&det_path.display(), &e, locale)
        })?;
        let rec_model = Model::load_file(&rec_path).map_err(|e| {
            i18n::format_ocr_rec_onnx_init_err(&rec_path.display(), &e, locale)
        })?;
        let dictionary = load_paddle_dictionary_file_locale(&dict_path, locale)?;
        if dictionary.is_empty() {
            return Err(i18n::format_ocr_paddle_empty_dict(
                &dict_path.display(),
                locale,
            ));
        }

        let det_input_id = resolve_input_node_id(
            &det_model,
            config.tensors.det_input_name.as_deref(),
            i18n::ocr_detection_model_label(locale),
            locale,
        )?;
        let det_output_id = resolve_det_output_node_id(
            &det_model,
            config.tensors.det_output_name.as_deref(),
            locale,
        )?;
        let det_output_rank_hint = det_model
            .node_info(det_output_id)
            .and_then(|info| info.shape())
            .map(|shape| shape.len());

        let rec_input_id = resolve_input_node_id(
            &rec_model,
            config.tensors.rec_input_name.as_deref(),
            i18n::ocr_recognition_model_label(locale),
            locale,
        )?;
        let rec_output_id = resolve_rec_output_node_id(
            &rec_model,
            config.tensors.rec_output_name.as_deref(),
            dictionary.len(),
            locale,
        )?;

        Ok(Self {
            model_id: config.id.clone(),
            config: config.clone(),
            det_model,
            det_input_id,
            det_output_id,
            det_output_rank_hint,
            rec_model,
            rec_input_id,
            rec_output_id,
            dictionary,
        })
    }

    fn detect_text_quads(
        &self,
        det_src_w: u32,
        det_src_h: u32,
        det_src_rgba: &[u8],
        locale: UiLocale,
    ) -> Result<Vec<QuadPoints>, String> {
        let (det_w, det_h) = compute_dbnet_target_size(det_src_w, det_src_h);
        let resized_rgba =
            resize_rgba_bilinear_opencv(det_src_rgba, det_src_w, det_src_h, det_w, det_h);

        let tensor_data = build_normalized_3ch_tensor(
            &resized_rgba,
            det_w as usize,
            det_h as usize,
            self.config.preprocess.channel_order,
            &DET_IMAGENET_MEAN,
            &DET_IMAGENET_STD,
        );
        let input_val = Value::from_shape([1, 3, det_h as usize, det_w as usize], tensor_data)
            .map_err(|e| i18n::format_ocr_paddle_dbnet_input_err(&e, locale))?;

        let [output_val] = self
            .det_model
            .run_n(
                vec![(self.det_input_id, input_val.into())],
                [self.det_output_id],
                None,
            )
            .map_err(|e| i18n::format_ocr_paddle_dbnet_run_err(&e, locale))?;

        let (map_h, map_w, prob_map) =
            extract_dbnet_probability_map(output_val, self.det_output_rank_hint, locale)?;
        Ok(dbnet_postprocess_quads(
            &prob_map, map_w, map_h, det_src_w, det_src_h,
        ))
    }

    fn recognize_single_line_rgba(
        &self,
        line_w: u32,
        line_h: u32,
        line_rgba: &[u8],
        locale: UiLocale,
    ) -> Result<(String, f32), String> {
        if line_w == 0 || line_h == 0 {
            return Ok((String::new(), 0.0));
        }

        let target_h = self.config.preprocess.target_height.unwrap_or(48).max(16) as usize;
        let content_w =
            if let Some(fixed_w) = self.config.preprocess.target_width.filter(|&w| w > 0) {
                (fixed_w as usize).clamp(8, 3200)
            } else {
                (((target_h as f32) * (line_w as f32 / line_h as f32)).ceil() as usize)
                    .clamp(8, 3200)
            };

        let resized_rgba = resize_rgba_bilinear_opencv(
            line_rgba,
            line_w,
            line_h,
            content_w as u32,
            target_h as u32,
        );

        let (channels, padded_w, tensor_data) = build_rec_input_tensor_padded(
            &resized_rgba,
            content_w,
            target_h,
            PADDLE_REC_MIN_PADDED_WIDTH,
            self.config.preprocess.channel_order,
            &self.config.preprocess.mean,
            &self.config.preprocess.std,
        );
        let input_val = Value::from_shape([1, channels, target_h, padded_w], tensor_data)
            .map_err(|e| i18n::format_ocr_paddle_ctc_input_err(&e, locale))?;

        let [output_val] = self
            .rec_model
            .run_n(
                vec![(self.rec_input_id, input_val.into())],
                [self.rec_output_id],
                None,
            )
            .map_err(|e| i18n::format_ocr_paddle_ctc_run_err(&e, locale))?;

        let ([d0, d1, num_classes], data) = output_val
            .into_shape_vec::<f32, 3>()
            .map_err(|e| i18n::format_ocr_paddle_ctc_output_shape_err(&e, locale))?;

        let seq_len = if d0 == 1 {
            d1
        } else if d1 == 1 {
            // `[seq_len, batch=1, num_classes]` shares identical contiguous row layout with `[1, seq_len, num_classes]`.
            d0
        } else {
            return Err(i18n::format_ocr_paddle_ctc_invalid_batch(
                d0,
                d1,
                num_classes,
                locale,
            ));
        };

        Ok(ctc_greedy_decode(
            &data,
            seq_len,
            num_classes,
            self.config.decode.ctc_blank_index,
            &self.dictionary,
        ))
    }

    fn recognize_detected_quad(
        &self,
        det_src_rgba: &[u8],
        det_src_w: u32,
        det_src_h: u32,
        quad: &QuadPoints,
        locale: UiLocale,
    ) -> Result<(String, f32), String> {
        let (crop_w, crop_h, upright_rgba) =
            crop_quad_rgba(det_src_rgba, det_src_w, det_src_h, quad);
        let upright_res =
            self.recognize_single_line_rgba(crop_w, crop_h, &upright_rgba, locale)?;

        if crop_h as f32 >= crop_w as f32 * 1.5 {
            let (rot_w, rot_h, rot_rgba) = rotate_rgba_90_ccw(crop_w, crop_h, &upright_rgba);
            let rot_res = self.recognize_single_line_rgba(rot_w, rot_h, &rot_rgba, locale)?;
            Ok(select_tall_quad_orientation(
                crop_w,
                crop_h,
                upright_res,
                rot_res,
            ))
        } else {
            Ok(upright_res)
        }
    }
}

impl OcrEngineBackend for PaddleCtcBackend {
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
        let opaque_orig_rgba = flatten_rgba_onto_white(width, height, rgba, locale)?;

        let (pad_w, pad_h, pad_rgba) = pad_opaque_rgba_with_median_border(
            width,
            height,
            &opaque_orig_rgba,
            self.config.preprocess.border_pad_px,
        );
        let (det_src_w, det_src_h, det_src_rgba) =
            if (pad_h < 48 || pad_w < 96) && pad_w * 2 <= 4096 && pad_h * 2 <= 4096 {
                let up_w = pad_w * 2;
                let up_h = pad_h * 2;
                let upscaled = resize_rgba_bilinear_opencv(&pad_rgba, pad_w, pad_h, up_w, up_h);
                (up_w, up_h, upscaled)
            } else {
                (pad_w, pad_h, pad_rgba)
            };

        let quads = self.detect_text_quads(det_src_w, det_src_h, &det_src_rgba, locale)?;
        let mut line_boxes = Vec::with_capacity(quads.len());

        for quad in &quads {
            let (text, mean_prob) =
                self.recognize_detected_quad(&det_src_rgba, det_src_w, det_src_h, quad, locale)?;
            if !text.trim().is_empty() && mean_prob >= MULTI_BOX_REC_MIN_CONFIDENCE {
                let (min_x, max_x, min_y, max_y) = quad_axis_aligned_bounds(quad);
                line_boxes.push(OcrLineBox {
                    text,
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                });
            }
        }

        if !line_boxes.is_empty() {
            return Ok(format_ocr_lines_with_mode(
                &line_boxes,
                self.config.decode.line_join_mode,
            ));
        }

        // Policy 3-A: Whole-crop 1-line CTC fallback whenever `line_boxes.is_empty()`
        // (both when DBNet returns `0` quads and when candidate quads fail recognition confidence).
        if should_run_tight_crop_fallback(line_boxes.len(), width, height) {
            let (fb_w, fb_h, fb_rgba) = pad_opaque_rgba_with_median_border(
                width,
                height,
                &opaque_orig_rgba,
                TIGHT_CROP_FALLBACK_PAD_PX,
            );
            let (text, mean_prob) =
                self.recognize_single_line_rgba(fb_w, fb_h, &fb_rgba, locale)?;
            if let Some(accepted) =
                evaluate_tight_crop_fallback_candidate(width, height, &text, mean_prob)
            {
                return Ok(accepted);
            }
        }

        Ok(String::new())
    }
}

fn resolve_input_node_id(
    model: &Model,
    explicit_name: Option<&str>,
    model_label: &str,
    locale: UiLocale,
) -> Result<NodeId, String> {
    if let Some(name) = explicit_name.map(str::trim).filter(|s| !s.is_empty()) {
        model.find_node(name).ok_or_else(|| {
            i18n::format_ocr_paddle_input_node_not_found(model_label, name, locale)
        })
    } else {
        model
            .input_ids()
            .first()
            .copied()
            .ok_or_else(|| i18n::format_ocr_paddle_no_input_nodes(model_label, locale))
    }
}

fn resolve_det_output_node_id(
    det_model: &Model,
    explicit_name: Option<&str>,
    locale: UiLocale,
) -> Result<NodeId, String> {
    if let Some(name) = explicit_name.map(str::trim).filter(|s| !s.is_empty()) {
        det_model
            .find_node(name)
            .ok_or_else(|| i18n::format_ocr_paddle_det_output_node_not_found(name, locale))
    } else {
        det_model
            .output_ids()
            .first()
            .copied()
            .ok_or_else(|| i18n::ocr_paddle_det_no_output_nodes(locale).to_string())
    }
}

fn resolve_rec_output_node_id(
    rec_model: &Model,
    explicit_name: Option<&str>,
    dict_len: usize,
    locale: UiLocale,
) -> Result<NodeId, String> {
    if let Some(name) = explicit_name.map(str::trim).filter(|s| !s.is_empty()) {
        return rec_model
            .find_node(name)
            .ok_or_else(|| i18n::format_ocr_paddle_rec_output_node_not_found(name, locale));
    }

    let out_ids = rec_model.output_ids();
    let &first_id = out_ids
        .first()
        .ok_or_else(|| i18n::ocr_paddle_rec_no_output_nodes(locale).to_string())?;

    if out_ids.len() > 1 {
        for &oid in out_ids {
            if let Some(shape) = rec_model.node_info(oid).and_then(|info| info.shape())
                && shape.len() == 3
                && matches!(
                    shape[2],
                    Dimension::Fixed(n) if n == dict_len + 1 || n == dict_len + 2
                )
            {
                return Ok(oid);
            }
        }
    }

    Ok(first_id)
}

/// Center-aligned 4-neighbor bilinear RGBA resizer matching OpenCV `cv2.resize(..., INTER_LINEAR)`.
pub fn resize_rgba_bilinear_opencv(
    src_rgba: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return Vec::new();
    }
    let sw = src_w as usize;
    let sh = src_h as usize;
    if src_rgba.len() < sw.saturating_mul(sh).saturating_mul(4) {
        return Vec::new();
    }
    if src_w == dst_w && src_h == dst_h {
        return src_rgba[..sw * sh * 4].to_vec();
    }

    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let scale_x = src_w as f32 / dst_w as f32;
    let scale_y = src_h as f32 / dst_h as f32;
    let max_sx = (src_w - 1) as f32;
    let max_sy = (src_h - 1) as f32;

    let mut x_samples = Vec::with_capacity(dw);
    for dx in 0..dw {
        let src_fx = if dst_w == 1 || src_w == 1 {
            0.0
        } else {
            ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, max_sx)
        };
        let x0 = src_fx.floor() as usize;
        let x1 = (x0 + 1).min(sw - 1);
        let wx = src_fx - x0 as f32;
        x_samples.push((x0, x1, wx));
    }

    let mut dst = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        let src_fy = if dst_h == 1 || src_h == 1 {
            0.0
        } else {
            ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, max_sy)
        };
        let y0 = src_fy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = src_fy - y0 as f32;
        let inv_wy = 1.0 - wy;

        let row0 = y0 * sw * 4;
        let row1 = y1 * sw * 4;
        let dst_row = dy * dw * 4;

        for (dx, &(x0, x1, wx)) in x_samples.iter().enumerate() {
            let inv_wx = 1.0 - wx;
            let i00 = row0 + x0 * 4;
            let i10 = row0 + x1 * 4;
            let i01 = row1 + x0 * 4;
            let i11 = row1 + x1 * 4;
            let out_idx = dst_row + dx * 4;

            for c in 0..4 {
                let top = src_rgba[i00 + c] as f32 * inv_wx + src_rgba[i10 + c] as f32 * wx;
                let bot = src_rgba[i01 + c] as f32 * inv_wx + src_rgba[i11 + c] as f32 * wx;
                let val = top * inv_wy + bot * wy;
                dst[out_idx + c] = val.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    dst
}

fn flatten_rgba_onto_white(
    width: u32,
    height: u32,
    rgba: &[u8],
    locale: UiLocale,
) -> Result<Vec<u8>, String> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| i18n::ocr_err_invalid_image_dimensions(locale).to_string())?;
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Err(i18n::ocr_err_empty_or_invalid_image_buffer(locale).to_string());
    }

    let mut out = vec![255u8; expected_len];
    for (src, dst) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let a = src[3] as u32;
        if a == 255 {
            *dst = [src[0], src[1], src[2], 255];
        } else {
            let inv = 255 - a;
            dst[0] = ((src[0] as u32 * a + 255 * inv) / 255) as u8;
            dst[1] = ((src[1] as u32 * a + 255 * inv) / 255) as u8;
            dst[2] = ((src[2] as u32 * a + 255 * inv) / 255) as u8;
            dst[3] = 255;
        }
    }
    Ok(out)
}

fn pad_opaque_rgba_with_median_border(
    width: u32,
    height: u32,
    opaque_rgba: &[u8],
    border_pad_px: u32,
) -> (u32, u32, Vec<u8>) {
    let pad = border_pad_px.min(128);
    if pad == 0 {
        return (width, height, opaque_rgba.to_vec());
    }

    let w = width as usize;
    let h = height as usize;
    let perim_cap = (w * 2 + h * 2).max(4);
    let mut rs = Vec::with_capacity(perim_cap);
    let mut gs = Vec::with_capacity(perim_cap);
    let mut bs = Vec::with_capacity(perim_cap);

    let mut push_sample = |x: usize, y: usize| {
        let idx = (y * w + x) * 4;
        rs.push(opaque_rgba[idx]);
        gs.push(opaque_rgba[idx + 1]);
        bs.push(opaque_rgba[idx + 2]);
    };

    for x in 0..w {
        push_sample(x, 0);
        if h > 1 {
            push_sample(x, h - 1);
        }
    }
    if h > 2 {
        for y in 1..(h - 1) {
            push_sample(0, y);
            if w > 1 {
                push_sample(w - 1, y);
            }
        }
    }

    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = rs.len() / 2;
    let bg = [rs[mid], gs[mid], bs[mid], 255u8];

    let padded_w = width + pad * 2;
    let padded_h = height + pad * 2;
    let pw = padded_w as usize;
    let ph = padded_h as usize;

    let mut padded = vec![0u8; pw * ph * 4];
    for px in padded.as_chunks_mut::<4>().0.iter_mut() {
        *px = bg;
    }

    let pad_usize = pad as usize;
    for y in 0..h {
        let src_start = y * w * 4;
        let dst_start = ((y + pad_usize) * pw + pad_usize) * 4;
        padded[dst_start..dst_start + w * 4]
            .copy_from_slice(&opaque_rgba[src_start..src_start + w * 4]);
    }

    (padded_w, padded_h, padded)
}

fn compute_dbnet_target_size(src_w: u32, src_h: u32) -> (u32, u32) {
    let max_side = src_w.max(src_h);
    let min_side = src_w.min(src_h);
    let scale = if max_side > DET_LIMIT_SIDE_LEN {
        DET_LIMIT_SIDE_LEN as f32 / max_side as f32
    } else if min_side < 32 {
        32.0 / min_side.max(1) as f32
    } else {
        1.0
    };

    let det_w = (((src_w as f32 * scale) / 32.0).round() as usize * 32).max(32) as u32;
    let det_h = (((src_h as f32 * scale) / 32.0).round() as usize * 32).max(32) as u32;
    (det_w, det_h)
}

fn build_normalized_3ch_tensor(
    rgba: &[u8],
    width: usize,
    height: usize,
    channel_order: ChannelOrder,
    mean: &[f32],
    std: &[f32],
) -> Vec<f32> {
    let plane = width * height;
    let mut tensor = vec![0.0f32; 3 * plane];

    let m0 = mean.first().copied().unwrap_or(0.5);
    let m1 = mean.get(1).copied().unwrap_or(m0);
    let m2 = mean.get(2).copied().unwrap_or(m0);

    let sanitize_std = |s: f32| if s.abs() < 1e-6 { 1.0 } else { s };
    let s0 = sanitize_std(std.first().copied().unwrap_or(0.5));
    let s1 = sanitize_std(std.get(1).copied().unwrap_or(s0));
    let s2 = sanitize_std(std.get(2).copied().unwrap_or(s0));

    let use_bgr = matches!(channel_order, ChannelOrder::Bgr);

    for i in 0..plane {
        let px = &rgba[i * 4..i * 4 + 4];
        let (c0, c1, c2) = if use_bgr {
            (px[2], px[1], px[0])
        } else {
            (px[0], px[1], px[2])
        };
        tensor[i] = (c0 as f32 / 255.0 - m0) / s0;
        tensor[plane + i] = (c1 as f32 / 255.0 - m1) / s1;
        tensor[2 * plane + i] = (c2 as f32 / 255.0 - m2) / s2;
    }

    tensor
}

/// Builds `[1, C, target_h, padded_w]` CTC input tensor matching PaddleOCR `RecResizeImg`,
/// right-padding columns `content_w..padded_w` with `0.0f32` when `content_w < min_padded_w`.
fn build_rec_input_tensor_padded(
    rgba: &[u8],
    content_w: usize,
    target_h: usize,
    min_padded_w: usize,
    channel_order: ChannelOrder,
    mean: &[f32],
    std: &[f32],
) -> (usize, usize, Vec<f32>) {
    let padded_w = content_w.max(min_padded_w);
    let plane = target_h * padded_w;
    let sanitize_std = |s: f32| if s.abs() < 1e-6 { 1.0 } else { s };

    match channel_order {
        ChannelOrder::Bgr | ChannelOrder::Rgb => {
            let mut tensor = vec![0.0f32; 3 * plane];
            let m0 = mean.first().copied().unwrap_or(0.5);
            let m1 = mean.get(1).copied().unwrap_or(m0);
            let m2 = mean.get(2).copied().unwrap_or(m0);
            let s0 = sanitize_std(std.first().copied().unwrap_or(0.5));
            let s1 = sanitize_std(std.get(1).copied().unwrap_or(s0));
            let s2 = sanitize_std(std.get(2).copied().unwrap_or(s0));
            let use_bgr = matches!(channel_order, ChannelOrder::Bgr);

            for y in 0..target_h {
                let src_row = y * content_w * 4;
                let dst_row = y * padded_w;
                for x in 0..content_w {
                    let px = &rgba[src_row + x * 4..src_row + x * 4 + 4];
                    let (c0, c1, c2) = if use_bgr {
                        (px[2], px[1], px[0])
                    } else {
                        (px[0], px[1], px[2])
                    };
                    let dst_idx = dst_row + x;
                    tensor[dst_idx] = (c0 as f32 / 255.0 - m0) / s0;
                    tensor[plane + dst_idx] = (c1 as f32 / 255.0 - m1) / s1;
                    tensor[2 * plane + dst_idx] = (c2 as f32 / 255.0 - m2) / s2;
                }
            }
            (3, padded_w, tensor)
        }
        ChannelOrder::Grayscale => {
            let mut tensor = vec![0.0f32; plane];
            let m0 = mean.first().copied().unwrap_or(0.5);
            let s0 = sanitize_std(std.first().copied().unwrap_or(0.5));

            for y in 0..target_h {
                let src_row = y * content_w * 4;
                let dst_row = y * padded_w;
                for x in 0..content_w {
                    let px = &rgba[src_row + x * 4..src_row + x * 4 + 4];
                    let gray = (0.299 * px[0] as f32
                        + 0.587 * px[1] as f32
                        + 0.114 * px[2] as f32)
                        / 255.0;
                    tensor[dst_row + x] = (gray - m0) / s0;
                }
            }
            (1, padded_w, tensor)
        }
    }
}

fn extract_dbnet_probability_map(
    output_val: Value,
    rank_hint: Option<usize>,
    locale: UiLocale,
) -> Result<(usize, usize, Vec<f32>), String> {
    match rank_hint {
        Some(4) => extract_4d_prob_map(output_val, locale),
        Some(3) => extract_3d_prob_map(output_val, locale),
        _ => match extract_4d_prob_map(output_val.clone(), locale) {
            Ok(res) => Ok(res),
            Err(_) => extract_3d_prob_map(output_val, locale),
        },
    }
}

fn extract_4d_prob_map(
    val: Value,
    locale: UiLocale,
) -> Result<(usize, usize, Vec<f32>), String> {
    let ([b, c, map_h, map_w], mut data) = val
        .into_shape_vec::<f32, 4>()
        .map_err(|e| i18n::format_ocr_paddle_dbnet_4d_unpack_err(&e, locale))?;
    if b == 0 || c == 0 || map_h == 0 || map_w == 0 {
        return Err(i18n::format_ocr_paddle_dbnet_4d_empty(
            b, c, map_h, map_w, locale,
        ));
    }
    data.truncate(map_h * map_w);
    Ok((map_h, map_w, data))
}

fn extract_3d_prob_map(
    val: Value,
    locale: UiLocale,
) -> Result<(usize, usize, Vec<f32>), String> {
    let ([b, map_h, map_w], mut data) = val
        .into_shape_vec::<f32, 3>()
        .map_err(|e| i18n::format_ocr_paddle_dbnet_3d_unpack_err(&e, locale))?;
    if b == 0 || map_h == 0 || map_w == 0 {
        return Err(i18n::format_ocr_paddle_dbnet_3d_empty(
            b, map_h, map_w, locale,
        ));
    }
    data.truncate(map_h * map_w);
    Ok((map_h, map_w, data))
}

/// Extracts, filters, unclips, scales, and canonically orders `[tl, tr, br, bl]` quads from a DBNet probability map.
pub fn dbnet_postprocess_quads(
    prob_map: &[f32],
    map_w: usize,
    map_h: usize,
    dst_w: u32,
    dst_h: u32,
) -> Vec<QuadPoints> {
    if map_w == 0
        || map_h == 0
        || dst_w == 0
        || dst_h == 0
        || prob_map.len() < map_w.saturating_mul(map_h)
    {
        return Vec::new();
    }

    let total = map_w * map_h;
    let mut visited = vec![false; total];
    let mut stack = Vec::new();
    let mut boundary_pts: Vec<[f32; 2]> = Vec::new();
    let mut quads: Vec<QuadPoints> = Vec::new();
    let mut candidates_evaluated = 0usize;

    let scale_x = dst_w as f32 / map_w as f32;
    let scale_y = dst_h as f32 / map_h as f32;
    let max_dst_x = (dst_w - 1) as f32;
    let max_dst_y = (dst_h - 1) as f32;

    let is_fg = |x: usize, y: usize| -> bool { prob_map[y * map_w + x] >= DET_PIXEL_THRESH };

    'outer: for y in 0..map_h {
        for x in 0..map_w {
            let start_idx = y * map_w + x;
            if visited[start_idx] || !is_fg(x, y) {
                continue;
            }

            visited[start_idx] = true;
            stack.clear();
            stack.push(start_idx);
            boundary_pts.clear();

            let mut pixel_count = 0usize;
            let mut prob_sum = 0.0f64;

            while let Some(curr) = stack.pop() {
                let cx = curr % map_w;
                let cy = curr / map_w;
                pixel_count += 1;
                prob_sum += prob_map[curr] as f64;

                let is_border = cx == 0
                    || cy == 0
                    || cx + 1 == map_w
                    || cy + 1 == map_h
                    || !is_fg(cx - 1, cy)
                    || !is_fg(cx + 1, cy)
                    || !is_fg(cx, cy - 1)
                    || !is_fg(cx, cy + 1);
                if is_border {
                    boundary_pts.push([cx as f32 + 0.5, cy as f32 + 0.5]);
                }

                let y_min = cy.saturating_sub(1);
                let y_max = (cy + 1).min(map_h - 1);
                let x_min = cx.saturating_sub(1);
                let x_max = (cx + 1).min(map_w - 1);

                for ny in y_min..=y_max {
                    let row_off = ny * map_w;
                    for nx in x_min..=x_max {
                        let n_idx = row_off + nx;
                        if !visited[n_idx] && prob_map[n_idx] >= DET_PIXEL_THRESH {
                            visited[n_idx] = true;
                            stack.push(n_idx);
                        }
                    }
                }
            }

            if pixel_count < DET_MIN_COMPONENT_PIXELS {
                continue;
            }

            candidates_evaluated += 1;
            let component_score = (prob_sum / pixel_count as f64) as f32;
            if component_score >= DET_BOX_SCORE_THRESH
                && let Some((rect_cx, rect_cy, rect_w, rect_h, angle_rad)) =
                    fit_min_area_oriented_rect(&boundary_pts)
                && rect_w.min(rect_h) >= DET_MIN_RECT_SIDE
            {
                let unclip_d =
                    (rect_w * rect_h * DET_UNCLIP_RATIO) / (2.0 * (rect_w + rect_h));
                let exp_w = rect_w + 2.0 * unclip_d + DET_UNCLIP_SAFETY_PAD_PX;
                let exp_h = rect_h + 2.0 * unclip_d + DET_UNCLIP_SAFETY_PAD_PX;

                let ordered = build_oriented_rect_quad(
                    rect_cx, rect_cy, exp_w, exp_h, angle_rad, scale_x, scale_y, max_dst_x,
                    max_dst_y,
                );
                let (mapped_w, mapped_h) = quad_edge_dimensions(&ordered);
                if mapped_w >= DET_MIN_MAPPED_QUAD_SIDE && mapped_h >= DET_MIN_MAPPED_QUAD_SIDE {
                    quads.push(ordered);
                }
            }

            if candidates_evaluated >= DET_MAX_CANDIDATES {
                break 'outer;
            }
        }
    }

    quads.sort_by(|a, b| {
        a[0][1]
            .total_cmp(&b[0][1])
            .then_with(|| a[0][0].total_cmp(&b[0][0]))
    });
    quads
}

fn cross_2d(o: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn convex_hull_2d(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if points.len() <= 1 {
        return points.to_vec();
    }

    let mut pts = points.to_vec();
    pts.sort_by(|a, b| {
        a[0].total_cmp(&b[0])
            .then_with(|| a[1].total_cmp(&b[1]))
    });
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    if pts.len() <= 2 {
        return pts;
    }

    let mut lower: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for &p in &pts {
        while lower.len() >= 2
            && cross_2d(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0
        {
            lower.pop();
        }
        lower.push(p);
    }

    let mut upper: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for &p in pts.iter().rev() {
        while upper.len() >= 2
            && cross_2d(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0
        {
            upper.pop();
        }
        upper.push(p);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn fold_angle_quarter_pi(mut angle: f32) -> f32 {
    while angle > FRAC_PI_4 {
        angle -= FRAC_PI_2;
    }
    while angle < -FRAC_PI_4 {
        angle += FRAC_PI_2;
    }
    angle
}

/// Emits `[top_left, top_right, bottom_right, bottom_left]` directly from normalized `[-pi/4, pi/4]`
/// oriented basis vectors `u = (cos_t, sin_t)` (`+X`) and `v = (-sin_t, cos_t)` (`+Y`),
/// preventing 90° corner twists on tilted tall narrow boxes without raw X-coordinate re-sorting.
#[allow(clippy::too_many_arguments)]
fn build_oriented_rect_quad(
    rect_cx: f32,
    rect_cy: f32,
    exp_w: f32,
    exp_h: f32,
    angle_rad: f32,
    scale_x: f32,
    scale_y: f32,
    max_dst_x: f32,
    max_dst_y: f32,
) -> QuadPoints {
    let theta = fold_angle_quarter_pi(angle_rad);
    let (sin_t, cos_t) = theta.sin_cos();
    let hw = 0.5 * exp_w;
    let hh = 0.5 * exp_h;

    let map_corners = [
        [
            rect_cx - hw * cos_t + hh * sin_t,
            rect_cy - hw * sin_t - hh * cos_t,
        ],
        [
            rect_cx + hw * cos_t + hh * sin_t,
            rect_cy + hw * sin_t - hh * cos_t,
        ],
        [
            rect_cx + hw * cos_t - hh * sin_t,
            rect_cy + hw * sin_t + hh * cos_t,
        ],
        [
            rect_cx - hw * cos_t - hh * sin_t,
            rect_cy - hw * sin_t + hh * cos_t,
        ],
    ];

    let mut quad = [[0.0f32; 2]; 4];
    for (src_c, dst_c) in map_corners.iter().zip(quad.iter_mut()) {
        dst_c[0] = (src_c[0] * scale_x).clamp(0.0, max_dst_x);
        dst_c[1] = (src_c[1] * scale_y).clamp(0.0, max_dst_y);
    }
    quad
}

/// Fits the exact minimum-area oriented rectangle `(cx, cy, rect_w, rect_h, angle_rad)` over 2D points.
fn fit_min_area_oriented_rect(points: &[[f32; 2]]) -> Option<(f32, f32, f32, f32, f32)> {
    let hull = convex_hull_2d(points);
    if hull.len() < 3 {
        return None;
    }

    let mut best_area = f32::INFINITY;
    let mut best_rect: Option<(f32, f32, f32, f32, f32)> = None;

    let mut evaluate_angle = |raw_angle: f32| {
        let theta = fold_angle_quarter_pi(raw_angle);
        let (sin_t, cos_t) = theta.sin_cos();

        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;

        for &[px, py] in &hull {
            let u = px * cos_t + py * sin_t;
            let v = -px * sin_t + py * cos_t;
            min_u = min_u.min(u);
            max_u = max_u.max(u);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }

        let w = max_u - min_u;
        let h = max_v - min_v;
        let area = w * h;
        if area < best_area {
            best_area = area;
            let cu = 0.5 * (min_u + max_u);
            let cv = 0.5 * (min_v + max_v);
            let cx = cu * cos_t - cv * sin_t;
            let cy = cu * sin_t + cv * cos_t;
            best_rect = Some((cx, cy, w, h, theta));
        }
    };

    evaluate_angle(0.0);
    for i in 0..hull.len() {
        let p0 = hull[i];
        let p1 = hull[(i + 1) % hull.len()];
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        if dx.abs() > 1e-6 || dy.abs() > 1e-6 {
            evaluate_angle(dy.atan2(dx));
        }
    }

    best_rect
}

fn edge_distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn quad_edge_dimensions(quad: &QuadPoints) -> (f32, f32) {
    let [tl, tr, br, bl] = *quad;
    let w = edge_distance(tl, tr).max(edge_distance(bl, br));
    let h = edge_distance(tl, bl).max(edge_distance(tr, br));
    (w, h)
}

fn quad_axis_aligned_bounds(quad: &QuadPoints) -> (f32, f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &[x, y] in quad {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    (min_x, max_x, min_y, max_y)
}

/// Bilinearly samples a detected quad `[tl, tr, br, bl]` in its upright `[0..crop_w, 0..crop_h]` frame.
pub fn crop_quad_rgba(
    src_rgba: &[u8],
    src_w: u32,
    src_h: u32,
    quad: &QuadPoints,
) -> (u32, u32, Vec<u8>) {
    let [tl, tr, br, bl] = *quad;
    let (edge_w, edge_h) = quad_edge_dimensions(quad);
    let crop_w = edge_w.round().max(4.0) as u32;
    let crop_h = edge_h.round().max(4.0) as u32;

    let sw = src_w as usize;
    let sh = src_h as usize;
    let max_sx = (src_w.saturating_sub(1)) as f32;
    let max_sy = (src_h.saturating_sub(1)) as f32;
    let denom_u = (crop_w - 1).max(1) as f32;
    let denom_v = (crop_h - 1).max(1) as f32;

    let cw = crop_w as usize;
    let ch = crop_h as usize;
    let mut cropped = vec![255u8; cw * ch * 4];

    for py in 0..ch {
        let v = py as f32 / denom_v;
        let inv_v = 1.0 - v;
        for px in 0..cw {
            let u = px as f32 / denom_u;
            let inv_u = 1.0 - u;

            let sx = (inv_u * inv_v * tl[0]
                + u * inv_v * tr[0]
                + inv_u * v * bl[0]
                + u * v * br[0])
                .clamp(0.0, max_sx);
            let sy = (inv_u * inv_v * tl[1]
                + u * inv_v * tr[1]
                + inv_u * v * bl[1]
                + u * v * br[1])
                .clamp(0.0, max_sy);

            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let y1 = (y0 + 1).min(sh - 1);
            let wx = sx - x0 as f32;
            let wy = sy - y0 as f32;
            let inv_wx = 1.0 - wx;
            let inv_wy = 1.0 - wy;

            let i00 = (y0 * sw + x0) * 4;
            let i10 = (y0 * sw + x1) * 4;
            let i01 = (y1 * sw + x0) * 4;
            let i11 = (y1 * sw + x1) * 4;
            let out_idx = (py * cw + px) * 4;

            for c in 0..3 {
                let top = src_rgba[i00 + c] as f32 * inv_wx + src_rgba[i10 + c] as f32 * wx;
                let bot = src_rgba[i01 + c] as f32 * inv_wx + src_rgba[i11 + c] as f32 * wx;
                cropped[out_idx + c] = (top * inv_wy + bot * wy).round().clamp(0.0, 255.0) as u8;
            }
            cropped[out_idx + 3] = 255;
        }
    }

    (crop_w, crop_h, cropped)
}

/// Selects between upright (`0°`) and 90°-CCW recognition results on tall quads (`crop_h >= crop_w * 1.5`),
/// applying a `+0.06` upright prior bias when `1.5 <= crop_h / crop_w < 2.2` to avoid rotating upright narrow tokens sideways.
pub fn select_tall_quad_orientation(
    crop_w: u32,
    crop_h: u32,
    upright: (String, f32),
    rotated_ccw: (String, f32),
) -> (String, f32) {
    let (up_text, up_prob) = upright;
    let (rot_text, rot_prob) = rotated_ccw;
    let upright_bonus = if (crop_h as f32) < (crop_w as f32) * 2.2 {
        0.06
    } else {
        0.0
    };
    if !rot_text.trim().is_empty()
        && (up_text.trim().is_empty() || rot_prob > up_prob + upright_bonus)
    {
        (rot_text, rot_prob)
    } else {
        (up_text, up_prob)
    }
}

fn rotate_rgba_90_ccw(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let w = width as usize;
    let h = height as usize;
    let new_w = h;
    let new_h = w;
    let mut rotated = vec![0u8; new_w * new_h * 4];

    for ny in 0..new_h {
        let sx = w - 1 - ny;
        for nx in 0..new_w {
            let sy = nx;
            let src_idx = (sy * w + sx) * 4;
            let dst_idx = (ny * new_w + nx) * 4;
            rotated[dst_idx..dst_idx + 4].copy_from_slice(&rgba[src_idx..src_idx + 4]);
        }
    }

    (height, width, rotated)
}

/// Greedy CTC decoder supporting both post-Softmax probabilities and raw logits, repeat/blank collapse,
/// and PaddleOCR's trailing `dictionary.len()` space class (`use_space_char = true`).
pub fn ctc_greedy_decode(
    time_major_rows: &[f32],
    seq_len: usize,
    num_classes: usize,
    blank_idx: usize,
    dictionary: &[String],
) -> (String, f32) {
    if seq_len == 0
        || num_classes == 0
        || time_major_rows.len() < seq_len.saturating_mul(num_classes)
    {
        return (String::new(), 0.0);
    }

    let mut prev_idx: Option<usize> = None;
    let mut decoded = String::new();
    let mut prob_sum = 0.0f64;
    let mut emitted_count = 0usize;

    for t in 0..seq_len {
        let row = &time_major_rows[t * num_classes..(t + 1) * num_classes];
        let mut best_idx = 0usize;
        let mut best_val = row[0];
        let mut all_in_prob_bounds = true;
        let mut row_sum = 0.0f64;

        for (j, &v) in row.iter().enumerate() {
            if v > best_val {
                best_val = v;
                best_idx = j;
            }
            if (-0.01..=1.01).contains(&v) {
                row_sum += v as f64;
            } else {
                all_in_prob_bounds = false;
            }
        }

        let is_repeat = prev_idx == Some(best_idx);
        prev_idx = Some(best_idx);
        if is_repeat || best_idx == blank_idx {
            continue;
        }

        let best_prob = if all_in_prob_bounds && (row_sum - 1.0).abs() <= 0.05 {
            best_val.clamp(0.0, 1.0)
        } else {
            let mut exp_sum = 0.0f64;
            for &v in row {
                exp_sum += ((v - best_val) as f64).exp();
            }
            if exp_sum > 0.0 && exp_sum.is_finite() {
                (1.0 / exp_sum).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        };

        let dict_idx = if best_idx > blank_idx {
            best_idx - 1
        } else {
            best_idx
        };

        if let Some(token) = dictionary.get(dict_idx) {
            decoded.push_str(token);
            prob_sum += best_prob as f64;
            emitted_count += 1;
        } else if dict_idx == dictionary.len() {
            decoded.push(' ');
            prob_sum += best_prob as f64;
            emitted_count += 1;
        }
    }

    let mean_prob = if emitted_count > 0 {
        (prob_sum / emitted_count as f64) as f32
    } else {
        0.0
    };
    (decoded, mean_prob)
}

/// Checks Policy 3-A tight small-crop dimensional eligibility (`orig_h <= 180 && orig_w <= 1400 && area <= 180_000`).
pub fn is_tight_small_crop(orig_w: u32, orig_h: u32) -> bool {
    orig_w > 0
        && orig_h > 0
        && orig_h <= TIGHT_CROP_FALLBACK_MAX_HEIGHT
        && orig_w <= TIGHT_CROP_FALLBACK_MAX_WIDTH
        && (orig_w as u64 * orig_h as u64) <= TIGHT_CROP_FALLBACK_MAX_AREA
}

/// Triggers Policy 3-A whole-crop 1-line fallback whenever `surviving_line_boxes == 0` and crop passes HiDPI tight-crop bounds.
pub fn should_run_tight_crop_fallback(surviving_line_boxes: usize, orig_w: u32, orig_h: u32) -> bool {
    surviving_line_boxes == 0 && is_tight_small_crop(orig_w, orig_h)
}

/// Evaluates Policy 3-A tight-crop 1-line CTC fallback result against dimensional and `>= 0.55` confidence gates.
pub fn evaluate_tight_crop_fallback_candidate(
    orig_w: u32,
    orig_h: u32,
    recognized_text: &str,
    mean_prob: f32,
) -> Option<String> {
    if !is_tight_small_crop(orig_w, orig_h) {
        return None;
    }
    let trimmed = recognized_text.trim();
    if trimmed.is_empty() || mean_prob < TIGHT_CROP_FALLBACK_MIN_CONFIDENCE {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctc_greedy_decoder_collapses_repeats_maps_trailing_space_class_and_scores_logits_or_probs() {
        // Dictionary has 3 tokens: idx 1 -> "a", idx 2 -> "b", idx 3 -> "語".
        // Class 0 is CTC blank; class 4 (`dict.len() + 1`) is PaddleOCR trailing space (`use_space_char=true`);
        // class 5 is out-of-range and must be safely ignored without panicking.
        let dict = vec!["a".to_string(), "b".to_string(), "語".to_string()];
        let num_classes = 6;

        // 1. Post-Softmax probabilities: sequence `a, a, blank, a, space(4), 語, out_of_range(5)` -> `"aa 語"`
        let prob_rows: Vec<f32> = vec![
            // t=0: class 1 ("a") @ 0.90 (emitted #1)
            0.05, 0.90, 0.02, 0.01, 0.01, 0.01,
            // t=1: repeat class 1 ("a") @ 0.85 (collapsed)
            0.08, 0.85, 0.03, 0.02, 0.01, 0.01,
            // t=2: blank class 0 @ 0.95 (ignored, resets repeat latch)
            0.95, 0.01, 0.01, 0.01, 0.01, 0.01,
            // t=3: class 1 ("a") @ 0.80 (emitted #2)
            0.10, 0.80, 0.04, 0.03, 0.02, 0.01,
            // t=4: trailing space class 4 (" ") @ 0.70 (emitted #3)
            0.10, 0.05, 0.05, 0.05, 0.70, 0.05,
            // t=5: class 3 ("語") @ 0.88 (emitted #4)
            0.04, 0.02, 0.02, 0.88, 0.02, 0.02,
            // t=6: out-of-range class 5 @ 0.90 (safely ignored without affecting text or confidence)
            0.02, 0.02, 0.02, 0.02, 0.02, 0.90,
        ];
        let (text_prob, conf_prob) = ctc_greedy_decode(&prob_rows, 7, num_classes, 0, &dict);
        assert_eq!(text_prob, "aa 語");
        let expected_mean_prob = (0.90 + 0.80 + 0.70 + 0.88) / 4.0;
        assert!(
            (conf_prob - expected_mean_prob).abs() < 1e-4,
            "Expected post-Softmax mean confidence {expected_mean_prob}, got {conf_prob}"
        );

        // 2. Raw unnormalized logits: sequence `b, blank, 語` -> `"b語"` with exact Softmax scoring
        let logit_rows: Vec<f32> = vec![
            // t=0: class 2 ("b") logit = 6.0, others = 0.0
            0.0, 0.0, 6.0, 0.0, 0.0, 0.0,
            // t=1: blank class 0 logit = 5.0
            5.0, -1.0, -1.0, -1.0, -1.0, -1.0,
            // t=2: class 3 ("語") logit = 4.0, others = 0.0
            0.0, 0.0, 0.0, 4.0, 0.0, 0.0,
        ];
        let (text_logit, conf_logit) = ctc_greedy_decode(&logit_rows, 3, num_classes, 0, &dict);
        assert_eq!(text_logit, "b語");
        let p_t0 = 6.0_f32.exp() / (6.0_f32.exp() + 5.0);
        let p_t2 = 4.0_f32.exp() / (4.0_f32.exp() + 5.0);
        let expected_logit_conf = 0.5 * (p_t0 + p_t2);
        assert!(
            (conf_logit - expected_logit_conf).abs() < 1e-4,
            "Expected raw-logit Softmax confidence {expected_logit_conf}, got {conf_logit}"
        );
    }

    #[test]
    fn dbnet_postprocess_extracts_unclipped_quads_and_filters_low_score_noise() {
        let map_w = 256usize;
        let map_h = 128usize;
        let mut prob_map = vec![0.02f32; map_w * map_h];

        let mut fill_rect = |x0: usize, y0: usize, x1: usize, y1: usize, val: f32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    prob_map[y * map_w + x] = val;
                }
            }
        };

        // Clean high-probability horizontal text bar #1 (top): x in 24..180, y in 18..30 (`prob = 0.92`)
        fill_rect(24, 18, 180, 30, 0.92);
        // Clean high-probability horizontal text bar #2 (bottom): x in 24..210, y in 64..78 (`prob = 0.92`)
        fill_rect(24, 64, 210, 78, 0.92);
        // Tiny 2x2 high-probability noise speck (`pixel_count = 4 < 9` -> rejected)
        fill_rect(220, 12, 222, 14, 0.95);
        // Low-score smudge above pixel threshold 0.25 (`prob = 0.30 < 0.45` -> rejected)
        fill_rect(40, 102, 130, 114, 0.30);

        // Map onto 2x source image `(512, 256)`
        let quads = dbnet_postprocess_quads(&prob_map, map_w, map_h, 512, 256);
        assert_eq!(
            quads.len(),
            2,
            "Expected exactly 2 clean text quads while rejecting 2x2 speck and 0.30 smudge, got: {quads:?}"
        );

        // Verify top-to-bottom ordering, canonical `[tl, tr, br, bl]` corners, and unclipped expansion beyond shrink mask
        let q_top = &quads[0];
        let q_bot = &quads[1];
        assert!(q_top[0][1] < q_bot[0][1]);

        // Unshrunk source coordinates of bar #1 before unclipping are x in [48..360], y in [36..60].
        // With DBNet `unclip_ratio = 1.5`, unclipped quad must strictly enclose `[48..360] x [36..60]`.
        assert!(q_top[0][0] < 48.0 && q_top[1][0] > 360.0);
        assert!(q_top[0][1] < 36.0 && q_top[2][1] > 60.0);
        assert!(q_top[0][0] < q_top[1][0] && q_top[3][0] < q_top[2][0]);
        assert!(q_top[0][1] < q_top[3][1] && q_top[1][1] < q_top[2][1]);

        // Verify `crop_quad_rgba` keeps upright frame (`20 x 80`) while `rotate_rgba_90_ccw` yields `(80, 20)`
        // and `select_tall_quad_orientation` applies `+0.06` upright bias on `1.5 <= h/w < 2.2`.
        let src_img = vec![200u8; 64 * 128 * 4];
        let vertical_quad: QuadPoints = [[10.0, 10.0], [30.0, 10.0], [30.0, 90.0], [10.0, 90.0]];
        let (up_w, up_h, up_rgba) = crop_quad_rgba(&src_img, 64, 128, &vertical_quad);
        assert_eq!((up_w, up_h), (20, 80));
        let (rot_w, rot_h, _) = rotate_rgba_90_ccw(up_w, up_h, &up_rgba);
        assert_eq!((rot_w, rot_h), (80, 20));

        // Moderate tall aspect `12 x 22` (`h/w = 1.83 < 2.2`): upright stays selected unless 90°-CCW beats it by `> 0.06`.
        assert_eq!(
            select_tall_quad_orientation(12, 22, ("1".to_string(), 0.90), ("一".to_string(), 0.94)),
            ("1".to_string(), 0.90)
        );
        // True vertical column `20 x 80` (`h/w = 4.0 >= 2.2`): 90°-CCW wins with zero upright penalty.
        assert_eq!(
            select_tall_quad_orientation(
                20,
                80,
                ("一".to_string(), 0.50),
                ("縦書き".to_string(), 0.91)
            ),
            ("縦書き".to_string(), 0.91)
        );
    }

    #[test]
    fn rec_resize_img_zero_padding_and_tilted_tall_rect_corner_ordering_are_exact() {
        // 1. Narrow line (`content_w = 40, target_h = 48`) right-pads to `[1, 3, 48, 320]` with exact `0.0f32` in `40..320`.
        let narrow_rgba = vec![255u8; 40 * 48 * 4]; // white pixel -> `(1.0 - 0.5) / 0.5 = 1.0f32`
        let (ch, padded_w, tensor) = build_rec_input_tensor_padded(
            &narrow_rgba,
            40,
            48,
            PADDLE_REC_MIN_PADDED_WIDTH,
            ChannelOrder::Bgr,
            &[0.5, 0.5, 0.5],
            &[0.5, 0.5, 0.5],
        );
        assert_eq!((ch, padded_w), (3, 320));
        assert_eq!(tensor.len(), 3 * 48 * 320);
        for c in 0..3 {
            let plane_off = c * 48 * 320;
            for y in 0..48 {
                let row_off = plane_off + y * 320;
                assert!(
                    tensor[row_off..row_off + 40]
                        .iter()
                        .all(|&v| (v - 1.0).abs() < 1e-6),
                    "Active content columns 0..40 must carry normalized pixel values"
                );
                assert!(
                    tensor[row_off + 40..row_off + 320]
                        .iter()
                        .all(|&v| v == 0.0),
                    "Padded columns 40..320 must be exact 0.0f32"
                );
            }
        }

        // 2. Wide line (`content_w = 420 > 320`) remains unclipped `[1, 3, 48, 420]`.
        let wide_rgba = vec![0u8; 420 * 48 * 4]; // black pixel -> `(0.0 - 0.5) / 0.5 = -1.0f32`
        let (ch_w, padded_wide, tensor_wide) = build_rec_input_tensor_padded(
            &wide_rgba,
            420,
            48,
            PADDLE_REC_MIN_PADDED_WIDTH,
            ChannelOrder::Bgr,
            &[0.5, 0.5, 0.5],
            &[0.5, 0.5, 0.5],
        );
        assert_eq!((ch_w, padded_wide), (3, 420));
        assert_eq!(tensor_wide.len(), 3 * 48 * 420);
        assert!(tensor_wide.iter().all(|&v| (v + 1.0).abs() < 1e-6));

        // 3. Twist-free corner ordering on a tilted (`15°`) tall narrow rectangle (`width = 16, height = 200`):
        // Raw X-sorting would place both bottom corners into the "left" pair (`200 * sin(15°) = 51.76 > 16 * cos(15°)`),
        // whereas oriented basis emission preserves top edge `~16` and left edge `~200` without swapping edges.
        let tilt_rad = 15.0_f32.to_radians();
        let quad = build_oriented_rect_quad(
            200.0,
            250.0,
            16.0,
            200.0,
            tilt_rad,
            1.0,
            1.0,
            511.0,
            511.0,
        );
        let top_len = edge_distance(quad[0], quad[1]);
        let bottom_len = edge_distance(quad[3], quad[2]);
        let left_len = edge_distance(quad[0], quad[3]);
        let right_len = edge_distance(quad[1], quad[2]);
        assert!(
            (top_len - 16.0).abs() < 0.05 && (bottom_len - 16.0).abs() < 0.05,
            "Expected top/bottom edges ~16.0 without 90° corner twist, got top={top_len}, bottom={bottom_len}"
        );
        assert!(
            (left_len - 200.0).abs() < 0.05 && (right_len - 200.0).abs() < 0.05,
            "Expected left/right edges ~200.0 without 90° corner twist, got left={left_len}, right={right_len}"
        );
    }

    #[test]
    fn opencv_bilinear_resize_and_tight_crop_fallback_gate_work_deterministically() {
        // 1. OpenCV center-aligned 2x2 -> 4x1 horizontal bilinear resize verification:
        // Left pixel = 0, right pixel = 200.
        // For `src_w = 2, dst_w = 4`:
        //   dx=0 -> src_fx = clamp((0.5 * 0.5) - 0.5, 0, 1) = 0.0   -> 0
        //   dx=1 -> src_fx = clamp((1.5 * 0.5) - 0.5, 0, 1) = 0.25  -> 50
        //   dx=2 -> src_fx = clamp((2.5 * 0.5) - 0.5, 0, 1) = 0.75  -> 150
        //   dx=3 -> src_fx = clamp((3.5 * 0.5) - 0.5, 0, 1) = 1.0   -> 200
        let src_2x1 = vec![0, 0, 0, 255, 200, 100, 40, 255];
        let dst_4x1 = resize_rgba_bilinear_opencv(&src_2x1, 2, 1, 4, 1);
        let r_vals: Vec<u8> = dst_4x1.as_chunks::<4>().0.iter().map(|px| px[0]).collect();
        let g_vals: Vec<u8> = dst_4x1.as_chunks::<4>().0.iter().map(|px| px[1]).collect();
        assert_eq!(r_vals, vec![0, 50, 150, 200]);
        assert_eq!(g_vals, vec![0, 25, 75, 100]);

        // 2. HiDPI-aware Policy 3-A tight-crop dimensional, `line_boxes.is_empty()` trigger & `>= 0.55` confidence gating:
        assert!(is_tight_small_crop(320, 44));
        assert!(is_tight_small_crop(600, 160)); // HiDPI single-line snip (`96_000 <= 180_000`) allowed
        assert!(is_tight_small_crop(1000, 180)); // exact area boundary: `180_000`
        assert!(is_tight_small_crop(1400, 120)); // exact width boundary (`168_000 <= 180_000`)
        assert!(!is_tight_small_crop(800, 600)); // large crop (`480_000`) rejected
        assert!(!is_tight_small_crop(1200, 160)); // area `192_000 > 180_000` rejected
        assert!(!is_tight_small_crop(1401, 80)); // width > 1400 rejected
        assert!(!is_tight_small_crop(400, 181)); // height > 180 rejected

        // Fallback triggers whenever `line_boxes.is_empty()` (`surviving_line_boxes == 0`), even if candidate quads existed.
        assert!(should_run_tight_crop_fallback(0, 600, 160));
        assert!(!should_run_tight_crop_fallback(1, 600, 160));
        assert!(!should_run_tight_crop_fallback(0, 800, 600));

        assert_eq!(
            evaluate_tight_crop_fallback_candidate(600, 160, "  翻訳テスト  ", 0.55),
            Some("翻訳テスト".to_string())
        );
        assert_eq!(
            evaluate_tight_crop_fallback_candidate(600, 160, "低信頼ノイズ", 0.549),
            None,
            "Confidence < 0.55 must be rejected by Policy 3-A gate"
        );
        assert_eq!(
            evaluate_tight_crop_fallback_candidate(800, 600, "大画面誤検出", 0.99),
            None,
            "800x600 crop must never trigger 1-line fallback even at high confidence"
        );
        assert_eq!(
            evaluate_tight_crop_fallback_candidate(240, 36, "   ", 0.95),
            None
        );
    }
}
