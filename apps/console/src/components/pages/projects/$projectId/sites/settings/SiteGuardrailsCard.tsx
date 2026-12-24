import { useMutation, useQueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { sdk } from '@/lib/appwrite/sdk'
import { useT } from '@/lib/i18n/translate'
import { buildSiteUpdateParams } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { GuardrailsCard } from '../../shared/GuardrailsCard'

interface SiteGuardrailsCardProps {
  projectId: string
  site: Models.Site
}

export function SiteGuardrailsCard({
  projectId,
  site,
}: SiteGuardrailsCardProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const updateSiteMutation = useMutation({
    mutationFn: (updates: Partial<Models.Site>) =>
      sdk
        .forProject(projectId)
        .sites.update(buildSiteUpdateParams(site, updates)),
    onSuccess: (updated) => {
      toast.success(t('Guardrails updated'))
      queryClient.setQueryData(
        ['site', 'project', projectId, site.$id],
        updated,
      )
      queryClient.invalidateQueries({
        queryKey: ['sites', 'project', projectId],
      })
    },
    onError: (error: unknown) => {
      toast.error(getErrorMessage(error, t('Failed to update guardrails')))
    },
  })

  return (
    <GuardrailsCard
      projectId={projectId}
      description={t(
        'Choose the AI guardrails that check the text this site sends to a model and gets back, with the API key generated for every build and SSR execution.',
      )}
      guardrailIds={site.guardrailIds ?? []}
      onSave={(guardrailIds) => updateSiteMutation.mutate({ guardrailIds })}
      disabled={updateSiteMutation.isPending}
    />
  )
}
