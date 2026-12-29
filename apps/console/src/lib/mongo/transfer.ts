import {
  bsonType,
  dateValue,
  dateValueOf,
  isBsonWrapper,
  isEJsonObject,
  numberValue,
  objectId,
  parseShell,
  parseShellDocument,
  setOwn,
  ShellParseError,
  toRelaxed,
  type EJson,
  type EJsonObject,
} from './ejson'
import { translate } from '@/lib/i18n/translate'

export type MongoExportFormat = 'ejson' | 'json' | 'csv'

/** Documents read per request while exporting or importing. */
export const MONGO_TRANSFER_BATCH_SIZE = 500

/** The most documents one export reads. */
export const MONGO_EXPORT_MAX_DOCUMENTS = 50_000

/** UTF-8 byte-order mark so spreadsheet apps read the file as UTF-8. */
const UTF8_BOM = String.fromCharCode(0xfeff)

/**
 * `ejson` keeps every BSON type (canonical Extended JSON, what
 * `mongoimport` reads back losslessly); `json` is relaxed Extended JSON,
 * easier to read but numbers lose their exact type.
 */
export function documentsToJson(
  documents: EJsonObject[],
  format: 'ejson' | 'json',
): string {
  const values =
    format === 'json'
      ? documents.map((document) => toRelaxed(document))
      : documents
  return `${JSON.stringify(values, null, 2)}\n`
}

/** One CSV cell for a value that is not a plain nested document. */
function csvScalar(value: EJson): string {
  if (value === null) return ''
  if (typeof value === 'string') return value
  if (typeof value === 'boolean') return value ? 'true' : 'false'
  if (typeof value === 'number') return String(value)
  const type = bsonType(value)
  switch (type) {
    case 'objectId':
      return String((value as EJsonObject).$oid)
    case 'date': {
      const date = dateValue(value)
      return date ? date.toISOString() : JSON.stringify(value)
    }
    case 'int':
    case 'long':
    case 'double': {
      const object = value as EJsonObject
      const raw =
        object.$numberInt ?? object.$numberLong ?? object.$numberDouble
      return String(raw)
    }
    // A plain number would read back as a Double, so Decimal128 keeps its
    // Extended JSON form (`{"$numberDecimal":"0.1"}`), which import reads.
    case 'decimal':
      return JSON.stringify(value)
    default:
      return JSON.stringify(toRelaxed(value))
  }
}

/** First characters a spreadsheet reads as the start of a formula. */
const FORMULA_START = ['=', '+', '-', '@', '\t', '\r']

/**
 * Whether text needs a leading `'` so spreadsheets do not read it as a
 * formula. Text that already starts with quotes before a formula character
 * gets one too, so import can always take exactly one off.
 */
function needsFormulaGuard(text: string): boolean {
  let start = 0
  while (text[start] === "'") start += 1
  return FORMULA_START.includes(text[start])
}

