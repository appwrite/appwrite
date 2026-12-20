/**
 * MongoDB Extended JSON (v2) for the Console.
 *
 * The Mongo execution API speaks canonical Extended JSON both ways, so every
 * BSON value stays in that form here: `{ $oid }`, `{ $date: { $numberLong } }`,
 * `{ $numberInt }`, `{ $numberDouble }`, ... A plain JSON number never goes to
 * the API: the SQL API sidecar would read every JSON integer as an Int64.
 *
 * - `parseShell` reads what people type: the mongosh syntax (unquoted keys,
 *   single quotes, comments, trailing commas, `ObjectId('…')`, `ISODate('…')`,
 *   `/regex/i`, `Long('…')`, …) and Extended JSON, without evaluating code.
 * - `formatShell` prints values in mongosh syntax that reads back with the
 *   same types, so a document that is read, edited and saved again keeps
 *   every type. Number literals are typed as in mongosh (an integral value in
 *   the Int32 range is an Int32, any other a Double), so a whole-number Double
 *   prints as `Double(30)`, Int64 as `Long('…')`, Decimal128 as
 *   `Decimal128('…')`.
 * - `toCanonical` turns a value built in code (plain numbers, `Date`) into
 *   canonical Extended JSON before it is sent.
 */

export type EJson =
  | null
  | boolean
  | number
  | string
  | EJson[]
  | { [key: string]: EJson }

export type EJsonObject = { [key: string]: EJson }

export type BsonType =
  | 'double'
  | 'string'
  | 'object'
  | 'array'
  | 'binData'
  | 'uuid'
  | 'undefined'
  | 'objectId'
  | 'bool'
  | 'date'
  | 'null'
  | 'regex'
  | 'dbPointer'
  | 'javascript'
  | 'symbol'
  | 'javascriptWithScope'
  | 'int'
  | 'timestamp'
  | 'long'
  | 'decimal'
  | 'minKey'
  | 'maxKey'

export const BSON_TYPE_LABELS: Record<BsonType, string> = {
  double: 'Double',
  string: 'String',
  object: 'Object',
  array: 'Array',
  binData: 'Binary',
  uuid: 'UUID',
  undefined: 'Undefined',
  objectId: 'ObjectId',
  bool: 'Boolean',
  date: 'Date',
  null: 'Null',
  regex: 'Regex',
  dbPointer: 'DBPointer',
  javascript: 'Code',
  symbol: 'Symbol',
  javascriptWithScope: 'Code with scope',
  int: 'Int32',
  timestamp: 'Timestamp',
  long: 'Int64',
  decimal: 'Decimal128',
  minKey: 'MinKey',
  maxKey: 'MaxKey',
}

const INT32_MIN = -2147483648
const INT32_MAX = 2147483647
const INT64_MIN = -(BigInt(2) ** BigInt(63))
const INT64_MAX = BigInt(2) ** BigInt(63) - BigInt(1)
/** JavaScript dates cover ±8.64e15 ms around the epoch. */
const MAX_DATE_MS = 8.64e15

export function isEJsonObject(value: unknown): value is EJsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function onlyKeys(value: EJsonObject, ...keys: string[]): boolean {
  const own = Object.keys(value)
  return own.length === keys.length && keys.every((key) => key in value)
}

/** The BSON type of a canonical (or relaxed) Extended JSON value. */
export function bsonType(value: EJson | undefined): BsonType {
  if (value === undefined) return 'undefined'
  if (value === null) return 'null'
  if (typeof value === 'string') return 'string'
  if (typeof value === 'boolean') return 'bool'
  if (typeof value === 'number') {
    return Number.isInteger(value) && value >= INT32_MIN && value <= INT32_MAX
      ? 'int'
      : 'double'
  }
  if (Array.isArray(value)) return 'array'
  return wrapperType(value) ?? 'object'
}

/** The BSON type an Extended JSON wrapper object stands for, if it is one. */
function wrapperType(value: EJsonObject): BsonType | null {
  const keys = Object.keys(value)
  if (keys.length === 0 || keys.length > 2) return null
  const first = keys[0]
  if (!first.startsWith('$')) return null
  if (keys.length === 1) {
    const inner = value[first]
    switch (first) {
      case '$oid':
        return typeof inner === 'string' ? 'objectId' : null
      case '$numberInt':
        return isNumberText(inner) ? 'int' : null
      case '$numberLong':
        return isNumberText(inner) ? 'long' : null
      case '$numberDouble':
        return isNumberText(inner) ? 'double' : null
      case '$numberDecimal':
        return typeof inner === 'string' ? 'decimal' : null
      case '$date':
        if (typeof inner === 'string' || isNumberText(inner)) return 'date'
        return null
      case '$binary':
        if (isEJsonObject(inner) && 'base64' in inner && 'subType' in inner) {
          return normalizeSubType(inner.subType) === '04' ? 'uuid' : 'binData'
        }
        return null
      case '$uuid':
        return typeof inner === 'string' ? 'uuid' : null
      case '$regularExpression':
        return isEJsonObject(inner) && 'pattern' in inner ? 'regex' : null
      case '$timestamp':
        return isEJsonObject(inner) && 't' in inner && 'i' in inner
          ? 'timestamp'
          : null
      case '$minKey':
        return 'minKey'
      case '$maxKey':
        return 'maxKey'
      case '$undefined':
        return inner === true ? 'undefined' : null
      case '$code':
        return typeof inner === 'string' ? 'javascript' : null
      case '$symbol':
        return typeof inner === 'string' ? 'symbol' : null
      case '$dbPointer':
        return isEJsonObject(inner) ? 'dbPointer' : null
      default:
        return null
    }
  }
  if (onlyKeys(value, '$code', '$scope')) return 'javascriptWithScope'
  // Legacy Extended JSON binary: `{ $binary: '<base64>', $type: '<hex>' }`.
  if (
    onlyKeys(value, '$binary', '$type') &&
    typeof value.$binary === 'string' &&
    (typeof value.$type === 'string' || typeof value.$type === 'number')
  ) {
    return normalizeSubType(value.$type) === '04' ? 'uuid' : 'binData'
  }
  return null
}

/** Base64 and hex subtype of a binary wrapper, canonical or legacy. */
function binaryParts(value: EJsonObject): { base64: string; subType: string } {
  const inner = value.$binary
  if (isEJsonObject(inner)) {
    return {
      base64: String(inner.base64),
      subType: normalizeSubType(inner.subType),
    }
  }
  return { base64: String(inner), subType: normalizeSubType(value.$type) }
}

/** True for an Extended JSON wrapper (`{ $oid }`, `{ $date }`, ...). */
export function isBsonWrapper(value: unknown): boolean {
  return isEJsonObject(value) && wrapperType(value) !== null
}

