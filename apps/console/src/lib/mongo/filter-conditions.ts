import type {
  CompactFilterKey,
  FilterColumn,
  FilterColumnType,
} from '@/lib/table-filters/types'
import {
  bsonType,
  dateValue,
  dateValueOf,
  double,
  int32,
  int64,
  isBsonWrapper,
  isEJsonObject,
  numberValue,
  objectId,
  setOwn,
  type BsonType,
  type EJson,
  type EJsonObject,
} from './ejson'
import type {
  MongoSchema,
  MongoSchemaField,
  MongoSchemaTypeStats,
} from './schema'

/**
 * The shared Filters popover on a MongoDB collection. Its conditions (field,
 * operator, value) become one query filter document, and a filter document
 * becomes conditions again when every part of it is one the popover can
 * show. The filter document stays the only state: the Filters popover and
 * the advanced query editor both read and write it.
 */

/** The column whose field path is typed in by hand. */
export const MONGO_CUSTOM_FIELD_FILTER_COLUMN_ID = '__mongoCustomField'

const COLUMN_TYPES: Partial<Record<BsonType, FilterColumnType>> = {
  string: 'string',
  symbol: 'string',
  int: 'integer',
  long: 'integer',
  double: 'double',
  decimal: 'double',
  bool: 'boolean',
  date: 'datetime',
}

/** ObjectIds sort by creation time, but have no text to match. */
const OBJECT_ID_OPERATORS = [
  'equal',
  'notEqual',
  'greaterThan',
  'greaterThanEqual',
  'lessThan',
  'lessThanEqual',
  'isNull',
  'isNotNull',
  'exists',
  'notExists',
]

/** Embedded documents, binary data and other values: only presence. */
const PRESENCE_OPERATORS = ['isNull', 'isNotNull', 'exists', 'notExists']

/** Characters with a meaning in a regular expression. */
const REGEX_SPECIAL = '\\^$.|?*+()[]{}'

const INT32_MAX = 2_147_483_647

type ValueKind = 'string' | 'number' | 'boolean' | 'date' | 'objectId'

type Scalar = string | number | boolean

export type MongoFilterConditions = {
  conditions: CompactFilterKey[]
  /** The BSON type of each field's value in the filter. */
  fieldTypes: Map<string, BsonType>
}

// ----------------------------------------------------------------- columns --

function dominantType(stats: MongoSchemaTypeStats[]): BsonType | null {
  let best: MongoSchemaTypeStats | null = null
  for (const entry of stats) {
    if (entry.type === 'null') continue
    if (!best || entry.count > best.count) best = entry
  }
  return best?.type ?? null
}

/** A field's type; an array field takes the type of its elements. */
function fieldType(field: MongoSchemaField): BsonType | null {
  const type = dominantType(field.types)
  return type === 'array' ? dominantType(field.arrayTypes) : type
}

function filterColumn(path: string, type: BsonType | null): FilterColumn {
  if (type === 'objectId') {
    return {
      id: path,
      title: path,
      type: 'string',
      format: 'objectId',
      optional: true,
      allowedOperators: OBJECT_ID_OPERATORS,
    }
  }
  const columnType = type ? COLUMN_TYPES[type] : undefined
  if (columnType) {
    return { id: path, title: path, type: columnType, optional: true }
  }
  return {
    id: path,
    title: path,
    type: 'string',
    optional: true,
    allowedOperators: PRESENCE_OPERATORS,
  }
}

/**
 * Filter columns for a collection: every field path of a sample of its
 * documents, the fields the current filter names (with the type of their
 * value there), and a slot for any other path.
 */
export function mongoFilterColumns(
  schema: MongoSchema | undefined,
  fieldTypes?: Map<string, BsonType>,
): FilterColumn[] {
  const types = new Map<string, BsonType | null>([['_id', 'objectId']])
  const walk = (fields: MongoSchemaField[]) => {
    for (const field of fields) {
      types.set(field.path, fieldType(field) ?? types.get(field.path) ?? null)
      walk(field.fields)
    }
  }
  if (schema) walk(schema.fields)
  for (const [path, type] of fieldTypes ?? []) types.set(path, type)

  return [
    ...Array.from(types, ([path, type]) => filterColumn(path, type)),
    {
      id: MONGO_CUSTOM_FIELD_FILTER_COLUMN_ID,
      title: 'Custom field',
      type: 'string',
      customAttributeSlot: true,
    },
  ]
}

