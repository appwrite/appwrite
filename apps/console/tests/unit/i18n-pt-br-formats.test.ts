import { describe, expect, test } from 'bun:test'
import { resolveLanguagePreference } from '@/lib/i18n/active-language'
import { formatDollars, localizeDigits } from '@/lib/i18n/currency'
import {
  formatLocalizedDate,
  formatLocalizedDateShort,
  getIntlLocale,
} from '@/lib/i18n/date-format'
import { formatBitrate } from '@/lib/utils/video-format'

const DATE = new Date(2026, 11, 28, 15, 5)

describe('brazilian portuguese formats', () => {
  test('the stored preference resolves to the server locale code', () => {
    expect(resolveLanguagePreference('pt-br')).toBe('pt-br')
    expect(resolveLanguagePreference('pt')).toBe('en')
    expect(getIntlLocale('pt-br')).toBe('pt-BR')
  })

  test('dates put the day first and use a 24-hour clock', () => {
    expect(formatLocalizedDate(DATE, 'MMM d, yyyy', 'pt-br')).toBe(
      '28 de dez de 2026',
    )
    expect(formatLocalizedDate(DATE, 'MMM d, yyyy HH:mm', 'pt-br')).toBe(
      '28 de dez de 2026, 15:05',
    )
    expect(formatLocalizedDate(DATE, 'MMM d, h:mm a', 'pt-br')).toBe(
      '28 dez, 15:05',
    )
    expect(formatLocalizedDateShort(DATE, 'pt-br')).toBe('28 de dez. de 2026')
  })

  test('other languages keep the pattern as written', () => {
    expect(formatLocalizedDate(DATE, 'MMM d, yyyy', 'en')).toBe('Dec 28, 2026')
    expect(formatLocalizedDate(DATE, 'yyyy-MM-dd', 'pt-br')).toBe('2026-12-28')
  })

  test('dollar amounts name the currency and swap the separators', () => {
    expect(formatDollars(25, 'pt-br')).toBe('US$ 25')
    expect(formatDollars('1,250.50', 'pt-br')).toBe('US$ 1.250,50')
    expect(formatDollars('1,250.50', 'en')).toBe('$1,250.50')
    expect(formatDollars(25, 'ja')).toBe('$25')
  })

  test('amounts swap the separators and put a space before the unit', () => {
    expect(localizeDigits('1,250.5GB', 'pt-br')).toBe('1.250,5 GB')
    expect(localizeDigits('1.5 TB', 'pt-br')).toBe('1,5 TB')
    expect(localizeDigits('1,250.5GB', 'en')).toBe('1,250.5GB')
  })

  test('a caller can ask for one language whatever the active one is', () => {
    expect(formatBitrate(2_800_000, 'bps', 'pt-br')).toBe('2,80 Mbps')
    expect(formatBitrate(2_800_000, 'bps', 'en')).toBe('2.80 Mbps')
  })
})
