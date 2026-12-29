import { describe, expect, test } from 'bun:test'
import { parseAndValidateInlineCellInput as parse } from '@/lib/database-row-inline-edits'

describe('multi-line inline cell values', () => {
  test.each(['text', 'mediumtext', 'longtext', 'string', 'varchar'])(
    'keeps line breaks and indentation for %s',
    (type) => {
      const value = '  line one\nline two\nline three!\n'
      expect(parse(value, { type })).toEqual({ ok: true, value })
    },
  )

  test('still trims single-line strings', () => {
    expect(parse('  hello  ', { type: 'string' })).toEqual({
      ok: true,
      value: 'hello',
    })
  })
})
