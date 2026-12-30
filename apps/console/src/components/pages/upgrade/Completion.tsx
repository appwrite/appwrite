import { Link } from '@tanstack/react-router'
import { Check } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { formatDate } from '@/components/pages/organizations/$orgId/billing/utils'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'

export type UpgradeCompletion = {
  organizationId: string
  organizationName: string
  planName: string
  /** Paid by the year. */
  annual: boolean
  /** When the annual term renews, if the estimate said. */
  renewsAt: string | null
  /** What the plan includes, from its pricing card. */
  features: readonly string[]
  /** The card billed, as "Visa •••• 4242". */
  card?: string
  /** A new organization, rather than a plan change. */
  created: boolean
}

/**
 * The checkout once the plan is live. The page stays here until the visitor
 * picks where to go: leaving at once showed the plan cards for a moment, the
 * organization's current plan having just changed under them.
 */
export function Completion({ completion }: { completion: UpgradeCompletion }) {
  const t = useT()
  const { organizationId, organizationName, planName, features, card } =
    completion

  return (
    <WizardLayout
      title={
        completion.created ? t('Organization created') : t('Upgrade complete')
      }
      fullscreen
      useSidebar={false}
      skipInitialFieldFocus
      maxWidth="max-w-[1080px]"
      fallbackPath={`/organizations/${organizationId}`}
    >
      <div className="py-10 sm:py-16">
        <div className="mx-auto max-w-md">
          <span className="flex size-10 items-center justify-center rounded-lg border border-border bg-card">
            <Check
              className="size-5 text-emerald-600 dark:text-emerald-400"
              aria-hidden
            />
          </span>
          <h2 className="mt-5 text-xl font-semibold break-words text-foreground">
            {t('{organization} is on {plan}')
              .replace('{organization}', organizationName)
              .replace('{plan}', planName)}
          </h2>
          <p className="mt-2 text-[13px] leading-6 text-muted-foreground">
            {completion.annual ? (
              <>
                {completion.renewsAt
                  ? t('Paid for the year, until {date}.').replace(
                      '{date}',
                      formatDate(completion.renewsAt),
                    )
                  : t('Paid for the year.')}{' '}
              </>
            ) : null}
            {card
              ? t('Billed to {card}. Invoices are in billing.').replace(
                  '{card}',
                  card,
                )
              : t('Invoices are in billing.')}
          </p>

          {features.length > 0 ? (
            <div className="mt-6 rounded-xl border border-border bg-card/50 p-5">
              <p className="text-[13px] font-medium text-foreground">
                {t('Now included')}
              </p>
              <ul className="mt-3 space-y-2.5">
                {features.map((feature) => (
                  <li
                    key={feature}
                    className="flex items-start gap-2.5 text-[13px] leading-5 text-muted-foreground"
                  >
                    <Check
                      className="mt-0.5 size-3.5 shrink-0 text-[var(--brand-cta)]"
                      aria-hidden
                    />
                    <span>{t(feature)}</span>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          <div className="mt-6 flex flex-col gap-2 sm:flex-row">
            <Button asChild className="h-9 flex-1 text-[13px]">
              <Link
                to="/organizations/$orgId"
                params={{ orgId: organizationId }}
                replace
                {...analyticsAttrs('upgrade-done-organization')}
              >
                {t('Go to organization')}
              </Link>
            </Button>
            <Button asChild variant="outline" className="h-9 flex-1 text-[13px]">
              <Link
                to="/organizations/$orgId/settings/billing"
                params={{ orgId: organizationId }}
                replace
                {...analyticsAttrs('upgrade-done-billing')}
              >
                {t('Go to billing')}
              </Link>
            </Button>
          </div>
        </div>
      </div>
    </WizardLayout>
  )
}
