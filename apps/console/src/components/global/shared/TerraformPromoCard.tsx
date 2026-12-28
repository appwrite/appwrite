import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { ArrowUpRight, X } from 'lucide-react'
import { TerraformIcon } from '@/components/global/shared/TerraformIcon'
import { Button } from '@/components/ui/button'
import {
  Popover,
  PopoverAnchor,
  PopoverContent,
} from '@/components/ui/popover'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  getConsoleBannerById,
  TERRAFORM_PROMO_BANNER_ID,
} from '@/lib/console-banners'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const TERRAFORM_PROMO_BANNER = getConsoleBannerById(TERRAFORM_PROMO_BANNER_ID)!
const TERRAFORM_DOCS_PATH = '/docs/tooling/terraform'

type TokenKind = 'keyword' | 'string' | 'property' | 'plain'
type Token = readonly [kind: TokenKind, text: string]

const TOKEN_CLASS: Record<TokenKind, string> = {
  keyword: 'text-[var(--code-keyword)]',
  string: 'text-[var(--code-string)]',
  property: 'text-[var(--code-property)]',
  plain: 'text-[var(--code-plain)]',
}

function buildSnippet(projectId: string): Token[][] {
  return [
    [
      ['keyword', 'provider'],
      ['plain', ' '],
      ['string', '"appwrite"'],
      ['plain', ' {'],
    ],
    [
      ['property', '  project_id'],
      ['plain', ' = '],
      ['string', `"${projectId}"`],
    ],
    [
      ['property', '  api_key'],
      ['plain', '    = var.api_key'],
    ],
    [['plain', '}']],
    [],
    [
      ['keyword', 'resource'],
      ['plain', ' '],
      ['string', '"appwrite_tablesdb"'],
      ['plain', ' '],
      ['string', '"main"'],
      ['plain', ' {'],
    ],
    [
      ['property', '  id'],
      ['plain', '   = '],
      ['string', '"main"'],
    ],
    [
      ['property', '  name'],
      ['plain', ' = '],
      ['string', '"Main"'],
    ],
    [['plain', '}']],
  ]
}

/**
 * The Terraform provider card, anchored under the project header's Connect
 * button. Loaded by `TerraformPromoPopover` only while the promo runs.
 */
export function TerraformPromoCard({
  projectId,
  open,
  onShown,
  onSetUp,
  onDismiss,
  children,
}: {
  projectId: string
  open: boolean
  /** Called once per project when the card is first on screen. */
  onShown: () => void
  onSetUp: () => void
  onDismiss: () => void
  /** The Connect button. */
  children: ReactNode
}) {
  const t = useT()
  // Radix types the anchor as a div; it is the Connect button.
  const anchorRef = useRef<HTMLDivElement | null>(null)
  const [anchorShown, setAnchorShown] = useState(false)
  const snippet = useMemo(() => buildSnippet(projectId), [projectId])

  // The header hides the Connect button on narrow widths; the card must not
  // float without it.
  useEffect(() => {
    const anchor = anchorRef.current
    if (!anchor) return
    const sync = () => setAnchorShown(anchor.getClientRects().length > 0)
    sync()
    const observer = new ResizeObserver(sync)
    observer.observe(anchor)
    return () => observer.disconnect()
  }, [])

  const shown = open && anchorShown
  const shownForRef = useRef<string | null>(null)
  useEffect(() => {
    if (!shown || shownForRef.current === projectId) return
    shownForRef.current = projectId
    onShown()
  }, [onShown, projectId, shown])

  return (
    <Popover open={shown}>
      <PopoverAnchor asChild ref={anchorRef}>
        {children}
      </PopoverAnchor>
      <PopoverContent
        side="bottom"
        // Connect sits in the header's leading cluster, so the card opens
        // toward the empty side.
        align="start"
        sideOffset={12}
        collisionPadding={12}
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => event.preventDefault()}
        aria-label={t('Manage Appwrite with Terraform')}
        // Under dialogs (z-110) and sheets (z-120), above the page.
        className="z-[100] w-[360px] max-w-[calc(100vw-1.5rem)] overflow-visible p-0 shadow-lg"
      >
        {/* Caret over the Connect button's center. */}
        <span
          aria-hidden
          className="absolute -top-[6.5px] size-3 rotate-45 border-s border-t border-border bg-popover"
          style={{
            insetInlineStart:
              'calc(var(--radix-popper-anchor-width) / 2 - 6px)',
          }}
        />

        <div className="relative flex items-start gap-3 px-4 pt-4">
          <div className="flex size-9 shrink-0 items-center justify-center rounded-md border border-border bg-muted">
            <TerraformIcon
              variant="nav"
              className="size-5 text-[#844FBA] opacity-100 dark:opacity-100"
            />
          </div>
          <div className="min-w-0 flex-1 pe-6">
            <h4 className="text-[14px] font-semibold text-foreground">
              {t('Manage Appwrite with Terraform')}
            </h4>
            <p className="mt-1 text-[13px] leading-relaxed text-muted-foreground">
              {t(
                'You can now use our Terraform provider to manage this project as code. Define databases, storage, functions, and sites in .tf files.',
              )}
            </p>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={onDismiss}
            aria-label={t('Dismiss banner')}
            {...analyticsAttrs('terraform-promo-dismiss')}
            className="absolute end-2 top-2 size-7 text-muted-foreground hover:text-foreground"
          >
            <X className="size-4" aria-hidden />
          </Button>
        </div>

        <div
          className={cn(
            FORCE_LTR_CLASS,
            'mx-4 mt-3 overflow-hidden rounded-md border border-border bg-muted/30',
          )}
        >
          <div className="border-b border-border px-3 py-1.5 font-mono text-[11px] text-muted-foreground">
            main.tf
          </div>
          <pre className="overflow-x-auto px-3 py-2.5 font-mono text-[11px] leading-[1.6]">
            <code>
              {snippet.map((line, index) => (
                <div key={index} className="min-h-[1.6em] whitespace-pre">
                  {line.map(([kind, text], tokenIndex) => (
                    <span key={tokenIndex} className={TOKEN_CLASS[kind]}>
                      {text}
                    </span>
                  ))}
                </div>
              ))}
            </code>
          </pre>
        </div>

        <div className="flex gap-2 p-4">
          <Button
            type="button"
            size="sm"
            className="flex-1"
            onClick={onSetUp}
            {...analyticsAttrs(TERRAFORM_PROMO_BANNER.event!)}
          >
            {t('Set up Terraform')}
          </Button>
          <Button asChild size="sm" variant="outline" className="flex-1">
            <a
              href={TERRAFORM_DOCS_PATH}
              target="_blank"
              rel="noreferrer"
              {...analyticsAttrs('terraform-promo-docs')}
            >
              {t('Read docs')}
              <ArrowUpRight className="size-3.5" aria-hidden />
            </a>
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  )
}