// ------------------------------------------------------ conditions → filter --

/** `2024-01-10T…`: the filter form reads a typed-in field's value as a date. */
function isIsoDateTime(text: string): boolean {
  if (text.length < 11 || text[4] !== '-' || text[7] !== '-') return false
  if (text[10] !== 'T') return false
  for (const index of [0, 1, 2, 3, 5, 6, 8, 9]) {
    const char = text[index]
    if (char < '0' || char > '9') return false
  }
  return !Number.isNaN(Date.parse(text))
}

function betweenParts(value: CompactFilterKey['v']): [string, string] | null {
  if (value === undefined) return null
  const text = Array.isArray(value) ? value.join(',') : String(value)
  const parts = text
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean)
  return parts.length === 2 ? [parts[0], parts[1]] : null
}

function isNumberText(text: string): boolean {
  return text.trim() !== '' && Number.isFinite(Number(text))
}

/** The type a condition's value is stored as. */
function valueKind(key: CompactFilterKey, columns: FilterColumn[]): ValueKind {
  const column = columns.find(
    (candidate) => candidate.id === key.c && !candidate.customAttributeSlot,
  )
  if (column) {
    if (column.format === 'objectId') return 'objectId'
    if (column.type === 'boolean') return 'boolean'
    if (column.type === 'datetime') return 'date'
    if (
      column.type === 'integer' ||
      column.type === 'bigint' ||
      column.type === 'double'
    ) {
      return 'number'
    }
    return 'string'
  }

  // A field typed in by hand: its value says what it is, as in the form.
  const pair = betweenParts(key.v)
  if ((key.o === 'between' || key.o === 'notBetween') && pair) {
    if (pair.every(isNumberText)) return 'number'
    if (pair.every(isIsoDateTime)) return 'date'
    return 'string'
  }
  const sample = Array.isArray(key.v) ? key.v[0] : key.v
  if (typeof sample === 'boolean') return 'boolean'
  if (typeof sample === 'number') return 'number'
  if (typeof sample === 'string' && isIsoDateTime(sample)) return 'date'
  return 'string'
}

function numberEJson(value: number): EJsonObject {
  if (!Number.isInteger(value)) return double(value)
  return Math.abs(value) <= INT32_MAX ? int32(value) : int64(value)
}

function isObjectIdHex(text: string): boolean {
  if (text.length !== 24) return false
  for (const char of text.toLowerCase()) {
    if (!'0123456789abcdef'.includes(char)) return false
  }
  return true
}

/** A form value as the BSON value it is compared with. */
function mongoValue(raw: Scalar, kind: ValueKind): EJson {
  const text = String(raw).trim()
  switch (kind) {
    case 'number': {
      const value = typeof raw === 'number' ? raw : Number(text)
      return isNumberText(text) ? numberEJson(value) : text
    }
    case 'boolean':
      return typeof raw === 'boolean' ? raw : text === 'true'
    case 'date':
      return Number.isNaN(Date.parse(text)) ? text : dateValueOf(text)
    case 'objectId':
      return isObjectIdHex(text) ? objectId(text) : text
    default:
      return typeof raw === 'string' ? raw : text
  }
}

function escapeRegex(text: string): string {
  let out = ''
  for (const char of text) {
    out += REGEX_SPECIAL.includes(char) ? `\\${char}` : char
  }
  return out
}

function regexValue(pattern: string, options: string): EJsonObject {
  return { $regularExpression: { pattern, options } }
}

/** Text matching ignores case, like the filters of the SQL databases. */
function textRegex(
  value: Scalar,
  anchor: 'contains' | 'starts' | 'ends',
): EJsonObject {
  const literal = escapeRegex(String(value))
  const pattern =
    anchor === 'starts'
      ? `^${literal}`
      : anchor === 'ends'
        ? `${literal}$`
        : literal
  return regexValue(pattern, 'i')
}