function csvCell(text: string, guardFormula: boolean): string {
  // Neutralise spreadsheet formula injection for text cells: a leading `'`
  // makes spreadsheets show the text as is, and import takes it off again.
  const guarded = guardFormula && needsFormulaGuard(text) ? `'${text}` : text
  return /[",\n\r]/.test(guarded) ? `"${guarded.replace(/"/g, '""')}"` : guarded
}

function flatten(
  value: EJsonObject,
  prefix: string,
  out: Map<string, EJson>,
): void {
  for (const [key, child] of Object.entries(value)) {
    const path = prefix ? `${prefix}.${key}` : key
    if (
      isEJsonObject(child) &&
      !isBsonWrapper(child) &&
      Object.keys(child).length > 0
    ) {
      flatten(child, path, out)
    } else {
      out.set(path, child)
    }
  }
}

/**
 * Nested documents become dot paths (`address.city`); arrays and other
 * values that do not fit one cell are written as relaxed Extended JSON.
 */
export function documentsToCsv(documents: EJsonObject[]): string {
  const rows = documents.map((document) => {
    const flat = new Map<string, EJson>()
    flatten(document, '', flat)
    return flat
  })
  const header: string[] = []
  const seen = new Set<string>()
  for (const row of rows) {
    for (const path of row.keys()) {
      if (!seen.has(path)) {
        seen.add(path)
        header.push(path)
      }
    }
  }
  const lines = [header.map((path) => csvCell(path, false)).join(',')]
  for (const row of rows) {
    lines.push(
      header
        .map((path) => {
          if (!row.has(path)) return ''
          const value = row.get(path) as EJson
          return csvCell(csvScalar(value), typeof value === 'string')
        })
        .join(','),
    )
  }
  return `${UTF8_BOM}${lines.join('\r\n')}\r\n`
}

export class MongoImportError extends Error {
  readonly line: number | null

  constructor(message: string, line: number | null = null) {
    super(line === null ? message : `${translate('Line')} ${line}: ${translate(message)}`)
    this.name = 'MongoImportError'
    this.line = line
  }
}

function requireDocument(value: EJson, line: number | null): EJsonObject {
  if (!isEJsonObject(value) || isBsonWrapper(value)) {
    throw new MongoImportError('Each item must be a document.', line)
  }
  return value
}

/**
 * A JSON array of documents, one document, or newline-delimited documents
 * (what `mongoexport` writes). Extended JSON and mongosh syntax both read.
 */
export function parseJsonDocuments(text: string): EJsonObject[] {
  const source = text.startsWith(UTF8_BOM) ? text.slice(1) : text
  if (!source.trim()) return []
  try {
    const value = parseShell(source)
    if (Array.isArray(value))
      return value.map((item) => requireDocument(item, null))
    return [requireDocument(value, null)]
  } catch (error) {
    if (error instanceof MongoImportError) throw error
    if (!(error instanceof ShellParseError)) throw error
    // More than one value: read it as one document per line.
    const documents: EJsonObject[] = []
    const lines = source.split(/\r?\n/)
    for (let index = 0; index < lines.length; index += 1) {
      const line = lines[index].trim()
      if (!line) continue
      try {
        documents.push(parseShellDocument(line))
      } catch (lineError) {
        const message =
          lineError instanceof Error ? lineError.message : String(lineError)
        throw new MongoImportError(message, index + 1)
      }
    }
    return documents
  }
}

/** RFC 4180 rows: quoted fields, doubled quotes, CRLF or LF. */
function parseCsvRows(text: string): string[][] {
  const rows: string[][] = []
  let row: string[] = []
  let field = ''
  let quoted = false
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index]
    if (quoted) {
      if (char === '"') {
        if (text[index + 1] === '"') {
          field += '"'
          index += 1
        } else {
          quoted = false
        }
      } else {
        field += char
      }
      continue
    }
    if (char === '"' && field === '') {
      quoted = true
    } else if (char === ',') {
      row.push(field)
      field = ''
    } else if (char === '\n' || char === '\r') {
      if (char === '\r' && text[index + 1] === '\n') index += 1
      row.push(field)
      rows.push(row)
      row = []
      field = ''
    } else {
      field += char
    }
  }
  if (quoted) throw new MongoImportError('A quoted field is not closed.')
  if (field !== '' || row.length > 0) {
    row.push(field)
    rows.push(row)
  }
  return rows.filter((cells) => cells.some((cell) => cell !== ''))
}

const INTEGER = /^-?(0|[1-9]\d*)$/
const DECIMAL = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$/
const ISO_DATE_TIME =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d{1,9})?)?(Z|[+-]\d{2}:?\d{2})$/
const OBJECT_ID = /^[0-9a-fA-F]{24}$/

/** Reads back what `documentsToCsv` writes: numbers, booleans, dates, ids and JSON cells. */
function inferCsvValue(cell: string, path: string): EJson {
  if (cell === 'true') return true
  if (cell === 'false') return false
  if (cell === 'null') return null
  if (INTEGER.test(cell)) {
    const value = BigInt(cell)
    if (value >= BigInt(-2147483648) && value <= BigInt(2147483647))
      return { $numberInt: cell }
    if (
      value >= BigInt('-9223372036854775808') &&
      value <= BigInt('9223372036854775807')
    ) {
      return { $numberLong: cell }
    }
    return { $numberDouble: String(Number(cell)) }
  }
  if (DECIMAL.test(cell)) {
    const value = numberValue({ $numberDouble: cell })
    if (value !== null && Number.isFinite(value)) return { $numberDouble: cell }
  }
  if (ISO_DATE_TIME.test(cell) && !Number.isNaN(Date.parse(cell)))
    return dateValueOf(cell)
  if ((path === '_id' || path.endsWith('._id')) && OBJECT_ID.test(cell))
    return objectId(cell)
  if (
    (cell.startsWith('[') && cell.endsWith(']')) ||
    (cell.startsWith('{') && cell.endsWith('}'))
  ) {
    try {
      return parseShell(cell)
    } catch {
      return cell
    }
  }
  return cell
}

/**
 * Nests `value` at a dot path. It walks only into the document's own fields
 * and writes through `setOwn`, so a column named `__proto__.x` becomes a
 * field instead of reaching `Object.prototype`.
 */
function setPath(target: EJsonObject, path: string, value: EJson): void {
  const parts = path.split('.')
  let node = target
  for (let index = 0; index < parts.length - 1; index += 1) {
    const part = parts[index]
    const next = Object.prototype.hasOwnProperty.call(node, part)
      ? node[part]
      : undefined
    if (!isEJsonObject(next) || isBsonWrapper(next)) {
      const created: EJsonObject = {}
      setOwn(node, part, created)
      node = created
    } else {
      node = next
    }
  }
  setOwn(node, parts[parts.length - 1], value)
}

/**
 * The first row names the fields; dot paths nest. Empty cells leave the
 * field out. With `inferTypes` off every value stays a string.
 */
export function parseCsvDocuments(
  text: string,
  options: { inferTypes: boolean },
): EJsonObject[] {
  const source = text.startsWith(UTF8_BOM) ? text.slice(1) : text
  const rows = parseCsvRows(source)
  if (rows.length === 0) return []
  const [header, ...body] = rows
  const paths = header.map((name) => name.trim())
  if (paths.some((path) => !path))
    throw new MongoImportError('Every column needs a name.', 1)
  return body.map((cells, rowIndex) => {
    if (cells.length > paths.length) {
      throw new MongoImportError(
        'The row has more values than there are columns.',
        rowIndex + 2,
      )
    }
    const document: EJsonObject = {}
    cells.forEach((cell, column) => {
      if (cell === '') return
      const path = paths[column]
      // A text cell export guarded against formulas (`'=x`, `'-5`) is that
      // text without the quote, and stays text.
      if (cell.startsWith("'") && needsFormulaGuard(cell.slice(1))) {
        setPath(document, path, cell.slice(1))
        return
      }
      setPath(
        document,
        path,
        options.inferTypes ? inferCsvValue(cell, path) : cell,
      )
    })
    return document
  })
}

export function detectImportFormat(
  fileName: string,
  text: string,
): 'json' | 'csv' {
  const lower = fileName.toLowerCase()
  if (lower.endsWith('.csv') || lower.endsWith('.tsv')) return 'csv'
  if (
    lower.endsWith('.json') ||
    lower.endsWith('.ndjson') ||
    lower.endsWith('.jsonl')
  )
    return 'json'
  const start = text.replace(UTF8_BOM, '').trimStart()[0]
  return start === '{' || start === '[' ? 'json' : 'csv'
}
