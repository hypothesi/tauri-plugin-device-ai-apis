/**
 * TypeScript type definitions for the device AI plugin.
 * @module types
 */

// =============================================================================
// Capability Types
// =============================================================================

/**
 * Status of a specific AI feature on the current platform.
 */
export interface FeatureStatus {
   /** Whether the feature is available on this platform. */
   available: boolean;
   /** Whether processing happens on-device (vs cloud). */
   onDevice: boolean;
   /** Whether the feature requires explicit permission from the user. */
   requiresPermission: boolean;
   /** List of supported language codes, if applicable. */
   supportedLanguages?: string[];
}

/**
 * Represents the available AI capabilities on the current platform.
 */
export interface Capabilities {
   /** Speech-to-text recognition capability. */
   speechRecognition: FeatureStatus;
   /** Text-to-speech synthesis capability. */
   speechSynthesis: FeatureStatus;
   /** Text recognition (OCR) in images. */
   textRecognition: FeatureStatus;
   /** Barcode and QR code detection. */
   barcodeDetection: FeatureStatus;
   /** Face detection in images. */
   faceDetection: FeatureStatus;
   /** Image classification/labeling. */
   imageClassification: FeatureStatus;
   /** Language identification of text. */
   languageIdentification: FeatureStatus;
   /** Text translation between languages. */
   translation: FeatureStatus;
   /** On-device language model for text generation. */
   languageModel: FeatureStatus;
}

// =============================================================================
// Speech Types
// =============================================================================

/**
 * Options for speech recognition.
 */
export interface RecognitionOptions {
   /** BCP-47 language code (e.g., "en-US", "fr-FR"). */
   language?: string;
   /**
    * Hint to keep recognizing after the first result. Honored by the browser fallback and
    * as a hint on some native backends. A backend may ignore it. On macOS and iOS a
    * continuous live session ends when an utterance hears no speech, and in any case 30 s
    * after it started.
    */
   continuous?: boolean;
   /**
    * Hint to report interim (partial) results. Honored by the browser fallback and as a
    * hint on some native backends. A backend may ignore it.
    */
   interimResults?: boolean;
   /**
    * Where to read audio from. Implemented on macOS only. Other platforms reject it with a
    * `FEATURE_NOT_AVAILABLE` error.
    */
   audioSource?: AudioSource;
}

/**
 * Source of audio for speech recognition: the microphone, base64-encoded audio file data,
 * raw audio bytes, or the path of an audio file.
 */
export type AudioSource =
   | "microphone"
   | { base64: string }
   | { bytes: number[] }
   | { filePath: string };

/**
 * An alternative transcription result.
 */
export interface RecognitionAlternative {
   /** The alternative text. */
   text: string;
   /** Confidence score from 0.0 to 1.0. Absent when the recognizer reports no score. */
   confidence?: number;
}

/**
 * Event emitted during streaming speech recognition.
 */
export interface SpeechTranscriptEvent {
   /** Session identifier. */
   sessionId: string;
   /** The recognized text so far. */
   text: string;
   /** Confidence score from 0.0 to 1.0. Absent when the recognizer reports no score. */
   confidence?: number;
   /** Whether this is a final result or an interim partial transcript. */
   isFinal: boolean;
   /** Alternative transcriptions with their confidence scores. */
   alternatives?: RecognitionAlternative[];
   /**
    * Whether this is the session's last event. It is `true` on exactly one event, sent when
    * the session ends for any reason (no speech, silence, the time limit, an error, or
    * `stopRecognition`), and no event for the session follows it. `isFinal` alone does not
    * mean the session ended: a continuous session sends a final transcript per utterance.
    * When no transcript is left to send, the event has empty `text` and `isFinal: true`. Call
    * `stopRecognition` to collect the session's result or error.
    */
   sessionEnded: boolean;
}

export type SpeechTranscriptListener = (event: SpeechTranscriptEvent) => void;

/**
 * Result of speech recognition.
 */
