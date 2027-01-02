import { enUS } from 'react-day-picker/locale/en-US'
import { he } from 'react-day-picker/locale/he'
import { ja } from 'react-day-picker/locale/ja'
import {
  getActiveLanguage,
  type SupportedLanguage,
} from '@/lib/i18n/active-language'

type DayPickerLocale = typeof enUS

// Apart from `date-format`, which the app shell imports on every page: these
// locales bring react-day-picker's date library with them, and only a calendar
// needs it.
const DAY_PICKER_LOCALES: Record<SupportedLanguage, DayPickerLocale> = {
  en: enUS,
  he,
  ja,
}

export function getDayPickerLocale(
  language: SupportedLanguage = getActiveLanguage(),
): DayPickerLocale {
  return DAY_PICKER_LOCALES[language] ?? enUS
}
