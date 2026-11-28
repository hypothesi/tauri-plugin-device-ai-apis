import Vision
import XCTest
@testable import tauri_plugin_device_ai_apis

final class VisionResultMappingTests: XCTestCase {
    func testBoundingBoxUsesTopLeftOrigin() {
        let visionBox = CGRect(x: 0.25, y: 0.75, width: 0.5, height: 0.125)

        let box = topLeftBoundingBox(fromVision: visionBox)

        XCTAssertEqual(box, BoundingBox(x: 0.25, y: 0.125, width: 0.5, height: 0.125))
    }

    func testEan13WithLeadingZeroIsReportedAsUpcA() {
        let upcA = barcodeFormatAndValue(symbology: .ean13, payload: "0036000291452")
        let ean13 = barcodeFormatAndValue(symbology: .ean13, payload: "4006381333931")

        XCTAssertEqual(upcA.format, "upc_a")
        XCTAssertEqual(upcA.rawValue, "036000291452")
        XCTAssertEqual(ean13.format, "ean_13")
        XCTAssertEqual(ean13.rawValue, "4006381333931")
    }

    func testUnmappedSymbologyIsUnknown() {
        let result = barcodeFormatAndValue(symbology: .gs1DataBar, payload: "0101234567890128")

        XCTAssertEqual(result.format, "unknown")
    }
}
