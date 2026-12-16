import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { GatewayProviderCreateType } from '@/lib/appwrite/gateway'
import {
  canWriteAIGenerations,
  canWriteGatewayProviders,
} from '@/lib/console-access-checks'
import {
  APPWRITE_PROVIDER_ID,
  getGatewayProviderTypeInfo,
} from '@/lib/gateway/providers'
import type { Translator } from '@/lib/i18n/translate'
import { useOrganizationScopes, useProject } from '@/lib/react-query/hooks'

/** What the signed-in member may do on a project's Gateway pages. */
export function useGatewayAccess(projectId: string | null | undefined) {
  const { project } = useProject(projectId ?? undefined)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)

  return {
    features,
    /** Create, update and delete providers. */
    canWriteProviders: canWriteGatewayProviders(access, features),
    /** Create generations, on the AI page the Gateway links to. */
    canCreateGenerations: canWriteAIGenerations(access, features),
  }
}

/**
 * The type a provider is updated through: each type has its own update route.
 * Null for `appwrite`, which is read-only.
 */
export function getProviderUpdateType(provider: {
  provider: string
}): GatewayProviderCreateType | null {
  switch (provider.provider) {
    case 'openai':
    case 'anthropic':
    case 'gemini':
    case 'openrouter':
    case 'custom':
      return provider.provider
    default:
      return null
  }
}

export function isAppwriteProvider(providerId: string | null | undefined) {
  return providerId === APPWRITE_PROVIDER_ID
}

/**
 * Name of a provider's type: the company or service the key belongs to. Those
 * are proper nouns. Only `custom` is a word, so only it is translated.
 */
export function getProviderTypeName(type: string, t: Translator): string {
  const info = getGatewayProviderTypeInfo(type)
  return info.id === 'custom' ? t('Custom') : info.name
}
