import { useState } from 'react'
import { AlertCircle, CheckCircle2, Loader2, RefreshCw } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import type { GatewayProviderCreateType } from '@/lib/appwrite/gateway'
import { formatGatewayListTotal } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useGatewayModels,
  useUpdateGatewayProvider,
} from '@/lib/react-query/hooks'
import {
  getAppwriteErrorInfo,
  getErrorMessage,
} from '@/lib/utils/error-formatting'

const MAX_API_KEY_LENGTH = 1024

/**
 * The wizard is fullscreen, above the layer tooltips open on by default, so
 * the shared refresh button's tooltip would open behind it.
 */
const WIZARD_TOOLTIP_CLASS = 'z-[10070]'

interface ConnectionTestProps {
  projectId: string
  providerId: string
  type: GatewayProviderCreateType
}

/**
 * Asks a provider that was just created for its models, once: the answer says
 * whether the stored key works and how many models it opens. A key the
 * provider turns down can be replaced in place.
 */
export function ConnectionTest({
  projectId,
  providerId,
  type,
}: ConnectionTestProps) {
  const t = useT()
  const test = useGatewayModels(projectId, providerId, 0, 1)
  const updateMutation = useUpdateGatewayProvider(projectId)
  const [keyOpen, setKeyOpen] = useState(false)
  const [apiKey, setApiKey] = useState('')

  const isTesting = test.isFetching || !test.isFetched
  const failed = !isTesting && !!test.error
  const errorType = failed ? getAppwriteErrorInfo(test.error).type : null

  const handleUpdateKey = () => {
    const nextKey = apiKey.trim()
    if (!nextKey) return
    // The update reads the provider's models again, which runs the test again.
    updateMutation.mutate(
      { type, providerId, apiKey: nextKey },
      {
        onSuccess: () => {
          toast.success(t('API key updated'))
          setApiKey('')
          setKeyOpen(false)
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to update API key'))),
      },
    )
  }

  return (
    <div className="rounded-lg border border-border bg-card">
      <div className="flex items-center justify-between gap-3 px-4 py-3">
        <div className="flex min-w-0 items-start gap-3">
          <span className="flex h-[1lh] shrink-0 items-center text-[13px]">
            {isTesting ? (
              <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
            ) : failed ? (
              <AlertCircle className="h-4 w-4 text-destructive" />
            ) : (
              <CheckCircle2 className="h-4 w-4 text-green-600" />
            )}
          </span>
          <div className="min-w-0 space-y-0.5">
            <p className="text-[13px] font-medium text-foreground">
              {t('Connection test')}
            </p>
            {isTesting ? (
              <p className="text-[13px] text-muted-foreground">
                {t('Testing the connection…')}
              </p>
            ) : failed ? (
              <div className="space-y-0.5 text-[13px] text-destructive">
                {errorType ? (
                  <code className="block font-mono text-[12px]">
                    {errorType}
                  </code>
                ) : null}
                <p>{getErrorMessage(test.error)}</p>
              </div>
            ) : (
              <p className="text-[13px] text-muted-foreground">
                {test.total === 0
                  ? type === 'custom'
                    ? t(
                        'Connection works. This provider does not list its models.',
                      )
                    : t(
                        'Connection works. No models are available to this key.',
                      )
                  : test.total === 1
                    ? t('Connection works. 1 model available')
                    : t('Connection works. {count} models available').replace(
                        '{count}',
                        formatGatewayListTotal(test.total),
                      )}
              </p>
            )}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {failed && !keyOpen ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-9 text-[13px]"
              onClick={() => setKeyOpen(true)}
            >
              {t('Update key')}
            </Button>
          ) : null}
          <TooltipProvider delayDuration={0}>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void test.refetch()}
                  disabled={isTesting}
                  aria-label={t('Test again')}
                  className="h-9 w-9 shrink-0 border-border bg-transparent p-0 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-50"
                >
                  <RefreshCw className="h-4 w-4" />
                </Button>
              </TooltipTrigger>
              <TooltipContent side="bottom" className={WIZARD_TOOLTIP_CLASS}>
                <p>{t('Test again')}</p>
              </TooltipContent>
            </Tooltip>
          </TooltipProvider>
        </div>
      </div>

      {keyOpen ? (
        <div className="space-y-2 border-t border-border px-4 py-3">
          <Label htmlFor="gateway-provider-new-key">{t('New API key')}</Label>
          <div className="flex items-center gap-2">
            <Input
              id="gateway-provider-new-key"
              type="password"
              value={apiKey}
              onChange={(event) => setApiKey(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Enter') return
                event.preventDefault()
                handleUpdateKey()
              }}
              maxLength={MAX_API_KEY_LENGTH}
              autoComplete="new-password"
              disabled={updateMutation.isPending}
              autoFocus
            />
            <Button
              type="button"
              size="sm"
              className="h-9 text-[13px]"
              onClick={handleUpdateKey}
              disabled={!apiKey.trim() || updateMutation.isPending}
            >
              {t('Update')}
            </Button>
          </div>
          {updateMutation.error ? (
            <p className="text-[12px] text-destructive">
              {getErrorMessage(
                updateMutation.error,
                t('Failed to update API key'),
              )}
            </p>
          ) : (
            <p className="text-[12px] text-muted-foreground">
              {t(
                'The new key is checked with the provider before it replaces the old one.',
              )}
            </p>
          )}
        </div>
      ) : null}
    </div>
  )
}
