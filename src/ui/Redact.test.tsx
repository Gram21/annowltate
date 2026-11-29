// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { RedactMarks } from "./Page";
import { RedactReview } from "./Redact";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);

beforeEach(() => {
  useStore.setState({
    active: 4,
    redactAsk: null,
    redactMarks: { 4: [{ page: 0, rect: [10, 20, 30, 40] }, { page: 1, rect: [1, 1, 2, 2] }] },
  });
});

describe("redaction marks", () => {
  it("REQ-PGE-230 shows an outline for each mark on its page", () => {
    const { container } = render(<RedactMarks doc={4} page={0} zoom={2} />);
    const marks = container.querySelectorAll<HTMLElement>(".redactmark");
    expect(marks).toHaveLength(1);
    expect([marks[0]!.style.left, marks[0]!.style.top, marks[0]!.style.width, marks[0]!.style.height]).toEqual(["20px", "40px", "60px", "80px"]);
  });

  it("REQ-PGE-230 lists the marks, jumps to a page and deletes a mark", () => {
    const jumpTo = (page: number) => useStore.setState({ current: page });
    act(() => useStore.setState({ jumpTo }));
    render(<RedactReview doc={4} t={t} />);
    expect(screen.getByRole("region", { name: t("redact.review") }).textContent).toContain(t("redact.count").replace("{}", "2"));
    fireEvent.click(screen.getByRole("button", { name: "Page 2" }));
    expect(useStore.getState().current).toBe(1);
    fireEvent.click(screen.getByRole("button", { name: t("redact.remove").replace("{}", "1") }));
    expect(useStore.getState().redactMarks[4]).toEqual([{ page: 1, rect: [1, 1, 2, 2] }]);
  });

  it("REQ-PGE-240 apply in the review asks for confirmation", () => {
    render(<RedactReview doc={4} t={t} />);
    fireEvent.click(screen.getByRole("button", { name: t("cmd.redactApply") }));
    expect(useStore.getState().redactAsk).toEqual({ doc: 4, sanitize: false });
    expect(screen.queryByRole("region", { name: t("redact.review") })).toBeNull();
  });
});
