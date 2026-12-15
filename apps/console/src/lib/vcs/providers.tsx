/**
 * VCS provider metadata - single source of truth for the console's Git
 * integration UI (icons, display labels, "open in provider" links, and the
 * OAuth authorize URL). Adding a provider here lights it up everywhere that
 * reads from this module instead of hardcoding "github".
 */

import { GitBranch } from 'lucide-react'
import type { ReactElement } from 'react'
import type { Models } from '@appwrite.io/console'

export function GitHubIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path d="M12 0c-6.626 0-12 5.373-12 12 0 5.302 3.438 9.8 8.207 11.387.599.111.793-.261.793-.577v-2.234c-3.338.726-4.033-1.416-4.033-1.416-.546-1.387-1.333-1.756-1.333-1.756-1.089-.745.083-.729.083-.729 1.205.084 1.839 1.237 1.839 1.237 1.07 1.834 2.807 1.304 3.492.997.107-.775.418-1.305.762-1.604-2.665-.305-5.467-1.334-5.467-5.931 0-1.311.469-2.381 1.236-3.221-.124-.303-.535-1.524.117-3.176 0 0 1.008-.322 3.301 1.23.957-.266 1.983-.399 3.003-.404 1.02.005 2.047.138 3.006.404 2.291-1.552 3.297-1.23 3.297-1.23.653 1.653.242 2.874.118 3.176.77.84 1.235 1.911 1.235 3.221 0 4.609-2.807 5.624-5.479 5.921.43.372.823 1.102.823 2.222v3.293c0 .319.192.694.801.576 4.765-1.589 8.199-6.086 8.199-11.386 0-6.627-5.373-12-12-12z" />
    </svg>
  )
}

export function GitLabIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path d="m23.6004 9.5927-.0337-.0862L20.3.9814a.851.851 0 0 0-.3362-.405.8748.8748 0 0 0-.9997.0539.8748.8748 0 0 0-.29.4399l-2.2055 6.748H7.5375l-2.2057-6.748a.8573.8573 0 0 0-.29-.4412.8748.8748 0 0 0-.9997-.0537.8585.8585 0 0 0-.3362.4049L.4332 9.5015l-.0325.0862a6.0657 6.0657 0 0 0 2.0119 7.0105l.0113.0087.03.0213 4.976 3.7264 2.462 1.8633 1.4995 1.1321a1.0085 1.0085 0 0 0 1.2197 0l1.4995-1.1321 2.4619-1.8633 5.006-3.7489.0125-.01a6.0682 6.0682 0 0 0 2.0094-7.003z" />
    </svg>
  )
}

export function OriginIcon({ className }: { className?: string }) {
  // The Cursor cube mark, taken from cursor.com's own vector assets.
  return (
    <svg
      viewBox="63 63 386 386"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path
        fillRule="evenodd"
        clipRule="evenodd"
        d="m410.344 159.545-146.38-84.5111c-4.7-2.7145-10.5-2.7145-15.2 0l-146.373 84.5111c-3.9515 2.282-6.391 6.501-6.391 11.071v170.418c0 4.569 2.4395 8.789 6.391 11.07l146.379 84.512c4.701 2.714 10.501 2.714 15.201 0l146.38-84.512c3.951-2.281 6.391-6.501 6.391-11.07v-170.418c0-4.57-2.44-8.789-6.391-11.071zm-9.195 17.902-141.308 244.751c-.955 1.65-3.477.976-3.477-.934v-160.261c0-3.203-1.711-6.164-4.487-7.772l-138.786-80.127c-1.65-.956-.976-3.478.934-3.478h282.616c4.013 0 6.522 4.35 4.515 7.828h-.007z"
      />
    </svg>
  )
}

