import { useMemo, useState } from 'react'
import { Check, Copy, Download, ExternalLink } from 'lucide-react'
import { toast } from 'sonner'
import {
  MCP_CLAUDE_DESKTOP_CONFIG_SNIPPET,
  MCP_CODEX_INSTALL_COMMAND,
  MCP_EDITOR_CONFIG_SNIPPET,
  MCP_OPENCODE_CONFIG_SNIPPET,
  MCP_SELF_HOSTED_DOCS_URL,
  MCP_SERVER_URL,
  getGrokBuildMcpInstallUrl,
  getMcpClaudeCodeInstallCommand,
  getSelfHostedClaudeCodeInstallCommand,
  getSelfHostedCodexConfig,
  getSelfHostedMcpEditorConfig,
  getSelfHostedOpencodeConfig,
  getVscodeMcpInstallUrl,
  openMcpInstallUrl,
} from '@/lib/config/mcp'
import {
  MCP_TRY_IT_PROMPT_TEMPLATES,
  getMcpTryItPrompts,
} from '@/lib/mcp-adoption'
import { getApiEndpoint } from '@/lib/appwrite/sdk'
import { useProject } from '@/lib/react-query/hooks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT, type Translator } from '@/lib/i18n/translate'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import { Button } from '@/components/ui/button'
import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { McpIcon } from '@/components/global/shared/McpIcon'
import { analyticsAttrs } from '@/lib/analytics-actions'

export interface MCPSectionProps {
  /** Current project ID (used to prefill self-hosted MCP env) */
  projectId: string
  /** Current project name, embedded in try-it prompts so the agent targets the right project */
  projectName: string
  /** The environment the Console is in, if any, named in the try-it prompts beside the project */
  environmentId?: string | null
  /** When true, render without the outer card (e.g. inside a modal tab) */
  compact?: boolean
  /** Render both steps, or only install / try-it. */
  parts?: 'all' | 'install' | 'try'
}

export type McpToolId =
  | 'claude-code'
  | 'chatgpt'
  | 'codex'
  | 'grok-build'
  | 'claude-desktop'
  | 'vscode'
  | 'opencode'

export type McpToolConfig = {
  id: McpToolId
  name: string
  iconPath: string
  language: CodeBlockLanguage
  code: string
  installUrl?: string
}

function jsonSnippet(value: unknown): string {
  return JSON.stringify(value, null, 2)
}

const MCP_MORE_TOOLS_DOCS_HREF = '/docs/tooling/ai/mcp-servers'

/** Hosted MCP install steps per client (OAuth, no API key). */
export function getCloudMcpTools(t: Translator): McpToolConfig[] {
  return [
    {
      id: 'claude-code',
      name: 'Claude Code',
      iconPath: '/icons/claude.svg',
      language: 'bash',
      code: getMcpClaudeCodeInstallCommand(
        t('select "appwrite", then "Authenticate"'),
      ),
    },
    {
      id: 'chatgpt',
      name: 'ChatGPT',
      iconPath: '/icons/chatgpt.svg',
      language: 'bash',
      code: MCP_SERVER_URL,
    },
    {
      id: 'codex',
      name: 'Codex',
      iconPath: '/icons/codex.svg',
      language: 'bash',
      code: MCP_CODEX_INSTALL_COMMAND,
    },
    {
      id: 'grok-build',
      name: 'Grok Build',
      iconPath: '/icons/grok-build.svg',
      language: 'json',
      code: jsonSnippet(MCP_EDITOR_CONFIG_SNIPPET),
      installUrl: getGrokBuildMcpInstallUrl(),
    },
    {
      id: 'claude-desktop',
      name: 'Claude Desktop',
      iconPath: '/icons/claude.svg',
      language: 'json',
      code: jsonSnippet(MCP_CLAUDE_DESKTOP_CONFIG_SNIPPET),
    },
    {
      id: 'vscode',
      name: 'VS Code',
      iconPath: '/icons/vscode.svg',
      language: 'json',
      code: jsonSnippet(MCP_EDITOR_CONFIG_SNIPPET),
      installUrl: getVscodeMcpInstallUrl(),
    },
    {
      id: 'opencode',
      name: 'OpenCode',
      iconPath: '/icons/opencode.svg',
      language: 'json',
      code: jsonSnippet(MCP_OPENCODE_CONFIG_SNIPPET),
    },
  ]
}

