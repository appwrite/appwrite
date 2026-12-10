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
  const parent = {
    databaseId: database?.$id ?? '',
    status: database?.status,
    blocks: projectData?.blocks,
    organizationReadonly: isOrganizationBillingReadonlyStatus(
      organization?.status,
    ),
  }
  const state = databaseBranchParentState(parent)

  return {
    state,
    notice: databaseBranchParentNotice(state, engine, t),
    createNotice: databaseBranchCreateNotice(state, t),
    createDisabledReason: databaseBranchCreateDisabledReason(engine, parent, t),
  }
}