export function EntireIcon({ className }: { className?: string }) {
  // Entire's mark, as served by entire.com's own favicon.svg
  return (
    <svg
      viewBox="0 0 32 32"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path d="M17.6.22c1.61-.43,3.33-.21,4.77.61l7.47,4.25c.31.18.25.64-.09.73l-16.75,4.49c-1.69.45-2.69,2.19-2.24,3.88l.82,3.06c.45,1.69,2.19,2.69,3.88,2.24l9.57-2.5,4.61,4.74c.89.89,1.39,2.1,1.39,3.36v2.54c0,1.65-1.27,3.03-2.92,3.16l-15.61,1.2c-1.85.14-3.67-.53-4.98-1.85l-5.11-5.14c-.88-.89-1.38-2.09-1.38-3.35v-2.55c0-1.65,1.5-3.08,3-3.08h2l-3.85-3.04c-.6-.43-1.04-1.05-1.23-1.76l-.81-3.03c-.45-1.69.55-3.43,2.24-3.88L17.6.22Z" />
      <path d="M20.02,13.94c0,1.38-1.12,2.5-2.5,2.5s-2.5-1.12-2.5-2.5,1.12-2.5,2.5-2.5,2.5,1.12,2.5,2.5Z" />
      <path d="M28.02,11.94c0,1.38-1.12,2.5-2.5,2.5s-2.5-1.12-2.5-2.5,1.12-2.5,2.5-2.5,2.5,1.12,2.5,2.5Z" />
    </svg>
  )
}

export function BitbucketIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path d="M.778 1.213a.768.768 0 0 0-.768.892l3.263 19.81c.084.5.515.868 1.022.873H19.95a.772.772 0 0 0 .77-.646l3.27-20.03a.768.768 0 0 0-.768-.892zM14.52 15.53H9.522L8.17 8.466h7.561z" />
    </svg>
  )
}

export function GiteaIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
    >
      <path
        fillRule="evenodd"
        clipRule="evenodd"
        d="M4.209 4.603c-.247 0-.525.02-.84.088-.333.07-1.28.283-2.054 1.027C-.403 7.25.035 9.685.089 10.052c.065.446.263 1.687 1.21 2.768 1.749 2.141 5.513 2.092 5.513 2.092s.462 1.103 1.168 2.119c.955 1.263 1.936 2.248 2.89 2.367 2.406 0 7.212-.004 7.212-.004s.458.004 1.08-.394c.535-.324 1.013-.893 1.013-.893s.492-.527 1.18-1.73c.21-.37.385-.729.538-1.068 0 0 2.107-4.471 2.107-8.823-.042-1.318-.367-1.55-.443-1.627-.156-.156-.366-.153-.366-.153s-4.475.252-6.792.306c-.508.011-1.012.023-1.512.027v4.474l-.634-.301c0-1.39-.004-4.17-.004-4.17-1.107.016-3.405-.084-3.405-.084s-5.399-.27-5.987-.324c-.187-.011-.401-.032-.648-.032zm.354 1.832h.111s.271 2.269.6 3.597C5.549 11.147 6.22 13 6.22 13s-.996-.119-1.641-.348c-.99-.324-1.409-.714-1.409-.714s-.73-.511-1.096-1.52C1.444 8.73 2.021 7.7 2.021 7.7s.32-.859 1.47-1.145c.395-.106.863-.12 1.072-.12zm8.33 2.554c.26.003.509.127.509.127l.868.422-.529 1.075a.686.686 0 0 0-.614.359.685.685 0 0 0 .072.756l-.939 1.924a.69.69 0 0 0-.66.527.687.687 0 0 0 .347.763.686.686 0 0 0 .867-.206.688.688 0 0 0-.069-.882l.916-1.874a.667.667 0 0 0 .237-.02.657.657 0 0 0 .271-.137 8.826 8.826 0 0 1 1.016.512.761.761 0 0 1 .286.282c.073.21-.073.569-.073.569-.087.29-.702 1.55-.702 1.55a.692.692 0 0 0-.676.477.681.681 0 1 0 1.157-.252c.073-.141.141-.282.214-.431.19-.397.515-1.16.515-1.16.035-.066.218-.394.103-.814-.095-.435-.48-.638-.48-.638-.467-.301-1.116-.58-1.116-.58s0-.156-.042-.27a.688.688 0 0 0-.148-.241l.516-1.062 2.89 1.401s.48.218.583.619c.073.282-.019.534-.069.657-.24.587-2.1 4.317-2.1 4.317s-.232.554-.748.588a1.065 1.065 0 0 1-.393-.045l-.202-.08-4.31-2.1s-.417-.218-.49-.596c-.083-.31.104-.691.104-.691l2.073-4.272s.183-.37.466-.497a.855.855 0 0 1 .35-.077z"
      />
    </svg>
  )
}

