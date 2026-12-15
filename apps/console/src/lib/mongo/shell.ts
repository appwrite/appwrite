/**
 * The Console's MongoDB shell. It reads mongosh statements, turns each one into
 * a database command for the executions API, and turns the reply back into what
 * mongosh would print. Arguments are values, not JavaScript, so variables,
 * functions and callbacks are not supported.
 */
import {
  aggregateCommand,
  collModCommand,
  currentOpCommand,
  deleteCommand,
  explainCommand,
  findCommand,
  insertCommand,
  killOpCommand,
  MONGO_ADMIN_DATABASE,
  MONGO_WRITE_STAGES,
  parseWriteResult,
  renameCollectionCommand,
  stageOperator,
  updateCommand,
  validateCollectionCommand,
  type MongoCommand,
  type MongoExplainVerbosity,
  type MongoFindQuery,
} from './commands'
import {
  formatShell,
  formatShellFit,
  isEJsonObject,
  newObjectId,
  numberValue,
  parseShellScript,
  quoteShellString,
  type EJson,
  type EJsonObject,
  type ShellCall,
  type ShellStatement,
} from './ejson'

/** Documents shown per page of a cursor; `it` shows the next page. */
export const MONGO_SHELL_PAGE_SIZE = 20

export type MongoShellOutput =
  | { type: 'documents'; documents: EJsonObject[]; more: MongoShellStep | null }
  | { type: 'value'; value: EJson }
  | { type: 'explain'; explain: EJsonObject }
  | { type: 'names'; names: string[] }
  | { type: 'text'; text: string }

/** One command to run, and how to read its rows. */
export type MongoShellStep = {
  command: MongoCommand
  read: (rows: EJsonObject[]) => MongoShellOutput
}

export type MongoShellPlan =
  | { kind: 'run'; step: MongoShellStep }
  | { kind: 'local'; output: MongoShellOutput }
  /** `it`: the next page of the last cursor. */
  | { kind: 'more' }
  /** `cls`: clear the output. */
  | { kind: 'clear' }

export type MongoShellContext = {
  /** The server-side name of the database the shell works on. */
  databaseName: string
}

/** A statement the shell cannot run, with where it went wrong in the script. */
export class MongoShellError extends Error {
  readonly offset: number

  constructor(message: string, offset: number) {
    super(message)
    this.name = 'MongoShellError'
    this.offset = offset
  }
}

export { parseShellScript }

export const MONGO_SHELL_HELP = `The shell runs MongoDB shell commands on this database, one statement per line or separated by ";".

Collections
  db.<collection>.find(filter, projection).sort({ field: -1 }).limit(10)
  db.<collection>.findOne(filter)
  db.<collection>.aggregate([ { $match: { … } }, { $group: { … } } ])
  db.<collection>.countDocuments(filter) · estimatedDocumentCount() · distinct(field, filter)
  db.<collection>.insertOne(document) · insertMany([ … ])
  db.<collection>.updateOne(filter, { $set: { … } }) · updateMany · replaceOne
  db.<collection>.deleteOne(filter) · deleteMany(filter)
  db.<collection>.findOneAndUpdate · findOneAndReplace · findOneAndDelete
  db.<collection>.createIndex({ field: 1 }, options) · getIndexes() · dropIndex(name)
  db.<collection>.find(filter).explain("executionStats")
  db.<collection>.stats() · validate() · renameCollection(name) · drop()

Database
  show collections · db.getCollectionNames() · db.stats()
  db.createCollection(name, options) · db.createView(name, source, pipeline)
  db.runCommand({ … }) · db.currentOp() · db.killOp(opid)
  db.getProfilingStatus() · db.setProfilingLevel(1, { slowms: 100 })

Shell
  it    show the next page of the last result
  cls   clear the output

Values use shell syntax: ObjectId("…"), ISODate("…"), Long("…"), Double(…), Decimal128("…"), /regex/i.
Numbers are typed as in mongosh: a whole number in the Int32 range is an Int32, any other number a Double.`

const CURSOR_COMMANDS = new Set([
  'find',
  'aggregate',
  'listCollections',
  'listIndexes',
])

const WRITE_COMMANDS = new Set([
  'insert',
  'update',
  'delete',
  'findAndModify',
  'create',
  'drop',
  'createIndexes',
  'dropIndexes',
  'collMod',
  'renameCollection',
  'dropDatabase',
])

/** Whether a command changes data or collections, so cached views must refresh. */
export function isWriteCommand(command: MongoCommand): boolean {
  const name = Object.keys(command)[0] ?? ''
  if (WRITE_COMMANDS.has(name)) return true
  if (name === 'aggregate' && Array.isArray(command.pipeline)) {
    return command.pipeline.some((stage) => {
      const operator = stageOperator(stage as EJson)
      return (
        operator !== null &&
        (MONGO_WRITE_STAGES as readonly string[]).includes(operator)
      )
    })
  }
  return false
}

/** Plan one statement; throws `MongoShellError` when it cannot run. */
export function planStatement(
  statement: ShellStatement,
  context: MongoShellContext,
): MongoShellPlan {
  if (statement.kind === 'keyword') return planKeyword(statement, context)
  const [root, ...calls] = statement.calls
  if (root.name !== 'db') {
    if (
      root.name === 'print' ||
      root.name === 'printjson' ||
      root.name === 'console'
    ) {
      fail(`${root.name}() is not needed: the shell shows every result`, root)
    }
    fail(
      `Unknown name "${root.name}". Statements start with db, like db.orders.find()`,
      root,
    )
  }
  if (calls.length === 0)
    return local({ type: 'text', text: context.databaseName })
  const first = calls[0]
  if (first.name === 'getCollection' && first.args !== null) {
    const name = first.args[0]
    if (typeof name !== 'string' || !name)
      fail('getCollection() expects a collection name', first)
    return planCollection(name, calls.slice(1), first, context)
  }
  if (first.args !== null) return planDatabase(first, calls.slice(1), context)
  let index = 0
  const parts: string[] = []
  while (index < calls.length && calls[index].args === null) {
    parts.push(calls[index].name)
    index += 1
  }
  const collection = parts.join('.')
  if (index === calls.length) {
    return local({
      type: 'text',
      text: `${context.databaseName}.${collection}`,
    })
  }
  return planCollection(collection, calls.slice(index), first, context)
}

