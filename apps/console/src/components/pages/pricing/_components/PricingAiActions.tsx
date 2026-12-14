'use client'

import { Check, Copy } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { ProductFeaturePublicIcon } from '@/components/pages/products/features/_components/ProductFeaturePublicIcon'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { MARKETING_SITE_ORIGIN } from '@/lib/marketing/urls'
import { PRICING_MD_PATH } from '@/lib/pricing/constants'

const prompt = `Read ${MARKETING_SITE_ORIGIN}${PRICING_MD_PATH} so I can ask questions about Appwrite pricing and which plan fits my project.`

const chatgptHref = `https://chatgpt.com/?hints=search&q=${encodeURIComponent(prompt)}`
const claudeHref = `https://claude.ai/new?q=${encodeURIComponent(prompt)}`

const actionClassName = 'font-normal text-[13px]'

/** Open the pricing page in an AI assistant, or copy it as Markdown. */
export function PricingAiActions() {
  const t = useT()
  const [copying, setCopying] = useState(false)
  const [copied, setCopied] = useState(false)

  const handleCopyMarkdown = async () => {
    setCopying(true)
    // Hand the clipboard a pending item so Safari keeps the click's user
    // activation while the Markdown loads.
    const markdown = fetch(PRICING_MD_PATH).then(async (response) => {
      if (!response.ok) throw new Error('Failed to fetch markdown')
      return new Blob([await response.text()], { type: 'text/plain' })
    })
    try {
      if (typeof ClipboardItem === 'undefined') {
        await navigator.clipboard.writeText(await (await markdown).text())
      } else {
        await navigator.clipboard.write([
          new ClipboardItem({ 'text/plain': markdown }),
        ])
      }
      setCopied(true)
      toast.success(t('Copied to clipboard'))
      setTimeout(() => setCopied(false), 2000)
    } catch {
      toast.error(t('Failed to copy'))
    } finally {
      setCopying(false)
    }
  }

  return (
    <div className="mt-5 flex flex-wrap items-center justify-center gap-x-1 gap-y-1">
      <Button variant="ghost" size="sm" className={actionClassName} asChild>
        <a
          href={chatgptHref}
          target="_blank"
          rel="noopener noreferrer"
          {...analyticsAttrs('pricing-ask-chatgpt')}
        >
          <ProductFeaturePublicIcon
            src="/icons/chatgpt.svg"
            tone="muted-foreground"
            className="size-3.5"
          />
          {t('Ask ChatGPT')}
        </a>
      </Button>
      <Button variant="ghost" size="sm" className={actionClassName} asChild>
        <a
          href={claudeHref}
          target="_blank"
          rel="noopener noreferrer"
          {...analyticsAttrs('pricing-ask-claude')}
        >
          <ProductFeaturePublicIcon
            src="/icons/claude.svg"
            tone="muted-foreground"
            className="size-3.5"
          />
          {t('Ask Claude')}
        </a>
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="sm"
        className={actionClassName}
        onClick={() => void handleCopyMarkdown()}
        disabled={copying}
        {...analyticsAttrs('pricing-copy-markdown')}
      >
        {copied ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
        {t('Copy as Markdown')}
      </Button>
    </div>
  )
}
