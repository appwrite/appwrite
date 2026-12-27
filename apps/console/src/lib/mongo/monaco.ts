/**
 * A Monaco language for mongosh syntax: documents, filters, pipelines and
 * shell scripts, with completion for operators, BSON constructors, field
 * paths and (in the shell) collections and helper methods.
 *
 * The JavaScript language would flag `{ a: 1 }` at the top level as a broken
 * block statement, so documents get a language of their own. Parse errors
 * come from our own parser (`ShellParseError`) as model markers.
 */
import type * as Monaco from 'monaco-editor'
import { isMongoExecutionCommand, MONGO_STAGE_OPERATORS } from './commands'
import { quoteShellString, type ShellParseError } from './ejson'

export const MONGOSH_LANGUAGE_ID = 'mongosh'

const MARKER_OWNER = 'mongosh'

export const MONGO_QUERY_OPERATORS = [
  '$eq',
  '$ne',
  '$gt',
  '$gte',
  '$lt',
  '$lte',
  '$in',
  '$nin',
  '$and',
  '$or',
  '$nor',
  '$not',
  '$exists',
  '$type',
  '$regex',
  '$options',
  '$elemMatch',
  '$size',
  '$all',
  '$expr',
  '$jsonSchema',
  '$mod',
  '$text',
  '$search',
  '$where',
  '$near',
  '$nearSphere',
  '$geoWithin',
  '$geoIntersects',
  '$geometry',
  '$maxDistance',
  '$minDistance',
  '$box',
  '$center',
  '$centerSphere',
  '$polygon',
  '$bitsAllSet',
  '$bitsAllClear',
  '$bitsAnySet',
  '$bitsAnyClear',
  '$comment',
  '$slice',
] as const

export const MONGO_UPDATE_OPERATORS = [
  '$set',
  '$unset',
  '$inc',
  '$mul',
  '$rename',
  '$min',
  '$max',
  '$currentDate',
  '$setOnInsert',
  '$push',
  '$pull',
  '$pullAll',
  '$addToSet',
  '$pop',
  '$each',
  '$position',
  '$sort',
  '$bit',
] as const

export const MONGO_EXPRESSION_OPERATORS = [
  '$sum',
  '$avg',
  '$min',
  '$max',
  '$first',
  '$last',
  '$push',
  '$addToSet',
  '$count',
  '$stdDevPop',
  '$stdDevSamp',
  '$top',
  '$bottom',
  '$topN',
  '$bottomN',
  '$firstN',
  '$lastN',
  '$add',
  '$subtract',
  '$multiply',
  '$divide',
  '$mod',
  '$abs',
  '$ceil',
  '$floor',
  '$round',
  '$trunc',
  '$pow',
  '$sqrt',
  '$exp',
  '$ln',
  '$log10',
  '$concat',
  '$substrCP',
  '$toLower',
  '$toUpper',
  '$trim',
  '$ltrim',
  '$rtrim',
  '$split',
  '$strLenCP',
  '$regexMatch',
  '$regexFind',
  '$replaceAll',
  '$cond',
  '$ifNull',
  '$switch',
  '$arrayElemAt',
  '$concatArrays',
  '$filter',
  '$map',
  '$reduce',
  '$in',
  '$indexOfArray',
  '$isArray',
  '$reverseArray',
  '$size',
  '$slice',
  '$zip',
  '$mergeObjects',
  '$objectToArray',
  '$arrayToObject',
  '$getField',
  '$setField',
  '$dateAdd',
  '$dateDiff',
  '$dateSubtract',
  '$dateTrunc',
  '$dateToString',
  '$dateFromString',
  '$year',
  '$month',
  '$dayOfMonth',
  '$dayOfWeek',
  '$hour',
  '$minute',
  '$second',
  '$toString',
  '$toInt',
  '$toLong',
  '$toDouble',
  '$toDecimal',
  '$toDate',
  '$toObjectId',
  '$toBool',
  '$convert',
  '$literal',
  '$let',
  '$rand',
] as const