/** Plan a whole script; throws on the first statement that cannot run. */
export function planScript(
  text: string,
  context: MongoShellContext,
): { statement: ShellStatement; plan: MongoShellPlan }[] {
  return parseShellScript(text).map((statement) => ({
    statement,
    plan: planStatement(statement, context),
  }))
}

/** How the shell names a collection: `db.orders`, or `db.getCollection('order items')`. */
export function shellCollection(name: string): string {
  return isIdentifier(name)
    ? `db.${name}`
    : `db.getCollection(${quoteShellString(name)})`
}

function isIdentifier(name: string): boolean {
  if (!name) return false
  for (let index = 0; index < name.length; index += 1) {
    const char = name[index]
    const letter =
      (char >= 'a' && char <= 'z') ||
      (char >= 'A' && char <= 'Z') ||
      char === '_' ||
      char === '$'
    if (!letter && !(index > 0 && char >= '0' && char <= '9')) return false
  }
  return true
}

/** Lines of a formatted script stay this short when they can. */
const FORMAT_WIDTH = 80

/**
 * Lay out every statement the same way: values in shell syntax, and a long
 * chain broken into one call per line. Text between statements, such as
 * comments, stays; a statement with a comment inside it is left as written.
 * Throws `ShellParseError` when the script does not parse.
 */
export function formatShellScript(text: string): string {
  const statements = parseShellScript(text)
  let out = ''
  let cursor = 0
  for (const statement of statements) {
    out += text.slice(cursor, statement.start)
    const original = text.slice(statement.start, statement.end)
    out +=
      statement.kind === 'expression' &&
      !original.includes('//') &&
      !original.includes('/*')
        ? formatExpression(statement.calls, lineIndent(text, statement.start))
        : original
    cursor = statement.end
  }
  return out + text.slice(cursor)
}

function lineIndent(text: string, offset: number): string {
  const lineStart = text.lastIndexOf('\n', offset - 1) + 1
  let end = lineStart
  while (text[end] === ' ' || text[end] === '\t') end += 1
  return text.slice(lineStart, Math.min(end, offset))
}

function formatExpression(calls: ShellCall[], indent: string): string {
  const [root, ...rest] = calls
  let head = root.name
  let index = 0
  // `db.orders` and `db.getCollection('orders')` stay on the first line.
  while (
    index < rest.length &&
    (rest[index].args === null ||
      (index === 0 && rest[index].name === 'getCollection'))
  ) {
    head += formatStep(rest[index], indent)
    index += 1
  }
  const steps = rest.slice(index)
  const oneLine = head + steps.map((step) => formatStep(step, indent)).join('')
  if (indent.length + oneLine.length <= FORMAT_WIDTH && !oneLine.includes('\n'))
    return oneLine
  if (steps.length <= 1)
    return (
      head +
      steps
        .map((step) =>
          formatStep(step, indent, true, indent.length + head.length),
        )
        .join('')
    )
  const inner = `${indent}  `
  return (
    head +
    steps.map((step) => `\n${inner}${formatStep(step, inner, true)}`).join('')
  )
}

function formatStep(
  step: ShellCall,
  indent: string,
  multiline = false,
  column = indent.length,
): string {
  const name = isIdentifier(step.name)
    ? `.${step.name}`
    : `[${quoteShellString(step.name)}]`
  if (step.args === null) return name
  const inline = step.args.map((arg) => formatShell(arg, 0)).join(', ')
  if (!multiline || column + name.length + inline.length + 2 <= FORMAT_WIDTH) {
    return `${name}(${inline})`
  }
  // Each argument starts where the previous one ended, so `([` opens a
  // pipeline on the call's line and its stages sit one level in.
  let out = `${name}(`
  step.args.forEach((arg, index) => {
    if (index > 0) out += ', '
    const lineStart = out.lastIndexOf('\n') + 1
    const at = lineStart === 0 ? column + out.length : out.length - lineStart
    out += formatShellFit(arg, FORMAT_WIDTH, at, indent)
  })
  return `${out})`
}

// ---------------------------------------------------------------- keywords --

function planKeyword(
  statement: Extract<ShellStatement, { kind: 'keyword' }>,
  context: MongoShellContext,
): MongoShellPlan {
  const at = { offset: statement.start }
  const argument = statement.argument
  switch (statement.keyword) {
    case 'it':
      return { kind: 'more' }
    case 'cls':
      return { kind: 'clear' }
    case 'help':
      return local({ type: 'text', text: MONGO_SHELL_HELP })
    case 'exit':
    case 'quit':
      return local({
        type: 'text',
        text: 'There is no session to end: every statement runs on its own.',
      })
    case 'use':
      if (argument === context.databaseName) {
        return local({
          type: 'text',
          text: `already on db ${context.databaseName}`,
        })
      }
      return fail(
        `The shell works with this database (${context.databaseName}) only`,
        at,
      )
    case 'show':
      switch (argument) {
        case 'collections':
        case 'tables':
          return run(
            { listCollections: 1, nameOnly: true, authorizedCollections: true },
            (rows) => ({
              type: 'names',
              names: rows
                .map((row) => row.name)
                .filter(
                  (name): name is string =>
                    typeof name === 'string' && !name.startsWith('system.'),
                )
                .sort((a, b) => a.localeCompare(b)),
            }),
          )
        case 'dbs':
        case 'databases':
          return local({ type: 'names', names: [context.databaseName] })
        case 'profile':
          return run(
            findCommand('system.profile', {
              filter: {},
              sort: { ts: -1 },
              limit: 5,
            }),
            (rows) => ({ type: 'documents', documents: rows, more: null }),
          )
        case 'users':
          return run({ usersInfo: 1 }, (rows) => ({
            type: 'value',
            value: rows[0]?.users ?? [],
          }))
        case 'roles':
          return run({ rolesInfo: 1 }, (rows) => ({
            type: 'value',
            value: rows[0]?.roles ?? [],
          }))
        default:
          return fail(
            argument
              ? `"show ${argument}" is not available. Try show collections`
              : 'show needs a word, like show collections',
            at,
          )
      }
    default:
      return fail(`Unknown command "${statement.keyword}"`, at)
  }
}

