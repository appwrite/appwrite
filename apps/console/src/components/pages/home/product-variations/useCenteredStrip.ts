import { useEffect, useRef } from 'react'

/**
 * On a touch screen, moves the chosen product to the middle of a strip that
 * scrolls sideways, so its neighbors stay in reach. Never with a mouse: the
 * strip would slide under the pointer and select the next one.
 */
export function useCenteredStrip(activeId: string | undefined) {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const strip = ref.current
    const item = strip?.querySelector('[data-active]')
    if (!strip || !item || !window.matchMedia('(hover: none)').matches) return
    const outer = strip.getBoundingClientRect()
    const inner = item.getBoundingClientRect()
    strip.scrollBy({
      left: inner.left + inner.width / 2 - outer.left - outer.width / 2,
      behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
    })
  }, [activeId])
  return ref
}
