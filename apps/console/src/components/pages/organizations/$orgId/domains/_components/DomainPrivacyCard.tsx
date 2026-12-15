import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { useT } from '@/lib/i18n/translate'
import {
  useDomainPrivacy,
  useUpdateDomainPrivacy,
} from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'

export function DomainPrivacyCard({ domainId }: { domainId: string }) {
  const t = useT()
  const { data, isError } = useDomainPrivacy(domainId)
  const update = useUpdateDomainPrivacy()
  const [selected, setSelected] = useState<boolean | null>(null)
  const enabled = selected ?? data?.enabled ?? false

  const handleUpdate = () => {
    update.mutate(
      { domainId, enabled },
      {
        onSuccess: ({ enabled }) => {
          setSelected(null)
          toast.success(
            enabled
              ? t('WHOIS privacy has been enabled')
              : t('WHOIS privacy has been disabled'),
          )
        },
        onError: (error) => {
          setSelected(null)
          toast.error(
            getErrorMessage(error) || t('Failed to update WHOIS privacy'),
          )
        },
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('WHOIS privacy')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            "Hide the registrant's contact details from public WHOIS lookups. Free, for domain extensions that support it.",
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 flex items-start justify-between gap-4">
        <div className="space-y-1">
          <Label
            htmlFor="whois-privacy-toggle"
            className="text-[13px] font-medium text-foreground"
          >
            {t('Enable WHOIS privacy')}
          </Label>
          {data ? (
            <p
              className={cn(
                'text-[12px] font-medium',
                enabled
                  ? 'text-green-600 dark:text-green-500'
                  : 'text-yellow-600 dark:text-yellow-500',
              )}
            >
              {enabled ? t('Enabled') : t('Disabled')}
            </p>
          ) : isError ? (
            <p className="text-[12px] text-muted-foreground">
              {t('Could not load this setting. Try again later.')}
            </p>
          ) : (
            <Skeleton className="h-4 w-14" />
          )}
        </div>
        <Switch
          id="whois-privacy-toggle"
          checked={enabled}
          onCheckedChange={setSelected}
          disabled={!data || update.isPending}
        />
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!data || update.isPending || data.enabled === enabled}
          onClick={handleUpdate}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}
