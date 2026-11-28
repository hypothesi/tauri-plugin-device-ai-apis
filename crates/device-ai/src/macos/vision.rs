//! Text recognition, barcodes, faces and classification with Vision and Core Image.

use super::decode_base64;
use crate::models::{
    Barcode, BarcodeFormat, BarcodeOptions, BoundingBox, Classification, ClassificationOptions,
    Face, FaceAttributes, FaceLandmarks, FaceOptions, FeatureStatus, ImageSource, OcrOptions,
    Point, RecognitionLevel, TextBlock, TextLine, TextRecognitionResult,
};
use crate::{Error, Result};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, AnyThread};
use objc2_core_image::{
    CIDetector, CIDetectorAccuracy, CIDetectorAccuracyHigh, CIDetectorEyeBlink, CIDetectorSmile,
    CIDetectorTypeFace, CIFaceFeature, CIImage,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSNumber, NSPoint, NSRect, NSString};
use objc2_vision::{
    VNBarcodeObservation, VNClassificationObservation, VNClassifyImageRequest,
    VNDetectBarcodesRequest, VNDetectFaceLandmarksRequest, VNDetectFaceRectanglesRequest,
    VNFaceLandmarkRegion2D, VNFaceLandmarks2D, VNFaceObservation, VNFaceObservationAccepting,
    VNImageRequestHandler, VNRecognizeTextRequest, VNRecognizedTextObservation, VNRequest,
    VNRequestTextRecognitionLevel,
};

/// EXIF orientation of an image stored upright.
const ORIENTATION_UP: u32 = 1;

/// Minimum overlap (intersection over union) for a Core Image face to count as the face
/// that Vision found.
const MIN_FACE_MATCH_OVERLAP: f64 = 0.1;

const DEFAULT_MAX_CLASSIFICATIONS: u32 = 10;
const DEFAULT_MIN_CLASSIFICATION_CONFIDENCE: f32 = 0.1;

/// An encoded image and the EXIF orientation it is displayed with.
struct LoadedImage {
    data: Retained<NSData>,
    image: Retained<CIImage>,
    orientation: u32,
}

fn load_image(source: ImageSource) -> Result<LoadedImage> {
    let bytes = match source {
        ImageSource::Base64(data) => decode_base64(&data).ok_or(Error::InvalidImageData)?,
        ImageSource::Bytes(bytes) => bytes,
        ImageSource::FilePath(path) => std::fs::read(path)?,
    };
    let data = NSData::with_bytes(&bytes);
    let image = unsafe { CIImage::imageWithData(&data) }.ok_or(Error::InvalidImageData)?;
    let orientation = exif_orientation(&image);

    Ok(LoadedImage {
        data,
        image,
        orientation,
    })
}

fn exif_orientation(image: &CIImage) -> u32 {
    // The value of `kCGImagePropertyOrientation`, from ImageIO.
    let key = NSString::from_str("Orientation");
    unsafe { image.properties() }
        .objectForKey(&key)
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .map(|value| value.unsignedIntValue())
        .filter(|orientation| (1..=8).contains(orientation))
        .unwrap_or(ORIENTATION_UP)
}

/// Runs `request` on the upright image: given the EXIF orientation, Vision reports every
/// coordinate relative to the image as it is displayed.
fn perform(image: &LoadedImage, request: &VNRequest, what: &str) -> Result<()> {
    perform_with(&request_handler(image), request, what)
}

fn request_handler(image: &LoadedImage) -> Retained<VNImageRequestHandler> {
    let options = NSDictionary::<NSString, AnyObject>::new();
    // `orientation` is a `CGImagePropertyOrientation` (a `uint32_t`) from objc2-image-io,
    // which this crate does not depend on directly.
    unsafe {
        msg_send![
            VNImageRequestHandler::alloc(),
            initWithData: &*image.data,
            orientation: image.orientation,
            options: &*options
        ]
    }
}

fn perform_with(handler: &VNImageRequestHandler, request: &VNRequest, what: &str) -> Result<()> {
    handler
        .performRequests_error(&NSArray::from_slice(&[request]))
        .map_err(|error| Error::ImageProcessingFailed {
            message: format!("{what} failed: {}", error.localizedDescription()),
        })
}

