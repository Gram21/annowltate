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
  close: "M6 6l12 12M18 6L6 18",
};

export function Icon({ name, size = 18 }: { name: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={paths[name] ?? paths.plus} />
    </svg>
  );
}