/** Constructors the parser understands, with an insert snippet each. */
export const MONGO_BSON_CONSTRUCTORS: {
  name: string
  snippet: string
  detail: string
}[] = [
  { name: 'ObjectId', snippet: "ObjectId('${1}')", detail: 'ObjectId' },
  {
    name: 'ISODate',
    snippet: "ISODate('${1:2026-01-01T00:00:00Z}')",
    detail: 'Date',
  },
  { name: 'NumberInt', snippet: 'NumberInt(${1:0})', detail: '32-bit integer' },
  {
    name: 'NumberLong',
    snippet: "NumberLong('${1:0}')",
    detail: '64-bit integer',
  },
  { name: 'Long', snippet: "Long('${1:0}')", detail: '64-bit integer' },
  { name: 'Double', snippet: 'Double(${1:0})', detail: 'Double' },
  {
    name: 'Decimal128',
    snippet: "Decimal128('${1:0}')",
    detail: '128-bit decimal',
  },
  { name: 'UUID', snippet: "UUID('${1}')", detail: 'UUID' },
  {
    name: 'Timestamp',
    snippet: 'Timestamp({ t: ${1:0}, i: ${2:1} })',
    detail: 'Timestamp',
  },
  {
    name: 'RegExp',
    snippet: "RegExp('${1}', '${2:i}')",
    detail: 'Regular expression',
  },
  { name: 'BinData', snippet: "BinData(${1:0}, '${2}')", detail: 'Binary' },
  { name: 'MinKey', snippet: 'MinKey()', detail: 'MinKey' },
  { name: 'MaxKey', snippet: 'MaxKey()', detail: 'MaxKey' },
]

/** `db.<collection>.` helpers the shell translates into commands. */
export const MONGO_SHELL_COLLECTION_METHODS = [
  'find',
  'findOne',
  'aggregate',
  'countDocuments',
  'estimatedDocumentCount',
  'distinct',
  'insertOne',
  'insertMany',
  'updateOne',
  'updateMany',
  'replaceOne',
  'deleteOne',
  'deleteMany',
  'findOneAndUpdate',
  'findOneAndReplace',
  'findOneAndDelete',
  'createIndex',
  'createIndexes',
  'getIndexes',
  'dropIndex',
  'dropIndexes',
  'hideIndex',
  'unhideIndex',
  'drop',
  'renameCollection',
  'stats',
  'validate',
  'explain',
] as const

/** `db.` helpers the shell translates into commands. */
export const MONGO_SHELL_DATABASE_METHODS = [
  'runCommand',
  'adminCommand',
  'getCollectionNames',
  'getCollectionInfos',
  'createCollection',
  'createView',
  'stats',
  'getName',
  'version',
  'serverBuildInfo',
  'hello',
  'getProfilingStatus',
  'setProfilingLevel',
  'currentOp',
  'killOp',
  'dropDatabase',
] as const

/**
 * The command a helper sends, where it may be one the API refuses. Those
 * helpers still parse, and say why they cannot run, but are not offered.
 */
const COLLECTION_METHOD_COMMANDS: Partial<Record<string, string>> = {
  renameCollection: 'renameCollection',
  validate: 'validate',
}
const DATABASE_METHOD_COMMANDS: Partial<Record<string, string>> = {
  adminCommand: 'adminCommand',
  stats: 'dbStats',
  version: 'buildInfo',
  serverBuildInfo: 'buildInfo',
  hello: 'hello',
  getProfilingStatus: 'profile',
  setProfilingLevel: 'profile',
  currentOp: 'currentOp',
  killOp: 'killOp',
  dropDatabase: 'dropDatabase',
}

function offered(commands: Partial<Record<string, string>>) {
  return (name: string) => {
    const command = commands[name]
    return command === undefined || isMongoExecutionCommand(command)
  }
}

/** Cursor methods after `find()`. */
export const MONGO_SHELL_CURSOR_METHODS = [
  'sort',
  'limit',
  'skip',
  'project',
  'projection',
  'hint',
  'collation',
  'maxTimeMS',
  'batchSize',
  'comment',
  'toArray',
  'pretty',
  'explain',
] as const

/**
 * Methods after `aggregate()`: the ones the shell accepts on an aggregation
 * cursor. `sort`, `skip` and `hint` belong in the pipeline or its options.
 */
export const MONGO_SHELL_AGGREGATION_CURSOR_METHODS = [
  'toArray',
  'pretty',
  'batchSize',
  'explain',
] as const

function isIdentifierChar(char: string): boolean {
  return (
    (char >= 'a' && char <= 'z') ||
    (char >= 'A' && char <= 'Z') ||
    (char >= '0' && char <= '9') ||
    char === '_' ||
    char === '$'
  )
}

function isSpace(char: string): boolean {
  return char === ' ' || char === '\t' || char === '\n' || char === '\r'
}

