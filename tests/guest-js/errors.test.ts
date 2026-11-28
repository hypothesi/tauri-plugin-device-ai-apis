import { describe, expect, it } from "vitest";
import {
   isDeviceAiError,
   isFeatureNotAvailable,
   isNoSpeechDetected,
   isPermissionError,
   normalizeDeviceAiError,
} from "../../guest-js/errors";

const OBJECT_ERROR = {
   code: "PERMISSION_DENIED",
   message: "denied",
   details: { permission: "microphone" },
};

describe("normalizeDeviceAiError", () => {
   it("returns an error object unchanged", () => {
      expect(normalizeDeviceAiError(OBJECT_ERROR)).toBe(OBJECT_ERROR);
   });

   it("parses a JSON-string error", () => {
      const result = normalizeDeviceAiError(JSON.stringify(OBJECT_ERROR));

      expect(result).toEqual(OBJECT_ERROR);
   });

   it("maps a plain Error and a non-JSON string to UNKNOWN", () => {
      const fromError = normalizeDeviceAiError(new Error("boom"));
      const fromString = normalizeDeviceAiError("not json");

      expect(fromError).toEqual({ code: "UNKNOWN", message: "boom" });
      expect(fromString).toEqual({ code: "UNKNOWN", message: "not json" });
   });
});

describe("isDeviceAiError", () => {
   it("is true only for objects, so narrowing is truthful", () => {
      expect(isDeviceAiError(OBJECT_ERROR)).toStrictEqual(true);
      expect(isDeviceAiError(JSON.stringify(OBJECT_ERROR))).toStrictEqual(false);
      expect(isDeviceAiError(new Error("boom"))).toStrictEqual(false);
   });
});

describe("error helpers", () => {
   it("match object and JSON-string errors but not plain Errors", () => {
      const featureError = { code: "FEATURE_NOT_AVAILABLE", message: "nope" };

      expect(isFeatureNotAvailable(featureError)).toStrictEqual(true);
      expect(isFeatureNotAvailable(JSON.stringify(featureError))).toStrictEqual(true);
      expect(isFeatureNotAvailable(new Error("nope"))).toStrictEqual(false);
      expect(isPermissionError(OBJECT_ERROR)).toStrictEqual(true);
      expect(isNoSpeechDetected(OBJECT_ERROR)).toStrictEqual(false);
   });
});