/** Connected repository summary tile on VCS cards. */
export const vcsInlineProviderIconBoxClassName =
  'flex size-12 shrink-0 items-center justify-center rounded-xl bg-muted'

export const vcsInlineProviderIconClassName = 'size-5 shrink-0'

/** Provider connect buttons on VCS cards. */
export const vcsProviderButtonIconClassName = 'size-4'

/**
 * Columns for a grid of provider connect buttons, so no row is left with a
 * lone button for as long as two or three columns can avoid it: one row up to
 * three providers, a 2x2 block for four, rows of three after that.
 */
export function getVcsProviderColumns(count: number): 1 | 2 | 3 {
  if (count <= 1) return 1
  return count === 2 || count === 4 ? 2 : 3
}

/** Provider-neutral Git mark for empty states and auth flows (not a host logo). */
export { GitBranch as GitIcon } from 'lucide-react'

export type VcsProviderId =
  | 'github'
  | 'gitlab'
  | 'bitbucket'
  | 'gitea'
  | 'origin'
  | 'entire'

export interface VcsProviderMeta {
  id: VcsProviderId
  label: string
  Icon: (props: { className?: string }) => ReactElement
  /** Web URL for an owner/organization on the provider. */
  baseUrl: (organization: string) => string
}

// Key order is display order: every provider list in the UI renders GitHub
// first, Entire second, then the rest.
export const VCS_PROVIDERS: Record<VcsProviderId, VcsProviderMeta> = {
  github: {
    id: 'github',
    label: 'GitHub',
    Icon: GitHubIcon,
    baseUrl: (organization) => `https://github.com/${organization}`,
  },
  entire: {
    id: 'entire',
    label: 'Entire',
    Icon: EntireIcon,
    baseUrl: (organization) =>
      `https://entire.com/${entireOwnerPath(organization)}`,
  },
  origin: {
    id: 'origin',
    label: 'Origin',
    Icon: OriginIcon,
    // Origin repositories are browsed in the Codebase section of cursor.com
    baseUrl: (organization) => `https://cursor.com/codebase/${organization}`,
  },
  gitlab: {
    id: 'gitlab',
    label: 'GitLab',
    Icon: GitLabIcon,
    baseUrl: (organization) => `https://gitlab.com/${organization}`,
  },
  bitbucket: {
    id: 'bitbucket',
    label: 'Bitbucket',
    Icon: BitbucketIcon,
    baseUrl: (organization) => `https://bitbucket.org/${organization}`,
  },
  gitea: {
    id: 'gitea',
    label: 'Gitea',
    Icon: GiteaIcon,
    baseUrl: (organization) => `https://gitea.com/${organization}`,
  },
}

/** Fallback provider for display when a value is unknown or legacy. */
export const DEFAULT_VCS_OAUTH_PROVIDER: VcsProviderId = 'github'

/**
 * Connect/authorize providers shown in Git installation UI: the ones the
 * server has configured (`_APP_VCS_PROVIDERS`), since authorizing any other
 * fails. Existing installations of a hidden provider still render; only new
 * OAuth connect actions are filtered.
 */
export function getVisibleVcsOAuthProviders(
  configuredProviders: string[] | undefined,
): VcsProviderMeta[] {
  return Object.values(VCS_PROVIDERS).filter((provider) =>
    vcsProviderHasCapability(provider.id, configuredProviders),
  )
}

/**
 * Resolve provider metadata for display (icon, label), defaulting to GitHub
 * for unknown/legacy values. Safe for cosmetic rendering, but never use this
 * to build a clickable link -- an unknown provider would silently produce a
 * real-looking github.com URL. Use {@link getProviderOwnerUrl} for that.
 */