// ---------------------------------------------------------------- database --

function planDatabase(
  call: ShellCall,
  rest: ShellCall[],
  context: MongoShellContext,
): MongoShellPlan {
  if (rest.length)
    fail(`Unexpected .${rest[0].name}() after db.${call.name}()`, rest[0])
  switch (call.name) {
    case 'getCollectionNames':
      return run(
        { listCollections: 1, nameOnly: true, authorizedCollections: true },
        (rows) => ({
          type: 'value',
          value: rows
            .map((row) => row.name)
            .filter((name): name is string => typeof name === 'string')
            .sort((a, b) => a.localeCompare(b)),
        }),
      )
    case 'getCollectionInfos':
      return run(
        { listCollections: 1, filter: argDocument(call, 0, 'a filter') ?? {} },
        (rows) => ({
          type: 'value',
          value: rows,
        }),
      )
    case 'createCollection': {
      const name = argString(call, 0, 'a collection name')
      return run(
        { create: name, ...(argDocument(call, 1, 'options') ?? {}) },
        () => ok(),
      )
    }
    case 'createView': {
      const name = argString(call, 0, 'a view name')
      const source = argString(call, 1, 'a source collection')
      const pipeline = argArray(call, 2, 'a pipeline')
      return run(
        {
          create: name,
          viewOn: source,
          pipeline,
          ...(argDocument(call, 3, 'options') ?? {}),
        },
        () => ok(),
      )
    }
    case 'runCommand':
    case 'adminCommand': {
      const value = call.args?.[0]
      let command: MongoCommand
      if (typeof value === 'string' && value) command = { [value]: 1 }
      else if (isEJsonObject(value) && Object.keys(value).length)
        command = { ...value }
      else
        return fail(`${call.name}() expects a command like { ping: 1 }`, call)
      if (call.name === 'adminCommand') command.$db = MONGO_ADMIN_DATABASE
      const name = Object.keys(command)[0]
      return run(command, (rows) =>
        CURSOR_COMMANDS.has(name)
          ? { type: 'documents', documents: rows, more: null }
          : { type: 'value', value: rows[0] ?? {} },
      )
    }
    case 'aggregate': {
      const { pipeline, options } = aggregateArgs(call)
      return run(
        aggregateCommand(1, pipeline, aggregateOptions(options)),
        (rows) => ({
          type: 'documents',
          documents: rows,
          more: null,
        }),
      )
    }
    case 'stats': {
      const scale =
        numberArg(call.args?.[0]) ?? numberArg(objectArg(call.args?.[0])?.scale)
      return run(scale ? { dbStats: 1, scale } : { dbStats: 1 }, (rows) =>
        value(rows[0] ?? {}),
      )
    }
    case 'getName':
      return local({ type: 'text', text: context.databaseName })
    case 'version':
      return run({ buildInfo: 1 }, (rows) => value(rows[0]?.version ?? null))
    case 'serverBuildInfo':
      return run({ buildInfo: 1 }, (rows) => value(rows[0] ?? {}))
    case 'serverStatus':
      return run({ serverStatus: 1 }, (rows) => value(rows[0] ?? {}))
    case 'hello':
    case 'isMaster':
      return run({ hello: 1 }, (rows) => value(rows[0] ?? {}))
    case 'currentOp': {
      // Like mongosh: `currentOp(true)` is `{ $all: true }`, which adds idle
      // connections and sessions; other fields filter the operations.
      // `$ownOps` changes nothing here: the app user only sees its own.
      const input = call.args?.[0]
      const options =
        typeof input === 'boolean'
          ? { $all: input }
          : (argDocument(call, 0, 'a filter') ?? {})
      const filter: EJsonObject = { ...options }
      delete filter.$all
      delete filter.$ownOps
      const idle = options.$all === true || (numberArg(options.$all) ?? 0) !== 0
      return run(
        currentOpCommand({ idle, idleSessions: idle, filter }),
        (rows) => value({ inprog: rows, ok: 1 }),
      )
    }
    case 'killOp': {
      const opid = call.args?.[0]
      if (opid === undefined) fail('killOp() expects an operation id', call)
      return run(killOpCommand(opid), (rows) => value(rows[0] ?? {}))
    }
    case 'getProfilingStatus':
      return run({ profile: -1 }, (rows) => value(rows[0] ?? {}))
    case 'setProfilingLevel': {
      const level = numberArg(call.args?.[0])
      if (level === null || ![0, 1, 2].includes(level))
        fail('setProfilingLevel() expects 0, 1 or 2', call)
      const options = call.args?.[1]
      const command: MongoCommand = { profile: level }
      const slowms = numberArg(options)
      if (slowms !== null) command.slowms = slowms
      else if (isEJsonObject(options)) Object.assign(command, options)
      return run(command, (rows) => value(rows[0] ?? {}))
    }
    case 'dropDatabase':
      return run({ dropDatabase: 1 }, (rows) => value(rows[0] ?? {}))
    case 'help':
      return local({ type: 'text', text: MONGO_SHELL_HELP })
    case 'getSiblingDB':
    case 'getMongo':
      return fail(
        `The shell works with this database (${context.databaseName}) only`,
        call,
      )
    default:
      return fail(`db.${call.name}() is not available in the shell`, call)
  }
}

