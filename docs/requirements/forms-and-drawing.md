# Requirements: Forms and Drawing

AcroForm filling, free text boxes, rectangles, and ellipses.
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Forms

### REQ-FRM-10: Fill text fields
- **Description:** When the user types into a text field of an AcroForm, the application shall set the value of that field.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-FRM-20: Check boxes and radio buttons
- **Description:** When the user activates a check box or a radio button, the application shall toggle the check box or select the radio button and clear the other buttons of its group.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-FRM-30: Choice fields
- **Description:** When the user picks an option in a combo box or a list box, the application shall set the value of that field.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-FRM-40: Tab order
- **Description:** When the user presses Tab in a form field, the application shall move the focus to the next field in the tab order of the page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `acroform.pdf`.

### REQ-FRM-50: Visible values in other viewers
- **Description:** When the application saves form values, the application shall write `/V` and a new normal appearance stream `/AP /N` for each changed field.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the PDF writer. The tests read `/V` and `/AP /N` of a text field and a choice field. The check box test reads `/V` and `/AS` and keeps the existing `/AP /N`. No pdf.js render.

### REQ-FRM-60: XFA notice
- **Description:** If a document contains an XFA form, then the application shall show a notice that XFA forms are not supported.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `xfa-stub.pdf`: the engine reports `DocInfo.xfa`. Unit. `App.test.tsx` shows the banner only when `xfa` is set.

### REQ-FRM-70: Reset form
- **Description:** When the user runs `form.reset`, the application shall set every field to its default value.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Integration. `acroform.pdf`.

### REQ-FRM-80: Flatten form
- **Description:** When the user runs `form.flatten`, the application shall draw each field appearance into the page content and remove the fields.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Golden. `acroform.pdf`.

## Free text

### REQ-FRM-90: Create free text
- **Description:** When the user runs `freetext` and clicks on a page, the application shall create a free text box at that point and start text entry.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the page component. Tool is `freetext`. The user drags a box. No fixture.

### REQ-FRM-100: Free text style
- **Description:** The application shall let the user set text color when creating a free text box, and set font size and border color of an existing free text box by restyling it.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-FRM-110: German characters in free text
- **Description:** The application shall show and save free text with the characters of the German alphabet, including umlauts and ß.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the annotation writer. The test checks the bytes of `/Contents` and of the appearance stream. No fixture.

## Shapes

### REQ-FRM-120: Rectangle
- **Description:** When the user runs `rect` and drags on a page, the application shall create a rectangle that spans the drag area.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the page component. Tool is `rect`. No fixture.

### REQ-FRM-130: Ellipse
- **Description:** When the user runs `ellipse` and drags on a page, the application shall create an ellipse inside the drag area.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the page component. Tool is `ellipse`. No fixture.

### REQ-FRM-140: Shape style
- **Description:** The application shall let the user set stroke color, stroke width, and opacity when creating a shape, and set fill color or no fill of an existing shape by restyling it.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Golden. `multipage.pdf`.

### REQ-FRM-150: Move, resize, delete
- **Description:** The application shall let the user move, resize, and delete free text boxes and shapes.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `annotated-foreign.pdf`.

### REQ-FRM-160: Freehand ink
- **Description:** When the user runs `ink` and drags on a page, the application shall create an ink annotation along the pointer path.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit on the page component. Tool is `ink`. No fixture.

### REQ-FRM-170: Standard objects
- **Description:** The application shall save free text boxes and shapes as `FreeText`, `Square`, and `Circle` annotations with appearance streams.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the annotation writer. The test checks Subtype and `/AP`. No `qpdf` check and no pdf.js render.

### REQ-FRM-180: Undo and redo
- **Description:** When the user runs `undo` or `redo`, the application shall revert or repeat the last form or drawing edit.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the edit commands in `src-tauri`. No fixture.

## AcroForm conformance

### REQ-FRM-190: NeedAppearances handling
- **Description:** If the AcroForm dictionary sets `/NeedAppearances true`, then the application shall build appearance streams for all fields on load for display and write appearance streams for all fields on save.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `acroform-needappearances.pdf`: text and choice appearances exist after load and after save. `acroform-buttons-needappearances.pdf`: check box, radio and push button appearances exist after load. Check box and radio toggle after save. No `pdftoppm` render in CI.

### REQ-FRM-200: Clear NeedAppearances after save
- **Description:** When the application has written appearance streams for all fields, the application shall remove `/NeedAppearances` or set it to `false`.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `acroform-needappearances.pdf`: `/NeedAppearances` is absent after `set_form_field` and `reset_form`.
