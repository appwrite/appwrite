import { describe, expect, test } from 'bun:test'
import { examinesTooMany, suggestIndexes } from '../../src/lib/mongo/advisor'
import {
  parseIndexes,
  profiledRead,
  withoutDriverFields,
  type MongoIndex,
  type MongoProfilerEntry,
} from '../../src/lib/mongo/commands'
import type { EJsonObject } from '../../src/lib/mongo/ejson'

function entry(overrides: Partial<MongoProfilerEntry>): MongoProfilerEntry {
  return {
    ts: 0,
    op: 'query',
    ns: 'shop.orders',
    collection: 'orders',
    millis: 120,
    planSummary: 'COLLSCAN',
    docsExamined: 300_000,
    keysExamined: 0,
    nreturned: 50,
    responseLength: 0,
    command: null,
    appName: 'orders-api',
    raw: {},
    ...overrides,
  }
}

function indexes(...keys: EJsonObject[]): MongoIndex[] {
  return parseIndexes(
    keys.map((key, position) => ({ v: 2, key, name: `index_${position}` })),
  )
}

const int = (value: number) => ({ $numberInt: String(value) })

describe('suggestIndexes', () => {
  test('puts equality fields first, then the sort, then ranges', () => {
    const [suggestion, ...rest] = suggestIndexes(
      [
        entry({
          command: {
            find: 'orders',
            filter: {
              status: 'delivered',
              createdAt: { $gte: { $date: { $numberLong: '0' } } },
              currency: 'EUR',
            },
            sort: { total: int(-1) },
          },
        }),
      ],
      {},
    )
    expect(rest).toHaveLength(0)
    expect(suggestion.key).toEqual([
      { field: 'currency', value: 1 },
      { field: 'status', value: 1 },
      { field: 'total', value: -1 },
      { field: 'createdAt', value: 1 },
    ])
    expect(suggestion.reason).toBe('collectionScan')
  })

  test('groups operations of the same shape', () => {
    const find = { find: 'orders', filter: { status: 'delivered' } }
    const [suggestion] = suggestIndexes(
      [
        entry({
          command: find,
          millis: 100,
          docsExamined: 1000,
          nreturned: 10,
        }),
        entry({
          command: { ...find, filter: { status: 'paid' } },
          millis: 300,
          docsExamined: 3000,
          nreturned: 30,
        }),
      ],
      {},
    )
    expect(suggestion.occurrences).toBe(2)
    expect(suggestion.avgMillis).toBe(200)
    expect(suggestion.maxMillis).toBe(300)
    expect(suggestion.docsExamined).toBe(4000)
    expect(suggestion.returned).toBe(40)
  })

  test('uses only the sort a pipeline starts with', () => {
    const [suggestion] = suggestIndexes(
      [
        entry({
          command: {
            aggregate: 'orders',
            pipeline: [
              { $match: { currency: 'USD' } },
              { $group: { _id: '$customerId', spend: { $sum: '$total' } } },
              { $sort: { spend: int(-1) } },
            ],
          },
        }),
      ],
      {},
    )
    expect(suggestion.key).toEqual([{ field: 'currency', value: 1 }])
  })

  test('reads a sort that comes before the match', () => {
    const [suggestion] = suggestIndexes(
      [
        entry({
          command: {
            aggregate: 'orders',
            pipeline: [
              { $sort: { createdAt: int(-1) } },
              { $match: { status: 'shipped' } },
              { $limit: int(10) },
            ],
          },
        }),
      ],
      {},
    )
    expect(suggestion.key).toEqual([
      { field: 'status', value: 1 },
      { field: 'createdAt', value: -1 },
    ])
  })

  test('folds a suggestion into a wider one that serves it', () => {
    const suggestions = suggestIndexes(
      [
        entry({
          command: { find: 'orders', filter: { currency: 'USD' } },
          millis: 400,
        }),
        entry({
          command: {
            find: 'orders',
            filter: { currency: 'EUR', status: 'paid' },
          },
          millis: 200,
        }),
        entry({
          command: {
            find: 'orders',
            filter: { currency: 'GBP', status: 'paid' },
            sort: { createdAt: int(-1) },
          },
        }),
        entry({ command: { find: 'orders', filter: { status: 'paid' } } }),
      ],
      {},
    )
    expect(
      suggestions.map((suggestion) => suggestion.key.map((part) => part.field)),
    ).toEqual([['currency', 'status', 'createdAt'], ['status']])
    expect(suggestions[0].occurrences).toBe(3)
    expect(suggestions[0].maxMillis).toBe(400)
  })

  test('skips shapes an existing index starts with', () => {
    const operations = [
      entry({
        command: {
          find: 'orders',
          filter: { customerId: 'c1' },
          sort: { createdAt: int(-1) },
        },
      }),
    ]
    expect(
      suggestIndexes(operations, {
        orders: indexes({ customerId: int(1), createdAt: int(-1) }),
      }),
    ).toEqual([])
    // A partial index does not serve every query of the shape.
    const partial = parseIndexes([
      {
        v: 2,
        key: { customerId: int(1), createdAt: int(-1) },
        name: 'open',
        partialFilterExpression: { open: true },
      },
    ])
    expect(suggestIndexes(operations, { orders: partial })).toHaveLength(1)
  })

  test('leaves out operations that read about what they return', () => {
    const efficient = entry({
      command: { find: 'orders', filter: { status: 'paid' } },
      planSummary: 'IXSCAN { status: 1 }',
      docsExamined: 200,
      nreturned: 200,
    })
    expect(suggestIndexes([efficient], {})).toEqual([])
    const wasteful = { ...efficient, docsExamined: 20_000, nreturned: 10 }
    expect(suggestIndexes([wasteful], {})[0]?.reason).toBe('inefficient')
  })

  test('flags a write only when it scanned the collection', () => {
    const update = entry({
      op: 'update',
      command: { q: { status: 'pending' }, u: { $set: { reminded: true } } },
      planSummary: 'IXSCAN { status: 1 }',
      docsExamined: 50_000,
      nreturned: null,
    })
    expect(examinesTooMany(update)).toBe(false)
    expect(suggestIndexes([update], {})).toEqual([])
    expect(
      suggestIndexes([{ ...update, planSummary: 'COLLSCAN' }], {})[0]?.key,
    ).toEqual([{ field: 'status', value: 1 }])
  })

  test('ignores system collections and filters no index can serve', () => {
    expect(
      suggestIndexes(
        [
          entry({
            collection: 'system.profile',
            command: { find: 'system.profile', filter: { millis: int(1) } },
          }),
          entry({
            command: { find: 'orders', filter: { $or: [{ a: 1 }, { b: 2 }] } },
          }),
          entry({ command: { find: 'orders', filter: {} } }),
        ],
        {},
      ),
    ).toEqual([])
  })
})