export interface RecognitionResult {
   /** The recognized text. */
   text: string;
   /** Confidence score from 0.0 to 1.0. Absent when the recognizer reports no score. */
   confidence?: number;
   /** Whether this is a final result or interim. */
   isFinal: boolean;
   /** Alternative transcriptions with their confidence scores. */
   alternatives: RecognitionAlternative[];
}

/**
 * Quality level of a voice.
 */
export type VoiceQuality = "default" | "enhanced" | "premium";

/**
 * Gender of a voice.
 */
export type VoiceGender = "male" | "female" | "neutral";

/**
 * Information about an available voice.
 */
export interface Voice {
   /** Unique identifier for the voice. */
   id: string;
   /** Human-readable name of the voice. */
   name: string;
   /** BCP-47 language code. */
   language: string;
   /** Whether this is the default voice for its language. */
   isDefault: boolean;
   /** Voice quality level. */
   quality?: VoiceQuality;
   /** Voice gender, if known. */
   gender?: VoiceGender;
}

/**
 * Options for text-to-speech synthesis.
 */
export interface SynthesisOptions {
   /** Voice identifier to use. */
   voice?: string;
   /** Speech rate multiplier (1.0 is normal speed). */
   rate?: number;
   /** Voice pitch multiplier (1.0 is normal pitch). */
   pitch?: number;
   /** Volume from 0.0 to 1.0. */
   volume?: number;
}

// =============================================================================
// Vision Types
// =============================================================================

/**
 * Source of an image for processing.
 * Can be base64-encoded data, raw bytes, or a file path.
 */
export type ImageSource = { base64: string } | { bytes: number[] } | { filePath: string };

/**
 * Bounding box for detected elements.
 * All values are normalized to 0.0-1.0, relative to the whole image, with the origin at
 * the top-left corner.
 */
export interface BoundingBox {
   /** X coordinate of the top-left corner (0.0 to 1.0). */
   x: number;
   /** Y coordinate of the top-left corner (0.0 to 1.0). */
   y: number;
   /** Width as a fraction of image width (0.0 to 1.0). */
   width: number;
   /** Height as a fraction of image height (0.0 to 1.0). */
   height: number;
}

/**
 * Level of recognition accuracy vs speed.
 */
export type RecognitionLevel = "fast" | "accurate";

/**
 * Script model for Android OCR via ML Kit.
 *
 * Each value corresponds to a separate ML Kit dependency that the host app
 * must declare in its `build.gradle.kts`. Latin is always available.
 */
export type OcrScript = "latin" | "japanese" | "chinese" | "korean" | "devanagari";

/**
 * Options for OCR/text recognition.
 */
export interface OcrOptions {
   /**
    * Languages to prioritize for recognition (BCP-47 tags).
    *
    * Used on iOS, macOS, and Windows. On Android, use `script` instead.
    */
   languages?: string[];
   /** Recognition level (fast vs accurate). */
   recognitionLevel?: RecognitionLevel;
   /**
    * Script model for Android OCR.
    *
    * Ignored on iOS/macOS/Windows (use `languages` there).
    */
   script?: OcrScript;
}

/**
 * A line of text within a text block.
 */
export interface TextLine {
   /** The text content of this line. */
   text: string;
   /** Bounding box of the text line. */
   boundingBox: BoundingBox;
}

/**
 * A block of text recognized in an image.
 */
export interface TextBlock {
   /** The text content of this block. */
   text: string;
   /** Bounding box of the text block. */
   boundingBox: BoundingBox;
   /** Individual lines within this block. */
   lines: TextLine[];
   /** Confidence score from 0.0 to 1.0. */
   confidence?: number;
}

/**
 * Result of text recognition (OCR).
 */
export interface TextRecognitionResult {
   /** Complete text found in the image. */
   text: string;
   /** Text blocks found in the image. */
   blocks: TextBlock[];
}

/**
 * Supported barcode formats.
 *
 * `"unknown"` is reported when the platform detects a symbology that this API has no
 * name for. Do not pass it in {@link BarcodeOptions.formats}.
 */
