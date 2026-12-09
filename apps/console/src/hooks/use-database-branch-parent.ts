import type { Models } from '@appwrite.io/console'
import {
  databaseBranchCreateDisabledReason,
  databaseBranchCreateNotice,
  databaseBranchParentNotice,
  databaseBranchParentState,
} from '@/lib/databases/database-branch-parent'
import type { NativeDedicatedEngine } from '@/lib/databases/native-dedicated-engine'
import { useT } from '@/lib/i18n/translate'
import {
  isOrganizationBillingReadonlyStatus,
  useOrganizationById,
  useProject,
} from '@/lib/react-query/hooks'

export function useDatabaseBranchParent(
  projectId: string,
  engine: NativeDedicatedEngine,
  database: Models.DedicatedDatabase | null | undefined,
) {
  const t = useT()
  const { project, projectData } = useProject(projectId)
  const { organization } = useOrganizationById(project?.teamId)
  const status = database?.status
  const state = databaseBranchParentState({
    databaseId: database?.$id ?? '',
    status,
    blocks: projectData?.blocks,
    organizationReadonly: isOrganizationBillingReadonlyStatus(
      organization?.status,
    ),
  })

  return {
    state,
    notice: databaseBranchParentNotice(state, engine, t),
    createNotice: databaseBranchCreateNotice(state, t),
    createDisabledReason: databaseBranchCreateDisabledReason(engine, status, t),
  }
}
