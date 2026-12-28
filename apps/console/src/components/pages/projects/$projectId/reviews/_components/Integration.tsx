import { useState } from 'react'
import { Check, Copy, ExternalLink } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { AgentMarks } from '@/components/global/shared/connect-agent-cta/primitives'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useT, type Translator } from '@/lib/i18n/translate'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import {
  CLAUDE_OFFICIAL_MARKETPLACE_REPO,
  CLAUDE_PLUGIN_OFFICIAL,
  CODEX_PLUGIN_ID,
  GROK_BUILD_PLUGIN_PAGE_URL,
} from '@/lib/seo/agent-setup'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

const SKILLS_DOCS_HREF = '/docs/tooling/ai/skills'

type ToolId = 'claude-code' | 'codex' | 'grok-build' | 'others'

type Tool = {
  id: ToolId
  name: string
  iconPath?: string
  code: string
  /** One line under the snippet, where the snippet alone does not say it all. */
  note?: string
  installUrl?: string
}

function tools(t: Translator): Tool[] {
  return [
    {
      id: 'claude-code',
      name: 'Claude Code',
      iconPath: '/icons/claude.svg',
      code: `claude plugin marketplace add ${CLAUDE_OFFICIAL_MARKETPLACE_REPO}
claude plugin install ${CLAUDE_PLUGIN_OFFICIAL}`,
    },
    {
      id: 'codex',
      name: 'Codex',
      iconPath: '/icons/codex.svg',
      code: `codex plugin add ${CODEX_PLUGIN_ID}`,
      note: t(
        'Or run /plugins in Codex, open the OpenAI Curated marketplace, and install Appwrite.',
      ),
    },
    {
      id: 'grok-build',
      name: 'Grok Build',
      iconPath: '/icons/grok-build.svg',
      code: GROK_BUILD_PLUGIN_PAGE_URL,
      note: t(
        'Open the Appwrite plugin in the Marketplace and choose Add to Grok Build.',
      ),
      installUrl: GROK_BUILD_PLUGIN_PAGE_URL,
    },
    {
      id: 'others',
      name: t('Others'),
      code: 'npx skills add appwrite/skills --skill appwrite-review-loop',
      note: t(
        'Installs one skill without a plugin. Replace appwrite-review-loop with any skill below.',
      ),
    },
  ]
}

/** The review skills the Appwrite plugin and `appwrite/skills` ship. */
function skills(t: Translator) {
  return [
    {
      name: 'appwrite-review-status',
      description: t(
        'Reads the current tier, the open findings, and the comments the review filtered out. It does not start a review.',
      ),
    },
    {
      name: 'appwrite-review-loop',
      description: t(
        'Fixes the pull request until the review grades it Tier S and no findings are left open. It stops after 5 rounds.',
      ),
    },
    {
      name: 'appwrite-review-learn',
      description: t(
        'Replies on a finding with a lasting rule, so later reviews of the repository follow it.',
      ),
    },
    {
      name: 'appwrite-review-setup',
      description: t(
        'Writes the repository’s review config and opens a pull request onto the base branch.',
      ),
    },
    {
      name: 'appwrite-review-threads',
      description: t(
        'Keeps the agent from resolving review threads. The review clears a thread once a later review sees the fix.',
      ),
    },
  ]
}

const TRY_IT_PROMPTS = [
  'What does the review say about my pull request?',
  'Fix my pull request until the review grades it Tier S.',
  'Tell the reviewer to stop flagging missing comments on private methods.',
] as const

/**
 * The integration tab: how to give a coding agent the review skills, so it
 * can read a pull request's review, fix it, and teach the reviewer from the
 * chat. The skills ship in the Appwrite plugin and in `appwrite/skills`, and
 * they talk to GitHub, so the repository needs review turned on here. Laid
 * out like the MCP server card in project settings.
 */
