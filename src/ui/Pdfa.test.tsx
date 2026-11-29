// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { convertPdfa, setPdfaLevel, useStore, type Pdfa as PdfaState } from "../state/store";
import { Pdfa } from "./Pdfa";

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  convertPdfa: vi.fn(async () => undefined),
  setPdfaLevel: vi.fn(),
}));

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

const openPdfa = (overrides: Partial<PdfaState> = {}) =>
  act(() => {
    useStore.setState({
      pdfa: { blockers: [], ghostscript: false, unicode: false, removed: null, error: null, ...overrides },
    });
  });

beforeEach(() => {
  useStore.setState(initial, true);
  vi.mocked(convertPdfa).mockClear();
  vi.mocked(setPdfaLevel).mockClear();
});

describe("PDF/A dialog", () => {
  it("REQ-PDA-30 offers PDF/A-2u as a level and passes the choice on", () => {
    openPdfa({ unicode: false });
    render(<Pdfa />);

    const level2b = screen.getByRole("radio", { name: t("pdfa.level2b") }) as HTMLInputElement;
    expect(level2b.checked).toBe(true);

    fireEvent.click(screen.getByRole("radio", { name: t("pdfa.level2u") }));
    expect(setPdfaLevel).toHaveBeenCalledWith(true);
  });

  it("REQ-SIG-130 asks for confirmation and passes it on before a signed document is rewritten", () => {
    openPdfa({ error: "signature.rewrite" });
    render(<Pdfa />);

    expect(screen.getByRole("alert").textContent).toBe(t("signature.rewrite"));
    fireEvent.click(screen.getByRole("button", { name: t("pdfa.convertAnyway") }));
    expect(convertPdfa).toHaveBeenCalledWith(false, true);
  });

  it("converts without confirmation when the document is not signed", () => {
    openPdfa();
    render(<Pdfa />);

    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: t("pdfa.convert") }));
    expect(convertPdfa).toHaveBeenCalledWith(false, false);
  });

  it("closes without converting when the user cancels", () => {
    openPdfa({ error: "signature.rewrite" });
    render(<Pdfa />);

    fireEvent.click(screen.getByRole("button", { name: t("meta.cancel") }));
    expect(useStore.getState().pdfa).toBeNull();
    expect(convertPdfa).not.toHaveBeenCalled();
  });
});
