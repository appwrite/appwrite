/**
 * Index suggestions from the database profiler, in the spirit of the Atlas
 * Performance Advisor.
 *
 * Slow operations that scanned the whole collection, or read far more
 * documents than they returned, are grouped by collection and query shape.
 * Each shape gets one index built with the ESR rule: fields matched by
 * equality first, then the sort, then fields matched by range. Shapes an
 * existing index already starts with are left out.
 */
import {
  formatShell,
  isEJsonObject,
  numberValue,
  type EJson,
  type EJsonObject,
} from './ejson'
import type { MongoIndex, MongoProfilerEntry } from './commands'

/** Read this many documents per returned one and the plan counts as wasteful. */
export const MONGO_ADVISOR_EXAMINED_RATIO = 50

export type MongoIndexSuggestion = {
  id: string
  collection: string
  key: { field: string; value: 1 | -1 }[]
  occurrences: number
  avgMillis: number
  maxMillis: number
  docsExamined: number
  returned: number
  /** One matching query, in mongosh syntax. */
  sample: string
  reason: 'collectionScan' | 'inefficient'
}

type QueryShape = {
  equality: string[]
  range: string[]
  sort: { field: string; value: 1 | -1 }[]
  filter: EJsonObject
}

const EQUALITY_OPERATORS = new Set(['$eq', '$in'])
const RANGE_OPERATORS = new Set([
  '$gt',
  '$gte',
  '$lt',
  '$lte',
  '$ne',
  '$nin',
  '$regex',
  '$exists',
  '$type',
  '$elemMatch',
  '$all',
  '$size',
  '$mod',
])

function isOperatorObject(value: EJson): value is EJsonObject {
  if (!isEJsonObject(value)) return false
  const keys = Object.keys(value)
  return keys.length > 0 && keys.every((key) => key.startsWith('$'))
}

function collectPredicates(filter: EJsonObject, shape: QueryShape): void {
  for (const [field, value] of Object.entries(filter)) {
    if (field === '$and' && Array.isArray(value)) {
      for (const clause of value) {
        if (isEJsonObject(clause)) collectPredicates(clause, shape)
      }
      continue
    }
    // $or, $nor, $expr, $text, $where cannot be served by one plain index.
    if (field.startsWith('$')) continue
    if (isOperatorObject(value)) {
      const operators = Object.keys(value)
      if (operators.every((operator) => EQUALITY_OPERATORS.has(operator))) {
        shape.equality.push(field)
      } else if (operators.some((operator) => RANGE_OPERATORS.has(operator))) {
        shape.range.push(field)
      }
      continue
    }
    shape.equality.push(field)
  }
}

function readSort(sort: EJson | undefined): { field: string; value: 1 | -1 }[] {
  if (!isEJsonObject(sort)) return []
  return Object.entries(sort)
    .filter(([, value]) => numberValue(value) !== null)
    .map(([field, value]) => ({
      field,
      value: (numberValue(value) ?? 1) < 0 ? -1 : 1,
    }))
}

/** The filter and sort an operation ran with, whatever command it was. */
function shapeOf(entry: MongoProfilerEntry): QueryShape | null {
  const command = entry.command
  if (!command) return null
  let filter: EJsonObject | null = null
  let sort: EJson | undefined
  if (isEJsonObject(command.filter)) {
    filter = command.filter
    sort = command.sort
  } else if (isEJsonObject(command.q)) {
    filter = command.q
  } else if (isEJsonObject(command.query)) {
    filter = command.query
    sort = command.sort
  } else if (Array.isArray(command.pipeline)) {
    // Only the $match and $sort a pipeline starts with can use an index: a
    // $sort after $group or $project sorts fields the stage computed.
    for (const stage of command.pipeline) {
      if (!isEJsonObject(stage)) break
      if (isEJsonObject(stage.$match) && !filter) filter = stage.$match
      else if ('$sort' in stage && sort === undefined) sort = stage.$sort
      else break
    }
  }
  if (!filter) return null
  const shape: QueryShape = {
    equality: [],
    range: [],
    sort: readSort(sort),
    filter,
  }
  collectPredicates(filter, shape)
  if (!shape.equality.length && !shape.range.length && !shape.sort.length)
    return null
  return shape
}