/**
 * A number as JSON text, a JSON number, or a numeric wrapper: Extended JSON
 * typed by hand often puts a plain number where a string belongs
 * (`{ "$numberLong": 42 }`), and the parser types that number first.
 */
function isNumberText(value: EJson | undefined): boolean {
  if (typeof value === 'string' || typeof value === 'number') return true
  return (
    isEJsonObject(value) &&
    Object.keys(value).length === 1 &&
    ('$numberInt' in value ||
      '$numberLong' in value ||
      '$numberDouble' in value)
  )
}

/** The text of a number written as a string, a JSON number or a wrapper. */
function numberText(value: EJson | undefined): string {
  if (typeof value === 'string') return value.trim()
  if (typeof value === 'number') return String(value)
  if (isEJsonObject(value)) {
    const inner = value.$numberInt ?? value.$numberLong ?? value.$numberDouble
    if (inner !== undefined) return numberText(inner)
  }
  return '0'
}

function normalizeSubType(subType: EJson): string {
  if (typeof subType === 'number') {
    return subType.toString(16).padStart(2, '0')
  }
  if (typeof subType === 'string') {
    return subType.toLowerCase().padStart(2, '0')
  }
  const number = numberValue(subType)
  return number === null ? '00' : number.toString(16).padStart(2, '0')
}

// ---------------------------------------------------------------- builders --

export function int32(value: number): EJsonObject {
  return { $numberInt: String(Math.trunc(value)) }
}

export function int64(value: number | bigint | string): EJsonObject {
  return {
    $numberLong: String(typeof value === 'number' ? Math.trunc(value) : value),
  }
}

export function double(value: number): EJsonObject {
  return { $numberDouble: formatDoubleString(value) }
}

export function dateValueOf(value: Date | string | number): EJsonObject {
  const ms =
    value instanceof Date
      ? value.getTime()
      : typeof value === 'number'
        ? value
        : Date.parse(value)
  return { $date: { $numberLong: String(Math.trunc(ms)) } }
}

export function objectId(hex: string): EJsonObject {
  return { $oid: hex.toLowerCase() }
}

let objectIdCounter = Math.floor(Math.random() * 0xffffff)
const objectIdProcess = Array.from({ length: 5 }, () =>
  Math.floor(Math.random() * 256)
    .toString(16)
    .padStart(2, '0'),
).join('')

/** A fresh ObjectId, built the way drivers do (time, random, counter). */
export function newObjectId(): EJsonObject {
  const seconds = Math.floor(Date.now() / 1000)
    .toString(16)
    .padStart(8, '0')
  objectIdCounter = (objectIdCounter + 1) % 0x1000000
  const counter = objectIdCounter.toString(16).padStart(6, '0')
  return { $oid: `${seconds}${objectIdProcess}${counter}` }
}

function formatDoubleString(value: number): string {
  if (Number.isNaN(value)) return 'NaN'
  if (value === Infinity) return 'Infinity'
  if (value === -Infinity) return '-Infinity'
  if (Object.is(value, -0)) return '-0.0'
  const text = String(value)
  return Number.isInteger(value) && !/[e.]/i.test(text) ? `${text}.0` : text
}

/**
 * Canonical Extended JSON for a value built in code: numbers become
 * `$numberInt` / `$numberLong` / `$numberDouble`, `Date` becomes `$date`,
 * `bigint` becomes `$numberLong`. Wrappers pass through untouched.
 */
export function toCanonical(value: unknown): EJson {
  if (value === null || value === undefined) return null
  if (typeof value === 'string' || typeof value === 'boolean') return value
  if (typeof value === 'bigint') return { $numberLong: value.toString() }
  if (typeof value === 'number') {
    if (Number.isInteger(value) && value >= INT32_MIN && value <= INT32_MAX) {
      return { $numberInt: String(value) }
    }
    if (Number.isSafeInteger(value)) return { $numberLong: String(value) }
    return { $numberDouble: formatDoubleString(value) }
  }
  if (value instanceof Date) return dateValueOf(value)
  if (Array.isArray(value)) return value.map((item) => toCanonical(item))
  if (typeof value === 'object') {
    const object = value as Record<string, unknown>
    if (isBsonWrapper(object)) return canonicalWrapper(object as EJsonObject)
    const out: EJsonObject = {}
    for (const [key, item] of Object.entries(object)) {
      if (item === undefined) continue
      setOwn(out, key, toCanonical(item))
    }
    return out
  }
  return null
}

/**
 * Rewrite a relaxed or loosely typed wrapper into its canonical form. `at` is
 * where the wrapper starts in parsed text, for errors.
 */
function canonicalWrapper(
  value: EJsonObject,
  at?: { text: string; offset: number },
): EJsonObject {
  const type = wrapperType(value)
  switch (type) {
    case 'int':
      return {
        $numberInt: String(Math.trunc(Number(numberText(value.$numberInt)))),
      }
    case 'long': {
      const text = numberText(value.$numberLong)
      return {
        $numberLong: /^[+-]?\d+$/.test(text)
          ? BigInt(text).toString()
          : String(Math.trunc(Number(text))),
      }
    }
    case 'double': {
      const raw = value.$numberDouble
      return {
        $numberDouble:
          typeof raw === 'string'
            ? raw
            : formatDoubleString(Number(numberText(raw))),
      }
    }
    case 'date': {
      const inner = value.$date
      if (typeof inner === 'string') {
        const ms = Date.parse(inner)
        if (Number.isNaN(ms)) {
          throw new ShellParseError(
            `Invalid date "${inner}" in $date`,
            at?.text ?? JSON.stringify(value),
            at?.offset ?? 0,
          )
        }
        return { $date: { $numberLong: String(ms) } }
      }
      return {
        $date: { $numberLong: String(Math.trunc(Number(numberText(inner)))) },
      }
    }
    case 'binData':
    case 'uuid': {
      if ('$uuid' in value) {
        return {
          $binary: {
            base64: hexToBase64(String(value.$uuid).replace(/-/g, '')),
            subType: '04',
          },
        }
      }
      return { $binary: binaryParts(value) }
    }
    case 'regex': {
      const inner = value.$regularExpression as EJsonObject
      return {
        $regularExpression: {
          pattern: String(inner.pattern ?? ''),
          options: sortRegexFlags(String(inner.options ?? '')),
        },
      }
    }
    case 'timestamp': {
      const inner = value.$timestamp as EJsonObject
      return {
        $timestamp: {
          t: numberValue(inner.t) ?? 0,
          i: numberValue(inner.i) ?? 0,
        },
      }
    }
    case 'minKey':
      return { $minKey: 1 }
    case 'maxKey':
      return { $maxKey: 1 }
    case 'javascriptWithScope':
      return { $code: String(value.$code), $scope: toCanonical(value.$scope) }
    default:
      return value
  }
}

function sortRegexFlags(flags: string): string {
  return Array.from(new Set(flags.split('')))
    .filter((flag) => 'ilmsux'.includes(flag))
    .sort()
    .join('')
}

