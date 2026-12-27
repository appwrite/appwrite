/**
 * Reads the params of a generation as a form holds them, as text, into what
 * the API takes. A field left empty is a param that is not sent, so the API
 * uses its default. Limits are the API's own (`AI_PARAM_LIMITS`).
 */

/**
 * Why a field can't be sent. `message` is English source copy with
 * `{placeholders}`; translate it, then fill them in (`formatParamError`).
 */
export type AIParamError = {
  message: string
  replacements?: Record<string, string>
}

export function formatParamError(
  error: AIParamError,
  t: (text: string) => string,
): string {
  let text = t(error.message)
  for (const [key, value] of Object.entries(error.replacements ?? {})) {
    text = text.replace(`{${key}}`, value)
  }
  return text
}

export type NumberParamLimits = {
  min: number
  /** No upper limit when left out. */
  max?: number
  /** The API takes whole numbers only. */
  integer?: boolean
}

export type ParsedParam<T> =
  | { value: T | undefined; error?: undefined }
  | { value?: undefined; error: AIParamError }

function numberError(limits: NumberParamLimits): AIParamError {
  if (limits.max === undefined) {
    return {
      message: limits.integer
        ? 'Enter a whole number of {min} or more.'
        : 'Enter a number of {min} or more.',
      replacements: { min: String(limits.min) },
    }
  }
  return {
    message: limits.integer
      ? 'Enter a whole number between {min} and {max}.'
      : 'Enter a number between {min} and {max}.',
    replacements: { min: String(limits.min), max: String(limits.max) },
  }
}

/** An empty field is `undefined`: the param is not sent. */
export function parseNumberParam(
  raw: string,
  limits: NumberParamLimits,
): ParsedParam<number> {
  const text = raw.trim()
  if (text === '') return { value: undefined }
  const value = Number(text)
  if (
    !Number.isFinite(value) ||
    value < limits.min ||
    (limits.max !== undefined && value > limits.max) ||
    (limits.integer && !Number.isSafeInteger(value))
  ) {
    return { error: numberError(limits) }
  }
  return { value }
}

function isJsonObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

/** A JSON object, such as a `schema`. */
export function parseJsonObjectParam(
  raw: string,
): ParsedParam<Record<string, unknown>> {
  const text = raw.trim()
  if (text === '') return { value: undefined }
  try {
    const value: unknown = JSON.parse(text)
    if (!isJsonObject(value)) {
      return { error: { message: 'Enter a JSON object.' } }
    }
    return { value }
  } catch {
    return { error: { message: 'Enter valid JSON.' } }
  }
}

/** A JSON array of objects, such as `tools`. */
export function parseJsonObjectArrayParam(
  raw: string,
): ParsedParam<Record<string, unknown>[]> {
  const text = raw.trim()
  if (text === '') return { value: undefined }
  try {
    const value: unknown = JSON.parse(text)
    if (!Array.isArray(value) || !value.every(isJsonObject)) {
      return { error: { message: 'Enter a JSON array of objects.' } }
    }
    return { value }
  } catch {
    return { error: { message: 'Enter valid JSON.' } }
  }
}

export const MAX_CUSTOM_ID_LENGTH = 36

/** A custom ID as the API takes it: a-z, A-Z, 0-9, period, hyphen and underscore, no leading special char. Empty asks for a unique one. */
export function isValidCustomId(id: string | undefined): boolean {
  if (!id) return true
  return (
    id.length <= MAX_CUSTOM_ID_LENGTH && /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(id)
  )
}
