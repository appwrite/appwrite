export type PhpArray = Map<string | number, PhpValue>

export type PhpValue = string | number | boolean | null | PhpArray

export type ClassSource = (name: string) => string

type TokenKind =
  | 'string'
  | 'unsupported'
  | 'number'
  | 'name'
  | 'variable'
  | 'symbol'

type Token = { kind: TokenKind; text: string; value: string }

type ClassDefinition = {
  name: string
  namespace: string
  imports: Map<string, string>
  parents: string[]
  constants: Map<string, Token[]>
}

const SYMBOLS = ['?->', '...', '::', '=>', '->', '#[']

const CLASS_KEYWORDS = new Set(['class', 'interface', 'trait', 'enum'])

const MEMBER_ACCESS = new Set(['::', '->', '?->'])

const DOUBLE_QUOTED_ESCAPES: Record<string, string> = {
  n: '\n',
  t: '\t',
  r: '\r',
  v: '\v',
  e: '\x1b',
  f: '\f',
  '\\': '\\',
  $: '$',
  '"': '"',
}

const INTEGER_KEY = /^(0|-?[1-9][0-9]*)$/

function isNameCharacter(character: string | undefined): boolean {
  return character !== undefined && /[\w\\\x80-￿]/.test(character)
}

function isDigit(character: string | undefined): boolean {
  return character !== undefined && character >= '0' && character <= '9'
}

function tokenize(source: string): Token[] {
  const tokens: Token[] = []
  const push = (kind: TokenKind, text: string, value = text) =>
    tokens.push({ kind, text, value })
  let index = 0

  const endOf = (terminator: string, from: number): number => {
    const end = source.indexOf(terminator, from)
    return end < 0 ? source.length : end
  }

  while (index < source.length) {
    const character = source[index]

    if (/\s/.test(character)) {
      index++
    } else if (source.startsWith('<?php', index)) {
      index += '<?php'.length
    } else if (source.startsWith('?>', index)) {
      index += '?>'.length
    } else if (source.startsWith('#[', index)) {
      push('symbol', '#[')
      index += '#['.length
    } else if (character === '#' || source.startsWith('//', index)) {
      index = endOf('\n', index)
    } else if (source.startsWith('/*', index)) {
      const end = source.indexOf('*/', index + 2)
      if (end < 0) throw new Error('Unterminated PHP comment')
      index = end + '*/'.length
    } else if (character === "'") {
      index = readSingleQuoted(source, index, push)
    } else if (character === '"') {
      index = readDoubleQuoted(source, index, push)
    } else if (source.startsWith('<<<', index)) {
      index = readHeredoc(source, index, push)
    } else if (character === '$' && isNameCharacter(source[index + 1])) {
      let end = index + 1
      while (isNameCharacter(source[end])) end++
      push('variable', source.slice(index, end))
      index = end
    } else if (isDigit(character)) {
      let end = index
      while (
        isNameCharacter(source[end]) ||
        (source[end] === '.' && isDigit(source[end + 1]))
      ) {
        end++
      }
      push('number', source.slice(index, end))
      index = end
    } else if (isNameCharacter(character)) {
      let end = index
      while (isNameCharacter(source[end])) end++
      push('name', source.slice(index, end))
      index = end
    } else {
      const symbol =
        SYMBOLS.find((candidate) => source.startsWith(candidate, index)) ??
        character
      push('symbol', symbol)
      index += symbol.length
    }
  }

  return tokens
}

function readSingleQuoted(
  source: string,
  start: number,
  push: (kind: TokenKind, text: string, value: string) => void,
): number {
  let value = ''
  let index = start + 1
  while (source[index] !== "'") {
    if (index >= source.length) throw new Error('Unterminated PHP string')
    const next = source[index + 1]
    if (source[index] === '\\' && (next === '\\' || next === "'")) {
      value += next
      index += 2
    } else {
      value += source[index]
      index++
    }
  }
  push('string', source.slice(start, index + 1), value)
  return index + 1
}

