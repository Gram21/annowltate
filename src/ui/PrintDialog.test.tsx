// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { defaultPrintOptions } from "../model/print";
import { useStore } from "../state/store";
import { PrintDialog } from "./PrintDialog";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const page = { width: 612, height: 792 };

beforeEach(() => {
  useStore.setState({
    locale: "en",
    docs: { 4: { id: 4, rev: 0, pages: Array(5).fill(page) } } as never,
    printAsk: { doc: 4, opts: { ...defaultPrintOptions }, picked: [], current: 1 },
    printJob: null,
  });
});

describe("print dialog", () => {
  it("REQ-VIW-381 shows the page count and sheet count for the default options", () => {
    render(<PrintDialog />);
    expect(screen.getByRole("status").textContent).toBe("5 pages on 5 sheets");
  });

  it("REQ-VIW-382 rejects a page range outside the document and disables printing", () => {
    render(<PrintDialog />);
    fireEvent.click(screen.getByRole("radio", { name: t("print.source.range") }));
    fireEvent.change(screen.getByLabelText(t("print.range.input")), { target: { value: "9" } });
    expect(screen.getByRole("alert")).toBeTruthy();
    expect((screen.getByRole("button", { name: t("cmd.print") }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("REQ-VIW-387 REQ-VIW-388 REQ-VIW-389 sends the grayscale, annotation and duplex choices to the print job", () => {
    render(<PrintDialog />);
    fireEvent.click(screen.getByLabelText(t("print.grayscale")));
    fireEvent.click(screen.getByLabelText(t("print.annotations")));
    fireEvent.change(screen.getByLabelText(t("print.duplex")), { target: { value: "long" } });
    expect(screen.getByText(t("print.duplex.hint"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("cmd.print") }));
    const job = useStore.getState().printJob;
    expect(job?.opts).toMatchObject({ grayscale: true, annotations: false, duplex: "long" });
    expect(job?.pages).toEqual([0, 1, 2, 3, 4]);
    expect(useStore.getState().printAsk).toBeNull();
  });
});
