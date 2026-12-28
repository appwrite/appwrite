import type { Models } from '@appwrite.io/console'
import type { ReactNode } from 'react'
import {
  Copy,
  ExternalLink,
  FileJson,
  GitCommitHorizontal,
  Link2,
  Square,
} from 'lucide-react'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { RowActionsDropdown, RowContextMenu, type RowAction } from './RowMenus'
import type { Review } from '@/lib/appwrite/reviews'
import {
  fetchReview,
  useReviewInstallation,
  useVcsInstallations,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import {
  getKnownVcsProvider,
  getProviderProfileUrls,
  getProviderReviewUrls,
  isReviewVcsProvider,
  type ProviderProfileUrls,
  type ProviderReviewUrls,
} from '@/lib/vcs/providers'
import { ReviewAuthorLink } from './ReviewBadges'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'

/**
 * Where a review lives on its provider, read from the installation its
 * repository is connected through, with the provider's name for "Open on"
 * labels. Null until the installation is loaded, or where no link can be
 * built.
 */
export function useReviewUrls(
  projectId: string,
  review: Pick<
    Review,
    | 'repositoryId'
    | 'providerRepositoryOwner'
    | 'providerRepositoryName'
    | 'providerPullRequestId'
    | 'providerReviewId'
  > | null,
): { urls: ProviderReviewUrls; label: string } | null {
  const installation = useReviewInstallation(projectId, review?.repositoryId)
  const meta = getKnownVcsProvider(installation?.provider)
  const urls = getProviderReviewUrls({
    provider: installation?.provider,
    organizationUrl: (installation as { organizationUrl?: string } | null)
      ?.organizationUrl,
    installationOrganization: installation?.organization,
    organization: review?.providerRepositoryOwner,
    repositoryName: review?.providerRepositoryName,
    pullRequestId: review?.providerPullRequestId,
    reviewId: review?.providerReviewId,
  })
  return urls && meta ? { urls, label: meta.label } : null
}

/** Older servers and the SDK types don't have `organizationUrl` yet. */
function profilesOf(
  installation: Models.Installation | null | undefined,
): ProviderProfileUrls | null {
  if (!installation) return null
  return getProviderProfileUrls({
    provider: installation.provider,
    organizationUrl: (installation as { organizationUrl?: string })
      .organizationUrl,
    organization: installation.organization,
  })
}

/**
 * Where the authors of a repository's pull requests have their profiles, read
 * from the installation the repository is connected through. With no
 * repository, the project's: known while every review installation is on one
 * provider and host, since an author's login names no provider.
 */
export function useAuthorProfiles(
  projectId: string,
  repositoryId: string | null | undefined,
): ProviderProfileUrls | null {
  const installation = useReviewInstallation(projectId, repositoryId)
  const { data } = useVcsInstallations(projectId, 0, 100)
  if (repositoryId) return profilesOf(installation)

  // Past the first page, another provider may be among the rest.
  if (!data || data.total > data.installations.length) return null
  const installations = data.installations.filter((candidate) =>
    isReviewVcsProvider(candidate.provider),
  )
  const hosts = new Set(
    installations.map((candidate) => {
      const url = (candidate as { organizationUrl?: string }).organizationUrl
      let origin = ''
      try {
        origin = url ? new URL(url).origin : ''
      } catch {
        // An unparsable URL is told apart by the URL itself
        origin = url ?? ''
      }
      return `${candidate.provider} ${origin}`
    }),
  )
  return hosts.size === 1 ? profilesOf(installations[0]) : null
}

/** A pull request author, linking to their profile on the repository's provider. */
export function RepositoryAuthorLink({
  projectId,
  repositoryId,
  author,
}: {
  projectId: string
  repositoryId: string
  author: string
}) {
  const profiles = useAuthorProfiles(projectId, repositoryId)
  return <ReviewAuthorLink author={author} profiles={profiles} />
}

/**
 * What a review's menus offer, top to bottom: the copy submenu, then links.
 * Reviews are written by the review service, so there is nothing to change or
 * delete here.
 */
function useReviewActions(projectId: string, review: Review) {
  const t = useT()
  const href = buildConsoleUrl(
    `/projects/${projectId}/reviews/${encodeURIComponent(review.$id)}`,
  )
  const links = useReviewUrls(projectId, review)

  const copy: RowAction[] = [
    {
      icon: Copy,
      label: t('Copy ID'),
      onSelect: () => void copyToClipboard('ID', review.$id),
    },
    {
      icon: Link2,
      label: t('Copy link'),
      onSelect: () => void copyToClipboard('Link', href),
    },
    ...(review.providerCommitHash
      ? [
          {
            icon: GitCommitHorizontal,
            label: t('Copy commit hash'),
            onSelect: () =>
              void copyToClipboard('Commit hash', review.providerCommitHash),
          },
        ]
      : []),
    {
      icon: FileJson,
      label: t('Copy as JSON'),
      onSelect: () =>
        void copyResourceAsJson(() => fetchReview(projectId, review.$id), {
          fallback: review,
        }),
    },
  ]

  const opens: RowAction[] = [
    ...(links
      ? [
          {
            icon: ExternalLink,
            label: t('Open on {provider}').replace('{provider}', links.label),
            onSelect: () => openInNewTab(links.urls.review),
          },
        ]
      : []),
    {
      icon: ExternalLink,
      label: t('Open in new tab'),
      onSelect: () => openInNewTab(href),
    },
    {
      icon: Square,
      label: t('Open in new window'),
      onSelect: () => openInNewWindow(href),
    },
  ]

  return { copy, links: opens }
}

/** Right-click menu of a review row. */
export function ReviewContextMenu({
  projectId,
  review,
  children,
}: {
  projectId: string
  review: Review
  children: ReactNode
}) {
  const actions = useReviewActions(projectId, review)
  return <RowContextMenu actions={actions}>{children}</RowContextMenu>
}

/** The ⋯ menu of a review, on its row and on its page; same items as the right-click menu. */
export function ReviewActionsMenu({
  projectId,
  review,
  trigger,
}: {
  projectId: string
  review: Review
  /** Replaces the default ⋯ row trigger. */
  trigger?: ReactNode
}) {
  const t = useT()
  const actions = useReviewActions(projectId, review)
  return (
    <RowActionsDropdown
      actions={actions}
      trigger={
        trigger ?? (
          <RowActionsMenuTrigger
            aria-label={`${t('Actions for')} ${review.providerRepositoryOwner}/${review.providerRepositoryName} #${review.providerPullRequestId}`}
          />
        )
      }
    />
  )
}