export type BarcodeFormat =
   | "qr_code"
   | "ean_13"
   | "ean_8"
   | "code_128"
   | "code_39"
   | "code_93"
   | "codabar"
   | "itf"
   | "upc_a"
   | "upc_e"
   | "pdf417"
   | "aztec"
   | "data_matrix"
   | "unknown";

/**
 * Options for barcode detection.
 */
export interface BarcodeOptions {
   /** Barcode formats to detect. If empty, all formats are detected. */
   formats?: BarcodeFormat[];
}

/**
 * A detected barcode.
 */
export interface Barcode {
   /** The barcode format. */
   format: BarcodeFormat;
   /** The decoded value. */
   rawValue: string;
   /** Bounding box of the barcode. */
   boundingBox: BoundingBox;
}

/**
 * Options for face detection.
 */
export interface FaceOptions {
   /** Whether to detect facial landmarks. */
   detectLandmarks?: boolean;
   /** Whether to classify attributes (e.g., smiling, eyes open). */
   classifyAttributes?: boolean;
}

/**
 * A 2D point with normalized coordinates, relative to the whole image, with the origin at
 * the top-left corner.
 */
export interface Point {
   /** X coordinate (0.0 to 1.0). */
   x: number;
   /** Y coordinate (0.0 to 1.0). */
   y: number;
}

/**
 * Facial landmark positions.
 */
export interface FaceLandmarks {
   /** Left eye position. */
   leftEye?: Point;
   /** Right eye position. */
   rightEye?: Point;
   /** Nose position. */
   nose?: Point;
   /** Left mouth corner. */
   mouthLeft?: Point;
   /** Right mouth corner. */
   mouthRight?: Point;
}

/**
 * Face attributes/classifications.
 */
export interface FaceAttributes {
   /** Probability that the face is smiling (0.0 to 1.0). */
   smilingProbability?: number;
   /** Probability that the left eye is open (0.0 to 1.0). */
   leftEyeOpenProbability?: number;
   /** Probability that the right eye is open (0.0 to 1.0). */
   rightEyeOpenProbability?: number;
}

/**
 * A detected face.
 */
export interface Face {
   /** Bounding box of the face. */
   boundingBox: BoundingBox;
   /** Facial landmarks, if requested. */
   landmarks?: FaceLandmarks;
   /** Face attributes, if classification was requested. */
   attributes?: FaceAttributes;
   /** Roll angle in degrees (rotation around the axis pointing out of the image). */
   rollAngle?: number;
   /** Yaw angle in degrees (rotation around the vertical axis). */
   yawAngle?: number;
}

/**
 * Options for image classification.
 */
export interface ClassificationOptions {
   /** Maximum number of classifications to return. */
   maxResults?: number;
   /** Minimum confidence threshold (0.0 to 1.0). */
   minConfidence?: number;
}

/**
 * A classification/label for an image.
 */
export interface Classification {
   /** The label/category identifier. */
   identifier: string;
   /** Confidence score from 0.0 to 1.0. */
   confidence: number;
}

// =============================================================================
// Text Processing Types
// =============================================================================

/**
 * An alternative language identification result.
 */
export interface LanguageAlternative {
   /** Language code. */
   language: string;
   /** Confidence score from 0.0 to 1.0. */
   confidence: number;
}

/**
 * Result of language identification.
 */
export interface LanguageIdentification {
   /** The most likely language code. */
   language: string;
   /** Confidence score from 0.0 to 1.0. */
   confidence: number;
   /** Alternative language guesses. */
   alternatives: LanguageAlternative[];
}

/**
 * Status of on-device translation availability for a language pair.
 */
export type TranslationStatus = "installed" | "supported" | "unsupported";

/**
 * Information about on-device translation availability between two languages.
 */
