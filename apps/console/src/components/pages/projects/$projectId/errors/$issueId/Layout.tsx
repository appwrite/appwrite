import { useMemo } from 'react'
import { Link, Outlet, useMatch } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { ArrowLeft } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { CopyableId } from '@/components/global/shared/CopyableId'
import {
  issueQueryOptions,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { canWriteErrors } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { ServiceHeader, type Tab } from '../../shared/ServiceHeader'
import { IssueActions } from '../_components/IssueActions'

/** An issue's own page: what happened, its events, its tags and its settings. */
export function IssueLayout({
  projectId,
  issueId,
}: {
  projectId: string
  issueId: string
}) {
  const t = useT()
  // The rendered route, so the tab moves with the page it names.
  const events = useMatch({
    from: '/_public/projects/$projectId/errors_/$issueId/events',
    shouldThrow: false,
  })
  const tags = useMatch({
    from: '/_public/projects/$projectId/errors_/$issueId/tags',
    shouldThrow: false,
  })
  const settings = useMatch({
    from: '/_public/projects/$projectId/errors_/$issueId/settings',
    shouldThrow: false,
  })
  const activeTab = events
    ? 'events'
    : tags
      ? 'tags'
      : settings
        ? 'settings'
        : 'overview'
  const { data: issue, isError } = useQuery(
    issueQueryOptions(projectId, issueId),
  )
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteErrors(access, features)

  const tabs = useMemo<Tab[]>(
    () => [
      {
        id: 'overview',
        label: t('Overview'),
        to: '/projects/$projectId/errors/$issueId',
        params: { projectId, issueId },
      },
      {
        id: 'events',
        label: t('Events'),
        to: '/projects/$projectId/errors/$issueId/events',
        params: { projectId, issueId },
      },
      {
        id: 'tags',
        label: t('Tags'),
        to: '/projects/$projectId/errors/$issueId/tags',
        params: { projectId, issueId },
      },
      ...(canWrite
        ? [
            {
              id: 'settings',
              label: t('Settings'),
              to: '/projects/$projectId/errors/$issueId/settings',
              params: { projectId, issueId },
            },
          ]
        : []),
    ],
    [t, projectId, issueId, canWrite],
  )

  if (isError) {
    return (
      <div className="flex items-center justify-center py-16">
        <div className="rounded-lg border border-border bg-card px-6 py-12 text-center">
          <p className="text-[13px] text-muted-foreground">
            {t('Issue not found')}
          </p>
        </div>
      </div>
    )
  }

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={
          <div className="flex min-w-0 items-center gap-2">
            <Button
              variant="ghost"
              size="sm"
              asChild
              className="h-7 w-7 p-0"
              aria-label={t('Back to issues')}
            >
              <Link to="/projects/$projectId/errors" params={{ projectId }}>
                <ArrowLeft className="h-4 w-4" />
              </Link>
            </Button>
            <span className="truncate">{issue?.title || t('Issue')}</span>
            <CopyableId id={issueId} size="xs" className="shrink-0" />
          </div>
        }
        titleRightContent={
          issue && canWrite ? (
            <IssueActions
              projectId={projectId}
              organizationId={project?.teamId}
              issue={issue}
            />
          ) : undefined
        }
        tabs={tabs}
        activeTab={activeTab}
        fullWidthBorder
      />
      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        <Outlet />
      </div>
    </div>
  )
}
