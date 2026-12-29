import { formatDollars, localizeDigits } from '@/lib/i18n/currency'
import { useI18n } from '@/lib/i18n'

/** A US dollar amount in the page's language: `$1,250`, or `US$ 1.250` in Portuguese. */
export function Dollars({ amount }: { amount: number | string }) {
  const { language } = useI18n()
  return formatDollars(
    typeof amount === 'number' ? amount.toLocaleString('en-US') : amount,
    language,
  )
}

/** A number already written in English digits, with the page language's separators. */
export function Digits({ children }: { children: string }) {
  const { language } = useI18n()
  return localizeDigits(children, language)
}
