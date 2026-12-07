import { useEffect, useState } from 'react'
import { X } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'

type UndoDeleteToastProps = {
  name: string
  durationMs: number
  onUndo: () => void
  onDeleteNow: () => void
}

/** A delete that has not gone out yet: Undo keeps it, closing sends it now. */
export function UndoDeleteToast({
  name,
  durationMs,
  onUndo,
  onDeleteNow,
}: UndoDeleteToastProps) {
  const t = useT()
  const [draining, setDraining] = useState(false)

  useEffect(() => {
    const frame = requestAnimationFrame(() => setDraining(true))
    return () => cancelAnimationFrame(frame)
  }, [])

  return (
    <div className="relative w-[356px] overflow-hidden rounded-lg border border-border bg-popover text-popover-foreground shadow-lg">
      <div className="flex items-center gap-3 py-3 ps-4 pe-2">
        <p className="min-w-0 flex-1 truncate text-[13px]">
          {t('Deleting')} <strong className="font-medium">{name}</strong>
        </p>
        <button
          type="button"
          onClick={onUndo}
          className="h-7 rounded-md px-2.5 text-[13px] font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          {t('Undo')}
        </button>
        <button
          type="button"
          onClick={onDeleteNow}
          aria-label={t('Delete now')}
          title={t('Delete now')}
          className="flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
      <div
        className="absolute bottom-0 start-0 h-0.5 bg-destructive ease-linear"
        style={{
          width: draining ? '0%' : '100%',
          transitionProperty: 'width',
          transitionDuration: `${durationMs}ms`,
        }}
      />
    </div>
  )
}