/** Own-property assignment, safe for keys such as `__proto__`. */
export function setOwn(target: EJsonObject, key: string, value: EJson): void {
  if (key === '__proto__') {
    Object.defineProperty(target, key, {
      value,
      enumerable: true,
      configurable: true,
      writable: true,
    })
    return
  }
  target[key] = value
}

/** Command JSON for the execution API (canonical Extended JSON text). */
export function serializeCommand(command: Record<string, unknown>): string {
  return JSON.stringify(toCanonical(command))
}

// ------------------------------------------------------------------ values --

/** Numeric value of an int, long, double or decimal (or a plain number). */
export function numberValue(value: EJson | undefined): number | null {
  if (typeof value === 'number') return value
  if (!isEJsonObject(value)) return null
  const raw =
    value.$numberInt ??
    value.$numberLong ??
    value.$numberDouble ??
    value.$numberDecimal
  if (raw === undefined) return null
  const number = Number(raw)
  return Number.isNaN(number) && raw !== 'NaN' ? null : number
}

/** Milliseconds since the epoch of a `$date`, or null. */
export function dateMillis(value: EJson | undefined): number | null {
  if (!isEJsonObject(value) || !('$date' in value)) return null
  const inner = value.$date
  if (typeof inner === 'string') {
    const ms = Date.parse(inner)
    return Number.isNaN(ms) ? null : ms
  }
  if (!isNumberText(inner)) return null
  const ms = Number(numberText(inner))
  return Number.isFinite(ms) ? ms : null
}

export function dateValue(value: EJson | undefined): Date | null {
  const ms = dateMillis(value)
  return ms === null || Math.abs(ms) > MAX_DATE_MS ? null : new Date(ms)
}

/** String value, or null when the value is not a BSON string. */
export function stringValue(value: EJson | undefined): string | null {
  return typeof value === 'string' ? value : null
}

/** Equality of two Extended JSON values, key order included. */
export function ejsonEquals(
  a: EJson | undefined,
  b: EJson | undefined,
): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

/** Relaxed Extended JSON, the format most tools import and people read. */
export function toRelaxed(value: EJson): EJson {
  if (Array.isArray(value)) return value.map(toRelaxed)
  if (!isEJsonObject(value)) return value
  const type = wrapperType(value)
  if (type === 'int') return Number(value.$numberInt)
  if (type === 'double') {
    const number = Number(value.$numberDouble)
    return Number.isFinite(number) ? number : value
  }
  if (type === 'long') {
    const number = Number(value.$numberLong)
    return Number.isSafeInteger(number) ? number : value
  }
  if (type === 'date') {
    const date = dateValue(value)
    return date ? { $date: date.toISOString() } : value
  }
  if (type) return value
  const out: EJsonObject = {}
  for (const [key, item] of Object.entries(value))
    setOwn(out, key, toRelaxed(item))
  return out
}

// ----------------------------------------------------------------- binary --

function base64ToBytes(base64: string): Uint8Array {
  const binary = atob(base64)
  const bytes = new Uint8Array(binary.length)
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index)
  }
  return bytes
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

function hexToBase64(hex: string): string {
  const clean = hex.length % 2 === 0 ? hex : `0${hex}`
  const bytes = new Uint8Array(clean.length / 2)
  for (let index = 0; index < bytes.length; index += 1) {
    bytes[index] = Number.parseInt(clean.slice(index * 2, index * 2 + 2), 16)
  }
  return bytesToBase64(bytes)
}

function base64ToHex(base64: string): string {
  return Array.from(base64ToBytes(base64))
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('')
}

function uuidFromBase64(base64: string): string | null {
  const hex = base64ToHex(base64)
  if (hex.length !== 32) return null
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`
}

/** A random version 4 UUID as a BSON binary (subtype 4). */
export function newUuid(): EJsonObject {
  const bytes = new Uint8Array(16)
  crypto.getRandomValues(bytes)
  bytes[6] = (bytes[6] & 0x0f) | 0x40
  bytes[8] = (bytes[8] & 0x3f) | 0x80
  return { $binary: { base64: bytesToBase64(bytes), subType: '04' } }
}

// -------------------------------------------------------------- formatting --

const IDENTIFIER = /^[A-Za-z_$][A-Za-z0-9_$]*$/

export function quoteShellString(value: string): string {
  let out = "'"
  for (const char of value) {
    switch (char) {
      case '\\':
        out += '\\\\'
        break
      case "'":
        out += "\\'"
        break
      case '\n':
        out += '\\n'
        break
      case '\r':
        out += '\\r'
        break
      case '\t':
        out += '\\t'
        break
      default: {
        const code = char.codePointAt(0) ?? 0
        out +=
          code < 0x20 || code === 0x2028 || code === 0x2029
            ? `\\u${code.toString(16).padStart(4, '0')}`
            : char
      }
    }
  }
  return `${out}'`
}

export function formatShellKey(key: string): string {
  return IDENTIFIER.test(key) ? key : quoteShellString(key)
}

/** One BSON scalar (or wrapper) in mongosh syntax; null for containers. */
export function formatShellScalar(value: EJson | undefined): string | null {
  if (value === undefined) return 'undefined'
  if (value === null) return 'null'
  if (typeof value === 'boolean') return value ? 'true' : 'false'
  if (typeof value === 'string') return quoteShellString(value)
  if (typeof value === 'number') {
    return Number.isInteger(value) ? String(value) : formatDoubleString(value)
  }
  if (Array.isArray(value)) return null
  const type = wrapperType(value)
  switch (type) {
    case 'objectId':
      return `ObjectId(${quoteShellString(String(value.$oid))})`
    case 'int':
      return String(value.$numberInt)
    case 'long':
      return `Long(${quoteShellString(String(value.$numberLong))})`
    case 'double': {
      const raw = String(value.$numberDouble)
      if (raw === 'Infinity' || raw === '-Infinity' || raw === 'NaN') return raw
      // A whole number in the Int32 range reads back as an Int32, as in
      // mongosh, so it keeps its type only when written as Double(…).
      const number = Number(raw)
      if (
        Number.isInteger(number) &&
        number >= INT32_MIN &&
        number <= INT32_MAX &&
        !Object.is(number, -0)
      ) {
        return `Double(${number})`
      }
      return /[.eE]/.test(raw) || !/^-?\d+$/.test(raw) ? raw : `${raw}.0`
    }
    case 'decimal':
      return `Decimal128(${quoteShellString(String(value.$numberDecimal))})`
    case 'date': {
      const ms = dateMillis(value)
      if (ms === null || Math.abs(ms) > MAX_DATE_MS) {
        return `{ $date: { $numberLong: ${quoteShellString(String(ms ?? 0))} } }`
      }
      return `ISODate(${quoteShellString(new Date(ms).toISOString())})`
    }
    case 'uuid': {
      if ('$uuid' in value)
        return `UUID(${quoteShellString(String(value.$uuid))})`
      const { base64 } = binaryParts(value)
      const uuid = uuidFromBase64(base64)
      return uuid
        ? `UUID(${quoteShellString(uuid)})`
        : `Binary.createFromBase64(${quoteShellString(base64)}, 4)`
    }
    case 'binData': {
      const { base64, subType } = binaryParts(value)
      return `Binary.createFromBase64(${quoteShellString(base64)}, ${Number.parseInt(subType, 16)})`
    }
    case 'regex': {
      const inner = value.$regularExpression as EJsonObject
      const pattern = String(inner.pattern ?? '')
      const flags = String(inner.options ?? '')
      if (pattern && !pattern.includes('/') && !/[\n\r]/.test(pattern)) {
        return `/${pattern}/${flags}`
      }
      return `RegExp(${quoteShellString(pattern)}${flags ? `, ${quoteShellString(flags)}` : ''})`
    }
    case 'timestamp': {
      const inner = value.$timestamp as EJsonObject
      return `Timestamp({ t: ${numberValue(inner.t) ?? 0}, i: ${numberValue(inner.i) ?? 0} })`
    }
    case 'minKey':
      return 'MinKey()'
    case 'maxKey':
      return 'MaxKey()'
    case 'undefined':
      return 'undefined'
    case 'javascript':
      return `Code(${quoteShellString(String(value.$code))})`
    case 'symbol':
      return `BSONSymbol(${quoteShellString(String(value.$symbol))})`
    default:
      return null
  }
}

