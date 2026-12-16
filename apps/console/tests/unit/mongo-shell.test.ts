import { describe, expect, test } from 'bun:test'
import { parseShellScript, ShellParseError } from '../../src/lib/mongo/ejson'
import {
  formatShellScript,
  isWriteCommand,
  MONGO_SHELL_PAGE_SIZE,
  MongoShellError,
  planScript,
  planStatement,
  type MongoShellPlan,
  shellCollection,
  type MongoShellStep,
} from '../../src/lib/mongo/shell'

const context = { databaseName: 'shop' }

function plan(text: string): MongoShellPlan {
  const [statement, ...rest] = parseShellScript(text)
  expect(rest).toHaveLength(0)
  return planStatement(statement, context)
}

function step(text: string): MongoShellStep {
  const result = plan(text)
  if (result.kind !== 'run')
    throw new Error(`Expected a command, got ${result.kind}`)
  return result.step
}

const int = (value: number) => ({ $numberInt: String(value) })

describe('parseShellScript', () => {
  test('splits statements on lines and semicolons', () => {
    const statements = parseShellScript(
      "db.orders.find({ status: 'paid' })\nshow collections; db.orders.countDocuments()",
    )
    expect(statements.map((statement) => statement.kind)).toEqual([
      'expression',
      'keyword',
      'expression',
    ])
    expect(statements[0].text).toBe("db.orders.find({ status: 'paid' })")
    expect(statements[1]).toMatchObject({
      keyword: 'show',
      argument: 'collections',
    })
  })

  test('continues a chain on lines that start with a dot', () => {
    const [statement, ...rest] = parseShellScript(
      'db.orders\n  .find({})\n  // newest first\n  .sort({ createdAt: -1 })\n  .limit(5)',
    )
    expect(rest).toHaveLength(0)
    if (statement.kind !== 'expression')
      throw new Error('Expected an expression')
    expect(statement.calls.map((call) => call.name)).toEqual([
      'db',
      'orders',
      'find',
      'sort',
      'limit',
    ])
  })

  test('reads values with shell syntax as arguments', () => {
    const [statement] = parseShellScript(
      'db.orders.find({ _id: ObjectId("65f1c2a9e4b0a1b2c3d4e5f6"), at: { $gte: ISODate("2026-01-01") } })',
    )
    if (statement.kind !== 'expression')
      throw new Error('Expected an expression')
    expect(statement.calls[2].args?.[0]).toEqual({
      _id: { $oid: '65f1c2a9e4b0a1b2c3d4e5f6' },
      at: { $gte: { $date: { $numberLong: '1767225600000' } } },
    })
  })

  test('rejects JavaScript with a clear message', () => {
    expect(() => parseShellScript('const x = db.orders.findOne()')).toThrow(
      ShellParseError,
    )
    expect(() => parseShellScript('const x = db.orders.findOne()')).toThrow(
      /not supported/,
    )
    expect(() => parseShellScript('x = 1')).toThrow(
      /Variables are not supported/,
    )
  })

  test('rejects two statements on one line without a semicolon', () => {
    expect(() => parseShellScript('db.a.find() db.b.find()')).toThrow(
      ShellParseError,
    )
  })
})

