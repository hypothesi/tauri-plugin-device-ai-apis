package com.hypothesi.device_ai_apis

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.graphics.Rect
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.Voice
import android.util.Base64
import androidx.appcompat.app.AppCompatActivity
import androidx.exifinterface.media.ExifInterface
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.face.FaceDetection
import com.google.mlkit.vision.face.FaceDetectorOptions
import com.google.mlkit.vision.face.FaceLandmark
import com.google.mlkit.vision.label.ImageLabeling
import com.google.mlkit.vision.label.defaults.ImageLabelerOptions
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.TextRecognizer
import com.google.mlkit.vision.text.TextRecognizerOptionsInterface
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import com.google.mlkit.nl.languageid.LanguageIdentification
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.util.Locale

// Argument classes
@InvokeArg
class RecognitionOptionsArgs {
    var language: String? = null
    var continuous: Boolean = false
    var interimResults: Boolean = false
    // Rust sends either the string "microphone" or an object such as {"filePath": "..."}.
    var audioSource: Any? = null
}

@InvokeArg
class SpeechRecognizeArgs {
    var options: RecognitionOptionsArgs? = null
}

@InvokeArg
class SynthesisOptionsArgs {
    var voice: String? = null
    var rate: Float? = null
    var pitch: Float? = null
    var volume: Float? = null
}

@InvokeArg
class SpeechSynthesizeArgs {
    var text: String = ""
    var options: SynthesisOptionsArgs? = null
}

@InvokeArg
class ImageSourceArgs {
    var base64: String? = null
    var filePath: String? = null
    var bytes: ByteArray? = null
}

@InvokeArg
class OcrOptionsArgs {
    var languages: Array<String>? = null
    var recognitionLevel: String? = null
    var script: String? = null
}

@InvokeArg
class VisionRecognizeTextArgs {
    var image: ImageSourceArgs? = null
    var options: OcrOptionsArgs? = null
}

@InvokeArg
class BarcodeOptionsArgs {
    var formats: Array<String>? = null
}

@InvokeArg
class VisionDetectBarcodesArgs {
    var image: ImageSourceArgs? = null
    var options: BarcodeOptionsArgs? = null
}

@InvokeArg
class FaceOptionsArgs {
    var detectLandmarks: Boolean = false
    var classifyAttributes: Boolean = false
}

@InvokeArg
class VisionDetectFacesArgs {
    var image: ImageSourceArgs? = null
    var options: FaceOptionsArgs? = null
}

@InvokeArg
class ClassificationOptionsArgs {
    var maxResults: Int? = null
    var minConfidence: Float? = null
}

@InvokeArg
class VisionClassifyImageArgs {
    var image: ImageSourceArgs? = null
    var options: ClassificationOptionsArgs? = null
}

@InvokeArg
class TextIdentifyLanguageArgs {
    var text: String = ""
}

@InvokeArg
class TextCheckTranslationAvailabilityArgs {
    var from: String = ""
    var to: String = ""
}

// Codes must match `Error::code()` in crates/device-ai/src/error.rs.
private object ErrorCode {
    const val FEATURE_NOT_AVAILABLE = "FEATURE_NOT_AVAILABLE"
    const val PERMISSION_DENIED = "PERMISSION_DENIED"
    const val SPEECH_RECOGNITION_FAILED = "SPEECH_RECOGNITION_FAILED"
    const val SPEECH_SYNTHESIS_FAILED = "SPEECH_SYNTHESIS_FAILED"
    const val LANGUAGE_NOT_SUPPORTED = "LANGUAGE_NOT_SUPPORTED"
    const val NO_SPEECH_DETECTED = "NO_SPEECH_DETECTED"
    const val IMAGE_PROCESSING_FAILED = "IMAGE_PROCESSING_FAILED"
    const val INVALID_IMAGE_DATA = "INVALID_IMAGE_DATA"
    const val TEXT_PROCESSING_FAILED = "TEXT_PROCESSING_FAILED"
    const val INVALID_ARGUMENTS = "INVALID_ARGUMENTS"
}