export function getVcsProvider(provider?: string): VcsProviderMeta {
  const id = provider?.toLowerCase() as VcsProviderId | undefined
  return (id && VCS_PROVIDERS[id]) || VCS_PROVIDERS.github
}

/**
 * Render the icon for a VCS provider, defaulting to GitHub for
 * unknown/legacy values. Use in place of importing GitHubIcon/GitLabIcon
 * directly so new providers only need to be added to VCS_PROVIDERS.
 */
export function VcsIcon({
  type,
  className,
}: {
  type?: string
  className?: string
}) {
  const { Icon } = getVcsProvider(type)
  return <Icon className={className} />
}

/**
 * Resolve provider metadata strictly, returning null for unknown providers
 * instead of falling back to GitHub.
 */
export function getKnownVcsProvider(provider?: string): VcsProviderMeta | null {
  const id = provider?.toLowerCase() as VcsProviderId | undefined
  return (id && VCS_PROVIDERS[id]) || null
}

/**
 * Entire's web path for an owner. A repository belongs to a project, browsed
 * under /et/<project>; a GitHub mirror's owner already names its forge, as
 * gh/<owner>, and is browsed there.
 */
export function entireOwnerPath(owner: string): string {
  return owner.startsWith('gh/') ? owner : `et/${owner}`
}

/** Whether the URL's host is one of `hosts` or a subdomain of one. */
export function isRepositoryHost(url: string, ...hosts: string[]): boolean {
  try {
    const { hostname } = new URL(url)
    return hosts.some(
      (host) => hostname === host || hostname.endsWith(`.${host}`),
    )
  } catch {
    return false
  }
}

/**
 * Whether a repository URL is hosted on Entire: on entire.com, or on
 * entire.io, which older deployments recorded and which only redirects to
 * entire.com. Compares the parsed host, so a URL that only mentions Entire in
 * its path or another host is not one.
 */
export function isEntireRepositoryUrl(url: string): boolean {
  try {
    return ['entire.com', 'entire.io'].includes(new URL(url).hostname)
  } catch {
    return false
  }
}

/** Deployments carry the repository URL, even when the installation is gone. */
export function getDeploymentProvider(
  deployment: Pick<
    Models.Deployment,
    'type' | 'providerRepositoryUrl' | 'providerRepositoryName'
  >,
) {
  const url = deployment.providerRepositoryUrl
  if (url) {
    if (isRepositoryHost(url, 'github.com')) return VCS_PROVIDERS.github
    if (isRepositoryHost(url, 'gitlab.com')) return VCS_PROVIDERS.gitlab
    if (isRepositoryHost(url, 'bitbucket.org', 'bitbucket.com')) {
      return VCS_PROVIDERS.bitbucket
    }
    if (isRepositoryHost(url, 'cursor.com')) return VCS_PROVIDERS.origin
    if (isEntireRepositoryUrl(url)) return VCS_PROVIDERS.entire
  }

  if (
    (deployment.type === 'git' || deployment.type === 'vcs') &&
    (url || deployment.providerRepositoryName)
  ) {
    return { id: null, label: 'Git', Icon: GitBranch }
  }
  return null
}

/**
 * Build the "open in provider" owner/org URL, or null if there is none --
 * callers should hide the link entirely rather than point it at a fabricated
 * github.com URL for an unknown provider.
 *
 * Prefers `organizationUrl`, which the server builds from its configured host,
 * so it is the only correct link for a self-hosted GitLab or Gitea. The server
 * sends it empty when that provider is no longer configured there, which hides
 * the link; only a server that predates the field falls back to the provider's
 * public host.
 */
export function getProviderOwnerUrl(
  installation: Models.Installation,
): string | null {
  const { organizationUrl } = installation
  if (organizationUrl !== undefined) return organizationUrl || null

  const meta = getKnownVcsProvider(installation.provider)
  return meta ? meta.baseUrl(installation.organization) : null
}

