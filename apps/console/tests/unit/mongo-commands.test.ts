import { describe, expect, test } from 'bun:test'
import {
  aggregateCommand,
  assertMongoExecutionCommand,
  databaseStorageCommand,
  explainCommand,
  MONGO_EXECUTION_COMMANDS,
  MongoCommandUnavailableError,
  parseDatabaseStats,
  isKillOpUnauthorized,
  isValidateBeforeCheckpoint,
  MONGO_STAGE_OPERATORS,
  MONGO_STAGE_TEMPLATES,
  updateProfilerCommand,
  validateCollectionCommand,
} from '../../src/lib/mongo/commands'
import {
  parseShell,
  parseShellArray,
  parseShellDocument,
} from '../../src/lib/mongo/ejson'

describe('explainCommand', () => {
  test('explains a find as the same read in an aggregation', () => {
    expect(
      explainCommand({
        find: 'orders',
        filter: { status: 'paid' },
        sort: { total: -1 },
        projection: { total: 1 },
        skip: 20,
        limit: 10,
        batchSize: 10,
        maxTimeMS: 15_000,
      }),
    ).toEqual({
      aggregate: 'orders',
      pipeline: [
        { $match: { status: 'paid' } },
        { $sort: { total: -1 } },
        { $skip: 20 },
        { $limit: 10 },
        { $project: { total: 1 } },
      ],
      explain: true,
      maxTimeMS: 15_000,
    })
  })

  test('leaves out an empty filter and a zero skip or limit', () => {
    expect(
      explainCommand({ find: 'orders', filter: {}, skip: 0, limit: 0 }),
    ).toEqual({ aggregate: 'orders', pipeline: [], explain: true })
  })

  test('explains an aggregation without its cursor', () => {
    const command = explainCommand(
      aggregateCommand('orders', [{ $match: { a: 1 } }]),
    )
    expect(command).not.toHaveProperty('cursor')
    expect(command.explain).toBe(true)
    expect(command.pipeline).toEqual([{ $match: { a: 1 } }])
  })

  test('explains a count and a distinct as pipelines', () => {
    expect(explainCommand({ count: 'orders', query: { a: 1 } })).toEqual({
      aggregate: 'orders',
      pipeline: [{ $match: { a: 1 } }, { $count: 'count' }],
      explain: true,
    })
    expect(explainCommand({ distinct: 'orders', key: 'status' })).toEqual({
      aggregate: 'orders',
      pipeline: [{ $group: { _id: '$status' } }],
      explain: true,
    })
  })

  test('refuses a write, which only the explain command can plan', () => {
    expect(() => explainCommand({ update: 'orders', updates: [] })).toThrow(
      MongoCommandUnavailableError,
    )
  })
})

describe('assertMongoExecutionCommand', () => {
  test('lets every command the API runs through', () => {
    for (const name of MONGO_EXECUTION_COMMANDS) {
      expect(() =>
        assertMongoExecutionCommand({ [name]: 'orders' }),
      ).not.toThrow()
    }
  })

  test('stops commands the API refuses before they are sent', () => {
    for (const command of [
      { dbStats: 1 },
      { explain: { find: 'orders' } },
      { renameCollection: 'a.b', to: 'a.c' },
      { killOp: 1, op: 1 },
      { find: 'orders', $db: 'admin' },
      { aggregate: 1, pipeline: [{ $currentOp: {} }], cursor: {} },
      {
        aggregate: 'orders',
        pipeline: [{ $facet: { a: [{ $listSessions: {} }] } }],
        cursor: {},
      },
    ]) {
      expect(() => assertMongoExecutionCommand(command)).toThrow(
        MongoCommandUnavailableError,
      )
    }
  })

  test('takes a refused stage name inside a filter as data', () => {
    expect(() =>
      assertMongoExecutionCommand({
        find: 'orders',
        filter: { $currentOp: 1 },
      }),
    ).not.toThrow()
  })
})

