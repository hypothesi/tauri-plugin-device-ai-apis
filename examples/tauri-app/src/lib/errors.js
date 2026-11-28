import {
   isFeatureNotAvailable,
   isLanguageNotSupported,
   isLlmContextExceeded,
   isLlmToolExecutionFailed,
   isModelNotInstalled,
   isNoSpeechDetected,
   isPermissionError,
   normalizeDeviceAiError,
} from "@hypothesi/tauri-plugin-device-ai-apis";

/** @typedef {{ code: string, title: string, message: string, hint: string }} DescribedError */

const ERROR_KINDS = Object.freeze([
   {
      matches: isPermissionError,
      title: "Permission needed",
      hint: "Allow access for this app in the system privacy settings, then try again.",
   },
   {
      matches: isModelNotInstalled,
      title: "Model not installed",
      hint: "Download the on-device model or language pack in the system settings.",
   },
   {
      matches: isFeatureNotAvailable,
      title: "Not available on this platform",
      hint: "This device or operating system does not provide this API.",
   },
   {
      matches: isLanguageNotSupported,
      title: "Language not supported",
      hint: "Choose a different language or language pair.",
   },
   {
      matches: isNoSpeechDetected,
      title: "No speech detected",
      hint: "Speak closer to the microphone, or check the selected input device.",
   },
   {
      matches: isLlmContextExceeded,
      title: "Context window exceeded",
      hint: "Shorten the prompt or start a new session.",
   },
   {
      matches: isLlmToolExecutionFailed,
      title: "Tool call failed",
      hint: "A perception or system tool returned an error.",
   },
]);

/**
 * Turn any error from the plugin into a title, message and hint that tell the user
 * which kind of failure happened.
 *
 * @param {unknown} error
 * @returns {DescribedError}
 */
export function describeError(error) {
   const normalized = normalizeDeviceAiError(error),
      kind = ERROR_KINDS.find((candidate) => {
         return candidate.matches(error);
      });

   return {
      code: normalized.code,
      title: kind?.title ?? "Request failed",
      message: normalized.message,
      hint: kind?.hint ?? "",
   };
}