private const val MICROPHONE_PERMISSION = "microphone"
private const val MAX_RECOGNITION_RESULTS = 5
private const val MAX_RECOGNITION_ALTERNATIVES = 3
private const val MAX_LANGUAGE_ALTERNATIVES = 4
private const val DEFAULT_MAX_CLASSIFICATIONS = 10
private const val DEFAULT_MIN_CLASSIFICATION_CONFIDENCE = 0.5f

private val BARCODE_FORMAT_NAMES: Map<Int, String> = mapOf(
    Barcode.FORMAT_QR_CODE to "qr_code",
    Barcode.FORMAT_AZTEC to "aztec",
    Barcode.FORMAT_CODE_128 to "code_128",
    Barcode.FORMAT_CODE_39 to "code_39",
    Barcode.FORMAT_CODE_93 to "code_93",
    Barcode.FORMAT_CODABAR to "codabar",
    Barcode.FORMAT_DATA_MATRIX to "data_matrix",
    Barcode.FORMAT_EAN_13 to "ean_13",
    Barcode.FORMAT_EAN_8 to "ean_8",
    Barcode.FORMAT_ITF to "itf",
    Barcode.FORMAT_PDF417 to "pdf417",
    Barcode.FORMAT_UPC_A to "upc_a",
    Barcode.FORMAT_UPC_E to "upc_e",
)

private val BARCODE_FORMAT_CODES: Map<String, Int> =
    BARCODE_FORMAT_NAMES.entries.associate { (code, name) -> name to code }

/**
 * The recognition service omits the scores, or reports -1 for a result, when it has no
 * confidence. Returns null in both cases so the field is left out of the response.
 */
internal fun recognitionConfidence(scores: FloatArray?, index: Int): Float? {
    return scores?.getOrNull(index)?.takeIf { it >= 0f }?.coerceAtMost(1f)
}

internal fun barcodeFormatName(format: Int): String {
    return BARCODE_FORMAT_NAMES[format] ?: "unknown"
}

/**
 * Converts a pixel rectangle to a box relative to the image size, clipped to the image.
 * ML Kit reports face boxes that extend past the image edges, and the Rust contract
 * promises coordinates in 0..1.
 */
internal fun normalizedBox(
    left: Int,
    top: Int,
    right: Int,
    bottom: Int,
    imageWidth: Int,
    imageHeight: Int,
): Map<String, Float> {
    val x1 = normalizedCoordinate(left.toFloat(), imageWidth)
    val y1 = normalizedCoordinate(top.toFloat(), imageHeight)
    val x2 = normalizedCoordinate(right.toFloat(), imageWidth)
    val y2 = normalizedCoordinate(bottom.toFloat(), imageHeight)
    return mapOf("x" to x1, "y" to y1, "width" to x2 - x1, "height" to y2 - y1)
}

internal fun normalizedPoint(x: Float, y: Float, imageWidth: Int, imageHeight: Int): Map<String, Float> {
    return mapOf(
        "x" to normalizedCoordinate(x, imageWidth),
        "y" to normalizedCoordinate(y, imageHeight),
    )
}

private fun normalizedCoordinate(value: Float, size: Int): Float {
    return (value / size.coerceAtLeast(1)).coerceIn(0f, 1f)
}

/**
 * Rotates and mirrors a decoded bitmap so it matches its EXIF orientation. Detectors then
 * see the image upright, and the coordinates they return refer to the upright image.
 */
private fun uprightBitmap(bitmap: Bitmap, orientation: Int): Bitmap {
    val matrix = Matrix()

    when (orientation) {
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.setScale(-1f, 1f)
        ExifInterface.ORIENTATION_ROTATE_180 -> matrix.setRotate(180f)
        ExifInterface.ORIENTATION_FLIP_VERTICAL -> {
            matrix.setRotate(180f)
            matrix.postScale(-1f, 1f)
        }
        ExifInterface.ORIENTATION_TRANSPOSE -> {
            matrix.setRotate(90f)
            matrix.postScale(-1f, 1f)
        }
        ExifInterface.ORIENTATION_ROTATE_90 -> matrix.setRotate(90f)
        ExifInterface.ORIENTATION_TRANSVERSE -> {
            matrix.setRotate(-90f)
            matrix.postScale(-1f, 1f)
        }
        ExifInterface.ORIENTATION_ROTATE_270 -> matrix.setRotate(-90f)
        else -> return bitmap
    }

    val upright = Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
    if (upright !== bitmap) {
        bitmap.recycle()
    }
    return upright
}