/**
 * A value in mongosh syntax. `indent` of 0 prints one line; otherwise nested
 * objects and arrays break over lines with that many spaces per level.
 */
export function formatShell(value: EJson | undefined, indent = 2): string {
  return formatShellAt(value, indent, 0)
}

function formatShellAt(
  value: EJson | undefined,
  indent: number,
  depth: number,
): string {
  const scalar = formatShellScalar(value)
  if (scalar !== null) {
    if (isEJsonObject(value) && wrapperType(value) === 'javascriptWithScope') {
      return `Code(${quoteShellString(String(value.$code))}, ${formatShellAt(value.$scope, indent, depth)})`
    }
    return scalar
  }
  const pad = indent ? '\n' + ' '.repeat(indent * (depth + 1)) : ' '
  const close = indent ? '\n' + ' '.repeat(indent * depth) : ' '
  if (Array.isArray(value)) {
    if (value.length === 0) return '[]'
    const items = value.map((item) => formatShellAt(item, indent, depth + 1))
    return `[${pad}${items.join(`,${pad}`)}${close}]`
  }
  const object = value as EJsonObject
  if (isEJsonObject(object) && wrapperType(object) === 'javascriptWithScope') {
    return `Code(${quoteShellString(String(object.$code))}, ${formatShellAt(object.$scope, indent, depth)})`
  }
  const entries = Object.entries(object)
  if (entries.length === 0) return '{}'
  const items = entries.map(
    ([key, item]) =>
      `${formatShellKey(key)}: ${formatShellAt(item, indent, depth + 1)}`,
  )
  return `{${pad}${items.join(`,${pad}`)}${close}}`
}

/**
 * A value in mongosh syntax laid out to fit `width` columns, the way a code
 * formatter does it: an object or array stays on one line when it fits and
 * otherwise puts each item on its own line, one `indent` deeper. `column` is
 * where the value starts on its first line; `indent` is the text before the
 * lines it adds.
 */
export function formatShellFit(
  value: EJson | undefined,
  width: number,
  column = 0,
  indent = '',
): string {
  const inline = formatShell(value, 0)
  const isContainer =
    Array.isArray(value) ||
    (isEJsonObject(value) &&
      formatShellScalar(value) === null &&
      wrapperType(value) !== 'javascriptWithScope')
  // One column is kept for the comma that may follow.
  if (!isContainer || column + inline.length + 1 <= width) return inline
  const inner = `${indent}  `
  if (Array.isArray(value)) {
    const items = value.map(
      (item) => `${inner}${formatShellFit(item, width, inner.length, inner)}`,
    )
    return `[\n${items.join(',\n')}\n${indent}]`
  }
  const items = Object.entries(value as EJsonObject).map(([key, item]) => {
    const label = `${inner}${formatShellKey(key)}: `
    return `${label}${formatShellFit(item, width, label.length, inner)}`
  })
  return `{\n${items.join(',\n')}\n${indent}}`
}

/** A short one-line preview for table cells and summaries. */
export function formatInline(
  value: EJson | undefined,
  maxLength = 120,
): string {
  const scalar = formatShellScalar(value)
  let text: string
  if (scalar !== null) {
    const type = bsonType(value)
    if (type === 'string') text = String(value)
    else if (type === 'objectId') text = String((value as EJsonObject).$oid)
    else if (type === 'date') {
      const date = dateValue(value)
      text = date ? date.toISOString() : scalar
    } else if (type === 'long')
      text = String((value as EJsonObject).$numberLong)
    else if (type === 'double')
      text = formatDoubleString(numberValue(value) ?? Number.NaN)
    else if (type === 'decimal')
      text = String((value as EJsonObject).$numberDecimal)
    else text = scalar
  } else if (Array.isArray(value)) {
    text =
      value.length === 0 ? '[]' : `[${value.length}] ${formatShell(value, 0)}`
  } else {
    text = formatShell(value, 0)
  }
  return text.length > maxLength ? `${text.slice(0, maxLength - 1)}…` : text
}

// ----------------------------------------------------------------- parsing --

export class ShellParseError extends Error {
  readonly offset: number
  readonly line: number
  readonly column: number

  constructor(message: string, source: string, offset: number) {
    const before = source.slice(0, offset)
    const line = before.split('\n').length
    const column = offset - before.lastIndexOf('\n')
    super(`${message} (line ${line}, column ${column})`)
    this.name = 'ShellParseError'
    this.offset = offset
    this.line = line
    this.column = column
  }
}

type Parser = { text: string; offset: number }

/** Parse mongosh syntax or Extended JSON into canonical Extended JSON. */
export function parseShell(text: string): EJson {
  const parser: Parser = { text, offset: 0 }
  skipTrivia(parser)
  if (parser.offset >= text.length) {
    throw new ShellParseError('Expected a value', text, parser.offset)
  }
  const value = parseValue(parser)
  skipTrivia(parser)
  if (parser.text[parser.offset] === ';') {
    parser.offset += 1
    skipTrivia(parser)
  }
  if (parser.offset < text.length) {
    throw new ShellParseError(
      'Unexpected text after the value',
      text,
      parser.offset,
    )
  }
  return value
}