function encodeVcsPath(value: string): string {
  return value.split('/').filter(Boolean).map(encodeURIComponent).join('/')
}

/**
 * Build a provider web URL for a pull request (or GitLab merge request).
 * Returns null when the provider is unknown or any path piece is missing, so
 * callers can leave the control non-clickable instead of inventing a GitHub URL.
 */
export function getProviderPullRequestUrl(params: {
  provider?: string
  organization?: string
  repositoryName?: string
  pullRequestId?: string
}): string | null {
  const meta = getKnownVcsProvider(params.provider)
  const organization = params.organization?.trim()
  const repositoryName = params.repositoryName?.trim()
  const pullRequestId = params.pullRequestId?.trim()
  if (!meta || !organization || !repositoryName || !pullRequestId) {
    return null
  }

  const owner = encodeVcsPath(organization)
  const repo = encodeVcsPath(repositoryName)
  const id = encodeURIComponent(pullRequestId)

  switch (meta.id) {
    case 'github':
      return `https://github.com/${owner}/${repo}/pull/${id}`
    case 'gitlab':
      return `https://gitlab.com/${owner}/${repo}/-/merge_requests/${id}`
    case 'bitbucket':
      return `https://bitbucket.org/${owner}/${repo}/pull-requests/${id}`
    case 'origin':
      return `https://cursor.com/codebase/${owner}/${repo}/pull/${id}`
    case 'entire':
      // Entire's pull requests are trails
      return `https://entire.com/${entireOwnerPath(owner)}/${repo}/trails/${id}`
    case 'gitea':
      // Gitea is self-hosted, and its host is not known here
      return null
    default:
      return null
  }
}

/**
 * Build a provider web URL for a repository. Returns null when the provider is
 * unknown, its host is not known here (Gitea without `organizationUrl`), or a
 * path piece is missing, so callers leave the link out instead of inventing a
 * GitHub URL. A self-hosted GitLab, Gitea or Bitbucket is reached through the
 * installation's `organizationUrl`.
 */
export function getProviderRepositoryUrl(params: {
  provider?: string
  organizationUrl?: string
  /** The installation's organization, which `organizationUrl` ends with. */
  installationOrganization?: string
  organization?: string
  repositoryName?: string
}): string | null {
  const meta = getKnownVcsProvider(params.provider)
  const organization = params.organization?.trim()
  const repositoryName = params.repositoryName?.trim()
  if (!meta || !organization || !repositoryName) return null

  const path = `${encodeVcsPath(organization)}/${encodeVcsPath(repositoryName)}`
  switch (meta.id) {
    case 'gitlab':
    case 'gitea':
    case 'bitbucket': {
      const root = providerWebRoot(
        meta.id,
        params.installationOrganization ?? organization,
        params.organizationUrl,
      )
      return root ? `${root}/${path}` : null
    }
    default:
      return `${meta.baseUrl(encodeVcsPath(organization))}/${encodeVcsPath(repositoryName)}`
  }
}

export function getRepositoryUrl(
  repository:
    | Pick<Models.ProviderRepository, 'name' | 'organization' | 'provider'>
    | undefined,
  installation?: Pick<Models.Installation, 'organizationUrl' | 'organization'>,
): string | null {
  if (!repository) return null
  return getProviderRepositoryUrl({
    provider: repository.provider,
    organization: repository.organization,
    repositoryName: repository.name,
    installationOrganization: installation?.organization,
    organizationUrl: installation?.organizationUrl,
  })
}

/** Public hosts of the providers that can also be self-hosted. */
const PUBLIC_WEB_ROOTS: Partial<Record<VcsProviderId, string>> = {
  gitlab: 'https://gitlab.com',
  bitbucket: 'https://bitbucket.org',
}

/**
 * The web root of a GitLab, Gitea or Bitbucket instance. Read from the
 * installation's `organizationUrl`, which the server builds from its
 * configured host, keeping a path the instance is served under
 * (https://example.com/gitlab) and dropping the installation's organization
 * the URL ends with. Without it, the provider's public host, and null for Gitea, which has
 * none.
 */
