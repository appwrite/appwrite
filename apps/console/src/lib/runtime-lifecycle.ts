import { queryOptions } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { isAppwriteExceptionType } from '@/lib/appwrite/exception'
import { getProjectApiEndpoint, sdk } from '@/lib/appwrite/sdk'

/**
 * A runtime version with its lifecycle stage, as `GET /v1/functions/runtimes`
 * and `GET /v1/sites/runtimes` return it. The pinned Console SDK predates the
 * lifecycle fields and `sites.listRuntimes()`, so they are typed and fetched
 * here; once a release carries them, use the SDK and drop these.
 */
export type RuntimeWithLifecycle = Models.Runtime & {
  stage?: string
  deprecatedAt?: string | null
  frozenAt?: string | null
  migratedAt?: string | null
  removedAt?: string | null
  replacement?: string | null
}

/** How long before end of life a resource on the version gets a notice. */
export const NOTICE_DAYS = 90

export type LifecycleBanner =
  | { kind: 'notice'; deprecatedAt: Date; frozenAt: Date | null }
  | { kind: 'deprecated'; frozenAt: Date | null; replacement: string | null }
  | {
      kind: 'frozen'
      migratedAt: Date | null
      replacement: string | null
    }

function date(value: string | null | undefined): Date | null {
  return value ? new Date(value) : null
}

/**
 * The banner a resource on `runtime` gets at `now`: a notice from
 * {@link NOTICE_DAYS} days before end of life, a warning while it is
 * deprecated, and an error once builds on it are refused.
 */
export function lifecycleBanner(
  runtime: RuntimeWithLifecycle | undefined,
  now: Date,
): LifecycleBanner | null {
  if (!runtime?.stage) return null
  const replacement = runtime.replacement ?? null

  switch (runtime.stage) {
    case 'supported': {
      const deprecatedAt = date(runtime.deprecatedAt)
      if (
        !deprecatedAt ||
        deprecatedAt.getTime() - now.getTime() > NOTICE_DAYS * 86_400_000
      )
        return null
      return { kind: 'notice', deprecatedAt, frozenAt: date(runtime.frozenAt) }
    }
    case 'deprecated':
      return {
        kind: 'deprecated',
        frozenAt: date(runtime.frozenAt),
        replacement,
      }
    case 'frozen':
    case 'migrated':
    case 'removed':
      return {
        kind: 'frozen',
        migratedAt: date(runtime.migratedAt),
        replacement,
      }
    default:
      // A stage this console doesn't know yet.
      return null
  }
}

async function listSiteRuntimes(
  projectId: string,
): Promise<RuntimeWithLifecycle[]> {
  const { client } = sdk.forProject(projectId)
  try {
    const { runtimes } = await client.call(
      'get',
      new URL(`${client.config.endpoint}/sites/runtimes`),
      {
        'X-Appwrite-Project': projectId,
        accept: 'application/json',
      },
    )
    return runtimes as RuntimeWithLifecycle[]
  } catch (error) {
    // A server without the route has no lifecycle to show. Any other failure
    // stays an error, so it isn't cached as an empty list.
    if (isAppwriteExceptionType(error, 'general_route_not_found')) return []
    throw error
  }
}

/** How long the runtime lists stay fresh: they change on scheduled dates, not per request. */
export const RUNTIMES_STALE_TIME = 60 * 60 * 1000

/**
 * The runtime versions a project's region enables for Sites, with their
 * lifecycle. Functions use `projectRuntimesQueryOptions`. Both lists depend
 * only on the server, so they are cached per API endpoint (one per region),
 * not per project.
 */
export function siteRuntimesQueryOptions(projectId: string | null | undefined) {
  return queryOptions({
    queryKey: [
      'runtimes',
      'sites',
      projectId ? getProjectApiEndpoint(projectId) : null,
    ],
    queryFn: () => listSiteRuntimes(projectId!),
    enabled: !!projectId,
    staleTime: RUNTIMES_STALE_TIME,
    gcTime: RUNTIMES_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  })
}
