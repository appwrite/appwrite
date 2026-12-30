import { Copy, ExternalLink, Globe, Loader2, Lock } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useSandboxPorts, useUpdateSandboxPort } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'

interface PortsProps {
  projectId: string
  sandboxId: string
  /** Whether the user may make ports public or private (sandboxes.write). */
  canWrite: boolean
}

/**
 * Ports processes in the sandbox listen on, read from the sandbox as it runs,
 * and ports made public. A port is private until it is made public, which
 * gives it its own URL.
 */
export function Ports({ projectId, sandboxId, canWrite }: PortsProps) {
  const t = useT()
  const { ports, isLoading, error } = useSandboxPorts(projectId, sandboxId)
  const update = useUpdateSandboxPort(projectId, sandboxId)

  const toggle = (port: number, exposed: boolean) => {
    update.mutate(
      { port, exposed },
      {
        onSuccess: () => {
          toast.success(exposed ? t('Port is public') : t('Port is private'))
        },
        onError: (err) => {
          toast.error(getErrorMessage(err))
        },
      },
    )
  }

  return (
    <div className="flex flex-col gap-3">
      <p className="text-[13px] text-muted-foreground">
        {t(
          'Servers you start in the sandbox show up here. Ports are private until you make them public, which gives them a URL anyone can open.',
        )}
      </p>

      {ports.map(({ port, listening, exposed, url }) => {
        const pending = update.isPending && update.variables?.port === port

        return (
          <div
            key={port}
            className="flex flex-col gap-2 rounded-lg border border-border bg-card p-3"
          >
            <div className="flex items-center gap-2">
              <span
                aria-hidden="true"
                className={cn(
                  'h-2 w-2 rounded-full',
                  listening ? 'bg-green-500' : 'bg-muted-foreground/40',
                )}
              />
              <span className="font-mono text-[13px] font-medium text-foreground">
                {port}
              </span>
              <span className="flex items-center gap-1 text-[12px] text-muted-foreground">
                {exposed ? (
                  <Globe className="h-3 w-3" />
                ) : (
                  <Lock className="h-3 w-3" />
                )}
                {exposed ? t('Public') : t('Private')}
              </span>
              {!listening && (
                <span className="text-[12px] text-muted-foreground">
                  {t('Nothing listens on this port right now.')}
                </span>
              )}
            </div>
            {exposed && url && (
              <span
                dir="ltr"
                className="truncate font-mono text-[12px] text-muted-foreground"
              >
                {url}
              </span>
            )}
            <div className="flex flex-wrap gap-2">
              {exposed && url && (
                <>
                  <Button asChild size="sm" className="h-8 text-[13px]">
                    <a href={url} target="_blank" rel="noopener noreferrer">
                      <ExternalLink className="h-3.5 w-3.5 me-1.5" />
                      {t('Open preview')}
                    </a>
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    onClick={() => {
                      void navigator.clipboard.writeText(url)
                      toast.success(t('Copied to clipboard'))
                    }}
                  >
                    <Copy className="h-3.5 w-3.5 me-1.5" />
                    {t('Copy URL')}
                  </Button>
                </>
              )}
              <Button
                variant={exposed ? 'outline' : 'default'}
                size="sm"
                className="h-8 text-[13px]"
                disabled={!canWrite || pending}
                onClick={() => toggle(port, !exposed)}
              >
                {pending ? (
                  <Loader2 className="h-3.5 w-3.5 me-1.5 animate-spin" />
                ) : exposed ? (
                  <Lock className="h-3.5 w-3.5 me-1.5" />
                ) : (
                  <Globe className="h-3.5 w-3.5 me-1.5" />
                )}
                {exposed ? t('Make private') : t('Make public')}
              </Button>
            </div>
          </div>
        )
      })}

      {isLoading && ports.length === 0 && (
        <div className="flex justify-center py-6 text-muted-foreground">
          <Loader2 className="h-4 w-4 animate-spin" />
        </div>
      )}
      {!isLoading && ports.length === 0 && (
        <p className="rounded-lg border border-dashed border-border px-4 py-8 text-center text-[13px] text-muted-foreground">
          {error
            ? getErrorMessage(error)
            : t(
                'Nothing listens on a port yet. Start a server in the terminal, for example npm run dev, and it appears here.',
              )}
        </p>
      )}
    </div>
  )
}
