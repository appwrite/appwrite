/**
 * Connect to your project – simplified modal for project credentials and SDK setup.
 * Adapted from Supabase-style connect flow; tailored to Appwrite (endpoint, project ID, API keys).
 */

import { useState, useMemo, useEffect, useCallback } from 'react'
import { Check, Copy, ExternalLink, Key, Plus } from 'lucide-react'
import { useNavigate } from '@tanstack/react-router'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'

import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  useConnectProjectTab,
  useCreateApiKey,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { toast } from 'sonner'
import { cn } from '@/lib/utils'
import { getApiEndpoint, getBaseEndpoint } from '@/lib/appwrite/sdk'
import {
  environmentCodeMarkers,
  useActiveEnvironmentId,
} from '@/lib/active-environment'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { MCPSection } from '@/components/pages/projects/$projectId/shared/MCPSection'
import { CLISection } from '@/components/pages/projects/$projectId/shared/CLISection'
import { S3ConnectSection } from '@/components/pages/projects/$projectId/shared/S3ConnectSection'
import {
  AIConnectSection,
  type AIConnectPrefill,
} from '@/components/pages/projects/$projectId/shared/AIConnectSection'
import { useProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { TerraformConnectSection } from '@/components/pages/projects/$projectId/shared/TerraformConnectSection'
import {
  ApiKeyDrawer,
  type ApiKeyFormData,
} from '@/components/pages/projects/$projectId/api-keys/ApiKeyDrawer'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import {
  buildConnectSdkPrompt,
  getClientFileIndex,
  getCodeFiles,
  getInstallInstructions,
} from '@/components/pages/projects/$projectId/shared/connect-snippets'
import {
  isKnownPlatform,
  useConnectSdkSelection,
} from '@/components/pages/projects/$projectId/shared/connect-sdks'
import { ConnectSdkSelectors } from '@/components/pages/projects/$projectId/shared/ConnectSdkSelectors'
import { Tabs, TabsContent } from '@/components/ui/tabs'
import { useT } from '@/lib/i18n/translate'
import { getVcsProvider } from '@/lib/vcs/providers'
import {
  APPWRITE_AGENT_SKILLS_INSTALL,
  APPWRITE_AGENT_SKILLS_REPO,
} from '@/lib/seo/agent-discovery'
import { SKILLS_TRY_IT_PROMPTS } from '@/lib/skills-adoption'
import { analyticsAttrs, ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import { canCreateKey } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useAnalytics } from '@/hooks/use-analytics'
import { getErrorMessage } from '@/lib/utils/error-formatting'

const APPWRITE_DOCS_URL = '/docs'
const APPWRITE_SKILLS_DOCS_URL = '/docs/tooling/skills'
const SDK_API_KEY_DEFAULT_NAME = 'SDK'

// This link always points at a GitHub-hosted repo (appwrite/skills),
// not a user-connected VCS installation, so the provider is hardcoded here.
const { Icon: GitHubIcon } = getVcsProvider('github')

export type ConnectProjectTab =
  | 'app'
  | 'cli'
  | 'mcp'
  | 'skills'
  | 'terraform'
  | 's3'
  | 'ai'

const CONNECT_PROJECT_TAB_IDS = [
  'mcp',
  'app',
  'cli',
  'skills',
  'terraform',
  's3',
  'ai',
] as const satisfies readonly ConnectProjectTab[]

export const DEFAULT_CONNECT_PROJECT_TAB: ConnectProjectTab = 'mcp'

interface ConnectProjectProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  /** Optional initial SDK to preselect (e.g. 'web', 'flutter') */
  initialSdk?: string
  /** Which top-level Connect tab to show when the dialog opens */
  initialConnectTab?: ConnectProjectTab
  /** What the AI tab opens on, such as the model of the drawer it was opened from */
  aiPrefill?: AIConnectPrefill | null
}