function suggestedKey(shape: QueryShape): { field: string; value: 1 | -1 }[] {
  const key: { field: string; value: 1 | -1 }[] = []
  const seen = new Set<string>()
  const add = (field: string, value: 1 | -1) => {
    if (seen.has(field)) return
    seen.add(field)
    key.push({ field, value })
  }
  for (const field of [...shape.equality].sort()) add(field, 1)
  for (const part of shape.sort) add(part.field, part.value)
  for (const field of [...shape.range].sort()) add(field, 1)
  return key
}

/** True when an existing index already starts with the suggested fields. */
function isCovered(key: { field: string }[], indexes: MongoIndex[]): boolean {
  return indexes.some((index) => {
    if (index.kind !== 'regular' && index.kind !== 'compound') return false
    if (index.hidden || index.partialFilterExpression) return false
    return key.every(
      (part, position) => index.key[position]?.field === part.field,
    )
  })
}

type IndexKey = MongoIndexSuggestion['key']

/** True when an index on `wider` serves every query an index on `narrow` would. */
function serves(wider: IndexKey, narrow: IndexKey): boolean {
  return (
    wider.length > narrow.length &&
    narrow.every(
      (part, position) =>
        wider[position].field === part.field &&
        wider[position].value === part.value,
    )
  )
}

/** True when an operation read far more documents than it returned. */
export function examinesTooMany(entry: MongoProfilerEntry): boolean {
  // An update or delete returns no documents, so only a collection scan says
  // it needs an index.
  if (entry.op === 'update' || entry.op === 'remove') return false
  return (
    (entry.docsExamined ?? 0) >
    MONGO_ADVISOR_EXAMINED_RATIO * Math.max(1, entry.nreturned ?? 0)
  )
}

export function suggestIndexes(
  entries: MongoProfilerEntry[],
  indexesByCollection: Record<string, MongoIndex[]>,
): MongoIndexSuggestion[] {
  const groups = new Map<
    string,
    MongoIndexSuggestion & { totalMillis: number }
  >()
  for (const entry of entries) {
    if (!entry.collection || entry.collection.startsWith('system.')) continue
    const scanned = entry.planSummary?.startsWith('COLLSCAN') ?? false
    const examined = entry.docsExamined ?? 0
    const returned = entry.nreturned ?? 0
    const wasteful = examinesTooMany(entry)
    if (!scanned && !wasteful) continue
    const shape = shapeOf(entry)
    if (!shape) continue
    const key = suggestedKey(shape)
    if (!key.length) continue
    if (isCovered(key, indexesByCollection[entry.collection] ?? [])) continue
    const id = `${entry.collection}:${key.map((part) => `${part.field}_${part.value}`).join('_')}`
    const group = groups.get(id)
    if (group) {
      group.occurrences += 1
      group.totalMillis += entry.millis
      group.maxMillis = Math.max(group.maxMillis, entry.millis)
      group.docsExamined += examined
      group.returned += returned
      group.avgMillis = group.totalMillis / group.occurrences
      if (scanned) group.reason = 'collectionScan'
      continue
    }
    groups.set(id, {
      id,
      collection: entry.collection,
      key,
      occurrences: 1,
      totalMillis: entry.millis,
      avgMillis: entry.millis,
      maxMillis: entry.millis,
      docsExamined: examined,
      returned,
      sample: formatShell(shape.filter, 0),
      reason: scanned ? 'collectionScan' : 'inefficient',
    })
  }
  // One index on { a, b, c } also serves the queries { a, b } was for, so the
  // narrower suggestion folds into the widest one that starts with it.
  const all = Array.from(groups.values())
  const kept = all.filter((narrow) => {
    let wider: (typeof all)[number] | undefined
    for (const other of all) {
      if (
        other.collection !== narrow.collection ||
        !serves(other.key, narrow.key)
      )
        continue
      if (!wider || other.key.length > wider.key.length) wider = other
    }
    if (!wider) return true
    wider.occurrences += narrow.occurrences
    wider.totalMillis += narrow.totalMillis
    wider.maxMillis = Math.max(wider.maxMillis, narrow.maxMillis)
    wider.docsExamined += narrow.docsExamined
    wider.returned += narrow.returned
    if (narrow.reason === 'collectionScan') wider.reason = 'collectionScan'
    return false
  })
  return kept
    .map(({ totalMillis, ...suggestion }) => ({
      ...suggestion,
      avgMillis: totalMillis / suggestion.occurrences,
    }))
    .sort(
      (a, b) =>
        b.docsExamined - a.docsExamined || b.occurrences - a.occurrences,
    )
}