function readDoubleQuoted(
  source: string,
  start: number,
  push: (kind: TokenKind, text: string, value: string) => void,
): number {
  let value = ''
  let dynamic = false
  let index = start + 1
  while (source[index] !== '"') {
    if (index >= source.length) throw new Error('Unterminated PHP string')
    const character = source[index]
    const next = source[index + 1]
    if (character === '\\' && next !== undefined) {
      if (next === 'x' || next === 'u' || isDigit(next)) dynamic = true
      value += DOUBLE_QUOTED_ESCAPES[next] ?? `\\${next}`
      index += 2
      continue
    }
    if (character === '$' && (isNameCharacter(next) || next === '{')) {
      dynamic = true
    }
    if (character === '{' && next === '$') dynamic = true
    value += character
    index++
  }
  push(
    dynamic ? 'unsupported' : 'string',
    source.slice(start, index + 1),
    value,
  )
  return index + 1
}

function readHeredoc(
  source: string,
  start: number,
  push: (kind: TokenKind, text: string, value: string) => void,
): number {
  const lineEnd = source.indexOf('\n', start)
  if (lineEnd < 0) throw new Error('Unterminated PHP heredoc')
  const label = source
    .slice(start + '<<<'.length, lineEnd)
    .trim()
    .replaceAll("'", '')
    .replaceAll('"', '')
  let index = lineEnd + 1
  while (index < source.length) {
    const end = source.indexOf('\n', index)
    const line = source.slice(index, end < 0 ? source.length : end)
    const trimmed = line.trimStart()
    if (trimmed.startsWith(label) && !isNameCharacter(trimmed[label.length])) {
      const close = index + (line.length - trimmed.length) + label.length
      push('unsupported', source.slice(start, close), '')
      return close
    }
    if (end < 0) break
    index = end + 1
  }
  throw new Error(`Unterminated PHP heredoc ${label}`)
}

function isKeyword(token: Token | undefined, keyword: string): boolean {
  return token?.kind === 'name' && token.text.toLowerCase() === keyword
}

function isSymbol(token: Token | undefined, symbol: string): boolean {
  return token?.kind === 'symbol' && token.text === symbol
}

function resolveName(name: string, definition: ClassDefinition): string {
  const lower = name.toLowerCase()
  if (lower === 'self' || lower === 'static') return definition.name
  if (lower === 'parent') {
    const parent = definition.parents[0]
    if (parent === undefined) {
      throw new Error(`${definition.name} has no parent class`)
    }
    return parent
  }
  if (name.startsWith('\\')) return name.slice(1)
  const [first, ...rest] = name.split('\\')
  const imported = definition.imports.get(first.toLowerCase())
  if (imported !== undefined) return [imported, ...rest].join('\\')
  return definition.namespace === '' ? name : `${definition.namespace}\\${name}`
}

function readImports(
  tokens: Token[],
  start: number,
  imports: Map<string, string>,
): number {
  let index = start
  if (
    isKeyword(tokens[index], 'function') ||
    isKeyword(tokens[index], 'const')
  ) {
    while (!isSymbol(tokens[index], ';')) index++
    return index
  }

  const add = (name: string, alias: string | undefined) => {
    const qualified = name.startsWith('\\') ? name.slice(1) : name
    imports.set(
      (alias ?? qualified.split('\\').at(-1) ?? qualified).toLowerCase(),
      qualified,
    )
  }

  while (index < tokens.length && !isSymbol(tokens[index], ';')) {
    const name = tokens[index].text
    index++
    if (isSymbol(tokens[index], '{')) {
      index++
      while (!isSymbol(tokens[index], '}')) {
        const member = tokens[index].text
        index++
        let alias: string | undefined
        if (isKeyword(tokens[index], 'as')) {
          alias = tokens[index + 1].text
          index += 2
        }
        add(`${name}${member}`, alias)
        if (isSymbol(tokens[index], ',')) index++
      }
      index++
    } else {
      let alias: string | undefined
      if (isKeyword(tokens[index], 'as')) {
        alias = tokens[index + 1].text
        index += 2
      }
      add(name, alias)
    }
    if (isSymbol(tokens[index], ',')) index++
  }
  return index
}

