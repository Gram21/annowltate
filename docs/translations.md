# Add a language

Follow these steps to add a language to annowltate.

1. Copy `src/locales/en.json` to `src/locales/<code>.json`. Use the two-letter language code.
2. Translate every value. Keep the placeholders, for example `{name}`, unchanged.
3. Add the key `language.<code>` to every locale file. Use the name of the new language as value.
4. Import the new file in `src/model/i18n.ts`.
5. Add the code to the `catalogs` object in `src/model/i18n.ts`.
6. Run `make ci`.

The settings dialog lists every entry of `catalogs`.
The locale test fails if a key is missing, extra, empty, or has different placeholders.
