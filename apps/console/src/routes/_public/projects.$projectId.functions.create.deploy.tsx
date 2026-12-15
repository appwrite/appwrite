/**
 * Deploy from URL Route
 *
 * Create a function by deploying from a GitHub repo URL (e.g. "Deploy to Appwrite" flow).
 * Query params: repo / repository, optional runtime, entrypoint, install, rootDir, env.
 */

import { z } from 'zod'
import { createFileRoute } from '@tanstack/react-router'
import { DeployFromUrlView } from '@/components/pages/projects/$projectId/functions/create/DeployFromUrlView'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/functions/create/deploy',
)({
  validateSearch: z.object({
    repo: z.string().optional().catch(undefined),
    repository: z.string().optional().catch(undefined),
    runtime: z.string().optional().catch(undefined),
    entrypoint: z.string().optional().catch(undefined),
    install: z.string().optional().catch(undefined),
    rootDir: z.string().optional().catch(undefined),
    env: z.string().optional().catch(undefined),
  }),
  head: () => ({
    meta: [{ title: pageTitle('Deploy from URL', 'Functions') }],
  }),
  component: DeployFromUrlPage,
})

function DeployFromUrlPage() {
  const search = Route.useSearch()
  return (
    <DeployFromUrlView
      repoFromSearch={search?.repo || search?.repository}
      runtimeFromSearch={search?.runtime}
      entrypointFromSearch={search?.entrypoint}
      installFromSearch={search?.install}
      rootDirFromSearch={search?.rootDir}
      envFromSearch={search?.env}
    />
  )
}
