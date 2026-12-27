import { describe, expect, test } from 'bun:test'
import type { CompactFilterKey } from '../../src/lib/table-filters/types'
import { parseShellDocument } from '../../src/lib/mongo/ejson'
import { analyzeSchema } from '../../src/lib/mongo/schema'
import {
  MONGO_CUSTOM_FIELD_FILTER_COLUMN_ID,
  mongoConditionsFromFilter,
  mongoFilterColumns,
  mongoFilterFromConditions,
} from '../../src/lib/mongo/filter-conditions'

const schema = analyzeSchema([
  parseShellDocument(`{
    _id: ObjectId('6b28c947e29268c75f1497b4'),
    name: 'Ada',
    seats: 3,
    score: 4.5,
    active: true,
    createdAt: ISODate('2026-01-10T08:00:00Z'),
    ownerId: ObjectId('6b28c947e29268c75f1497b5'),
    tags: ['a', 'b'],
    address: { city: 'Paris' },
  }`),
])
const columns = mongoFilterColumns(schema)

function filterOf(conditions: CompactFilterKey[]) {
  return mongoFilterFromConditions(conditions, columns)
}

function conditionsOf(text: string) {
  return mongoConditionsFromFilter(parseShellDocument(text))?.conditions ?? null
}

describe('mongoFilterColumns', () => {
  test('offers each sampled field with operators for its type', () => {
    const byId = new Map(columns.map((column) => [column.id, column]))

    expect(columns[0].id).toBe('_id')
    expect(byId.get('name')?.type).toBe('string')
    expect(byId.get('seats')?.type).toBe('integer')
    expect(byId.get('score')?.type).toBe('double')
    expect(byId.get('active')?.type).toBe('boolean')
    expect(byId.get('createdAt')?.type).toBe('datetime')
    expect(byId.get('ownerId')?.format).toBe('objectId')
    expect(byId.get('ownerId')?.allowedOperators).not.toContain('contains')
    // An array field filters on its elements.
    expect(byId.get('tags')?.type).toBe('string')
    expect(byId.get('address.city')?.type).toBe('string')
    // An embedded document can only be present or missing.
    expect(byId.get('address')?.allowedOperators).toEqual([
      'isNull',
      'isNotNull',
      'exists',
      'notExists',
    ])
    expect(columns.at(-1)).toMatchObject({
      id: MONGO_CUSTOM_FIELD_FILTER_COLUMN_ID,
      customAttributeSlot: true,
    })
  })

  test('adds the fields a filter names, typed by their value there', () => {
    const parsed = mongoConditionsFromFilter(
      parseShellDocument(`{ teamId: ObjectId('6b28c947e29268c75f1497b6') }`),
    )
    const teamId = mongoFilterColumns(undefined, parsed?.fieldTypes).find(
      (column) => column.id === 'teamId',
    )

    expect(teamId?.format).toBe('objectId')
  })
})

