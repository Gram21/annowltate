import { useEffect, useState } from "react";
import type { Link } from "../../model/doc";
import { translate } from "../../model/i18n";
import { loadLinks, openLink, useStore } from "../../state/store";
import { useLinkPreview } from "../LinkPreview";

export function Links({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
  const [links, setLinks] = useState<Link[]>([]);
  useEffect(() => {
    let live = true;
    loadLinks(doc, page).then((l) => live && setLinks(l), () => live && setLinks([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  return (
    <>
      {links.map((l, i) => (
        <LinkBox key={i} doc={doc} rev={rev} link={l} zoom={zoom} />
      ))}
    </>
  );
}

/** REQ-VIW-250, REQ-VIW-260, REQ-VIW-280, REQ-VIW-285: a web link names its address in a native tooltip; an internal link shows a preview of its target. */
export function LinkBox({ doc, rev, link, zoom }: { doc: number; rev: number; link: Link; zoom: number }) {
  const jumpTo = useStore((s) => s.jumpTo);
  const locale = useStore((s) => s.locale);
  const t = link.target;
  const preview = useLinkPreview(doc, rev, t.kind === "page" ? t : null);
  return (
    <>
      <a
        className="link"
        role="link"
        {...(t.kind === "uri" ? { title: t.uri } : { "aria-label": `${translate(locale, "link.toPage")} ${t.page + 1}` })}
        {...preview.handlers}
        onClick={() => (t.kind === "page" ? jumpTo(t.page, t.top) : void openLink(t.uri))}
        style={{ left: link.x * zoom, top: link.y * zoom, width: link.width * zoom, height: link.height * zoom }}
      />
      {preview.popup}
    </>
  );
}
