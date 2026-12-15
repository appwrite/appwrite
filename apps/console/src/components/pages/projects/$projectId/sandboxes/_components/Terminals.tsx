import { useState } from 'react'
import { Plus, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { Terminal } from './Terminal'

/** The agent keeps a few processes per sandbox: leave room for the user's own. */
const TERMINALS_MAX = 4

interface TerminalsProps {
  projectId: string
  sandboxId: string
}

/**
 * Terminal sessions side by side in tabs. Every session stays mounted, so
 * switching tabs keeps its shell and scrollback; closing a tab ends its shell.
 */
export function Terminals({ projectId, sandboxId }: TerminalsProps) {
  const t = useT()
  const [sessions, setSessions] = useState<number[]>([1])
  const [active, setActive] = useState(1)

  const add = () => {
    const next = Math.max(...sessions) + 1
    setSessions([...sessions, next])
    setActive(next)
  }

  const close = (session: number) => {
    const rest = sessions.filter((value) => value !== session)
    setSessions(rest)
    if (active === session) setActive(rest[rest.length - 1])
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div
        role="tablist"
        aria-label={t('Terminal sessions')}
        className="flex shrink-0 items-center gap-1 border-b border-border px-2 py-1.5"
      >
        {sessions.map((session) => (
          <div
            key={session}
            className={`group flex h-7 items-center rounded-md text-[12px] ${active === session ? 'bg-muted text-foreground' : 'text-muted-foreground hover:text-foreground'}`}
          >
            <button
              type="button"
              role="tab"
              aria-selected={active === session}
              className="h-full ps-2.5 pe-2"
              onClick={() => setActive(session)}
            >
              {t('Terminal')} {session}
            </button>
            {sessions.length > 1 && (
              <button
                type="button"
                aria-label={t('Close terminal')}
                className="me-1 rounded p-0.5 text-muted-foreground hover:text-foreground"
                onClick={() => close(session)}
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>
        ))}
        <Button
          variant="ghost"
          size="sm"
          className="h-7 w-7 p-0 text-muted-foreground"
          aria-label={t('New terminal')}
          title={
            sessions.length >= TERMINALS_MAX
              ? t('Close a terminal to open another.')
              : undefined
          }
          disabled={sessions.length >= TERMINALS_MAX}
          onClick={add}
        >
          <Plus className="h-3.5 w-3.5" />
        </Button>
      </div>
      <div className="relative min-h-0 flex-1">
        {sessions.map((session) => (
          // Hidden terminals keep their size, so switching back shows them
          // as they were instead of refitting and reflowing the shell.
          <div
            key={session}
            role="tabpanel"
            aria-hidden={active !== session}
            inert={active !== session}
            className={`absolute inset-0 ${active === session ? '' : 'invisible'}`}
          >
            <Terminal
              projectId={projectId}
              sandboxId={sandboxId}
              active={active === session}
            />
          </div>
        ))}
      </div>
    </div>
  )
}