describe('planStatement', () => {
  test('pages a find with its cursor options', () => {
    const first = step(
      "db.orders.find({ status: 'paid' }, { total: 1 }).sort({ total: -1 }).skip(10)",
    )
    expect(first.command).toMatchObject({
      find: 'orders',
      filter: { status: 'paid' },
      projection: { total: int(1) },
      sort: { total: int(-1) },
      skip: 10,
      limit: MONGO_SHELL_PAGE_SIZE + 1,
      batchSize: MONGO_SHELL_PAGE_SIZE + 1,
    })
    // A find on a view runs as an aggregation, which rejects singleBatch.
    expect(first.command).not.toHaveProperty('singleBatch')

    const rows = Array.from(
      { length: MONGO_SHELL_PAGE_SIZE + 1 },
      (_, index) => ({ n: int(index) }),
    )
    const output = first.read(rows)
    if (output.type !== 'documents') throw new Error('Expected documents')
    expect(output.documents).toHaveLength(MONGO_SHELL_PAGE_SIZE)
    expect(output.more?.command).toMatchObject({
      skip: 10 + MONGO_SHELL_PAGE_SIZE,
    })
  })

  test('stops paging at the limit', () => {
    const first = step('db.orders.find().limit(25)')
    expect(first.command).toMatchObject({ limit: MONGO_SHELL_PAGE_SIZE + 1 })
    const rows = Array.from({ length: MONGO_SHELL_PAGE_SIZE + 1 }, () => ({}))
    const output = first.read(rows)
    if (output.type !== 'documents' || !output.more)
      throw new Error('Expected a next page')
    expect(output.more.command).toMatchObject({
      skip: MONGO_SHELL_PAGE_SIZE,
      limit: 5,
    })
    const last = output.more.read(Array.from({ length: 5 }, () => ({})))
    expect(last).toMatchObject({ type: 'documents', more: null })
  })

  test('explains a find before or after the method', () => {
    for (const text of [
      'db.orders.find({ total: { $gt: 10 } }).explain("executionStats")',
      'db.orders.explain("executionStats").find({ total: { $gt: 10 } })',
    ]) {
      const { command } = step(text)
      expect(command.verbosity).toBe('executionStats')
      expect(command.explain).toMatchObject({
        find: 'orders',
        filter: { total: { $gt: int(10) } },
      })
    }
  })

  test('counts documents with an aggregation', () => {
    const { command, read } = step(
      "db.orders.countDocuments({ status: 'paid' })",
    )
    expect(command).toMatchObject({
      aggregate: 'orders',
      pipeline: [
        { $match: { status: 'paid' } },
        { $group: { _id: 1, n: { $sum: 1 } } },
      ],
    })
    expect(read([{ _id: int(1), n: int(42) }])).toEqual({
      type: 'value',
      value: 42,
    })
    expect(read([])).toEqual({ type: 'value', value: 0 })
  })

  test('gives a new document an id and reports it', () => {
    const { command, read } = step("db.orders.insertOne({ status: 'new' })")
    const [document] = command.documents as { _id: { $oid: string } }[]
    expect(document._id.$oid).toHaveLength(24)
    expect(Object.keys(document)[0]).toBe('_id')
    expect(read([{ n: int(1), ok: { $numberDouble: '1.0' } }])).toEqual({
      type: 'value',
      value: { acknowledged: true, insertedId: document._id },
    })
  })

  test('fails a write that the server rejected', () => {
    const { read } = step('db.orders.insertOne({ _id: 1 })')
    expect(() =>
      read([
        {
          n: int(0),
          writeErrors: [
            { index: int(0), code: int(11000), errmsg: 'E11000 duplicate key' },
          ],
        },
      ]),
    ).toThrow(/E11000/)
  })

  test('needs update operators unless the statement replaces', () => {
    expect(() =>
      plan("db.orders.updateOne({ _id: 1 }, { status: 'paid' })"),
    ).toThrow(MongoShellError)
    const { command } = step(
      "db.orders.updateMany({}, { $set: { status: 'paid' } }, { upsert: true })",
    )
    expect(command).toMatchObject({
      update: 'orders',
      updates: [
        { q: {}, u: { $set: { status: 'paid' } }, multi: true, upsert: true },
      ],
    })
    expect(() =>
      plan('db.orders.replaceOne({ _id: 1 }, { $set: { a: 1 } })'),
    ).toThrow(/replacement/)
  })

  test('reads update replies like mongosh', () => {
    const { read } = step(
      'db.orders.updateOne({ _id: 1 }, { $set: { a: 1 } }, { upsert: true })',
    )
    expect(
      read([
        {
          n: int(1),
          nModified: int(0),
          upserted: [{ index: int(0), _id: int(1) }],
        },
      ]),
    ).toEqual({
      type: 'value',
      value: {
        acknowledged: true,
        insertedId: int(1),
        matchedCount: 0,
        modifiedCount: 0,
        upsertedCount: 1,
      },
    })
  })

  test('deletes one or many', () => {
    expect(step('db.orders.deleteOne({ a: 1 })').command).toMatchObject({
      deletes: [{ q: { a: int(1) }, limit: 1 }],
    })
    expect(step('db.orders.deleteMany({})').command).toMatchObject({
      deletes: [{ q: {}, limit: 0 }],
    })
  })

  test('renames on the admin database with full names', () => {
    expect(step("db.orders.renameCollection('archive')").command).toEqual({
      renameCollection: 'shop.orders',
      to: 'shop.archive',
      dropTarget: false,
      $db: 'admin',
    })
  })

  test('names a new index like the server', () => {
    const { command, read } = step(
      'db.orders.createIndex({ status: 1, total: -1 }, { unique: true })',
    )
    expect(command).toEqual({
      createIndexes: 'orders',
      indexes: [
        {
          unique: true,
          key: { status: int(1), total: int(-1) },
          name: 'status_1_total_-1',
        },
      ],
    })
    expect(read([{ ok: int(1) }])).toEqual({
      type: 'value',
      value: 'status_1_total_-1',
    })
  })

  test('finds collections by name, with dots or brackets', () => {
    expect(step('db.system.profile.find()').command).toMatchObject({
      find: 'system.profile',
    })
    expect(step("db['order items'].findOne()").command).toMatchObject({
      find: 'order items',
      limit: 1,
    })
    expect(
      step("db.getCollection('orders').estimatedDocumentCount()").command,
    ).toEqual({ count: 'orders' })
  })

  test('lists collections without system ones', () => {
    const { read } = step('show collections')
    expect(
      read([
        { name: 'orders' },
        { name: 'system.views' },
        { name: 'customers' },
      ]),
    ).toEqual({
      type: 'names',
      names: ['customers', 'orders'],
    })
  })

  test('runs database commands', () => {
    expect(step('db.runCommand({ ping: 1 })').command).toEqual({ ping: int(1) })
    expect(step("db.adminCommand('listDatabases')").command).toEqual({
      listDatabases: 1,
      $db: 'admin',
    })
    expect(step('db.setProfilingLevel(1, { slowms: 50 })').command).toEqual({
      profile: 1,
      slowms: int(50),
    })
  })

  test('answers shell keywords locally', () => {
    expect(plan('it')).toEqual({ kind: 'more' })
    expect(plan('cls')).toEqual({ kind: 'clear' })
    expect(plan('use shop')).toMatchObject({ kind: 'local' })
    expect(() => plan('use other')).toThrow(/this database/)
    expect(plan('db')).toEqual({
      kind: 'local',
      output: { type: 'text', text: 'shop' },
    })
  })

  test('points at what it cannot run', () => {
    const text = 'db.orders.find()\nfoo.bar()'
    let error: unknown
    try {
      planScript(text, context)
    } catch (caught) {
      error = caught
    }
    expect(error).toBeInstanceOf(MongoShellError)
    expect((error as MongoShellError).offset).toBe(text.indexOf('foo'))
    expect(() => plan('db.orders.find().forEach(printjson)')).toThrow()
    expect(() => plan('db.orders.watch()')).toThrow(/Change streams/)
  })
})