/**
 * The names of the calls chained into the expression that ends `text`, such
 * as `['getCollection', 'aggregate']` for
 * `db.getCollection('a-b').aggregate([ … ]).`. Strings and comments are
 * skipped, so brackets inside them do not count.
 */
function chainedCalls(text: string): string[] {
  // Per open bracket depth: the calls chained so far at that depth.
  const chains: string[][] = [[]]
  // Per open bracket: the call it belongs to, or null for `[` / `{`.
  const open: (string | null)[] = []
  // The last character outside strings, comments and spaces.
  let previous = ''
  let index = 0
  while (index < text.length) {
    const char = text[index]
    const next = text[index + 1]
    if (char === '/' && next === '/') {
      const end = text.indexOf('\n', index)
      index = end === -1 ? text.length : end
      continue
    }
    if (char === '/' && next === '*') {
      const end = text.indexOf('*/', index + 2)
      index = end === -1 ? text.length : end + 2
      continue
    }
    if (char === "'" || char === '"' || char === '`') {
      index++
      while (index < text.length && text[index] !== char) {
        index += text[index] === '\\' ? 2 : 1
      }
      index++
      previous = char
      continue
    }
    if (char === '(' || char === '[' || char === '{') {
      let nameEnd = index
      while (nameEnd > 0 && isSpace(text[nameEnd - 1])) nameEnd--
      let nameStart = nameEnd
      while (nameStart > 0 && isIdentifierChar(text[nameStart - 1])) nameStart--
      open.push(char === '(' ? text.slice(nameStart, nameEnd) : null)
      chains.push([])
      previous = char
      index++
      continue
    }
    if (char === ')' || char === ']' || char === '}') {
      if (open.length > 0) {
        const name = open.pop() ?? null
        chains.pop()
        if (name) chains[chains.length - 1].push(name)
      }
      previous = char
      index++
      continue
    }
    if (isSpace(char)) {
      index++
      continue
    }
    // Anything but a member access ends the chain, and so does a name right
    // after a call, which starts the next statement.
    const closed = previous === ')' || previous === ']' || previous === '}'
    if (char !== '.' && (!isIdentifierChar(char) || closed)) {
      chains[chains.length - 1] = []
    }
    previous = char
    index++
  }
  return chains[chains.length - 1]
}

/**
 * What a `.` after a call opens in the shell: collection helpers after
 * `db.getCollection('…')`, aggregation cursor methods after `aggregate()`,
 * and find cursor methods after any other call. `text` is the script up to
 * the cursor.
 */
export function mongoShellCallMembers(
  text: string,
): 'collection' | 'aggregation' | 'cursor' {
  const calls = chainedCalls(text)
  if (calls[calls.length - 1] === 'getCollection') return 'collection'
  if (calls.includes('aggregate')) return 'aggregation'
  return 'cursor'
}

export type MongoshContext = {
  /** Field paths, for completion inside documents and filters. */
  fields?: string[]
  /** Collection names, for `db.` in the shell. */
  collections?: string[]
}

const contexts = new Map<string, MongoshContext>()

/** Attach the fields and collections a model's completion offers. */
export function setMongoshContext(
  model: Monaco.editor.ITextModel,
  context: MongoshContext,
): void {
  contexts.set(model.uri.toString(), context)
}

export function clearMongoshContext(model: Monaco.editor.ITextModel): void {
  contexts.delete(model.uri.toString())
}

/** Show a parse error under the text it points at, or clear the markers. */
export function setMongoshParseError(
  monaco: typeof Monaco,
  model: Monaco.editor.ITextModel,
  error: ShellParseError | null,
): void {
  if (!error) {
    monaco.editor.setModelMarkers(model, MARKER_OWNER, [])
    return
  }
  const position = model.getPositionAt(error.offset)
  const message = error.message.replace(/ \(line \d+, column \d+\)$/, '')
  monaco.editor.setModelMarkers(model, MARKER_OWNER, [
    {
      severity: monaco.MarkerSeverity.Error,
      message,
      startLineNumber: position.lineNumber,
      startColumn: position.column,
      endLineNumber: position.lineNumber,
      endColumn: position.column + 1,
    },
  ])
}

let registered = false

const CONSTRUCTOR_NAMES = [
  'ObjectId',
  'ISODate',
  'Date',
  'NumberInt',
  'NumberLong',
  'NumberDecimal',
  'Int32',
  'Long',
  'Double',
  'Decimal128',
  'UUID',
  'BinData',
  'HexData',
  'Binary',
  'Timestamp',
  'RegExp',
  'BSONRegExp',
  'Code',
  'BSONSymbol',
  'DBRef',
  'MinKey',
  'MaxKey',
]

