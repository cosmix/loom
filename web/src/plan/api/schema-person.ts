import { z } from "@/api/zod";

export const personViewSchema = z.strictObject({
  id: z.string(),
  display_name: z.string(),
  email: z.string().nullish(),
  avatar: z.string().nullish(),
});

export type PersonView = z.infer<typeof personViewSchema>;
