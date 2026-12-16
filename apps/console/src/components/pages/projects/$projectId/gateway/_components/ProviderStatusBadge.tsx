import { Badge } from '@/components/ui/badge'
import type { AIDataPolicy } from '@/lib/appwrite/ai'
import type { GatewayProvider } from '@/lib/appwrite/gateway'
import { getAIDataPolicyViolation } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { isAppwriteProvider } from './use-gateway-access'

interface ProviderStatusBadgeProps {
  provider: Pick<
    GatewayProvider,
    '$id' | 'enabled' | 'retention' | 'training' | 'region'
  >
  /**
   * The project's AI data policy. With it, an enabled provider whose declared
   * terms the policy refuses reads as blocked.
   */
  policy?: Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>
  className?: string
}

/** Whether a provider can be called: built in, enabled, disabled or blocked. */
export function ProviderStatusBadge({
  provider,
  policy,
  className,
}: ProviderStatusBadgeProps) {
  const t = useT()
  const badgeClassName = cn('text-[10px] shrink-0', className)

  // `appwrite` has no terms of its own: each of its models declares them.
  if (isAppwriteProvider(provider.$id)) {
    return (
      <Badge variant="info" className={badgeClassName}>
        {t('Built in')}
      </Badge>
    )
  }

  if (!provider.enabled) {
    return (
      <Badge variant="outline" className={badgeClassName}>
        {t('Disabled')}
      </Badge>
    )
  }

  if (policy && getAIDataPolicyViolation(policy, provider) !== null) {
    return (
      <Badge variant="warning" className={badgeClassName}>
        {t('Blocked by data policy')}
      </Badge>
    )
  }

  return (
    <Badge variant="success" className={badgeClassName}>
      {t('Enabled')}
    </Badge>
  )
}
