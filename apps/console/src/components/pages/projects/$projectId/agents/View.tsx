import { useMemo, useState } from 'react'
import { useParams } from '@tanstack/react-router'
import { Check, Copy } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { AgentSetup } from '@/components/pages/projects/$projectId/agents/_components/AgentSetup'
import { TryPrompts } from '@/components/pages/projects/$projectId/agents/_components/TryPrompts'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { formatApiEndpointDisplay, getApiEndpoint } from '@/lib/appwrite/sdk'
import { canShowAgentMcpConnectCta } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { useOrganizationScopes, useProject } from '@/lib/react-query/hooks'

function ProjectIdEndpointChips({
  projectId,
  endpoint,
}: {
  projectId: string
  endpoint: string
}) {
  const t = useT()
  const [copiedField, setCopiedField] = useState<string | null>(null)
  const endpointDisplay = formatApiEndpointDisplay(endpoint)

  const copyToClipboard = (text: string, field: string) => {
    void navigator.clipboard.writeText(text)
    setCopiedField(field)
    window.setTimeout(() => setCopiedField(null), 2000)
  }

  return (
    <TooltipProvider delayDuration={0}>
      <div className="flex items-center gap-2 overflow-hidden">
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={() => copyToClipboard(projectId, 'projectId')}
              className="flex min-w-0 cursor-pointer items-center gap-1.5 rounded-md bg-muted/50 px-2.5 py-1.5 font-mono text-[12px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            >
              <span className="max-w-[120px] truncate sm:max-w-[180px]">
                {projectId}
              </span>
              {copiedField === 'projectId' ? (
                <Check className="h-3 w-3 shrink-0 text-emerald-500" />
              ) : (
                <Copy className="h-3 w-3 shrink-0" />
              )}
            </button>
          </TooltipTrigger>
          <TooltipContent side="bottom">
            <p>{t('Copy project ID')}</p>
          </TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={() => copyToClipboard(endpoint, 'endpoint')}
              className="flex min-w-0 cursor-pointer items-center gap-1.5 rounded-md bg-muted/50 px-2.5 py-1.5 font-mono text-[12px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            >
              <span className="max-w-[100px] truncate sm:max-w-[160px]">
                {endpointDisplay}
              </span>
              {copiedField === 'endpoint' ? (
                <Check className="h-3 w-3 shrink-0 text-emerald-500" />
              ) : (
                <Copy className="h-3 w-3 shrink-0" />
              )}
            </button>
          </TooltipTrigger>
          <TooltipContent side="bottom">
            <p>{t('Copy API endpoint')}</p>
          </TooltipContent>
        </Tooltip>
      </div>
    </TooltipProvider>
  )
}

/**
 * Set up an agent with Appwrite MCP for this project, then try prompts that
 * show what it can do here.
 */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const { isAuthenticated } = useAuth()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )

  if (
    !projectId ||
    !isAuthenticated ||
    !canShowAgentMcpConnectCta(access, features)
  ) {
    return null
  }

  const projectName = project?.name ?? projectId

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="legacy-theme-header">
        <div className="mx-auto flex w-full max-w-7xl items-center justify-between gap-4 px-4 py-4 sm:px-6">
          <h1 className="min-w-0 truncate text-[17px] font-medium text-foreground">
            {t('Agents')}
          </h1>
          <ProjectIdEndpointChips projectId={projectId} endpoint={endpoint} />
        </div>
        <div className="border-b border-border" />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-7xl space-y-12 px-4 py-6 sm:px-6 sm:py-8">
          <AgentSetup
            projectId={projectId}
            projectName={projectName}
            endpoint={endpoint}
          />
          <TryPrompts projectId={projectId} projectName={projectName} />
        </div>
      </div>
    </div>
  )
}