private fun readExifOrientation(bytes: ByteArray): Int {
    return ExifInterface(ByteArrayInputStream(bytes))
        .getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
}

/**
 * Tauri drops the `data` argument of a native rejection, so details travel in the message
 * as `{"message": ..., "details": {...}}`, which the Rust bridge parses.
 */
private fun Invoke.rejectWith(code: String, message: String, details: Map<String, String> = emptyMap()) {
    if (details.isEmpty()) {
        reject(message, code)
        return
    }

    val envelope = JSONObject()
        .put("message", message)
        .put("details", JSONObject(details))
    reject(envelope.toString(), code)
}

/**
 * Responses are plain Kotlin maps and lists resolved through Jackson. `org.json` objects
 * cannot be nested in them: Tauri's mapper serializes their private fields.
 */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.RECORD_AUDIO], alias = MICROPHONE_PERMISSION),
    ],
)
class DeviceAiPlugin(private val activity: Activity) : Plugin(activity) {
    // Only read or written on the main thread.
    private var speechRecognizer: SpeechRecognizer? = null
    private var textToSpeech: TextToSpeech? = null
    // The engine initializes asynchronously, and apps call it right after launch, so calls
    // that arrive first wait for the status. Both are guarded by `ttsWaiters`.
    private var ttsStatus: Int? = null
    private val ttsWaiters = mutableListOf<() -> Unit>()

    override fun load(webView: android.webkit.WebView) {
        super.load(webView)

        textToSpeech = TextToSpeech(activity) { status ->
            val waiters = synchronized(ttsWaiters) {
                ttsStatus = status
                ttsWaiters.toList().also { ttsWaiters.clear() }
            }
            waiters.forEach { it() }
        }
    }

    private fun withTextToSpeech(invoke: Invoke, action: (TextToSpeech) -> Unit) {
        val run = {
            val tts = textToSpeech
            if (ttsStatus == TextToSpeech.SUCCESS && tts != null) {
                action(tts)
            } else {
                invoke.rejectWith(ErrorCode.SPEECH_SYNTHESIS_FAILED, "Text-to-speech failed to initialize")
            }
        }

        synchronized(ttsWaiters) {
            if (ttsStatus == null) {
                ttsWaiters.add(run)
                return
            }
        }
        run()
    }

    // MARK: - Capabilities

    @Command
    fun getCapabilities(invoke: Invoke) {
        val onDevice = featureStatus(available = true, onDevice = true)
        val unavailable = featureStatus(available = false, onDevice = false)

        invoke.resolveObject(
            mapOf(
                // The default recognition service may send audio to a server.
                "speechRecognition" to featureStatus(
                    available = SpeechRecognizer.isRecognitionAvailable(activity),
                    onDevice = false,
                    requiresPermission = true,
                ),
                "speechSynthesis" to featureStatus(
                    available = !textToSpeech?.engines.isNullOrEmpty(),
                    onDevice = true,
                ),
                "textRecognition" to onDevice,
                "barcodeDetection" to onDevice,
                "faceDetection" to onDevice,
                "imageClassification" to onDevice,
                "languageIdentification" to onDevice,
                "translation" to unavailable,
                "languageModel" to unavailable,
            ),
        )
    }

    private fun featureStatus(
        available: Boolean,
        onDevice: Boolean,
        requiresPermission: Boolean = false,
    ): Map<String, Boolean> {
        return mapOf(
            "available" to available,
            "onDevice" to onDevice,
            "requiresPermission" to requiresPermission,
        )
    }

    // MARK: - Speech Recognition

