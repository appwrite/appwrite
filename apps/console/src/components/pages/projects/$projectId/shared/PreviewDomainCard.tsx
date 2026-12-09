/**
 * Preview Domain Card Component
 *
 * Shows the shared domain deployment and branch previews are served from
 * (`_APP_DOMAIN_SITES` or `_APP_DOMAIN_FUNCTIONS`) and offers a custom preview
 * domain through sales, except to free organizations.
 */

import { Button } from '@/components/ui/button'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { EnterpriseBadge } from '@/components/global/shared/EnterpriseBadge'
import { useContactSalesVisibility } from '@/hooks/use-contact-sales-visibility'
import { useConsoleVariables, useProject } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'

interface PreviewDomainCardProps {
  projectId: string | null | undefined
  kind: 'sites' | 'functions'
}

export function PreviewDomainCard({ projectId, kind }: PreviewDomainCardProps) {
  const t = useT()
  const { project } = useProject(projectId ?? undefined)
  const { sitesDomain, functionsDomain } = useConsoleVariables(project?.region)
  const previewDomain = kind === 'sites' ? sitesDomain : functionsDomain
  const showContactSales = useContactSalesVisibility(project?.teamId)

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <div className="flex items-center gap-2">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Preview domain')}
          </h3>
          <EnterpriseBadge />
        </div>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            'Deployment and branch previews get a generated URL on a shared Appwrite domain.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-3">
        {previewDomain && (
          <p className="text-[13px] text-muted-foreground">
            {t('Current preview domain:')}{' '}
            <code className="ms-1.5 rounded bg-muted px-1.5 py-0.5 font-mono text-[12px] text-foreground">
              *.{previewDomain}
            </code>
          </p>
        )}
        <p className="text-[13px] text-muted-foreground">
          {t(
            'Serve previews from a domain you own so every preview link matches your brand. Custom preview domains are available on Enterprise plans.',
          )}
        </p>
      </div>
      {showContactSales && (
        <div className="px-6 py-4 border-t border-border bg-muted/30">
          <Button
            variant="outline"
            size="sm"
            className="h-9 text-[13px]"
            asChild
          >
            <ContactSalesLink source="preview-domains" orgId={project?.teamId}>
              {t('Contact sales')}
            </ContactSalesLink>
          </Button>
        </div>
      )}
    </div>
  )
}