// -------------------------------------------------------------- collections --

function planCollection(
  collection: string,
  calls: ShellCall[],
  at: { offset: number },
  context: MongoShellContext,
): MongoShellPlan {
  if (!collection) fail('Name the collection, like db.orders.find()', at)
  let [method, ...chain] = calls
  let verbosity: MongoExplainVerbosity | null = null
  if (method.name === 'explain' && method.args !== null) {
    verbosity = explainVerbosity(method)
    ;[method, ...chain] = chain
    if (!method || method.args === null) {
      fail('explain() needs a method after it, like .explain().find({})', at)
    }
  }
  if (method.args === null)
    fail(`Call ${method.name} with parentheses: ${method.name}()`, method)

  switch (method.name) {
    case 'find':
      return planFind(collection, method, chain, verbosity)
    case 'findOne': {
      noChain(method, chain)
      const options = argDocument(method, 2, 'options') ?? {}
      return run(
        findCommand(collection, {
          ...findOptions(options),
          filter: argDocument(method, 0, 'a filter') ?? {},
          projection: argDocument(method, 1, 'a projection'),
          limit: 1,
        }),
        (rows) => value(rows[0] ?? null),
      )
    }
    case 'aggregate':
      return planAggregate(collection, method, chain, verbosity)
    case 'countDocuments':
    case 'count': {
      const options = argDocument(method, 1, 'options') ?? {}
      const pipeline = countPipeline(
        argDocument(method, 0, 'a filter') ?? {},
        options,
      )
      const command = aggregateCommand(
        collection,
        pipeline,
        aggregateOptions(options),
      )
      return explainOr(chain, verbosity, method, command, (rows) =>
        value(numberValue(rows[0]?.n) ?? 0),
      )
    }
    case 'estimatedDocumentCount':
      noChain(method, chain)
      return run({ count: collection }, (rows) =>
        value(numberValue(rows[0]?.n) ?? 0),
      )
    case 'distinct': {
      const field = argString(method, 0, 'a field name')
      const command: MongoCommand = { distinct: collection, key: field }
      const filter = argDocument(method, 1, 'a filter')
      if (filter && Object.keys(filter).length) command.query = filter
      const options = argDocument(method, 2, 'options') ?? {}
      const collation = objectArg(options.collation)
      if (collation) command.collation = collation
      if (typeof options.hint === 'string' || isEJsonObject(options.hint))
        command.hint = options.hint
      const maxTimeMS = numberArg(options.maxTimeMS)
      if (maxTimeMS) command.maxTimeMS = maxTimeMS
      if (options.comment !== undefined) command.comment = options.comment
      return explainOr(chain, verbosity, method, command, (rows) =>
        value(rows[0]?.values ?? []),
      )
    }
    case 'insertOne': {
      noChain(method, chain)
      const document = withId(argDocument(method, 0, 'a document', true)!)
      return run(insertCommand(collection, [document]), (rows) => {
        writeErrors(rows, method)
        return value({ acknowledged: true, insertedId: document._id })
      })
    }
    case 'insertMany':
    case 'insert': {
      noChain(method, chain)
      const input = method.args[0]
      const many = Array.isArray(input)
      const list = many ? input : [input]
      if (!list.length || !list.every((item) => isEJsonObject(item))) {
        fail(
          `${method.name}() expects ${many || method.name === 'insertMany' ? 'an array of documents' : 'a document'}`,
          method,
        )
      }
      const documents = (list as EJsonObject[]).map(withId)
      const command = insertCommand(collection, documents)
      const ordered = objectArg(method.args[1])?.ordered
      if (ordered === false) command.ordered = false
      return run(command, (rows) => {
        // Like mongosh's MongoBulkWriteError, say how many went in: an
        // unordered insert goes on past a failed document, an ordered one
        // keeps the documents before it.
        writeErrors(rows, method, (inserted) =>
          many || documents.length > 1
            ? `Inserted ${inserted} of ${documents.length} documents.`
            : null,
        )
        const insertedIds: EJsonObject = {}
        documents.forEach((document, index) => {
          insertedIds[String(index)] = document._id
        })
        return value({ acknowledged: true, insertedIds })
      })
    }
    case 'updateOne':
    case 'updateMany':
    case 'replaceOne':
    case 'update': {
      const filter = argDocument(method, 0, 'a filter', true)!
      const update = method.args[1]
      const replace = method.name === 'replaceOne'
      checkUpdate(update, replace, method)
      const options = argDocument(method, 2, 'options') ?? {}
      const multi =
        method.name === 'updateMany' ||
        (method.name === 'update' && options.multi === true)
      const command = updateCommand(collection, [
        {
          q: filter,
          u: update as EJsonObject | EJson[],
          multi,
          upsert: options.upsert === true,
          collation: objectArg(options.collation),
          arrayFilters: Array.isArray(options.arrayFilters)
            ? options.arrayFilters
            : undefined,
        },
      ])
      addHint(command.updates, options.hint)
      const variables = objectArg(options.let)
      if (variables) command.let = variables
      if (options.bypassDocumentValidation === true)
        command.bypassDocumentValidation = true
      return explainOr(chain, verbosity, method, command, (rows) => {
        writeErrors(rows, method)
        const reply = rows[0] ?? {}
        const result = parseWriteResult(reply)
        const upserted =
          Array.isArray(reply.upserted) && isEJsonObject(reply.upserted[0])
            ? reply.upserted[0]._id
            : null
        return value({
          acknowledged: true,
          insertedId: upserted ?? null,
          matchedCount: result.n - result.upserted,
          modifiedCount: result.nModified,
          upsertedCount: result.upserted,
        })
      })
    }
    case 'deleteOne':
    case 'deleteMany':
    case 'remove': {
      const filter =
        argDocument(method, 0, 'a filter', method.name !== 'remove') ?? {}
      const second = method.args[1]
      const justOne =
        method.name === 'deleteOne' ||
        (method.name === 'remove' &&
          (second === true || objectArg(second)?.justOne === true))
      const options =
        method.name === 'remove'
          ? {}
          : (argDocument(method, 1, 'options') ?? {})
      const command = deleteCommand(collection, [
        {
          q: filter,
          limit: justOne ? 1 : 0,
          collation: objectArg(options.collation),
        },
      ])
      addHint(command.deletes, options.hint)
      return explainOr(chain, verbosity, method, command, (rows) => {
        writeErrors(rows, method)
        return value({
          acknowledged: true,
          deletedCount: numberValue(rows[0]?.n) ?? 0,
        })
      })
    }
    case 'findOneAndUpdate':
    case 'findOneAndReplace':
    case 'findOneAndDelete': {
      const filter = argDocument(method, 0, 'a filter', true)!
      const remove = method.name === 'findOneAndDelete'
      const command: MongoCommand = { findAndModify: collection, query: filter }
      const options = argDocument(method, remove ? 1 : 2, 'options') ?? {}
      if (remove) command.remove = true
      else {
        const update = method.args[1]
        checkUpdate(update, method.name === 'findOneAndReplace', method)
        command.update = update
        command.new =
          options.returnDocument === 'after' ||
          options.returnNewDocument === true
        if (options.upsert === true) command.upsert = true
        if (Array.isArray(options.arrayFilters))
          command.arrayFilters = options.arrayFilters
      }
      const projection = objectArg(options.projection)
      if (projection) command.fields = projection
      const sort = objectArg(options.sort)
      if (sort) command.sort = sort
      const collation = objectArg(options.collation)
      if (collation) command.collation = collation
      if (options.hint !== undefined) command.hint = options.hint
      const maxTimeMS = numberArg(options.maxTimeMS)
      if (maxTimeMS) command.maxTimeMS = maxTimeMS
      const variables = objectArg(options.let)
      if (variables) command.let = variables
      if (options.comment !== undefined) command.comment = options.comment
      if (!remove && options.bypassDocumentValidation === true)
        command.bypassDocumentValidation = true
      return explainOr(chain, verbosity, method, command, (rows) =>
        value(rows[0]?.value ?? null),
      )
    }
    case 'createIndex':
    case 'ensureIndex':
    case 'createIndexes': {
      noChain(method, chain)
      const many = method.name === 'createIndexes'
      const keys = many
        ? argArray(method, 0, 'an array of index keys')
        : [argDocument(method, 0, 'index keys', true)!]
      const options = argDocument(method, 1, 'options') ?? {}
      const indexes = keys.map((key) => {
        if (!isEJsonObject(key) || !Object.keys(key).length)
          fail('Index keys look like { field: 1 }', method)
        return {
          ...options,
          key,
          name:
            typeof options.name === 'string' && !many
              ? options.name
              : indexName(key),
        }
      })
      return run({ createIndexes: collection, indexes }, () =>
        value(many ? indexes.map((index) => index.name) : indexes[0].name),
      )
    }
    case 'dropIndex':
    case 'dropIndexes': {
      noChain(method, chain)
      const index =
        method.args[0] ?? (method.name === 'dropIndexes' ? '*' : undefined)
      if (index === undefined)
        fail('dropIndex() expects an index name or keys', method)
      return run({ dropIndexes: collection, index }, (rows) =>
        value(rows[0] ?? {}),
      )
    }
    case 'getIndexes':
    case 'getIndices':
    case 'getIndexSpecs':
    case 'getIndexKeys':
      noChain(method, chain)
      return run({ listIndexes: collection }, (rows) =>
        value(
          method.name === 'getIndexKeys'
            ? rows.map((row) => row.key ?? null)
            : rows,
        ),
      )
    case 'hideIndex':
    case 'unhideIndex': {
      noChain(method, chain)
      const index = method.args[0]
      const target =
        typeof index === 'string'
          ? { name: index }
          : isEJsonObject(index)
            ? { keyPattern: index }
            : null
      if (!target)
        fail(`${method.name}() expects an index name or keys`, method)
      return run(
        collModCommand(collection, {
          index: { ...target, hidden: method.name === 'hideIndex' },
        }),
        (rows) => value(rows[0] ?? {}),
      )
    }
    case 'drop':
      noChain(method, chain)
      return run({ drop: collection }, () => value(true))
    case 'renameCollection': {
      noChain(method, chain)
      const to = argString(method, 0, 'a new name')
      return run(
        renameCollectionCommand(
          context.databaseName,
          collection,
          to,
          method.args[1] === true,
        ),
        () => ok(),
      )
    }
    case 'stats':
    case 'dataSize':
    case 'storageSize':
    case 'totalIndexSize':
    case 'totalSize': {
      noChain(method, chain)
      const name = method.name
      // stats(1024) or stats({ scale: 1024 }), as in mongosh.
      const input = method.args[0]
      const scale =
        name === 'stats'
          ? (numberArg(input) ?? numberArg(objectArg(input)?.scale))
          : null
      if (scale !== null && (!Number.isInteger(scale) || scale < 1))
        fail('stats() expects a scale of 1 or more', method)
      return run(
        aggregateCommand(collection, [
          { $collStats: { storageStats: scale ? { scale } : {} } },
        ]),
        (rows) => {
          const stats = rows[0] ?? {}
          const storage = isEJsonObject(stats.storageStats)
            ? stats.storageStats
            : {}
          if (name === 'stats') return value(collectionStats(stats, storage))
          const size = (field: string) => numberValue(storage[field]) ?? 0
          if (name === 'dataSize') return value(size('size'))
          if (name === 'storageSize') return value(size('storageSize'))
          if (name === 'totalIndexSize') return value(size('totalIndexSize'))
          return value(size('storageSize') + size('totalIndexSize'))
        },
      )
    }
    case 'latencyStats':
      noChain(method, chain)
      return run(
        aggregateCommand(collection, [
          { $collStats: { latencyStats: { histograms: true } } },
        ]),
        (rows) => ({
          type: 'documents',
          documents: rows,
          more: null,
        }),
      )
    case 'validate': {
      noChain(method, chain)
      // Like mongosh: validate(true) is a full check, and an options
      // document goes as is, so a background check is one only when asked.
      const options = method.args[0]
      const full = options === true || objectArg(options)?.full === true
      const command: MongoCommand = {
        ...validateCollectionCommand(collection, full, false),
        ...objectArg(options),
      }
      command.validate = collection
      return run(command, (rows) => value(rows[0] ?? {}))
    }
    case 'isCapped':
      noChain(method, chain)
      return run(
        { listCollections: 1, filter: { name: collection } },
        (rows) => {
          const options = objectArg(rows[0]?.options)
          return value(options?.capped === true)
        },
      )
    case 'getName':
      return local({ type: 'text', text: collection })
    case 'getFullName':
      return local({
        type: 'text',
        text: `${context.databaseName}.${collection}`,
      })
    case 'watch':
      return fail('Change streams are not available in the shell', method)
    case 'bulkWrite':
      return fail(
        'bulkWrite() is not available in the shell. Use insertMany, updateMany or deleteMany',
        method,
      )
    case 'mapReduce':
      return fail(
        'mapReduce() is not available. Use aggregate() instead',
        method,
      )
    default:
      return fail(
        `${method.name}() is not a collection method the shell supports`,
        method,
      )
  }
}

