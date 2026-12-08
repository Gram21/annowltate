# Add a language

Follow these steps to add a language to annowltate.

1. Copy `src/locales/en.json` to `src/locales/<code>.json`. Use the two-letter language code.
2. Translate every value. Keep the placeholders, for example `{name}`, unchanged.
3. Add the key `language.<code>` to every locale file. Use the name of the new language as value.
4. Import the new file in `src/model/i18n.ts`.
5. Add the code to the `catalogs` object in `src/model/i18n.ts`.
6. Add the file to the native menu. In `src-tauri/src/menu.rs`, add an `include_str!` constant and a branch in `labels`. Without this step, the menu stays in English.
7. Extend `src/locales/locales.test.ts`. The test compares only `de.json` with `en.json` today.
8. Run `make ci`.

The settings dialog lists every entry of `catalogs`.
The locale test fails if a key is missing, extra, empty, or has different placeholders.
