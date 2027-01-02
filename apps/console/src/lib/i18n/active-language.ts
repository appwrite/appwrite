import {
  loadDebugOverrides,
  type DebugLanguageOverride,
} from '@/lib/debug-overrides'

export type SupportedLanguage = 'en' | 'he' | 'ja' | 'pt-br'

/**
 * Resolve a stored language preference to a concrete language.
 * Defaults to English when unset or invalid.
 */
export function resolveLanguagePreference(
  preference: DebugLanguageOverride | string,
): SupportedLanguage {
  if (
    preference === 'en' ||
    preference === 'he' ||
    preference === 'ja' ||
    preference === 'pt-br'
  ) {
    return preference
  }
  return 'en'
}

/**
 * Current active UI language from the stored preference.
 * Safe to call outside React and during SSR.
 */
export function getActiveLanguage(): SupportedLanguage {
  return resolveLanguagePreference(loadDebugOverrides().language)
}
