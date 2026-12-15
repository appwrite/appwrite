/**
 * Client-side helpers for Appwrite MCP try-it prompts in Connect flows.
 */

import type { Models } from '@appwrite.io/console'
import { APPWRITE_AGENT_OAUTH_CLIENT_ID } from '@/lib/assistant/mcp-appwrite'
import { AGENT_SETUP_PATH, AGENT_SETUP_URL } from '@/lib/seo/agent-setup'

/**
 * True when the account has authorized an MCP client other than the console
 * Agent (Cursor, Claude Code, VS Code, CIMD clients, unknown DCR apps, etc.).
 *
 * Decided from the consents alone so always-mounted UI never resolves client
 * metadata (apps.get per consent, a cross-origin document fetch per CIMD
 * client). The console Agent connects through the seeded public client, so
 * its consent carries that fixed app ID; URL-form clients and every other
 * registered app are third-party. A console Agent that fell back to Dynamic
 * Client Registration (instances without the seeded client) is
 * indistinguishable here and counts as connected.
 */
export function hasAccountMcpAgentConnected(
  consents: Models.Oauth2Consent[] | null | undefined,
): boolean {
  if (!consents?.length) return false
  return consents.some(
    (consent) =>
      !!consent.cimdUrl || consent.appId !== APPWRITE_AGENT_OAUTH_CLIENT_ID,
  )
}

/** Templates use `{projectName}` so try-it prompts target the open project. */
export const MCP_TRY_IT_PROMPT_TEMPLATES = [
  'Use Appwrite MCP to list the databases in project {projectName}',
  'Use Appwrite MCP to list the storage buckets in project {projectName}',
  'Use Appwrite MCP to list the users in project {projectName}',
] as const

export function getMcpTryItPrompts(projectName: string): string[] {
  return MCP_TRY_IT_PROMPT_TEMPLATES.map((template) =>
    template.replaceAll('{projectName}', projectName),
  )
}

export type McpTryPromptProduct =
  | 'overview'
  | 'databases'
  | 'auth'
  | 'storage'
  | 'functions'
  | 'sites'
  | 'messaging'
  | 'security'
  | 'docs'

export type McpTryPrompt = {
  product: McpTryPromptProduct
  /** Product name, translated where it renders. */
  label: string
  /** `{projectName}` is replaced after translation. */
  template: string
}

/**
 * What a connected agent can do with Appwrite, one prompt per product, for
 * the project Agents page. Each names the project so the agent works in the
 * right one, and stays small enough to finish in a minute or two.
 */
export const MCP_TRY_PROMPTS: McpTryPrompt[] = [
  {
    product: 'overview',
    label: 'Overview',
    template:
      'Use Appwrite MCP to summarize my Appwrite project "{projectName}": its databases, storage buckets, functions, sites, and users.',
  },
  {
    product: 'databases',
    label: 'Databases',
    template:
      'In my Appwrite project "{projectName}", create a database with a tasks table that has title, status, and due date columns, then add five sample rows.',
  },
  {
    product: 'auth',
    label: 'Auth',
    template:
      'In my Appwrite project "{projectName}", create three test users with verified emails, then list every user with the date they signed up.',
  },
  {
    product: 'storage',
    label: 'Storage',
    template:
      'In my Appwrite project "{projectName}", create a storage bucket named avatars that only accepts images up to 5 MB.',
  },
  {
    product: 'functions',
    label: 'Functions',
    template:
      'In my Appwrite project "{projectName}", create a Node.js function that returns the current time as JSON, deploy it, and run it once to show me the response.',
  },
  {
    product: 'sites',
    label: 'Sites',
    template:
      'Build a one-page landing site for my Appwrite project "{projectName}", deploy it to Appwrite Sites, and send me the live URL.',
  },
  {
    product: 'messaging',
    label: 'Messaging',
    template:
      'Check the messaging providers in my Appwrite project "{projectName}" and tell me what I need to send a welcome email to new users.',
  },
  {
    product: 'security',
    label: 'Security',
    template:
      'Review the permissions on every table and storage bucket in my Appwrite project "{projectName}" and flag anything anyone can read or write.',
  },
  {
    product: 'docs',
    label: 'Docs',
    template:
      'Search the Appwrite docs and explain how to add Google sign-in to my app, then check whether my Appwrite project "{projectName}" is ready for it.',
  },
]

/** `/setup.md` on the host serving this console, so each environment hands out its own guide. */
export function getAgentSetupUrl(origin?: string): string {
  const resolvedOrigin =
    origin ??
    (typeof window !== 'undefined' ? window.location.origin : undefined)
  return resolvedOrigin
    ? `${resolvedOrigin}${AGENT_SETUP_PATH}`
    : AGENT_SETUP_URL
}

/** Short handoff so a coding agent fetches public setup instructions (and we can track that fetch). */
export function buildConnectMcpPrompt(options: {
  projectId: string
  projectName: string
  endpoint?: string
  origin?: string
}): string {
  const { projectId, projectName, endpoint, origin } = options
  const lines: string[] = [
    `Install Appwrite MCP, the latest CLI, and the matching official SDK by following ${getAgentSetupUrl(origin)}`,
    '',
    `- Project ID: \`${projectId}\``,
    `- Name: ${projectName}`,
    ...(endpoint ? [`- Endpoint: \`${endpoint}\``] : []),
    '',
    'If your web tool cannot open that page, download it with curl. If you still cannot read it, ask me to paste it instead of guessing the steps.',
  ]

  return `${lines.join('\n')}\n`
}
