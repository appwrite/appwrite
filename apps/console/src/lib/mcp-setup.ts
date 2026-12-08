/**
 * How to connect each agent to Appwrite MCP, for the project Agents page.
 *
 * Cloud uses the hosted server, which signs in with the user's Appwrite
 * account (no API key). Self-hosted runs the local server with a project API
 * key. The Cloud steps follow the agent-facing guide at `/setup.md`
 * (`src/lib/seo/agent-setup.ts`): change both together.
 */

import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import {
  MCP_CLAUDE_DESKTOP_CONFIG_SNIPPET,
  MCP_CODEX_INSTALL_COMMAND,
  MCP_EDITOR_CONFIG_SNIPPET,
  MCP_OPENCODE_CONFIG_SNIPPET,
  MCP_SERVER_NAME,
  MCP_SERVER_URL,
  getCursorMcpInstallUrl,
  getSelfHostedClaudeCodeInstallCommand,
  getSelfHostedCodexConfig,
  getSelfHostedMcpEditorConfig,
  getSelfHostedOpencodeConfig,
  getVscodeMcpInstallUrl,
} from '@/lib/config/mcp'
import type { Translator } from '@/lib/i18n/translate'
import {
  CLAUDE_OFFICIAL_MARKETPLACE_REPO,
  CLAUDE_PLUGIN_OFFICIAL,
  CODEX_PLUGIN_CONNECT_URL,
  CODEX_PLUGIN_ID,
} from '@/lib/seo/agent-setup'

/**
 * Agents the page sets up. Where an agent has a `KnownOAuthClient` entry
 * (`src/lib/oauth-known-clients.ts`) the ids match, so a connected client
 * marks its row.
 */
export type AgentId =
  | 'claude-code'
  | 'codex'
  | 'opencode'
  | 'grok-build'
  | 'cursor'
  | 'vscode'
  | 'windsurf'
  | 'zed'
  | 'antigravity'
  | 'claude'
  | 'claude-desktop'
  | 'chatgpt'
  | 'other'

export const AGENT_GROUPS = [
  'Terminal',
  'Code editors',
  'Chat apps',
  'Other',
] as const

export type AgentGroup = (typeof AGENT_GROUPS)[number]

export type Agent = {
  id: AgentId
  name: string
  group: AgentGroup
  /** Monochrome mark in `/public/icons`; none for the generic entry. */
  iconPath?: string
  /** Guide in the docs. */
  docsPath: string
  /** Runs commands on the user's machine, so a setup prompt can do the rest. */
  codes: boolean
}

const AGENT_DOCS_PATH = '/docs/tooling/ai/agents'