    @Command
    fun speechRecognize(invoke: Invoke) {
        val audioSource = invoke.parseArgs(SpeechRecognizeArgs::class.java).options?.audioSource

        if (audioSource != null && audioSource != "microphone") {
            invoke.rejectWith(
                ErrorCode.FEATURE_NOT_AVAILABLE,
                "Android can only recognize speech from the microphone",
                mapOf("feature" to "speechRecognition"),
            )
            return
        }

        if (!SpeechRecognizer.isRecognitionAvailable(activity)) {
            invoke.rejectWith(
                ErrorCode.FEATURE_NOT_AVAILABLE,
                "Speech recognition is not available on this device",
                mapOf("feature" to "speechRecognition"),
            )
            return
        }

        if (getPermissionState(MICROPHONE_PERMISSION) == PermissionState.GRANTED) {
            startSpeechRecognition(invoke)
        } else {
            requestPermissionForAlias(MICROPHONE_PERMISSION, invoke, "onMicrophonePermissionResult")
        }
    }

    @PermissionCallback
    private fun onMicrophonePermissionResult(invoke: Invoke) {
        if (getPermissionState(MICROPHONE_PERMISSION) == PermissionState.GRANTED) {
            startSpeechRecognition(invoke)
        } else {
            invoke.rejectWith(
                ErrorCode.PERMISSION_DENIED,
                "Microphone permission was denied",
                mapOf("permission" to MICROPHONE_PERMISSION),
            )
        }
    }