/// The results of a performed request, as `T`.
fn observations<T: objc2::DowncastTarget>(request: &VNRequest) -> Vec<Retained<T>> {
    unsafe { request.results() }
        .map(|results| {
            results
                .iter()
                .filter_map(|observation| observation.downcast::<T>().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Converts a Vision rectangle (normalized, bottom-left origin) to the API's normalized
/// top-left origin.
fn top_left_box(rect: NSRect) -> BoundingBox {
    BoundingBox {
        x: rect.origin.x as f32,
        y: (1.0 - rect.origin.y - rect.size.height) as f32,
        width: rect.size.width as f32,
        height: rect.size.height as f32,
    }
}

fn top_left_point(point: NSPoint) -> Point {
    Point {
        x: point.x as f32,
        y: (1.0 - point.y) as f32,
    }
}

fn degrees(radians: &NSNumber) -> f32 {
    radians.floatValue().to_degrees()
}

// MARK: Text recognition

/// Recognize text in an image using VNRecognizeTextRequest. Each block is one line.
pub fn vision_recognize_text(
    image: ImageSource,
    options: OcrOptions,
) -> Result<TextRecognitionResult> {
    let image = load_image(image)?;
    let request = VNRecognizeTextRequest::new();

    request.setRecognitionLevel(match options.recognition_level {
        Some(RecognitionLevel::Fast) => VNRequestTextRecognitionLevel::Fast,
        Some(RecognitionLevel::Accurate) | None => VNRequestTextRecognitionLevel::Accurate,
    });
    if !options.languages.is_empty() {
        let languages: Vec<Retained<NSString>> = options
            .languages
            .iter()
            .map(|language| NSString::from_str(language))
            .collect();
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&languages));
    }

    perform(&image, &request, "Text recognition")?;

    let blocks: Vec<TextBlock> = observations::<VNRecognizedTextObservation>(&request)
        .iter()
        .filter_map(|observation| {
            let candidate = observation.topCandidates(1).firstObject()?;
            let text = candidate.string().to_string();
            let bounding_box = top_left_box(unsafe { observation.boundingBox() });

            Some(TextBlock {
                text: text.clone(),
                bounding_box,
                lines: vec![TextLine { text, bounding_box }],
                confidence: Some(candidate.confidence()),
            })
        })
        .collect();

    Ok(TextRecognitionResult {
        text: blocks
            .iter()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        blocks,
    })
}

/// Languages that text recognition supports at the accurate level.
pub fn text_recognition_status() -> FeatureStatus {
    let request = VNRecognizeTextRequest::new();
    let languages = unsafe { request.supportedRecognitionLanguagesAndReturnError() }
        .map(|languages| {
            languages
                .iter()
                .map(|language| language.to_string())
                .collect()
        })
        .unwrap_or_default();

    FeatureStatus::available_on_device(false).with_languages(languages)
}

// MARK: Barcodes

/// Vision symbology names and the format each one is reported as. Variants of a format
/// (micro, checksum and full-ASCII forms) are reported as that format, like iOS.
const BARCODE_SYMBOLOGIES: &[(&str, BarcodeFormat)] = &[
    ("VNBarcodeSymbologyAztec", BarcodeFormat::Aztec),
    ("VNBarcodeSymbologyCodabar", BarcodeFormat::Codabar),
    ("VNBarcodeSymbologyCode39", BarcodeFormat::Code39),
    ("VNBarcodeSymbologyCode39Checksum", BarcodeFormat::Code39),
    ("VNBarcodeSymbologyCode39FullASCII", BarcodeFormat::Code39),
    (
        "VNBarcodeSymbologyCode39FullASCIIChecksum",
        BarcodeFormat::Code39,
    ),
    ("VNBarcodeSymbologyCode93", BarcodeFormat::Code93),
    ("VNBarcodeSymbologyCode93i", BarcodeFormat::Code93),
    ("VNBarcodeSymbologyCode128", BarcodeFormat::Code128),
    ("VNBarcodeSymbologyDataMatrix", BarcodeFormat::DataMatrix),
    ("VNBarcodeSymbologyEAN8", BarcodeFormat::Ean8),
    ("VNBarcodeSymbologyEAN13", BarcodeFormat::Ean13),
    ("VNBarcodeSymbologyI2of5", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyI2of5Checksum", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyITF14", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyPDF417", BarcodeFormat::Pdf417),
    ("VNBarcodeSymbologyMicroPDF417", BarcodeFormat::Pdf417),
    ("VNBarcodeSymbologyQR", BarcodeFormat::QrCode),
    ("VNBarcodeSymbologyMicroQR", BarcodeFormat::QrCode),
    ("VNBarcodeSymbologyUPCE", BarcodeFormat::UpcE),
];

/// The format and value for a Vision barcode. Vision reports UPC-A as EAN-13 with a
/// leading 0; such a code is by definition UPC-A, so it is reported as UPC-A with the
/// 12-digit value.
fn barcode_format_and_value(symbology: &str, payload: String) -> (BarcodeFormat, String) {
    let format = BARCODE_SYMBOLOGIES
        .iter()
        .find(|(name, _)| *name == symbology)
        .map_or(BarcodeFormat::Unknown, |(_, format)| *format);

    match payload.strip_prefix('0') {
        Some(upc) if format == BarcodeFormat::Ean13 && payload.len() == 13 => {
            (BarcodeFormat::UpcA, upc.to_string())
        }
        _ => (format, payload),
    }
}

/// The Vision symbologies that can produce `format`.
fn barcode_symbologies(format: BarcodeFormat) -> impl Iterator<Item = &'static str> {
    let produced_as = if format == BarcodeFormat::UpcA {
        BarcodeFormat::Ean13
    } else {
        format
    };
    BARCODE_SYMBOLOGIES
        .iter()
        .filter(move |(_, candidate)| *candidate == produced_as)
        .map(|(name, _)| *name)
}

/// Detect barcodes in an image using VNDetectBarcodesRequest.
pub fn vision_detect_barcodes(image: ImageSource, options: BarcodeOptions) -> Result<Vec<Barcode>> {
    let image = load_image(image)?;
    let request = unsafe { VNDetectBarcodesRequest::new() };

    if !options.formats.is_empty() {
        // Setting a symbology this OS does not support makes the request fail.
        let supported: Vec<String> = unsafe { request.supportedSymbologiesAndReturnError() }
            .map(|symbologies| symbologies.iter().map(|name| name.to_string()).collect())
            .unwrap_or_default();
        let symbologies: Vec<Retained<NSString>> = options
            .formats
            .iter()
            .flat_map(|format| barcode_symbologies(*format))
            .filter(|name| supported.iter().any(|supported| supported == name))
            .map(NSString::from_str)
            .collect();

        if !symbologies.is_empty() {
            unsafe { request.setSymbologies(&NSArray::from_retained_slice(&symbologies)) };
        }
    }

    perform(&image, &request, "Barcode detection")?;

    Ok(observations::<VNBarcodeObservation>(&request)
        .iter()
        .filter_map(|observation| {
            let symbology = unsafe { observation.symbology() }.to_string();
            let payload = unsafe { observation.payloadStringValue() }
                .map(|payload| payload.to_string())
                .unwrap_or_default();
            let (format, raw_value) = barcode_format_and_value(&symbology, payload);

            (options.formats.is_empty() || options.formats.contains(&format)).then(|| Barcode {
                format,
                raw_value,
                bounding_box: top_left_box(unsafe { observation.boundingBox() }),
            })
        })
        .collect())
}

// MARK: Faces

/// Detect faces with Vision. Smile and eye state come from Core Image, because Vision has
/// no classifier for them, and are matched to Vision's faces by overlap.
pub fn vision_detect_faces(image: ImageSource, options: FaceOptions) -> Result<Vec<Face>> {
    let image = load_image(image)?;
    let handler = request_handler(&image);
    let rectangles = unsafe { VNDetectFaceRectanglesRequest::new() };
    perform_with(&handler, &rectangles, "Face detection")?;

    let mut faces = observations::<VNFaceObservation>(&rectangles);
    if options.detect_landmarks && !faces.is_empty() {
        // A landmarks request that finds the faces itself reports a roll and yaw of 0, so
        // it gets the faces, with their pose, from the rectangles request.
        let landmarks = unsafe { VNDetectFaceLandmarksRequest::new() };
        unsafe { landmarks.setInputFaceObservations(Some(&NSArray::from_retained_slice(&faces))) };
        perform_with(&handler, &landmarks, "Face landmark detection")?;
        faces = observations::<VNFaceObservation>(&landmarks);
    }
    let attribute_candidates = if options.classify_attributes && !faces.is_empty() {
        face_attributes(&image)
    } else {
        vec![]
    };

    Ok(faces
        .iter()
        .map(|observation| {
            let face_box = unsafe { observation.boundingBox() };

            Face {
                bounding_box: top_left_box(face_box),
                landmarks: options
                    .detect_landmarks
                    .then(|| unsafe { observation.landmarks() })
                    .flatten()
                    .map(|landmarks| face_landmarks(&landmarks, face_box)),
                attributes: options
                    .classify_attributes
                    .then(|| matching_attributes(face_box, &attribute_candidates))
                    .flatten(),
                roll_angle: unsafe { observation.roll() }.map(|roll| degrees(&roll)),
                yaw_angle: unsafe { observation.yaw() }.map(|yaw| degrees(&yaw)),
            }
        })
        .collect())
}

/// Landmark points converted from Vision's face-box space to the whole image (still
/// bottom-left origin).
fn image_points(
    region: Option<Retained<VNFaceLandmarkRegion2D>>,
    face_box: NSRect,
) -> Vec<NSPoint> {
    let Some(region) = region else {
        return vec![];
    };
    let count = unsafe { region.pointCount() };
    let points = unsafe { region.normalizedPoints() };
    if count == 0 || points.is_null() {
        return vec![];
    }

    unsafe { std::slice::from_raw_parts(points, count) }
        .iter()
        .map(|point| NSPoint {
            x: face_box.origin.x + point.x * face_box.size.width,
            y: face_box.origin.y + point.y * face_box.size.height,
        })
        .collect()
}

fn centroid(points: &[NSPoint]) -> Option<NSPoint> {
    if points.is_empty() {
        return None;
    }
    let count = points.len() as f64;
    let (x, y) = points.iter().fold((0.0, 0.0), |memo, point| {
        (memo.0 + point.x, memo.1 + point.y)
    });
    Some(NSPoint {
        x: x / count,
        y: y / count,
    })
}

fn face_landmarks(landmarks: &VNFaceLandmarks2D, face_box: NSRect) -> FaceLandmarks {
    let region_centre = |region| centroid(&image_points(region, face_box));
    let (left_eye, right_eye, nose, lips) = unsafe {
        (
            region_centre(landmarks.leftPupil()).or_else(|| region_centre(landmarks.leftEye())),
            region_centre(landmarks.rightPupil()).or_else(|| region_centre(landmarks.rightEye())),
            region_centre(landmarks.nose()),
            image_points(landmarks.outerLips(), face_box),
        )
    };
    let leftmost = lips.iter().min_by(|a, b| a.x.total_cmp(&b.x));
    let rightmost = lips.iter().max_by(|a, b| a.x.total_cmp(&b.x));

    FaceLandmarks {
        left_eye: left_eye.map(top_left_point),
        right_eye: right_eye.map(top_left_point),
        nose: nose.map(top_left_point),
        mouth_left: leftmost.copied().map(top_left_point),
        mouth_right: rightmost.copied().map(top_left_point),
    }
}

/// A face found by Core Image, with its bounds normalized like Vision's (bottom-left
/// origin, relative to the upright image).
struct FaceAttributeCandidate {
    bounds: NSRect,
    attributes: FaceAttributes,
}

/// Core Image reports yes/no flags, which are returned as probabilities of 0 or 1.
fn face_attributes(image: &LoadedImage) -> Vec<FaceAttributeCandidate> {
    unsafe {
        let upright = image
            .image
            .imageByApplyingOrientation(image.orientation as i32);
        let extent = upright.extent();
        if extent.size.width <= 0.0 || extent.size.height <= 0.0 {
            return vec![];
        }

        let accuracy: &AnyObject = CIDetectorAccuracyHigh;
        let detector_options =
            NSDictionary::<NSString, AnyObject>::from_slices(&[CIDetectorAccuracy], &[accuracy]);
        let Some(detector) = CIDetector::detectorOfType_context_options(
            CIDetectorTypeFace,
            None,
            Some(&detector_options),
        ) else {
            return vec![];
        };

        let enabled = NSNumber::numberWithBool(true);
        let feature_options = NSDictionary::<NSString, AnyObject>::from_slices(
            &[CIDetectorSmile, CIDetectorEyeBlink],
            &[&*enabled, &*enabled],
        );

        detector
            .featuresInImage_options(&upright, Some(&feature_options))
            .iter()
            .filter_map(|feature| feature.downcast::<CIFaceFeature>().ok())
            .map(|face| {
                let bounds = face.bounds();
                FaceAttributeCandidate {
                    bounds: NSRect::new(
                        NSPoint {
                            x: (bounds.origin.x - extent.origin.x) / extent.size.width,
                            y: (bounds.origin.y - extent.origin.y) / extent.size.height,
                        },
                        objc2_foundation::NSSize {
                            width: bounds.size.width / extent.size.width,
                            height: bounds.size.height / extent.size.height,
                        },
                    ),
                    attributes: FaceAttributes {
                        smiling_probability: Some(if face.hasSmile() { 1.0 } else { 0.0 }),
                        left_eye_open_probability: Some(if face.leftEyeClosed() {
                            0.0
                        } else {
                            1.0
                        }),
                        right_eye_open_probability: Some(if face.rightEyeClosed() {
                            0.0
                        } else {
                            1.0
                        }),
                    },
                }
            })
            .collect()
    }
}

/// Intersection over union of two rectangles.
fn overlap(a: NSRect, b: NSRect) -> f64 {
    let width =
        (a.origin.x + a.size.width).min(b.origin.x + b.size.width) - a.origin.x.max(b.origin.x);
    let height =
        (a.origin.y + a.size.height).min(b.origin.y + b.size.height) - a.origin.y.max(b.origin.y);
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }

    let intersection = width * height;
    let union = a.size.width * a.size.height + b.size.width * b.size.height - intersection;
    if union > 0.0 {
        intersection / union
    } else {
        0.0
    }
}

fn matching_attributes(
    face_box: NSRect,
    candidates: &[FaceAttributeCandidate],
) -> Option<FaceAttributes> {
    candidates
        .iter()
        .map(|candidate| (overlap(candidate.bounds, face_box), candidate))
        .filter(|(score, _)| *score >= MIN_FACE_MATCH_OVERLAP)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, candidate)| candidate.attributes.clone())
}

