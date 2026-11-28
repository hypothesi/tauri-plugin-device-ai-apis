/**
 * Web Barcode Detection API implementation for browser fallback.
 * @module web-barcode
 */

import type { Barcode, BarcodeFormat, BarcodeOptions, ImageSource, BoundingBox } from "./types";

// Type definitions for Barcode Detection API
interface DetectedBarcode {
   rawValue: string;
   format: string;
   boundingBox: DOMRectReadOnly;
   cornerPoints: { x: number; y: number }[];
}

interface BarcodeDetector {
   detect(image: ImageBitmapSource): Promise<DetectedBarcode[]>;
}

interface BarcodeDetectorConstructor {
   new (options?: { formats?: string[] }): BarcodeDetector;
   getSupportedFormats(): Promise<string[]>;
}

declare global {
   interface Window {
      BarcodeDetector?: BarcodeDetectorConstructor;
   }
}

/**
 * Barcode formats the Web Barcode Detection API can report under the same names as ours.
 */
const KNOWN_FORMATS: ReadonlySet<string> = new Set<BarcodeFormat>([
   "qr_code",
   "aztec",
   "codabar",
   "code_39",
   "code_93",
   "code_128",
   "data_matrix",
   "ean_8",
   "ean_13",
   "itf",
   "pdf417",
   "upc_a",
   "upc_e",
]);

function isBarcodeFormat(format: string): format is BarcodeFormat {
   return KNOWN_FORMATS.has(format);
}

/**
 * Load an image from various sources into an ImageBitmap.
 */
async function loadImage(source: ImageSource): Promise<ImageBitmap> {
   if ("base64" in source) {
      // Handle base64
      const response = await fetch(`data:image/png;base64,${source.base64}`);
      const blob = await response.blob();
      return createImageBitmap(blob);
   }

   if ("bytes" in source) {
      // Handle byte array
      const uint8 = new Uint8Array(source.bytes);
      const blob = new Blob([uint8]);
      return createImageBitmap(blob);
   }

   if ("filePath" in source) {
      // File paths not supported in web context without backend
      throw new Error("File paths not supported in web context");
   }

   throw new Error("Invalid image source");
}

/**
 * Detect barcodes in an image using the Web Barcode Detection API.
 */
export async function webDetectBarcodes(
   source: ImageSource,
   options?: BarcodeOptions,
): Promise<Barcode[]> {
   if (typeof window === "undefined" || !window.BarcodeDetector) {
      throw new Error("Barcode Detection API not available");
   }

   const webFormats = options?.formats?.filter((f) => f !== "unknown");

   const detector = new window.BarcodeDetector(
      webFormats && webFormats.length > 0 ? { formats: webFormats } : undefined,
   );

   const image = await loadImage(source);
   let detected: DetectedBarcode[];
   const imageWidth = image.width;
   const imageHeight = image.height;

   try {
      detected = await detector.detect(image);
   } finally {
      image.close();
   }

   return detected.map((barcode): Barcode => {
      const format = isBarcodeFormat(barcode.format) ? barcode.format : "unknown";
      const bbox = barcode.boundingBox;

      // Normalize bounding box to 0.0-1.0 range
      const boundingBox: BoundingBox = {
         x: bbox.x / imageWidth,
         y: bbox.y / imageHeight,
         width: bbox.width / imageWidth,
         height: bbox.height / imageHeight,
      };

      return {
         format,
         rawValue: barcode.rawValue,
         boundingBox,
      };
   });
}
