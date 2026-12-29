import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useDebugOverrides, type DebugLanguageOverride } from '@/lib/debug-overrides'
import { enCatalog, type EnCatalog } from '@/lib/i18n/messages/en' // pragma: allowlist secret
import {
  resolveLanguagePreference,
  type SupportedLanguage,
} from '@/lib/i18n/active-language'
import { ensureLanguageDictionary } from '@/lib/i18n/dictionaries/load'

export type { SupportedLanguage }

const loadedCatalogs: Partial<Record<SupportedLanguage, EnCatalog>> = {
  en: enCatalog,
}

async function loadLanguageCatalog(
  language: SupportedLanguage,
): Promise<EnCatalog> {
  const existing = loadedCatalogs[language]
  if (existing) return existing

  if (language === 'he') {
    const mod = await import('@/lib/i18n/messages/he')
    loadedCatalogs.he = mod.heCatalog
    return mod.heCatalog
  }

  if (language === 'ja') {
    const mod = await import('@/lib/i18n/messages/ja')
    loadedCatalogs.ja = mod.jaCatalog
    return mod.jaCatalog
  }

  if (language === 'pt-br') {
    const mod = await import('@/lib/i18n/messages/pt-br')
    loadedCatalogs['pt-br'] = mod.ptBrCatalog
    return mod.ptBrCatalog
  }

  return enCatalog
}

type I18nContextValue = {
  language: SupportedLanguage
  languagePreference: DebugLanguageOverride
  catalog: EnCatalog
}

const DEFAULT_LANGUAGE: SupportedLanguage = 'en'

const I18nContext = createContext<I18nContextValue>({
  language: DEFAULT_LANGUAGE,
  languagePreference: 'en',
  catalog: enCatalog,
})

export function I18nProvider({ children }: { children: ReactNode }) {
  const { language: languagePreference } = useDebugOverrides()
  const language = resolveLanguagePreference(languagePreference)
  const [catalog, setCatalog] = useState<EnCatalog>(
    () => loadedCatalogs[language] ?? enCatalog,
  )

  useEffect(() => {
    if (typeof document === 'undefined') return
    document.documentElement.lang = language
  }, [language])

  useEffect(() => {
    const cached = loadedCatalogs[language]
    if (cached) {
      setCatalog(cached)
    } else {
      let cancelled = false
      void loadLanguageCatalog(language).then((loaded) => {
        if (!cancelled) setCatalog(loaded)
      })
      void ensureLanguageDictionary(language)
      return () => {
        cancelled = true
      }
    }
    void ensureLanguageDictionary(language)
  }, [language])

  const value = useMemo<I18nContextValue>(
    () => ({
      language,
      languagePreference,
      catalog,
    }),
    [language, languagePreference, catalog],
  )

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>
}

export function useI18n() {
  return useContext(I18nContext)
}

export function getEnglishCatalog() {
  return enCatalog
}