function planFind(
  collection: string,
  method: ShellCall,
  chain: ShellCall[],
  prefixVerbosity: MongoExplainVerbosity | null,
): MongoShellPlan {
  const options = argDocument(method, 2, 'options') ?? {}
  const query: MongoFindQuery & { comment?: EJson } = {
    ...findOptions(options),
    filter: argDocument(method, 0, 'a filter') ?? {},
    projection: argDocument(method, 1, 'a projection'),
    limit: 0,
  }
  let limit = numberArg(options.limit)
  let verbosity = prefixVerbosity
  let count: 'count' | 'size' | null = null
  const extra: MongoCommand = {}
  for (const step of chain) {
    if (step.args === null)
      fail(`Call ${step.name} with parentheses: ${step.name}()`, step)
    switch (step.name) {
      case 'sort':
        query.sort = argDocument(step, 0, 'a sort document', true)
        break
      case 'limit':
        limit = Math.abs(numberArg(step.args[0]) ?? 0)
        break
      case 'skip':
        query.skip = numberArg(step.args[0]) ?? 0
        break
      case 'project':
      case 'projection':
        query.projection = argDocument(step, 0, 'a projection', true)
        break
      case 'hint': {
        const hint = step.args[0]
        if (typeof hint !== 'string' && !isEJsonObject(hint))
          fail('hint() expects an index name or keys', step)
        query.hint = hint
        break
      }
      case 'collation':
        query.collation = argDocument(step, 0, 'a collation', true)
        break
      case 'maxTimeMS':
        query.maxTimeMS = numberArg(step.args[0]) ?? undefined
        break
      case 'comment':
        extra.comment = step.args[0] ?? null
        break
      case 'allowDiskUse':
        extra.allowDiskUse = step.args[0] !== false
        break
      case 'returnKey':
        extra.returnKey = step.args[0] !== false
        break
      case 'showRecordId':
        extra.showRecordId = step.args[0] !== false
        break
      case 'min':
      case 'max':
        extra[step.name] = argDocument(step, 0, 'an index bound', true)!
        break
      case 'count':
        count = 'count'
        break
      case 'size':
      case 'itcount':
        count = 'size'
        break
      case 'explain':
        verbosity = explainVerbosity(step)
        break
      case 'batchSize':
      case 'pretty':
      case 'toArray':
      case 'readPref':
      case 'readConcern':
      case 'noCursorTimeout':
      case 'tailable':
        break
      case 'forEach':
      case 'map':
      case 'filter':
        return fail('JavaScript callbacks are not supported in the shell', step)
      default:
        return fail(
          `.${step.name}() is not a cursor method the shell supports`,
          step,
        )
    }
  }

  if (count) {
    const pipeline: EJson[] = [{ $match: query.filter }]
    if (count === 'size' && query.skip) pipeline.push({ $skip: query.skip })
    if (count === 'size' && limit) pipeline.push({ $limit: limit })
    pipeline.push({ $group: { _id: 1, n: { $sum: 1 } } })
    return run(
      aggregateCommand(collection, pipeline, { collation: query.collation }),
      (rows) => value(numberValue(rows[0]?.n) ?? 0),
    )
  }

  if (verbosity) {
    const command = {
      ...findCommand(collection, { ...query, limit: limit ?? 0 }),
      ...extra,
    }
    delete command.batchSize
    return run(explainCommand(command, verbosity), (rows) => ({
      type: 'explain',
      explain: rows[0] ?? {},
    }))
  }

  const total = limit && limit > 0 ? limit : null
  const page = (offset: number): MongoShellStep => {
    const remaining = total === null ? Number.POSITIVE_INFINITY : total - offset
    const size = Math.min(MONGO_SHELL_PAGE_SIZE, remaining)
    const command = {
      ...findCommand(collection, {
        ...query,
        skip: (query.skip ?? 0) + offset,
        limit: size + (remaining > size ? 1 : 0),
      }),
      ...extra,
    }
    return {
      command,
      read: (rows) => ({
        type: 'documents',
        documents: rows.slice(0, size),
        more: rows.length > size ? page(offset + size) : null,
      }),
    }
  }
  return { kind: 'run', step: page(0) }
}

