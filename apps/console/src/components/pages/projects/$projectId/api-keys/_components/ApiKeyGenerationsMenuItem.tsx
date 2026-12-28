import { apiKeyFilter } from '@/lib/ai/generation-links'
import { ViewGenerationsMenuItem } from '../../shared/ViewGenerations'

/** Link to the AI generations of an API key, for one that may create them. */
export function ApiKeyGenerationsMenuItem({
  projectId,
  apiKey,
  menu,
}: {
  projectId: string
  apiKey: { id: string; scopes?: string[] }
  menu?: 'dropdown' | 'context'
}) {
  if (!apiKey.scopes?.includes('ai.generations.write')) return null
  return (
    <ViewGenerationsMenuItem
      projectId={projectId}
      filters={[apiKeyFilter(apiKey.id)]}
      menu={menu}
    />
  )
}