export function Integration({ projectId }: { projectId: string }) {
  const t = useT()
  const [toolId, setToolId] = useState<ToolId>('claude-code')
  const [copiedPrompt, setCopiedPrompt] = useState<string | null>(null)

  const toolList = tools(t)
  const tool = toolList.find((item) => item.id === toolId) ?? toolList[0]!
  const tabs = toolList.map((item) => ({
    id: item.id,
    label: item.name,
    icon: item.iconPath ? (
      <img
        src={item.iconPath}
        alt=""
        className={`h-3.5 w-3.5 ${PUBLIC_ICON_MUTED_CLASSES}`}
      />
    ) : undefined,
  }))

  const copyPrompt = async (prompt: string) => {
    try {
      await navigator.clipboard.writeText(prompt)
    } catch {
      toast.error(t('Failed to copy to clipboard'))
      return
    }
    setCopiedPrompt(prompt)
    toast.success(t('Copied to clipboard'))
    window.setTimeout(() => setCopiedPrompt(null), 2000)
  }

  const linkClassName = 'text-foreground underline hover:no-underline'

  return (
    <div className="space-y-6">
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="flex items-center gap-3 px-6 py-4">
          <AgentMarks size="sm" />
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Coding agents')}
          </h3>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 @container">
          <div className="flex flex-col gap-6 @[600px]:flex-row">
            <div className="shrink-0 space-y-3 text-[13px] leading-relaxed text-muted-foreground @[600px]:w-64">
              <p>
                {t(
                  'Install the Appwrite plugin to give your coding agent the review skills. It can then read the review on a pull request, fix the findings, and teach the reviewer rules for later reviews.',
                )}
              </p>
              <p>
                {t(
                  'The skills use git and the GitHub CLI, or another GitHub client, so the repository needs review turned on in',
                )}{' '}
                <Link
                  to="/projects/$projectId/reviews/repositories"
                  params={{ projectId }}
                  className={linkClassName}
                >
                  {t('Repositories')}
                </Link>
                .
              </p>
            </div>

            <div className="min-w-0 flex-1 space-y-6">
              <div className="space-y-2">
                <h4 className="text-[13px] font-semibold text-foreground">
                  {t('1. Install')}
                </h4>
                <ConnectCodeExample
                  code={tool.code}
                  language="bash"
                  tabs={tabs}
                  activeTabId={tool.id}
                  onTabChange={(id) => setToolId(id as ToolId)}
                  selectorAriaLabel={t('Select tool')}
                />
                {tool.note ? (
                  <p className="text-[12px] text-muted-foreground">
                    {tool.note}
                  </p>
                ) : null}
                <div className="flex flex-wrap items-center gap-3">
                  {tool.installUrl ? (
                    <Button
                      asChild
                      variant="secondary"
                      size="sm"
                      className="h-9 gap-1.5 text-[13px]"
                    >
                      <a
                        href={tool.installUrl}
                        target="_blank"
                        rel="noreferrer"
                      >
                        {t('Open Marketplace')}
                      </a>
                    </Button>
                  ) : null}
                  <DocsRouteLink
                    href={SKILLS_DOCS_HREF}
                    className="inline-flex items-center gap-1.5 text-[12px] text-muted-foreground hover:text-foreground"
                  >
                    {t('Skills in the docs')}
                    <ExternalLink className="h-3 w-3" />
                  </DocsRouteLink>
                </div>
              </div>

              <div className="border-t border-border" />

              <div className="space-y-4">
                <h4 className="text-[13px] font-semibold text-foreground">
                  {t('2. Try it')}
                </h4>
                <p className="text-[13px] leading-relaxed text-muted-foreground">
                  {t(
                    'Open your coding agent on a branch with a pull request and ask:',
                  )}
                </p>
                <ul className="space-y-2">
                  {TRY_IT_PROMPTS.map((template) => {
                    const prompt = t(template)
                    const copied = copiedPrompt === prompt
                    return (
                      <li key={template}>
                        <button
                          type="button"
                          className="flex w-full cursor-pointer items-center gap-2 rounded-lg border border-border bg-muted/20 px-3 py-2 text-start transition-colors hover:bg-muted/35"
                          onClick={() => void copyPrompt(prompt)}
                          aria-label={`${t('Copy')}: ${prompt}`}
                        >
                          <span className="min-w-0 flex-1 text-[13px] font-medium text-foreground">
                            {prompt}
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
            </div>
          </div>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Skills')}
          </h3>
          <p className="mt-2 text-[13px] text-muted-foreground">
            {t(
              'A skill works on the pull request of the current branch, or on the one whose number you pass. Each review it requests uses this project’s review credits.',
            )}
          </p>
        </div>
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent border-b border-border">
              <TableHead className={`${HEAD_CLASS} sm:w-[240px]`}>
                {t('Skill')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} hidden sm:table-cell`}>
                {t('Description')}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {skills(t).map((skill) => (
              <TableRow key={skill.name}>
                <TableCell className="px-4 py-3 align-top">
                  <span className="font-mono text-[12px] text-foreground">
                    {skill.name}
                  </span>
                  <p className="mt-1 whitespace-normal text-[13px] text-muted-foreground sm:hidden">
                    {skill.description}
                  </p>
                </TableCell>
                <TableCell className="hidden px-4 py-3 whitespace-normal text-[13px] text-muted-foreground sm:table-cell">
                  {skill.description}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </div>
  )
}
