use std::path::Path;

use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};

use crate::i18n::{self, UiLocale};
use crate::ocr::manifest::{LineJoinMode, ModelFileRole};
use crate::ocr::storage::InstalledModelConfig;
use crate::ocr::{
    OcrEngineBackend, OcrLineBox, format_ocr_lines_with_mode,
    preprocess_crop_for_ocr_with_pad_locale,
};

pub struct OcrsBackend {
    model_id: String,
    border_pad_px: u32,
    line_join_mode: LineJoinMode,
    engine: OcrEngine,
}

impl OcrsBackend {
    #[allow(dead_code)]
    pub fn load(model_dir: &Path, config: &InstalledModelConfig) -> Result<Self, String> {
        Self::load_locale(model_dir, config, UiLocale::Ja)
    }

    pub fn load_locale(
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

        let det_model = rten::Model::load_file(&det_path).map_err(|e| {
            i18n::format_ocr_det_onnx_init_err(&det_path.display(), &e, locale)
        })?;
        let rec_model = rten::Model::load_file(&rec_path).map_err(|e| {
            i18n::format_ocr_rec_onnx_init_err(&rec_path.display(), &e, locale)
        })?;

        let engine = OcrEngine::new(OcrEngineParams {
            detection_model: Some(det_model),
            recognition_model: Some(rec_model),
            ..Default::default()
        })
        .map_err(|e| i18n::format_ocr_ocrs_engine_init_err(&e, locale))?;

        Ok(Self {
            model_id: config.id.clone(),
            border_pad_px: config.preprocess.border_pad_px,
            line_join_mode: config.decode.line_join_mode,
            engine,
        })
    }
}

impl OcrEngineBackend for OcrsBackend {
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
        let (prep_w, prep_h, prep_rgba) = preprocess_crop_for_ocr_with_pad_locale(
            width,
            height,
            rgba,
            self.border_pad_px,
            locale,
        )?;
        let img_src = ImageSource::from_bytes(&prep_rgba, (prep_w, prep_h))
            .map_err(|e| i18n::format_ocr_ocrs_image_source_err(&e, locale))?;
        let ocr_input = self
            .engine
            .prepare_input(img_src)
            .map_err(|e| i18n::format_ocr_ocrs_prepare_input_err(&e, locale))?;

        let word_rects = self
            .engine
            .detect_words(&ocr_input)
            .map_err(|e| i18n::format_ocr_ocrs_detect_words_err(&e, locale))?;
        if word_rects.is_empty() {
            return Ok(String::new());
        }

        let line_rects = self.engine.find_text_lines(&ocr_input, &word_rects);
        let recognized = self
            .engine
            .recognize_text(&ocr_input, &line_rects)
            .map_err(|e| i18n::format_ocr_ocrs_recognize_text_err(&e, locale))?;

        let mut boxes = Vec::with_capacity(recognized.len());
        for line in recognized.into_iter().flatten() {
            let text = line.to_string();
            if text.trim().is_empty() {
                continue;
            }
            let rect = line.bounding_rect();
            boxes.push(OcrLineBox {
                text,
                min_x: rect.left() as f32,
                max_x: rect.right() as f32,
                min_y: rect.top() as f32,
                max_y: rect.bottom() as f32,
            });
        }

        Ok(format_ocr_lines_with_mode(&boxes, self.line_join_mode))
    }
}
