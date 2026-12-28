import { useMemo, type ReactNode } from 'react'
import { useSearch } from '@tanstack/react-router'
import type { LucideIcon } from 'lucide-react'
import {
  ArrowRight,
  BookOpen,
  Check,
  Download,
  FileText,
  Lock,
  Scale,
  ShieldCheck,
} from '@/lib/icons'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { StandaloneCommandCenterScope } from '@/components/global/providers/StandaloneCommandCenterScope'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { EnterpriseBadge } from '@/components/global/shared/EnterpriseBadge'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { getDpaDownloadUrl } from '@/lib/legal/dpa'
import { useOrganizations } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { OrganizationCard } from './_components/OrganizationCard'

const PRIVACY_EMAIL =
  import.meta.env.VITE_PRIVACY_EMAIL || 'privacy@appwrite.io' // pragma: allowlist secret

const FRAMEWORKS = ['HIPAA', 'SOC 2 Type II', 'GDPR', 'CCPA'] as const

type Resource = {
  id: string
  icon: LucideIcon
  title: string
  description: string
  action: string
  href: string
}

const RESOURCES: Resource[] = [
  {
    id: 'hipaa',
    icon: BookOpen,
    title: 'HIPAA on Appwrite',
    description:
      'Shared responsibilities and how to set up projects that store PHI.',
    action: 'Read the guide',
    href: '/docs/advanced/security/hipaa',
  },
  {
    id: 'soc2',
    icon: ShieldCheck,
    title: 'SOC 2 Type II',
    description:
      'What the audit covers and how to add the report to an organization.',
    action: 'Read the guide',
    href: '/docs/advanced/security/soc2',
  },
  {
    id: 'gdpr',
    icon: Scale,
    title: 'GDPR',
    description:
      'How Appwrite processes personal data of EU residents on your behalf.',
    action: 'Read the guide',
    href: '/docs/advanced/security/gdpr',
  },
  {
    id: 'encryption',
    icon: Lock,
    title: 'Encryption',
    description: 'How data is encrypted in transit and at rest.',
    action: 'Read the guide',
    href: '/docs/advanced/security/encryption',
  },
]

/**
 * Compliance across every organization the account belongs to: enable a BAA
 * or request the SOC 2 report for any of them, and find the agreements and
 * guides a security review asks for. Linked from outreach, where the
 * organization is not known.
 */