function operatorItems(
  monaco: typeof Monaco,
  range: Monaco.IRange,
  names: readonly string[],
  detail: string,
): Monaco.languages.CompletionItem[] {
  return names.map((name) => ({
    label: name,
    kind: monaco.languages.CompletionItemKind.Keyword,
    detail,
    insertText: name,
    range,
    sortText: `1${name}`,
  }))
}

/** Register the language once per page; later calls do nothing. */
export function registerMongoshLanguage(monaco: typeof Monaco): void {
  if (registered) return
  registered = true

  monaco.languages.register({ id: MONGOSH_LANGUAGE_ID })
  monaco.languages.setLanguageConfiguration(MONGOSH_LANGUAGE_ID, {
    comments: { lineComment: '//', blockComment: ['/*', '*/'] },
    brackets: [
      ['{', '}'],
      ['[', ']'],
      ['(', ')'],
    ],
    autoClosingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: "'", close: "'", notIn: ['string', 'comment'] },
      { open: '"', close: '"', notIn: ['string', 'comment'] },
      { open: '`', close: '`', notIn: ['string', 'comment'] },
    ],
    surroundingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: "'", close: "'" },
      { open: '"', close: '"' },
    ],
    wordPattern: /(-?\d*\.\d\w*)|([^`~!@#%^&*()\-=+[{\]}\\|;:'",.<>/?\s]+)/g,
  })

  monaco.languages.setMonarchTokensProvider(MONGOSH_LANGUAGE_ID, {
    constructors: CONSTRUCTOR_NAMES,
    tokenizer: {
      root: [
        [/\/\/.*$/, 'comment'],
        [/\/\*/, 'comment', '@comment'],
        [/"(?:[^"\\]|\\.)*"(?=\s*:)/, 'property'],
        [/'(?:[^'\\]|\\.)*'(?=\s*:)/, 'property'],
        [/\$[A-Za-z_][\w]*/, 'keyword'],
        [/[A-Za-z_][\w.-]*(?=\s*:)/, 'property'],
        [/\b(?:true|false|null|undefined|NaN|Infinity)\b/, 'constant.language'],
        [/\b(?:new|show|use)\b/, 'keyword'],
        [/\bdb\b/, 'variable.predefined'],
        [
          /[A-Za-z_][\w]*(?=\s*\()/,
          { cases: { '@constructors': 'type', '@default': 'function' } },
        ],
        [/"(?:[^"\\]|\\.)*"/, 'string'],
        [/'(?:[^'\\]|\\.)*'/, 'string'],
        [/`(?:[^`\\]|\\.)*`/, 'string'],
        [/\/(?![/*])(?:[^/\\\n]|\\.)+\/[gimsuxl]*/, 'regexp'],
        [/-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/, 'number'],
        [/[{}[\]()]/, '@brackets'],
        [/[,:;.]/, 'delimiter'],
        [/[A-Za-z_$][\w$]*/, 'identifier'],
      ],
      comment: [
        [/[^/*]+/, 'comment'],
        [/\*\//, 'comment', '@pop'],
        [/[/*]/, 'comment'],
      ],
    },
  } as Monaco.languages.IMonarchLanguage)

  monaco.languages.registerCompletionItemProvider(MONGOSH_LANGUAGE_ID, {
    triggerCharacters: ['$', '.', "'", '"'],
    provideCompletionItems(model, position) {
      const context = contexts.get(model.uri.toString()) ?? {}
      const line = model.getLineContent(position.lineNumber)
      const before = line.slice(0, position.column - 1)
      const word = model.getWordUntilPosition(position)
      const range: Monaco.IRange = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: word.startColumn,
        endColumn: word.endColumn,
      }

      // `db.` lists collections and database helpers.
      if (/\bdb\.[A-Za-z0-9_]*$/.test(before)) {
        return {
          suggestions: [
            ...(context.collections ?? []).map((name) => ({
              label: name,
              kind: monaco.languages.CompletionItemKind.Module,
              detail: 'Collection',
              insertText: /^[A-Za-z_][A-Za-z0-9_]*$/.test(name)
                ? name
                : `getCollection(${quoteShellString(name)})`,
              range,
              sortText: `0${name}`,
            })),
            ...MONGO_SHELL_DATABASE_METHODS.filter(
              offered(DATABASE_METHOD_COMMANDS),
            ).map((name) => ({
              label: name,
              kind: monaco.languages.CompletionItemKind.Method,
              detail: 'db',
              insertText: `${name}($0)`,
              insertTextRules:
                monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
              range,
              sortText: `1${name}`,
            })),
          ],
        }
      }

      // `db.collection.` and `db.getCollection('…').` list collection
      // helpers; `).` after any other call lists that call's cursor methods.
      const afterCall = /\)\s*\.[A-Za-z]*$/.test(before)
      if (/\bdb\.[^\s(]+\.[A-Za-z]*$/.test(before) || afterCall) {
        const members = afterCall
          ? mongoShellCallMembers(
              model.getValueInRange({
                startLineNumber: 1,
                startColumn: 1,
                endLineNumber: position.lineNumber,
                endColumn: position.column,
              }),
            )
          : 'collection'
        const names: readonly string[] =
          members === 'collection'
            ? MONGO_SHELL_COLLECTION_METHODS.filter(
                offered(COLLECTION_METHOD_COMMANDS),
              )
            : members === 'aggregation'
              ? MONGO_SHELL_AGGREGATION_CURSOR_METHODS
              : MONGO_SHELL_CURSOR_METHODS
        return {
          suggestions: names.map((name) => ({
            label: name,
            kind: monaco.languages.CompletionItemKind.Method,
            detail: members === 'collection' ? 'Collection' : 'Cursor',
            insertText: `${name}($0)`,
            insertTextRules:
              monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
            range,
          })),
        }
      }

      const dollar = before.endsWith('$') || /\$[A-Za-z]*$/.test(before)
      if (dollar) {
        // Include the `$` the user typed in the replaced range.
        const start = before.lastIndexOf('$') + 1
        const dollarRange = { ...range, startColumn: start }
        const unique = new Map<string, string>()
        for (const name of MONGO_STAGE_OPERATORS) unique.set(name, 'Stage')
        for (const name of MONGO_QUERY_OPERATORS)
          if (!unique.has(name)) unique.set(name, 'Query')
        for (const name of MONGO_UPDATE_OPERATORS)
          if (!unique.has(name)) unique.set(name, 'Update')
        for (const name of MONGO_EXPRESSION_OPERATORS)
          if (!unique.has(name)) unique.set(name, 'Expression')
        const suggestions: Monaco.languages.CompletionItem[] = []
        for (const [detail, names] of [
          [
            'Stage',
            [...unique]
              .filter(([, kind]) => kind === 'Stage')
              .map(([name]) => name),
          ],
          [
            'Query',
            [...unique]
              .filter(([, kind]) => kind === 'Query')
              .map(([name]) => name),
          ],
          [
            'Update',
            [...unique]
              .filter(([, kind]) => kind === 'Update')
              .map(([name]) => name),
          ],
          [
            'Expression',
            [...unique]
              .filter(([, kind]) => kind === 'Expression')
              .map(([name]) => name),
          ],
        ] as const) {
          suggestions.push(...operatorItems(monaco, dollarRange, names, detail))
        }
        // Field references in expressions: "$field".
        for (const field of context.fields ?? []) {
          suggestions.push({
            label: `$${field}`,
            kind: monaco.languages.CompletionItemKind.Field,
            detail: 'Field path',
            insertText: `$${field}`,
            range: dollarRange,
            sortText: `0${field}`,
          })
        }
        return { suggestions }
      }

      const suggestions: Monaco.languages.CompletionItem[] = []
      for (const field of context.fields ?? []) {
        const plain = /^[A-Za-z_$][\w$]*$/.test(field)
        suggestions.push({
          label: field,
          kind: monaco.languages.CompletionItemKind.Field,
          detail: 'Field',
          insertText: plain ? field : `'${field}'`,
          range,
          sortText: `0${field}`,
        })
      }
      for (const constructor of MONGO_BSON_CONSTRUCTORS) {
        suggestions.push({
          label: constructor.name,
          kind: monaco.languages.CompletionItemKind.Constructor,
          detail: constructor.detail,
          insertText: constructor.snippet,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          range,
          sortText: `2${constructor.name}`,
        })
      }
      if (/^\s*$/.test(before)) {
        suggestions.push({
          label: 'db',
          kind: monaco.languages.CompletionItemKind.Variable,
          detail: 'Database',
          insertText: 'db',
          range,
          sortText: '1db',
        })
      }
      return { suggestions }
    },
  })
}
