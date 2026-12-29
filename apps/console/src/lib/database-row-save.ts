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
 * `null` matches only `null` / `undefined`, so an explicit Null edit of `""`
 * or `[]` stays visible. `0`, `false`, and `""` stay distinct from each other
 * and from `null`. Relationship fields may be a populated row on load and an
 * id on save.
 */
export function rowUpdateValuesEqual(
  submitted: unknown,
  original: unknown,
): boolean {
  if (Object.is(submitted, original)) return true

  if (
    (submitted === null || submitted === undefined) &&
    (original === null || original === undefined)
  ) {
    return true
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

function isBlankFormValue(value: unknown): boolean {
  return (
    value === null ||
    value === undefined ||
    (typeof value === 'string' && value.trim() === '') ||
    (Array.isArray(value) && value.length === 0)
  )
}

/**
 * Sparse update body for the row drawer.
 *
 * Compare the live form to the values loaded into the editor so an untouched
 * blank, including a whitespace-only string, stays omitted after save rewrites
 * it to `null`. An
 * explicit Null toggle changes the form value, so `null` is sent. Also keep a
 * converted field when save itself rewrote it, such as a generated embedding.
 */
export function buildSparseRowUpdatePayload(input: {
  converted: Record<string, unknown>
  current: Record<string, unknown>
  initial: Record<string, unknown> | null | undefined
  original?: Record<string, unknown> | null
}): Record<string, unknown> {
  const initial = input.initial ?? {}
  const original = input.original ?? initial
  const payload: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(input.converted)) {
    if (key.startsWith('$')) continue
    const formChanged = !rowUpdateValuesEqual(input.current[key], initial[key])
    const convertedChanged = !rowUpdateValuesEqual(value, original[key])
    const blankRewrite =
      value === null &&
      isBlankFormValue(input.current[key]) &&
      isBlankFormValue(initial[key])
    if (!formChanged && (!convertedChanged || blankRewrite)) continue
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

export function dropLoneMinus<T>(value: T): T {
  if (value === '-') return null as T
  if (Array.isArray(value))
    return value.map((item) => (item === '-' ? null : item)) as T
  return value
}
