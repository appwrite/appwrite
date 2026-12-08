import { useEffect, useMemo, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { ChevronDown, Copy, ExternalLink, Plug, Settings } from 'lucide-react'
import { toast } from 'sonner'
import { CodeSnippetCopyButton } from '@/components/global/shared/CodeSnippetCopyButton'
import { ConnectCodePanel } from '@/components/global/shared/ConnectCodeExample'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  MCP_SELF_HOSTED_DOCS_URL,
  MCP_SERVER_URL,
  openMcpInstallUrl,
} from '@/lib/config/mcp'
import { useT } from '@/lib/i18n/translate'
import {
  buildConnectMcpPrompt,
  hasAccountMcpAgentConnected,
} from '@/lib/mcp-adoption'
import {
  AGENT_GROUPS,
  type Agent,
  type AgentId,
  type AgentSetupCode,
  getAgentSetup,
  getAgents,
} from '@/lib/mcp-setup'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import {
  accountConsentsQueryOptions,
  useAccountConnectedApps,
} from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'

/**
 * Which agents the account has connected. Polls the consents (one list call)
 * until one appears, so the page flips as soon as the agent signs in, then
 * resolves the clients to mark them by name. Only known clients mark an
 * agent: other apps signed in with Appwrite are not agents. Cloud only:
 * self-hosted signs in with an API key, which leaves no consent.
 */
function useAgentConnections(enabled: boolean) {
  const consents = useQuery({
    ...accountConsentsQueryOptions(),
    enabled,
    refetchOnWindowFocus: true,
    refetchInterval: (query) =>
      hasAccountMcpAgentConnected(query.state.data) ? false : 5000,
  })
  const connected = hasAccountMcpAgentConnected(consents.data)
  const apps = useAccountConnectedApps({ enabled: enabled && connected })

  // Cached clients from an earlier visit miss the ones connected since:
  // refetch once for each consent count they disagree on.
  const consentCount = consents.data?.length
  const { data: appsData, refetch: refetchApps } = apps
  const syncedCount = useRef<number | undefined>(undefined)
  useEffect(() => {
    if (!appsData || consentCount === undefined) return
    if (appsData.total === consentCount) return
    if (syncedCount.current === consentCount) return
    syncedCount.current = consentCount
    void refetchApps()
  }, [appsData, consentCount, refetchApps])

  // Known clients share their id with the agent they mark; the console
  // Agent's own id matches none.
  const connectedIds = useMemo(
    () =>
      new Set((appsData?.groups ?? []).map((group) => group.knownClient?.id)),
    [appsData],
  )

  return connectedIds
}

function AgentIcon({ agent, className }: { agent: Agent; className?: string }) {
  if (!agent.iconPath) {
    return (
      <Plug
        className={cn('shrink-0 text-muted-foreground', className)}
        aria-hidden
      />
    )
  }
  return (
    <img
      src={agent.iconPath}
      alt=""
      aria-hidden
      className={cn('shrink-0', PUBLIC_ICON_MUTED_CLASSES, className)}
    />
  )
}

/** Setup text marks commands, paths and names with backticks. */
function SetupText({ text }: { text: string }) {
  return (
    <>
      {text.split('`').map((part, index) =>
        index % 2 === 1 ? (
          <code
            key={index}
            dir="ltr"
            className="rounded bg-muted px-1 py-0.5 font-mono text-[12px] text-foreground"
          >
            {part}
          </code>
        ) : (
          part
        ),
      )}
    </>
  )
}

function SetupCode({ code, language }: AgentSetupCode) {
  return (
    <div
      dir="ltr"
      className="flex items-start overflow-hidden rounded-lg border border-border bg-muted/20"
    >
      <ConnectCodePanel
        code={code}
        language={language}
        headless
        wrapLines
        className="min-w-0"
      />
      <span className="m-1.5 shrink-0" {...analyticsAttrs('agents-copy-setup')}>
        <CodeSnippetCopyButton content={code} />
      </span>
    </div>
  )
}

