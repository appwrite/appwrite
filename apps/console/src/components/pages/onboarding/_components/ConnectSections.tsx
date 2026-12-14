import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import {
  Check,
  Copy,
  Download,
  Eye,
  EyeOff,
  KeyRound,
  LoaderCircle,
  Plug,
} from 'lucide-react'
import { toast } from 'sonner'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { ApiKeyDrawer } from '@/components/pages/projects/$projectId/api-keys/ApiKeyDrawer'
import {
  getCloudMcpTools,
  type McpToolConfig,
  type McpToolId,
} from '@/components/pages/projects/$projectId/shared/MCPSection'
import { ConnectSdkSelectors } from '@/components/pages/projects/$projectId/shared/ConnectSdkSelectors'
import {
  useConnectSdkSelection,
  type ConnectSdkSelection,
} from '@/components/pages/projects/$projectId/shared/connect-sdks'
import { getInstallInstructions } from '@/components/pages/projects/$projectId/shared/connect-snippets'
import { Button } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { MCP_EDITOR_CONFIG_SNIPPET, openMcpInstallUrl } from '@/lib/config/mcp'
import { useT } from '@/lib/i18n/translate'
import { hasAccountMcpAgentConnected } from '@/lib/mcp-adoption'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import { accountConsentsQueryOptions } from '@/lib/react-query/hooks/account-applications'
import { useCreateApiKey } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  DEFAULT_ONBOARDING_PROMPT_PLATFORM,
  fillOnboardingPrompt,
  getOnboardingPromptLaunch,
  ONBOARDING_FIRST_PROMPTS,
  ONBOARDING_OTHER_PROMPT_PLATFORM,
  ONBOARDING_PROMPT_PLATFORMS,
  pickOnboardingFirstPrompt,
} from '@/lib/onboarding/connect'
import {
  ONBOARDING_EVENTS,
  type OnboardingTrack,
} from '@/lib/onboarding/analytics'
import {
  buildOnboardingFirstRequest,
  getOnboardingInstallOverride,
} from '@/lib/onboarding/first-request'
import {
  ONBOARDING_ACTIVATION_REWARD_CREDITS,
  type OnboardingRewardId,
} from '@/lib/onboarding/rewards'
import { createSimulatedApiKeySecret } from '@/lib/onboarding/simulation'
import { PendingCreditTag, type ActivationCredits } from './Credits'
import { ONBOARDING_MONO_LABEL_CLASS } from './OnboardingShell'
import { PromptPlatformPicker } from './PromptPlatformPicker'

/** The project the connect step targets (real, simulated, or none yet). */
export type OnboardingConnectProject = {
  id: string
  name: string
  endpoint: string
} | null

const PROJECT_ID_PLACEHOLDER = '<PROJECT_ID>'

/** MCP clients the Connect dialog offers that onboarding leaves out. */
const ONBOARDING_HIDDEN_MCP_TOOLS: readonly McpToolId[] = [
  'chatgpt',
  'claude-desktop',
  'vscode',
]

/** An MCP client tab; `other` is the generic remote server config. */
type OnboardingMcpTool = Omit<McpToolConfig, 'id' | 'iconPath'> & {
  id: McpToolId | 'other'
  iconPath?: string
}

function Section({
  title,
  description,
  aside,
  children,
}: {
  title: ReactNode
  description?: ReactNode
  aside?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="space-y-3">
      <div className="flex items-end justify-between gap-4">
        <div className="min-w-0 space-y-1">
          <h2 className="text-[17px] font-semibold tracking-tight text-foreground">
            {title}
          </h2>
          {description ? (
            <p className="text-[13px] leading-relaxed text-muted-foreground">
              {description}
            </p>
          ) : null}
        </div>
        {aside ? <div className="shrink-0">{aside}</div> : null}
      </div>
      {children}
    </section>
  )
}

