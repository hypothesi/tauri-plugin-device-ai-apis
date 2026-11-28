/**
 * Web Speech API implementation for browser fallback.
 * @module web-speech
 */

import { createDeviceAiError, type DeviceAiError } from "./errors";
import type {
   RecognitionAlternative,
   RecognitionOptions,
   RecognitionResult,
   SpeechTranscriptListener,
   SynthesisOptions,
   Voice,
} from "./types";

// Type definitions for Web Speech API
interface SpeechRecognitionErrorEvent extends Event {
   error: string;
   message: string;
}

interface SpeechRecognitionResult {
   isFinal: boolean;
   readonly length: number;
   item(index: number): SpeechRecognitionAlternative;
   [index: number]: SpeechRecognitionAlternative;
}

interface SpeechRecognitionAlternative {
   transcript: string;
   confidence: number;
}

interface SpeechRecognitionResultList {
   readonly length: number;
   item(index: number): SpeechRecognitionResult;
   [index: number]: SpeechRecognitionResult;
}

interface SpeechRecognitionEvent extends Event {
   results: SpeechRecognitionResultList;
   resultIndex: number;
}

interface SpeechRecognition extends EventTarget {
   continuous: boolean;
   interimResults: boolean;
   lang: string;
   maxAlternatives: number;
   onresult: ((event: SpeechRecognitionEvent) => void) | null;
   onerror: ((event: SpeechRecognitionErrorEvent) => void) | null;
   onend: (() => void) | null;
   start(): void;
   stop(): void;
   abort(): void;
}

interface SpeechRecognitionConstructor {
   new (): SpeechRecognition;
}

interface WebSession {
   recognition: SpeechRecognition;
   latest: RecognitionResult | undefined;
   failure: DeviceAiError | undefined;
   isEnded: boolean;
   onEnded: (() => void) | undefined;
}

const activeSessions = new Map<string, WebSession>();
let sessionCounter = 0;

const VOICES_TIMEOUT_MS = 2000;

function recognitionUnavailable(): DeviceAiError {
   return createDeviceAiError("FEATURE_NOT_AVAILABLE", "Web Speech API not available", {
      feature: "speechRecognition",
   });
}

function synthesisUnavailable(): DeviceAiError {
   return createDeviceAiError("FEATURE_NOT_AVAILABLE", "Web Speech Synthesis API not available", {
      feature: "speechSynthesis",
   });
}

function toRecognitionError(code: string): DeviceAiError {
   switch (code) {
      case "not-allowed":
      case "service-not-allowed":
         return createDeviceAiError("PERMISSION_DENIED", `Speech recognition error: ${code}`, {
            permission: "microphone",
            reason: code,
         });
      case "no-speech":
         return createDeviceAiError("NO_SPEECH_DETECTED", "No speech detected");
      case "language-not-supported":
         return createDeviceAiError("LANGUAGE_NOT_SUPPORTED", `Speech recognition error: ${code}`, {
            reason: code,
         });
      default:
         return createDeviceAiError(
            "SPEECH_RECOGNITION_FAILED",
            `Speech recognition error: ${code}`,
            {
               reason: code,
            },
         );
   }
}

function toAlternatives(result: SpeechRecognitionResult): RecognitionAlternative[] {
   const alternatives: RecognitionAlternative[] = [];

   for (let i = 0; i < result.length; i++) {
      alternatives.push({ text: result[i].transcript, confidence: result[i].confidence });
   }
   return alternatives;
}

/**
 * Combine every result received so far, because a continuous session reports one result
 * per utterance and the text recognised earlier must not be lost.
 */
function toRecognitionResult(results: SpeechRecognitionResultList): RecognitionResult | undefined {
   const last = results[results.length - 1];
   const transcripts: string[] = [];

   if (!last) {
      return undefined;
   }
   for (let i = 0; i < results.length; i++) {
      transcripts.push(results[i][0]?.transcript ?? "");
   }
   return {
      text: transcripts.join(" ").trim(),
      confidence: last[0]?.confidence,
      isFinal: last.isFinal,
      alternatives: toAlternatives(last),
   };
}

/**
 * Get the SpeechRecognition constructor (handles webkit prefix).
 */
