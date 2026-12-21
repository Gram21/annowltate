import { z } from "zod";

export const DocInfo = z.object({
  id: z.number(),
  rev: z.number(),
  title: z.string(),
  pages: z.array(z.object({ width: z.number(), height: z.number() })),
  labels: z.array(z.string()).optional(),
  xfa: z.boolean().optional(),
});
export type DocInfo = z.infer<typeof DocInfo>;

export const Link = z.object({
  x: z.number(),
  y: z.number(),
  width: z.number(),
  height: z.number(),
  target: z.discriminatedUnion("kind", [
    z.object({ kind: z.literal("page"), page: z.number(), left: z.number().nullable().optional(), top: z.number().nullable().optional() }),
    z.object({ kind: z.literal("uri"), uri: z.string() }),
  ]),
});
export type Link = z.infer<typeof Link>;

/** `left` and `top` are the destination's top-left corner in points from the top-left of the page, each absent where the destination leaves it open. */
export type OutlineItem = { title: string; page: number | null; left?: number | null; top?: number | null; children: OutlineItem[] };
export const OutlineItem: z.ZodType<OutlineItem> = z.lazy(() =>
  z.object({ title: z.string(), page: z.number().nullable(), left: z.number().nullable().optional(), top: z.number().nullable().optional(), children: z.array(OutlineItem) }),
);

/** A word of the page text; `rect` is `[x, y, width, height]` in points from the top-left of the page. */
export const TextWord = z.object({ text: z.string(), rect: z.tuple([z.number(), z.number(), z.number(), z.number()]) });
export type TextWord = z.infer<typeof TextWord>;

export const AnnotationItem = z.object({
  page: z.number(),
  index: z.number(),
  kind: z.string(),
  contents: z.string(),
  author: z.string(),
  editable: z.boolean(),
  rect: z.tuple([z.number(), z.number(), z.number(), z.number()]),
  color: z.tuple([z.number(), z.number(), z.number()]).nullable(),
  covered: z.string(),
});
export type AnnotationItem = z.infer<typeof AnnotationItem>;

export const SearchHit = z.object({ page: z.number(), rects: z.array(z.tuple([z.number(), z.number(), z.number(), z.number()])) });

export const ReloadFailed = z.object({ doc: z.number(), code: z.string() });
export type ReloadFailed = z.infer<typeof ReloadFailed>;
