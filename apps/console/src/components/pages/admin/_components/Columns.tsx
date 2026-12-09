import type { PointerEvent as ReactPointerEvent, ReactNode } from 'react'
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react'
import type { ImperativePanelHandle } from 'react-resizable-panels'
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@/components/ui/resizable'
import {
  horizontalResizeDeltaPx,
  setBodyResizeDragActive,
  verticalPanelResizeHandleClass,
} from '@/lib/layout/horizontal-resize'
import {
  ADMIN_NAV_DEFAULT_WIDTH_PX,
  ADMIN_NAV_MAX_WIDTH_PX,
  ADMIN_NAV_MIN_WIDTH_PX,
  ADMIN_PANE_MIN_WIDTH_PX,
  ADMIN_RAIL_COLLAPSED_WIDTH_PX,
  ADMIN_RAIL_DEFAULT_WIDTH_PX,
  clampAdminNavWidthPx,
  clampAdminRailWidthPx,
  computeTwoPanelHorizontalLayout,
  effectivePanelGroupWidthPx,
  syncPanelGroupFirstPanePx,
} from '@/lib/resizable-layout'
import { cn } from '@/lib/utils'

/**
 * Column sizes of the Admin explorer, kept per browser: the explorer rail's
 * width and whether it is collapsed, and the section column's width. The
 * section column has one width for queues and entities, so switching views
 * never moves it.
 */
type Columns = { rail: number; nav: number; collapsed: boolean }

const COLUMNS_KEY = 'admin.explorer.columns'
const COLUMNS_EVENT = 'admin-explorer-columns-changed'
const DEFAULT_COLUMNS: Columns = {
  rail: ADMIN_RAIL_DEFAULT_WIDTH_PX,
  nav: ADMIN_NAV_DEFAULT_WIDTH_PX,
  collapsed: false,
}

let snapshot: { raw: string | null; columns: Columns } = {
  raw: null,
  columns: DEFAULT_COLUMNS,
}

function readColumns(): Columns {
  if (typeof window === 'undefined') return DEFAULT_COLUMNS
  let raw: string | null = null
  try {
    raw = window.localStorage.getItem(COLUMNS_KEY)
  } catch {
    return DEFAULT_COLUMNS
  }
  if (raw === snapshot.raw) return snapshot.columns
  let columns = DEFAULT_COLUMNS
  try {
    const parsed = raw ? (JSON.parse(raw) as Partial<Columns>) : {}
    columns = {
      rail:
        typeof parsed.rail === 'number'
          ? clampAdminRailWidthPx(parsed.rail)
          : DEFAULT_COLUMNS.rail,
      nav:
        typeof parsed.nav === 'number'
          ? clampAdminNavWidthPx(parsed.nav)
          : DEFAULT_COLUMNS.nav,
      collapsed: parsed.collapsed === true,
    }
  } catch {
    columns = DEFAULT_COLUMNS
  }
  snapshot = { raw, columns }
  return columns
}

function writeColumns(next: Partial<Columns>) {
  try {
    window.localStorage.setItem(
      COLUMNS_KEY,
      JSON.stringify({ ...readColumns(), ...next }),
    )
  } catch {
    /* private mode */
  }
  window.dispatchEvent(new Event(COLUMNS_EVENT))
}

function subscribeColumns(onChange: () => void) {
  window.addEventListener(COLUMNS_EVENT, onChange)
  return () => window.removeEventListener(COLUMNS_EVENT, onChange)
}

export function useAdminColumns() {
  const columns = useSyncExternalStore(
    subscribeColumns,
    readColumns,
    () => DEFAULT_COLUMNS,
  )
  const setCollapsed = useCallback(
    (collapsed: boolean) => writeColumns({ collapsed }),
    [],
  )
  return { ...columns, setCollapsed }
}

