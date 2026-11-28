import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { startRecognition } from "../../guest-js/speech";
import type { SpeechTranscriptEvent } from "../../guest-js/types";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

type EventHandler = (event: { payload: SpeechTranscriptEvent }) => void;

function transcript(sessionId: string, text: string): SpeechTranscriptEvent {
   return { sessionId, text, confidence: 1, isFinal: false };
}

describe("startRecognition in Tauri", () => {
   const unlisten = vi.fn();
   let handler: EventHandler | undefined;

   beforeEach(() => {
      vi.clearAllMocks();
      handler = undefined;
      vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
      vi.mocked(listen).mockImplementation(async (_name, fn) => {
         handler = fn as EventHandler;
         return unlisten;
      });
   });

   it("removes its listener when the start command rejects", async () => {
      vi.mocked(invoke).mockRejectedValue({ code: "PERMISSION_DENIED", message: "denied" });

      const attempt = startRecognition({}, vi.fn());

      await expect(attempt).rejects.toEqual({ code: "PERMISSION_DENIED", message: "denied" });
      expect(unlisten).toHaveBeenCalledTimes(1);
   });

   it("delivers only the started session's events, including ones that arrive early", async () => {
      const received: string[] = [];
      vi.mocked(invoke).mockImplementation(async () => {
         handler?.({ payload: transcript("s1", "early") });
         handler?.({ payload: transcript("other", "early other") });
         return "s1";
      });

      const sessionId = await startRecognition({}, (event) => received.push(event.text));
      handler?.({ payload: transcript("other", "late other") });
      handler?.({ payload: transcript("s1", "late") });

      expect(sessionId).toBe("s1");
      expect(received).toEqual(["early", "late"]);
   });
});