function getSpeechRecognition(): SpeechRecognitionConstructor | null {
   if (typeof window === "undefined") return null;
   const w = window as unknown as {
      SpeechRecognition?: SpeechRecognitionConstructor;
      webkitSpeechRecognition?: SpeechRecognitionConstructor;
   };
   return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

/**
 * Perform one-shot speech recognition using Web Speech API.
 */
export async function webRecognize(options?: RecognitionOptions): Promise<RecognitionResult> {
   const SR = getSpeechRecognition();
   if (!SR) {
      throw recognitionUnavailable();
   }

   return new Promise((resolve, reject) => {
      const recognition = new SR();
      let settled = false;

      recognition.continuous = false;
      recognition.interimResults = false;
      recognition.lang = options?.language ?? "en-US";
      recognition.maxAlternatives = 5;

      recognition.onresult = (event: SpeechRecognitionEvent) => {
         const result = toRecognitionResult(event.results);
         if (result?.isFinal) {
            settled = true;
            resolve(result);
         }
      };

      recognition.onerror = (event: SpeechRecognitionErrorEvent) => {
         settled = true;
         reject(toRecognitionError(event.error));
      };

      recognition.onend = () => {
         if (!settled) {
            settled = true;
            reject(toRecognitionError("no-speech"));
         }
      };

      try {
         recognition.start();
      } catch (e) {
         settled = true;
         reject(
            createDeviceAiError(
               "SPEECH_RECOGNITION_FAILED",
               e instanceof Error ? e.message : String(e),
            ),
         );
      }
   });
}

/**
 * Start streaming speech recognition using Web Speech API.
 *
 * Errors that happen after the session starts, such as a denied microphone permission,
 * are reported when the session is stopped.
 */
export function webStartRecognition(
   options?: RecognitionOptions,
   onTranscript?: SpeechTranscriptListener,
): string {
   const SR = getSpeechRecognition();
   if (!SR) {
      throw recognitionUnavailable();
   }

   const sessionId = `web-speech-${++sessionCounter}`;
   const recognition = new SR();
   const session: WebSession = {
      recognition,
      latest: undefined,
      failure: undefined,
      isEnded: false,
      onEnded: undefined,
   };

   recognition.continuous = options?.continuous ?? true;
   recognition.interimResults = options?.interimResults ?? true;
   recognition.lang = options?.language ?? "en-US";
   recognition.maxAlternatives = 5;

   recognition.onresult = (event: SpeechRecognitionEvent) => {
      const result = toRecognitionResult(event.results);
      if (result && !session.isEnded) {
         session.latest = result;
         onTranscript?.({ sessionId, ...result, sessionEnded: false });
      }
   };

   recognition.onerror = (event: SpeechRecognitionErrorEvent) => {
      session.failure = toRecognitionError(event.error);
   };

   // The recogniser fires `onend` once, after an error too, whether it stopped by itself
   // or was stopped, so that is where the session's last event is sent.
   recognition.onend = () => {
      session.isEnded = true;
      onTranscript?.({ sessionId, text: "", isFinal: true, alternatives: [], sessionEnded: true });
      session.onEnded?.();
   };

   activeSessions.set(sessionId, session);

   try {
      recognition.start();
   } catch (e) {
      activeSessions.delete(sessionId);
      throw createDeviceAiError(
         "SPEECH_RECOGNITION_FAILED",
         e instanceof Error ? e.message : String(e),
      );
   }

   return sessionId;
}

/**
 * Stop a streaming speech recognition session.
 */
export async function webStopRecognition(sessionId: string): Promise<RecognitionResult> {
   const session = activeSessions.get(sessionId);
   if (!session) {
      throw createDeviceAiError("INVALID_SESSION_ID", `Session not found: ${sessionId}`, {
         sessionId,
      });
   }

   activeSessions.delete(sessionId);

   if (!session.isEnded) {
      // A recogniser that already ended never fires onend again, so only wait for a live one.
      await new Promise<void>((resolve, reject) => {
         session.onEnded = resolve;
         try {
            session.recognition.stop();
         } catch (e) {
            reject(
               createDeviceAiError(
                  "SPEECH_RECOGNITION_FAILED",
                  e instanceof Error ? e.message : String(e),
               ),
            );
         }
      });
   }

   if (session.latest) {
      return { ...session.latest, isFinal: true };
   }
   if (session.failure) {
      throw session.failure;
   }
   return { text: "", isFinal: true, alternatives: [] };
}

/**
 * Synthesize and speak text using Web Speech API.
 */
export async function webSynthesize(text: string, options?: SynthesisOptions): Promise<void> {
   if (typeof window === "undefined" || !("speechSynthesis" in window)) {
      throw synthesisUnavailable();
   }

   return new Promise((resolve, reject) => {
      const utterance = new SpeechSynthesisUtterance(text);

      if (options?.voice) {
         const voices = window.speechSynthesis.getVoices();
         const voice = voices.find((v) => v.voiceURI === options.voice);
         if (voice) {
            utterance.voice = voice;
            utterance.lang = voice.lang;
         }
      }
      if (options?.rate !== undefined) {
         utterance.rate = options.rate;
      }
      if (options?.pitch !== undefined) {
         utterance.pitch = options.pitch;
      }
      if (options?.volume !== undefined) {
         utterance.volume = options.volume;
      }

      utterance.onend = () => resolve();
      utterance.onerror = (event) =>
         reject(
            createDeviceAiError(
               "SPEECH_SYNTHESIS_FAILED",
               `Speech synthesis error: ${event.error}`,
               {
                  reason: event.error,
               },
            ),
         );

      window.speechSynthesis.speak(utterance);
   });
}

function toVoices(): Voice[] {
   return window.speechSynthesis.getVoices().map((voice): Voice => ({
      id: voice.voiceURI,
      name: voice.name,
      language: voice.lang,
      isDefault: voice.default,
      quality: voice.localService ? "default" : "enhanced",
   }));
}

/**
 * Get available voices using Web Speech API.
 *
 * The browser exposes no voice gender, so `gender` is never set.
 */
export async function webGetVoices(): Promise<Voice[]> {
   if (typeof window === "undefined" || !("speechSynthesis" in window)) {
      throw synthesisUnavailable();
   }

   const voices = toVoices();
   if (voices.length > 0) {
      return voices;
   }

   // Some browsers load voices asynchronously.
   return new Promise((resolve) => {
      const synth = window.speechSynthesis;
      const finish = (): void => {
         clearTimeout(timeout);
         synth.removeEventListener("voiceschanged", finish);
         resolve(toVoices());
      };
      const timeout = setTimeout(finish, VOICES_TIMEOUT_MS);

      synth.addEventListener("voiceschanged", finish);
   });
}
