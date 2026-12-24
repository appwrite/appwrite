import { useMemo, useState } from 'react'
import {
  BookOpen,
  Check,
  Copy,
  Database,
  Folder,
  Globe,
  LayoutDashboard,
  type LucideIcon,
  MessageSquare,
  Shield,
  Users,
  Zap,
} from 'lucide-react'
import { toast } from 'sonner'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { canSeeProjectNavItem } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  MCP_TRY_PROMPTS,
  type McpTryPrompt,
  type McpTryPromptProduct,
} from '@/lib/mcp-adoption'
import { useOrganizationScopes, useProject } from '@/lib/react-query/hooks'

const PRODUCT_ICONS: Record<McpTryPromptProduct, LucideIcon> = {
  overview: LayoutDashboard,
  databases: Database,
  auth: Users,
  storage: Folder,
  functions: Zap,
  sites: Globe,
  messaging: MessageSquare,
  security: Shield,
  docs: BookOpen,
}

/** Prompts about a product only show where the product does. */
const PRODUCT_NAV_ITEMS: Partial<Record<McpTryPromptProduct, string>> = {
  databases: 'databases',
  auth: 'auth',
  storage: 'storage',
  functions: 'functions',
  sites: 'sites',
  messaging: 'messaging',
}

function PromptCard({
  prompt,
  projectName,
}: {
  prompt: McpTryPrompt
  projectName: string
}) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  const Icon = PRODUCT_ICONS[prompt.product]
  const text = t(prompt.template).replaceAll('{projectName}', projectName)

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text)
      toast.success(t('Prompt copied to clipboard'))
      setCopied(true)
      window.setTimeout(() => setCopied(false), 2000)
    } catch {
      toast.error(t('Failed to copy prompt'))
    }
  }

  return (
    <button
      type="button"
      onClick={() => void copy()}
      className="group flex h-full cursor-pointer flex-col gap-3 rounded-xl border border-border bg-card/50 p-4 text-start transition-colors hover:border-foreground/20 hover:bg-muted/30"
      {...analyticsAttrs('agents-copy-try-prompt')}
    >
      <span className="flex w-full items-center justify-between gap-2">
        <span className="inline-flex min-w-0 items-center gap-2 text-[13px] font-medium text-foreground">
          <span className="grid h-7 w-7 shrink-0 place-items-center rounded-md border border-border bg-muted/40">
            <Icon className="h-3.5 w-3.5 text-muted-foreground" aria-hidden />
          </span>
          <span className="truncate">{t(prompt.label)}</span>
        </span>
        <span className="inline-flex shrink-0 items-center gap-1 text-[12px] text-muted-foreground transition-colors group-hover:text-foreground">
          {copied ? (
            <Check className="h-3.5 w-3.5" aria-hidden />
          ) : (
            <Copy className="h-3.5 w-3.5" aria-hidden />
          )}
          {copied ? t('Copied') : t('Copy')}
        </span>
      </span>
      <span className="text-[13px] leading-relaxed text-muted-foreground">
        {text}
      </span>
    </button>
  )
}

/** What a connected agent can do with Appwrite, one prompt per product. */
export function TryPrompts({
  projectId,
  projectName,
}: {
  projectId: string
  projectName: string
}) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)

  const prompts = useMemo(
    () =>
      MCP_TRY_PROMPTS.filter((prompt) => {
        const navItem = PRODUCT_NAV_ITEMS[prompt.product]
        return !navItem || canSeeProjectNavItem(access, features, navItem)
      }),
    [access, features],
  )

  return (
    <section className="space-y-4">
      <div className="max-w-2xl space-y-1">
        <h2 className="text-[17px] font-semibold tracking-tight text-foreground">
          {t('Try it')}
        </h2>
        <p className="text-[13px] leading-relaxed text-pretty text-muted-foreground">
          {t(
            'Once your agent is connected, paste a prompt to see what it can do with Appwrite in this project.',
          )}
        </p>
      </div>
      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
        {prompts.map((prompt) => (
          <PromptCard
            key={prompt.product}
            prompt={prompt}
            projectName={projectName}
          />
        ))}
      </div>
    </section>
  )
}
