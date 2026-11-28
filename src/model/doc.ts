import { z } from "zod";

export const DocInfo = z.object({
  id: z.number(),
  rev: z.number(),
  title: z.string(),
  pages: z.array(z.object({ width: z.number(), height: z.number() })),
});
export type DocInfo = z.infer<typeof DocInfo>;

export const ReloadFailed = z.object({ doc: z.number(), code: z.string() });
export type ReloadFailed = z.infer<typeof ReloadFailed>;