describe('mongosh options', () => {
  test('aggregate() passes hint, let, comment and bypassDocumentValidation', () => {
    const { command } = step(
      "db.orders.aggregate([{ $match: {} }], { hint: 'status_1', let: { min: 2 }, comment: 'audit', bypassDocumentValidation: true, batchSize: 5 })",
    )
    expect(command).toMatchObject({
      aggregate: 'orders',
      hint: 'status_1',
      let: { min: int(2) },
      comment: 'audit',
      bypassDocumentValidation: true,
    })
    // The shell reads a page per batch, so its own batch size stays.
    expect(command.cursor).toEqual({ batchSize: MONGO_SHELL_PAGE_SIZE + 1 })
  })

  test('countDocuments() and distinct() pass a hint', () => {
    expect(
      step('db.orders.countDocuments({ a: 1 }, { hint: { a: 1 } })').command,
    ).toMatchObject({ aggregate: 'orders', hint: { a: int(1) } })
    expect(
      step(
        "db.orders.distinct('status', {}, { hint: 'status_1', maxTimeMS: 500 })",
      ).command,
    ).toEqual({
      distinct: 'orders',
      key: 'status',
      hint: 'status_1',
      maxTimeMS: 500,
    })
  })

  test('findOneAndUpdate() passes maxTimeMS, let, comment and bypassDocumentValidation', () => {
    expect(
      step(
        "db.orders.findOneAndUpdate({ $expr: { $eq: ['$n', '$$v'] } }, { $set: { a: 1 } }, { maxTimeMS: 500, let: { v: 2 }, comment: 'c', bypassDocumentValidation: true })",
      ).command,
    ).toMatchObject({
      findAndModify: 'orders',
      maxTimeMS: 500,
      let: { v: int(2) },
      comment: 'c',
      bypassDocumentValidation: true,
    })
    expect(
      step('db.orders.findOneAndDelete({}, { bypassDocumentValidation: true })')
        .command,
    ).not.toHaveProperty('bypassDocumentValidation')
  })

  test('updates pass let and bypassDocumentValidation', () => {
    expect(
      step(
        "db.orders.updateMany({}, [{ $set: { w: '$$x' } }], { let: { x: 7 }, bypassDocumentValidation: true })",
      ).command,
    ).toMatchObject({
      update: 'orders',
      let: { x: int(7) },
      bypassDocumentValidation: true,
    })
  })
})