// MARK: Classification

/// Classify an image using VNClassifyImageRequest. Returns the most confident labels
/// first.
pub fn vision_classify_image(
    image: ImageSource,
    options: ClassificationOptions,
) -> Result<Vec<Classification>> {
    let image = load_image(image)?;
    let request = unsafe { VNClassifyImageRequest::new() };

    perform(&image, &request, "Image classification")?;

    let min_confidence = options
        .min_confidence
        .unwrap_or(DEFAULT_MIN_CLASSIFICATION_CONFIDENCE);
    let max_results = options.max_results.unwrap_or(DEFAULT_MAX_CLASSIFICATIONS) as usize;
    let mut classifications: Vec<Classification> =
        observations::<VNClassificationObservation>(&request)
            .iter()
            .map(|observation| Classification {
                identifier: unsafe { observation.identifier() }.to_string(),
                confidence: unsafe { observation.confidence() },
            })
            .filter(|classification| classification.confidence >= min_confidence)
            .collect();

    classifications.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
    classifications.truncate(max_results);

    Ok(classifications)
}

#[cfg(test)]
mod vision_tests {
    use super::*;

    #[test]
    fn barcode_formats_follow_the_ios_mapping() {
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyEAN13", "0036000291452".to_string()),
            (BarcodeFormat::UpcA, "036000291452".to_string())
        );
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyEAN13", "4006381333931".to_string()),
            (BarcodeFormat::Ean13, "4006381333931".to_string())
        );
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyGS1DataBar", "0101234".to_string()).0,
            BarcodeFormat::Unknown
        );
    }
}