function providerWebRoot(
  provider: VcsProviderId,
  organization: string | undefined,
  organizationUrl: string | undefined,
): string | null {
  // An older server sends no field; an empty one means the provider is no
  // longer configured there, so there is no host to link to.
  if (organizationUrl === undefined) return PUBLIC_WEB_ROOTS[provider] ?? null
  if (!organizationUrl) return null
  try {
    const url = new URL(organizationUrl)
    let base = url.pathname
    while (base.endsWith('/')) base = base.slice(0, -1)
    const tail = organization ? `/${encodeVcsPath(organization)}` : ''
    return tail && base.toLowerCase().endsWith(tail.toLowerCase())
      ? url.origin + base.slice(0, -tail.length)
      : url.origin
  } catch {
    return null
  }
}

/** The providers code review runs on (`Appwrite\Reviews\Provider`). */
export const REVIEW_VCS_PROVIDERS: readonly VcsProviderId[] = [
  'github',
  'gitlab',
  'gitea',
  'bitbucket',
  'origin',
]

/** Where a pull request and what a review of it points at live on the provider. */
export interface ProviderReviewUrls {
  repository: string
  pullRequest: string
  /** The posted review, or the pull request where there is none to link to. */
  review: string
  commit: (hash: string) => string
  /** Two commits compared, or null where the provider has no such page. */
  compare: (base: string, head: string) => string | null
  /** A file at a commit, scrolled to its lines where the provider can. */
  file: (
    hash: string,
    path: string,
    startLine: number,
    endLine: number,
  ) => string
  /** A review comment, or null where the provider has no anchor for one. */
  comment: (commentId: string) => string | null
}

/**
 * Build the links of a review on its provider, or null when the provider is
 * unknown, its host is not known here, or a path piece is missing. A
 * self-hosted GitLab or Gitea is reached through the installation's
 * `organizationUrl`, which the server builds from its configured host.
 */
