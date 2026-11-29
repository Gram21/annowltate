const paths: Record<string, string> = {
  open: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  plus: "M12 5v14M5 12h14",
  minus: "M5 12h14",
  up: "M6 14l6-6 6 6",
  down: "M6 10l6 6 6-6",
  view: "M4 5h7v14H4zM13 5h7v14h-7z",
  theme: "M12 3a9 9 0 1 0 0 18zM12 3v18",
  sidebar: "M4 5h16v14H4zM9 5v14",
  outline: "M4 6h16M8 12h12M12 18h8",
  search: "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM15.5 15.5L20 20",
  back: "M10 6l-6 6 6 6M4 12h16",
  forward: "M14 6l6 6-6 6M20 12H4",
  select: "M5 3l14 9-6 1-3 6z",
  highlight: "M14 4l6 6-8 8H6v-6zM4 21h16",
  underline: "M7 4v7a5 5 0 0 0 10 0V4M5 20h14",
  strikeout: "M4 12h16M16 7a4 4 0 0 0-8 1c0 3 8 2 8 6a4 4 0 0 1-8 1",
  rotateCw: "M20 5v6h-6M19 11a7 7 0 1 0-2 6",
  rotateCcw: "M4 5v6h6M5 11a7 7 0 1 1 2 6",
  trash: "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
  print: "M7 8V4h10v4M7 17H4v-7h16v7h-3M7 14h10v6H7z",
  save: "M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6",
  merge: "M5 4h6v6H5zM13 14h6v6h-6zM8 10v4h5M16 14v-4h-3",
  extract: "M5 4h9l3 3v6M5 4v16h7M14 18h7M18 14l4 4-4 4",
  split: "M12 3v18M4 7h5M4 12h5M4 17h5M15 7h5M15 12h5M15 17h5",
  undo: "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
  redo: "M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3",
  rect: "M5 6h14v12H5z",
  move: "M12 3l3 3h-2v4h4V8l3 3-3 3v-2h-4v4h2l-3 3-3-3h2v-4H7v2l-3-3 3-3v2h4V6H9z",
  resize: "M4 4h6v2H6v4H4zm10 14h6v-6h-2v4h-4zM9 15l6-6 1.4 1.4-6 6z",
  line: "M5 19L19 5",
  arrow: "M5 19L19 5M10 5h9v9",
  ellipse: "M12 5c4.4 0 8 3.1 8 7s-3.6 7-8 7-8-3.1-8-7 3.6-7 8-7z",
  ink: "M4 18c3-8 5-8 6-3s3 4 5-3l5-7",
  note: "M5 4h14v12h-6l-4 4v-4H5z",
  freetext: "M5 6V4h14v2M12 4v16M9 20h6",
  info: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v6M12 7.5h.01",
  ocr: "M4 4h6v2H6v4H4zM20 4v6h-2V6h-4V4zM4 20v-6h2v4h4v2zM20 20h-6v-2h4v-4h2zM8 11h8v2H8z",
  redact: "M3 6h18v12H3zM6 10h8v4H6z",
  image: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01",
  eraser: "M4 16l8-9 8 8-4 4H9zM9 20h11M8 11l8 8",
  style: "M4 20h4l10-10-4-4L4 16zM13 7l4 4",
  close: "M6 6l12 12M18 6L6 18",
  pdfaCheck: "M6 3h9l4 4v14H6zM9 13l2 2 4-4",
  pdfaConvert: "M6 3h9l4 4v14H6zM12 9v8M9 14l3 3 3-3",
};

export function Icon({ name, size = 18 }: { name: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={paths[name] ?? paths.plus} />
    </svg>
  );
}
