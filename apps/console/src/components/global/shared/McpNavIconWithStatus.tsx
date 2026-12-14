import { lazy, Suspense } from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { McpIcon } from './McpIcon'

const LazyMcpNavStatusDot = lazy(() =>
  import('./McpNavStatusDot').then((m) => ({ default: m.McpNavStatusDot })),
)

type McpNavIconWithStatusProps = {
  className?: string
  isActive?: boolean
}

function DisconnectedStatusDot() {
  const t = useT()
  return (
    <>
      <span
        className="absolute -end-0.5 -bottom-0.5 h-1.5 w-1.5 rounded-full bg-red-500 ring-2 ring-background"
        aria-hidden
      />
      <span className="sr-only">{t('Not connected')}</span>
    </>
  )
}

/** MCP nav mark with a green/red connection dot (console sidebar parity). */
export function McpNavIconWithStatus({
  className,
  isActive,
}: McpNavIconWithStatusProps) {
  const { account, isAuthenticated } = useAuth()
  const { features } = useConsoleProfile()

  // Without the consents API there is no status to show.
  if (!features.agents) {
    return (
      <McpIcon
        variant="nav"
        className={cn(isActive && 'opacity-100', className)}
      />
    )
  }

  return (
    <span className="relative inline-flex shrink-0">
      <McpIcon
        variant="nav"
        className={cn(isActive && 'opacity-100', className)}
      />
      {isAuthenticated && account ? (
        <Suspense fallback={<DisconnectedStatusDot />}>
          <LazyMcpNavStatusDot />
        </Suspense>
      ) : (
        <DisconnectedStatusDot />
      )}
    </span>
  )
}