/** The value one condition puts under its field, or undefined to skip it. */
function conditionValue(
  key: CompactFilterKey,
  kind: ValueKind,
): EJson | undefined {
  const raw = key.v
  const list = Array.isArray(raw) ? raw : null
  const single: Scalar | undefined =
    raw === undefined || Array.isArray(raw) ? undefined : raw
  const value = single === undefined ? undefined : mongoValue(single, kind)
  const range = () => {
    const pair = betweenParts(raw)
    if (!pair) return undefined
    return {
      $gte: mongoValue(pair[0], kind),
      $lte: mongoValue(pair[1], kind),
    }
  }

  switch (key.o) {
    case 'equal':
      if (list) return { $in: list.map((item) => mongoValue(item, kind)) }
      return value ?? null
    case 'notEqual':
      if (list) return { $nin: list.map((item) => mongoValue(item, kind)) }
      return { $ne: value ?? null }
    case 'greaterThan':
      return value === undefined ? undefined : { $gt: value }
    case 'greaterThanEqual':
      return value === undefined ? undefined : { $gte: value }
    case 'lessThan':
      return value === undefined ? undefined : { $lt: value }
    case 'lessThanEqual':
      return value === undefined ? undefined : { $lte: value }
    case 'between':
      return range()
    case 'notBetween': {
      const between = range()
      return between ? { $not: between } : undefined
    }
    case 'contains':
    case 'search':
      return single === undefined ? undefined : textRegex(single, 'contains')
    case 'notContains':
    case 'notSearch':
      return single === undefined
        ? undefined
        : { $not: textRegex(single, 'contains') }
    case 'startsWith':
      return single === undefined ? undefined : textRegex(single, 'starts')
    case 'notStartsWith':
      return single === undefined
        ? undefined
        : { $not: textRegex(single, 'starts') }
    case 'endsWith':
      return single === undefined ? undefined : textRegex(single, 'ends')
    case 'notEndsWith':
      return single === undefined
        ? undefined
        : { $not: textRegex(single, 'ends') }
    case 'regex':
      return single === undefined ? undefined : regexValue(String(single), '')
    case 'isNull':
      return null
    case 'isNotNull':
      return { $ne: null }
    case 'exists':
      return { $exists: true }
    case 'notExists':
      return { $exists: false }
    default:
      return undefined
  }
}

/** `{ $gt: 1, $lt: 5 }`: query operators, not a value. */
function isOperatorDocument(value: EJson | undefined): value is EJsonObject {
  if (!isEJsonObject(value) || isBsonWrapper(value)) return false
  const keys = Object.keys(value)
  return keys.length > 0 && keys.every((key) => key.startsWith('$'))
}

function fieldDocument(field: string, value: EJson): EJsonObject {
  const document: EJsonObject = {}
  setOwn(document, field, value)
  return document
}

/**
 * The query filter for a list of conditions, all of which must hold.
 * Conditions on one field share its operator document where they can;
 * otherwise each becomes its own part of an `$and`.
 */
export function mongoFilterFromConditions(
  conditions: CompactFilterKey[],
  columns: FilterColumn[],
): EJsonObject {
  const parts: [string, EJson][] = []
  for (const condition of conditions) {
    const value = conditionValue(condition, valueKind(condition, columns))
    if (value !== undefined) parts.push([condition.c, value])
  }

  const filter: EJsonObject = {}
  for (const [field, value] of parts) {
    if (!Object.hasOwn(filter, field)) {
      setOwn(filter, field, value)
      continue
    }
    const current = filter[field]
    if (
      isOperatorDocument(current) &&
      isOperatorDocument(value) &&
      Object.keys(value).every((key) => !Object.hasOwn(current, key))
    ) {
      setOwn(filter, field, { ...current, ...value })
      continue
    }
    return { $and: parts.map(([name, part]) => fieldDocument(name, part)) }
  }
  return filter
}

// ------------------------------------------------------ filter → conditions --

