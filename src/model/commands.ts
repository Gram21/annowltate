import type { Key } from "./i18n";

export type Command = { id: string; label: Key };

export const commands: Record<string, Command> = {
  open: { id: "open", label: "cmd.open" },
};

export const defaultToolbar: string[] = ["open"];