    private fun startSpeechRecognition(invoke: Invoke) {
        val options = invoke.parseArgs(SpeechRecognizeArgs::class.java).options
        val language = options?.language ?: Locale.getDefault().toLanguageTag()

        // One-shot recognition returns a single final result, so `continuous` and
        // `interimResults` have no effect here.
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, MAX_RECOGNITION_RESULTS)
        }

        activity.runOnUiThread {
            if (speechRecognizer != null) {
                invoke.rejectWith(
                    ErrorCode.SPEECH_RECOGNITION_FAILED,
                    "Speech recognition is already in progress",
                )
                return@runOnUiThread
            }

            val recognizer = SpeechRecognizer.createSpeechRecognizer(activity)
            speechRecognizer = recognizer
            recognizer.setRecognitionListener(SpeechRecognitionListener(invoke, recognizer, language))
            recognizer.startListening(intent)
        }
    }

    private fun releaseSpeechRecognizer(recognizer: SpeechRecognizer) {
        recognizer.destroy()
        if (speechRecognizer === recognizer) {
            speechRecognizer = null
        }
    }

    private inner class SpeechRecognitionListener(
        private val invoke: Invoke,
        private val recognizer: SpeechRecognizer,
        private val language: String,
    ) : RecognitionListener {
        // Some recognition services report an error after they have delivered results.
        private var finished = false

        override fun onReadyForSpeech(params: Bundle?) {}
        override fun onBeginningOfSpeech() {}
        override fun onRmsChanged(rmsdB: Float) {}
        override fun onBufferReceived(buffer: ByteArray?) {}
        override fun onEndOfSpeech() {}
        override fun onPartialResults(partialResults: Bundle?) {}
        override fun onEvent(eventType: Int, params: Bundle?) {}

        override fun onError(error: Int) {
            if (finish()) {
                rejectRecognitionError(error)
            }
        }

        override fun onResults(results: Bundle?) {
            if (!finish()) {
                return
            }

            val matches = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
            val scores = results?.getFloatArray(SpeechRecognizer.CONFIDENCE_SCORES)

            if (matches.isNullOrEmpty()) {
                invoke.rejectWith(ErrorCode.NO_SPEECH_DETECTED, "No speech was detected")
                return
            }

            val transcriptAt = { index: Int ->
                listOfNotNull(
                    "text" to matches[index],
                    recognitionConfidence(scores, index)?.let { "confidence" to it },
                ).toMap()
            }
            val alternativeCount = minOf(matches.size - 1, MAX_RECOGNITION_ALTERNATIVES)

            invoke.resolveObject(
                transcriptAt(0) + mapOf(
                    "isFinal" to true,
                    "alternatives" to (1..alternativeCount).map(transcriptAt),
                ),
            )
        }

        private fun finish(): Boolean {
            if (finished) {
                return false
            }
            finished = true
            releaseSpeechRecognizer(recognizer)
            return true
        }

        private fun rejectRecognitionError(error: Int) {
            when (error) {
                SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT ->
                    invoke.rejectWith(ErrorCode.NO_SPEECH_DETECTED, "No speech was detected")
                SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS ->
                    invoke.rejectWith(
                        ErrorCode.PERMISSION_DENIED,
                        "Microphone permission was denied",
                        mapOf("permission" to MICROPHONE_PERMISSION),
                    )
                SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE ->
                    invoke.rejectWith(
                        ErrorCode.LANGUAGE_NOT_SUPPORTED,
                        "Speech recognition does not support $language",
                        mapOf("language" to language),
                    )
                else -> invoke.rejectWith(ErrorCode.SPEECH_RECOGNITION_FAILED, recognitionErrorMessage(error))
            }
        }

        private fun recognitionErrorMessage(error: Int): String {
            return when (error) {
                SpeechRecognizer.ERROR_AUDIO -> "Audio recording error"
                SpeechRecognizer.ERROR_CLIENT -> "Client side error"
                SpeechRecognizer.ERROR_NETWORK -> "Network error"
                SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> "Network timeout"
                SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> "Recognition service busy"
                SpeechRecognizer.ERROR_SERVER -> "Server error"
                else -> "Speech recognition failed with error $error"
            }
        }
    }

    @Command
    fun speechRecognizeStart(invoke: Invoke) {
        rejectStreamingRecognition(invoke)
    }

    @Command
    fun speechRecognizeStop(invoke: Invoke) {
        rejectStreamingRecognition(invoke)
    }

    private fun rejectStreamingRecognition(invoke: Invoke) {
        invoke.rejectWith(
            ErrorCode.FEATURE_NOT_AVAILABLE,
            "Streaming speech recognition is not available on Android",
            mapOf("feature" to "speechRecognition"),
        )
    }

    // MARK: - Speech Synthesis

    @Command
    fun speechSynthesize(invoke: Invoke) {
        val args = invoke.parseArgs(SpeechSynthesizeArgs::class.java)
        withTextToSpeech(invoke) { tts -> speak(invoke, tts, args) }
    }

    private fun speak(invoke: Invoke, tts: TextToSpeech, args: SpeechSynthesizeArgs) {
        val options = args.options
        // The engine is shared, so every option is set on each call. Otherwise a call
        // without options would keep the previous call's settings.
        val voice = options?.voice?.let { voiceID -> tts.voices?.find { it.name == voiceID } } ?: tts.defaultVoice
        if (voice != null) {
            tts.voice = voice
        }
        tts.setSpeechRate(options?.rate ?: 1f)
        tts.setPitch(options?.pitch ?: 1f)

        val params = Bundle()
        options?.volume?.let { volume ->
            params.putFloat(TextToSpeech.Engine.KEY_PARAM_VOLUME, volume.coerceIn(0f, 1f))
        }

        val result = tts.speak(args.text, TextToSpeech.QUEUE_FLUSH, params, "utterance_${System.currentTimeMillis()}")

        if (result == TextToSpeech.SUCCESS) {
            invoke.resolve()
        } else {
            invoke.rejectWith(ErrorCode.SPEECH_SYNTHESIS_FAILED, "Failed to speak text")
        }
    }

    @Command
    fun speechGetVoices(invoke: Invoke) {
        withTextToSpeech(invoke) { tts -> resolveVoices(invoke, tts) }
    }

    private fun resolveVoices(invoke: Invoke, tts: TextToSpeech) {
        val defaultVoice = tts.defaultVoice
        val voices = tts.voices.orEmpty().map { voice ->
            mapOf(
                "id" to voice.name,
                "name" to voice.name,
                "language" to voice.locale.toLanguageTag(),
                "isDefault" to (voice == defaultVoice),
                "quality" to if (voice.quality >= Voice.QUALITY_HIGH) "enhanced" else "default",
            )
        }

        invoke.resolveObject(voices)
    }

    // MARK: - Vision

    /**
     * Creates an ML Kit [TextRecognizer] for the requested script.
     *
     * Latin is always available. Other scripts need the host app to declare the matching
     * ML Kit dependency, so their options are loaded by name: a direct reference would make
     * R8 fail in host apps without it. Returns null when the dependency is absent. The
     * consumer ProGuard rules keep the loaded classes.
     */
    private fun createOcrRecognizer(script: String?): TextRecognizer? {
        val builderClassName = when (script?.lowercase()) {
            "japanese" -> "com.google.mlkit.vision.text.japanese.JapaneseTextRecognizerOptions\$Builder"
            "chinese" -> "com.google.mlkit.vision.text.chinese.ChineseTextRecognizerOptions\$Builder"
            "korean" -> "com.google.mlkit.vision.text.korean.KoreanTextRecognizerOptions\$Builder"
            "devanagari" -> "com.google.mlkit.vision.text.devanagari.DevanagariTextRecognizerOptions\$Builder"
            else -> return TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS)
        }

        val builderClass = try {
            Class.forName(builderClassName)
        } catch (e: ClassNotFoundException) {
            return null
        }

        val builder = builderClass.getConstructor().newInstance()
        val options = builderClass.getMethod("build").invoke(builder) as TextRecognizerOptionsInterface
        return TextRecognition.getClient(options)
    }

    @Command
    fun visionRecognizeText(invoke: Invoke) {
        val args = invoke.parseArgs(VisionRecognizeTextArgs::class.java)

        val inputImage = loadInputImage(args.image)
        if (inputImage == null) {
            invoke.rejectWith(ErrorCode.INVALID_IMAGE_DATA, "Failed to load image")
            return
        }

        val script = args.options?.script
        val recognizer = try {
            createOcrRecognizer(script)
        } catch (e: ReflectiveOperationException) {
            invoke.rejectWith(
                ErrorCode.IMAGE_PROCESSING_FAILED,
                "Failed to create the '$script' text recognizer: ${e.message}",
            )
            return
        }

        if (recognizer == null) {
            invoke.rejectWith(
                ErrorCode.FEATURE_NOT_AVAILABLE,
                "OCR script '$script' requires the ML Kit dependency " +
                    "'com.google.mlkit:text-recognition-${script?.lowercase()}'. Add it to your app's build.gradle.kts.",
                mapOf("feature" to "textRecognition"),
            )
            return
        }

        recognizer.process(inputImage)
            .addOnSuccessListener { visionText ->
                // Text blocks have no confidence in ML Kit, so `confidence` is omitted.
                val blocks = visionText.textBlocks.map { block ->
                    mapOf(
                        "text" to block.text,
                        "boundingBox" to boxOf(block.boundingBox, inputImage),
                        "lines" to block.lines.map { line ->
                            mapOf("text" to line.text, "boundingBox" to boxOf(line.boundingBox, inputImage))
                        },
                    )
                }

                invoke.resolveObject(mapOf("text" to visionText.text, "blocks" to blocks))
            }
            .addOnFailureListener { e ->
                invoke.rejectWith(ErrorCode.IMAGE_PROCESSING_FAILED, e.message ?: "Text recognition failed")
            }
            .addOnCompleteListener { recognizer.close() }
    }

    @Command
    fun visionDetectBarcodes(invoke: Invoke) {
        val args = invoke.parseArgs(VisionDetectBarcodesArgs::class.java)

        val inputImage = loadInputImage(args.image)
        if (inputImage == null) {
            invoke.rejectWith(ErrorCode.INVALID_IMAGE_DATA, "Failed to load image")
            return
        }

        val requestedFormats = args.options?.formats.orEmpty()
        val formatCodes = requestedFormats.mapNotNull { BARCODE_FORMAT_CODES[it] }
        if (requestedFormats.isNotEmpty() && formatCodes.isEmpty()) {
            invoke.rejectWith(
                ErrorCode.INVALID_ARGUMENTS,
                "None of the requested barcode formats can be detected: ${requestedFormats.joinToString()}",
            )
            return
        }

        val scanner = if (formatCodes.isEmpty()) {
            BarcodeScanning.getClient()
        } else {
            BarcodeScanning.getClient(
                BarcodeScannerOptions.Builder()
                    .setBarcodeFormats(formatCodes[0], *formatCodes.drop(1).toIntArray())
                    .build(),
            )
        }

        scanner.process(inputImage)
            .addOnSuccessListener { barcodes ->
                invoke.resolveObject(
                    barcodes.map { barcode ->
                        mapOf(
                            "format" to barcodeFormatName(barcode.format),
                            "rawValue" to (barcode.rawValue ?: ""),
                            "boundingBox" to boxOf(barcode.boundingBox, inputImage),
                        )
                    },
                )
            }
            .addOnFailureListener { e ->
                invoke.rejectWith(ErrorCode.IMAGE_PROCESSING_FAILED, e.message ?: "Barcode detection failed")
            }
            .addOnCompleteListener { scanner.close() }
    }

    @Command
    fun visionDetectFaces(invoke: Invoke) {
        val args = invoke.parseArgs(VisionDetectFacesArgs::class.java)

        val inputImage = loadInputImage(args.image)
        if (inputImage == null) {
            invoke.rejectWith(ErrorCode.INVALID_IMAGE_DATA, "Failed to load image")
            return
        }

        val detectLandmarks = args.options?.detectLandmarks ?: false
        val classifyAttributes = args.options?.classifyAttributes ?: false

        // On an Android 16 emulator, accurate mode missed the face in the demo's Mona Lisa
        // sample at 5 of 6 image sizes. Fast mode found it at every size.
        val optionsBuilder = FaceDetectorOptions.Builder()
            .setPerformanceMode(FaceDetectorOptions.PERFORMANCE_MODE_FAST)

        if (detectLandmarks) {
            optionsBuilder.setLandmarkMode(FaceDetectorOptions.LANDMARK_MODE_ALL)
        }

        if (classifyAttributes) {
            optionsBuilder.setClassificationMode(FaceDetectorOptions.CLASSIFICATION_MODE_ALL)
        }

        val detector = FaceDetection.getClient(optionsBuilder.build())
        val landmarkNames = mapOf(
            FaceLandmark.LEFT_EYE to "leftEye",
            FaceLandmark.RIGHT_EYE to "rightEye",
            FaceLandmark.NOSE_BASE to "nose",
            FaceLandmark.MOUTH_LEFT to "mouthLeft",
            FaceLandmark.MOUTH_RIGHT to "mouthRight",
        )

        detector.process(inputImage)
            .addOnSuccessListener { faces ->
                val faceList = faces.map { face ->
                    val faceMap = mutableMapOf<String, Any>(
                        "boundingBox" to boxOf(face.boundingBox, inputImage),
                        // ML Kit reports Euler angles in degrees.
                        "rollAngle" to face.headEulerAngleZ,
                        "yawAngle" to face.headEulerAngleY,
                    )

                    if (detectLandmarks) {
                        faceMap["landmarks"] = landmarkNames.entries.mapNotNull { (type, name) ->
                            face.getLandmark(type)?.position?.let { position ->
                                name to normalizedPoint(position.x, position.y, inputImage.width, inputImage.height)
                            }
                        }.toMap()
                    }

                    if (classifyAttributes) {
                        faceMap["attributes"] = listOfNotNull(
                            face.smilingProbability?.let { "smilingProbability" to it },
                            face.leftEyeOpenProbability?.let { "leftEyeOpenProbability" to it },
                            face.rightEyeOpenProbability?.let { "rightEyeOpenProbability" to it },
                        ).toMap()
                    }

                    faceMap
                }

                invoke.resolveObject(faceList)
            }
            .addOnFailureListener { e ->
                invoke.rejectWith(ErrorCode.IMAGE_PROCESSING_FAILED, e.message ?: "Face detection failed")
            }
            .addOnCompleteListener { detector.close() }
    }

    @Command
    fun visionClassifyImage(invoke: Invoke) {
        val args = invoke.parseArgs(VisionClassifyImageArgs::class.java)

        val inputImage = loadInputImage(args.image)
        if (inputImage == null) {
            invoke.rejectWith(ErrorCode.INVALID_IMAGE_DATA, "Failed to load image")
            return
        }

        val maxResults = args.options?.maxResults ?: DEFAULT_MAX_CLASSIFICATIONS
        val minConfidence = args.options?.minConfidence ?: DEFAULT_MIN_CLASSIFICATION_CONFIDENCE

        val options = ImageLabelerOptions.Builder()
            .setConfidenceThreshold(minConfidence)
            .build()

        val labeler = ImageLabeling.getClient(options)

        labeler.process(inputImage)
            .addOnSuccessListener { labels ->
                invoke.resolveObject(
                    labels.take(maxResults).map { label ->
                        mapOf("identifier" to label.text, "confidence" to label.confidence)
                    },
                )
            }
            .addOnFailureListener { e ->
                invoke.rejectWith(ErrorCode.IMAGE_PROCESSING_FAILED, e.message ?: "Image classification failed")
            }
            .addOnCompleteListener { labeler.close() }
    }

    // MARK: - Vision Helpers

    private fun loadInputImage(source: ImageSourceArgs?): InputImage? {
        val base64 = source?.base64
        val filePath = source?.filePath
        val bytes = try {
            when {
                base64 != null -> Base64.decode(base64, Base64.DEFAULT)
                filePath != null -> File(filePath).readBytes()
                else -> source?.bytes
            }
        } catch (e: IllegalArgumentException) {
            null
        } catch (e: IOException) {
            null
        } ?: return null

        val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
        val orientation = try {
            readExifOrientation(bytes)
        } catch (e: IOException) {
            ExifInterface.ORIENTATION_NORMAL
        }

        return InputImage.fromBitmap(uprightBitmap(bitmap, orientation), 0)
    }

    /**
     * ML Kit may return no bounding box. Rust requires one, so a missing box is reported as
     * an empty box at the origin.
     */
    private fun boxOf(rect: Rect?, image: InputImage): Map<String, Float> {
        if (rect == null) {
            return normalizedBox(0, 0, 0, 0, image.width, image.height)
        }
        return normalizedBox(rect.left, rect.top, rect.right, rect.bottom, image.width, image.height)
    }

    // MARK: - Text Processing

    @Command
    fun textIdentifyLanguage(invoke: Invoke) {
        val args = invoke.parseArgs(TextIdentifyLanguageArgs::class.java)

        val languageIdentifier = LanguageIdentification.getClient()

        languageIdentifier.identifyPossibleLanguages(args.text)
            .addOnSuccessListener { identifiedLanguages ->
                if (identifiedLanguages.isEmpty()) {
                    invoke.rejectWith(ErrorCode.TEXT_PROCESSING_FAILED, "Could not identify the language")
                    return@addOnSuccessListener
                }

                val topLanguage = identifiedLanguages.first()
                val alternatives = identifiedLanguages.drop(1).take(MAX_LANGUAGE_ALTERNATIVES).map { language ->
                    mapOf("language" to language.languageTag, "confidence" to language.confidence)
                }

                invoke.resolveObject(
                    mapOf(
                        "language" to topLanguage.languageTag,
                        "confidence" to topLanguage.confidence,
                        "alternatives" to alternatives,
                    ),
                )
            }
            .addOnFailureListener { e ->
                invoke.rejectWith(ErrorCode.TEXT_PROCESSING_FAILED, e.message ?: "Language identification failed")
            }
            .addOnCompleteListener { languageIdentifier.close() }
    }

    @Command
    fun textCheckTranslationAvailability(invoke: Invoke) {
        val args = invoke.parseArgs(TextCheckTranslationAvailabilityArgs::class.java)
        invoke.resolveObject(
            mapOf(
                "status" to "unsupported",
                "sourceLanguage" to args.from,
                "targetLanguage" to args.to,
            ),
        )
    }

    @Command
    fun textTranslate(invoke: Invoke) {
        invoke.rejectWith(
            ErrorCode.FEATURE_NOT_AVAILABLE,
            "Translation is not available on Android",
            mapOf("feature" to "translation"),
        )
    }

    override fun onDestroy(activity: AppCompatActivity) {
        super.onDestroy(activity)
        speechRecognizer?.destroy()
        speechRecognizer = null
        textToSpeech?.shutdown()
    }
}