/** A value the form can hold, with its BSON type; undefined for others. */
function scalarOf(
  value: EJson | undefined,
): { value: Scalar; type: BsonType } | undefined {
  const type = bsonType(value)
  switch (type) {
    case 'string':
      return { value: value as string, type }
    case 'bool':
      return { value: value as boolean, type }
    case 'int':
    case 'long':
    case 'double': {
      const number = numberValue(value)
      return number !== null && Number.isSafeInteger(Math.trunc(number))
        ? { value: number, type }
        : undefined
    }
    case 'objectId':
      return { value: String((value as EJsonObject).$oid), type }
    case 'date': {
      const date = dateValue(value)
      return date ? { value: date.toISOString(), type } : undefined
    }
    default:
      return undefined
  }
}

/** Undo `escapeRegex`; null when the text has any regular expression syntax. */
function unescapeRegex(text: string): string | null {
  let out = ''
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index]
    if (char === '\\') {
      const next = text[index + 1]
      // `\/` also reads as a slash: a `/…/` literal escapes it.
      if (next === undefined || !`${REGEX_SPECIAL}/`.includes(next)) {
        return null
      }
      out += next
      index += 1
      continue
    }
    if (REGEX_SPECIAL.includes(char)) return null
    out += char
  }
  return out
}

type RegexParts = { pattern: string; options: string }

function regexParts(value: EJson | undefined): RegexParts | null {
  if (!isEJsonObject(value) || !isEJsonObject(value.$regularExpression)) {
    return null
  }
  const { pattern, options } = value.$regularExpression
  if (typeof pattern !== 'string') return null
  return { pattern, options: typeof options === 'string' ? options : '' }
}

/** `{ $regex: 'a', $options: 'i' }`, the operator form of `/a/i`. */
function operatorRegexParts(document: EJsonObject): RegexParts | null {
  const keys = Object.keys(document)
  if (!keys.every((key) => key === '$regex' || key === '$options')) return null
  const options =
    typeof document.$options === 'string' ? document.$options : undefined
  if (typeof document.$regex === 'string') {
    return { pattern: document.$regex, options: options ?? '' }
  }
  const literal = regexParts(document.$regex)
  if (!literal) return null
  return { pattern: literal.pattern, options: options ?? literal.options }
}

function regexCondition(
  field: string,
  { pattern, options }: RegexParts,
  negate: boolean,
): CompactFilterKey | null {
  const flags = Array.from(new Set(options)).sort().join('')
  if (flags === '') {
    return negate ? null : { c: field, o: 'regex', v: pattern }
  }
  if (flags !== 'i') return null

  let body = pattern
  const starts = body.startsWith('^')
  if (starts) body = body.slice(1)
  let ends = false
  if (body.endsWith('$')) {
    let slashes = 0
    for (let at = body.length - 2; at >= 0 && body[at] === '\\'; at -= 1) {
      slashes += 1
    }
    if (slashes % 2 === 0) {
      ends = true
      body = body.slice(0, -1)
    }
  }
  if (starts && ends) return null
  const literal = unescapeRegex(body)
  if (!literal) return null

  const operator = starts ? 'startsWith' : ends ? 'endsWith' : 'contains'
  return {
    c: field,
    o: negate
      ? `not${operator[0].toUpperCase()}${operator.slice(1)}`
      : operator,
    v: literal,
  }
}

const COMPARISONS: Record<string, string> = {
  $gt: 'greaterThan',
  $gte: 'greaterThanEqual',
  $lt: 'lessThan',
  $lte: 'lessThanEqual',
}

/** `{ $gte: a, $lte: b }` on numbers or dates reads as one "between". */
function betweenOf(
  document: EJsonObject,
  record: (type: BsonType) => void,
): string | null {
  const keys = Object.keys(document)
  if (keys.length !== 2 || !('$gte' in document) || !('$lte' in document)) {
    return null
  }
  const low = scalarOf(document.$gte)
  const high = scalarOf(document.$lte)
  if (!low || !high) return null
  const ranged = (type: BsonType) =>
    type === 'date' || type === 'int' || type === 'long' || type === 'double'
  if (!ranged(low.type) || !ranged(high.type)) return null
  record(low.type)
  return `${low.value},${high.value}`
}

