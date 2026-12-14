import { useT } from '@/lib/i18n/translate'
import { hasAccountMcpAgentConnected } from '@/lib/mcp-adoption'
import { useAccountConsents } from '@/lib/react-query/hooks/account-applications'
import { cn } from '@/lib/utils'

/**
 * Authenticated MCP connection indicator dot. Mounted lazily only when the
 * visitor is signed in so guest docs/marketing pages never load the Console SDK.
 */
export function McpNavStatusDot() {
  const t = useT()
  const { data: consents } = useAccountConsents({ enabled: true })
  const connected = hasAccountMcpAgentConnected(consents)
  const statusLabel = connected ? t('Connected') : t('Not connected')

  return (
    <>
      <span
        className={cn(
          'absolute -end-0.5 -bottom-0.5 h-1.5 w-1.5 rounded-full ring-2 ring-background',
          connected ? 'bg-green-500' : 'bg-red-500',
        )}
        aria-hidden
      />
      <span className="sr-only">{statusLabel}</span>
    </>
  )
}