function getSelfHostedMcpTools(
  projectId: string,
  endpoint: string,
): McpToolConfig[] {
  const editorConfig = jsonSnippet(
    getSelfHostedMcpEditorConfig(projectId, endpoint),
  )
  return [
    {
      id: 'claude-code',
      name: 'Claude Code',
      iconPath: '/icons/claude.svg',
      language: 'bash',
      code: getSelfHostedClaudeCodeInstallCommand(projectId, endpoint),
    },
    {
      id: 'codex',
      name: 'Codex',
      iconPath: '/icons/codex.svg',
      language: 'toml',
      code: getSelfHostedCodexConfig(projectId, endpoint),
    },
    {
      id: 'grok-build',
      name: 'Grok Build',
      iconPath: '/icons/grok-build.svg',
      language: 'json',
      code: editorConfig,
    },
    {
      id: 'claude-desktop',
      name: 'Claude Desktop',
      iconPath: '/icons/claude.svg',
      language: 'json',
      code: editorConfig,
    },
    {
      id: 'vscode',
      name: 'VS Code',
      iconPath: '/icons/vscode.svg',
      language: 'json',
      code: editorConfig,
    },
    {
      id: 'opencode',
      name: 'OpenCode',
      iconPath: '/icons/opencode.svg',
      language: 'json',
      code: jsonSnippet(getSelfHostedOpencodeConfig(projectId, endpoint)),
    },
  ]
}

/**
 * MCP server section: Cloud uses the remote Appwrite MCP server with per-tool
 * install instructions; self-hosted uses local uvx + API key. Grok Build and VS Code
 * include a one-click Install action on Cloud. Reused in project settings
 * Overview and Connect project modal.
 */
