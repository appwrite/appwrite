/**
 * Schema analysis for a MongoDB collection, from a `$sample` of documents.
 *
 * Every field path gets how often it is present and the BSON types it holds,
 * each with a few values and, for numbers and dates, the range seen. Nested
 * documents and the documents inside arrays are walked too, so the result
 * reads like the collection's real shape rather than its first document.
 */
import {
  bsonType,
  dateMillis,
  formatInline,
  isEJsonObject,
  numberValue,
  type BsonType,
  type EJson,
  type EJsonObject,
} from './ejson'

export const MONGO_SCHEMA_SAMPLE_SIZES = [100, 500, 1000] as const
export const MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE = 500

/** Distinct values kept per type, for the value chips. */
const MAX_VALUES = 12
/** Distinct values counted per type; past this the count reads as "200+". */
const MAX_DISTINCT = 200

export type MongoSchemaTypeStats = {
  type: BsonType
  count: number
  /** Share of the field's values with this type (0–1). */
  probability: number
  /** Most frequent values, shown as chips. */
  values: { label: string; count: number }[]
  distinct: number
  /** More distinct values than were counted. */
  distinctCapped: boolean
  /** Number and date range (date as milliseconds). */
  min: number | null
  max: number | null
  mean: number | null
  /** Array lengths, for arrays. */
  lengths: { min: number; max: number; mean: number } | null
}

export type MongoSchemaField = {
  name: string
  path: string
  /** Documents (or array elements) the field appears in. */
  count: number
  /** Share of the parent's documents that have the field (0–1). */
  probability: number
  types: MongoSchemaTypeStats[]
  /** Fields of nested documents, including documents inside arrays. */
  fields: MongoSchemaField[]
  /** Types of array elements, when the field holds arrays. */
  arrayTypes: MongoSchemaTypeStats[]
}

export type MongoSchema = {
  sampled: number
  fields: MongoSchemaField[]
}

type TypeAccumulator = {
  count: number
  values: Map<string, number>
  min: number | null
  max: number | null
  sum: number
  numeric: number
  lengthMin: number
  lengthMax: number
  lengthSum: number
}

type FieldAccumulator = {
  name: string
  path: string
  count: number
  types: Map<BsonType, TypeAccumulator>
  children: Map<string, FieldAccumulator>
  childDocuments: number
  arrayTypes: Map<BsonType, TypeAccumulator>
  arrayElements: number
}

function newField(name: string, path: string): FieldAccumulator {
  return {
    name,
    path,
    count: 0,
    types: new Map(),
    children: new Map(),
    childDocuments: 0,
    arrayTypes: new Map(),
    arrayElements: 0,
  }
}

function typeAccumulator(
  map: Map<BsonType, TypeAccumulator>,
  type: BsonType,
): TypeAccumulator {
  let acc = map.get(type)
  if (!acc) {
    acc = {
      count: 0,
      values: new Map(),
      min: null,
      max: null,
      sum: 0,
      numeric: 0,
      lengthMin: Number.POSITIVE_INFINITY,
      lengthMax: 0,
      lengthSum: 0,
    }
    map.set(type, acc)
  }
  return acc
}

function recordScalar(
  acc: TypeAccumulator,
  type: BsonType,
  value: EJson,
): void {
  acc.count += 1
  let numeric: number | null = null
  if (
    type === 'int' ||
    type === 'long' ||
    type === 'double' ||
    type === 'decimal'
  ) {
    numeric = numberValue(value)
  } else if (type === 'date') {
    numeric = dateMillis(value)
  } else if (
    type === 'objectId' &&
    isEJsonObject(value) &&
    typeof value.$oid === 'string'
  ) {
    numeric = Number.parseInt(value.$oid.slice(0, 8), 16) * 1000
  }
  if (numeric !== null && Number.isFinite(numeric)) {
    acc.min = acc.min === null ? numeric : Math.min(acc.min, numeric)
    acc.max = acc.max === null ? numeric : Math.max(acc.max, numeric)
    acc.sum += numeric
    acc.numeric += 1
  }
  if (type === 'object' || type === 'array') return
  const label = formatInline(value, 60)
  if (acc.values.size < MAX_DISTINCT || acc.values.has(label)) {
    acc.values.set(label, (acc.values.get(label) ?? 0) + 1)
  }
}

function visitDocument(
  fields: Map<string, FieldAccumulator>,
  doc: EJsonObject,
  prefix: string,
): void {
  for (const [name, value] of Object.entries(doc)) {
    const path = prefix ? `${prefix}.${name}` : name
    let field = fields.get(name)
    if (!field) {
      field = newField(name, path)
      fields.set(name, field)
    }
    visitValue(field, value)
  }
}