const SPLIT_HANDLE_CLASS = verticalPanelResizeHandleClass('z-[45]')
const RAIL_HANDLE_CLASS = verticalPanelResizeHandleClass(
  'absolute inset-y-0 end-0 z-[45] w-[0.5px]',
)
const RAIL_TRANSITION_MS = 220

/**
 * The explorer rail: slides to width 0 in the Operations view so the section
 * column and the pane stay where they are, and collapses to icons.
 */
export function RailLayout({
  visible,
  sidebar,
  children,
}: {
  visible: boolean
  sidebar: ReactNode
  children: ReactNode
}) {
  const { rail, collapsed } = useAdminColumns()
  const openWidthPx = collapsed ? ADMIN_RAIL_COLLAPSED_WIDTH_PX : rail
  const [dragWidthPx, setDragWidthPx] = useState<number | null>(null)
  const [transitionsReady, setTransitionsReady] = useState(false)
  const dragWidthRef = useRef<number | null>(null)
  const displayedOpenWidthPx = dragWidthPx ?? openWidthPx
  const railWidthPx = visible ? displayedOpenWidthPx : 0
  const reduceMotion =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches

  useEffect(() => {
    const frame = window.requestAnimationFrame(() => setTransitionsReady(true))
    return () => window.cancelAnimationFrame(frame)
  }, [])

  const onResizePointerDown = useCallback(
    (event: ReactPointerEvent<HTMLButtonElement>) => {
      if (event.button !== 0 || collapsed) return
      event.preventDefault()
      const startX = event.clientX
      const startWidth = displayedOpenWidthPx
      setBodyResizeDragActive(true)

      const onMove = (moveEvent: PointerEvent) => {
        const next = clampAdminRailWidthPx(
          startWidth + horizontalResizeDeltaPx(startX, moveEvent.clientX),
        )
        dragWidthRef.current = next
        setDragWidthPx(next)
      }
      const onUp = () => {
        window.removeEventListener('pointermove', onMove)
        window.removeEventListener('pointerup', onUp)
        setBodyResizeDragActive(false)
        const next = dragWidthRef.current
        dragWidthRef.current = null
        setDragWidthPx(null)
        if (next != null) writeColumns({ rail: next })
      }

      window.addEventListener('pointermove', onMove)
      window.addEventListener('pointerup', onUp)
    },
    [collapsed, displayedOpenWidthPx],
  )

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-1">
      <div
        className={cn(
          'relative h-full min-h-0 shrink-0',
          !visible && 'pointer-events-none',
        )}
        style={{
          width: railWidthPx,
          transition:
            transitionsReady && dragWidthPx == null && !reduceMotion
              ? `width ${RAIL_TRANSITION_MS}ms cubic-bezier(0.2, 0, 0, 1)`
              : 'none',
        }}
        aria-hidden={!visible}
        inert={!visible ? true : undefined}
      >
        <div className="h-full min-h-0 overflow-hidden">
          <div
            className="h-full min-h-0 border-e border-border bg-background"
            style={{ width: displayedOpenWidthPx }}
          >
            {sidebar}
          </div>
        </div>
        {visible && !collapsed ? (
          <button
            type="button"
            className={cn(RAIL_HANDLE_CLASS, 'cursor-col-resize touch-none')}
            aria-label="Resize explorer"
            onPointerDown={onResizePointerDown}
          />
        ) : null}
      </div>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        {children}
      </div>
    </div>
  )
}

/**
 * Section column beside the open pane, with a draggable split sized in px
 * (`react-resizable-panels` takes percentages, so the group is measured).
 */