function readExpression(
  tokens: Token[],
  start: number,
): { expression: Token[]; end: number } {
  let depth = 0
  let index = start
  while (index < tokens.length) {
    const token = tokens[index]
    if (token.kind === 'symbol') {
      if (['(', '[', '{', '#['].includes(token.text)) depth++
      if ([')', ']', '}'].includes(token.text)) depth--
      if (depth === 0 && (token.text === ',' || token.text === ';')) break
    }
    index++
  }
  return { expression: tokens.slice(start, index), end: index }
}

function readConstants(
  tokens: Token[],
  start: number,
  constants: Map<string, Token[]>,
): number {
  let index = start
  while (index < tokens.length) {
    let equals = index
    while (equals < tokens.length && !isSymbol(tokens[equals], '=')) equals++
    const name = tokens[equals - 1]
    if (name?.kind !== 'name') {
      throw new Error(`Malformed PHP constant near "${tokens[index]?.text}"`)
    }
    const { expression, end } = readExpression(tokens, equals + 1)
    constants.set(name.text, expression)
    index = end + 1
    if (!isSymbol(tokens[end], ',')) break
  }
  return index
}

function parseClass(source: string): ClassDefinition {
  const tokens = tokenize(source)
  const definition: ClassDefinition = {
    name: '',
    namespace: '',
    imports: new Map(),
    parents: [],
    constants: new Map(),
  }
  let index = 0

  while (index < tokens.length) {
    const token = tokens[index]
    const accessed = MEMBER_ACCESS.has(tokens[index - 1]?.text ?? '')

    if (accessed) {
      index++
    } else if (definition.name === '' && isKeyword(token, 'namespace')) {
      definition.namespace = tokens[index + 1].text
      index += 2
    } else if (definition.name === '' && isKeyword(token, 'use')) {
      index = readImports(tokens, index + 1, definition.imports)
    } else if (
      definition.name === '' &&
      token.kind === 'name' &&
      CLASS_KEYWORDS.has(token.text.toLowerCase()) &&
      tokens[index + 1]?.kind === 'name'
    ) {
      definition.name = resolveName(tokens[index + 1].text, definition)
      index += 2
      let inheriting = false
      while (index < tokens.length && !isSymbol(tokens[index], '{')) {
        const current = tokens[index]
        if (isKeyword(current, 'extends') || isKeyword(current, 'implements')) {
          inheriting = true
        } else if (current.kind === 'name' && inheriting) {
          definition.parents.push(resolveName(current.text, definition))
        } else if (!isSymbol(current, ',')) {
          inheriting = false
        }
        index++
      }
    } else if (definition.name !== '' && isKeyword(token, 'const')) {
      index = readConstants(tokens, index + 1, definition.constants)
    } else {
      index++
    }
  }

  if (definition.name === '') throw new Error('No PHP class found in source')
  return definition
}

class Expression {
  private index = 0

  constructor(
    private readonly tokens: Token[],
    private readonly definition: ClassDefinition,
    private readonly constants: PhpConstants,
    private readonly label: string,
  ) {}

  evaluate(): PhpValue {
    const value = this.concatenation()
    if (this.index < this.tokens.length) throw this.unsupported()
    return value
  }

  private concatenation(): PhpValue {
    let value = this.primary()
    while (isSymbol(this.tokens[this.index], '.')) {
      this.index++
      value = `${this.text(value)}${this.text(this.primary())}`
    }
    return value
  }

  private primary(): PhpValue {
    const token = this.tokens[this.index]
    if (token === undefined) throw this.unsupported()
    this.index++

    if (token.kind === 'string') return token.value
    if (token.kind === 'number') return this.number(token.text)
    if (isSymbol(token, '-') && this.tokens[this.index]?.kind === 'number') {
      return -this.number(this.tokens[this.index++].text)
    }
    if (isSymbol(token, '(')) {
      const value = this.concatenation()
      this.expect(')')
      return value
    }
    if (isSymbol(token, '[')) return this.array(']')
    if (token.kind === 'name') return this.name(token)

    this.index--
    throw this.unsupported()
  }