/** In list order; the first is the default. */
const CLOUD_AGENTS: Agent[] = [
  {
    id: 'claude-code',
    name: 'Claude Code',
    group: 'Terminal',
    iconPath: '/icons/claude.svg',
    docsPath: `${AGENT_DOCS_PATH}/claude-code`,
    codes: true,
  },
  {
    id: 'codex',
    name: 'Codex',
    group: 'Terminal',
    iconPath: '/icons/codex.svg',
    docsPath: `${AGENT_DOCS_PATH}/codex`,
    codes: true,
  },
  {
    id: 'opencode',
    name: 'OpenCode',
    group: 'Terminal',
    iconPath: '/icons/opencode.svg',
    docsPath: `${AGENT_DOCS_PATH}/opencode`,
    codes: true,
  },
  {
    id: 'grok-build',
    name: 'Grok Build',
    group: 'Terminal',
    iconPath: '/icons/grok-build.svg',
    docsPath: `${AGENT_DOCS_PATH}/grok-build`,
    codes: true,
  },
  {
    id: 'cursor',
    name: 'Cursor',
    group: 'Code editors',
    iconPath: '/icons/cursor-ai.svg',
    docsPath: `${AGENT_DOCS_PATH}/cursor`,
    codes: true,
  },
  {
    id: 'vscode',
    name: 'VS Code',
    group: 'Code editors',
    iconPath: '/icons/vscode.svg',
    docsPath: `${AGENT_DOCS_PATH}/vscode`,
    codes: true,
  },
  {
    id: 'windsurf',
    name: 'Windsurf',
    group: 'Code editors',
    iconPath: '/icons/windsurf.svg',
    docsPath: `${AGENT_DOCS_PATH}/windsurf`,
    codes: true,
  },
  {
    id: 'zed',
    name: 'Zed',
    group: 'Code editors',
    iconPath: '/icons/zed.svg',
    docsPath: `${AGENT_DOCS_PATH}/zed`,
    codes: true,
  },
  {
    id: 'antigravity',
    name: 'Antigravity',
    group: 'Code editors',
    iconPath: '/icons/google-antigravity.svg',
    docsPath: `${AGENT_DOCS_PATH}/antigravity`,
    codes: true,
  },
  {
    id: 'claude',
    name: 'Claude',
    group: 'Chat apps',
    iconPath: '/icons/claude.svg',
    docsPath: '/docs/tooling/ai/vibe-coding/claude-desktop',
    codes: false,
  },
  {
    id: 'chatgpt',
    name: 'ChatGPT',
    group: 'Chat apps',
    iconPath: '/icons/chatgpt.svg',
    docsPath: `${AGENT_DOCS_PATH}/chatgpt`,
    codes: false,
  },
  {
    id: 'other',
    name: 'Any MCP client',
    group: 'Other',
    docsPath: '/docs/tooling/ai/mcp-servers',
    codes: true,
  },
]

/** Clients the local server's configs cover (stdio through uvx). */
const SELF_HOSTED_AGENT_IDS: readonly AgentId[] = [
  'claude-code',
  'codex',
  'opencode',
  'cursor',
  'vscode',
  'claude-desktop',
  'other',
]

const CLAUDE_DESKTOP_AGENT: Agent = {
  id: 'claude-desktop',
  name: 'Claude Desktop',
  group: 'Chat apps',
  iconPath: '/icons/claude.svg',
  docsPath: '/docs/tooling/ai/vibe-coding/claude-desktop',
  codes: false,
}

export function getAgents(selfHosted: boolean): Agent[] {
  if (!selfHosted) return CLOUD_AGENTS
  return [...CLOUD_AGENTS, CLAUDE_DESKTOP_AGENT].filter((agent) =>
    SELF_HOSTED_AGENT_IDS.includes(agent.id),
  )
}

export type AgentSetupCode = {
  code: string
  language: CodeBlockLanguage
}

export type AgentSetupStep = AgentSetupCode & {
  /** What the code is for, in a line above it. */
  text: string
}

/** One way to set an agent up: the thing to do, and what happens next. */
export type AgentSetup = {
  /** The one thing to do, in a line under the agent's name. */
  lead: string
  /** A button that installs it, or a command, config or URL to paste. */
  main:
    | ({ kind: 'code' } & AgentSetupCode)
    | { kind: 'link'; href: string; label: string }
  /** What happens next. `code` spans are wrapped in backticks. */
  then: string
  /** Other ways, behind "More ways and details". */
  more: AgentSetupStep[]
  /** Self-hosted configs need a project API key in place of the placeholder. */
  needsApiKey?: boolean
}

function json(value: unknown): string {
  return JSON.stringify(value, null, 2)
}

/** Clients that only reach `serverUrl` (older Windsurf, Antigravity). */
const SERVER_URL_CONFIG = {
  mcpServers: { [MCP_SERVER_NAME]: { serverUrl: MCP_SERVER_URL } },
}