function operatorConditions(
  field: string,
  document: EJsonObject,
  record: (type: BsonType) => void,
): CompactFilterKey[] | null {
  const between = betweenOf(document, record)
  if (between !== null) return [{ c: field, o: 'between', v: between }]

  if ('$regex' in document) {
    const parts = operatorRegexParts(document)
    const condition = parts ? regexCondition(field, parts, false) : null
    return condition ? [condition] : null
  }

  const conditions: CompactFilterKey[] = []
  for (const [operator, operand] of Object.entries(document)) {
    switch (operator) {
      case '$eq':
      case '$ne': {
        if (operand === null) {
          conditions.push({
            c: field,
            o: operator === '$eq' ? 'isNull' : 'isNotNull',
          })
          break
        }
        const scalar = scalarOf(operand)
        if (!scalar) return null
        record(scalar.type)
        conditions.push({
          c: field,
          o: operator === '$eq' ? 'equal' : 'notEqual',
          v: scalar.value,
        })
        break
      }
      case '$gt':
      case '$gte':
      case '$lt':
      case '$lte': {
        const scalar = scalarOf(operand)
        if (!scalar) return null
        record(scalar.type)
        conditions.push({ c: field, o: COMPARISONS[operator], v: scalar.value })
        break
      }
      case '$in':
      case '$nin': {
        if (!Array.isArray(operand) || operand.length === 0) return null
        if (!operand.every((item) => typeof item === 'string')) return null
        record('string')
        conditions.push({
          c: field,
          o: operator === '$in' ? 'equal' : 'notEqual',
          v: operand as string[],
        })
        break
      }
      case '$exists':
        if (typeof operand !== 'boolean') return null
        conditions.push({ c: field, o: operand ? 'exists' : 'notExists' })
        break
      case '$not': {
        const literal = regexParts(operand)
        const regex =
          literal ??
          (isOperatorDocument(operand) ? operatorRegexParts(operand) : null)
        if (regex) {
          const condition = regexCondition(field, regex, true)
          if (!condition) return null
          conditions.push(condition)
          break
        }
        const range = isEJsonObject(operand) ? betweenOf(operand, record) : null
        if (range === null) return null
        conditions.push({ c: field, o: 'notBetween', v: range })
        break
      }
      default:
        return null
    }
  }
  return conditions
}

function fieldConditions(
  field: string,
  value: EJson,
  record: (type: BsonType) => void,
): CompactFilterKey[] | null {
  if (value === null) return [{ c: field, o: 'isNull' }]
  const regex = regexParts(value)
  if (regex) {
    const condition = regexCondition(field, regex, false)
    return condition ? [condition] : null
  }
  if (isOperatorDocument(value)) {
    return operatorConditions(field, value, record)
  }
  const scalar = scalarOf(value)
  if (!scalar) return null
  record(scalar.type)
  return [{ c: field, o: 'equal', v: scalar.value }]
}

/**
 * The conditions of a query filter, or null when part of it is something
 * the Filters popover cannot show (`$or`, `$elemMatch`, an embedded
 * document, a regular expression with flags other than `i`, …).
 */
export function mongoConditionsFromFilter(
  filter: EJsonObject,
): MongoFilterConditions | null {
  const conditions: CompactFilterKey[] = []
  const fieldTypes = new Map<string, BsonType>()

  const read = (document: EJsonObject): boolean => {
    for (const [field, value] of Object.entries(document)) {
      if (field === '$and') {
        if (!Array.isArray(value) || value.length === 0) return false
        for (const part of value) {
          if (!isEJsonObject(part) || isBsonWrapper(part)) return false
          if (!read(part)) return false
        }
        continue
      }
      if (field.startsWith('$')) return false
      const parsed = fieldConditions(field, value, (type) =>
        fieldTypes.set(field, type),
      )
      if (!parsed) return false
      conditions.push(...parsed)
    }
    return true
  }

  return read(filter) ? { conditions, fieldTypes } : null
}
