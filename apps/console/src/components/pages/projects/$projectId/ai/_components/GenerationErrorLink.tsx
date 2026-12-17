import type { ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { getGenerationErrorFix } from '@/lib/ai/generation-links'
import { useT } from '@/lib/i18n/translate'
import { useAIGuardrails, useAIProviders } from '@/lib/react-query/hooks'
import { useAIAccess } from './use-ai-access'

/**
 * Link from a failed generation to the place that fixes it. Nothing when the
 * project can't fix it, when the guardrail or provider is gone, or when the
 * member may not read it.
 */
export function GenerationErrorLink({
  projectId,
  error,
  model,
  guardrailIds,
}: {
  projectId: string
  /** Type of the error. */
  error: string | null | undefined
  /** As `<providerId>/<model>`. */
  model: string
  guardrailIds?: string[]
}) {
  const t = useT()
  const { canSeeGuardrails, canSeeProviders } = useAIAccess(projectId)
  const fix = getGenerationErrorFix({ error, model, guardrailIds })
  const { guardrails } = useAIGuardrails(
    fix?.kind === 'guardrail' && canSeeGuardrails ? projectId : null,
  )
  const { providers } = useAIProviders(
    fix?.kind === 'provider' && canSeeProviders ? projectId : null,
  )

  let link: ReactNode = null
  if (fix?.kind === 'dataPolicy') {
    link = (
      <Link
        to="/projects/$projectId/ai/data-policy"
        params={{ projectId }}
        className="link-neutral"
      >
        {t('Open data policy')}
      </Link>
    )
  } else if (
    fix?.kind === 'guardrail' &&
    guardrails.some((guardrail) => guardrail.$id === fix.guardrailId)
  ) {
    link = (
      <Link
        to="/projects/$projectId/ai/guardrails"
        params={{ projectId }}
        search={{ guardrailId: fix.guardrailId }}
        className="link-neutral"
      >
        {t('Open guardrail')}
      </Link>
    )
  } else if (
    fix?.kind === 'provider' &&
    providers.some((provider) => provider.$id === fix.providerId)
  ) {
    link = (
      <Link
        to="/projects/$projectId/ai/providers/$providerId/settings"
        params={{ projectId, providerId: fix.providerId }}
        className="link-neutral"
      >
        {t('Open provider settings')}
      </Link>
    )
  }

  return link ? <p>{link}</p> : null
}
