export type Theme = "system" | "light" | "dark";

const order: Theme[] = ["system", "light", "dark"];

// REQ-CFG-10
export const nextTheme = (t: Theme): Theme => order[(order.indexOf(t) + 1) % order.length]!;
export const parseTheme = (v: string | null): Theme => (order.find((t) => t === v) ?? "system");