/** Waiting for something to happen, or done. */
function LiveStatus({
  done,
  doneLabel,
  waitingLabel,
}: {
  done: boolean
  doneLabel: string
  waitingLabel: string
}) {
  return (
    <span
      role="status"
      className={cn(
        'inline-flex items-center gap-1.5 rounded-md border px-2 py-1',
        ONBOARDING_MONO_LABEL_CLASS,
        done
          ? 'border-emerald-500/30 text-emerald-700 dark:border-emerald-400/30 dark:text-emerald-400'
          : 'border-border text-muted-foreground',
      )}
    >
      {done ? (
        <Check className="h-3 w-3" />
      ) : (
        <LoaderCircle className="h-3 w-3 animate-spin" />
      )}
      {done ? doneLabel : waitingLabel}
    </span>
  )
}

function McpStatus({ connected }: { connected: boolean }) {
  const t = useT()
  return (
    <LiveStatus
      done={connected}
      doneLabel={t('Connected')}
      waitingLabel={t('Waiting for your agent')}
    />
  )
}

function RequestStatus({ received }: { received: boolean }) {
  const t = useT()
  return (
    <LiveStatus
      done={received}
      doneLabel={t('Request received')}
      waitingLabel={t('Waiting for your first request')}
    />
  )
}

/** A section's status, with the credits it earns beside it when offered. */
function SectionAside({
  credits,
  rewardId,
  children,
}: {
  credits: ActivationCredits | null
  rewardId: OnboardingRewardId
  children?: ReactNode
}) {
  if (!credits) return children ?? null
  return (
    <div className="flex items-center gap-3">
      <PendingCreditTag
        amount={ONBOARDING_ACTIVATION_REWARD_CREDITS}
        claimed={credits.claimed.includes(rewardId)}
      />
      {children}
    </div>
  )
}

/** Marks where the framework goes, so the picker can take its place. */
const PROMPT_FRAMEWORK_SLOT = '\u0001'

/**
 * Agent path: MCP install per client (with a live connected status), and a
 * first prompt per app idea, for the platform picked in its text.
 */