export interface TranslationAvailability {
   /** Availability status for this language pair. */
   status: TranslationStatus;
   /** Source language code. */
   sourceLanguage: string;
   /** Target language code. */
   targetLanguage: string;
}

/**
 * Result of text translation.
 */
export interface Translation {
   /** The translated text. */
   translatedText: string;
   /** Source language code. */
   sourceLanguage: string;
   /** Target language code. */
   targetLanguage: string;
}

// =============================================================================
// LLM Types
// =============================================================================

/**
 * Whether an on-device language model is available.
 */
export interface LlmAvailability {
   /** Whether a language model is available. */
   available: boolean;
   /** Reason the model is unavailable, if applicable. */
   reason?: string;
}

/**
 * Capabilities of the on-device language model.
 */
export interface LlmModelCapabilities {
   /** Whether streaming generation is supported. */
   streaming: boolean;
   /** Whether system prompts are supported. */
   systemPrompts: boolean;
   /** Whether temperature control is supported. */
   temperatureControl: boolean;
   /** Whether max tokens control is supported. */
   maxTokensControl: boolean;
   /** Whether seed-based reproducibility is supported. */
   seedSupport: boolean;
   /** Whether top-p sampling is supported. */
   topPSupport: boolean;
   /** Whether top-k sampling is supported. */
   topKSupport: boolean;
   /** Whether text summarization is supported. */
   summarize: boolean;
   /** Whether text rewriting is supported. */
   rewrite: boolean;
   /** Whether schema-constrained structured output is supported. */
   structuredOutput: boolean;
   /** Whether perception and system tool calling is supported. */
   toolCalling: boolean;
}

/**
 * Information about an available model target architecture or tier.
 */
export interface LlmModelTargetInfo {
   /** Target identifier (e.g. "system", "content-tagging"). */
   id: string;
   /** Human-readable model name. */
   name: string;
   /** Maximum context window in tokens (e.g. 4096 or 32768). */
   contextWindow: number;
   /** Whether processing runs entirely on-device. */
   onDevice: boolean;
}

/**
 * Information about the on-device language model.
 */
export interface LlmModelInfo {
   /** Unique model identifier. */
   id: string;
   /** Human-readable model name. */
   name: string;
   /** Model provider identifier. */
   provider: string;
   /** Maximum context window in tokens. */
   contextWindow: number;
   /** Whether the model runs entirely on-device. */
   onDevice: boolean;
   /** Model capabilities. */
   capabilities: LlmModelCapabilities;
   /** Available model targets or scaling tiers supported by this provider. */
   availableTargets?: LlmModelTargetInfo[];
}

/**
 * Mode for tool calling during language model generation.
 */
export type ToolCallingMode = "auto" | "required" | "none";

/**
 * A built-in tool the language model can call.
 *
 * `"ocr"` and `"barcode"` read the images passed in {@link LlmGenerateOptions.images}, so they
 * are only offered to the model when images are given. Any other type, or a type listed
 * twice, is rejected with an `INVALID_ARGUMENTS` error.
 */
export interface LlmTool {
   /** Built-in tool type. */
   type:
      | "ocr"
      | "barcode"
      | "identify_language"
      | "current_datetime"
      | "read_clipboard"
      | "device_info";
   /** Optional tool name. */
   name?: string;
   /** Optional description shown to the model in place of the default one. */
   description?: string;
}

/**
 * A tool call executed or initiated by the language model.
 */
export interface LlmToolCall {
   /** Unique identifier for this tool call. */
   id: string;
   /** Name of the tool called. */
   name: string;
   /** Arguments provided to the tool. */
   arguments: Record<string, unknown>;
}

/**
 * Use case specialization for the language model (e.g. Apple FoundationModels).
 */
export type LlmUseCase = "general" | "contentTagging";

/**
 * Options for text generation.
 */
