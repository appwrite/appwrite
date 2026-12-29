import { format } from 'date-fns'
import type { Locale } from 'date-fns'
import { enUS } from 'date-fns/locale/en-US'
import { he as heDateFns } from 'date-fns/locale/he'
import { ja as jaDateFns } from 'date-fns/locale/ja'
import { ptBR as ptBrDateFns } from 'date-fns/locale/pt-BR'
import { enUS as enDayPickerLocale } from 'react-day-picker/locale/en-US'
import { he as heDayPickerLocale } from 'react-day-picker/locale/he'
import { ja as jaDayPickerLocale } from 'react-day-picker/locale/ja'
import { ptBR as ptBrDayPickerLocale } from 'react-day-picker/locale/pt-BR'
import {
  getActiveLanguage,
  type SupportedLanguage,
} from '@/lib/i18n/active-language'

type DayPickerLocale = typeof enDayPickerLocale

const DATE_FNS_LOCALES: Record<SupportedLanguage, Locale> = {
  en: enUS,
  he: heDateFns,
  ja: jaDateFns,
  'pt-br': ptBrDateFns,
}

const INTL_LOCALES: Record<SupportedLanguage, string> = {
  en: 'en-US',
  he: 'he-IL',
  ja: 'ja-JP',
  'pt-br': 'pt-BR',
}

const DAY_PICKER_LOCALES: Record<SupportedLanguage, DayPickerLocale> = {
  en: enDayPickerLocale,
  he: heDayPickerLocale,
  ja: jaDayPickerLocale,
  'pt-br': ptBrDayPickerLocale,
}

/**
 * `format` patterns are written in English order. Portuguese puts the day
 * first and uses a 24-hour clock, so each pattern in use has its own form.
 */
const DATE_PATTERNS: Partial<
  Record<SupportedLanguage, Record<string, string>>
> = {
  'pt-br': {
    'MMM d': 'd MMM',
    'MMM d, HH:mm': 'd MMM, HH:mm',
    'MMM d, h:mm a': 'd MMM, HH:mm',
    'MMM d · h:mm a': 'd MMM · HH:mm',
    'MMM d, yyyy': "d 'de' MMM 'de' yyyy",
    'MMM d, yyyy HH:mm': "d 'de' MMM 'de' yyyy, HH:mm",
    'EEE, MMM d, yyyy': "EEE, d 'de' MMM 'de' yyyy",
    'MMM yyyy': "MMM 'de' yyyy",
    'h:mm a': 'HH:mm',
  },
}

export function getDateFnsLocale(
  language: SupportedLanguage = getActiveLanguage(),
): Locale {
  return DATE_FNS_LOCALES[language] ?? enUS
}

export function getIntlLocale(
  language: SupportedLanguage = getActiveLanguage(),
): string {
  return INTL_LOCALES[language] ?? 'en-US'
}

/**
 * Locale for times and dates shown in the reader's own convention. English
 * follows the browser, so a British reader keeps the day first; a translated
 * UI follows its own language, whatever the browser is set to.
 */
export function getReaderLocale(
  language: SupportedLanguage = getActiveLanguage(),
): string | undefined {
  return language === 'en' ? undefined : getIntlLocale(language)
}

export function getDayPickerLocale(
  language: SupportedLanguage = getActiveLanguage(),
): DayPickerLocale {
  return DAY_PICKER_LOCALES[language] ?? enDayPickerLocale
}

/** date-fns `format` with locale derived from the active UI language. */
export function formatLocalizedDate(
  date: Date,
  pattern: string,
  language: SupportedLanguage = getActiveLanguage(),
): string {
  return format(date, DATE_PATTERNS[language]?.[pattern] ?? pattern, {
    locale: getDateFnsLocale(language),
  })
}

export function formatLocalizedDateTime(
  date: Date,
  options: Intl.DateTimeFormatOptions,
  language: SupportedLanguage = getActiveLanguage(),
): string {
  return date.toLocaleString(getIntlLocale(language), options)
}

/** International short date, e.g. "11 Dec 2025" / "11 בדצמ׳ 2025". */
export function formatLocalizedDateShort(
  date: Date,
  language: SupportedLanguage = getActiveLanguage(),
): string {
  return date.toLocaleDateString(getIntlLocale(language), {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  })
}