/** Parse a document (`{ … }`); an empty input is an empty document. */
export function parseShellDocument(text: string): EJsonObject {
  if (!text.trim()) return {}
  const value = parseShell(text)
  if (!isEJsonObject(value) || isBsonWrapper(value)) {
    throw new ShellParseError(
      'Expected a document like { field: value }',
      text,
      0,
    )
  }
  return value
}

/** Parse an array (`[ … ]`), such as an aggregation pipeline. */
export function parseShellArray(text: string): EJson[] {
  if (!text.trim()) return []
  const value = parseShell(text)
  if (!Array.isArray(value)) {
    throw new ShellParseError('Expected an array like [ { … } ]', text, 0)
  }
  return value
}

/** One step of a shell expression: a call like `.find({ … })` or a property like `.orders`. */
export type ShellCall = {
  name: string
  /** The arguments of a call; `null` for a property. */
  args: EJson[] | null
  offset: number
}

/** A statement of a shell script. */
export type ShellStatement =
  | {
      kind: 'expression'
      text: string
      start: number
      end: number
      calls: ShellCall[]
    }
  | {
      kind: 'keyword'
      text: string
      start: number
      end: number
      keyword: string
      argument: string
    }

/** Words that start a shell command instead of an expression, like `show collections`. */
const SHELL_KEYWORDS = new Set([
  'show',
  'use',
  'it',
  'help',
  'cls',
  'exit',
  'quit',
])

/** JavaScript the shell does not run: it sends values, not code. */
const SCRIPT_KEYWORDS = new Set([
  'const',
  'let',
  'var',
  'function',
  'for',
  'while',
  'do',
  'if',
  'return',
  'async',
  'await',
  'class',
  'try',
  'switch',
])

/**
 * Split a mongosh script into statements: call chains such as
 * `db.orders.find({ status: 'paid' }).sort({ total: -1 })` and keywords such as
 * `show collections`. A statement ends at `;` or the end of its line, and a line
 * that starts with `.` continues the chain above it. Arguments are values, not
 * JavaScript: variables, functions and operators are not supported.
 */
export function parseShellScript(text: string): ShellStatement[] {
  const parser: Parser = { text, offset: 0 }
  const statements: ShellStatement[] = []
  for (;;) {
    skipTrivia(parser)
    while (text[parser.offset] === ';') {
      parser.offset += 1
      skipTrivia(parser)
    }
    if (parser.offset >= text.length) return statements
    const start = parser.offset
    if (!isIdentifierStart(text[start]))
      fail(parser, `Unexpected "${text[start]}"`)
    const name = readIdentifier(parser)
    if (SCRIPT_KEYWORDS.has(name)) {
      fail(
        parser,
        `JavaScript like "${name}" is not supported: each statement is a database command, like db.orders.find()`,
        start,
      )
    }
    if (SHELL_KEYWORDS.has(name) && !continuesExpression(parser)) {
      const argument = readLineArgument(parser)
      statements.push({
        kind: 'keyword',
        text: text.slice(start, parser.offset).trim(),
        start,
        end: parser.offset,
        keyword: name,
        argument,
      })
      continue
    }
    const calls: ShellCall[] = [{ name, args: null, offset: start }]
    for (;;) {
      const before = parser.offset
      skipTrivia(parser)
      const next = text[parser.offset]
      if (next === '.') {
        parser.offset += 1
        skipTrivia(parser)
        const offset = parser.offset
        calls.push({ name: readIdentifier(parser), args: null, offset })
        continue
      }
      if (next === '[') {
        const offset = parser.offset
        parser.offset += 1
        const key = parseValue(parser)
        if (typeof key !== 'string')
          fail(parser, 'Expected a name in quotes', offset)
        expect(parser, ']')
        calls.push({ name: key, args: null, offset })
        continue
      }
      if (next === '(') {
        const last = calls[calls.length - 1]
        if (last.args !== null)
          fail(parser, 'Expected "." before the next call')
        last.args = parseArgs(parser)
        continue
      }
      parser.offset = before
      break
    }
    const end = parser.offset
    skipInlineSpace(parser)
    const after = text[parser.offset]
    const comment =
      after === '/' &&
      (text[parser.offset + 1] === '/' || text[parser.offset + 1] === '*')
    if (
      after !== undefined &&
      after !== ';' &&
      after !== '\n' &&
      after !== '\r' &&
      !comment
    ) {
      fail(
        parser,
        after === '='
          ? 'Variables are not supported in the shell'
          : `Unexpected "${after}"`,
      )
    }
    statements.push({
      kind: 'expression',
      text: text.slice(start, end),
      start,
      end,
      calls,
    })
  }
}

function isIdentifierStart(char: string | undefined): boolean {
  if (char === undefined) return false
  return (
    (char >= 'a' && char <= 'z') ||
    (char >= 'A' && char <= 'Z') ||
    char === '_' ||
    char === '$'
  )
}

function skipInlineSpace(parser: Parser): void {
  while (
    parser.text[parser.offset] === ' ' ||
    parser.text[parser.offset] === '\t'
  ) {
    parser.offset += 1
  }
}

/** Whether the word just read goes on as an expression (`use.x`, `it()`), not a keyword. */
function continuesExpression(parser: Parser): boolean {
  const next = parser.text[parser.offset]
  return next === '.' || next === '(' || next === '[' || next === '='
}

/** The rest of a keyword's line, such as `collections` in `show collections`. */
function readLineArgument(parser: Parser): string {
  const { text } = parser
  const start = parser.offset
  while (parser.offset < text.length) {
    const char = text[parser.offset]
    if (char === ';' || char === '\n' || char === '\r') break
    if (
      char === '/' &&
      (text[parser.offset + 1] === '/' || text[parser.offset + 1] === '*')
    )
      break
    parser.offset += 1
  }
  return text.slice(start, parser.offset).trim()
}

function fail(parser: Parser, message: string, offset = parser.offset): never {
  throw new ShellParseError(message, parser.text, offset)
}

function skipTrivia(parser: Parser): void {
  const { text } = parser
  while (parser.offset < text.length) {
    const char = text[parser.offset]
    if (
      char === ' ' ||
      char === '\t' ||
      char === '\n' ||
      char === '\r' ||
      char === '\uFEFF' ||
      char === '\u00A0'
    ) {
      parser.offset += 1
      continue
    }
    if (char === '/' && text[parser.offset + 1] === '/') {
      const end = text.indexOf('\n', parser.offset)
      parser.offset = end === -1 ? text.length : end + 1
      continue
    }
    if (char === '/' && text[parser.offset + 1] === '*') {
      const end = text.indexOf('*/', parser.offset + 2)
      if (end === -1) fail(parser, 'Unclosed comment')
      parser.offset = end + 2
      continue
    }
    break
  }
}

function expect(parser: Parser, char: string): void {
  skipTrivia(parser)
  if (parser.text[parser.offset] !== char) {
    fail(parser, `Expected "${char}"`)
  }
  parser.offset += 1
}

