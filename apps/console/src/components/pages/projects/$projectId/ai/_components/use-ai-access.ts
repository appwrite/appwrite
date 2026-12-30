import { useMemo } from 'react'
import type { Models } from '@appwrite.io/console'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  AI_TABS,
  canAccessAITab,
  canSeeAIGenerations,
  canSeeAIGuardrails,
  canSeeAIProviders,
  canSeeProjectNavItem,
  canWriteAIDataPolicy,
  canWriteAIGenerations,
  canWriteAIGuardrails,
  canWriteAIProviders,
} from '@/lib/console-access-checks'
import {
  AI_PROVIDER_CREATE_TYPES,
  APPWRITE_PROVIDER_ID,
  getAIProviderTypeInfo,
  type AIProviderCreateType,
} from '@/lib/ai/providers'
import type { Translator } from '@/lib/i18n/translate'
import { useOrganizationScopes, useProject } from '@/lib/react-query/hooks'

/** What the signed-in member may do on a project's AI pages. */
export function useAIAccess(projectId: string | null | undefined) {
  const { project } = useProject(projectId ?? undefined)
  const { features } = useConsoleProfile()
  const { access, isLoading } = useOrganizationScopes(project?.teamId)
  const tabs = useMemo(
    () => AI_TABS.filter((tab) => canAccessAITab(access, features, tab)),
    [access, features],
  )

  return {
    /** Until the scopes are known, everything below is allowed. */
    isLoading: !project || isLoading,
    /** List providers and their models. */
    canSeeProviders: canSeeAIProviders(access, features),
    /** Create, update and delete providers. */
    canWriteProviders: canWriteAIProviders(access, features),
    /** List guardrails. */
    canSeeGuardrails: canSeeAIGuardrails(access, features),
    /** Create, update and delete guardrails. */
    canWriteGuardrails: canWriteAIGuardrails(access, features),
    /** Open the project's API keys page. */
    canSeeApiKeys: canSeeProjectNavItem(access, features, 'api-keys'),
    /** Open the project's functions. */
    canSeeFunctions: canSeeProjectNavItem(access, features, 'functions'),
    /** Open the project's sites. */
    canSeeSites: canSeeProjectNavItem(access, features, 'sites'),
    /** List generations. */
    canSeeGenerations: canSeeAIGenerations(access, features),
    /** Create and delete generations. */
    canCreateGenerations: canWriteAIGenerations(access, features),
    /** The AI tabs the member can open, in tab order. */
    tabs,
    /** Update the project's AI data policy. */
    canWriteDataPolicy: canWriteAIDataPolicy(access, features),
  }
}

/**
 * The type a provider is updated through: each type has its own update route.
 * Null for `appwrite`, which is read-only.
 */
export function getProviderUpdateType(
  provider: Pick<Models.AiProvider, 'provider'>,
): AIProviderCreateType | null {
  return (
    AI_PROVIDER_CREATE_TYPES.find((type) => type === provider.provider) ?? null
  )
}

export function isAppwriteProvider(providerId: string | null | undefined) {
  return providerId === APPWRITE_PROVIDER_ID
}

/**
 * Name of a provider's type: the company or service the key belongs to. Those
 * are proper nouns. Only `custom` is a word, so only it is translated.
 */
export function getProviderTypeName(type: string, t: Translator): string {
  const info = getAIProviderTypeInfo(type)
  return info.id === 'custom' ? t('Custom') : info.name
}
