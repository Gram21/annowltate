export const pageText = (labels: string[], index: number) => labels[index] || String(index + 1);

// REQ-VIW-230
export function resolvePage(input: string, labels: string[], count: number): number | undefined {
  const text = input.trim();
  const byLabel = labels.indexOf(text);
  if (text && byLabel >= 0) return byLabel;
  if (!/^\d+$/.test(text)) return undefined;
  const n = parseInt(text, 10) - 1;
  return n >= 0 && n < count ? n : undefined;
}