export function getProviderReviewUrls(params: {
  provider?: string
  organizationUrl?: string
  /** The installation's organization, which `organizationUrl` ends with. */
  installationOrganization?: string
  organization?: string
  repositoryName?: string
  pullRequestId?: string
  reviewId?: string
}): ProviderReviewUrls | null {
  const meta = getKnownVcsProvider(params.provider)
  const organization = params.organization?.trim()
  const repositoryName = params.repositoryName?.trim()
  const pullRequestId = params.pullRequestId?.trim()
  if (!meta || !organization || !repositoryName || !pullRequestId) return null

  const path = `${encodeVcsPath(organization)}/${encodeVcsPath(repositoryName)}`
  const id = encodeURIComponent(pullRequestId)
  const reviewId = params.reviewId ? encodeURIComponent(params.reviewId) : ''
  const filePath = (value: string) => encodeVcsPath(value)

  switch (meta.id) {
    case 'github': {
      const repository = `https://github.com/${path}`
      const pullRequest = `${repository}/pull/${id}`
      return {
        repository,
        pullRequest,
        review: reviewId
          ? `${pullRequest}#pullrequestreview-${reviewId}`
          : pullRequest,
        commit: (hash) => `${repository}/commit/${hash}`,
        compare: (base, head) => `${repository}/compare/${base}...${head}`,
        file: (hash, file, start, end) =>
          `${repository}/blob/${hash}/${filePath(file)}#L${start}${end !== start ? `-L${end}` : ''}`,
        comment: (commentId) =>
          `${pullRequest}#discussion_r${encodeURIComponent(commentId)}`,
      }
    }
    case 'gitlab': {
      const base = providerWebRoot(
        'gitlab',
        params.installationOrganization ?? organization,
        params.organizationUrl,
      )
      if (!base) return null
      const repository = `${base}/${path}`
      const pullRequest = `${repository}/-/merge_requests/${id}`
      return {
        repository,
        pullRequest,
        review: pullRequest,
        commit: (hash) => `${repository}/-/commit/${hash}`,
        compare: (base, head) => `${repository}/-/compare/${base}...${head}`,
        file: (hash, file, start, end) =>
          `${repository}/-/blob/${hash}/${filePath(file)}#L${start}${end !== start ? `-${end}` : ''}`,
        // A finding's thread is a discussion, which has no anchor of its own
        comment: () => null,
      }
    }
    case 'gitea': {
      const base = providerWebRoot(
        'gitea',
        params.installationOrganization ?? organization,
        params.organizationUrl,
      )
      if (!base) return null
      const repository = `${base}/${path}`
      const pullRequest = `${repository}/pulls/${id}`
      return {
        repository,
        pullRequest,
        review: pullRequest,
        commit: (hash) => `${repository}/commit/${hash}`,
        compare: (base, head) => `${repository}/compare/${base}...${head}`,
        file: (hash, file, start, end) =>
          `${repository}/src/commit/${hash}/${filePath(file)}#L${start}${end !== start ? `-L${end}` : ''}`,
        comment: (commentId) =>
          `${pullRequest}/files#issuecomment-${encodeURIComponent(commentId)}`,
      }
    }
    case 'bitbucket': {
      const base = providerWebRoot(
        'bitbucket',
        params.installationOrganization ?? organization,
        params.organizationUrl,
      )
      if (!base) return null
      const repository = `${base}/${path}`
      const pullRequest = `${repository}/pull-requests/${id}`
      return {
        repository,
        pullRequest,
        review: pullRequest,
        commit: (hash) => `${repository}/commits/${hash}`,
        compare: () => null,
        file: (hash, file, start, end) =>
          `${repository}/src/${hash}/${filePath(file)}#lines-${start}${end !== start ? `:${end}` : ''}`,
        comment: (commentId) =>
          `${pullRequest}#comment-${encodeURIComponent(commentId)}`,
      }
    }
    case 'origin': {
      const repository = `https://cursor.com/codebase/${path}`
      const pullRequest = `${repository}/pull/${id}`
      return {
        repository,
        pullRequest,
        review: pullRequest,
        commit: (hash) => `${repository}/commit/${hash}`,
        compare: () => null,
        file: (hash, file) => `${repository}/blob/${hash}/${filePath(file)}`,
        comment: () => null,
      }
    }
    default:
      return null
  }
}

/** Where a pull request author's profile and avatar live on the provider. */
export interface ProviderProfileUrls {
  /** The provider's name, for "Open profile on" labels. */
  label: string
  /** A user's or app's profile, or null where the provider has no page for a login. */
  profile: (login: string) => string | null
  /** A user's avatar, or null where the provider serves none by login. */
  avatar: (login: string) => string | null
}

/** GitHub suffixes an app's login, such as `renovate[bot]`. */
export const GITHUB_BOT_SUFFIX = '[bot]'

/**
 * Build the profile links of a review provider's users, or null where the
 * provider is unknown or its host is not known here. Bitbucket and Origin
 * name an author by a nickname or ID that no profile page is addressed by, so
 * their authors are shown without links.
 */
export function getProviderProfileUrls(params: {
  provider?: string
  organizationUrl?: string
  organization?: string
}): ProviderProfileUrls | null {
  const meta = getKnownVcsProvider(params.provider)
  if (!meta) return null
  const none = () => null

  switch (meta.id) {
    case 'github':
      return {
        label: meta.label,
        profile: (login) =>
          login.endsWith(GITHUB_BOT_SUFFIX)
            ? `https://github.com/apps/${encodeURIComponent(login.slice(0, -GITHUB_BOT_SUFFIX.length))}`
            : `https://github.com/${encodeURIComponent(login)}`,
        avatar: (login) =>
          login.endsWith(GITHUB_BOT_SUFFIX)
            ? null
            : `https://github.com/${encodeURIComponent(login)}.png?size=48`,
      }
    case 'gitlab': {
      const root = providerWebRoot(
        'gitlab',
        params.organization,
        params.organizationUrl,
      )
      if (!root) return null
      return {
        label: meta.label,
        profile: (login) => `${root}/${encodeURIComponent(login)}`,
        // GitLab serves avatars by user ID only
        avatar: none,
      }
    }
    case 'gitea': {
      const root = providerWebRoot(
        'gitea',
        params.organization,
        params.organizationUrl,
      )
      if (!root) return null
      return {
        label: meta.label,
        profile: (login) => `${root}/${encodeURIComponent(login)}`,
        avatar: (login) =>
          `${root}/user/avatar/${encodeURIComponent(login)}/48`,
      }
    }
    case 'bitbucket':
    case 'origin':
      return { label: meta.label, profile: none, avatar: none }
    default:
      return null
  }
}

