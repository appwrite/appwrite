import type { Distribution, Models } from '@appwrite.io/console'
import type { MethodParams } from '@/lib/appwrite/sdk'
import { triggerPatternsEqual } from '@/lib/git-build-triggers'

export type RepositoryParams = Pick<
  MethodParams<Distribution['updateApp']>,
  | 'installationId'
  | 'providerRepositoryId'
  | 'providerBranch'
  | 'providerRootDirectory'
  | 'providerBranches'
  | 'providerPaths'
  | 'providerTags'
  | 'providerSilentMode'
  | 'providerComments'
  | 'providerDeployments'
  | 'providerStatuses'
>

type RepositoryField = keyof RepositoryParams

const REPOSITORY_FIELDS = Object.keys({
  installationId: true,
  providerRepositoryId: true,
  providerBranch: true,
  providerRootDirectory: true,
  providerBranches: true,
  providerPaths: true,
  providerTags: true,
  providerSilentMode: true,
  providerComments: true,
  providerDeployments: true,
  providerStatuses: true,
} satisfies Record<RepositoryField, true>) as RepositoryField[]

function isFieldSaved(
  sent: RepositoryParams[RepositoryField],
  saved: Models.DistributionApp[RepositoryField],
): boolean {
  if (Array.isArray(sent) && Array.isArray(saved)) {
    return triggerPatternsEqual(sent, saved)
  }
  return sent === saved
}

export function unsavedRepositoryFields(
  sent: RepositoryParams,
  app: Models.DistributionApp,
): RepositoryField[] {
  return REPOSITORY_FIELDS.filter(
    (field) =>
      sent[field] !== undefined && !isFieldSaved(sent[field], app[field]),
  )
}

export function isRepositorySaved(
  sent: RepositoryParams,
  app: Models.DistributionApp,
): boolean {
  return unsavedRepositoryFields(sent, app).length === 0
}