export function ConnectProject({
  open,
  onOpenChange,
  projectId,
  initialSdk = 'web',
  initialConnectTab = DEFAULT_CONNECT_PROJECT_TAB,
  aiPrefill,
}: ConnectProjectProps) {
  const t = useT()
  const navigate = useNavigate()
  const { track } = useAnalytics()
  const sdk = useConnectSdkSelection(initialSdk)
  const {
    setPlatformId,
    sdkId,
    sdkLabel,
    frameworkId,
    usingId,
    packageManagerId,
    frameworkOptions,
    usingVariants,
    packageManagers,
    isServer,
    runtime,
  } = sdk

  useEffect(() => {
    if (!open) return
    if (isKnownPlatform(initialSdk)) setPlatformId(initialSdk)
  }, [open, initialSdk, setPlatformId])

  const { project } = useProject(projectId)
  const environmentId = useActiveEnvironmentId(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const noCreatePermission = !canCreateKey(access, features)
  const createMutation = useCreateApiKey(projectId)
  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )

  const codeFiles = useMemo(
    () =>
      getCodeFiles(
        sdkId,
        frameworkId,
        usingId,
        runtime,
        endpoint ?? '',
        projectId ?? '',
        packageManagerId,
        environmentId,
      ),
    [
      sdkId,
      frameworkId,
      usingId,
      runtime,
      endpoint,
      projectId,
      packageManagerId,
      environmentId,
    ],
  )
  const [connectTab, setConnectTab] = useState<ConnectProjectTab>(
    DEFAULT_CONNECT_PROJECT_TAB,
  )
  const { account } = useAuth()
  const { setTab: persistConnectTab } = useConnectProjectTab(account)
  // The AI tab shows only where the AI product does: behind its flag, on a plan that has it.
  const { supportsAI } = useProjectSupportsAI(features.ai ? projectId : null)
  const showAITab = features.ai && supportsAI
  const connectTabIds = useMemo(
    () => CONNECT_PROJECT_TAB_IDS.filter((id) => id !== 'ai' || showAITab),
    [showAITab],
  )

  const selectConnectTab = useCallback(
    (tab: ConnectProjectTab) => {
      setConnectTab(tab)
      persistConnectTab(tab)
    },
    [persistConnectTab],
  )

  useEffect(() => {
    if (!open) return
    // A tab saved while it was offered may be hidden now.
    setConnectTab(
      initialConnectTab === 'ai' && !showAITab
        ? DEFAULT_CONNECT_PROJECT_TAB
        : initialConnectTab,
    )
  }, [open, initialConnectTab, showAITab])

  // Each sample opens on the file that creates the Appwrite client.
  const clientFileIndex = getClientFileIndex(codeFiles)
  const [selectedFileIndex, setSelectedFileIndex] = useState(clientFileIndex)
  const [copiedSkillsPrompt, setCopiedSkillsPrompt] = useState<string | null>(
    null,
  )
  const [createDrawerOpen, setCreateDrawerOpen] = useState(false)
  const [createdKeySecret, setCreatedKeySecret] = useState<string | null>(null)
  const [copiedField, setCopiedField] = useState<string | null>(null)
  const [copiedPrompt, setCopiedPrompt] = useState(false)
  useEffect(() => {
    setSelectedFileIndex(clientFileIndex)
  }, [open, sdkId, frameworkId, usingId, runtime, clientFileIndex])
  const selectedFile = codeFiles[selectedFileIndex] ?? codeFiles[0]
  const codeFileTabs = useMemo(
    () =>
      codeFiles.map((file, index) => ({
        id: String(index),
        label: file.label,
      })),
    [codeFiles],
  )
  const installInstructions = useMemo(
    () => getInstallInstructions(sdkId, packageManagerId),
    [sdkId, packageManagerId],
  )

  const frameworkLabel = frameworkOptions.find(
    (fw) => fw.id === frameworkId,
  )?.label
  const usingLabel = usingVariants?.find((v) => v.id === usingId)?.label
  const packageManagerLabel = packageManagers?.find(
    (pm) => pm.id === packageManagerId,
  )?.label

  const connectSdkPrompt = useMemo(
    () =>
      buildConnectSdkPrompt({
        projectId,
        environmentId,
        projectName: project?.name,
        endpoint: endpoint ?? getBaseEndpoint(),
        sdkLabel,
        runtime,
        frameworkLabel:
          frameworkOptions.length > 0 ? frameworkLabel : undefined,
        usingLabel:
          usingVariants && usingVariants.length > 0 ? usingLabel : undefined,
        packageManagerLabel:
          packageManagers && packageManagers.length > 0
            ? packageManagerLabel
            : undefined,
        installTitle: installInstructions.title,
        installOptions: installInstructions.options,
        codeFiles,
      }),
    [
      projectId,
      environmentId,
      project?.name,
      endpoint,
      sdkLabel,
      runtime,
      frameworkOptions.length,
      frameworkLabel,
      usingVariants,
      usingLabel,
      packageManagers,
      packageManagerLabel,
      installInstructions,
      codeFiles,
    ],
  )

  const handleCopyConnectPrompt = async () => {
    try {
      await navigator.clipboard.writeText(connectSdkPrompt)
      track(ANALYTICS_ACTIONS['copy-connect-sdk-prompt'], {
        platform: sdkId,
      })
      setCopiedPrompt(true)
      toast.success(t('Prompt copied to clipboard'))
      setTimeout(() => setCopiedPrompt(false), 2000)
    } catch {
      toast.error(t('Failed to copy prompt'))
    }
  }

  const handleViewApiKeys = () => {
    onOpenChange(false)
    navigate({ to: '/projects/$projectId/api-keys', params: { projectId } })
  }

  const handleCopyKey = (text: string, field: string) => {
    navigator.clipboard.writeText(text)
    setCopiedField(field)
    setTimeout(() => setCopiedField(null), 2000)
  }

  const handleCreateApiKey = (data: ApiKeyFormData) => {
    createMutation.mutate(data, {
      onSuccess: (createdKey) => {
        toast.success(t('API key created successfully'))
        if (createdKey?.secret) {
          setCreatedKeySecret(createdKey.secret)
        } else {
          setCreateDrawerOpen(false)
        }
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error) || t('Failed to create API key'))
      },
    })
  }

  if (!project) return null

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="sm:max-w-6xl h-[70dvh] max-h-[70dvh] p-0 gap-0 flex flex-col overflow-hidden">
          <DialogHeader className="shrink-0 px-6 pt-6 pb-4 text-start">
            <DialogTitle>
              {environmentId
                ? t('Connect to this environment')
                : t('Connect to your project')}
            </DialogTitle>
            {environmentId ? (
              <DialogDescription>
                {t(
                  'Same endpoint and project ID as production. The environment ID is what tells them apart.',
                )}
              </DialogDescription>
            ) : null}
          </DialogHeader>
          <Tabs
            value={connectTab}
            onValueChange={(v) => selectConnectTab(v as ConnectProjectTab)}
            className="min-h-0 flex-1 flex flex-col overflow-hidden"
          >
            <div
              className="shrink-0 flex gap-0 overflow-x-auto border-b border-border px-6"
              role="tablist"
            >
              {connectTabIds.map((tabId) => {
                const isActive = connectTab === tabId
                const label =
                  tabId === 'app'
                    ? 'SDK'
                    : tabId === 'cli'
                      ? 'CLI'
                      : tabId === 'mcp'
                        ? 'MCP'
                        : tabId === 'skills'
                          ? 'Skills'
                          : tabId === 'terraform'
                            ? 'Terraform'
                            : tabId === 'ai'
                              ? 'AI'
                              : 'S3'
                return (
                  <button
                    key={tabId}
                    type="button"
                    role="tab"
                    aria-selected={isActive}
                    {...analyticsAttrs(`connect-tab-${tabId}`)}
                    onClick={() => selectConnectTab(tabId)}
                    className={cn(
                      'relative flex shrink-0 cursor-pointer focus:cursor-pointer focus-visible:cursor-pointer items-center gap-1.5 px-3 py-2.5 text-[13px] font-medium transition-colors rounded-sm',
                      'focus:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset',
                      isActive
                        ? 'text-foreground'
                        : 'text-muted-foreground hover:text-foreground/80',
                    )}
                  >
                    {label}
                    {isActive && (
                      <div className="absolute bottom-0 start-0 end-0 h-[2px] bg-foreground" />
                    )}
                  </button>
                )
              })}
            </div>
            <TabsContent
              value="app"
              className="min-h-0 flex-1 overflow-y-auto px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
            >
              {/* Selectors above grid: SDK (Client + Server), Framework, Package manager */}
              <div className="shrink-0 flex flex-wrap items-end gap-4 pt-4 pb-4 border-b border-border">
                <ConnectSdkSelectors selection={sdk} />
                <div className="ms-auto flex shrink-0 items-end self-end">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-9 gap-1.5 text-[12px]"
                    data-analytics-track="manual"
                    onClick={() => void handleCopyConnectPrompt()}
                  >
                    {copiedPrompt ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {t('Copy prompt')}
                  </Button>
                </div>
              </div>

              <div className="grid grid-cols-[0.9fr_1.4fr] gap-6 pt-4 min-h-0 flex-1">
                {/* Left: install instructions + API keys when server */}
                <div className="space-y-4 min-w-0 min-h-0 overflow-y-auto">
                  <div className="space-y-4">
                    <h4 className="text-[13px] font-semibold text-foreground">
                      {t(installInstructions.title)}
                    </h4>
                    <div className="space-y-4">
                      {installInstructions.options.map((option, i) => (
                        <CodeBlock
                          key={i}
                          code={option.code}
                          language={option.language ?? 'plaintext'}
                          label={t(option.label)}
                          showCopy={true}
                        />
                      ))}
                    </div>
                  </div>
                  {isServer && (
                    <div className="rounded-xl border border-border bg-muted/30 overflow-hidden">
                      <div className="px-4 py-3 border-b border-border">
                        <h4 className="text-[13px] font-semibold text-foreground">
                          {t('API keys')}
                        </h4>
                      </div>
                      <div className="px-4 py-3 space-y-3">
                        <p className="text-[13px] text-muted-foreground">
                          {t(
                            'Server and backend code need an API key with the right scopes. Create and manage keys in your project.',
                          )}
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                          <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            className="h-8 gap-1.5 text-[12px]"
                            onClick={() => setCreateDrawerOpen(true)}
                            disabled={noCreatePermission}
                            title={
                              noCreatePermission
                                ? t(
                                    "You don't have permission to create API keys.",
                                  )
                                : undefined
                            }
                            {...analyticsAttrs('create-api-key')}
                          >
                            <Plus className="h-3.5 w-3.5" />
                            {t('Create API key')}
                          </Button>
                          <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            className="h-8 gap-1.5 text-[12px]"
                            onClick={handleViewApiKeys}
                          >
                            <Key className="h-3.5 w-3.5" />
                            {t('View API keys')}
                          </Button>
                        </div>
                        <DocsRouteLink
                          href={`${APPWRITE_DOCS_URL}/getting-started-for-server`}
                          className="inline-flex items-center gap-1.5 link-neutral text-[13px]"
                        >
                          {t('Server setup guide')}
                          <ExternalLink className="h-3.5 w-3.5" />
                        </DocsRouteLink>
                      </div>
                    </div>
                  )}
                  <DocsRouteLink
                    href={APPWRITE_DOCS_URL}
                    className="inline-flex items-center gap-1.5 link-neutral text-[13px]"
                  >
                    {t('Read the docs')}
                    <ExternalLink className="h-3.5 w-3.5" />
                  </DocsRouteLink>
                </div>
                {/* Right: File-based code examples */}
                <div className="min-w-0 min-h-0 flex flex-col flex-1">
                  {selectedFile && (
                    <ConnectCodeExample
                      code={selectedFile.code}
                      language={selectedFile.language ?? 'plaintext'}
                      highlight={
                        environmentId
                          ? environmentCodeMarkers(environmentId)
                          : undefined
                      }
                      tabs={codeFileTabs}
                      activeTabId={String(selectedFileIndex)}
                      onTabChange={(id) => setSelectedFileIndex(Number(id))}
                      selectorAriaLabel={t('Select file')}
                      fixedHeight="100%"
                      className="flex-1 min-h-0"
                    />
                  )}
                </div>
              </div>
            </TabsContent>
            <TabsContent
              value="cli"
              className="min-h-0 flex-1 overflow-hidden px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
            >
              <CLISection
                endpoint={endpoint ?? getBaseEndpoint()}
                projectId={projectId ?? ''}
                environmentId={environmentId}
                onViewApiKeys={handleViewApiKeys}
                onClose={() => onOpenChange(false)}
              />
            </TabsContent>
            <TabsContent
              value="mcp"
              className="min-h-0 flex-1 overflow-y-auto px-6 pb-4 pt-0 data-[state=inactive]:hidden"
            >
              <MCPSection
                compact
                projectId={projectId}
                projectName={project?.name ?? projectId}
                environmentId={environmentId}
              />
            </TabsContent>
            <TabsContent
              value="skills"
              className="min-h-0 flex-1 overflow-hidden px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
            >
              <div className="flex flex-col gap-4 pt-4 min-h-0 flex-1">
                <div className="shrink-0 space-y-2">
                  <p className="text-[13px] text-muted-foreground">
                    {t(
                      'SDK context for your AI agent: accurate methods, patterns, and best practices. For live project actions like listing users, use MCP.',
                    )}
                  </p>
                  <p className="text-[13px] text-muted-foreground">
                    {t('Skills are available for')}{' '}
                    {[
                      'CLI',
                      'TypeScript',
                      'Dart',
                      '.NET',
                      'Go',
                      'Kotlin',
                      'PHP',
                      'Python',
                      'Ruby',
                      'Swift',
                    ].map((sdk, i) => (
                      <span key={sdk}>
                        <span className="rounded bg-muted/80 px-1.5 py-0.5 text-[12px] font-medium text-muted-foreground">
                          {sdk}
                        </span>
                        {i < 9 ? ', ' : ''}
                      </span>
                    ))}{' '}
                    - {t('pick what you use during setup.')}
                  </p>
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                    <DocsRouteLink
                      href={APPWRITE_SKILLS_DOCS_URL}
                      className="inline-flex items-center gap-1.5 link-neutral text-[13px]"
                    >
                      {t('Docs')}
                      <ExternalLink className="h-3.5 w-3.5" />
                    </DocsRouteLink>
                    <a
                      href={APPWRITE_AGENT_SKILLS_REPO}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="inline-flex items-center gap-1.5 link-neutral text-[13px]"
                    >
                      <GitHubIcon className="h-3.5 w-3.5" />
                      appwrite/skills
                    </a>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-4 min-h-0 flex-1">
                  <div className="min-w-0 rounded-xl border border-border bg-card/50 overflow-y-auto flex flex-col">
                    <div className="px-4 py-2.5 border-b border-border shrink-0">
                      <h4 className="text-[13px] font-semibold text-foreground">
                        {t('1. Install')}
                      </h4>
                      <p className="text-[12px] text-muted-foreground mt-0.5">
                        {t('Run in project root.')}
                      </p>
                    </div>
                    <div className="px-4 py-3 shrink-0">
                      <CodeBlock
                        code={APPWRITE_AGENT_SKILLS_INSTALL}
                        language="bash"
                        label={t('Terminal')}
                        showCopy={true}
                      />
                    </div>
                    <div className="px-4 py-2.5 border-t border-border">
                      <p className="text-[12px] font-medium text-foreground mb-1">
                        {t('Then the CLI will ask:')}
                      </p>
                      <ul className="text-[12px] text-muted-foreground space-y-0.5">
                        <li>
                          <span className="text-foreground font-medium">
                            {t('Skills')}
                          </span>{' '}
                          - {t('which SDKs to install (e.g. TypeScript, Go).')}
                        </li>
                        <li>
                          <span className="text-foreground font-medium">
                            {t('Tools')}
                          </span>{' '}
                          -{' '}
                          {t(
                            'which AI tools use them (Claude, Grok Build, etc.).',
                          )}
                        </li>
                        <li>
                          <span className="text-foreground font-medium">
                            {t('Scope')}
                          </span>{' '}
                          - {t('project (this repo) or global.')}
                        </li>
                        <li>
                          <span className="text-foreground font-medium">
                            {t('Method')}
                          </span>{' '}
                          - {t('prefer symlink so skills stay up to date.')}
                        </li>
                      </ul>
                    </div>
                  </div>

                  <div className="min-w-0 flex flex-col gap-2.5 min-h-0">
                    <div className="shrink-0">
                      <h4 className="text-[13px] font-semibold text-foreground">
                        {t('2. Try it')}
                      </h4>
                      <p className="text-[12px] text-muted-foreground mt-0.5">
                        {t('Ask your agent to write Appwrite code:')}
                      </p>
                    </div>
                    <ul className="space-y-1.5 min-h-0">
                      {SKILLS_TRY_IT_PROMPTS.map((prompt) => (
                        <li
                          key={prompt}
                          className="flex items-center gap-2 rounded-lg border border-border bg-muted/20 px-3 py-1.5"
                        >
                          <span className="min-w-0 flex-1 text-[12px] font-medium text-foreground leading-snug">
                            {t(prompt)}
                          </span>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 gap-1 text-[12px] text-muted-foreground shrink-0"
                            onClick={() => {
                              navigator.clipboard.writeText(prompt)
                              setCopiedSkillsPrompt(prompt)
                              toast.success(t('Copied to clipboard'))
                              setTimeout(
                                () => setCopiedSkillsPrompt(null),
                                2000,
                              )
                            }}
                          >
                            {copiedSkillsPrompt === prompt ? (
                              <Check className="h-3.5 w-3.5" />
                            ) : (
                              <Copy className="h-3.5 w-3.5" />
                            )}
                            {t('Copy')}
                          </Button>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            </TabsContent>
            <TabsContent
              value="terraform"
              className="min-h-0 flex-1 overflow-hidden px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
            >
              <TerraformConnectSection
                endpoint={endpoint ?? getBaseEndpoint()}
                projectId={projectId ?? ''}
                environmentId={environmentId}
                onViewApiKeys={handleViewApiKeys}
              />
            </TabsContent>
            <TabsContent
              value="s3"
              className="min-h-0 flex-1 overflow-hidden px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
            >
              <S3ConnectSection
                projectId={projectId ?? ''}
                environmentId={environmentId}
                onViewApiKeys={handleViewApiKeys}
              />
            </TabsContent>
            {showAITab ? (
              <TabsContent
                value="ai"
                className="min-h-0 flex-1 overflow-hidden px-6 pb-4 pt-0 data-[state=inactive]:hidden flex flex-col"
              >
                <AIConnectSection
                  projectId={projectId ?? ''}
                  onViewApiKeys={handleViewApiKeys}
                  prefill={aiPrefill}
                />
              </TabsContent>
            ) : null}
          </Tabs>
          <div className="shrink-0 px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              variant="outline"
              size="sm"
              onClick={() => onOpenChange(false)}
            >
              {t('Close')}
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <ApiKeyDrawer
        open={createDrawerOpen}
        onOpenChange={(nextOpen) => {
          setCreateDrawerOpen(nextOpen)
          if (!nextOpen) setCreatedKeySecret(null)
        }}
        onSubmit={handleCreateApiKey}
        isLoading={createMutation.isPending}
        createdKeySecret={createdKeySecret}
        onCopy={handleCopyKey}
        copiedField={copiedField}
        projectId={projectId}
        initialName={t(SDK_API_KEY_DEFAULT_NAME)}
      />
    </>
  )
}
