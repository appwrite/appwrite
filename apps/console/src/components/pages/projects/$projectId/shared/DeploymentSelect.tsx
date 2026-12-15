import { useMemo } from 'react'
import type { Models } from '@appwrite.io/console'
import { CheckCircle2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import {
  SearchableSelect,
  type SearchableSelectItem,
} from '@/components/global/shared/SearchableSelect'
import { getRelativeTimeString } from '@/components/global/shared/DateTooltip'
import { getDeploymentStatusBadge } from '@/lib/utils/deployment-status'
import { useT } from '@/lib/i18n/translate'

interface DeploymentSelectProps {
  deployments: Models.Deployment[]
  /** The resource's live deployment, marked in the list. */
  activeDeploymentId?: string
  value: string | undefined
  onChange: (deploymentId: string) => void
  disabled?: boolean
}

/** Picks one of a function's or site's deployments, newest first. */
export function DeploymentSelect({
  deployments,
  activeDeploymentId,
  value,
  onChange,
  disabled,
}: DeploymentSelectProps) {
  const t = useT()

  // Keep a value from the URL selectable even when it is not among the newest
  const options = useMemo(
    () =>
      value && !deployments.some((deployment) => deployment.$id === value)
        ? [{ $id: value } as Models.Deployment, ...deployments]
        : deployments,
    [value, deployments],
  )

  const items = useMemo<SearchableSelectItem[]>(
    () =>
      options.map((deployment) => {
        const status = deployment.status
          ? getDeploymentStatusBadge(deployment.status, deployment.$createdAt)
          : undefined
        // Marked like the deployments list: the live one as Active, the rest by status
        const active = deployment.$id === activeDeploymentId
        const StatusIcon = active ? CheckCircle2 : status?.icon
        return {
          value: deployment.$id,
          label: deployment.$id,
          description: deployment.$createdAt
            ? getRelativeTimeString(deployment.$createdAt)
            : undefined,
          searchText: [
            deployment.$id,
            deployment.providerCommitMessage,
            deployment.providerBranch,
            deployment.providerCommitHash,
          ]
            .filter(Boolean)
            .join(' '),
          badge: StatusIcon ? (
            <Badge
              variant={active ? 'active' : status?.badgeVariant}
              className="gap-1.5 text-[11px] font-medium"
            >
              <StatusIcon className="size-3 text-current" />
              {t(active ? 'Active' : (status?.label ?? ''))}
            </Badge>
          ) : undefined,
        }
      }),
    [t, options, activeDeploymentId],
  )

  return (
    <SearchableSelect
      value={value ?? ''}
      onValueChange={onChange}
      items={items}
      disabled={disabled}
      ariaLabel={t('Deployment')}
      placeholder="Select deployment"
      searchPlaceholder="Search deployments"
      emptyMessage="No deployments found"
      // A deployment from the URL that is not among the newest is shown by id
      selectedName={value}
      triggerClassName="w-[300px] max-w-full"
      contentClassName="w-[320px] max-w-[calc(100vw-2rem)]"
    />
  )
}