export function MCPSection({
  projectId,
  projectName,
  environmentId,
  compact = false,
  parts = 'all',
}: MCPSectionProps) {
  const t = useT()
  const { isSelfHosted } = useConsoleProfile()
  const { project } = useProject(projectId)
  const [selectedToolId, setSelectedToolId] = useState<McpToolId>('claude-code')
  const [copiedPrompt, setCopiedPrompt] = useState<string | null>(null)

  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )

  // Inside an environment the project's name is the environment's, so the
  // prompt names both by ID.
  const promptTarget = environmentId
    ? `${projectId}, environment ${environmentId}`
    : projectName

  const tryItPrompts = useMemo(
    () => getMcpTryItPrompts(promptTarget),
    [promptTarget],
  )

  const tools = useMemo(
    () =>
      isSelfHosted
        ? getSelfHostedMcpTools(projectId, endpoint)
        : getCloudMcpTools(t),
    [isSelfHosted, projectId, endpoint, t],
  )

  const selectedTool = useMemo(
    () => tools.find((tool) => tool.id === selectedToolId) ?? tools[0]!,
    [tools, selectedToolId],
  )

  const toolTabs = useMemo(
    () =>
      tools.map((tool) => ({
        id: tool.id,
        label: tool.name,
        icon: (
          <img
            src={tool.iconPath}
            alt=""
            className={`h-3.5 w-3.5 ${PUBLIC_ICON_MUTED_CLASSES}`}
          />
        ),
      })),
    [tools],
  )

  const handleCopyPrompt = (prompt: string) => {
    navigator.clipboard.writeText(prompt)
    setCopiedPrompt(prompt)
    toast.success(t('Copied to clipboard'))
    setTimeout(() => setCopiedPrompt(null), 2000)
  }

  const docsLinkClassName = 'text-foreground underline hover:no-underline'

  const description = isSelfHosted ? (
    <p className={`text-[13px] text-muted-foreground${compact ? ' mb-4' : ''}`}>
      {t(
        'Run Appwrite MCP locally with uvx and a project API key. Replace YOUR_API_KEY, then see the',
      )}{' '}
      <a
        href={MCP_SELF_HOSTED_DOCS_URL}
        target="_blank"
        rel="noreferrer"
        className={docsLinkClassName}
      >
        {t('docs')}
      </a>
      .
    </p>
  ) : (
    <p className={`text-[13px] text-muted-foreground${compact ? ' mb-4' : ''}`}>
      {t(
        "Appwrite offers an MCP server that allows LLMs to interact with Appwrite's API and documentation. Install with a single click or view the", // pragma: allowlist secret
      )}{' '}
      <DocsRouteLink
        rel="noreferrer"
        className={docsLinkClassName}
        href="/docs/tooling/ai/mcp-servers"
      >
        {t('docs')}
      </DocsRouteLink>{' '}
      {t('for instructions.')}
    </p>
  )

  const installContent = (
    <div className="space-y-2">
      {parts === 'all' ? (
        <h4 className="text-[13px] font-semibold text-foreground">
          {t('1. Install')}
        </h4>
      ) : null}
      <ConnectCodeExample
        code={selectedTool.code}
        language={selectedTool.language}
        tabs={toolTabs}
        activeTabId={selectedTool.id}
        onTabChange={(id) => setSelectedToolId(id as McpToolId)}
        selectorAriaLabel={t('Select tool')}
      />

      <div className="flex flex-wrap items-center gap-3">
        {selectedTool.installUrl ? (
          <Button
            variant="secondary"
            size="sm"
            className="h-9 text-[13px] gap-1.5"
            onClick={() => openMcpInstallUrl(selectedTool.installUrl!)}
            {...analyticsAttrs('mcp-connect')}
          >
            <Download className="h-4 w-4" />
            {t('Install')}
          </Button>
        ) : null}

        <DocsRouteLink
          href={MCP_MORE_TOOLS_DOCS_HREF}
          className="inline-flex items-center gap-1.5 text-[12px] text-muted-foreground hover:text-foreground"
        >
          {t('More tools in the docs')}
          <ExternalLink className="h-3 w-3" />
        </DocsRouteLink>
      </div>
    </div>
  )

  const tryItContent = (
    <div
      className={
        parts === 'try' ? 'space-y-4 text-center' : 'space-y-4'
      }
    >
      <h4
        className={
          parts === 'try'
            ? 'text-[15px] font-semibold text-foreground'
            : 'text-[13px] font-semibold text-foreground'
        }
      >
        {parts === 'try' ? t('Try it') : t('2. Try it')}
      </h4>
      <p
        className={
          parts === 'try'
            ? 'mx-auto max-w-xl text-[13px] leading-relaxed text-muted-foreground'
            : 'text-[13px] text-muted-foreground leading-relaxed'
        }
      >
        {t(
          'Open your coding agent and ask one of these prompts to confirm Appwrite MCP is working.',
        )}
      </p>
      <ul className={parts === 'try' ? 'space-y-2 text-start' : 'space-y-2'}>
        {MCP_TRY_IT_PROMPT_TEMPLATES.map((template, index) => {
          const prompt = tryItPrompts[index]!
          const copied = copiedPrompt === prompt
          return (
            <li key={template}>
              <button
                type="button"
                className="flex w-full cursor-pointer items-center gap-2 rounded-lg border border-border bg-muted/20 px-3 py-2 text-start transition-colors hover:bg-muted/35"
                onClick={() => handleCopyPrompt(prompt)}
                aria-label={`${t('Copy')}: ${t(template).replaceAll('{projectName}', promptTarget)}`}
              >
                <span className="min-w-0 flex-1 text-[13px] font-medium text-foreground">
                  {t(template).replaceAll('{projectName}', promptTarget)}
                </span>
                <span
                  className="inline-flex h-7 shrink-0 items-center gap-1 px-3 text-[12px] font-medium text-muted-foreground"
                  aria-hidden
                >
                  {copied ? (
                    <Check className="h-3.5 w-3.5" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {t('Copy')}
                </span>
              </button>
            </li>
          )
        })}
      </ul>
    </div>
  )

  const showInstall = parts !== 'try'
  const showTry = parts !== 'install'

  const mainContent = (
    <div className="space-y-6">
      {showInstall ? installContent : null}
      {showInstall && showTry ? <div className="border-t border-border" /> : null}
      {showTry ? tryItContent : null}
    </div>
  )

  if (compact) {
    return (
      <div className={parts === 'all' ? 'pt-4' : undefined}>
        {showInstall ? description : null}
        {mainContent}
      </div>
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="flex items-center gap-2 text-[15px] font-semibold text-foreground">
          <McpIcon className="h-4 w-4" />
          {t('MCP server')}
        </h3>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 @container">
        <div className="flex gap-6 @[600px]:flex-row flex-col">
          <div className="@[600px]:w-64 shrink-0">{description}</div>
          <div className="flex-1 min-w-0">{mainContent}</div>
        </div>
      </div>
    </div>
  )
}