export function SplitLayout({
  sidebar,
  children,
}: {
  sidebar: ReactNode
  children: ReactNode
}) {
  const { nav } = useAdminColumns()
  const containerRef = useRef<HTMLDivElement>(null)
  const firstPanelRef = useRef<ImperativePanelHandle>(null)
  const prevContainerWidthRef = useRef(0)
  const resizingRef = useRef(false)
  const latestPxRef = useRef(nav)
  const [containerWidth, setContainerWidth] = useState(0)
  const [mountedPx, setMountedPx] = useState(nav)
  const bounds = {
    firstMinPx: ADMIN_NAV_MIN_WIDTH_PX,
    firstMaxPx: ADMIN_NAV_MAX_WIDTH_PX,
    secondMinPx: ADMIN_PANE_MIN_WIDTH_PX,
  }

  useLayoutEffect(() => {
    const el = containerRef.current
    if (!el) return
    const apply = (width: number) => {
      const next = Number.isFinite(width) && width > 0 ? Math.round(width) : 0
      if (next > 0) setContainerWidth((prev) => (prev === next ? prev : next))
    }
    const observer = new ResizeObserver((entries) =>
      apply(entries[0]?.contentRect.width ?? 0),
    )
    observer.observe(el)
    apply(el.getBoundingClientRect().width)
    return () => observer.disconnect()
  }, [])

  useEffect(() => {
    if (resizingRef.current) return
    latestPxRef.current = nav
    setMountedPx((prev) => (prev !== nav ? nav : prev))
  }, [nav])

  const layout = useMemo(
    () =>
      computeTwoPanelHorizontalLayout({
        containerWidth: effectivePanelGroupWidthPx(containerWidth),
        firstPx: mountedPx,
        ...bounds,
      }),
    // `bounds` is constant.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [containerWidth, mountedPx],
  )

  useLayoutEffect(() => {
    if (containerWidth <= 0 || resizingRef.current) return
    const prevWidth = prevContainerWidthRef.current
    prevContainerWidthRef.current = containerWidth
    if (prevWidth === containerWidth) return
    const nextPx = syncPanelGroupFirstPanePx(
      firstPanelRef.current,
      containerWidth,
      mountedPx,
      bounds,
    )
    if (nextPx !== mountedPx) setMountedPx(nextPx)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [containerWidth, mountedPx])

  const onLayout = useCallback(
    (sizes: number[]) => {
      if (!resizingRef.current) return
      const percent = sizes[0]
      if (typeof percent !== 'number' || !Number.isFinite(percent)) return
      const width = effectivePanelGroupWidthPx(containerWidth)
      latestPxRef.current = computeTwoPanelHorizontalLayout({
        containerWidth: width,
        firstPx: (percent / 100) * width,
        firstMinPx: ADMIN_NAV_MIN_WIDTH_PX,
        firstMaxPx: ADMIN_NAV_MAX_WIDTH_PX,
        secondMinPx: ADMIN_PANE_MIN_WIDTH_PX,
      }).firstPx
    },
    [containerWidth],
  )

  const onDragging = useCallback((dragging: boolean) => {
    if (dragging) {
      resizingRef.current = true
      return
    }
    if (!resizingRef.current) return
    resizingRef.current = false
    writeColumns({ nav: clampAdminNavWidthPx(latestPxRef.current) })
  }, [])

  return (
    <div
      ref={containerRef}
      className="flex h-full min-h-0 min-w-0 flex-1 flex-col"
    >
      <ResizablePanelGroup
        direction="horizontal"
        className="h-full min-h-0 min-w-0 flex-1"
        onLayout={onLayout}
      >
        <ResizablePanel
          ref={firstPanelRef}
          defaultSize={layout.firstPercent}
          minSize={layout.firstMinPercent}
          maxSize={layout.firstMaxPercent}
          className="min-w-0"
        >
          <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden border-e border-border bg-background">
            {sidebar}
          </div>
        </ResizablePanel>
        <ResizableHandle className={SPLIT_HANDLE_CLASS} onDragging={onDragging} />
        <ResizablePanel
          defaultSize={layout.secondPercent}
          minSize={layout.secondMinPercent}
          className="min-w-0"
        >
          <div className="@container/admin flex h-full min-h-0 min-w-0 flex-col overflow-hidden">
            {children}
          </div>
        </ResizablePanel>
      </ResizablePanelGroup>
    </div>
  )
}
