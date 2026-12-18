import { useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useNavigate, useParams, useSearch } from '@tanstack/react-router'
import {
  AIGuardrailAction,
  AIGuardrailPersonalDataType,
  AIGuardrailTarget,
  AIGuardrailType,
  type Models,
} from '@appwrite.io/console'
import { ShieldCheck } from 'lucide-react'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import { AI_MAX_GUARDRAILS } from '@/lib/ai/guardrails'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import {
  getLoadedAIGuardrailUsage,
  useAIGuardrails,
  useDeleteAIGuardrail,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { closeDialogBeforeOverlayUnmount } from '@/lib/utils/overlay-lock'
import { AIPlanGate, useProjectSupportsAI } from '../../shared/AIPlanGate'
import { AIServiceHeader } from '../_components/AIServiceHeader'
import { DisabledTooltip } from '../_components/DisabledTooltip'
import { LoadErrorCard } from '../_components/LoadErrorCard'
import { useAIAccess } from '../_components/use-ai-access'
import { GuardrailDrawer } from './_components/GuardrailDrawer'
import { GuardrailRowActions } from './_components/GuardrailRowActions'
import { GuardrailUsedBySummary } from './_components/GuardrailUsedBy'
import { GuardrailsTable } from './_components/GuardrailsTable'

const preview = (
  guardrail: Pick<Models.AiGuardrail, '$id' | 'name' | 'type' | 'action'> &
    Partial<Models.AiGuardrail>,
): Models.AiGuardrail => ({
  $createdAt: '',
  $updatedAt: '',
  targets: [AIGuardrailTarget.Input],
  personalDataTypes: [],
  regexPatterns: [],
  wordsList: [],
  ...guardrail,
})

/** What the table shows behind the upgrade curtain. Sample data, never sent. */
const PREVIEW_GUARDRAILS: Models.AiGuardrail[] = [
  preview({
    $id: 'no-secrets',
    name: 'No secrets',
    type: AIGuardrailType.Secrets,
    action: AIGuardrailAction.Block,
  }),
  preview({
    $id: 'customer-data',
    name: 'Customer data',
    type: AIGuardrailType.PersonalData,
    action: AIGuardrailAction.Redact,
    personalDataTypes: [
      AIGuardrailPersonalDataType.Email,
      AIGuardrailPersonalDataType.Phone,
    ],
  }),
]

/** AI, Guardrails tab: the checks API keys, functions and sites can be given. */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false }) as { projectId: string }
  const search = useSearch({ strict: false }) as { guardrailId?: string }
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(projectId)
  const { canWriteGuardrails } = useAIAccess(projectId)

  // The API refuses guardrails on a plan without AI, so nothing is asked.
  const { guardrails, isLoading, isFetching, error, refetch } = useAIGuardrails(
    supportsAI ? projectId : null,
  )
  const deleteMutation = useDeleteAIGuardrail(projectId)
  const [createOpen, setCreateOpen] = useState(false)
  const [guardrailToDelete, setGuardrailToDelete] =
    useState<Models.AiGuardrail | null>(null)

  // The drawer of a guardrail is linked by its ID, from a generation it
  // found something in.
  const openGuardrail =
    guardrails.find((guardrail) => guardrail.$id === search.guardrailId) ?? null
  const showGuardrail = (guardrailId: string | undefined) =>
    void navigate({
      to: '/projects/$projectId/ai/guardrails',
      params: { projectId },
      search: { guardrailId },
      replace: true,
    })

  const createTooltip = !canWriteGuardrails
    ? t("You don't have permission to create guardrails.")
    : guardrails.length >= AI_MAX_GUARDRAILS
      ? t('A project can have up to {count} guardrails.').replace(
          '{count}',
          String(AI_MAX_GUARDRAILS),
        )
      : undefined

  const handleDelete = () => {
    if (!guardrailToDelete) return
    const guardrailId = guardrailToDelete.$id
    // The row that opened the dialog is gone once the list is read again.
    closeDialogBeforeOverlayUnmount(() => setGuardrailToDelete(null))
    deleteMutation.mutate(guardrailId, {
      onSuccess: () => toast.success(t('Guardrail deleted')),
      onError: (mutationError) =>
        toast.error(
          getErrorMessage(mutationError, t('Failed to delete guardrail')),
        ),
    })
  }

  if (planLoading || !supportsAI) {
    return (
      <div className="flex flex-col">
        <AIServiceHeader projectId={projectId} activeTab="guardrails" />
        <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
          {planLoading ? null : (
            <AIPlanGate organizationId={organizationId}>
              <GuardrailsTable
                guardrails={PREVIEW_GUARDRAILS}
                className="rounded-none border-0"
              />
            </AIPlanGate>
          )}
        </div>
      </div>
    )
  }

  const [deleteBefore, deleteAfter = ''] = t(
    'Are you sure you want to delete {name}? It is taken off every API key, function and site that uses it, and their requests are no longer checked by it. This action cannot be undone.',
  ).split('{name}')

  return (
    <div className="flex flex-col">
      <AIServiceHeader
        projectId={projectId}
        activeTab="guardrails"
        showRefresh
        onRefresh={() => void refetch()}
        isRefreshing={isFetching}
        createLabel={t('Create guardrail')}
        onCreate={() => setCreateOpen(true)}
        createAnalyticsAction="create-ai-guardrail"
        createDisabled={!!createTooltip}
        createDisabledTooltip={createTooltip}
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {error && guardrails.length === 0 ? (
          <LoadErrorCard
            title={t('Failed to load guardrails')}
            message={getErrorMessage(error)}
            actions={
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void refetch()}
                disabled={isFetching}
              >
                {t('Try again')}
              </Button>
            }
          />
        ) : isLoading ? null : guardrails.length === 0 ? (
          <EmptyState
            icon={ShieldCheck}
            variant="card"
            title={t('No guardrails yet')}
            description={t(
              'Guardrails flag, redact or block secrets, personal data, patterns and words in text generations.\nCreate one, then add it to the API keys, functions and sites it should check.',
            )}
            action={
              <DisabledTooltip tooltip={createTooltip}>
                <Button
                  type="button"
                  size="sm"
                  className="h-9 text-[13px]"
                  disabled={!!createTooltip}
                  onClick={() => setCreateOpen(true)}
                  {...analyticsAttrs('create-ai-guardrail')}
                >
                  {t('Create guardrail')}
                </Button>
              </DisabledTooltip>
            }
          />
        ) : (
          <GuardrailsTable
            guardrails={guardrails}
            onOpen={(guardrail) => showGuardrail(guardrail.$id)}
            renderActions={(guardrail) => (
              <GuardrailRowActions
                projectId={projectId}
                guardrail={guardrail}
                canWrite={canWriteGuardrails}
                onUpdate={() => showGuardrail(guardrail.$id)}
                onDelete={setGuardrailToDelete}
              />
            )}
          />
        )}
      </div>

      <GuardrailDrawer
        open={createOpen || openGuardrail !== null}
        onOpenChange={(open) => {
          if (open) return
          setCreateOpen(false)
          if (openGuardrail) showGuardrail(undefined)
        }}
        projectId={projectId}
        guardrail={openGuardrail}
        existingIds={guardrails.map((guardrail) => guardrail.$id)}
        canWrite={canWriteGuardrails}
      />

      <ConfirmActionDialog
        open={!!guardrailToDelete}
        onOpenChange={(open) => {
          if (!open) setGuardrailToDelete(null)
        }}
        title={t('Delete guardrail')}
        description={
          <>
            {deleteBefore}
            <strong>{guardrailToDelete?.name}</strong>
            {deleteAfter}
            {guardrailToDelete ? (
              <GuardrailUsedBySummary
                usage={getLoadedAIGuardrailUsage(
                  queryClient,
                  projectId,
                  guardrailToDelete.$id,
                )}
              />
            ) : null}
          </>
        }
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={handleDelete}
        isConfirming={deleteMutation.isPending}
      />
    </div>
  )
}
