// Release gate for the Tauri updater. Usage:
//   node scripts/ci/check-updater.mjs config <tauri.conf.json>
//   node scripts/ci/check-updater.mjs feed <latest.json> <version>
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const PLACEHOLDER = "REPLACE_WITH_PUBLIC_KEY";
export const PLATFORMS = ["darwin-aarch64", "darwin-x86_64", "linux-x86_64", "linux-aarch64", "windows-x86_64"];
const MINISIGN_HEADER = "untrusted comment:";

export function configErrors(text) {
  return text.includes(PLACEHOLDER) ? [`plugins.updater.pubkey still holds ${PLACEHOLDER}`] : [];
}

export function feedErrors(feed, version) {
  const errors = [];
  if (feed.version !== version) errors.push(`latest.json version ${feed.version} is not ${version}`);
  for (const platform of PLATFORMS) {
    const entry = feed.platforms?.[platform];
    if (!entry) {
      errors.push(`${platform}: no entry`);
      continue;
    }
    if (!entry.url) errors.push(`${platform}: no url`);
    if (!entry.signature || !Buffer.from(entry.signature, "base64").toString().startsWith(MINISIGN_HEADER)) {
      errors.push(`${platform}: no minisign signature`);
    }
  }
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [mode, file, version] = process.argv.slice(2);
  const errors =
    mode === "config" ? configErrors(readFileSync(file, "utf8")) :
    mode === "feed" ? feedErrors(JSON.parse(readFileSync(file, "utf8")), version) :
    [`unknown mode: ${mode}`];
  for (const e of errors) console.error(`::error::${e}`);
  process.exit(errors.length ? 1 : 0);
}
