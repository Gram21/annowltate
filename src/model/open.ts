import { hasKey, type Key } from "./i18n";

export const openReasonKey = (code: string): Key => {
  const k = `open.${code}`;
  return hasKey(k) ? k : "open.other";
};
