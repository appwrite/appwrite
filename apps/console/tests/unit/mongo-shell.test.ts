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