export interface LlmGenerateOptions {
   /** The prompt to generate from. */
   prompt: string;
   /**
    * Images for the built-in `ocr` and `barcode` tools. The model does not see them as
    * prompt input.
    */
   images?: ImageSource[];
   /** Optional JSON schema (object or string) constraining structured output. */
   responseSchema?: Record<string, unknown> | string;
   /**
    * Optional model target: "system" (the default) or "content-tagging". Any other value is
    * rejected with an `INVALID_ARGUMENTS` error.
    */
   modelTarget?: "system" | "content-tagging";
   /** Optional model use case specialization (e.g. "general", "contentTagging"). */
   useCase?: LlmUseCase;
   /** Optional tools available to the model. */
   tools?: LlmTool[];
   /** Tool calling mode (auto, required, none). */
   toolChoice?: ToolCallingMode;
   /** Maximum number of tool calls allowed. */
   maxToolCalls?: number;
   /** Optional system prompt to guide the model's behavior. */
   systemPrompt?: string;
   /** Sampling temperature (0.0 to 2.0). */
   temperature?: number;
   /** Maximum number of tokens to generate. */
   maxTokens?: number;
   /** Top-p (nucleus) sampling parameter. */
   topP?: number;
   /** Top-k sampling parameter. */
   topK?: number;
   /** Random seed for reproducible generation. */
   seed?: number;
}

/**
 * Reason a generation finished.
 */
export type LlmFinishReason = "stop" | "length" | "safety" | "error";

/**
 * Token usage statistics.
 */
export interface LlmUsage {
   /** Number of tokens in the prompt. */
   promptTokens?: number;
   /** Number of tokens generated. */
   completionTokens?: number;
   /** Total tokens used. */
   totalTokens?: number;
}

/**
 * Result of a text generation request.
 */
export interface LlmGenerateResult {
   /** The generated text content. */
   content: string;
   /** The model that generated the response. */
   model: string;
   /** Reason the generation finished. */
   finishReason: LlmFinishReason;
   /** Tool calls performed during generation, if any. */
   toolCalls?: LlmToolCall[];
   /** Token usage statistics, if available. */
   usage?: LlmUsage;
}

/**
 * A streaming event from text generation.
 */
export type LlmStreamEvent =
   | { type: "delta"; content: string }
   | { type: "toolCall"; toolCall: LlmToolCall }
   | { type: "done"; content: string; finishReason: LlmFinishReason; usage?: LlmUsage }
   | { type: "error"; message: string };

/**
 * Options for creating a multi-turn session.
 */
export interface LlmSessionOptions {
   /**
    * Optional model target: "system" (the default) or "content-tagging". Any other value is
    * rejected with an `INVALID_ARGUMENTS` error.
    */
   modelTarget?: "system" | "content-tagging";
   /** Optional model use case specialization (e.g. "general", "contentTagging"). */
   useCase?: LlmUseCase;
   /** Optional tools available for this session. */
   tools?: LlmTool[];
   /** Tool calling mode (auto, required, none). */
   toolChoice?: ToolCallingMode;
   /** Maximum number of tool calls allowed. */
   maxToolCalls?: number;
   /** Optional system prompt for the session. */
   systemPrompt?: string;
   /** Default temperature for the session. */
   temperature?: number;
   /** Default max tokens for the session. */
   maxTokens?: number;
}

/**
 * Options for text summarization.
 */
export interface LlmSummarizeOptions {
   /** The text to summarize. */
   text: string;
}

/**
 * Result of text summarization.
 */
export interface LlmSummarizeResult {
   /** The summarized text. */
   summary: string;
   /** The model that generated the summary. */
   model: string;
}

/**
 * Tone for text rewriting.
 */
export type LlmRewriteTone = "casual" | "formal" | "professional";

/**
 * Options for text rewriting.
 */
export interface LlmRewriteOptions {
   /** The text to rewrite. */
   text: string;
   /** The desired tone for the rewritten text. */
   tone?: LlmRewriteTone;
}

/**
 * Result of text rewriting.
 */
export interface LlmRewriteResult {
   /** The rewritten text. */
   rewrittenText: string;
   /** The model that generated the rewrite. */
   model: string;
}
