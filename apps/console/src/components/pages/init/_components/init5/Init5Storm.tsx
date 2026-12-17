import { useEventCallback } from '@/hooks/use-event-callback'
import { useTheme } from 'next-themes'
import { useEffect, useRef } from 'react'
import {
  createInitStorm,
  type InitStorm,
  type InitStormEdges,
} from '@/lib/init/init5-hero/storm'
import { isDarkChrome, readPalette } from '@/lib/init/init5-hero/palette'
import { cn } from '@/lib/utils'

/**
 * The Init 5 storm behind a surface: soft fog along its `edges` with
 * lightning flashing inside it. Fills its nearest positioned parent and runs
 * only while it is on screen.
 */
export function Init5Storm({
  edges,
  dark = false,
  className,
}: {
  edges: InitStormEdges
  /** Always the dark storm, for a surface that is dark in either theme. */
  dark?: boolean
  className?: string
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const stormRef = useRef<InitStorm | null>(null)
  const { resolvedTheme } = useTheme()
  const isDark = dark || isDarkChrome(resolvedTheme)
  const initialPalette = useEventCallback((surface: HTMLElement) =>
    readPalette(surface, isDark),
  )

  useEffect(() => {
    const canvas = canvasRef.current
    const surface = canvas?.parentElement
    if (!canvas || !surface) return

    let disposed = false
    let cleanup: (() => void) | null = null
    let idleId: number | undefined

    // Defer WebGL storm compilation and palette reads until after initial paint
    // so the decorative banner canvas never blocks hydration or forces reflow.
    const startStorm = () => {
      if (disposed || !canvas.isConnected) return
      const reducedMotion = window.matchMedia(
        '(prefers-reduced-motion: reduce)',
      ).matches
      const storm = createInitStorm(canvas, {
        palette: initialPalette(surface),
        reducedMotion,
        edges,
      })
      if (!storm) return
      stormRef.current = storm

      const resizeObserver = new ResizeObserver((entries) => {
        const entry = entries[0]
        if (!entry) return
        storm.resize(entry.contentRect.width, entry.contentRect.height)
      })
      resizeObserver.observe(canvas)
      const visibility = new IntersectionObserver(([entry]) =>
        storm.setActive(Boolean(entry?.isIntersecting)),
      )
      visibility.observe(canvas)

      cleanup = () => {
        resizeObserver.disconnect()
        visibility.disconnect()
        storm.dispose()
        stormRef.current = null
        // Free the context once the canvas has left the page, so storms that come
        // and go never pile up live contexts. A development remount keeps the
        // same canvas, and its context, attached.
        queueMicrotask(() => {
          if (canvas.isConnected) return
          canvas
            .getContext('webgl')
            ?.getExtension('WEBGL_lose_context')
            ?.loseContext()
        })
      }
    }

    const timeoutId = window.setTimeout(() => {
      if ('requestIdleCallback' in window) {
        idleId = window.requestIdleCallback(startStorm, { timeout: 1500 })
      } else {
        startStorm()
      }
    }, 300)

    return () => {
      disposed = true
      window.clearTimeout(timeoutId)
      if (idleId !== undefined && 'cancelIdleCallback' in window) {
        window.cancelIdleCallback(idleId)
      }
      cleanup?.()
    }
    // The storm is built once per edge layout; theme changes repaint it below.
  }, [edges, initialPalette])

  useEffect(() => {
    const storm = stormRef.current
    const surface = canvasRef.current?.parentElement
    if (storm && surface) storm.setPalette(readPalette(surface, isDark))
  }, [isDark, resolvedTheme])

  return (
    <canvas
      ref={canvasRef}
      aria-hidden
      className={cn(
        'pointer-events-none absolute inset-0 h-full w-full',
        // Light adds to a dark surface, as in the hero.
        isDark && 'mix-blend-screen',
        className,
      )}
    />
  )
}