function planAggregate(
  collection: string,
  method: ShellCall,
  chain: ShellCall[],
  prefixVerbosity: MongoExplainVerbosity | null,
): MongoShellPlan {
  const { pipeline, options } = aggregateArgs(method)
  let verbosity = prefixVerbosity
  for (const step of chain) {
    if (step.args === null)
      fail(`Call ${step.name} with parentheses: ${step.name}()`, step)
    if (step.name === 'explain') verbosity = explainVerbosity(step)
    else if (!['toArray', 'pretty', 'batchSize'].includes(step.name)) {
      fail(`.${step.name}() is not available after aggregate()`, step)
    }
  }
  const settings = aggregateOptions(options)
  if (verbosity) {
    return run(
      explainCommand(
        aggregateCommand(collection, pipeline, settings),
        verbosity,
      ),
      (rows) => ({
        type: 'explain',
        explain: rows[0] ?? {},
      }),
    )
  }
  const last = pipeline.length
    ? stageOperator(pipeline[pipeline.length - 1])
    : null
  if (last && (MONGO_WRITE_STAGES as readonly string[]).includes(last)) {
    const target = (pipeline[pipeline.length - 1] as EJsonObject)[last]
    const into =
      typeof target === 'string'
        ? target
        : isEJsonObject(target)
          ? (target.into ?? target.coll)
          : null
    return run(aggregateCommand(collection, pipeline, settings), () => ({
      type: 'text',
      text:
        typeof into === 'string'
          ? `Wrote the results to ${into}`
          : 'Wrote the results',
    }))
  }
  const page = (offset: number): MongoShellStep => ({
    command: aggregateCommand(
      collection,
      offset ? [...pipeline, { $skip: offset }] : pipeline,
      {
        ...settings,
        batchSize: MONGO_SHELL_PAGE_SIZE + 1,
      },
    ),
    read: (rows) => ({
      type: 'documents',
      documents: rows.slice(0, MONGO_SHELL_PAGE_SIZE),
      more:
        rows.length > MONGO_SHELL_PAGE_SIZE
          ? page(offset + MONGO_SHELL_PAGE_SIZE)
          : null,
    }),
  })
  return { kind: 'run', step: page(0) }
}

