package com.hypothesi.device_ai_apis

import com.google.mlkit.vision.barcode.common.Barcode
import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceAiPluginTest {
    @Test
    fun normalizedBox_clipsAFaceThatExtendsPastTheImageEdge() {
        val box = normalizedBox(left = -50, top = 100, right = 150, bottom = 300, imageWidth = 400, imageHeight = 800)

        assertEquals(mapOf("x" to 0f, "y" to 0.125f, "width" to 0.375f, "height" to 0.25f), box)
    }

    @Test
    fun barcodeFormatName_reportsUnrecognizedFormatsAsUnknown() {
        val names = listOf(Barcode.FORMAT_EAN_13, Barcode.FORMAT_UNKNOWN).map(::barcodeFormatName)

        assertEquals(listOf("ean_13", "unknown"), names)
    }

    @Test
    fun recognitionConfidence_omitsScoresTheServiceMarksAsUnavailable() {
        val scores = floatArrayOf(0.82f, -1f)

        val confidences = listOf(0, 1, 2).map { index -> recognitionConfidence(scores, index) }

        assertEquals(listOf(0.82f, null, null), confidences)
    }
}
