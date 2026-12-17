import { useEffect, useState } from 'react'

const MARKETING_IDLE_DELAY_MS = 3500
const MARKETING_IDLE_CALLBACK_TIMEOUT_MS = 2000

/**
 * Defers non-critical client-side fetches (e.g. visitor-country locale checks
 * for below-the-fold pricing, holiday overlays, promo banners, and cookie
 * consent) on marketing and docs routes until either the user interacts or
 * the page settles after load, so they never contend with FCP/LCP or appear on
 * the initial critical request chain.
 */
export function useMarketingIdleReady(immediate: boolean): boolean {
  const [ready, setReady] = useState(immediate)

  useEffect(() => {
    if (immediate) {
      setReady(true)
      return
    }
    if (typeof window === 'undefined') return

    let cancelled = false
    let timeoutId: number | undefined
    let idleId: number | undefined

    const cleanupInteraction = () => {
      window.removeEventListener('pointerdown', finish)
      window.removeEventListener('keydown', finish)
      window.removeEventListener('scroll', finish)
    }

    const finish = () => {
      if (cancelled) return
      cancelled = true
      cleanupInteraction()
      if (timeoutId !== undefined) window.clearTimeout(timeoutId)
      if (idleId !== undefined && 'cancelIdleCallback' in window) {
        window.cancelIdleCallback(idleId)
      }
      setReady(true)
    }

    const scheduleIdle = () => {
      timeoutId = window.setTimeout(() => {
        if ('requestIdleCallback' in window) {
          idleId = window.requestIdleCallback(finish, {
            timeout: MARKETING_IDLE_CALLBACK_TIMEOUT_MS,
          })
        } else {
          finish()
        }
      }, MARKETING_IDLE_DELAY_MS)
    }

    window.addEventListener('pointerdown', finish, { passive: true, once: true })
    window.addEventListener('keydown', finish, { passive: true, once: true })
    window.addEventListener('scroll', finish, { passive: true, once: true })

    if (document.readyState === 'complete') {
      scheduleIdle()
    } else {
      window.addEventListener('load', scheduleIdle, { once: true })
    }

    return () => {
      cancelled = true
      cleanupInteraction()
      window.removeEventListener('load', scheduleIdle)
      if (timeoutId !== undefined) window.clearTimeout(timeoutId)
      if (idleId !== undefined && 'cancelIdleCallback' in window) {
        window.cancelIdleCallback(idleId)
      }
    }
  }, [immediate])

  return immediate || ready
}