function getCloudSetup(id: AgentId, t: Translator): AgentSetup {
  const runInTerminal = t('Run this in your terminal.')
  const oneClick = t('Install it with one click.')

  switch (id) {
    case 'claude-code':
      return {
        lead: runInTerminal,
        main: {
          kind: 'code',
          language: 'bash',
          code: `claude mcp add --transport http ${MCP_SERVER_NAME} ${MCP_SERVER_URL}`,
        },
        then: t(
          'Then run `/mcp` in Claude Code, select `appwrite` and choose Authenticate.',
        ),
        more: [
          {
            text: t(
              'Or install the Appwrite plugin, which adds deploy commands too:',
            ),
            language: 'bash',
            code: `claude plugin marketplace add ${CLAUDE_OFFICIAL_MARKETPLACE_REPO}\nclaude plugin install ${CLAUDE_PLUGIN_OFFICIAL}`,
          },
          {
            text: t(
              'To share it with everyone working in a repository, add it to the project:',
            ),
            language: 'bash',
            code: `claude mcp add --transport http --scope project ${MCP_SERVER_NAME} ${MCP_SERVER_URL}`,
          },
        ],
      }
    case 'codex':
      return {
        lead: runInTerminal,
        main: {
          kind: 'code',
          language: 'bash',
          code: `${MCP_CODEX_INSTALL_COMMAND} && codex mcp login ${MCP_SERVER_NAME}`,
        },
        then: t(
          'It adds Appwrite MCP and opens the sign-in in your browser. Start a new Codex session to use it.',
        ),
        more: [
          {
            text: t(
              'Or install the Appwrite plugin from the OpenAI catalog, then connect it in ChatGPT:',
            ),
            language: 'bash',
            code: `codex plugin add ${CODEX_PLUGIN_ID}`,
          },
        ],
      }
    case 'opencode':
      return {
        lead: t(
          'Add this to your global OpenCode config, `~/.config/opencode/opencode.json`.',
        ),
        main: {
          kind: 'code',
          language: 'json',
          code: json(MCP_OPENCODE_CONFIG_SNIPPET),
        },
        then: t(
          'Then run `opencode mcp auth appwrite` and approve the sign-in in your browser.',
        ),
        more: [],
      }
    case 'grok-build':
      return {
        lead: runInTerminal,
        main: {
          kind: 'code',
          language: 'bash',
          code: `grok mcp add -s user ${MCP_SERVER_NAME} ${MCP_SERVER_URL}`,
        },
        then: t(
          'Then start a new Grok session, run `/mcps`, select `appwrite` and press `i` to sign in.',
        ),
        more: [],
      }
    case 'cursor':
      return {
        lead: oneClick,
        main: {
          kind: 'link',
          href: getCursorMcpInstallUrl(),
          label: t('Install in {app}').replace('{app}', 'Cursor'),
        },
        then: t(
          'Cursor opens and asks to install it. Then open Cursor Settings, go to MCP and choose Needs login next to `appwrite`.',
        ),
        more: [
          {
            text: t('Or add it to `~/.cursor/mcp.json`:'),
            language: 'json',
            code: json(MCP_EDITOR_CONFIG_SNIPPET),
          },
        ],
      }
    case 'vscode':
      return {
        lead: oneClick,
        main: {
          kind: 'link',
          href: getVscodeMcpInstallUrl(),
          label: t('Install in {app}').replace('{app}', 'VS Code'),
        },
        then: t(
          'VS Code asks you to trust the server and sign in when it starts.',
        ),
        more: [
          {
            text: t('Or add it from a terminal:'),
            language: 'bash',
            code: `code --add-mcp '${JSON.stringify({ name: MCP_SERVER_NAME, type: 'http', url: MCP_SERVER_URL })}'`,
          },
        ],
      }
    case 'windsurf':
      return {
        lead: t(
          'Run this in your terminal. Windsurf is now Devin Desktop, and the `devin` command comes with it.',
        ),
        main: {
          kind: 'code',
          language: 'bash',
          code: `devin mcp add -s user ${MCP_SERVER_NAME} ${MCP_SERVER_URL}`,
        },
        then: t(
          'Then run `devin mcp login appwrite`, or sign in from the MCP list in the agent panel.',
        ),
        more: [
          {
            text: t(
              'On an older Windsurf, add this to `~/.codeium/windsurf/mcp_config.json` instead:',
            ),
            language: 'json',
            code: json(SERVER_URL_CONFIG),
          },
        ],
      }
    case 'zed':
      return {
        lead: t(
          'Add this to your Zed settings, `~/.config/zed/settings.json`.',
        ),
        main: {
          kind: 'code',
          language: 'json',
          code: json({
            context_servers: { [MCP_SERVER_NAME]: { url: MCP_SERVER_URL } },
          }),
        },
        then: t(
          'Zed reloads its settings and asks you to sign in to Appwrite.',
        ),
        more: [],
      }
    case 'antigravity':
      return {
        lead: t('Add this to `~/.gemini/config/mcp_config.json`.'),
        main: {
          kind: 'code',
          language: 'json',
          code: json(SERVER_URL_CONFIG),
        },
        then: t(
          'Then open the MCP manager, reload the servers and sign in to `appwrite`.',
        ),
        more: [],
      }
    case 'claude':
      return {
        lead: t(
          'Add it as a custom connector in the Claude app or on claude.ai.',
        ),
        main: { kind: 'code', language: 'plaintext', code: MCP_SERVER_URL },
        then: t(
          'In Claude, open Settings, go to Connectors and choose Add custom connector. Name it `appwrite`, paste the URL and choose Connect.',
        ),
        more: [],
      }
    case 'chatgpt':
      return {
        lead: t('Connect the Appwrite app in ChatGPT.'),
        main: {
          kind: 'link',
          href: CODEX_PLUGIN_CONNECT_URL,
          label: t('Open in ChatGPT'),
        },
        then: t(
          'Choose Connect and sign in with your Appwrite account. The same app works in Codex.',
        ),
        more: [
          {
            text: t('Or create a connector in developer mode with this URL:'),
            language: 'plaintext',
            code: MCP_SERVER_URL,
          },
        ],
      }
    case 'claude-desktop':
    case 'other':
      return {
        lead: t('Point your MCP client at this URL.'),
        main: { kind: 'code', language: 'plaintext', code: MCP_SERVER_URL },
        then: t(
          'Clients that support remote MCP servers sign in with your Appwrite account.',
        ),
        more: [
          {
            text: t(
              'Clients that only support local servers can reach it through mcp-remote:',
            ),
            language: 'json',
            code: json(MCP_CLAUDE_DESKTOP_CONFIG_SNIPPET),
          },
        ],
      }
  }
}