export function View() {
  const t = useT()
  const { orgId } = useSearch({ from: '/_public/compliance' })
  const { organizations } = useOrganizations()

  const ordered = useMemo(() => {
    if (!orgId) return organizations
    return [
      ...organizations.filter((organization) => organization.$id === orgId),
      ...organizations.filter((organization) => organization.$id !== orgId),
    ]
  }, [organizations, orgId])

  const salesOrgId = ordered[0]?.$id

  return (
    <StandaloneCommandCenterScope context="account">
      <ConsoleLayout showFooter containerClassName="account-layout-container">
        <div className="min-w-0 flex-1">
          <div className="mx-auto w-full max-w-5xl px-4 pb-16 pt-10 sm:px-6 sm:pt-14">
            <header className="max-w-2xl">
              <span className="flex size-10 items-center justify-center rounded-lg border border-border bg-card">
                <ShieldCheck
                  className="size-5 text-foreground"
                  strokeWidth={1.75}
                  aria-hidden
                />
              </span>
              <h1 className="mt-5 text-[28px] font-semibold tracking-tight text-foreground">
                {t('Compliance')}
              </h1>
              <p className="mt-2 text-[15px] leading-relaxed text-muted-foreground">
                {t(
                  'Add a business associate agreement, single sign-on, or the SOC 2 report to any of your organizations, and get the documents your security review needs.',
                )}
              </p>
              <ul className="mt-5 flex flex-wrap gap-x-5 gap-y-2">
                {FRAMEWORKS.map((framework) => (
                  <li
                    key={framework}
                    className="flex items-center gap-1.5 text-[13px] text-foreground/85"
                  >
                    <Check
                      className="size-3.5 text-emerald-600 dark:text-emerald-400"
                      strokeWidth={2.5}
                      aria-hidden
                    />
                    {framework}
                  </li>
                ))}
              </ul>
            </header>

            <Section
              title={t('Organizations')}
              description={t(
                'Add the BAA to each organization that stores, processes, or transmits protected health information (PHI), single sign-on to sign your team in through your identity provider, and the SOC 2 report when your customers or auditors ask for it.',
              )}
            >
              {ordered.length > 0 ? (
                <ul aria-label={t('Organizations')} className="space-y-3">
                  {ordered.map((organization) => (
                    <OrganizationCard
                      key={organization.$id}
                      organization={organization}
                      highlighted={!!orgId && organization.$id === orgId}
                    />
                  ))}
                </ul>
              ) : (
                <p className="rounded-xl border border-border bg-card/50 px-5 py-10 text-center text-[13px] text-muted-foreground">
                  {t("You aren't a member of any organization yet.")}
                </p>
              )}
              <p className="mt-3 max-w-3xl text-[12px] leading-relaxed text-muted-foreground">
                {t(
                  "Each add-on is billed to its organization's subscription. You'll see the price before you confirm. Only organization owners can enable add-ons.",
                )}
              </p>
            </Section>

            <Section
              title={t('Agreements and guides')}
              description={t(
                'Everything your legal and security teams usually ask for.',
              )}
            >
              <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <li>
                  <ResourceTile
                    icon={FileText}
                    title={t('Data processing agreement (DPA)')}
                    description={`${t('Sign it and send a copy to')} ${PRIVACY_EMAIL}. ${t("We'll countersign and return a fully executed copy within 5 business days.")}`}
                    action={t('Download DPA')}
                    actionIcon={Download}
                    onClick={() =>
                      window.open(
                        getDpaDownloadUrl(),
                        '_blank',
                        'noopener,noreferrer',
                      )
                    }
                  />
                </li>
                {RESOURCES.map((resource) => (
                  <li key={resource.id}>
                    <ResourceTile
                      icon={resource.icon}
                      title={t(resource.title)}
                      description={t(resource.description)}
                      action={t(resource.action)}
                      href={resource.href}
                    />
                  </li>
                ))}
              </ul>
            </Section>

            <section className="mt-12 flex flex-col gap-6 rounded-xl border border-border bg-card/50 p-6 sm:p-8 md:flex-row md:items-center md:justify-between">
              <div className="max-w-xl">
                <EnterpriseBadge />
                <h2 className="mt-3 text-[18px] font-semibold tracking-tight text-foreground">
                  {t('Need more for your security review?')}
                </h2>
                <p className="mt-1.5 text-[14px] leading-relaxed text-muted-foreground">
                  {t(
                    'Custom agreements, help with security questionnaires, and SLAs, with SOC 2, the BAA, and SSO included. Our team will walk you through Enterprise.',
                  )}
                </p>
              </div>
              <div className="flex shrink-0 flex-wrap gap-2">
                <Button className="h-9 text-[13px]" asChild>
                  <ContactSalesLink source="compliance" orgId={salesOrgId}>
                    {t('Contact sales')}
                  </ContactSalesLink>
                </Button>
                <Button variant="outline" className="h-9 text-[13px]" asChild>
                  <MarketingSiteLink href="/enterprise">
                    {t('Explore Enterprise')}
                  </MarketingSiteLink>
                </Button>
              </div>
            </section>
          </div>
        </div>
      </ConsoleLayout>
    </StandaloneCommandCenterScope>
  )
}

function Section({
  title,
  description,
  children,
}: {
  title: string
  description: string
  children: ReactNode
}) {
  return (
    <section className="mt-12">
      <h2 className="text-[16px] font-semibold text-foreground">{title}</h2>
      <p className="mt-1 text-[13px] text-muted-foreground">{description}</p>
      <div className="mt-4">{children}</div>
    </section>
  )
}

type ResourceTileProps = {
  icon: LucideIcon
  title: string
  description: string
  action: string
  actionIcon?: LucideIcon
} & ({ href: string; onClick?: never } | { href?: never; onClick: () => void })

function ResourceTile({
  icon: Icon,
  title,
  description,
  action,
  actionIcon: ActionIcon = ArrowRight,
  href,
  onClick,
}: ResourceTileProps) {
  const className =
    'group flex h-full w-full flex-col rounded-xl border border-border bg-card/50 p-5 text-start transition-colors hover:border-foreground/20 hover:bg-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring'
  const body = (
    <>
      <span className="flex size-8 items-center justify-center rounded-md border border-border bg-background">
        <Icon
          className="size-4 text-muted-foreground"
          strokeWidth={1.75}
          aria-hidden
        />
      </span>
      <span className="mt-4 text-[14px] font-medium text-foreground">
        {title}
      </span>
      <span className="mt-1 flex-1 text-[13px] leading-relaxed text-muted-foreground">
        {description}
      </span>
      <span className="mt-4 inline-flex items-center gap-1.5 text-[13px] font-medium text-foreground">
        {action}
        <ActionIcon
          className={cn(
            'size-3.5',
            ActionIcon === ArrowRight &&
              'transition-transform group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5',
          )}
          aria-hidden
        />
      </span>
    </>
  )

  if (href) {
    return (
      <MarketingSiteLink href={href} className={className}>
        {body}
      </MarketingSiteLink>
    )
  }

  return (
    <button
      type="button"
      className={className}
      onClick={onClick}
      {...analyticsAttrs('compliance-download-dpa')}
    >
      {body}
    </button>
  )
}