export function AgentPath({
  project,
  building,
  track,
  simulatedConnected,
  credits,
}: {
  project: OnboardingConnectProject
  /** "What are you building?" answers; the first prompt opens on a match. */
  building: readonly string[]
  track: OnboardingTrack
  /** Debug simulation answer; live accounts poll their OAuth consents. */
  simulatedConnected: boolean | null
  credits: ActivationCredits | null
}) {
  const t = useT()
  // Analytics and Videos join the first prompts once they launch.
  const { features } = useConsoleProfile()
  const tools = useMemo<OnboardingMcpTool[]>(
    () => [
      ...getCloudMcpTools(t).filter(
        (tool) => !ONBOARDING_HIDDEN_MCP_TOOLS.includes(tool.id),
      ),
      {
        id: 'other',
        name: t('Other'),
        language: 'json',
        code: JSON.stringify(MCP_EDITOR_CONFIG_SNIPPET, null, 2),
      },
    ],
    [t],
  )
  const [toolId, setToolId] = useState(tools[0]!.id)
  const tool = tools.find((item) => item.id === toolId) ?? tools[0]!
  const [promptId, setPromptId] = useState(
    () => pickOnboardingFirstPrompt(building).id,
  )
  const prompt =
    ONBOARDING_FIRST_PROMPTS.find((item) => item.id === promptId) ??
    ONBOARDING_FIRST_PROMPTS[0]!
  const projectName = project?.name ?? t('My first project')
  const [platformId, setPlatformId] = useState<string>(
    DEFAULT_ONBOARDING_PROMPT_PLATFORM,
  )
  const [otherFramework, setOtherFramework] = useState('')
  const platform = ONBOARDING_PROMPT_PLATFORMS.find(
    (item) => item.id === platformId,
  )
  const otherName = otherFramework.trim()
  const promptTemplate = t(prompt.template)
  const platformPhrase = t(
    platform?.phrase ?? ONBOARDING_OTHER_PROMPT_PLATFORM.phrase,
  )
  const promptSentences = {
    launch: t(getOnboardingPromptLaunch(prompt, platform?.kind ?? 'web')),
    analytics: features.analytics ? t(prompt.analytics) : null,
    videos: prompt.videos ? t(prompt.videos) : null,
  }
  // What Copy puts on the clipboard: the framework by name, or the agent's
  // pick when "Other" was left empty.
  const promptText = fillOnboardingPrompt(promptTemplate, projectName, {
    ...promptSentences,
    platform:
      platform || otherName
        ? platformPhrase.replace('{framework}', platform?.label ?? otherName)
        : t(ONBOARDING_OTHER_PROMPT_PLATFORM.unnamedPhrase),
  })
  // What it shows: the same text, with the picker where the framework goes.
  const [promptBefore = '', promptAfter = ''] = fillOnboardingPrompt(
    promptTemplate,
    projectName,
    {
      ...promptSentences,
      platform: platformPhrase.replace('{framework}', PROMPT_FRAMEWORK_SLOT),
    },
  ).split(PROMPT_FRAMEWORK_SLOT)

  const consentsQuery = useQuery({
    ...accountConsentsQueryOptions(),
    // Consents are Cloud only, so profiles without the Agents page have no status.
    enabled: features.agents && simulatedConnected === null,
    // Poll while waiting, so the status flips as soon as the agent signs in.
    refetchInterval: (query) =>
      hasAccountMcpAgentConnected(query.state.data) ? false : 5000,
  })
  const connected =
    simulatedConnected ?? hasAccountMcpAgentConnected(consentsQuery.data)

  // Only a connection made while the flow is open: one held before it is
  // already connected on the first check.
  const sawDisconnectedRef = useRef(false)
  const connectionTrackedRef = useRef(false)
  useEffect(() => {
    if (simulatedConnected === null && !consentsQuery.isSuccess) return
    if (!connected) {
      sawDisconnectedRef.current = true
      return
    }
    if (sawDisconnectedRef.current && !connectionTrackedRef.current) {
      connectionTrackedRef.current = true
      track(ONBOARDING_EVENTS.agentConnected)
    }
  }, [connected, consentsQuery.isSuccess, simulatedConnected, track])

  return (
    <div className="space-y-10">
      <Section
        title={t('Connect via MCP')}
        description={t(
          'Connect your Appwrite account from your coding agent. It signs in with your browser, so there is no API key to manage.',
        )}
        aside={
          <SectionAside credits={credits} rewardId="mcp">
            {features.agents ? <McpStatus connected={connected} /> : null}
          </SectionAside>
        }
      >
        <ConnectCodeExample
          code={tool.code}
          language={tool.language}
          tabs={tools.map((item) => ({
            id: item.id,
            label: item.name,
            icon: item.iconPath ? (
              <img
                src={item.iconPath}
                alt=""
                className={cn('h-3.5 w-3.5', PUBLIC_ICON_MUTED_CLASSES)}
              />
            ) : (
              <Plug className="h-3.5 w-3.5" />
            ),
          }))}
          activeTabId={tool.id}
          onTabChange={(id) => {
            setToolId(id as typeof toolId)
            track(ONBOARDING_EVENTS.mcpClientSelected, { client: id })
          }}
          selectorAriaLabel={t('Select tool')}
        />
        {tool.installUrl ? (
          <Button
            type="button"
            variant="secondary"
            size="sm"
            className="h-8 gap-1.5 text-[12px]"
            onClick={() => {
              track(ONBOARDING_EVENTS.mcpInstallOpened, { client: tool.id })
              openMcpInstallUrl(tool.installUrl!)
            }}
          >
            <Download className="h-3.5 w-3.5" />
            {t('Install in {app}').replace('{app}', tool.name)}
          </Button>
        ) : null}
      </Section>

      <Section
        title={t('Your first prompt')}
        description={t(
          'Paste one into your agent once it is connected. Each builds a complete app with Appwrite and puts it live.',
        )}
        aside={
          credits ? (
            <SectionAside credits={credits} rewardId="api">
              <RequestStatus received={credits.requestReceived} />
            </SectionAside>
          ) : null
        }
      >
        <ConnectCodeExample
          code={promptText}
          language="plaintext"
          tabs={ONBOARDING_FIRST_PROMPTS.map((item) => ({
            id: item.id,
            label: t(item.label),
          }))}
          activeTabId={prompt.id}
          onTabChange={(id) => {
            setPromptId(id as typeof promptId)
            track(ONBOARDING_EVENTS.promptSelected, { prompt: id })
          }}
          selectorAriaLabel={t('Select an idea')}
          wrapLines
        >
          <p
            className="whitespace-pre-wrap p-4 font-mono text-[12px] leading-[22px] [overflow-wrap:anywhere]"
            style={{ color: 'var(--code-plain)' }}
          >
            {promptBefore}
            <PromptPlatformPicker
              value={platformId}
              other={otherFramework}
              onChange={(id) => {
                setPlatformId(id)
                track(ONBOARDING_EVENTS.promptPlatformSelected, {
                  platform: id,
                })
              }}
              onOtherChange={setOtherFramework}
            />
            {promptAfter}
          </p>
        </ConnectCodeExample>
      </Section>
    </div>
  )
}

