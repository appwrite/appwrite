import { z } from 'zod'

// URL state of the Mongo Documents tab. The route validates its search with
// this schema, so the module is part of the route tree every page loads: keep
// the query parser (`ejson`, `commands`) out of its imports.

export const MONGO_DEFAULT_PAGE_SIZE = 20
export const MONGO_PAGE_SIZES = [10, 20, 50, 100] as const

export const MONGO_DOCUMENT_VIEWS = ['list', 'json', 'table'] as const
export type MongoDocumentView = (typeof MONGO_DOCUMENT_VIEWS)[number]

/** The longest a Data Explorer query may run; the server stops it there. */
export const MONGO_MAX_TIME_MS_LIMIT = 60_000

/**
 * Documents tab URL state. Query fields hold mongosh text exactly as typed,
 * so a shared link reopens the same query.
 */
export const mongoDocumentsSearchSchema = z.object({
  filter: z.string().optional().catch(undefined),
  project: z.string().optional().catch(undefined),
  sort: z.string().optional().catch(undefined),
  collation: z.string().optional().catch(undefined),
  hint: z.string().optional().catch(undefined),
  skip: z.coerce.number().int().min(0).optional().catch(undefined),
  limit: z.coerce.number().int().min(0).optional().catch(undefined),
  maxTimeMS: z.coerce
    .number()
    .int()
    .min(1)
    .max(MONGO_MAX_TIME_MS_LIMIT)
    .optional()
    .catch(undefined),
  page: z.coerce.number().int().min(1).optional().catch(undefined),
  pageSize: z.coerce
    .number()
    .int()
    .refine((value) => (MONGO_PAGE_SIZES as readonly number[]).includes(value))
    .optional()
    .catch(undefined),
  view: z.enum(MONGO_DOCUMENT_VIEWS).optional().catch(undefined),
})

export type MongoDocumentsSearch = z.infer<typeof mongoDocumentsSearchSchema>
