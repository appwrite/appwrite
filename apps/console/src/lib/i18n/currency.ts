import {
  getActiveLanguage,
  type SupportedLanguage,
} from '@/lib/i18n/active-language'

/**
 * Rewrites an already formatted amount the way the active language writes it:
 * `1,250.5GB` in English is `1.250,5 GB` in Portuguese, with the separators
 * swapped and a space before the unit. Never pass versions, IPs or other
 * dotted ids.
 */
export function localizeDigits(
  text: string,
  language: SupportedLanguage = getActiveLanguage(),
): string {
  if (language !== 'pt-br') return text
  return text
    .replace(/(?<=\d)[.,](?=\d)/g, (mark) => (mark === '.' ? ',' : '.'))
    .replace(/(?<=\d)(?=[KMGT]B\b)/g, ' ')
}

/**
 * A US dollar amount as the active language writes it: `$1,250.50` in English,
 * `US$ 1.250,50` in Portuguese, where `$` alone does not say which currency.
 * Takes the amount already rounded, in English digits, so each caller keeps
 * its own precision.
 */
export function formatDollars(
  amount: number | string,
  language: SupportedLanguage = getActiveLanguage(),
): string {
  if (language !== 'pt-br') return `$${amount}`
  return `US$ ${localizeDigits(String(amount), language)}`
}