function AgentPane({
  agent,
  connected,
  projectId,
  projectName,
  endpoint,
}: {
  agent: Agent
  connected: boolean
  projectId: string
  projectName: string
  endpoint: string
}) {
  const t = useT()
  const { isSelfHosted } = useConsoleProfile()
  const [open, setOpen] = useState(false)
  const setup = getAgentSetup(agent.id, t, {
    selfHosted: isSelfHosted,
    projectId,
    endpoint,
  })
  const name = agent.id === 'other' ? t(agent.name) : agent.name
  const { main } = setup

  const copySetupPrompt = async () => {
    try {
      await navigator.clipboard.writeText(
        buildConnectMcpPrompt({ projectId, projectName, endpoint }),
      )
      toast.success(t('Prompt copied to clipboard'))
    } catch {
      toast.error(t('Failed to copy prompt'))
    }
  }

  return (
    <div className="flex min-w-0 flex-col gap-5 p-5 @[720px]:p-6">
      <div className="flex items-start gap-3">
        <div className="grid h-10 w-10 shrink-0 place-items-center rounded-lg border border-border bg-muted/40">
          <AgentIcon agent={agent} className="h-5 w-5" />
        </div>
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-[15px] font-semibold text-foreground">
              {name}
            </h3>
            {connected ? (
              <Badge variant="success" className="text-[10px]">
                {t('Connected')}
              </Badge>
            ) : null}
          </div>
          <p className="text-[13px] leading-relaxed text-muted-foreground">
            <SetupText text={setup.lead} />
          </p>
        </div>
        {connected ? (
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                asChild
                variant="ghost"
                size="icon"
                className="mt-1 h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground"
              >
                <Link
                  to="/account/applications"
                  aria-label={t('Manage connection')}
                >
                  <Settings className="h-4 w-4" aria-hidden />
                </Link>
              </Button>
            </TooltipTrigger>
            <TooltipContent className="text-[12px]">
              {t('Manage connection')}
            </TooltipContent>
          </Tooltip>
        ) : null}
      </div>

      <div className="space-y-3">
        {main.kind === 'link' ? (
          <Button
            type="button"
            variant="outline"
            className="h-9 gap-2 px-4 text-[13px]"
            onClick={() => openMcpInstallUrl(main.href)}
            {...analyticsAttrs('agents-install-link')}
          >
            <AgentIcon agent={agent} className="h-4 w-4" />
            {main.label}
            <ExternalLink className="h-3.5 w-3.5 text-muted-foreground" />
          </Button>
        ) : (
          <SetupCode code={main.code} language={main.language} />
        )}
        <p className="text-[13px] leading-relaxed text-muted-foreground">
          <SetupText text={setup.then} />
          {setup.needsApiKey ? (
            <>
              {' '}
              <Link
                to="/projects/$projectId/api-keys"
                params={{ projectId }}
                className="font-medium text-foreground underline-offset-2 hover:underline"
              >
                {t('Create API key')}
              </Link>
            </>
          ) : null}
        </p>
      </div>

      <div>
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen((value) => !value)}
          className="inline-flex cursor-pointer items-center gap-1 text-[13px] font-medium text-muted-foreground hover:text-foreground"
        >
          <ChevronDown
            className={cn(
              'h-3.5 w-3.5 transition-transform',
              open && 'rotate-180',
            )}
            aria-hidden
          />
          {t('More ways and details')}
        </button>
        {open ? (
          <div className="mt-4 space-y-5">
            {setup.more.map((step) => (
              <div key={step.code} className="space-y-2">
                <p className="text-[13px] leading-relaxed text-muted-foreground">
                  <SetupText text={step.text} />
                </p>
                <SetupCode code={step.code} language={step.language} />
              </div>
            ))}
            {isSelfHosted ? null : (
              <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-6 gap-y-2 text-[13px]">
                <dt className="text-muted-foreground">{t('Server URL')}</dt>
                <dd
                  className="min-w-0 truncate font-mono text-[12px] text-foreground"
                  dir="ltr"
                >
                  {MCP_SERVER_URL}
                </dd>
                <dt className="text-muted-foreground">{t('Sign-in')}</dt>
                <dd className="text-foreground">
                  {t(
                    'Your Appwrite account, through your browser. No API key needed.',
                  )}
                </dd>
              </dl>
            )}
            {isSelfHosted ? (
              <a
                href={MCP_SELF_HOSTED_DOCS_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 text-[13px] font-medium text-foreground underline-offset-2 hover:underline"
              >
                {t('Read the self-hosted MCP guide')}
                <ExternalLink className="h-3.5 w-3.5 text-muted-foreground" />
              </a>
            ) : (
              <DocsRouteLink
                href={agent.docsPath}
                className="inline-flex items-center gap-1 text-[13px] font-medium text-foreground underline-offset-2 hover:underline"
              >
                {agent.id === 'other'
                  ? t('Read the MCP server docs')
                  : t('Read the {agent} guide').replace('{agent}', name)}
              </DocsRouteLink>
            )}
          </div>
        ) : null}
      </div>

      {!isSelfHosted && agent.codes ? (
        <div className="flex flex-col gap-3 border-t border-border pt-5 @[560px]:flex-row @[560px]:items-center @[560px]:justify-between">
          <p className="text-[13px] leading-relaxed text-muted-foreground">
            {t(
              'Or let your agent set it up: copy a prompt that installs Appwrite MCP, the CLI and the SDK for this project.',
            )}
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 shrink-0 gap-1.5 text-[12px]"
            onClick={() => void copySetupPrompt()}
            {...analyticsAttrs('copy-connect-agent-mcp-prompt')}
          >
            <Copy className="h-3.5 w-3.5" />
            {t('Copy setup prompt')}
          </Button>
        </div>
      ) : null}
    </div>
  )
}