// ------------------------------------------------------------------ helpers --

function fail(message: string, at: { offset: number }): never {
  throw new MongoShellError(message, at.offset)
}

function run(
  command: MongoCommand,
  read: MongoShellStep['read'],
): MongoShellPlan {
  return { kind: 'run', step: { command, read } }
}

function local(output: MongoShellOutput): MongoShellPlan {
  return { kind: 'local', output }
}

function value(input: EJson): MongoShellOutput {
  return { type: 'value', value: input }
}

function ok(): MongoShellOutput {
  return value({ ok: 1 })
}

function noChain(method: ShellCall, chain: ShellCall[]): void {
  if (chain.length)
    fail(`Unexpected .${chain[0].name}() after ${method.name}()`, chain[0])
}

/** Run the command, or explain it when the statement asks to. */
function explainOr(
  chain: ShellCall[],
  prefixVerbosity: MongoExplainVerbosity | null,
  method: ShellCall,
  command: MongoCommand,
  read: MongoShellStep['read'],
): MongoShellPlan {
  let verbosity = prefixVerbosity
  for (const step of chain) {
    if (step.name === 'explain' && step.args !== null)
      verbosity = explainVerbosity(step)
    else fail(`Unexpected .${step.name}() after ${method.name}()`, step)
  }
  if (verbosity) {
    return run(explainCommand(command, verbosity), (rows) => ({
      type: 'explain',
      explain: rows[0] ?? {},
    }))
  }
  return run(command, read)
}

function explainVerbosity(call: ShellCall): MongoExplainVerbosity {
  const input = call.args?.[0]
  if (input === undefined || input === false) return 'queryPlanner'
  if (input === true) return 'allPlansExecution'
  if (
    input === 'queryPlanner' ||
    input === 'executionStats' ||
    input === 'allPlansExecution'
  )
    return input
  return fail(
    'explain() takes "queryPlanner", "executionStats" or "allPlansExecution"',
    call,
  )
}

function argDocument(
  call: ShellCall,
  index: number,
  name: string,
  required = false,
): EJsonObject | undefined {
  const input = call.args?.[index]
  if (input === undefined || input === null) {
    if (required) fail(`${call.name}() expects ${name}`, call)
    return undefined
  }
  if (!isEJsonObject(input))
    fail(`${call.name}() expects ${name} like { field: value }`, call)
  return input
}

function argString(call: ShellCall, index: number, name: string): string {
  const input = call.args?.[index]
  if (typeof input !== 'string' || !input)
    fail(`${call.name}() expects ${name}`, call)
  return input
}

function argArray(call: ShellCall, index: number, name: string): EJson[] {
  const input = call.args?.[index]
  if (!Array.isArray(input)) fail(`${call.name}() expects ${name} in [ ]`, call)
  return input
}

