//! Text recognition with Windows.Media.Ocr.

use crate::models::*;
use crate::Error;

use windows::{
    core::HSTRING,
    Globalization::Language,
    Graphics::Imaging::{BitmapDecoder, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
};

/// Recognize text in an image using Windows.Media.Ocr
pub fn vision_recognize_text(
    image: ImageSource,
    options: OcrOptions,
) -> crate::Result<TextRecognitionResult> {
    let engine = create_ocr_engine(options.languages.first().map(String::as_str))?;

    let bitmap = load_software_bitmap(image)?;
    let image_width = bitmap
        .PixelWidth()
        .map_err(|e| ocr_error(format!("Failed to read image width: {e}")))?
        as f32;
    let image_height = bitmap
        .PixelHeight()
        .map_err(|e| ocr_error(format!("Failed to read image height: {e}")))?
        as f32;

    let recognize_op = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| ocr_error(format!("Failed to start OCR: {e}")))?;

    let result = recognize_op
        .join()
        .map_err(|e| ocr_error(format!("OCR failed: {e}")))?;

    let full_text = result.Text().map(|s| s.to_string()).unwrap_or_default();

    let mut blocks = Vec::new();
    if let Ok(lines) = result.Lines() {
        for i in 0..lines.Size().unwrap_or(0) {
            if let Ok(line) = lines.GetAt(i) {
                let line_text = line.Text().map(|s| s.to_string()).unwrap_or_default();

                let mut word_boxes = Vec::new();
                if let Ok(words) = line.Words() {
                    for j in 0..words.Size().unwrap_or(0) {
                        if let Ok(word) = words.GetAt(j) {
                            if let Ok(rect) = word.BoundingRect() {
                                word_boxes.push(BoundingBox {
                                    x: rect.X / image_width,
                                    y: rect.Y / image_height,
                                    width: rect.Width / image_width,
                                    height: rect.Height / image_height,
                                });
                            }
                        }
                    }
                }

                let bounding_box = union_bounding_box(&word_boxes);

                blocks.push(TextBlock {
                    text: line_text.clone(),
                    bounding_box,
                    lines: vec![TextLine {
                        text: line_text,
                        bounding_box,
                    }],
                    confidence: None,
                });
            }
        }
    }

    Ok(TextRecognitionResult {
        text: full_text,
        blocks,
    })
}

fn ocr_error(message: String) -> Error {
    Error::ImageProcessingFailed { message }
}

fn create_ocr_engine(language_tag: Option<&str>) -> crate::Result<OcrEngine> {
    let language_engine = match language_tag {
        Some(tag) => {
            let language = Language::CreateLanguage(&HSTRING::from(tag))
                .map_err(|e| ocr_error(format!("Failed to create language: {e}")))?;

            if OcrEngine::IsLanguageSupported(&language).unwrap_or(false) {
                Some(
                    OcrEngine::TryCreateFromLanguage(&language)
                        .map_err(|e| ocr_error(format!("Failed to create OCR engine: {e}")))?,
                )
            } else {
                None
            }
        }
        None => None,
    };

    match language_engine {
        Some(engine) => Ok(engine),
        None => OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|e| ocr_error(format!("Failed to create OCR engine: {e}"))),
    }
}

/// Smallest box containing every rectangle. Right-to-left lines list their words from the
/// right edge, so the first and last word do not bound the line.
fn union_bounding_box(boxes: &[BoundingBox]) -> BoundingBox {
    let Some(first) = boxes.first() else {
        return BoundingBox {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    };

    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (first.x + first.width, first.y + first.height);

    for b in &boxes[1..] {
        left = left.min(b.x);
        top = top.min(b.y);
        right = right.max(b.x + b.width);
        bottom = bottom.max(b.y + b.height);
    }

    BoundingBox {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

/// Accepts `data:<mime>;base64,<payload>` as well as a bare payload, like the macOS backend.
fn strip_data_uri_prefix(data: &str) -> &str {
    data.rsplit_once(',').map_or(data, |(_, payload)| payload)
}

/// Load an image source into a SoftwareBitmap for Windows APIs
fn load_software_bitmap(image: ImageSource) -> crate::Result<SoftwareBitmap> {
    use base64::Engine;

    let bytes = match image {
        ImageSource::Base64(b64) => base64::engine::general_purpose::STANDARD
            .decode(strip_data_uri_prefix(&b64))
            .map_err(|e| Error::ImageProcessingFailed {
                message: format!("Invalid base64 image data: {}", e),
            })?,
        ImageSource::FilePath(path) => {
            std::fs::read(&path).map_err(|e| Error::ImageProcessingFailed {
                message: format!("Failed to read image file: {}", e),
            })?
        }
        ImageSource::Bytes(bytes) => bytes,
    };

    // Create an InMemoryRandomAccessStream and write the bytes
    let stream = InMemoryRandomAccessStream::new().map_err(|e| Error::ImageProcessingFailed {
        message: format!("Failed to create stream: {}", e),
    })?;

    let writer =
        DataWriter::CreateDataWriter(&stream).map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to create writer: {}", e),
        })?;

    writer
        .WriteBytes(&bytes)
        .map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to write bytes: {}", e),
        })?;

    let store_op = writer
        .StoreAsync()
        .map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to store: {}", e),
        })?;

    store_op.join().map_err(|e| Error::ImageProcessingFailed {
        message: format!("Failed to store data: {e}"),
    })?;

    // Seek to beginning
    stream.Seek(0).map_err(|e| Error::ImageProcessingFailed {
        message: format!("Failed to seek: {}", e),
    })?;

    // Create BitmapDecoder
    let decoder_op =
        BitmapDecoder::CreateAsync(&stream).map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to create decoder: {}", e),
        })?;

    let decoder = decoder_op
        .join()
        .map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to decode image: {}", e),
        })?;

    // Get SoftwareBitmap
    let bitmap_op = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| Error::ImageProcessingFailed {
            message: format!("Failed to get bitmap: {}", e),
        })?;

    let bitmap = bitmap_op.join().map_err(|e| Error::ImageProcessingFailed {
        message: format!("Failed to get bitmap: {}", e),
    })?;

    Ok(bitmap)
}

pub fn text_recognition_status() -> FeatureStatus {
    let ocr_languages: Vec<String> = OcrEngine::AvailableRecognizerLanguages()
        .map(|langs| {
            let mut result = Vec::new();
            for i in 0..langs.Size().unwrap_or(0) {
                if let Ok(lang) = langs.GetAt(i) {
                    if let Ok(tag) = lang.LanguageTag() {
                        result.push(tag.to_string());
                    }
                }
            }
            result
        })
        .unwrap_or_default();

    FeatureStatus {
        available: OcrEngine::TryCreateFromUserProfileLanguages().is_ok(),
        on_device: true,
        requires_permission: false,
        supported_languages: Some(ocr_languages),
    }
}
