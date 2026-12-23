import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import type { DnssecDomain, DomainDnssec } from '@/lib/domains/dnssec'
import { useT } from '@/lib/i18n/translate'
import { useUpdateDomainDnssec } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DnssecChain } from './DnssecChain'

const OFF = {
  label: 'Disabled',
  description: 'Turning it on takes a few hours. Your domain keeps working.',
  className: 'text-yellow-600 dark:text-yellow-500',
}

const STATUSES: Record<DomainDnssec, typeof OFF> = {
  enabling: {
    label: 'Turning on',
    description:
      'Signing your DNS records. This takes a few hours. Your domain keeps working.',
    className: 'text-blue-600 dark:text-blue-400',
  },
  submitted: {
    label: 'Turning on',
    description:
      'Publishing the key at the domain registry. Your domain keeps working.',
    className: 'text-blue-600 dark:text-blue-400',
  },
  active: {
    label: 'Enabled',
    description:
      'Turn it off before you delete this domain, transfer it out or change its nameservers. Turning it off takes at least a day.',
    className: 'text-green-600 dark:text-green-500',
  },
  disabling: {
    label: 'Turning off',
    description:
      "This can take a day or more. Until it is off, you can't delete this domain, transfer it out or change its nameservers.",
    className: 'text-blue-600 dark:text-blue-400',
  },
}

export function DomainDnssecCard({ domain }: { domain: DnssecDomain }) {
  const t = useT()
  const update = useUpdateDomainDnssec()
  const [selected, setSelected] = useState<boolean | null>(null)
  const current = !!domain.dnssec && domain.dnssec !== 'disabling'
  const enabled = selected ?? current
  const status = domain.dnssec ? STATUSES[domain.dnssec] : OFF
  // A domain that has it on can always turn it off
  const available =
    !!domain.dnssec || domain.nameservers?.toLowerCase() === 'appwrite'

  const handleUpdate = () => {
    update.mutate(
      { domainId: domain.$id, enabled },
      {
        onSuccess: () => {
          setSelected(null)
          toast.success(
            enabled ? t('DNSSEC is turning on') : t('DNSSEC is turning off'),
          )
        },
        onError: (error) => {
          setSelected(null)
          toast.error(getErrorMessage(error) || t('Failed to update DNSSEC'))
        },
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">DNSSEC</h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            "Sign this domain's DNS records, so that forged DNS answers can be detected and rejected.",
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <DnssecChain domain={domain.domain} status={domain.dnssec ?? null} />
      <div className="border-t border-border" />
      <div className="px-6 py-4 flex items-start justify-between gap-4">
        <div className="space-y-1">
          <Label
            htmlFor="dnssec-toggle"
            className="text-[13px] font-medium text-foreground"
          >
            {t('Enable DNSSEC')}
          </Label>
          <p className={cn('text-[12px] font-medium', status.className)}>
            {t(status.label)}
          </p>
          <p className="text-[12px] text-muted-foreground">
            {available
              ? t(status.description)
              : t('Available when this domain uses Appwrite nameservers.')}
          </p>
        </div>
        <Switch
          id="dnssec-toggle"
          checked={enabled}
          onCheckedChange={setSelected}
          disabled={!available || update.isPending}
        />
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!available || update.isPending || enabled === current}
          onClick={handleUpdate}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}
