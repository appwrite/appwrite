import { useEffect } from 'react'
import { applyFaviconHref } from '@/lib/favicon'
import { usesThemeAwareFaviconHost } from '@/lib/utils/theme-favicon-host'

export function DynamicFavicon() {
  useEffect(() => {
    if (!usesThemeAwareFaviconHost()) return

    applyFaviconHref('/logo-theme.svg', {
      source: 'dynamic-favicon',
      reason: 'Theme-aware favicon host (dev/local)',
      variant: 'theme',
    })
  }, [])

  return null
}