export function isReviewVcsProvider(provider?: string): boolean {
  const id = getKnownVcsProvider(provider)?.id
  return !!id && REVIEW_VCS_PROVIDERS.includes(id)
}

/**
 * Whether a provider is in a capability list from console variables
 * (`_APP_VCS_PROVIDERS` / `_APP_VCS_PROVIDERS_WITH_REPOSITORY_CREATION` /
 * `_APP_VCS_PROVIDERS_WITH_PUBLIC_REPOSITORIES`). An undefined list means the
 * server did not report capabilities (still loading, or an older server), so
 * nothing is hidden; an empty list means no provider has the capability.
 */
export function vcsProviderHasCapability(
  provider: string | undefined,
  capableProviders: string[] | undefined,
): boolean {
  if (!capableProviders) return true
  const id = provider?.toLowerCase()
  return !!id && capableProviders.some((p) => p.toLowerCase() === id)
}

/**
 * One selectable row in the combined org picker: either a whole installation
 * (GitHub, or any provider without multiple namespaces) or one specific
 * namespace (personal account or group) within a GitLab installation.
 */
export interface VcsOrgOption {
  /** Unique Select value: installationId, or `installationId:namespacePath` for a namespace row. */
  key: string
  installationId: string
  /** Set only for a specific-namespace row; omit to use the installation's default owner. Path form, for browsing/listing repositories. */
  providerNamespace?: string
  /** Same namespace, numeric id form -- required by GitLab's create-project API (namespace_id). */
  providerNamespaceId?: string
  label: string
  provider: VcsProviderId
}

/**
 * Flatten "installations, each with their own namespaces" into one list of
 * selectable rows -- no separate account-then-group picker, matching how a
 * single GitHub org and a single GitLab group should look identical in the
 * UI. For providers where every installation maps to exactly one namespace
 * (GitHub today), this is just the installation itself. Ordered by the most
 * recently updated installation first (an installation's groups inherit its
 * position, so they stay grouped together rather than interleaving).
 */
export function buildVcsOrgOptions(
  installations: Models.Installation[],
  namespacesByInstallation: Record<string, Models.VcsNamespace[]>,
): VcsOrgOption[] {
  const orderedInstallations = [...installations].sort(
    (a, b) =>
      new Date(b.$updatedAt).getTime() - new Date(a.$updatedAt).getTime(),
  )

  return orderedInstallations.flatMap((installation) => {
    const provider = getVcsProvider(installation.provider).id
    const namespaces = namespacesByInstallation[installation.$id] ?? []

    if (namespaces.length <= 1) {
      return [
        {
          key: installation.$id,
          installationId: installation.$id,
          label: installation.organization,
          provider,
        },
      ]
    }

    return namespaces.map((namespace) => ({
      key: `${installation.$id}:${namespace.path}`,
      installationId: installation.$id,
      providerNamespace: namespace.path,
      providerNamespaceId: namespace.$id,
      label: namespace.name,
      provider,
    }))
  })
}

/** Build the OAuth authorize URL the console redirects to for a provider. */
export function buildVcsAuthUrl(opts: {
  endpoint: string
  provider: VcsProviderId
  projectId: string
  successUrl: string
  failureUrl: string
}): string {
  const { endpoint, provider, projectId, successUrl, failureUrl } = opts
  const params = new URLSearchParams({
    project: projectId,
    success: successUrl,
    failure: failureUrl,
    mode: 'admin',
  })
  return `${endpoint}/vcs/${provider}/authorize?${params.toString()}`
}