function visitValue(field: FieldAccumulator, value: EJson): void {
  field.count += 1
  const type = bsonType(value)
  const acc = typeAccumulator(field.types, type)
  recordScalar(acc, type, value)
  if (type === 'object') {
    field.childDocuments += 1
    visitDocument(field.children, value as EJsonObject, field.path)
  } else if (type === 'array') {
    const items = value as EJson[]
    acc.lengthMin = Math.min(acc.lengthMin, items.length)
    acc.lengthMax = Math.max(acc.lengthMax, items.length)
    acc.lengthSum += items.length
    for (const item of items) {
      const itemType = bsonType(item)
      field.arrayElements += 1
      recordScalar(typeAccumulator(field.arrayTypes, itemType), itemType, item)
      if (itemType === 'object') {
        field.childDocuments += 1
        visitDocument(field.children, item as EJsonObject, field.path)
      }
    }
  }
}

function finishTypes(
  map: Map<BsonType, TypeAccumulator>,
  total: number,
): MongoSchemaTypeStats[] {
  return Array.from(map.entries())
    .map(([type, acc]) => {
      const values = Array.from(acc.values.entries())
        .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
        .slice(0, MAX_VALUES)
        .map(([label, count]) => ({ label, count }))
      return {
        type,
        count: acc.count,
        probability: total ? acc.count / total : 0,
        values,
        distinct: acc.values.size,
        distinctCapped: acc.values.size >= MAX_DISTINCT,
        min: acc.min,
        max: acc.max,
        mean: acc.numeric ? acc.sum / acc.numeric : null,
        lengths:
          type === 'array' && acc.count
            ? {
                min:
                  acc.lengthMin === Number.POSITIVE_INFINITY
                    ? 0
                    : acc.lengthMin,
                max: acc.lengthMax,
                mean: acc.lengthSum / acc.count,
              }
            : null,
      }
    })
    .sort((a, b) => b.count - a.count)
}

function finishFields(
  fields: Map<string, FieldAccumulator>,
  parentCount: number,
): MongoSchemaField[] {
  const list = Array.from(fields.values()).map((field) => ({
    name: field.name,
    path: field.path,
    count: field.count,
    probability: parentCount ? Math.min(1, field.count / parentCount) : 0,
    types: finishTypes(field.types, field.count),
    fields: finishFields(field.children, field.childDocuments),
    arrayTypes: finishTypes(field.arrayTypes, field.arrayElements),
  }))
  // `_id` first, then by presence, then by name.
  return list.sort((a, b) => {
    if (a.name === '_id') return -1
    if (b.name === '_id') return 1
    return b.probability - a.probability || a.name.localeCompare(b.name)
  })
}

export function analyzeSchema(documents: EJsonObject[]): MongoSchema {
  const fields = new Map<string, FieldAccumulator>()
  for (const doc of documents) visitDocument(fields, doc, '')
  return {
    sampled: documents.length,
    fields: finishFields(fields, documents.length),
  }
}

/** Every field path in an analysis, depth first (for autocomplete and pickers). */
export function schemaPaths(schema: MongoSchema): string[] {
  const out: string[] = []
  const walk = (fields: MongoSchemaField[]) => {
    for (const field of fields) {
      out.push(field.path)
      walk(field.fields)
    }
  }
  walk(schema.fields)
  return out
}

const JSON_SCHEMA_BSON_TYPES: Partial<Record<BsonType, string>> = {
  uuid: 'binData',
  javascriptWithScope: 'javascript',
}

function jsonSchemaType(types: MongoSchemaTypeStats[]): string | string[] {
  const names = Array.from(
    new Set(
      types.map((stats) => JSON_SCHEMA_BSON_TYPES[stats.type] ?? stats.type),
    ),
  )
  return names.length === 1 ? names[0] : names
}

function fieldsToProperties(
  fields: MongoSchemaField[],
  required: string[],
): EJsonObject {
  const properties: EJsonObject = {}
  for (const field of fields) {
    const property: EJsonObject = { bsonType: jsonSchemaType(field.types) }
    const nested = field.fields
    const isDocument =
      field.types.length === 1 && field.types[0].type === 'object'
    if (isDocument && nested.length) {
      const nestedRequired: string[] = []
      property.properties = fieldsToProperties(nested, nestedRequired)
      if (nestedRequired.length) property.required = nestedRequired
    }
    if (
      field.types.length === 1 &&
      field.types[0].type === 'array' &&
      field.arrayTypes.length
    ) {
      property.items = { bsonType: jsonSchemaType(field.arrayTypes) }
    }
    if (field.probability === 1 && field.name !== '_id')
      required.push(field.name)
    properties[field.name] = property
  }
  return properties
}

/**
 * A `$jsonSchema` validator that every sampled document passes: each field's
 * BSON types, and `required` for fields present in all of them.
 */
export function schemaToJsonSchema(schema: MongoSchema): EJsonObject {
  const required: string[] = []
  const properties = fieldsToProperties(schema.fields, required)
  const jsonSchema: EJsonObject = { bsonType: 'object', properties }
  if (required.length) jsonSchema.required = required
  return { $jsonSchema: jsonSchema }
}
