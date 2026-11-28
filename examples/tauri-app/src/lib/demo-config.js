import AudioLines from "@lucide/svelte/icons/audio-lines";
import Cpu from "@lucide/svelte/icons/cpu";
import FlaskConical from "@lucide/svelte/icons/flask-conical";
import Languages from "@lucide/svelte/icons/languages";
import LayoutGrid from "@lucide/svelte/icons/layout-grid";
import Mic from "@lucide/svelte/icons/mic";
import ScanBarcode from "@lucide/svelte/icons/scan-barcode";
import ScanEye from "@lucide/svelte/icons/scan-eye";
import ScanFace from "@lucide/svelte/icons/scan-face";
import ScanText from "@lucide/svelte/icons/scan-text";
import ScrollText from "@lucide/svelte/icons/scroll-text";
import Sparkles from "@lucide/svelte/icons/sparkles";
import Tag from "@lucide/svelte/icons/tag";
import Volume2 from "@lucide/svelte/icons/volume-2";
import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";

/**
 * Every key of the plugin's `Capabilities` object, grouped by the tab that demonstrates it,
 * in the order of the navigation.
 */
export const features = Object.freeze([
   {
      key: "languageModel",
      label: "Language model",
      api: "llm.generate",
      tab: "llm",
      icon: Sparkles,
   },
   {
      key: "textRecognition",
      label: "Text recognition",
      api: "vision.recognizeText",
      tab: "vision",
      icon: ScanText,
   },
   {
      key: "barcodeDetection",
      label: "Barcode detection",
      api: "vision.detectBarcodes",
      tab: "vision",
      icon: ScanBarcode,
   },
   {
      key: "faceDetection",
      label: "Face detection",
      api: "vision.detectFaces",
      tab: "vision",
      icon: ScanFace,
   },
   {
      key: "imageClassification",
      label: "Image classification",
      api: "vision.classifyImage",
      tab: "vision",
      icon: Tag,
   },
   {
      key: "languageIdentification",
      label: "Language identification",
      api: "text.identifyLanguage",
      tab: "text",
      icon: Languages,
   },
   {
      key: "translation",
      label: "Translation",
      api: "text.translate",
      tab: "text",
      icon: ArrowLeftRight,
   },
   {
      key: "speechRecognition",
      label: "Speech recognition",
      api: "speech.recognize",
      tab: "speech",
      icon: Mic,
   },
   {
      key: "speechSynthesis",
      label: "Speech synthesis",
      api: "speech.synthesize",
      tab: "speech",
      icon: Volume2,
   },
]);

/** `area` selects the hue in styles/_tokens.scss. */
export const navItems = Object.freeze([
   { id: "capabilities", label: "Capabilities", icon: LayoutGrid, area: "neutral" },
   { id: "llm", label: "Language model", icon: Cpu, area: "llm" },
   { id: "vision", label: "Vision", icon: ScanEye, area: "vision" },
   { id: "text", label: "Text", icon: Languages, area: "text" },
   { id: "speech", label: "Speech", icon: AudioLines, area: "speech" },
   { id: "tests", label: "Tests", icon: FlaskConical, area: "neutral" },
   { id: "activity", label: "Activity", icon: ScrollText, area: "neutral" },
]);

/**
 * @param {string} tabID
 */
export function getNavItem(tabID) {
   return navItems.find((item) => {
      return item.id === tabID;
   });
}

/**
 * @param {string} tab
 * @returns {string[]}
 */
export function listFeatureKeys(tab) {
   return features
      .filter((feature) => {
         return feature.tab === tab;
      })
      .map((feature) => {
         return feature.key;
      });
}

export const recognitionLanguages = Object.freeze([
   { value: "en-US", label: "English (US)" },
   { value: "en-GB", label: "English (UK)" },
   { value: "es-ES", label: "Spanish" },
   { value: "fr-FR", label: "French" },
   { value: "de-DE", label: "German" },
   { value: "it-IT", label: "Italian" },
   { value: "ja-JP", label: "Japanese" },
   { value: "ko-KR", label: "Korean" },
   { value: "zh-CN", label: "Chinese (Simplified)" },
]);

