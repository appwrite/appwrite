import { useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import type { Models } from '@appwrite.io/console'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  ADDON_KEY_DOMAIN_PROTECTION,
  findActiveOrPendingAddon,
  hasUpgradeablePlanWithAddon,
  isAddonScheduledForRemoval,
  planSupportsAddon,
} from '@/lib/billing/addons'
import {
  confirmAddonPayment,
  refreshAddonQueries,
} from '@/lib/billing/enable-addon'
import type { DnssecDomain } from '@/lib/domains/dnssec'
import {
  createDomainProtection,
  deleteDomainAddon,
} from '@/lib/domains/protection'
import { useT } from '@/lib/i18n/translate'
import { navigateToUpgradeWizard } from '@/lib/open-upgrade-wizard'
import {
  domainAddonsQueryOptions,
  domainProtectionPriceQueryOptions,
  useBillingPlans,
  useOrganizationPlan,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DomainDnssecCard } from './DomainDnssecCard'
import { DomainProtectionDialog } from './DomainProtectionDialog'

/** Appwrite's own organization turns DNSSEC on without the add-on. */
const OFFICIAL_ORGANIZATION = 'appwriteOfficials'

type DomainProtectionCardProps = {
  domain: DnssecDomain
  organizationId: string
}

/**
 * The Domain Protection add-on of a domain, and what it unlocks. The add-on is
 * offered where a plan sells it, so an API that doesn't sell it yet shows
 * nothing here.
 */
export function DomainProtectionCard({
  domain,
  organizationId,
}: DomainProtectionCardProps) {
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { plan } = useOrganizationPlan(organizationId)
  const { plans } = useBillingPlans()
  const { data } = useQuery(domainAddonsQueryOptions(domain.$id))
  const [dialog, setDialog] = useState<'enable' | 'cancel' | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const addon = findActiveOrPendingAddon(
    data?.addons,
    ADDON_KEY_DOMAIN_PROTECTION,
  )
  const active = addon?.status === 'active'
  const pending = addon?.status === 'pending'
  const ending = isAddonScheduledForRemoval(addon)
  const sold = planSupportsAddon(plan, ADDON_KEY_DOMAIN_PROTECTION)
  const upgradeable =
    !sold &&
    hasUpgradeablePlanWithAddon(plan, plans, ADDON_KEY_DOMAIN_PROTECTION)
  const delegated = domain.nameservers?.toLowerCase() === 'appwrite'
  const shown = !!data && (!!addon || sold || upgradeable)
  const { data: price } = useQuery(
    domainProtectionPriceQueryOptions(
      shown && !upgradeable ? domain.$id : null,
    ),
  )
  const yearly = price
    ? t('{price}/year').replace(
        '{price}',
        formatCurrency(price.yearlyPrice, price.currency),
      )
    : null

  const run = async (action: () => Promise<unknown>, message: string) => {
    setSubmitting(true)
    try {
      const result = await action()
      // The bank can take a while: the card keeps saying so
      if ((result as Models.Addon | null)?.status === 'pending') {
        toast.info(t('Payment pending'))
      } else {
        toast.success(message)
      }
    } catch (error) {
      toast.error(getErrorMessage(error))
    } finally {
      await refreshAddonQueries(
        queryClient,
        { scope: 'domain', domainId: domain.$id },
        ADDON_KEY_DOMAIN_PROTECTION,
        organizationId,
      )
      setSubmitting(false)
    }
  }

  const badge = pending ? (
    <Badge variant="warning" className="text-[10px] shrink-0">
      {t('Payment pending')}
    </Badge>
  ) : ending ? (
    <Badge variant="warning" className="text-[10px] shrink-0">
      {t('Scheduled for removal')}
    </Badge>
  ) : active ? (
    <Badge variant="success" className="text-[10px] shrink-0">
      {t('Active')}
    </Badge>
  ) : null

  const note = pending
    ? t(
        "A payment is awaiting confirmation. If you've completed authentication, click refresh to check the payment status.",
      )
    : ending
      ? t(
          'It stays on until this domain renews. DNSSEC then turns off in steps that keep your domain working.',
        )
      : active
        ? t('Renews every year with this domain.')
        : upgradeable
          ? t(
              'This add-on is not available on your current plan. Upgrade your plan to enable it.',
            )
          : delegated
            ? t(
                'Charged now until this domain expires, then every year with it.',
              )
            : t('Available when this domain uses Appwrite nameservers.')

  const actions = pending ? (
    <>
      <Button
        size="sm"
        className="h-9 text-[13px]"
        disabled={submitting}
        onClick={() =>
          void run(
            () =>
              confirmAddonPayment(
                { scope: 'domain', domainId: domain.$id },
                addon.$id,
              ),
            t('Domain Protection has been enabled'),
          )
        }
      >
        {t('Refresh')}
      </Button>
      <Button
        variant="outline"
        size="sm"
        className="h-9 text-[13px]"
        disabled={submitting}
        onClick={() =>
          void run(
            () => deleteDomainAddon(domain.$id, addon.$id),
            t('The payment was cancelled'),
          )
        }
      >
        {t('Cancel payment')}
      </Button>
    </>
  ) : ending ? (
    <Button
      size="sm"
      className="h-9 text-[13px]"
      disabled={submitting}
      onClick={() =>
        void run(
          () => createDomainProtection(domain.$id),
          t('Domain Protection stays on'),
        )
      }
    >
      {t('Keep add-on')}
    </Button>
  ) : active ? (
    <Button
      variant="outline"
      size="sm"
      className="h-9 text-[13px]"
      onClick={() => setDialog('cancel')}
    >
      {t('Cancel add-on')}
    </Button>
  ) : upgradeable ? (
    <Button
      size="sm"
      className="h-9 text-[13px]"
      onClick={() => navigateToUpgradeWizard(navigate, organizationId)}
    >
      {t('Upgrade plan')}
    </Button>
  ) : (
    <Button
      size="sm"
      className="h-9 text-[13px]"
      disabled={!delegated}
      onClick={() => setDialog('enable')}
    >
      {t('Enable add-on')}
    </Button>
  )

  return (
    <>
      {shown && (
        <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
          <div className="px-6 py-4">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-[15px] font-semibold text-foreground">
                {t('Domain Protection')}
              </h3>
              {badge}
            </div>
            <p className="text-[13px] text-muted-foreground mt-2">
              {t(
                'Protect visitors from being sent to a fake copy of your site. Includes DNSSEC, which signs your DNS records.',
              )}
            </p>
          </div>
          <div className="border-t border-border" />
          <div className="px-6 py-4 space-y-1">
            {yearly && !pending && !ending ? (
              <p className="text-[13px] font-medium text-foreground">
                {yearly}
              </p>
            ) : null}
            <p className="text-[12px] text-muted-foreground">{note}</p>
          </div>
          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-wrap items-center gap-3">
            {actions}
          </div>
        </div>
      )}

      {(active ||
        !!domain.dnssec ||
        organizationId === OFFICIAL_ORGANIZATION) && (
        <DomainDnssecCard domain={domain} />
      )}

      <DomainProtectionDialog
        key={dialog === 'cancel' ? 'cancel' : 'enable'}
        open={dialog !== null}
        onOpenChange={(open) => !open && setDialog(null)}
        domainId={domain.$id}
        organizationId={organizationId}
        addonId={dialog === 'cancel' ? addon?.$id : undefined}
      />
    </>
  )
}
