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
    z.object({ kind: z.literal("page"), page: z.number(), top: z.number().nullable().optional() }),
    z.object({ kind: z.literal("uri"), uri: z.string() }),
  ]),
});
export type Link = z.infer<typeof Link>;

/** `top` is the destination's top edge in points from the top of the page, or absent where the destination names none. */
export type OutlineItem = { title: string; page: number | null; top?: number | null; children: OutlineItem[] };
export const OutlineItem: z.ZodType<OutlineItem> = z.lazy(() =>
  z.object({ title: z.string(), page: z.number().nullable(), top: z.number().nullable().optional(), children: z.array(OutlineItem) }),
);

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
