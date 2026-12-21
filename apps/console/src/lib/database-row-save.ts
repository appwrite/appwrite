/**
 * Resolve which IDs a row editor hands to its save mutation.
 *
 * The mutation branches on `rowId` alone: a non-null value means "update this
 * existing row" and issues a PATCH, which 404s for a row that does not exist
 * yet. So create mode always sends `rowId: null` and forwards a user-supplied
 * ID through the separate `customId` argument, which only the create call reads.
 */
export function resolveRowSaveTarget(input: {
  isCreateMode: boolean
  existingRowId?: string | null
  customRowId?: string | null
}): { rowId: string | null; customId: string | undefined } {
  if (input.isCreateMode) {
    return { rowId: null, customId: input.customRowId || undefined }
  }
  return { rowId: input.existingRowId || null, customId: undefined }
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === 'object' && !Array.isArray(value)
}

function relatedRowId(value: unknown): string | null {
  if (typeof value === 'string') {
    const trimmed = value.trim()
    return trimmed ? trimmed : null
  }
  if (isPlainObject(value) && typeof value.$id === 'string' && value.$id) {
    return value.$id
  }
  return null
}

function isRelatedRowObject(value: unknown): boolean {
  return relatedRowId(value) !== null && isPlainObject(value)
}

/**
 * Drop `$`-prefixed system attributes (`$id`, `$createdAt`, `$updatedAt`,
 * `$permissions`, …). Permissions travel as a separate update argument.
 */
export function stripSystemRowAttributes(
  data: Record<string, unknown>,
): Record<string, unknown> {
  const payload: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(data)) {
    if (key.startsWith('$')) continue
    payload[key] = value
  }
  return payload
}

/**
 * Compare a submitted attribute to the value loaded into the editor.
 *
 * Optional blanks are stored as `null` on save, so `null` matches the empty
 * string / empty array the form started with. `0`, `false`, and `""` stay
 * distinct from each other and from `null` when the submitted value is not
 * `null`. Relationship fields may be a populated row on load and an id on save.
 */
export function rowUpdateValuesEqual(
  submitted: unknown,
  original: unknown,
): boolean {
  if (Object.is(submitted, original)) return true

  if (submitted === null) {
    if (original === null || original === undefined || original === '') {
      return true
    }
    if (Array.isArray(original) && original.length === 0) return true
  }

  if (typeof submitted === 'bigint' || typeof original === 'bigint') {
    try {
      return BigInt(String(submitted)) === BigInt(String(original))
    } catch {
      return false
    }
  }

  if (typeof submitted === 'string' && isRelatedRowObject(original)) {
    return submitted === relatedRowId(original)
  }
  if (typeof original === 'string' && isRelatedRowObject(submitted)) {
    return original === relatedRowId(submitted)
  }

  if (Array.isArray(submitted) && Array.isArray(original)) {
    if (submitted.length !== original.length) return false
    return submitted.every((item, index) =>
      rowUpdateValuesEqual(item, original[index]),
    )
  }

  if (isPlainObject(submitted) && isPlainObject(original)) {
    const keys = new Set([...Object.keys(submitted), ...Object.keys(original)])
    for (const key of keys) {
      if (!rowUpdateValuesEqual(submitted[key], original[key])) return false
    }
    return true
  }

  return false
}

/**
 * Sparse update body: omit `$` system keys and any user field that still
 * matches the row loaded into the editor. `updateRow` / `updateDocument`
 * merge this onto the stored document, so unchanged columns stay intact.
 */
export function buildRowUpdatePayload(
  submitted: Record<string, unknown>,
  original: Record<string, unknown> | null | undefined,
): Record<string, unknown> {
  const baseline = original ?? {}
  const payload: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(submitted)) {
    if (key.startsWith('$')) continue
    if (rowUpdateValuesEqual(value, baseline[key])) continue
    payload[key] = value
  }
  return payload
}

/**
 * Create keeps the editor payload, including `$createdAt` / `$updatedAt`.
 * Update sends only changed user fields.
 */
export function payloadForRowSave(
  isCreateMode: boolean,
  submitted: Record<string, unknown>,
  original?: Record<string, unknown> | null,
): Record<string, unknown> {
  if (isCreateMode) return submitted
  return buildRowUpdatePayload(submitted, original)
}