export const translationLanguages = Object.freeze([
   { value: "en", label: "English" },
   { value: "es", label: "Spanish" },
   { value: "fr", label: "French" },
   { value: "de", label: "German" },
   { value: "it", label: "Italian" },
   { value: "pt", label: "Portuguese" },
   { value: "ja", label: "Japanese" },
   { value: "ko", label: "Korean" },
   { value: "zh", label: "Chinese" },
]);

export const sampleLanguageTexts = Object.freeze([
   { label: "English", value: "Hello, how are you today? It is a lovely morning." },
   {
      label: "French",
      value: "Bonjour, comment allez-vous ? Je suis très heureux de vous rencontrer.",
   },
   { label: "Spanish", value: "Hola, ¿cómo estás? Me alegro mucho de conocerte." },
   { label: "German", value: "Guten Tag, wie geht es Ihnen? Ich freue mich, Sie kennenzulernen." },
   { label: "Japanese", value: "こんにちは、お元気ですか？今日はとても良い天気ですね。" },
   { label: "Chinese", value: "你好，你今天好吗？很高兴认识你。" },
]);

export const sampleImages = Object.freeze([
   { file: "ocr_text.png", label: "Text", tool: "text" },
   { file: "barcode.png", label: "QR code", tool: "barcodes" },
   { file: "face_detection.jpg", label: "Portrait", tool: "faces" },
   { file: "classification.jpg", label: "Dog", tool: "classify" },
]);

export const rewriteTones = Object.freeze([
   { value: "casual", label: "Casual" },
   { value: "formal", label: "Formal" },
   { value: "professional", label: "Professional" },
]);

export const llmCapabilityLabels = Object.freeze([
   { key: "streaming", label: "Streaming" },
   { key: "systemPrompts", label: "System prompts" },
   { key: "temperatureControl", label: "Temperature" },
   { key: "maxTokensControl", label: "Token limit" },
   { key: "seedSupport", label: "Seed" },
   { key: "topPSupport", label: "Top-p" },
   { key: "topKSupport", label: "Top-k" },
   { key: "summarize", label: "Summarize" },
   { key: "rewrite", label: "Rewrite" },
   { key: "structuredOutput", label: "Structured output" },
   { key: "toolCalling", label: "Tool calling" },
]);

/**
 * Built-in tools the plugin can expose to the model. `usesImage` tools read the
 * attached image; FoundationModels has no image-prompt API, so these tools are the
 * only way an image reaches the model.
 */
export const llmTools = Object.freeze([
   { type: "current_datetime", label: "Date and time", usesImage: false },
   { type: "device_info", label: "Device info", usesImage: false },
   { type: "read_clipboard", label: "Clipboard", usesImage: false },
   { type: "identify_language", label: "Language ID", usesImage: false },
   { type: "ocr", label: "OCR", usesImage: true },
   { type: "barcode", label: "Barcode", usesImage: true },
]);

export const llmExamples = Object.freeze([
   {
      label: "Out-of-office reply",
      tools: ["current_datetime"],
      prompt:
         "What day of the week is it today, and what date will it be 3 days from now? " +
         "Use those exact dates in a 2-sentence out-of-office reply.",
   },
   {
      label: "Diagnose a slow device",
      tools: ["device_info"],
      prompt:
         "My computer feels sluggish. Check whether the hardware, memory, thermal state, or " +
         "power mode explains it and recommend what to do.",
   },
   {
      label: "Explain my clipboard",
      tools: ["read_clipboard", "identify_language"],
      prompt:
         "I just copied something. Figure out what it is, identify the language if it is " +
         "prose, and suggest a helpful next step.",
   },
   {
      label: "Read an image",
      tools: ["ocr", "identify_language"],
      prompt:
         "Read the text in the attached image, say which language it is in, and summarize it in English.",
   },
]);

export const structuredExample = Object.freeze({
   prompt:
      "Extract the contact from this email signature: " +
      "Maria Lopez | Senior Engineer, Northwind Labs | maria.lopez@northwind.example | +1 555 0142",
   schema: JSON.stringify(
      {
         type: "object",
         properties: {
            name: { type: "string" },
            title: { type: "string" },
            company: { type: "string" },
            email: { type: "string" },
            phone: { type: "string" },
         },
         required: ["name", "company", "email"],
      },
      null,
      2,
   ),
});