describe('db.currentOp', () => {
  const stage = (text: string) => {
    const { command } = step(text)
    return command.pipeline as Record<string, unknown>[]
  }

  test('leaves idle connections out by default', () => {
    expect(stage('db.currentOp()')).toEqual([
      {
        $currentOp: {
          allUsers: false,
          idleConnections: false,
          idleSessions: false,
          localOps: false,
        },
      },
    ])
  })

  test('takes true or $all for idle connections and sessions', () => {
    for (const text of ['db.currentOp(true)', 'db.currentOp({ $all: true })']) {
      expect(stage(text)[0]).toMatchObject({
        $currentOp: { idleConnections: true, idleSessions: true },
      })
    }
  })

  test('filters on the other fields and drops $ownOps', () => {
    const pipeline = stage('db.currentOp({ $ownOps: true, active: true })')
    expect(pipeline[1]).toEqual({ $match: { active: true } })
    expect(pipeline[0]).toMatchObject({ $currentOp: { allUsers: false } })
    const { read, command } = step('db.currentOp()')
    expect(command.$db).toBe('admin')
    expect(read([{ opid: int(1) }])).toEqual({
      type: 'value',
      value: { inprog: [{ opid: int(1) }], ok: 1 },
    })
  })
})

describe('db.collection.stats', () => {
  const storageStats = {
    size: int(116),
    count: int(3),
    avgObjSize: int(38),
    storageSize: int(4096),
    freeStorageSize: int(0),
    capped: false,
    wiredTiger: { uri: 'statistics:table:x' },
    nindexes: int(1),
    indexBuilds: [],
    totalIndexSize: int(4096),
    totalSize: int(8192),
    indexSizes: { _id_: int(4096) },
    scaleFactor: int(1),
  }

  test('flattens the storage statistics like mongosh', () => {
    const { command, read } = step('db.orders.stats()')
    expect(command.pipeline).toEqual([{ $collStats: { storageStats: {} } }])
    const output = read([{ ns: 'shop.orders', storageStats }])
    if (output.type !== 'value') throw new Error('Expected a value')
    expect(Object.keys(output.value as object)).toEqual([
      'ns',
      'size',
      'count',
      'avgObjSize',
      'storageSize',
      'freeStorageSize',
      'capped',
      'nindexes',
      'indexBuilds',
      'totalIndexSize',
      'totalSize',
      'indexSizes',
      'scaleFactor',
      'ok',
    ])
    expect(output.value).toMatchObject({
      ns: 'shop.orders',
      size: int(116),
      ok: 1,
    })
  })

  test('passes a scale as a number or an option', () => {
    for (const text of [
      'db.orders.stats(1024)',
      'db.orders.stats({ scale: 1024 })',
    ]) {
      expect(step(text).command.pipeline).toEqual([
        { $collStats: { storageStats: { scale: 1024 } } },
      ])
    }
    expect(() => plan('db.orders.stats(0)')).toThrow(MongoShellError)
  })
})

