import {
   getCapabilities,
   hasBarcodeDetection,
   hasWebSpeechRecognition,
   hasWebSpeechSynthesis,
   isTauri,
} from "@hypothesi/tauri-plugin-device-ai-apis";

import { log } from "./activity-log.svelte.js";
import { describeError } from "./errors.js";

export const device = $state({
   /** @type {import("@hypothesi/tauri-plugin-device-ai-apis").Capabilities | null} */
   capabilities: null,
   /** @type {import("./errors.js").DescribedError | null} */
   error: null,
   isLoading: false,
   platform: {
      isTauri: isTauri(),
      hasWebSpeechRecognition: hasWebSpeechRecognition(),
      hasWebSpeechSynthesis: hasWebSpeechSynthesis(),
      hasBarcodeDetection: hasBarcodeDetection(),
   },
});

export async function loadCapabilities() {
   device.isLoading = true;
   device.error = null;

   try {
      device.capabilities = await getCapabilities();
      log("getCapabilities(): loaded", "success");
   } catch (error) {
      device.error = describeError(error);
      log(`getCapabilities(): ${device.error.message}`, "error");
   } finally {
      device.isLoading = false;
   }
}

/**
 * @param {readonly string[]} keys Keys of the `Capabilities` object.
 * @returns {{ available: number, total: number } | null} Null until capabilities load.
 */
export function countAvailable(keys) {
   const capabilities = device.capabilities;

   if (!capabilities) {
      return null;
   }

   return {
      available: keys.filter((key) => {
         return capabilities[key]?.available;
      }).length,
      total: keys.length,
   };
}

/**
 * Why a feature cannot be used here, or an empty string when it can. The browser
 * preview has no native plugin, so it knows the answer before capabilities load.
 *
 * @param {string} key A key of the `Capabilities` object.
 * @returns {string}
 */
export function getUnavailableReason(key) {
   const status = device.capabilities?.[key];

   if (status?.available) {
      return "";
   }

   if (!device.platform.isTauri) {
      return "Needs the native app";
   }

   return status ? "Not available on this device" : "";
}
