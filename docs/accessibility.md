# Accessibility

This page checks annowltate against WCAG 2.2 level A and AA. It also lists AAA criteria that are cheap to meet.

Requirement IDs (`REQ-NFR-...`) are in [non-functional.md](requirements/non-functional.md#accessibility).

## Status terms

| Term | Meaning |
|---|---|
| Met | The code or a test shows the criterion is met. |
| Partly | Some parts are met. A gap remains. |
| Not met | The criterion is not met. A requirement tracks the gap. |
| n/a | The criterion does not apply to this app. |

## Checks in this repository

Use these checks to repeat the audit.

1. Run `npm test`. The tests cite the requirement IDs.
2. Run `make ci`. It runs the same tests with the type check and the build.

## WCAG 2.2 checklist

| Criterion | Level | Status | Evidence or test | Gap |
|---|---|---|---|---|
| 1.1.1 Non-text content | A | Partly | Icon buttons have names (`REQ-NFR-230`). The logo has `alt=""`. Page text reaches a visually hidden element ([REQ-NFR-310](requirements/non-functional.md#req-nfr-310-text-alternatives-for-page-content)). | Scanned pages have no text unless OCR ran ([REQ-OCR](requirements/ocr.md)). Grid thumbnails expose no text. No screen reader run. |
| 1.2.x Time-based media | A | n/a | The app has no audio or video. | None. |
| 1.3.1 Info and relationships | A | Partly | Landmarks `header`, `nav`, `main`, `aside`. Ribbon uses `tablist`. Dialogs have names. | Heading order is tested in the main window and the settings dialog only ([REQ-NFR-370](requirements/non-functional.md#req-nfr-370-structure-names-and-heading-order)). |
| 1.3.2 Meaningful sequence | A | Partly | DOM order matches the toolbar order. | Not tested. |
| 1.3.3 Sensory characteristics | A | Met | Labels name controls by text. | Inspection only. |
| 1.3.4 Orientation | AA | Met | The code has no orientation lock. | Inspection only. |
| 1.3.5 Identify input purpose | AA | n/a | No form asks for personal data. Metadata fields hold document properties. | None. |
| 1.4.1 Use of colour | A | Met | Selected pages use an outline and a background. Redaction marks use an outline. Banners use text. | Inspection only. |
| 1.4.2 Audio control | A | n/a | The app has no audio. | None. |
| 1.4.3 Contrast minimum | AA | Met | `REQ-NFR-220` in `src/model/contrast.test.ts` checks text pairs in all six themes. | Disabled controls are exempt. Banner and sticky-note colours are not in the test. |
| 1.4.4 Resize text | AA | Partly | Interface font sizes use `rem`. `src/ui/textsize.test.ts` checks that no stylesheet sets a px font size ([REQ-NFR-330](requirements/non-functional.md#req-nfr-330-text-resize)). | No interface text-size setting. Not tested at 200 percent. |
| 1.4.5 Images of text | AA | Met | The app uses no text images except the logo. | None. |
| 1.4.6 Contrast enhanced | AAA | Partly | With `prefers-contrast: more`, muted text reaches 7:1 (`REQ-NFR-300`). | Default muted text is 5.6:1 in the light theme. The label on the accent colour is 4.7:1. |
| 1.4.10 Reflow | AA | Partly | `.toolbar` and `.ribbon-tabs` use `flex-wrap: wrap` (`REQ-NFR-320`). | Not measured at 320 CSS pixels. Dialogs and the outline panel are not checked ([REQ-NFR-320](requirements/non-functional.md#req-nfr-320-reflow)). |
| 1.4.11 Non-text contrast | AA | Met | Control borders, the accent, and the focus ring reach 3:1 on every surface (`REQ-NFR-220`). | The decorative separator colour is not tested. It does not identify a control. |
| 1.4.12 Text spacing | AA | Partly | Long tab titles use ellipsis. | Not tested. Tab and toolbar heights are fixed. |
| 1.4.13 Content on hover or focus | AA | Partly | Tooltips stay while hovered or focused, and Escape dismisses them (`REQ-NFR-360`, `src/ui/Tooltip.test.tsx`). | Controls without a `Tip` wrapper show no tooltip. Touch input is not tested ([REQ-NFR-360](requirements/non-functional.md#req-nfr-360-hover-and-focus-content)). |
| 2.1.1 Keyboard | A | Partly | Every command has a shortcut or a control (`REQ-NFR-210`). | No end-to-end test. |
| 2.1.2 No keyboard trap | A | Met | Dialogs close with Escape and return focus to the opener (`src/ui/useDialog.ts`). | Inspection only. |
| 2.1.4 Character key shortcuts | A | Partly | Command shortcuts use a modifier key (`mod+`). | Single-key shortcuts are not checked. |
| 2.2.1 Timing adjustable | A | n/a | The app has no time limit. | None. |
| 2.2.2 Pause, stop, hide | A | n/a | No content moves on its own. | None. |
| 2.3.1 Three flashes | A | Met | The app has no flashing content. | None. |
| 2.3.3 Animation from interactions | AAA | Met | Reduced motion rule (`REQ-NFR-380`). | The test checks the CSS text. |
| 2.4.1 Bypass blocks | A | Partly | Landmarks let assistive technology skip blocks. | No skip link. |
| 2.4.2 Page titled | A | Met | The window title follows the active tab (`setTitle` in `src/ui/App.tsx`). | None. |
| 2.4.3 Focus order | A | Partly | Dialogs focus their first control. | Order is not tested end to end (`REQ-NFR-210`). |
| 2.4.5 Multiple ways | AA | Met | Menu bar, toolbar, ribbon, and shortcuts reach the same commands. | None. |
| 2.4.6 Headings and labels | AA | Partly | Labels exist (`REQ-NFR-230`). | Heading order ([REQ-NFR-370](requirements/non-functional.md#req-nfr-370-structure-names-and-heading-order)). |
| 2.4.7 Focus visible | AA | Met | Global `:focus-visible` outline (`REQ-NFR-270`). | No screen capture check. |
| 2.4.11 Focus not obscured (minimum) | AA | Partly | Dialogs are modal. The app has no sticky overlay. | Not tested with a real layout. |
| 2.4.13 Focus appearance | AAA | Met | Two-pixel accent outline with a two-pixel offset. Contrast is tested (`REQ-NFR-220`). | None. |
| 2.5.1 Pointer gestures | A | Partly | Drawing has keyboard placement (`REQ-NFR-210`). | Keyboard path for page drag and reorder is not verified. |
| 2.5.2 Pointer cancellation | A | Partly | Not reviewed. | Review the pointer-down and pointer-up handlers. |
| 2.5.3 Label in name | A | Met | Visible labels use the same text as the accessible name. | Inspection only. |
| 2.5.7 Dragging movements | AA | Partly | Annotations move with arrow keys (`REQ-NFR-210`). | Thumbnail drag has no verified alternative. |
| 2.5.8 Target size minimum | AA | Partly | Small controls have a 24 px minimum (`REQ-NFR-290`). Toolbar icons are 30 px. | The signature resize grip is 12 px ([REQ-NFR-290](requirements/non-functional.md#req-nfr-290-pointer-target-size)). |
| 3.1.1 Language of page | A | Met | The document language follows the locale (`REQ-NFR-260`). | None. |
| 3.1.2 Language of parts | AA | n/a | The interface uses one language at a time. | None. |
| 3.2.1 On focus | A | Met | Focus does not change the page. | None. |
| 3.2.2 On input | A | Met | Changing a control does not open a new window. | None. |
| 3.2.3 Consistent navigation | AA | Met | The menu bar and toolbar are the same on every page. | None. |
| 3.2.4 Consistent identification | AA | Met | One command uses one label and one icon (`src/model/commands.ts`). | None. |
| 3.2.6 Consistent help | A | n/a | The app has no help mechanism. | None. |
| 3.3.1 Error identification | A | Met | Errors use `role=alert` (open, unlock, settings conflict, PDF/A). | None. |
| 3.3.2 Labels or instructions | A | Met | Inputs have names (`REQ-NFR-230`). | None. |
| 3.3.3 Error suggestion | AA | Partly | Messages name the failure. | Few messages name a next step. |
| 3.3.4 Error prevention | AA | Partly | Not reviewed for every destructive command. | Review page delete and overwrite. |
| 3.3.7 Redundant entry | A | n/a | The app has no multi-step forms. | None. |
| 3.3.8 Accessible authentication | AA | Partly | The password field allows paste. | `autoComplete="off"` may block password managers. |
| 4.1.2 Name, role, value | A | Partly | Names (`REQ-NFR-230`). Thumbnail state (`REQ-NFR-340`). | Not checked in a real assistive technology. |
| 4.1.3 Status messages | AA | Met | Banners use `role=status` or `role=alert`. Find count (`REQ-NFR-350`). The page live region announces changes. | No screen reader run. |

## Requirements that track gaps

The status column shows the requirement status, as defined in [index.md](requirements/index.md#fields).

| Requirement | Criterion | Status |
|---|---|---|
| [REQ-NFR-310](requirements/non-functional.md#req-nfr-310-text-alternatives-for-page-content) | 1.1.1 | Implemented |
| [REQ-NFR-320](requirements/non-functional.md#req-nfr-320-reflow) | 1.4.10 | Implemented |
| [REQ-NFR-330](requirements/non-functional.md#req-nfr-330-text-resize) | 1.4.4 | Planned |
| [REQ-NFR-360](requirements/non-functional.md#req-nfr-360-hover-and-focus-content) | 1.4.13 | Implemented |
| [REQ-NFR-370](requirements/non-functional.md#req-nfr-370-structure-names-and-heading-order) | 1.3.1, 2.4.6 | Implemented |

## Checks not run

- No screen reader run.
- No run in a real WebView with assistive technology enabled.
- No check at 200 percent text size or 320 CSS pixels width.
- No check in forced-colors mode of the operating system.
- No end-to-end focus order test.
