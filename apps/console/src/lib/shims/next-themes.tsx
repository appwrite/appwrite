'use client'

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type Dispatch,
  type ReactNode,
  type SetStateAction,
} from 'react'

type Attribute = `data-${string}` | 'class'

export interface ThemeProviderProps {
  themes?: string[]
  forcedTheme?: string
  enableSystem?: boolean
  disableTransitionOnChange?: boolean
  enableColorScheme?: boolean
  storageKey?: string
  defaultTheme?: string
  attribute?: Attribute | Attribute[]
  value?: Record<string, string>
  nonce?: string
  scriptProps?: Record<string, unknown>
  children?: ReactNode
}

export interface UseThemeProps {
  themes: string[]
  forcedTheme?: string
  setTheme: Dispatch<SetStateAction<string>>
  theme?: string
  resolvedTheme?: string
  systemTheme?: 'dark' | 'light'
}

const COLOR_SCHEMES = ['light', 'dark']
const MEDIA = '(prefers-color-scheme: dark)'
const DEFAULT_THEMES = ['light', 'dark']
const IS_SERVER = typeof window === 'undefined'

const ThemeContext = createContext<UseThemeProps | undefined>(undefined)
const FALLBACK_CONTEXT: UseThemeProps = {
  setTheme: () => {},
  themes: [],
}

function getStoredTheme(key: string, fallback?: string): string | undefined {
  if (IS_SERVER) return undefined
  try {
    return localStorage.getItem(key) || fallback
  } catch {
    return fallback
  }
}

function getSystemTheme(media?: MediaQueryList | MediaQueryListEvent): 'dark' | 'light' {
  if (IS_SERVER) return 'dark'
  const query = media ?? window.matchMedia(MEDIA)
  return query.matches ? 'dark' : 'light'
}

function disableTransitions(nonce?: string): () => void {
  const css = document.createElement('style')
  if (nonce) css.setAttribute('nonce', nonce)
  css.appendChild(
    document.createTextNode(
      '*,*::before,*::after{-webkit-transition:none!important;-moz-transition:none!important;-o-transition:none!important;-ms-transition:none!important;transition:none!important}',
    ),
  )
  document.head.appendChild(css)

  return () => {
    window.getComputedStyle(document.body)
    window.setTimeout(() => {
      document.head.removeChild(css)
    }, 1)
  }
}

function isThemeAlreadyApplied(
  el: HTMLElement,
  attribute: Attribute | Attribute[],
  attrValues: string[],
  mappedName: string | undefined,
  enableColorScheme: boolean,
  expectedColorScheme: string | null,
): boolean {
  const attrs = Array.isArray(attribute) ? attribute : [attribute]
  for (const attr of attrs) {
    if (attr === 'class') {
      if (mappedName && !el.classList.contains(mappedName)) return false
      for (const candidate of attrValues) {
        if (candidate !== mappedName && el.classList.contains(candidate)) {
          return false
        }
      }
    } else if (attr.startsWith('data-')) {
      const current = el.getAttribute(attr)
      if ((mappedName ?? null) !== current) return false
    }
  }
  if (enableColorScheme && expectedColorScheme !== null) {
    if (el.style.colorScheme !== expectedColorScheme) return false
  }
  return true
}

