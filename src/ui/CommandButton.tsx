import { commands } from "../model/commands";
import { translate } from "../model/i18n";
import { run, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

export function CommandButton({ id, disabled, shortcuts }: { id: string; disabled: boolean; shortcuts: string[] }) {
  const tool = useStore((s) => s.tool);
  const theme = useStore((s) => s.theme);
  const locale = useStore((s) => s.locale);
  const label = translate(locale, id === "theme" ? `cmd.theme.${theme}` : commands[id]!.label);
  return (
    <Tip label={label} shortcuts={shortcuts}>
      <button
        className="icon"
        aria-pressed={commands[id]!.icon && (tool === id || (id === "select" && tool === null)) ? true : undefined}
        aria-label={label}
        disabled={disabled}
        onClick={() => run(id)}
      >
        <Icon name={id === "theme" ? `theme.${theme}` : commands[id]!.icon ?? "plus"} />
      </button>
    </Tip>
  );
}