function parseValue(parser: Parser): EJson {
  skipTrivia(parser)
  const char = parser.text[parser.offset]
  if (char === undefined) fail(parser, 'Unexpected end of input')
  if (char === '{') return parseObject(parser)
  if (char === '[') return parseArray(parser)
  if (char === '"' || char === "'" || char === '`') return parseString(parser)
  if (char === '/') return parseRegexLiteral(parser)
  if (
    char === '-' ||
    char === '+' ||
    char === '.' ||
    (char >= '0' && char <= '9')
  ) {
    return parseNumber(parser)
  }
  if (/[A-Za-z_$]/.test(char)) return parseIdentifierValue(parser)
  return fail(parser, `Unexpected "${char}"`)
}

function parseObject(parser: Parser): EJsonObject {
  const start = parser.offset
  parser.offset += 1
  const out: EJsonObject = {}
  for (;;) {
    skipTrivia(parser)
    const char = parser.text[parser.offset]
    if (char === undefined) fail(parser, 'Unclosed "{"', start)
    if (char === '}') {
      parser.offset += 1
      break
    }
    const key = parseKey(parser)
    expect(parser, ':')
    const value = parseValue(parser)
    setOwn(out, key, value)
    skipTrivia(parser)
    const next = parser.text[parser.offset]
    if (next === ',') {
      parser.offset += 1
      continue
    }
    if (next === '}') {
      parser.offset += 1
      break
    }
    fail(parser, 'Expected "," or "}"')
  }
  return isBsonWrapper(out)
    ? canonicalWrapper(out, { text: parser.text, offset: start })
    : out
}

function parseKey(parser: Parser): string {
  skipTrivia(parser)
  const char = parser.text[parser.offset]
  if (char === '"' || char === "'" || char === '`') return parseString(parser)
  const match = /^[A-Za-z0-9_$.\-]+/.exec(parser.text.slice(parser.offset))
  if (!match) fail(parser, 'Expected a field name')
  parser.offset += match[0].length
  return match[0]
}

function parseArray(parser: Parser): EJson[] {
  const start = parser.offset
  parser.offset += 1
  const out: EJson[] = []
  for (;;) {
    skipTrivia(parser)
    const char = parser.text[parser.offset]
    if (char === undefined) fail(parser, 'Unclosed "["', start)
    if (char === ']') {
      parser.offset += 1
      break
    }
    out.push(parseValue(parser))
    skipTrivia(parser)
    const next = parser.text[parser.offset]
    if (next === ',') {
      parser.offset += 1
      continue
    }
    if (next === ']') {
      parser.offset += 1
      break
    }
    fail(parser, 'Expected "," or "]"')
  }
  return out
}

function parseString(parser: Parser): string {
  const { text } = parser
  const start = parser.offset
  const quote = text[parser.offset]
  parser.offset += 1
  let out = ''
  for (;;) {
    const char = text[parser.offset]
    if (char === undefined) fail(parser, 'Unclosed string', start)
    if (char === quote) {
      parser.offset += 1
      return out
    }
    if (quote !== '`' && (char === '\n' || char === '\r')) {
      fail(parser, 'Unclosed string', start)
    }
    if (quote === '`' && char === '$' && text[parser.offset + 1] === '{') {
      fail(parser, 'Template expressions are not supported')
    }
    if (char !== '\\') {
      out += char
      parser.offset += 1
      continue
    }
    const escape = text[parser.offset + 1]
    parser.offset += 2
    switch (escape) {
      case 'n':
        out += '\n'
        break
      case 'r':
        out += '\r'
        break
      case 't':
        out += '\t'
        break
      case 'b':
        out += '\b'
        break
      case 'f':
        out += '\f'
        break
      case 'v':
        out += '\v'
        break
      case '0':
        out += '\0'
        break
      case 'x': {
        const hex = text.slice(parser.offset, parser.offset + 2)
        if (!/^[0-9a-fA-F]{2}$/.test(hex)) fail(parser, 'Invalid \\x escape')
        out += String.fromCharCode(Number.parseInt(hex, 16))
        parser.offset += 2
        break
      }
      case 'u': {
        if (text[parser.offset] === '{') {
          const end = text.indexOf('}', parser.offset)
          const hex = text.slice(parser.offset + 1, end)
          if (end === -1 || !/^[0-9a-fA-F]{1,6}$/.test(hex))
            fail(parser, 'Invalid \\u escape')
          out += String.fromCodePoint(Number.parseInt(hex, 16))
          parser.offset = end + 1
          break
        }
        const hex = text.slice(parser.offset, parser.offset + 4)
        if (!/^[0-9a-fA-F]{4}$/.test(hex)) fail(parser, 'Invalid \\u escape')
        out += String.fromCharCode(Number.parseInt(hex, 16))
        parser.offset += 4
        break
      }
      case '\n':
        break
      case '\r':
        if (text[parser.offset] === '\n') parser.offset += 1
        break
      case undefined:
        fail(parser, 'Unclosed string', start)
        break
      default:
        out += escape
    }
  }
}

