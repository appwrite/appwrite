import { afterEach, describe, expect, test } from 'bun:test'
import {
  formatCurrency,
  getCurrencySymbol,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { formatLocalMaintenanceWindow } from '@/lib/cloud-status-copy'
import {
  formatDedicatedAddonPrice,
  formatDedicatedMonthlyPrice,
} from '@/lib/database-create-pricing'
import { formatDatabaseOperationOverageRate } from '@/lib/databases/dedicated-database-plan'
import { resolveLanguagePreference } from '@/lib/i18n/active-language'
import { formatDollars, localizeDigits } from '@/lib/i18n/currency'
import { ensureLanguageDictionary } from '@/lib/i18n/dictionaries/load'
import {
  formatLocalizedDate,
  formatLocalizedDateShort,
  getIntlLocale,
  getReaderLocale,
} from '@/lib/i18n/date-format'
import { formatPricedText, priced } from '@/lib/pricing/priced-text'
import { createInstantCellFormatter } from '@/lib/spreadsheet-cell-formatting'
import { getSupportHoursInLocalTime } from '@/lib/support'
import {
  createUsageChartAxisTickFormatter,
  formatUsd,
} from '@/lib/usage/format-metric'
import {
  formatColumnNumericDisplay,
  formatColumnRangeDisplay,
} from '@/lib/utils/database-columns'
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

describe('formats that follow the selected language', () => {
  const globals = globalThis as { window?: unknown; localStorage?: unknown }
  const originalWindow = globals.window
  const originalLocalStorage = globals.localStorage

  function selectLanguage(language: string) {
    const localStorage = {
      getItem: (key: string) => (key === 'debug:language' ? language : null),
      setItem: () => {},
      removeItem: () => {},
    }
    globals.localStorage = localStorage
    globals.window = { localStorage }
  }

  afterEach(() => {
    globals.window = originalWindow
    globals.localStorage = originalLocalStorage
  })

  test('english follows the browser and a translated UI its own language', () => {
    expect(getReaderLocale('en')).toBeUndefined()
    expect(getReaderLocale('pt-br')).toBe('pt-BR')
    expect(getReaderLocale('ja')).toBe('ja-JP')
  })

  test('portuguese ignores an english browser', () => {
    selectLanguage('pt-br')

    const start = new Date(2026, 11, 28, 15, 5).toISOString()
    const end = new Date(2026, 11, 28, 17, 30).toISOString()
    expect(formatLocalMaintenanceWindow(start, end)).toStartWith(
      '28 de dez., 15:05 - 17:30 ',
    )
    expect(
      createInstantCellFormatter('UTC')('2026-12-28T15:05:00.000+00:00')
        .display,
    ).toBe('28/12/2026, 15:05')
    expect(getSupportHoursInLocalTime().startLocal).toMatch(/^\d{2}:\d{2}$/)
  })

  test('column defaults and ranges use portuguese digits but copy raw ones', () => {
    selectLanguage('pt-br')

    const long = formatColumnNumericDisplay(12_345_678, 'integer')
    expect(long?.label).toBe('1,23e+7')
    expect(long?.entries?.[0]).toMatchObject({
      detail: '12.345.678',
      copyValue: '12345678',
    })
    expect(formatColumnRangeDisplay(0, 1500, 'integer')?.label).toBe(
      '0 – 1.500',
    )
    expect(formatColumnRangeDisplay(0.5, null, 'double')?.label).toBe('≥ 0,5')
  })

  test('prices are written in portuguese in every billing currency', async () => {
    await ensureLanguageDictionary('pt-br')
    selectLanguage('pt-br')
    // Intl puts a no-break space after the symbol.
    const plain = (text: string) => text.replaceAll('\u00a0', ' ')

    expect(plain(formatCurrency(1234.5, 'USD'))).toBe('US$ 1.234,50')
    expect(plain(formatCurrency(20, 'GBP', { trimWholeAmounts: true }))).toBe(
      '£ 20',
    )
    expect(plain(formatDedicatedMonthlyPrice(1200.5, 'USD'))).toBe(
      'US$ 1.200,50/mês',
    )
    expect(plain(formatDedicatedAddonPrice(9.2, 'EUR'))).toBe('+€ 9,20/mês')
    expect(
      plain(
        formatPricedText(
          priced('{price} per screenshot', { USD: 0.004, EUR: 0.004 }),
          'EUR',
        ),
      ),
    ).toBe('€ 0,004 per screenshot')
    expect(
      plain(
        formatDatabaseOperationOverageRate({
          priceUsd: 0.05,
          currency: 'EUR',
          perOps: 100_000,
        }),
      ),
    ).toStartWith('€ 0,050 / ')
    // AI costs far below a cent, and the axis they are drawn on.
    expect(formatUsd(0.0123456)).toBe('US$ 0,0123')
    expect(formatUsd(1234.5)).toBe('US$ 1.234,50')
    expect(formatUsd(0.0000000001)).toBe('<US$ 0,000000001')
    const tick = createUsageChartAxisTickFormatter('usd', 4000)
    expect([0, 1500, 4000].map(tick)).toEqual([
      'US$\u00a00',
      'US$\u00a01,5K',
      'US$\u00a04K',
    ])
    expect(createUsageChartAxisTickFormatter('usd', 2)(0.5)).toBe(
      'US$\u00a00,50',
    )
    // Input adornments have room for one character.
    expect(getCurrencySymbol('USD')).toBe('$')
  })
})