describe('insertMany failures', () => {
  test('say how many documents went in, like MongoBulkWriteError', () => {
    const { read, command } = step(
      'db.orders.insertMany([{ _id: 1 }, { _id: 2 }, { _id: 3 }], { ordered: false })',
    )
    expect(command.ordered).toBe(false)
    expect(() =>
      read([
        {
          n: int(2),
          writeErrors: [
            { index: int(1), code: int(11000), errmsg: 'E11000 duplicate key' },
          ],
        },
      ]),
    ).toThrow('E11000 duplicate key\nInserted 2 of 3 documents.')
  })

  test('a single insertOne keeps the plain error', () => {
    const { read } = step('db.orders.insertOne({ _id: 1 })')
    expect(() =>
      read([
        {
          n: int(0),
          writeErrors: [
            { index: int(0), code: int(11000), errmsg: 'E11000 duplicate key' },
          ],
        },
      ]),
    ).toThrow(/^E11000 duplicate key$/)
  })
})

describe('validate', () => {
  test('sends what was asked, like mongosh', () => {
    expect(step('db.orders.validate()').command).toEqual({
      validate: 'orders',
      full: false,
    })
    expect(step('db.orders.validate(true)').command).toEqual({
      validate: 'orders',
      full: true,
    })
    expect(
      Object.keys(step('db.orders.validate({ background: true })').command),
    ).toEqual(['validate', 'full', 'background'])
  })
})

describe('isWriteCommand', () => {
  test('tells writes from reads', () => {
    expect(isWriteCommand(step('db.orders.insertOne({})').command)).toBe(true)
    expect(isWriteCommand(step('db.orders.drop()').command)).toBe(true)
    expect(
      isWriteCommand(
        step("db.orders.aggregate([{ $match: {} }, { $out: 'copy' }])").command,
      ),
    ).toBe(true)
    expect(isWriteCommand(step('db.orders.find()').command)).toBe(false)
    expect(
      isWriteCommand(step('db.orders.aggregate([{ $match: {} }])').command),
    ).toBe(false)
  })
})

describe('formatShellScript', () => {
  test('keeps short statements on one line and the text between them', () => {
    expect(
      formatShellScript(
        "// paid orders\ndb.orders.find({status:'paid'})  ;\nshow collections",
      ),
    ).toBe(
      "// paid orders\ndb.orders.find({ status: 'paid' })  ;\nshow collections",
    )
  })

  test('breaks a long chain into one call per line', () => {
    const formatted = formatShellScript(
      "db.orders.find({ status: 'paid', total: { $gt: 100 } }, { total: 1, customer: 1 }).sort({ total: -1 }).limit(10)",
    )
    expect(formatted).toBe(
      "db.orders\n  .find({ status: 'paid', total: { $gt: 100 } }, { total: 1, customer: 1 })\n  .sort({ total: -1 })\n  .limit(10)",
    )
    expect(formatShellScript(formatted)).toBe(formatted)
  })

  test('keeps small values on one line inside a long argument', () => {
    const formatted = formatShellScript(
      "db.orders.aggregate([{ $match: { status: 'delivered' } }, { $group: { _id: '$currency', orders: { $sum: 1 }, revenue: { $sum: '$total' } } }, { $sort: { revenue: -1 } }])",
    )
    expect(formatted).toBe(
      [
        'db.orders.aggregate([',
        "  { $match: { status: 'delivered' } },",
        '  {',
        '    $group: {',
        "      _id: '$currency',",
        '      orders: { $sum: 1 },',
        "      revenue: { $sum: '$total' }",
        '    }',
        '  },',
        '  { $sort: { revenue: -1 } }',
        '])',
      ].join('\n'),
    )
    expect(formatShellScript(formatted)).toBe(formatted)
  })

  test('leaves a statement with a comment inside as written', () => {
    const text = 'db.orders.find({\n  status: "paid", // only paid\n})'
    expect(formatShellScript(text)).toBe(text)
  })

  test('names collections that are not identifiers', () => {
    expect(shellCollection('orders')).toBe('db.orders')
    expect(shellCollection('order items')).toBe(
      "db.getCollection('order items')",
    )
    expect(shellCollection('2026')).toBe("db.getCollection('2026')")
  })

  test('quotes a collection name so it reads back as one statement', () => {
    // Escaping only the quote would end the string at `\'` and run the rest.
    const name = "a\\'); db.dropDatabase(); //"
    expect(step(`${shellCollection(name)}.find()`).command).toMatchObject({
      find: name,
    })
  })
})
