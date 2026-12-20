import { describe, expect, test } from 'bun:test'
import {
  findMongoCollationLocale,
  MONGO_COLLATION_LOCALES,
  mongoCollationLanguageName,
} from '../../src/lib/mongo/collation'

describe('MONGO_COLLATION_LOCALES', () => {
  test('lists each code once', () => {
    const codes = MONGO_COLLATION_LOCALES.map((locale) => locale.code)
    expect(new Set(codes).size).toBe(codes.length)
    expect(codes).not.toContain('simple')
  })

  test('reads the variant from the code', () => {
    expect(findMongoCollationLocale('de_AT@collation=phonebook')).toEqual({
      code: 'de_AT@collation=phonebook',
      language: 'German (Austria)',
      variant: 'phonebook',
    })
    expect(findMongoCollationLocale('en')?.variant).toBeUndefined()
    expect(findMongoCollationLocale('xx')).toBeUndefined()
  })
})

describe('mongoCollationLanguageName', () => {
  const posix = findMongoCollationLocale('en_US_POSIX')!

  test("keeps MongoDB's name in English", () => {
    expect(mongoCollationLanguageName(posix, 'en')).toBe(
      'English (United States, Computer)',
    )
  })

  test('names the language in the display language', () => {
    expect(
      mongoCollationLanguageName(findMongoCollationLocale('de')!, 'ja'),
    ).toBe(new Intl.DisplayNames(['ja'], { type: 'language' }).of('de')!)
  })

  test("falls back to MongoDB's name for a tag the browser cannot name", () => {
    expect(
      mongoCollationLanguageName({ code: 'not a tag', language: 'Kept' }, 'he'),
    ).toBe('Kept')
  })
})
