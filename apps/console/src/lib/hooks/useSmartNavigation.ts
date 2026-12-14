import { useCallback } from 'react'
import { useLocation, useNavigate } from '@tanstack/react-router'
import { useNavigationHistorySafe } from '@/components/global/providers/NavigationHistoryProvider'

interface UseSmartNavigationOptions {
  /**
   * Explicit path to navigate to when closing.
   * If provided, this path will always be used instead of internal history.
   */
  fallbackPath?: string
}

/**
 * Hook for smart navigation with explicit path support
 *
 * Navigation priority:
 * 1. If fallbackPath is provided → navigate to that path
 * 2. If no fallbackPath → go back to the last internal console page on
 *    another path: earlier steps of this page (the same path with other
 *    search params) are skipped, so closing never lands on one
 * 3. If no internal history → go to root
 *
 * Important: This hook only considers navigation within the console.
 * If the user came from an external site, it will NOT go back to that site.
 *
 * @example
 * ```tsx
 * // With explicit path - always navigates to /organizations/123/settings/billing
 * const goBack = useSmartNavigation({ fallbackPath: '/organizations/123/settings/billing' })
 *
 * // Without explicit path - uses internal console history or root
 * const goBack = useSmartNavigation()
 *
 * <Button onClick={goBack}>Cancel</Button>
 * ```
 */
export function useSmartNavigation({
  fallbackPath,
}: UseSmartNavigationOptions = {}) {
  const navigate = useNavigate()
  const navigationHistory = useNavigationHistorySafe()
  const pathname = useLocation({ select: (location) => location.pathname })

  const goBack = useCallback(() => {
    // Priority 1: If explicit path is provided, always use it
    if (fallbackPath) {
      navigate({ to: fallbackPath as unknown })
      return
    }

    // Priority 2: Go back to the last internal console page on another path
    if (navigationHistory) {
      const previous = navigationHistory
        .getBackStack()
        .reverse()
        .find((entry) => entry.path.split('?')[0] !== pathname)
      if (previous) {
        navigationHistory.popUntil(previous.path)
        // A step back: the page being closed is not history to return to.
        navigationHistory.skipNextPush()
        navigate({ to: previous.path as unknown })
        return
      }
    }

    // Priority 3: No internal history, go to root
    navigate({ to: '/' as unknown })
  }, [navigate, fallbackPath, navigationHistory, pathname])

  return goBack
}
