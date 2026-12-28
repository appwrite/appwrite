import { useMemo, useState, type ReactNode } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { TeamAvatar } from '@/components/global/shared/Avatar'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { EnableSSOAddonDialog } from '@/components/global/shared/sso-addon/EnableSSOAddonDialog'
import { EnableBaaDialog } from '@/components/pages/organizations/$orgId/settings/_components/EnableBaaDialog'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { ProjectSelectorPlanBadge } from '@/components/pages/projects/$projectId/shared/ProjectSelectorPlanBadge'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  analyticsAttrs,
  type AnalyticsActionId,
} from '@/lib/analytics-actions'
import {
  ADDON_KEY_BAA,
  ADDON_KEY_SSO_ORG,
  findActiveOrPendingAddon,
  hasUpgradeablePlanWithAddon,
  isAddonScheduledForRemoval,
  planSupportsAddon,
} from '@/lib/billing/addons'
import { canShowOrgComplianceNav } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { navigateToUpgradeWizard } from '@/lib/open-upgrade-wizard'
import {
  useBillingPlans,
  useOrganizationAddonPrice,
  useOrganizationAddons,
  useOrganizationPlan,
  useOrganizationScopes,
} from '@/lib/react-query/hooks'
import { ssoAddonStatus } from '@/lib/sso-addon'
import { cn } from '@/lib/utils'
import type { Organization } from '@/lib/utils/mock-data'

/** Where an organization's self-serve add-on stands, for its panel. */
type AddonState =
  | 'loading'
  | 'active'
  | 'leaving'
  | 'pending'
  | 'scheduled'
  | 'available'
  | 'upgrade'
  | 'unavailable'

type OrganizationCardProps = {
  organization: Organization
  /** The organization the link named: outlined. */
  highlighted?: boolean
}

/**
 * One organization and its compliance add-ons: the BAA and single sign-on
 * into the Console, enabled here, and the SOC 2 report, sold by sales.
 */
