# Requirements: Signature Images

The user places a scanned handwritten signature on a page.
This is a visual signature. Cryptographic signing (PAdES) is out of scope for v1 (see [ASSUMPTIONS.md](../../ASSUMPTIONS.md#scope)).
REQ-SIG-140 records the later extension. The [architecture](../plan/architecture.md#17-signature-extension-point) keeps the extension point open.
See the [index](index.md) for the glossary, fields, and fixtures.

---

### REQ-SIG-10: Import image
- **Description:** When the user imports a PNG or JPEG file as a signature, the application shall create a signature image from it.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit. `signature-photo.jpg`.

### REQ-SIG-20: Remove background
- **Description:** When the application creates a signature image, the application shall make background pixels transparent so that at least 98 % of background pixels and at most 5 % of ink pixels in the reference mask become transparent.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit. `signature-photo.jpg` with `signature-photo.mask.png`.

### REQ-SIG-30: Adjust threshold
- **Description:** When the user changes the background threshold, the application shall update the preview of the signature image within 200 ms.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `signature-photo.jpg`.

### REQ-SIG-40: Crop to ink
- **Description:** When the application creates a signature image, the application shall crop the image to the ink bounds plus a margin of 2 % of the image width.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit. `signature-photo.jpg`.

### REQ-SIG-50: Recolor ink
- **Description:** Where the user selects an ink color, the application shall draw all ink pixels in that color and keep their transparency.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Planned
- **Verification:** Unit. `signature-photo.jpg`.

### REQ-SIG-60: Signature library
- **Description:** When the user saves a signature image, the application shall store it in the signature library for later use.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Integration. `signature-photo.jpg`.

### REQ-SIG-70: Delete from library
- **Description:** When the user deletes a signature image from the library, the application shall remove its file from the device.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Integration. `signature-photo.jpg`.

### REQ-SIG-80: Library stays local
- **Description:** The application shall store the signature library only in the user configuration folder with read access for the current user only.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration on macOS and Linux. Inspection on Windows.

### REQ-SIG-90: Place signature
- **Description:** When the user picks a signature image and clicks on a page, the application shall place the image at that point.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** E2E. `acroform.pdf`, `signature-photo.jpg`.

### REQ-SIG-100: Move and resize with fixed aspect ratio
- **Description:** When the user resizes a placed signature image, the application shall keep its aspect ratio.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit. No fixture.

### REQ-SIG-110: Visible in other viewers
- **Description:** The application shall save a placed signature image as a `Stamp` annotation with an image appearance stream.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration with a pdf.js render. `acroform.pdf`.

### REQ-SIG-120: Not a digital signature
- **Description:** When the user places a signature image for the first time in a session, the application shall state that the image is not a digital signature.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** E2E. `acroform.pdf`.

### REQ-SIG-130: Keep digital signatures valid
- **Description:** If a document contains a digital signature, then the application shall save edits as an incremental save and warn before any action that needs a full rewrite.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration with signature validation. `signed.pdf`.

## Later

### REQ-SIG-140: PAdES signing (later)
- **Description:** Where a signing crate implements the `SignatureProvider` port, the application shall sign a signature field with a PAdES signature in an incremental save that covers the byte range of the signed revision.
- **Type:** Functional (ISO 25010: Security)
- **Priority:** COULD
- **Status:** Planned
- **Verification:** External with a PAdES validator. `acroform.pdf`.