describe('profiledRead', () => {
  test('drops what the driver added', () => {
    expect(
      profiledRead({
        find: 'orders',
        filter: { status: 'paid' },
        limit: int(50),
        singleBatch: true,
        lsid: { id: { $binary: { base64: 'AA==', subType: '04' } } },
        $clusterTime: {},
        $db: 'shop',
        readConcern: { level: 'local' },
      }),
    ).toEqual({ find: 'orders', filter: { status: 'paid' }, limit: int(50) })
  })

  test('replays only reads', () => {
    expect(
      profiledRead({
        aggregate: 'orders',
        pipeline: [{ $match: { a: 1 } }],
        cursor: {},
      }),
    ).not.toBeNull()
    expect(profiledRead({ count: 'orders', query: {} })).not.toBeNull()
    expect(
      profiledRead({
        aggregate: 'orders',
        pipeline: [{ $out: 'copy' }],
        cursor: {},
      }),
    ).toBeNull()
    expect(profiledRead({ q: { a: 1 }, u: { $set: { a: 2 } } })).toBeNull()
    expect(
      profiledRead({ getMore: { $numberLong: '1' }, collection: 'orders' }),
    ).toBeNull()
    expect(profiledRead(null)).toBeNull()
  })
})

describe('withoutDriverFields', () => {
  test('keeps what the application wrote', () => {
    expect(
      withoutDriverFields({
        update: 'orders',
        updates: [
          {
            q: { status: 'pending' },
            u: { $set: { reminded: true } },
            multi: true,
          },
        ],
        ordered: true,
        txnNumber: { $numberLong: '4' },
        writeConcern: { w: 'majority' },
        $db: 'shop',
      }),
    ).toEqual({
      update: 'orders',
      updates: [
        {
          q: { status: 'pending' },
          u: { $set: { reminded: true } },
          multi: true,
        },
      ],
      ordered: true,
    })
  })
})