function numberArg(input: EJson | undefined): number | null {
  if (
    input === undefined ||
    input === null ||
    typeof input === 'boolean' ||
    typeof input === 'string'
  )
    return null
  return numberValue(input)
}

function objectArg(input: EJson | undefined): EJsonObject | undefined {
  return isEJsonObject(input) ? input : undefined
}

function findOptions(
  options: EJsonObject,
): Omit<MongoFindQuery, 'filter' | 'limit'> {
  const out: Omit<MongoFindQuery, 'filter' | 'limit'> = {}
  const sort = objectArg(options.sort)
  if (sort) out.sort = sort
  const projection = objectArg(options.projection)
  if (projection) out.projection = projection
  const skip = numberArg(options.skip)
  if (skip) out.skip = skip
  const collation = objectArg(options.collation)
  if (collation) out.collation = collation
  if (typeof options.hint === 'string' || isEJsonObject(options.hint))
    out.hint = options.hint
  const maxTimeMS = numberArg(options.maxTimeMS)
  if (maxTimeMS) out.maxTimeMS = maxTimeMS
  return out
}

function aggregateArgs(call: ShellCall): {
  pipeline: EJson[]
  options: EJsonObject
} {
  const args = call.args ?? []
  if (Array.isArray(args[0])) {
    return { pipeline: args[0], options: objectArg(args[1]) ?? {} }
  }
  if (!args.every((stage) => isEJsonObject(stage))) {
    fail('aggregate() expects a pipeline like [ { $match: { … } } ]', call)
  }
  return { pipeline: args, options: {} }
}

/**
 * Options mongosh passes on to `aggregate` (and so to `countDocuments`).
 * `batchSize` is taken but not sent: the shell reads one page per batch, so
 * its own batch size decides what a page holds, as `it` does in mongosh.
 */
function aggregateOptions(
  options: EJsonObject,
): Parameters<typeof aggregateCommand>[2] {
  return {
    allowDiskUse: options.allowDiskUse === true,
    collation: objectArg(options.collation),
    maxTimeMS: numberArg(options.maxTimeMS) ?? undefined,
    hint:
      typeof options.hint === 'string' || isEJsonObject(options.hint)
        ? options.hint
        : undefined,
    let: objectArg(options.let),
    comment: options.comment,
    bypassDocumentValidation: options.bypassDocumentValidation === true,
  }
}

function countPipeline(filter: EJsonObject, options: EJsonObject): EJson[] {
  const pipeline: EJson[] = [{ $match: filter }]
  const skip = numberArg(options.skip)
  if (skip) pipeline.push({ $skip: skip })
  const limit = numberArg(options.limit)
  if (limit) pipeline.push({ $limit: limit })
  pipeline.push({ $group: { _id: 1, n: { $sum: 1 } } })
  return pipeline
}

/** Give a new document an `_id` first, like mongosh, so the reply can show it. */
function withId(document: EJsonObject): EJsonObject {
  if (document._id !== undefined) return document
  return { _id: newObjectId(), ...document }
}

function checkUpdate(
  update: EJson | undefined,
  replace: boolean,
  call: ShellCall,
): void {
  if (Array.isArray(update)) {
    if (replace) fail('A replacement must be a document, not a pipeline', call)
    return
  }
  if (!isEJsonObject(update))
    fail(
      `${call.name}() expects ${replace ? 'a replacement document' : 'an update like { $set: { … } }'}`,
      call,
    )
  const keys = Object.keys(update)
  const operators = keys.filter((key) => key.startsWith('$'))
  if (replace && operators.length)
    fail('A replacement document cannot use update operators like $set', call)
  if (
    !replace &&
    call.name !== 'update' &&
    (keys.length === 0 || operators.length !== keys.length)
  ) {
    fail(
      'An update needs operators like { $set: { field: value } }. Use replaceOne() to replace a document',
      call,
    )
  }
}

function addHint(statements: unknown, hint: EJson | undefined): void {
  if (hint === undefined || !Array.isArray(statements)) return
  for (const statement of statements) {
    if (statement && typeof statement === 'object')
      (statement as MongoCommand).hint = hint
  }
}

/**
 * Fail on write errors. `summary` adds a line from the count of documents
 * the server did write (`n`), for writes that apply part of their batch.
 */
function writeErrors(
  rows: EJsonObject[],
  call: ShellCall,
  summary?: (written: number) => string | null,
): void {
  const { n, writeErrors: errors } = parseWriteResult(rows[0])
  if (!errors.length) return
  const lines = errors.map((error) => error.message)
  const extra = summary?.(n)
  if (extra) lines.push(extra)
  fail(lines.join('\n'), call)
}

/**
 * `db.<collection>.stats()` the way mongosh shows it: the storage statistics
 * of `$collStats` flattened into one document, in the order of the
 * `collStats` command.
 */
function collectionStats(
  stats: EJsonObject,
  storage: EJsonObject,
): EJsonObject {
  const out: EJsonObject = {
    ns: typeof stats.ns === 'string' ? stats.ns : '',
  }
  const copy = (field: string) => {
    if (storage[field] !== undefined) out[field] = storage[field]
  }
  for (const field of [
    'size',
    'count',
    'avgObjSize',
    'numOrphanDocs',
    'storageSize',
    'freeStorageSize',
    'capped',
    'max',
    'maxSize',
    'timeseries',
    'nindexes',
    'indexBuilds',
    'totalIndexSize',
    'totalSize',
    'indexSizes',
    'scaleFactor',
  ])
    copy(field)
  out.ok = 1
  return out
}

function indexName(key: EJsonObject): string {
  return Object.entries(key)
    .map(
      ([field, direction]) =>
        `${field}_${numberValue(direction) ?? (typeof direction === 'string' ? direction : 1)}`,
    )
    .join('_')
}