describe('mongoFilterFromConditions', () => {
  test('stores each value as the type of its field', () => {
    expect(
      filterOf([
        { c: 'name', o: 'equal', v: 'Ada' },
        { c: 'seats', o: 'equal', v: 3 },
        { c: 'score', o: 'greaterThan', v: 4.5 },
        { c: 'active', o: 'equal', v: false },
        { c: 'ownerId', o: 'equal', v: '6b28c947e29268c75f1497b5' },
        { c: 'createdAt', o: 'lessThan', v: '2026-02-01T00:00:00.000Z' },
      ]),
    ).toEqual(
      parseShellDocument(`{
        name: 'Ada',
        seats: 3,
        score: { $gt: 4.5 },
        active: false,
        ownerId: ObjectId('6b28c947e29268c75f1497b5'),
        createdAt: { $lt: ISODate('2026-02-01T00:00:00Z') },
      }`),
    )
  })

  test('matches text without case, with its characters taken literally', () => {
    expect(
      filterOf([
        { c: 'name', o: 'contains', v: 'a.b (c)' },
        { c: 'address.city', o: 'startsWith', v: 'Pa' },
        { c: 'tags', o: 'notEndsWith', v: '$' },
      ]),
    ).toEqual(
      parseShellDocument(`{
        name: /a\\.b \\(c\\)/i,
        'address.city': /^Pa/i,
        tags: { $not: /\\$$/i },
      }`),
    )
  })

  test('reads ranges, presence and patterns', () => {
    expect(
      filterOf([
        { c: 'seats', o: 'between', v: '1,5' },
        {
          c: 'createdAt',
          o: 'notBetween',
          v: '2026-01-01T00:00:00.000Z,2026-01-31T00:00:00.000Z',
        },
        { c: 'score', o: 'isNull' },
        { c: 'active', o: 'isNotNull' },
        { c: 'tags', o: 'exists' },
        { c: 'address', o: 'notExists' },
        { c: 'name', o: 'regex', v: '^A.a$' },
      ]),
    ).toEqual(
      parseShellDocument(`{
        seats: { $gte: 1, $lte: 5 },
        createdAt: { $not: { $gte: ISODate('2026-01-01T00:00:00Z'), $lte: ISODate('2026-01-31T00:00:00Z') } },
        score: null,
        active: { $ne: null },
        tags: { $exists: true },
        address: { $exists: false },
        name: /^A.a$/,
      }`),
    )
  })

  test('shares one field document, or ands conditions that cannot share it', () => {
    expect(
      filterOf([
        { c: 'seats', o: 'greaterThan', v: 1 },
        { c: 'seats', o: 'lessThan', v: 9 },
      ]),
    ).toEqual(parseShellDocument(`{ seats: { $gt: 1, $lt: 9 } }`))

    expect(
      filterOf([
        { c: 'name', o: 'contains', v: 'a' },
        { c: 'name', o: 'contains', v: 'b' },
      ]),
    ).toEqual(parseShellDocument(`{ $and: [{ name: /a/i }, { name: /b/i }] }`))
  })

  test('types a field typed in by hand from its value', () => {
    expect(
      filterOf([
        { c: 'meta.count', o: 'greaterThanEqual', v: 2 },
        { c: 'meta.seen', o: 'lessThan', v: '2026-01-01T00:00:00.000Z' },
        { c: 'meta.code', o: 'equal', v: '6b28c947e29268c75f1497b4' },
        { c: 'meta.size', o: 'between', v: '1,2.5' },
      ]),
    ).toEqual(
      parseShellDocument(`{
        'meta.count': { $gte: 2 },
        'meta.seen': { $lt: ISODate('2026-01-01T00:00:00Z') },
        'meta.code': '6b28c947e29268c75f1497b4',
        'meta.size': { $gte: 1, $lte: 2.5 },
      }`),
    )
  })

  test('is empty without conditions', () => {
    expect(filterOf([])).toEqual({})
  })
})

describe('mongoConditionsFromFilter', () => {
  test('reads a filter the Filters popover wrote back into its conditions', () => {
    const conditions: CompactFilterKey[] = [
      { c: 'name', o: 'contains', v: 'a.b (c)' },
      { c: 'name', o: 'notStartsWith', v: 'Z' },
      { c: 'seats', o: 'between', v: '1,5' },
      { c: 'score', o: 'greaterThan', v: 4.5 },
      { c: 'active', o: 'equal', v: true },
      { c: 'ownerId', o: 'notEqual', v: '6b28c947e29268c75f1497b5' },
      { c: 'createdAt', o: 'lessThan', v: '2026-02-01T00:00:00.000Z' },
      { c: 'tags', o: 'isNotNull' },
      { c: 'address', o: 'notExists' },
    ]

    const parsed = mongoConditionsFromFilter(filterOf(conditions))

    expect(parsed?.conditions).toEqual(conditions)
  })

  test('reads mongosh filters written by hand', () => {
    expect(
      conditionsOf(`{
        status: { $eq: 'paid' },
        total: { $gte: 10 },
        region: { $in: ['eu', 'us'] },
        city: { $regex: '^par', $options: 'i' },
        deletedAt: { $eq: null },
        $and: [{ total: { $lt: 100 } }],
      }`),
    ).toEqual([
      { c: 'status', o: 'equal', v: 'paid' },
      { c: 'total', o: 'greaterThanEqual', v: 10 },
      { c: 'region', o: 'equal', v: ['eu', 'us'] },
      { c: 'city', o: 'startsWith', v: 'par' },
      { c: 'deletedAt', o: 'isNull' },
      { c: 'total', o: 'lessThan', v: 100 },
    ])
  })

  test('leaves filters the popover cannot show to the query editor', () => {
    for (const text of [
      `{ $or: [{ a: 1 }, { b: 2 }] }`,
      `{ items: { $elemMatch: { qty: { $gt: 1 } } } }`,
      `{ address: { city: 'Paris' } }`,
      `{ name: /^ada$/i }`,
      `{ name: /ada/m }`,
      `{ name: /a+b/i }`,
      `{ name: { $not: /a/ } }`,
      `{ tags: { $size: 2 } }`,
      `{ tags: ['a', 'b'] }`,
      `{ total: NumberDecimal('1.5') }`,
      `{ $where: 'this.a > 1' }`,
    ]) {
      expect(conditionsOf(text)).toBeNull()
    }
  })

  test('reads an empty filter as no conditions', () => {
    expect(conditionsOf('{}')).toEqual([])
  })
})
