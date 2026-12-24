import type { ReactNode } from 'react'
import { AlertCircle, ArrowLeftRight } from 'lucide-react'
import { toast } from 'sonner'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import type {
  DelegationState,
  DnsProviderChoice,
} from '@/lib/domains/delegation'
import { DOMAIN_TRANSFER_IN_PROGRESS_DESCRIPTION } from '@/lib/domains/transfer-status'
import { useT } from '@/lib/i18n/translate'
import { useUpdateDomainDelegation } from '@/lib/react-query/hooks/domains'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'

type Action = { label: string; provider: DnsProviderChoice }

const KEEP: Action = { label: 'Keep current provider', provider: 'external' }
const MOVE: Action = { label: 'Move DNS to Appwrite', provider: 'appwrite' }

const BANNERS: Record<
  DelegationState,
  { title: string; description: string; warning?: boolean; actions?: Action[] }
> = {
  transferring: {
    title: 'Domain transfer in progress',
    description: DOMAIN_TRANSFER_IN_PROGRESS_DESCRIPTION,
  },
  copying: {
    title: 'Domain transfer in progress',
    description:
      'Copying your DNS records from your current provider, which keeps serving DNS until the transfer completes.',
  },
  scheduled: {
    title: 'Domain transfer in progress',
    description:
      'Usually takes up to 5 days. When it completes, nameservers switch to Appwrite.',
    actions: [KEEP],
  },
  review: {
    title: 'Review your DNS before the switch',
    description:
      'Some records point to services your current provider hosts and stop working after the switch. We switch once you confirm.',
    warning: true,
    actions: [KEEP, { label: 'Confirm records', provider: 'appwrite' }],
  },
  unconfirmed: {
    title: 'Confirm your DNS records',
    description:
      'Check that your records are complete. DNS switches to Appwrite when the transfer completes, once you confirm.',
    warning: true,
    actions: [KEEP, { label: 'Confirm records', provider: 'appwrite' }],
  },
  empty: {
    title: "We couldn't copy your DNS records",
    description:
      "Your current nameservers didn't answer. Import a zone file or create your records. DNS won't switch to Appwrite until you add and confirm them.",
    warning: true,
    actions: [KEEP],
  },
  external: {
    title: 'Domain transfer in progress',
    description:
      'Usually takes up to 5 days. DNS stays with your current provider.',
    actions: [MOVE],
  },
  held: {
    title: 'Transfer complete. DNS switch on hold.',
    description:
      'Your current provider still serves DNS, so nothing is down. Check your records, then switch. If DNSSEC is on, the switch also waits until it is off.',
    warning: true,
    actions: [KEEP, { label: 'Switch to Appwrite', provider: 'appwrite' }],
  },
  heldEmpty: {
    title: 'Transfer complete. DNS switch on hold until you add your records.',
    description:
      "We couldn't copy your records, and switching without them would take your website and email offline. Your nameservers haven't changed.",
    warning: true,
    actions: [KEEP],
  },
  switching: {
    title: 'Switching DNS to Appwrite',
    description:
      'This usually takes less than a minute. If DNSSEC was on, it can take a day or two, and your current provider serves DNS until then.',
  },
  switchFailed: {
    title: 'Transfer complete. DNS switch failed.',
    description:
      "The nameservers couldn't be changed and are still the ones you had before.",
    warning: true,
    actions: [KEEP, { label: 'Try again', provider: 'appwrite' }],
  },
  switchedReview: {
    title: 'DNS is served by Appwrite. Some records need updating.',
    description:
      'They point to services your previous DNS provider hosts and may no longer work.',
    warning: true,
  },
  kept: {
    title: 'DNS is hosted at your current provider',
    description:
      'Your website and email keep working as they are. Records are managed at your current provider.',
    actions: [MOVE],
  },
  transferFailed: {
    title: 'Domain transfer failed',
    description:
      'Nothing changed. Your domain, website and email are still with your current registrar.',
    warning: true,
  },
}

/** Tells the owner where a transfer's DNS stands, and lets them settle who serves it. */
export function DelegationBanner({
  domainId,
  state,
  reason,
  extra,
}: {
  domainId: string
  state: DelegationState
  /** What the registrar says about the transfer. */
  reason?: string
  extra?: ReactNode
}) {
  const t = useT()
  const update = useUpdateDomainDelegation(domainId)
  const { title, description, warning, actions = [] } = BANNERS[state]
  const Icon = warning ? AlertCircle : ArrowLeftRight

  return (
    <div
      className={cn(
        'border-b border-border',
        warning ? 'bg-amber-500/5' : 'bg-blue-500/5',
      )}
    >
      <div className="mx-auto w-full max-w-7xl px-4 py-3 sm:px-6">
        <Alert
          variant="default"
          className={cn(
            'bg-transparent',
            warning ? 'border-amber-500/30' : 'border-blue-500/30',
          )}
        >
          <Icon
            className={cn(
              'h-4 w-4 shrink-0',
              warning ? 'text-amber-500' : 'text-blue-500',
            )}
          />
          <div className="flex flex-1 flex-col items-start gap-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
            <div className="min-w-0 flex-1">
              <AlertTitle
                className={cn(
                  'text-[13px] font-medium',
                  warning
                    ? 'text-amber-600 dark:text-amber-400'
                    : 'text-blue-600 dark:text-blue-400',
                )}
              >
                {t(title)}
              </AlertTitle>
              <AlertDescription
                className={cn(
                  'text-[12px]',
                  warning
                    ? 'text-amber-600/80 dark:text-amber-400/80'
                    : 'text-blue-600/80 dark:text-blue-400/80',
                )}
              >
                <span>{t(description)}</span>
                {reason ? <span className="block">{reason}</span> : null}
              </AlertDescription>
            </div>
            <div className="flex shrink-0 flex-wrap gap-2">
              {actions.map((action, index) => (
                <Button
                  key={action.label}
                  size="sm"
                  className="h-8 px-3 text-[12px]"
                  variant={
                    index === actions.length - 1 &&
                    action.provider === 'appwrite'
                      ? 'default'
                      : 'outline'
                  }
                  disabled={update.isPending}
                  onClick={() =>
                    update.mutate(action.provider, {
                      onSuccess: () =>
                        toast.success(
                          action.provider === 'external'
                            ? t('DNS stays with your current provider')
                            : t('DNS will be served by Appwrite'),
                        ),
                      onError: (error) => toast.error(getErrorMessage(error)),
                    })
                  }
                >
                  {t(action.label)}
                </Button>
              ))}
              {extra}
            </div>
          </div>
        </Alert>
      </div>
    </div>
  )
}