function getSelfHostedSetup(
  id: AgentId,
  t: Translator,
  projectId: string,
  endpoint: string,
): AgentSetup {
  const then = t(
    'Replace `YOUR_API_KEY` with an API key from this project. The server runs with uv, so install it first if you do not have it.',
  )
  const editorConfig = json(getSelfHostedMcpEditorConfig(projectId, endpoint))
  const config = (lead: string, code: string, language: CodeBlockLanguage) =>
    ({
      lead,
      main: { kind: 'code', language, code },
      then,
      more: [],
      needsApiKey: true,
    }) satisfies AgentSetup

  switch (id) {
    case 'claude-code':
      return config(
        t('Run this in your terminal.'),
        getSelfHostedClaudeCodeInstallCommand(projectId, endpoint),
        'bash',
      )
    case 'codex':
      return config(
        t('Add this to `~/.codex/config.toml`.'),
        getSelfHostedCodexConfig(projectId, endpoint),
        'toml',
      )
    case 'opencode':
      return config(
        t(
          'Add this to your global OpenCode config, `~/.config/opencode/opencode.json`.',
        ),
        json(getSelfHostedOpencodeConfig(projectId, endpoint)),
        'json',
      )
    case 'cursor':
      return config(
        t('Add this to `~/.cursor/mcp.json`.'),
        editorConfig,
        'json',
      )
    case 'claude-desktop':
      return config(
        t('Add this to `claude_desktop_config.json`.'),
        editorConfig,
        'json',
      )
    default:
      return config(
        t('Add this to your MCP client configuration.'),
        editorConfig,
        'json',
      )
  }
}

export function getAgentSetup(
  id: AgentId,
  t: Translator,
  options: { selfHosted: boolean; projectId: string; endpoint: string },
): AgentSetup {
  return options.selfHosted
    ? getSelfHostedSetup(id, t, options.projectId, options.endpoint)
    : getCloudSetup(id, t)
}
