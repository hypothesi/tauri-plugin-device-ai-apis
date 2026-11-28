import {
   getCapabilities,
   isFeatureNotAvailable,
   isTauri,
   llm,
   speech,
   text,
   vision,
} from "@hypothesi/tauri-plugin-device-ai-apis";

import { describeError } from "./errors.js";
import { blobToBase64, fetchSample } from "./files.js";
import { formatPercent, listWords } from "./format.js";

const CAPABILITY_KEYS = Object.freeze([
   "speechRecognition",
   "speechSynthesis",
   "textRecognition",
   "barcodeDetection",
   "faceDetection",
   "imageClassification",
   "languageIdentification",
   "translation",
   "languageModel",
]);

const LANGUAGE_ID_SAMPLE = Object.freeze({
   text: "Bonjour, comment allez-vous ? Je suis très heureux de vous rencontrer.",
   language: "fr",
});

const MIN_KEYWORD_MATCH = 0.5,
   MIN_KEYWORD_LENGTH = 4;

/**
 * @typedef {"pending" | "running" | "pass" | "fail" | "error" | "skipped"} TestStatus
 * @typedef {{ status: TestStatus, details: string }} TestOutcome
 * @typedef {{ id: string, name: string, api: string, feature?: string, run: () => Promise<TestOutcome> }} TestCase
 * @typedef {{ id: string, name: string, api: string, status: TestStatus, details: string, durationMs: number | null }} TestResult
 */

/**
 * @param {string} details
 * @returns {TestOutcome}
 */
function pass(details) {
   return { status: "pass", details };
}

/**
 * @param {string} details
 * @returns {TestOutcome}
 */
function fail(details) {
   return { status: "fail", details };
}

/**
 * Only the macOS and iOS implementations transcribe a file, so the test is skipped
 * elsewhere. iPadOS reports a Macintosh user agent, so any Apple user agent counts.
 */
function isFileTranscriptionSupported() {
   return isTauri() && /Macintosh|iPhone|iPad|iPod/.test(navigator.userAgent);
}

/**
 * @param {string} fileName
 */
async function loadSampleBase64(fileName) {
   return blobToBase64(await fetchSample(fileName));
}

/** @type {Record<string, (sample: any) => TestCase>} */
const SAMPLE_TESTS = {
   "face-detection": (sample) => {
      return {
         id: "vision-faces",
         name: "Detect faces in a portrait",
         api: "vision.detectFaces",
         feature: "faceDetection",
         run: async () => {
            const faces = await vision.detectFaces({ base64: await loadSampleBase64(sample.file) }),
               details = `Found ${faces.length} face(s); expected at least ${sample.expected.minFaces}.`;

            return faces.length >= sample.expected.minFaces ? pass(details) : fail(details);
         },
      };
   },
   ocr: (sample) => {
      return {
         id: "vision-ocr",
         name: "Recognize text in an image",
         api: "vision.recognizeText",
         feature: "textRecognition",
         run: async () => {
            const result = await vision.recognizeText({
                  base64: await loadSampleBase64(sample.file),
               }),
               found = result.text.toLowerCase(),
               missing = sample.expected.contains.filter((word) => {
                  return !found.includes(word.toLowerCase());
               });

            if (missing.length === 0) {
               return pass(`Found ${sample.expected.contains.join(", ")}.`);
            }

            return fail(`Missing ${missing.join(", ")} in "${result.text.trim()}".`);
         },
      };
   },
   barcode: (sample) => {
      return {
         id: "vision-barcode",
         name: "Decode a QR code",
         api: "vision.detectBarcodes",
         feature: "barcodeDetection",
         run: async () => {
            const barcodes = await vision.detectBarcodes({
                  base64: await loadSampleBase64(sample.file),
               }),
               { format, rawValue } = sample.expected,
               match = barcodes.find((barcode) => {
                  return barcode.format === format && barcode.rawValue === rawValue;
               });

            if (match) {
               return pass(`Decoded ${format} "${rawValue}".`);
            }

            return fail(`Expected ${format} "${rawValue}"; found ${barcodes.length} barcode(s).`);
         },
      };
   },
   "image-classification": (sample) => {
      return {
         id: "vision-classify",
         name: "Classify a photo",
         api: "vision.classifyImage",
         feature: "imageClassification",
         run: async () => {
            const labels = await vision.classifyImage({
                  base64: await loadSampleBase64(sample.file),
               }),
               expected = sample.expected.className.toLowerCase(),
               match = labels.find((label) => {
                  return label.identifier.toLowerCase().includes(expected);
               });

            if (match) {
               return pass(`Labeled "${match.identifier}" (${formatPercent(match.confidence)}).`);
            }

            return fail(
               `Expected "${expected}"; got ${labels
                  .slice(0, 5)
                  .map((label) => {
                     return label.identifier;
                  })
                  .join(", ")}.`,
            );
         },
      };
   },
   "speech-recognition": (sample) => {
      return {
         id: "speech-file",
         name: "Transcribe an audio file",
         api: "speech.recognize",
         feature: "speechRecognition",
         run: async () => {
            if (!isFileTranscriptionSupported()) {
               return {
                  status: "skipped",
                  details: "File transcription (audioSource) is only implemented on macOS and iOS.",
               };
            }

            const result = await speech.recognize({
                  language: "en-US",
                  audioSource: { base64: await loadSampleBase64(sample.file) },
               }),
               heard = new Set(listWords(result.text)),
               keywords = listWords(sample.expected.text).filter((word) => {
                  return word.length >= MIN_KEYWORD_LENGTH;
               }),
               matched = keywords.filter((word) => {
                  return heard.has(word);
               }),
               ratio = matched.length / keywords.length,
               details = `Heard "${result.text}" (${formatPercent(ratio)} keyword match).`;

            return ratio > MIN_KEYWORD_MATCH ? pass(details) : fail(details);
         },
      };
   },
};

