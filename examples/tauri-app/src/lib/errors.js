import {
   isFeatureNotAvailable,
   isLanguageNotSupported,
   isLlmContextExceeded,
   isLlmToolExecutionFailed,
   isModelNotInstalled,
   isNoSpeechDetected,
   isPermissionError,
   isTauri,
   normalizeDeviceAiError,
} from "@hypothesi/tauri-plugin-device-ai-apis";

/**
 * `title` names the failure. `detail` is the native message, kept only when it says more
 * than the title. `action` is set only when the user can do something about it.
 *
 * @typedef {{ code: string, title: string, message: string, detail: string, action: string }} DescribedError
 */

const ERROR_KINDS = Object.freeze([
   {
      matches: isPermissionError,
      title: "Permission needed",
      action: "Allow access in the system privacy settings, then try again.",
      showsMessage: false,
   },
   {
      matches: isModelNotInstalled,
      title: "Model not installed",
      action: "Download it in the system language settings.",
      showsMessage: false,
   },
   {
      matches: isFeatureNotAvailable,
      title: isTauri() ? "Not available on this device" : "Needs the native app",
      action: "",
      showsMessage: false,
   },
   {
      matches: isLanguageNotSupported,
      title: "Language not supported",
      action: "Choose another language.",
      showsMessage: false,
   },
   {
      matches: isNoSpeechDetected,
      title: "No speech detected",
      action: "",
      showsMessage: false,
   },
   {
      matches: isLlmContextExceeded,
      title: "Context window exceeded",
      action: "Shorten the prompt or start a new session.",
      showsMessage: false,
   },
   {
      matches: isLlmToolExecutionFailed,
      title: "Tool call failed",
      action: "",
      showsMessage: true,
   },
]);

const CODE_TITLES = Object.freeze({
   LLM_GENERATION_FAILED: "Generation failed",
   LLM_CONTENT_FILTERED: "Blocked by the safety filter",
   LLM_NOT_AVAILABLE: "Language model unavailable",
   LLM_SESSION_NOT_FOUND: "Session expired",
   TRANSLATION_FAILED: "Translation failed",
   SPEECH_RECOGNITION_FAILED: "Recognition failed",
   SPEECH_SYNTHESIS_FAILED: "Synthesis failed",
   IMAGE_PROCESSING_FAILED: "Could not process the image",
   INVALID_IMAGE_FORMAT: "Unsupported image",
   INVALID_IMAGE_DATA: "Unsupported image",
});

// Native messages often repeat the failure before the reason: "X failed: <reason>".
const REPEATED_PREFIX = /^[^:]{0,80}\bfailed:\s*/i;

/**
 * Turn any error from the plugin into a short title plus only the information that
 * the title does not already give.
 *
 * @param {unknown} error
 * @returns {DescribedError}
 */
export function describeError(error) {
   const normalized = normalizeDeviceAiError(error),
      kind = ERROR_KINDS.find((candidate) => {
         return candidate.matches(error);
      }),
      showsMessage = kind ? kind.showsMessage : true;

   return {
      code: normalized.code,
      title: kind?.title ?? CODE_TITLES[normalized.code] ?? "Request failed",
      message: normalized.message,
      detail: showsMessage ? normalized.message.replace(REPEATED_PREFIX, "") : "",
      action: kind?.action ?? "",
   };
}