describe('databaseStorageCommand', () => {
  test('reads every collection in one aggregation', () => {
    const command = databaseStorageCommand(['a', 'b', 'c'])
    expect(command.aggregate).toBe('a')
    const pipeline = command.pipeline as Record<string, unknown>[]
    expect(Object.keys(pipeline[0])).toEqual(['$collStats'])
    expect(pipeline.slice(2).map((stage) => stage.$unionWith)).toEqual([
      { coll: 'b', pipeline: pipeline.slice(0, 2) },
      { coll: 'c', pipeline: pipeline.slice(0, 2) },
    ])
  })

  test('sums the storage rows into database totals', () => {
    const stats = parseDatabaseStats(
      'shop',
      [
        {
          name: 'a',
          type: 'collection',
          options: {},
          readOnly: false,
          uuid: null,
        },
        { name: 'v', type: 'view', options: {}, readOnly: true, uuid: null },
      ],
      [
        {
          count: { $numberInt: '3' },
          size: 300,
          storageSize: 4096,
          nindexes: 1,
          totalIndexSize: 4096,
        },
        {
          count: 1,
          size: 100,
          storageSize: 4096,
          nindexes: 2,
          totalIndexSize: 8192,
        },
      ],
    )
    expect(stats).toMatchObject({
      name: 'shop',
      collections: 1,
      views: 1,
      objects: 4,
      dataSize: 400,
      avgObjSize: 100,
      storageSize: 8192,
      indexes: 3,
      indexSize: 12288,
      totalSize: 20480,
    })
  })
})

describe('updateProfilerCommand', () => {
  test('sends the sample rate as a double without rounding', () => {
    const rate = (sampleRate: number) =>
      updateProfilerCommand({ level: 1, slowms: 100, sampleRate }).sampleRate
    expect(rate(0.125)).toEqual({ $numberDouble: '0.125' })
    expect(rate(1)).toEqual({ $numberDouble: '1.0' })
    expect(rate(0.005)).toEqual({ $numberDouble: '0.005' })
  })
})

describe('MONGO_STAGE_OPERATORS', () => {
  test('leaves out $documents, which needs a database aggregation', () => {
    expect(MONGO_STAGE_OPERATORS as readonly string[]).not.toContain(
      '$documents',
    )
    expect(MONGO_STAGE_TEMPLATES).not.toHaveProperty('$documents')
    for (const operator of MONGO_STAGE_OPERATORS) {
      expect(MONGO_STAGE_TEMPLATES).toHaveProperty(operator)
    }
  })
})

describe('validateCollectionCommand', () => {
  test('checks in the background unless the check is full', () => {
    expect(validateCollectionCommand('orders')).toEqual({
      validate: 'orders',
      full: false,
      background: true,
    })
    expect(validateCollectionCommand('orders', true)).toEqual({
      validate: 'orders',
      full: true,
    })
    expect(validateCollectionCommand('orders', false, false)).toEqual({
      validate: 'orders',
      full: false,
    })
  })

  test('knows the error of a collection newer than the checkpoint', () => {
    expect(
      isValidateBeforeCheckpoint(
        new Error("Collection 'shop.audit' does not exist to validate."),
      ),
    ).toBe(true)
    expect(
      isValidateBeforeCheckpoint(new Error('Cannot validate a view')),
    ).toBe(false)
  })
})

describe('aggregateCommand', () => {
  test('passes hint, let, comment and bypassDocumentValidation', () => {
    expect(
      aggregateCommand('orders', [], {
        hint: { status: 1 },
        let: { min: 2 },
        comment: 'audit',
        bypassDocumentValidation: true,
      }),
    ).toMatchObject({
      hint: { status: 1 },
      let: { min: 2 },
      comment: 'audit',
      bypassDocumentValidation: true,
    })
    const plain = aggregateCommand('orders', [], { let: {}, hint: {} })
    expect(plain).not.toHaveProperty('let')
    expect(plain).not.toHaveProperty('hint')
    expect(plain).not.toHaveProperty('comment')
  })
})

describe('isKillOpUnauthorized', () => {
  test('reads a 403 or MongoDB "not authorized" as an operation that ended', () => {
    expect(isKillOpUnauthorized({ code: 403, message: 'Forbidden' })).toBe(true)
    expect(
      isKillOpUnauthorized({
        code: 400,
        message: 'not authorized on admin to execute command { killOp: 1 }',
      }),
    ).toBe(true)
    expect(isKillOpUnauthorized({ code: 500, message: 'Server error' })).toBe(
      false,
    )
    expect(isKillOpUnauthorized(null)).toBe(false)
  })
})

describe('MONGO_STAGE_TEMPLATES', () => {
  test('every template is valid shell syntax', () => {
    for (const [operator, template] of Object.entries(MONGO_STAGE_TEMPLATES)) {
      expect(() => parseShell(template), operator).not.toThrow()
      if (template.trimStart().startsWith('{'))
        expect(() => parseShellDocument(template), operator).not.toThrow()
      if (template.trimStart().startsWith('['))
        expect(() => parseShellArray(template), operator).not.toThrow()
    }
  })
})
