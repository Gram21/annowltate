export type History = { back: number[]; forward: number[] };

export const emptyHistory: History = { back: [], forward: [] };

export function jump(h: History, from: number, to: number): History {
  return from === to ? h : { back: [...h.back, from], forward: [] };
}

// REQ-VIW-290
export function goBack(h: History, from: number): { h: History; page: number } | undefined {
  const page = h.back.at(-1);
  return page === undefined ? undefined : { h: { back: h.back.slice(0, -1), forward: [...h.forward, from] }, page };
}

// REQ-VIW-290
export function goForward(h: History, from: number): { h: History; page: number } | undefined {
  const page = h.forward.at(-1);
  return page === undefined ? undefined : { h: { back: [...h.back, from], forward: h.forward.slice(0, -1) }, page };
}