function CopyField({ label, value }: { label: string; value: string }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  return (
    <div className="flex min-w-0 items-center gap-3 px-4 py-3">
      <span className="w-24 shrink-0 text-[12px] text-muted-foreground">
        {label}
      </span>
      <code
        dir="ltr"
        className="min-w-0 flex-1 truncate font-mono text-[13px] text-foreground"
      >
        {value}
      </code>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="h-7 w-7 shrink-0"
        aria-label={`${t('Copy')} ${label}`}
        onClick={() => {
          void navigator.clipboard.writeText(value)
          setCopied(true)
          toast.success(t('Copied to clipboard'))
          window.setTimeout(() => setCopied(false), 2000)
        }}
      >
        {copied ? (
          <Check className="h-3.5 w-3.5" />
        ) : (
          <Copy className="h-3.5 w-3.5" />
        )}
      </Button>
    </div>
  )
}

function maskSecret(secret: string): string {
  if (secret.length <= 14) return secret
  return `${secret.slice(0, 13)}****${secret.slice(-4)}`
}

/**
 * SDK path: pick a client platform or server SDK, then the project's endpoint
 * and ID, an API key for server SDKs, the install step, and one copy-paste
 * first request for that SDK.
 */
export function SdkPath({
  project,
  track,
  simulated,
  initialSdk,
  onSdkChange,
  credits,
}: {
  project: OnboardingConnectProject
  track: OnboardingTrack
  simulated: boolean
  /** Platform picked earlier in the flow. */
  initialSdk: string | null
  onSdkChange: (sdk: string) => void
  credits: ActivationCredits | null
}) {
  const t = useT()
  const sdk = useConnectSdkSelection(initialSdk ?? 'web')
  const createKey = useCreateApiKey(simulated ? null : (project?.id ?? null))
  const [drawerOpen, setDrawerOpen] = useState(false)
  const [secret, setSecret] = useState<string | null>(null)
  const [revealed, setRevealed] = useState(false)
  const [copiedField, setCopiedField] = useState<string | null>(null)

  const endpoint = project?.endpoint ?? ''
  const projectId = project?.id ?? PROJECT_ID_PLACEHOLDER

  // A platform picked here is saved and recorded.
  const selection: ConnectSdkSelection = {
    ...sdk,
    setPlatformId: (next) => {
      const id = typeof next === 'function' ? next(sdk.platformId) : next
      sdk.setPlatformId(id)
      onSdkChange(id)
      track(ONBOARDING_EVENTS.sdkSelected, { sdk: id })
    },
  }

  const install = useMemo(() => {
    const steps = getInstallInstructions(sdk.sdkId, sdk.packageManagerId)
    const override = getOnboardingInstallOverride(sdk.sdkId)
    return override
      ? {
          ...steps,
          options: [
            { label: 'Terminal', code: override, language: 'bash' as const },
          ],
        }
      : steps
  }, [sdk.sdkId, sdk.packageManagerId])

  const request = useMemo(
    () =>
      buildOnboardingFirstRequest(sdk.sdkId, {
        endpoint,
        projectId,
        apiKey: secret,
        packageManagerId: sdk.packageManagerId,
      }),
    [sdk.sdkId, sdk.packageManagerId, endpoint, projectId, secret],
  )

  const handleCreateKey = (data: {
    name: string
    scopes?: string[]
    expire?: string
  }) => {
    if (simulated) {
      setSecret(createSimulatedApiKeySecret())
      toast.success(t('API key created successfully'))
      track(ONBOARDING_EVENTS.apiKeyCreated)
      return
    }
    createKey.mutate(data, {
      onSuccess: (created) => {
        toast.success(t('API key created successfully'))
        track(ONBOARDING_EVENTS.apiKeyCreated)
        if (created?.secret) setSecret(created.secret)
        else setDrawerOpen(false)
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error, t('Failed to create API key')))
      },
    })
  }

  return (
    <div className="space-y-10">
      <Section
        title={t('Choose your SDK')}
        description={t(
          'Pick what you build with. Everything below follows your choice.',
        )}
      >
        <div className="flex flex-wrap items-end gap-4">
          <ConnectSdkSelectors selection={selection} withFrameworks={false} />
        </div>
      </Section>

      <Section
        title={t('Your project')}
        description={t('Your app connects to Appwrite with these two values.')}
      >
        <div className="divide-y divide-border overflow-hidden rounded-xl border border-border bg-muted/20">
          <CopyField label={t('API endpoint')} value={endpoint} />
          <CopyField label={t('Project ID')} value={projectId} />
        </div>
      </Section>

      {sdk.isServer ? (
        <Section
          title={t('Your API key')}
          description={t(
            'Server SDKs use a key. Pick its scopes when you create it, and keep it out of client code.',
          )}
        >
          {secret ? (
            <div className="flex items-center gap-3 rounded-xl border border-border bg-muted/20 px-4 py-3">
              <KeyRound className="h-4 w-4 shrink-0 text-muted-foreground" />
              <code
                dir="ltr"
                className="min-w-0 flex-1 truncate font-mono text-[13px] text-foreground"
              >
                {revealed ? secret : maskSecret(secret)}
              </code>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-7 w-7 shrink-0"
                aria-label={revealed ? t('Hide key') : t('Show key')}
                onClick={() => setRevealed((value) => !value)}
              >
                {revealed ? (
                  <EyeOff className="h-3.5 w-3.5" />
                ) : (
                  <Eye className="h-3.5 w-3.5" />
                )}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-7 w-7 shrink-0"
                aria-label={t('Copy key')}
                onClick={() => {
                  void navigator.clipboard.writeText(secret)
                  toast.success(t('Copied to clipboard'))
                }}
              >
                <Copy className="h-3.5 w-3.5" />
              </Button>
            </div>
          ) : (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-border px-4 py-3">
              <p className="text-[13px] text-muted-foreground">
                {project
                  ? t(
                      'No key yet. Create one to call the API from your server.',
                    )
                  : t('Create a project first to get an API key.')}
              </p>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                className="h-8 gap-1.5 text-[12px]"
                disabled={!project}
                onClick={() => setDrawerOpen(true)}
              >
                <KeyRound className="h-3.5 w-3.5" />
                {t('Create API key')}
              </Button>
            </div>
          )}
        </Section>
      ) : null}

      <Section title={t(install.title)}>
        <div className="space-y-3">
          {install.options.map((option) => (
            <CodeBlock
              key={option.label}
              code={option.code}
              language={option.language ?? 'plaintext'}
              label={t(option.label)}
              showCopy
            />
          ))}
        </div>
      </Section>

      <Section
        title={t('Your first request')}
        description={
          sdk.isServer
            ? t('Run this to create your first database.')
            : t('Run this in your app to check that it reaches Appwrite.')
        }
        aside={
          credits ? (
            <SectionAside credits={credits} rewardId="api">
              <RequestStatus received={credits.requestReceived} />
            </SectionAside>
          ) : null
        }
      >
        <CodeBlock
          code={request.code}
          language={request.language}
          label={request.file}
          showCopy
        />
      </Section>

      <ApiKeyDrawer
        open={drawerOpen}
        onOpenChange={setDrawerOpen}
        onSubmit={handleCreateKey}
        isLoading={createKey.isPending}
        createdKeySecret={drawerOpen ? secret : null}
        onCopy={(text, field) => {
          void navigator.clipboard.writeText(text)
          setCopiedField(field)
          window.setTimeout(() => setCopiedField(null), 2000)
        }}
        copiedField={copiedField}
        initialName={t('SDK')}
      />
    </div>
  )
}
