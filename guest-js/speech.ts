/**
 * Speech recognition and synthesis API.
 * @module speech
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { createDeviceAiError } from "./errors";
import { isTauri, hasWebSpeechRecognition, hasWebSpeechSynthesis } from "./platform";
import type {
   RecognitionOptions,
   RecognitionResult,
   SpeechTranscriptEvent,
   SpeechTranscriptListener,
   SynthesisOptions,
   Voice,
} from "./types";
import {
   webRecognize,
   webStartRecognition,
   webStopRecognition,
   webSynthesize,
   webGetVoices,
} from "./web-speech";

const activeUnlisteners = new Map<string, UnlistenFn>();

function recognitionUnavailable(): never {
   throw createDeviceAiError(
      "FEATURE_NOT_AVAILABLE",
      "Speech recognition not available on this platform",
      { feature: "speechRecognition" },
   );
}

function synthesisUnavailable(): never {
   throw createDeviceAiError(
      "FEATURE_NOT_AVAILABLE",
      "Speech synthesis not available on this platform",
      { feature: "speechSynthesis" },
   );
}

/**
 * Listen for real-time speech recognition transcript events across sessions.
 *
 * The listener receives events for every session. Use `sessionId` to tell them apart,
 * or pass a callback to {@link startRecognition} to receive only one session's events.
 *
 * @param listener Callback invoked whenever transcript deltas or final results arrive.
 * @returns An unlisten function to stop receiving events.
 */
export async function onSpeechTranscript(listener: SpeechTranscriptListener): Promise<UnlistenFn> {
   if (isTauri()) {
      return listen<SpeechTranscriptEvent>("plugin:device-ai-apis:speech-transcript", (event) => {
         listener(event.payload);
      });
   }
   return () => {};
}

/**
 * Listen to native transcript events for the one session that `start` creates.
 *
 * The session ID is unknown until `start` resolves, but events can arrive before that, so
 * events are held until the ID is known and then replayed for the matching session only.
 * The listener is removed after the session's last event, so a session that ends by itself
 * does not keep it when the app never calls `stopRecognition`.
 */
async function startNativeSession(
   start: () => Promise<string>,
   onTranscript: SpeechTranscriptListener,
): Promise<string> {
   const early: SpeechTranscriptEvent[] = [];
   let startedID: string | undefined,
      hasEnded = false;

   const deliver = (event: SpeechTranscriptEvent): void => {
      if (hasEnded) {
         return;
      }
      onTranscript(event);
      if (event.sessionEnded) {
         hasEnded = true;
         activeUnlisteners.delete(event.sessionId);
         unlisten();
      }
   };

   const unlisten = await onSpeechTranscript((event) => {
      if (startedID === undefined) {
         early.push(event);
      } else if (event.sessionId === startedID) {
         deliver(event);
      }
   });

   try {
      const sessionId = await start();

      startedID = sessionId;
      activeUnlisteners.set(sessionId, unlisten);
      early.filter((event) => event.sessionId === sessionId).forEach(deliver);
      return sessionId;
   } catch (error) {
      unlisten();
      throw error;
   }
}

/**
 * Perform one-shot speech recognition.
 *
 * Records audio from the microphone and returns the recognized text
 * when the user stops speaking.
 *
 * Uses native APIs when running in Tauri, falls back to Web Speech API
 * when running in a browser.
 *
 * @param options Recognition options.
 * @returns The recognition result.
 *
 * @example
 * ```typescript
 * import { speech } from '@hypothesi/tauri-plugin-device-ai-apis';
 *
 * const result = await speech.recognize({ language: 'en-US' });
 * console.log('You said:', result.text);
 * ```
 */
export async function recognize(options?: RecognitionOptions): Promise<RecognitionResult> {
   if (isTauri()) {
      return invoke<RecognitionResult>("plugin:device-ai-apis|speech_recognize", {
         options: options ?? {},
      });
   }
   if (hasWebSpeechRecognition()) {
      return webRecognize(options);
   }
   return recognitionUnavailable();
}

/**
 * Start streaming speech recognition.
 *
 * Returns a session ID that can be used to stop the session.
 * Uses native APIs when running in Tauri, falls back to Web Speech API
 * when running in a browser.
 *
 * The session can end by itself, for example when nobody speaks. Its last event has
 * `sessionEnded: true`; call {@link stopRecognition} then to collect the result or error.
 *
 * @param options Recognition options.
 * @param onTranscript Called with the transcript events of this session only, ending with
 * the one event that has `sessionEnded: true`.
 * @returns The session ID.
 */
export async function startRecognition(
   options?: RecognitionOptions,
   onTranscript?: SpeechTranscriptListener,
): Promise<string> {
   if (isTauri()) {
      const start = (): Promise<string> =>
         invoke<string>("plugin:device-ai-apis|speech_recognize_start", { options: options ?? {} });

      return onTranscript ? startNativeSession(start, onTranscript) : start();
   }
   if (hasWebSpeechRecognition()) {
      return webStartRecognition(options, onTranscript);
   }
   return recognitionUnavailable();
}

/**
 * Stop a streaming speech recognition session, or collect the outcome of one that has
 * already ended by itself.
 *
 * @param sessionId The session ID returned by startRecognition.
 * @returns The final recognition result. Rejects with the session's error, such as
 * `NO_SPEECH_DETECTED`, when it ended with one.
 */
export async function stopRecognition(sessionId: string): Promise<RecognitionResult> {
   const unlisten = activeUnlisteners.get(sessionId);

   activeUnlisteners.delete(sessionId);
   if (isTauri()) {
      try {
         return await invoke<RecognitionResult>("plugin:device-ai-apis|speech_recognize_stop", {
            sessionId,
         });
      } finally {
         // Kept until the stop call returns so the final transcript is not missed.
         unlisten?.();
      }
   }
   // Web sessions start with 'web-speech-' prefix
   if (sessionId.startsWith("web-speech-")) {
      return webStopRecognition(sessionId);
   }
   return recognitionUnavailable();
}

/**
 * Synthesize and speak the given text.
 *
 * This is a blocking operation that completes when speech finishes.
 * Uses native APIs when running in Tauri, falls back to Web Speech API
 * when running in a browser.
 *
 * @param text The text to speak.
 * @param options Synthesis options.
 *
 * @example
 * ```typescript
 * import { speech } from '@hypothesi/tauri-plugin-device-ai-apis';
 *
 * await speech.synthesize('Hello, world!', { rate: 1.0 });
 * ```
 */
export async function synthesize(text: string, options?: SynthesisOptions): Promise<void> {
   if (isTauri()) {
      return invoke<void>("plugin:device-ai-apis|speech_synthesize", {
         text,
         options: options ?? {},
      });
   }
   if (hasWebSpeechSynthesis()) {
      return webSynthesize(text, options);
   }
   return synthesisUnavailable();
}

/**
 * Get the list of available voices for speech synthesis.
 *
 * Uses native APIs when running in Tauri, falls back to Web Speech API
 * when running in a browser.
 *
 * @returns The list of available voices.
 *
 * @example
 * ```typescript
 * import { speech } from '@hypothesi/tauri-plugin-device-ai-apis';
 *
 * const voices = await speech.getVoices();
 * const englishVoices = voices.filter(v => v.language.startsWith('en'));
 * ```
 */
export async function getVoices(): Promise<Voice[]> {
   if (isTauri()) {
      return invoke<Voice[]>("plugin:device-ai-apis|speech_get_voices");
   }
   if (hasWebSpeechSynthesis()) {
      return webGetVoices();
   }
   return synthesisUnavailable();
}