  private name(token: Token): PhpValue {
    const lower = token.text.toLowerCase()
    if (isSymbol(this.tokens[this.index], '::')) {
      const member = this.tokens[this.index + 1]
      if (member?.kind !== 'name') throw this.unsupported()
      this.index += 2
      const className = resolveName(token.text, this.definition)
      if (member.text.toLowerCase() === 'class') return className
      return this.constants.get(className, member.text)
    }
    if (lower === 'array' && isSymbol(this.tokens[this.index], '(')) {
      this.index++
      return this.array(')')
    }
    if (lower === 'true') return true
    if (lower === 'false') return false
    if (lower === 'null') return null

    this.index--
    throw this.unsupported()
  }

  private array(close: string): PhpArray {
    const array: PhpArray = new Map()
    let next = 0
    while (!isSymbol(this.tokens[this.index], close)) {
      const first = this.concatenation()
      let key: string | number = next
      let value = first
      if (isSymbol(this.tokens[this.index], '=>')) {
        this.index++
        key = this.key(first)
        value = this.concatenation()
      }
      if (typeof key === 'number' && key >= next) next = key + 1
      array.set(key, value)
      if (!isSymbol(this.tokens[this.index], ',')) break
      this.index++
    }
    this.expect(close)
    return array
  }

  private key(value: PhpValue): string | number {
    if (typeof value === 'number') return Math.trunc(value)
    if (typeof value === 'boolean') return value ? 1 : 0
    if (value === null) return ''
    if (typeof value === 'string') {
      return INTEGER_KEY.test(value) ? Number(value) : value
    }
    throw new Error(`${this.label} uses an array as an array key`)
  }

  private number(text: string): number {
    const value = Number(text.replaceAll('_', ''))
    if (Number.isNaN(value)) throw this.unsupported()
    return value
  }

  private text(value: PhpValue): string {
    if (typeof value === 'string') return value
    if (typeof value === 'number') return String(value)
    if (typeof value === 'boolean') return value ? '1' : ''
    if (value === null) return ''
    throw new Error(`${this.label} concatenates an array`)
  }

  private expect(symbol: string): void {
    if (!isSymbol(this.tokens[this.index], symbol)) throw this.unsupported()
    this.index++
  }

  private unsupported(): Error {
    const near = this.tokens[this.index]?.text ?? 'end of expression'
    return new Error(`${this.label} uses unsupported PHP near "${near}"`)
  }
}

export class PhpConstants {
  private readonly definitions = new Map<string, ClassDefinition>()

  private readonly values = new Map<string, PhpValue>()

  private readonly evaluating = new Set<string>()

  constructor(private readonly source: ClassSource) {}

  has(className: string, constant: string): boolean {
    return this.find(className, constant) !== null
  }

  get(className: string, constant: string): PhpValue {
    const label = `${className}::${constant}`
    const cached = this.values.get(label)
    if (cached !== undefined) return cached

    const found = this.find(className, constant)
    if (found === null) throw new Error(`${label} is not defined`)
    if (this.evaluating.has(label)) {
      throw new Error(`${label} refers to itself`)
    }

    this.evaluating.add(label)
    try {
      const value = new Expression(
        found.expression,
        found.definition,
        this,
        label,
      ).evaluate()
      this.values.set(label, value)
      return value
    } finally {
      this.evaluating.delete(label)
    }
  }

  private find(
    className: string,
    constant: string,
  ): { definition: ClassDefinition; expression: Token[] } | null {
    const definition = this.definition(className)
    const expression = definition.constants.get(constant)
    if (expression !== undefined) return { definition, expression }
    for (const parent of definition.parents) {
      const found = this.find(parent, constant)
      if (found !== null) return found
    }
    return null
  }

  private definition(className: string): ClassDefinition {
    const cached = this.definitions.get(className)
    if (cached !== undefined) return cached
    const definition = parseClass(this.source(className))
    if (definition.name.toLowerCase() !== className.toLowerCase()) {
      throw new Error(
        `Expected class ${className} but the source declares ${definition.name}`,
      )
    }
    this.definitions.set(className, definition)
    return definition
  }
}

export function phpString(value: PhpValue, label: string): string {
  if (typeof value !== 'string') throw new Error(`${label} is not a string`)
  return value
}

export function phpArray(value: PhpValue, label: string): PhpArray {
  if (!(value instanceof Map)) throw new Error(`${label} is not an array`)
  return value
}
