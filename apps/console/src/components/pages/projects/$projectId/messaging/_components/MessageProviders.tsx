import type { Models } from '@appwrite.io/console'
import { MessagingProviderIcon } from '@/components/global/shared/MessagingProviderIcon'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useT } from '@/lib/i18n/translate'
import { getMessageProviders } from '@/lib/messaging/message-preview'
import {
  MESSAGING_PROVIDER_SERVICES,
  isMessagingChannel,
} from '@/lib/usage/messaging-usage'
import { cn } from '@/lib/utils'

/**
 * The provider services a message went out through, such as APNs or FCM for a
 * push. Icons with the name on hover, or icons and names with `named`. Nothing
 * when the server doesn't say.
 */
export function MessageProviders({
  message,
  named = false,
  className,
}: {
  message: Models.Message
  named?: boolean
  className?: string
}) {
  const t = useT()
  const providers = getMessageProviders(message)
  if (providers.length === 0) return null
  const channel = isMessagingChannel(message.providerType)
    ? message.providerType
    : undefined

  return (
    <span
      role="group"
      aria-label={t('Providers')}
      className={cn('inline-flex min-w-0 items-center gap-1.5', className)}
    >
      {providers.map((provider) => {
        const name =
          MESSAGING_PROVIDER_SERVICES.find(
            (service) =>
              service.channel === channel && service.provider === provider,
          )?.name ?? provider
        const icon = (
          <MessagingProviderIcon
            serviceKey={provider}
            providerName={name}
            providerType={channel}
            className="h-3.5 w-3.5 shrink-0"
          />
        )
        return named ? (
          <span
            key={provider}
            className="inline-flex min-w-0 items-center gap-1"
          >
            <span aria-hidden className="inline-flex">
              {icon}
            </span>
            <span className="truncate">{name}</span>
          </span>
        ) : (
          <Tooltip key={provider}>
            <TooltipTrigger asChild>
              <span className="inline-flex">{icon}</span>
            </TooltipTrigger>
            <TooltipContent>{name}</TooltipContent>
          </Tooltip>
        )
      })}
    </span>
  )
}