/**
 * Connect an agent to Appwrite MCP: the agents grouped beside the selected
 * one's setup, marking the ones the account has connected as they sign in.
 */
export function AgentSetup({
  projectId,
  projectName,
  endpoint,
}: {
  projectId: string
  projectName: string
  endpoint: string
}) {
  const t = useT()
  const { features, isSelfHosted } = useConsoleProfile()
  const search = useSearch({ from: '/_public/projects/$projectId/agents' })
  const navigate = useNavigate({ from: '/projects/$projectId/agents' })
  const connectedIds = useAgentConnections(
    features.accountApplications && !isSelfHosted,
  )

  const agents = getAgents(isSelfHosted)
  const selected =
    agents.find((agent) => agent.id === search.agent) ?? agents[0]
  const select = (id: AgentId) => {
    void navigate({
      search: (prev) => ({ ...prev, agent: id }),
      replace: true,
      resetScroll: false,
    })
  }

  return (
    <section className="space-y-4">
      <div className="max-w-2xl space-y-1">
        <h2 className="text-[17px] font-semibold tracking-tight text-foreground">
          {t('Connect your agent')}
        </h2>
        <p className="text-[13px] leading-relaxed text-pretty text-muted-foreground">
          {isSelfHosted
            ? t(
                'Run Appwrite MCP on your machine with an API key from this project, and your agent can work with it.',
              )
            : t(
                'Add Appwrite MCP to your agent. It signs in with your Appwrite account, no API key needed.',
              )}
        </p>
      </div>

      <div className="@container overflow-hidden rounded-xl border border-border bg-card/50">
        <div className="grid @[720px]:grid-cols-[13.5rem_minmax(0,1fr)]">
          <nav
            aria-label={t('Agents')}
            className="flex gap-1 overflow-x-auto border-b border-border p-2 @[720px]:flex-col @[720px]:gap-4 @[720px]:overflow-visible @[720px]:border-e @[720px]:border-b-0 @[720px]:p-3"
          >
            {AGENT_GROUPS.map((group) => {
              const inGroup = agents.filter((agent) => agent.group === group)
              if (inGroup.length === 0) return null
              return (
                <div
                  key={group}
                  className="contents @[720px]:block @[720px]:space-y-0.5"
                >
                  <p className="hidden px-2 pb-1 text-[11px] font-medium text-muted-foreground @[720px]:block">
                    {t(group)}
                  </p>
                  {inGroup.map((agent) => {
                    const isSelected = agent.id === selected.id
                    return (
                      <button
                        key={agent.id}
                        type="button"
                        aria-current={isSelected ? 'true' : undefined}
                        onClick={() => select(agent.id)}
                        className={cn(
                          'flex h-8 shrink-0 cursor-pointer items-center gap-2 rounded-md px-2 text-[13px] whitespace-nowrap transition-colors @[720px]:w-full',
                          isSelected
                            ? 'bg-muted text-foreground'
                            : 'text-muted-foreground hover:bg-muted/50 hover:text-foreground',
                        )}
                        {...analyticsAttrs('agents-select-agent')}
                      >
                        <AgentIcon agent={agent} className="h-4 w-4" />
                        <span className="min-w-0 flex-1 truncate text-start">
                          {agent.id === 'other' ? t(agent.name) : agent.name}
                        </span>
                        {connectedIds.has(agent.id) ? (
                          <span
                            className="h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500"
                            title={t('Connected')}
                          />
                        ) : null}
                      </button>
                    )
                  })}
                </div>
              )
            })}
          </nav>
          <AgentPane
            key={selected.id}
            agent={selected}
            connected={connectedIds.has(selected.id)}
            projectId={projectId}
            projectName={projectName}
            endpoint={endpoint}
          />
        </div>
      </div>
    </section>
  )
}
