import { useEffect, useState } from 'react'
import { AlertCircle, Loader2, Play, Trash2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { SANDBOXES_PRODUCT_ICON } from '@/lib/sandboxes/product-icon'
import type { Sandbox } from '@/lib/appwrite/sandboxes'
import { useT } from '@/lib/i18n/translate'
import { formatDecimalBytes } from '@/lib/utils/byte-display-unit'

/** A transition this quick shows nothing beyond the status badge, so a warm start does not flash. */
const QUIET_DELAY = 800

/** After this long, say why it is taking a while and that the page can be left. */
const SLOW_AFTER = 5 * 1000

interface SandboxStateProps {
  sandbox: Sandbox
  canWrite: boolean
  isStarting: boolean
  onStart: () => void
  onDelete: () => void
}

/**
 * What the workspace shows in place of the terminal while the sandbox is not
 * ready: a transition with how long it has run, or what to do next.
 */
export function SandboxState({
  sandbox,
  canWrite,
  isStarting,
  onStart,
  onDelete,
}: SandboxStateProps) {
  const t = useT()

  if (sandbox.status === 'stopped') {
    return (
      <Centered>
        <span className="flex h-11 w-11 items-center justify-center rounded-xl bg-muted text-muted-foreground">
          <SANDBOXES_PRODUCT_ICON className="h-5 w-5" />
        </span>
        <h2 className="text-[15px] font-semibold text-foreground">
          {t('This sandbox is stopped')}
        </h2>
        <p className="max-w-sm text-[13px] text-muted-foreground">
          {t(
            'Its files are saved and its compute is freed. Start it to get the same workspace back. Processes that were running do not come back.',
          )}
        </p>
        {sandbox.storage > 0 && (
          <p className="text-[12px] text-muted-foreground">
            {t('Saved files')}: {formatDecimalBytes(sandbox.storage)}
          </p>
        )}
        <Button
          size="sm"
          className="mt-1 h-9 text-[13px]"
          disabled={!canWrite || isStarting}
          onClick={onStart}
        >
          <Play className="h-3.5 w-3.5 me-1.5" />
          {t('Start sandbox')}
        </Button>
      </Centered>
    )
  }

  if (sandbox.status === 'failed') {
    return (
      <Centered>
        <span className="flex h-11 w-11 items-center justify-center rounded-xl bg-destructive/10 text-destructive">
          <AlertCircle className="h-5 w-5" />
        </span>
        <h2 className="text-[15px] font-semibold text-foreground">
          {t('Sandbox failed to start')}
        </h2>
        <p className="max-w-sm text-[13px] text-muted-foreground">
          {t('Delete it and create a new one.')}
        </p>
        <Button
          variant="outline"
          size="sm"
          className="mt-1 h-9 text-[13px]"
          disabled={!canWrite}
          onClick={onDelete}
        >
          <Trash2 className="h-3.5 w-3.5 me-1.5" />
          {t('Delete sandbox')}
        </Button>
      </Centered>
    )
  }

  return <Transition key={sandbox.status} sandbox={sandbox} />
}

function Transition({ sandbox }: { sandbox: Sandbox }) {
  const t = useT()
  // Counted from when this page saw the transition begin.
  const [since] = useState(() => Date.now())
  const [now, setNow] = useState(since)

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])

  const elapsed = Math.max(0, now - since)
  if (elapsed < QUIET_DELAY) return null

  const copy: Record<string, { title: string; slow: string }> = {
    creating: {
      title: t('Creating sandbox'),
      slow: t('This takes longer when no warm sandbox is free.'),
    },
    starting: {
      title: t('Starting sandbox'),
      slow: t('Restoring saved files. Larger workspaces take longer.'),
    },
    stopping: {
      title: t('Saving files and stopping'),
      slow: t('Larger workspaces take longer to save.'),
    },
    deleting: {
      title: t('Deleting sandbox'),
      slow: t('Removing its files and processes.'),
    },
  }
  const { title, slow } = copy[sandbox.status] ?? copy.starting
  const seconds = Math.floor(elapsed / 1000)
  const clock = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`

  return (
    <Centered>
      <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
      <h2 className="flex items-center gap-2 text-[15px] font-semibold text-foreground">
        {title}
        <span className="font-mono text-[12px] font-normal text-muted-foreground">
          {clock}
        </span>
      </h2>
      {elapsed >= SLOW_AFTER && (
        <p className="max-w-sm text-[13px] text-muted-foreground">
          {slow} {t('You can leave this page, it keeps going.')}
        </p>
      )}
    </Centered>
  )
}

function Centered({ children }: { children: React.ReactNode }) {
  return (
    <div
      role="status"
      className="flex h-full flex-col items-center justify-center gap-3 px-6 py-16 text-center"
    >
      {children}
    </div>
  )
}
