import { describe, expect, test } from 'bun:test'
import {
  aggregateCommand,
  explainCommand,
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
  test('moves $db to the outer command', () => {
    const command = explainCommand(
      aggregateCommand(1, [{ $currentOp: {} }], { $db: 'admin' }),
      'queryPlanner',
    )
    expect(command.$db).toBe('admin')
    expect(command.explain).not.toHaveProperty('$db')
    expect(Object.keys(command)[0]).toBe('explain')
  })

  test('adds no $db when the command has none', () => {
    expect(explainCommand({ find: 'orders', filter: {} })).toEqual({
      explain: { find: 'orders', filter: {} },
      verbosity: 'executionStats',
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