/** @type {TestCase[]} */
const API_TESTS = [
   {
      id: "capabilities",
      name: "Report every capability",
      api: "getCapabilities",
      run: async () => {
         const capabilities = await getCapabilities(),
            invalid = CAPABILITY_KEYS.filter((key) => {
               return typeof capabilities[key]?.available !== "boolean";
            }),
            available = CAPABILITY_KEYS.filter((key) => {
               return capabilities[key]?.available;
            });

         if (invalid.length > 0) {
            return fail(`Missing or malformed: ${invalid.join(", ")}.`);
         }

         return pass(`${available.length} of ${CAPABILITY_KEYS.length} features available.`);
      },
   },
   {
      id: "speech-voices",
      name: "List synthesis voices",
      api: "speech.getVoices",
      feature: "speechSynthesis",
      run: async () => {
         const voices = await speech.getVoices();

         if (voices.length === 0) {
            return fail("Speech synthesis is available but no voices were returned.");
         }

         return pass(`${voices.length} voice(s), e.g. ${voices[0].name} (${voices[0].language}).`);
      },
   },
   {
      id: "text-language",
      name: "Identify French text",
      api: "text.identifyLanguage",
      feature: "languageIdentification",
      run: async () => {
         const result = await text.identifyLanguage(LANGUAGE_ID_SAMPLE.text),
            details = `Identified "${result.language}" (${formatPercent(result.confidence)}).`;

         return result.language.startsWith(LANGUAGE_ID_SAMPLE.language)
            ? pass(details)
            : fail(details);
      },
   },
   {
      id: "llm-availability",
      name: "Check language model availability",
      api: "llm.checkAvailability",
      run: async () => {
         if (!isTauri()) {
            return { status: "skipped", details: "Needs the native app." };
         }

         const availability = await llm.checkAvailability();

         if (typeof availability.available !== "boolean") {
            return fail("The response has no boolean `available` field.");
         }

         if (availability.available) {
            return pass("A language model is available.");
         }

         return pass(`Reported unavailable: ${availability.reason ?? "no reason given"}.`);
      },
   },
];

/**
 * Build the test list: fast API checks first, then one test per sample in
 * `public/samples/manifest.json`.
 *
 * @returns {Promise<TestCase[]>}
 */
export async function listTests() {
   const response = await fetch("/samples/manifest.json");

   if (!response.ok) {
      throw new Error(`Could not load samples/manifest.json (HTTP ${response.status}).`);
   }

   const manifest = await response.json(),
      sampleTests = manifest.samples
         .filter((sample) => {
            return SAMPLE_TESTS[sample.type];
         })
         .map((sample) => {
            return SAMPLE_TESTS[sample.type](sample);
         });

   return [...API_TESTS, ...sampleTests];
}

/**
 * @param {TestCase} test
 * @param {import("@hypothesi/tauri-plugin-device-ai-apis").Capabilities | null} capabilities
 * @returns {Promise<TestOutcome>}
 */
async function runTest(test, capabilities) {
   if (test.feature && capabilities && !capabilities[test.feature]?.available) {
      return { status: "skipped", details: "This feature is not available on this device." };
   }

   try {
      return await test.run();
   } catch (error) {
      const described = describeError(error);

      if (isFeatureNotAvailable(error)) {
         return { status: "skipped", details: `${described.title}: ${described.message}` };
      }

      return { status: "error", details: `${described.title}: ${described.message}` };
   }
}

/**
 * Run the tests one after another. `onUpdate` receives the full result list each time a
 * test starts or finishes, so the UI can show live status.
 *
 * @param {{
 *   tests: TestCase[],
 *   capabilities: import("@hypothesi/tauri-plugin-device-ai-apis").Capabilities | null,
 *   onUpdate: (results: TestResult[]) => void,
 * }} options
 * @returns {Promise<TestResult[]>}
 */
export async function runTests({ tests, capabilities, onUpdate }) {
   /** @type {TestResult[]} */
   let results = tests.map((test) => {
      return {
         id: test.id,
         name: test.name,
         api: test.api,
         status: "pending",
         details: "",
         durationMs: null,
      };
   });

   /**
    * @param {number} index
    * @param {Partial<TestResult>} patch
    */
   function update(index, patch) {
      results = results.map((result, resultIndex) => {
         return resultIndex === index ? { ...result, ...patch } : result;
      });
      onUpdate(results);
   }

   onUpdate(results);

   for (const [index, test] of tests.entries()) {
      const startedAt = performance.now();

      update(index, { status: "running" });

      const outcome = await runTest(test, capabilities);

      update(index, { ...outcome, durationMs: performance.now() - startedAt });
   }

   return results;
}

/**
 * @param {TestResult[]} results
 */
export function summarizeResults(results) {
   return results.reduce(
      (memo, result) => {
         return { ...memo, [result.status]: memo[result.status] + 1 };
      },
      { pending: 0, running: 0, pass: 0, fail: 0, error: 0, skipped: 0 },
   );
}