function parseNumberLiteral(parser: Parser): { text: string; value: number } {
  const match =
    /^[+-]?(?:0[xX][0-9a-fA-F]+|(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)/.exec(
      parser.text.slice(parser.offset),
    )
  if (!match) fail(parser, 'Expected a number')
  parser.offset += match[0].length
  const text = match[0]
  // `Number()` reads `0x10` but not `-0x10`, which JavaScript reads as -16.
  const signed = text[0] === '-' || text[0] === '+'
  const value =
    signed && (text[2] === 'x' || text[2] === 'X')
      ? (text[0] === '-' ? -1 : 1) * Number(text.slice(1))
      : Number(text)
  return { text, value }
}

function parseNumber(parser: Parser): EJson {
  const { text } = parser
  const sign = text[parser.offset]
  if (
    (sign === '-' || sign === '+') &&
    /[A-Za-z]/.test(text[parser.offset + 1] ?? '')
  ) {
    parser.offset += 1
    const word = readIdentifier(parser)
    if (word === 'Infinity') {
      return { $numberDouble: sign === '-' ? '-Infinity' : 'Infinity' }
    }
    return fail(parser, `Unexpected "${word}"`)
  }
  const literal = parseNumberLiteral(parser)
  return numberFromLiteral(literal.value)
}

/**
 * A number literal typed the way mongosh and the Node driver type a
 * JavaScript number: an integral value in the Int32 range is an Int32 (so
 * `1.0` and `1e3` are Int32 too), anything else is a Double (so
 * `3000000000` is a Double). Int64 and Decimal128 come only from `Long('…')`
 * and `Decimal128('…')`, and an integral Double from `Double(…)`.
 */
function numberFromLiteral(value: number): EJson {
  if (
    Number.isInteger(value) &&
    value >= INT32_MIN &&
    value <= INT32_MAX &&
    !Object.is(value, -0)
  ) {
    return { $numberInt: String(value) }
  }
  return { $numberDouble: formatDoubleString(value) }
}

/** First and last instants `ISODate()` takes in mongosh (years 0000 to 9999). */
const ISO_DATE_MIN_MS = -62167219200000
const ISO_DATE_MAX_MS = 253402300799999

/**
 * Milliseconds of an `ISODate('…')` text, or null when it is not one. This
 * follows mongosh's grammar,
 * `YYYY-?MM-?DD([T ]HH(:?mm(:?ss(.f+)?)?)?(Z|±HH(:?mm)?)?)?`: text without an
 * offset is UTC (unlike `new Date('…')`, which is local time), and so is a
 * date alone such as `20240110`. Fields roll over the way JavaScript dates
 * do (`2024-02-31` is March 2), which is what mongosh returns.
 */
export function parseIsoDate(text: string): number | null {
  let at = 0
  const digits = (count: number): number | null => {
    const part = text.slice(at, at + count)
    if (part.length !== count) return null
    for (const char of part) if (char < '0' || char > '9') return null
    at += count
    return Number(part)
  }
  const optional = (char: string) => {
    if (text[at] === char) at += 1
  }
  const year = digits(4)
  optional('-')
  const month = digits(2)
  optional('-')
  const day = digits(2)
  if (year === null || month === null || day === null) return null
  let hours = 0
  let minutes = 0
  let seconds = 0
  let millis = 0
  let offset = 0
  if (at < text.length) {
    if (text[at] !== 'T' && text[at] !== ' ') return null
    at += 1
    const hour = digits(2)
    if (hour === null) return null
    hours = hour
    const field = (): number | null | undefined => {
      const colon = text[at] === ':'
      const next = text[at + (colon ? 1 : 0)]
      if (next === undefined || next < '0' || next > '9') {
        return colon ? null : undefined
      }
      if (colon) at += 1
      return digits(2)
    }
    const minute = field()
    if (minute === null) return null
    if (minute !== undefined) {
      minutes = minute
      const second = field()
      if (second === null) return null
      if (second !== undefined) {
        seconds = second
        if (text[at] === '.') {
          at += 1
          const from = at
          while (text[at] >= '0' && text[at] <= '9') at += 1
          if (at === from) return null
          // Milliseconds are the first three digits; JavaScript drops the rest.
          millis = Number(
            text.slice(from, Math.min(at, from + 3)).padEnd(3, '0'),
          )
        }
      }
    }
    if (text[at] === 'Z') at += 1
    else if (text[at] === '+' || text[at] === '-') {
      const sign = text[at] === '-' ? -1 : 1
      at += 1
      const offsetHours = digits(2)
      if (offsetHours === null || offsetHours > 23) return null
      let offsetMinutes = 0
      if (at < text.length) {
        optional(':')
        const value = digits(2)
        if (value === null || value > 59) return null
        offsetMinutes = value
      }
      offset = sign * (offsetHours * 60 + offsetMinutes)
    }
  }
  if (at !== text.length) return null
  if (month < 1 || month > 12 || day < 1 || day > 31) return null
  if (minutes > 59 || seconds > 59) return null
  // 24:00 is midnight at the end of the day, as in JavaScript.
  if (hours > 24 || (hours === 24 && (minutes || seconds || millis))) {
    return null
  }
  // `Date.UTC` reads years 0 to 99 as 1900 to 1999, so set the year itself.
  const date = new Date(0)
  date.setUTCFullYear(year, month - 1, day)
  date.setUTCHours(hours, minutes, seconds, millis)
  const ms = date.getTime() - offset * 60_000
  return ms >= ISO_DATE_MIN_MS && ms <= ISO_DATE_MAX_MS ? ms : null
}

function readIdentifier(parser: Parser): string {
  const match = /^[A-Za-z_$][A-Za-z0-9_$]*/.exec(
    parser.text.slice(parser.offset),
  )
  if (!match) fail(parser, 'Expected a name')
  parser.offset += match[0].length
  return match[0]
}

function parseRegexLiteral(parser: Parser): EJson {
  const { text } = parser
  const start = parser.offset
  parser.offset += 1
  let pattern = ''
  let inClass = false
  for (;;) {
    const char = text[parser.offset]
    if (char === undefined || char === '\n')
      fail(parser, 'Unclosed regular expression', start)
    if (char === '\\') {
      pattern += char + (text[parser.offset + 1] ?? '')
      parser.offset += 2
      continue
    }
    if (char === '[') inClass = true
    else if (char === ']') inClass = false
    else if (char === '/' && !inClass) {
      parser.offset += 1
      break
    }
    pattern += char
    parser.offset += 1
  }
  const flagsMatch = /^[a-z]*/.exec(text.slice(parser.offset))
  const flags = flagsMatch ? flagsMatch[0] : ''
  parser.offset += flags.length
  const invalid = flags.replace(/[gilmsuxy]/g, '')
  if (invalid)
    fail(parser, `Unsupported regular expression flag "${invalid[0]}"`)
  return {
    $regularExpression: { pattern, options: sortRegexFlags(flags) },
  }
}

function parseArgs(parser: Parser): EJson[] {
  expect(parser, '(')
  const args: EJson[] = []
  for (;;) {
    skipTrivia(parser)
    if (parser.text[parser.offset] === ')') {
      parser.offset += 1
      return args
    }
    args.push(parseValue(parser))
    skipTrivia(parser)
    const next = parser.text[parser.offset]
    if (next === ',') {
      parser.offset += 1
      continue
    }
    if (next === ')') {
      parser.offset += 1
      return args
    }
    fail(parser, 'Expected "," or ")"')
  }
}

function argString(
  parser: Parser,
  args: EJson[],
  index: number,
  name: string,
  start: number,
): string {
  const value = args[index]
  if (typeof value !== 'string') fail(parser, `${name} expects a string`, start)
  return value
}

function argNumber(
  parser: Parser,
  args: EJson[],
  index: number,
  name: string,
  start: number,
): number {
  const value = args[index]
  const number = typeof value === 'string' ? Number(value) : numberValue(value)
  if (number === null || Number.isNaN(number))
    fail(parser, `${name} expects a number`, start)
  return number
}

function parseIdentifierValue(parser: Parser): EJson {
  const start = parser.offset
  let name = readIdentifier(parser)
  const constructed = name === 'new'
  if (constructed) {
    skipTrivia(parser)
    name = readIdentifier(parser)
  }
  while (parser.text[parser.offset] === '.') {
    parser.offset += 1
    name += `.${readIdentifier(parser)}`
  }

  switch (name) {
    case 'true':
      return true
    case 'false':
      return false
    case 'null':
      return null
    case 'undefined':
      return { $undefined: true }
    case 'Infinity':
      return { $numberDouble: 'Infinity' }
    case 'NaN':
      return { $numberDouble: 'NaN' }
    case 'MinKey':
    case 'MaxKey': {
      skipTrivia(parser)
      if (parser.text[parser.offset] === '(') parseArgs(parser)
      return name === 'MinKey' ? { $minKey: 1 } : { $maxKey: 1 }
    }
  }

  skipTrivia(parser)
  if (parser.text[parser.offset] !== '(') {
    return fail(
      parser,
      `Unknown name "${name}". Quote strings, like '${name}'`,
      start,
    )
  }
  const args = parseArgs(parser)

  switch (name) {
    case 'ObjectId':
    case 'ObjectID': {
      if (args.length === 0) return newObjectId()
      const hex = argString(parser, args, 0, 'ObjectId', start)
      if (!/^[0-9a-fA-F]{24}$/.test(hex))
        fail(parser, 'ObjectId expects 24 hexadecimal characters', start)
      return objectId(hex)
    }
    case 'ISODate': {
      // mongosh: no argument (or an empty string) is now; otherwise only
      // ISO-8601 text, read as UTC unless it names an offset.
      const arg = args[0]
      if (arg === undefined || arg === '') return dateValueOf(new Date())
      if (typeof arg !== 'string')
        fail(parser, 'ISODate expects a string', start)
      const ms = parseIsoDate(arg)
      if (ms === null) fail(parser, `"${arg}" is not a valid ISODate`, start)
      return dateValueOf(ms)
    }
    case 'Date': {
      // Without `new`, Date() is the current time as text, as in JavaScript.
      if (!constructed) return new Date().toString()
      if (args.length === 0) return dateValueOf(new Date())
      if (args.length === 1) {
        const arg = args[0]
        if (typeof arg === 'string') {
          // `new Date('…')` follows JavaScript: text without an offset is local time.
          const ms = Date.parse(arg)
          if (Number.isNaN(ms)) fail(parser, `Invalid date "${arg}"`, start)
          return dateValueOf(ms)
        }
        const ms = numberValue(arg)
        if (ms === null)
          fail(parser, 'Date expects a string or a number', start)
        return { $date: { $numberLong: String(Math.trunc(ms)) } }
      }
      const parts = args.map((_, index) =>
        argNumber(parser, args, index, 'Date', start),
      )
      const [
        year,
        month,
        day = 1,
        hours = 0,
        minutes = 0,
        seconds = 0,
        ms = 0,
      ] = parts
      return dateValueOf(
        new Date(year, month, day, hours, minutes, seconds, ms),
      )
    }
    case 'NumberInt':
    case 'Int32': {
      const number = argNumber(parser, args, 0, name, start)
      if (
        !Number.isInteger(number) ||
        number < INT32_MIN ||
        number > INT32_MAX
      ) {
        fail(parser, `${name} expects a 32-bit integer`, start)
      }
      return { $numberInt: String(number) }
    }
    case 'NumberLong':
    case 'Long': {
      const arg = args[0]
      const raw = typeof arg === 'string' ? arg.trim() : numberValue(arg)
      if (raw === null || raw === '')
        fail(parser, `${name} expects a number`, start)
      let big: bigint
      try {
        big = BigInt(typeof raw === 'number' ? Math.trunc(raw) : raw)
      } catch {
        return fail(parser, `${name} expects an integer`, start)
      }
      if (big < INT64_MIN || big > INT64_MAX)
        fail(parser, `${name} is out of range`, start)
      return { $numberLong: big.toString() }
    }
    case 'Double': {
      const number = argNumber(parser, args, 0, name, start)
      return { $numberDouble: formatDoubleString(number) }
    }
    case 'NumberDecimal':
    case 'Decimal128': {
      const arg = args[0]
      const raw =
        typeof arg === 'string' ? arg.trim() : String(numberValue(arg) ?? '')
      if (
        !/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$|^[+-]?(Infinity|Inf|NaN)$/.test(
          raw,
        )
      ) {
        fail(parser, `${name} expects a decimal number`, start)
      }
      return { $numberDecimal: raw }
    }
    case 'UUID': {
      if (args.length === 0) return newUuid()
      const hex = argString(parser, args, 0, 'UUID', start).replace(/-/g, '')
      if (!/^[0-9a-fA-F]{32}$/.test(hex))
        fail(parser, 'UUID expects 32 hexadecimal characters', start)
      return {
        $binary: { base64: hexToBase64(hex.toLowerCase()), subType: '04' },
      }
    }
    case 'BinData': {
      const subType = argNumber(parser, args, 0, 'BinData', start)
      const base64 = argString(parser, args, 1, 'BinData', start)
      return { $binary: { base64, subType: normalizeSubType(subType) } }
    }
    case 'HexData': {
      const subType = argNumber(parser, args, 0, 'HexData', start)
      const hex = argString(parser, args, 1, 'HexData', start)
      return {
        $binary: {
          base64: hexToBase64(hex),
          subType: normalizeSubType(subType),
        },
      }
    }
    case 'Binary.createFromBase64':
    case 'Binary.createFromHexString': {
      const data = argString(parser, args, 0, name, start)
      const subType =
        args.length > 1 ? argNumber(parser, args, 1, name, start) : 0
      const base64 =
        name === 'Binary.createFromBase64' ? data : hexToBase64(data)
      return { $binary: { base64, subType: normalizeSubType(subType) } }
    }
    case 'RegExp':
    case 'BSONRegExp': {
      const pattern = argString(parser, args, 0, name, start)
      const flags =
        args.length > 1 ? argString(parser, args, 1, name, start) : ''
      return { $regularExpression: { pattern, options: sortRegexFlags(flags) } }
    }
    case 'Timestamp': {
      const first = args[0]
      if (isEJsonObject(first) && !isBsonWrapper(first)) {
        return {
          $timestamp: {
            t: numberValue(first.t) ?? 0,
            i: numberValue(first.i) ?? 0,
          },
        }
      }
      return {
        $timestamp: {
          t: argNumber(parser, args, 0, 'Timestamp', start),
          i:
            args.length > 1
              ? argNumber(parser, args, 1, 'Timestamp', start)
              : 0,
        },
      }
    }
    case 'Code': {
      const code = argString(parser, args, 0, 'Code', start)
      const scope = args[1]
      if (isEJsonObject(scope)) return { $code: code, $scope: scope }
      return { $code: code }
    }
    case 'BSONSymbol':
      return { $symbol: argString(parser, args, 0, name, start) }
    case 'DBRef': {
      const collection = argString(parser, args, 0, 'DBRef', start)
      const ref: EJsonObject = { $ref: collection, $id: args[1] ?? null }
      if (typeof args[2] === 'string') ref.$db = args[2]
      return ref
    }
    default:
      return fail(parser, `Unsupported function "${name}"`, start)
  }
}