function ThemeInner({
  forcedTheme,
  disableTransitionOnChange = false,
  enableSystem = true,
  enableColorScheme = true,
  storageKey = 'theme',
  themes = DEFAULT_THEMES,
  defaultTheme = enableSystem ? 'system' : 'light',
  attribute = 'data-theme',
  value,
  children,
  nonce,
}: ThemeProviderProps) {
  const [theme, setThemeState] = useState<string | undefined>(() =>
    getStoredTheme(storageKey, defaultTheme),
  )
  const [resolvedSystemTheme, setResolvedSystemTheme] = useState<
    'dark' | 'light' | undefined
  >(() => (enableSystem ? getSystemTheme() : undefined))
  const didApplyOnceRef = useRef(false)

  const attrValues = useMemo(
    () => (value ? Object.values(value) : themes),
    [value, themes],
  )

  const applyTheme = useCallback(
    (target: string | undefined) => {
      if (!target || typeof document === 'undefined') return
      const resolved =
        target === 'system' && enableSystem ? getSystemTheme() : target
      const mapped = value ? value[resolved] : resolved
      const el = document.documentElement
      const expectedColorScheme = enableColorScheme
        ? COLOR_SCHEMES.includes(resolved)
          ? resolved
          : COLOR_SCHEMES.includes(defaultTheme)
            ? defaultTheme
            : null
        : null

      // Boot script (`THEME_SCRIPT`) already applied the active theme before first
      // paint. Avoid injecting a transition-blocking <style> and forcing a
      // getComputedStyle(document.body) reflow on mount when nothing changed.
      const alreadyApplied = isThemeAlreadyApplied(
        el,
        attribute,
        attrValues,
        mapped,
        enableColorScheme,
        expectedColorScheme,
      )
      if (alreadyApplied) {
        didApplyOnceRef.current = true
        return
      }

      const enableTransitions =
        disableTransitionOnChange && didApplyOnceRef.current
          ? disableTransitions(nonce)
          : null
      didApplyOnceRef.current = true

      const attrs = Array.isArray(attribute) ? attribute : [attribute]
      for (const attr of attrs) {
        if (attr === 'class') {
          el.classList.remove(...attrValues)
          if (mapped) el.classList.add(mapped)
        } else if (attr.startsWith('data-')) {
          if (mapped) {
            el.setAttribute(attr, mapped)
          } else {
            el.removeAttribute(attr)
          }
        }
      }

      if (enableColorScheme && expectedColorScheme !== null) {
        el.style.colorScheme = expectedColorScheme
      }

      enableTransitions?.()
    },
    [
      attribute,
      attrValues,
      defaultTheme,
      disableTransitionOnChange,
      enableColorScheme,
      enableSystem,
      nonce,
      value,
    ],
  )

  const setTheme = useCallback<Dispatch<SetStateAction<string>>>(
    (next) => {
      setThemeState((prev) => {
        const nextTheme =
          typeof next === 'function' ? next(prev ?? defaultTheme) : next
        try {
          localStorage.setItem(storageKey, nextTheme)
        } catch {
          // Storage unavailable
        }
        return nextTheme
      })
    },
    [defaultTheme, storageKey],
  )

  // Only subscribe to prefers-color-scheme when system themes are enabled.
  // Stock next-themes calls setResolvedTheme unconditionally on mount even with
  // enableSystem={false}, forcing a root context re-render during hydration.
  useEffect(() => {
    if (!enableSystem) return
    const media = window.matchMedia(MEDIA)
    const handleMediaChange = (event: MediaQueryList | MediaQueryListEvent) => {
      const next = getSystemTheme(event)
      setResolvedSystemTheme((prev) => (prev === next ? prev : next))
      if (theme === 'system' && !forcedTheme) {
        applyTheme('system')
      }
    }
    media.addEventListener('change', handleMediaChange)
    handleMediaChange(media)
    return () => media.removeEventListener('change', handleMediaChange)
  }, [applyTheme, enableSystem, forcedTheme, theme])

  useEffect(() => {
    const handleStorage = (event: StorageEvent) => {
      if (event.key !== storageKey) return
      if (event.newValue) {
        setThemeState(event.newValue)
      } else {
        setTheme(defaultTheme)
      }
    }
    window.addEventListener('storage', handleStorage)
    return () => window.removeEventListener('storage', handleStorage)
  }, [defaultTheme, setTheme, storageKey])

  useEffect(() => {
    applyTheme(forcedTheme ?? theme)
  }, [applyTheme, forcedTheme, theme])

  const providerThemes = useMemo(
    () => (enableSystem ? [...themes, 'system'] : themes),
    [enableSystem, themes],
  )

  const contextValue = useMemo<UseThemeProps>(
    () => ({
      theme,
      setTheme,
      forcedTheme,
      resolvedTheme: theme === 'system' ? resolvedSystemTheme : theme,
      themes: providerThemes,
      systemTheme: enableSystem ? resolvedSystemTheme : undefined,
    }),
    [
      enableSystem,
      forcedTheme,
      providerThemes,
      resolvedSystemTheme,
      setTheme,
      theme,
    ],
  )

  return (
    <ThemeContext.Provider value={contextValue}>{children}</ThemeContext.Provider>
  )
}

export function ThemeProvider(props: ThemeProviderProps) {
  const existing = useContext(ThemeContext)
  if (existing) return <>{props.children}</>
  return <ThemeInner {...props} />
}

export function useTheme(): UseThemeProps {
  return useContext(ThemeContext) ?? FALLBACK_CONTEXT
}