export function OrganizationCard({
  organization,
  highlighted = false,
}: OrganizationCardProps) {
  const t = useT()
  const navigate = useNavigate()
  const organizationId = organization.$id
  const { features } = useConsoleProfile()
  const { plan, isFetched: planFetched } = useOrganizationPlan(organizationId)
  const { plans } = useBillingPlans()
  const { addons, isLoading: addonsLoading } =
    useOrganizationAddons(organizationId)
  const { addonPrice: baaPrice } = useOrganizationAddonPrice(
    planSupportsAddon(plan, ADDON_KEY_BAA) ? organizationId : null,
    ADDON_KEY_BAA,
  )
  const { addonPrice: ssoPrice } = useOrganizationAddonPrice(
    features.sso && planSupportsAddon(plan, ADDON_KEY_SSO_ORG)
      ? organizationId
      : null,
    ADDON_KEY_SSO_ORG,
  )
  const { access } = useOrganizationScopes(organizationId, undefined, {
    projectId: null,
  })
  const canManage = canShowOrgComplianceNav(access, features)
  const [showBaa, setShowBaa] = useState(false)
  const [showSso, setShowSso] = useState(false)

  const loading = !planFetched || addonsLoading

  const baaState = useMemo((): AddonState => {
    if (loading) return 'loading'
    const addon = findActiveOrPendingAddon(addons, ADDON_KEY_BAA)
    if (addon?.status === 'pending') return 'pending'
    if (addon?.status === 'active') {
      return isAddonScheduledForRemoval(addon) ? 'leaving' : 'active'
    }
    if (planSupportsAddon(plan, ADDON_KEY_BAA)) return 'available'
    return hasUpgradeablePlanWithAddon(plan, plans, ADDON_KEY_BAA)
      ? 'upgrade'
      : 'unavailable'
  }, [loading, addons, plan, plans])

  const ssoState = useMemo((): AddonState => {
    if (loading) return 'loading'
    const status = ssoAddonStatus(plan, addons, ADDON_KEY_SSO_ORG)
    if (status === 'active') {
      return isAddonScheduledForRemoval(
        findActiveOrPendingAddon(addons, ADDON_KEY_SSO_ORG),
      )
        ? 'leaving'
        : 'active'
    }
    if (status !== 'unavailable') return status
    return hasUpgradeablePlanWithAddon(plan, plans, ADDON_KEY_SSO_ORG)
      ? 'upgrade'
      : 'unavailable'
  }, [loading, addons, plan, plans])

  const ownerOnly = t('Only organization owners can manage compliance.')

  const ownerGated = (button: ReactNode) =>
    canManage ? (
      button
    ) : (
      <Tooltip>
        <TooltipTrigger asChild>
          <span tabIndex={0} className="inline-flex">
            {button}
          </span>
        </TooltipTrigger>
        <TooltipContent>{ownerOnly}</TooltipContent>
      </Tooltip>
    )

  const settingsLink = (
    to:
      | '/organizations/$orgId/settings/compliance'
      | '/organizations/$orgId/settings/sso',
    label: string,
    action: AnalyticsActionId,
  ) =>
    canManage ? (
      <Button variant="outline" size="sm" className="h-8 text-[13px]" asChild>
        <Link to={to} params={{ orgId: organizationId }} {...analyticsAttrs(action)}>
          {label}
        </Link>
      </Button>
    ) : null

  const upgradeButton = ownerGated(
    <Button
      variant="outline"
      size="sm"
      className="h-8 text-[13px]"
      disabled={!canManage}
      onClick={() => navigateToUpgradeWizard(navigate, organizationId)}
      {...analyticsAttrs('compliance-upgrade')}
    >
      {t('Upgrade plan')}
    </Button>,
  )

  /** What every self-serve add-on panel says in each state. */
  const panelFor = (
    state: AddonState,
    options: {
      price: string
      enable: ReactNode
      manage: (label: string) => ReactNode
      unavailableNote: string
    },
  ): Pick<AddonPanelProps, 'badge' | 'note' | 'action'> => {
    switch (state) {
      case 'loading':
        return { badge: null, note: null, action: null }
      case 'active':
        return {
          badge: <StatusBadge variant="success">{t('Active')}</StatusBadge>,
          note: t('{price}/month').replace('{price}', options.price),
          action: options.manage(t('Manage')),
        }
      case 'leaving':
        return {
          badge: (
            <StatusBadge variant="warning">
              {t('Scheduled for removal')}
            </StatusBadge>
          ),
          note: t('Ends with this billing cycle'),
          action: options.manage(t('Manage')),
        }
      case 'pending':
        return {
          badge: (
            <StatusBadge variant="warning">{t('Payment pending')}</StatusBadge>
          ),
          note: t('Waiting for payment confirmation'),
          action: options.manage(t('Review payment')),
        }
      case 'scheduled':
        return {
          badge: (
            <StatusBadge variant="info">{t('Starts next cycle')}</StatusBadge>
          ),
          note: t('Ready when your next billing cycle starts'),
          action: options.manage(t('Manage')),
        }
      case 'available':
        return {
          badge: <StatusBadge variant="info">{t('Not enabled')}</StatusBadge>,
          // The price is shown in the enable dialog, as in org settings
          note: t('Paid add-on'),
          action: options.enable,
        }
      case 'upgrade':
        return {
          badge: (
            <StatusBadge variant="info">{t('Not on this plan')}</StatusBadge>
          ),
          note: t('Requires a plan upgrade'),
          action: upgradeButton,
        }
      case 'unavailable':
        return {
          badge: <StatusBadge variant="info">{t('Unavailable')}</StatusBadge>,
          note: options.unavailableNote,
          action: null,
        }
    }
  }

  const priceLabel = (
    price: { monthlyPrice: number; currency: string } | null,
  ) => (price ? formatCurrency(price.monthlyPrice, price.currency) : '-')

  const baa = panelFor(baaState, {
    price: priceLabel(baaPrice),
    unavailableNote: t('Contact sales to add a BAA'),
    manage: (label) =>
      settingsLink(
        '/organizations/$orgId/settings/compliance',
        label,
        'compliance-manage-baa',
      ),
    enable: ownerGated(
      <Button
        size="sm"
        className="h-8 text-[13px]"
        disabled={!canManage}
        onClick={() => setShowBaa(true)}
        {...analyticsAttrs('compliance-enable-baa')}
      >
        {t('Enable BAA')}
      </Button>,
    ),
  })

  const sso = panelFor(ssoState, {
    price: priceLabel(ssoPrice),
    unavailableNote: t('Contact sales to add single sign-on'),
    manage: (label) =>
      settingsLink(
        '/organizations/$orgId/settings/sso',
        label,
        'compliance-manage-sso',
      ),
    enable: ownerGated(
      <Button
        size="sm"
        className="h-8 text-[13px]"
        disabled={!canManage}
        onClick={() => setShowSso(true)}
        {...analyticsAttrs('compliance-enable-sso')}
      >
        {t('Enable SSO')}
      </Button>,
    ),
  })

  return (
    <li
      className={cn(
        'overflow-hidden rounded-xl border bg-card/50',
        highlighted ? 'border-foreground/25' : 'border-border',
      )}
    >
      <div className="flex min-w-0 items-center gap-3 px-5 py-4">
        <TeamAvatar teamId={organizationId} name={organization.name} size="sm" />
        <div className="min-w-0">
          <div className="flex min-w-0 items-center gap-2">
            <Link
              to="/organizations/$orgId"
              params={{ orgId: organizationId }}
              className="truncate text-[14px] font-medium text-foreground underline-offset-2 hover:underline"
            >
              {organization.name}
            </Link>
            <ProjectSelectorPlanBadge
              plan={organization.plan}
              billingStress={false}
              upcomingDowngrade={!!organization.billingPlanDowngrade}
            />
          </div>
          <p className="mt-0.5 truncate font-mono text-[12px] text-muted-foreground">
            {organizationId}
          </p>
        </div>
      </div>

      <div
        className={cn(
          'grid grid-cols-1 divide-y divide-border border-t border-border bg-background/40 md:divide-x md:divide-y-0 rtl:divide-x-reverse',
          features.sso ? 'md:grid-cols-3' : 'md:grid-cols-2',
        )}
      >
        <AddonPanel title={t('HIPAA BAA')} {...baa} />
        {features.sso ? (
          <AddonPanel title={t('Single sign-on')} {...sso} />
        ) : null}
        <AddonPanel
          title={t('SOC 2 Type II')}
          badge={<StatusBadge variant="info">{t('Paid add-on')}</StatusBadge>}
          note={t('Priced and enabled by sales')}
          action={
            <Button
              variant="outline"
              size="sm"
              className="h-8 text-[13px]"
              asChild
            >
              <ContactSalesLink source="compliance" orgId={organizationId}>
                {t('Request add-on')}
              </ContactSalesLink>
            </Button>
          }
        />
      </div>

      <EnableBaaDialog
        open={showBaa}
        onOpenChange={setShowBaa}
        organizationId={organizationId}
      />
      {features.sso ? (
        <EnableSSOAddonDialog
          open={showSso}
          onOpenChange={setShowSso}
          target={{ scope: 'organization', organizationId }}
        />
      ) : null}
    </li>
  )
}

type AddonPanelProps = {
  title: string
  badge: ReactNode
  note: string | null
  action: ReactNode
}

function AddonPanel({ title, badge, note, action }: AddonPanelProps) {
  return (
    <section
      aria-label={title}
      className="flex min-w-0 flex-col gap-3 px-5 py-4"
    >
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[13px] font-medium text-foreground">{title}</h3>
        {badge}
      </div>
      <p className="min-h-[18px] text-[12px] tabular-nums text-muted-foreground">
        {note}
      </p>
      <div className="mt-auto flex min-h-8 items-center">{action}</div>
    </section>
  )
}

function StatusBadge({
  variant,
  children,
}: {
  variant: 'success' | 'warning' | 'info'
  children: ReactNode
}) {
  return (
    <Badge variant={variant} className="shrink-0 text-[10px]">
      {children}
    </Badge>
  )
}
