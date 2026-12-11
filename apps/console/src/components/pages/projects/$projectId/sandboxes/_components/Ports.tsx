import { Copy, ExternalLink, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useSandboxPorts } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

interface PortsProps {
  projectId: string
  sandboxId: string
}

/** Ports processes in the sandbox listen on, read from the sandbox as it runs. */
export function Ports({ projectId, sandboxId }: PortsProps) {
  const t = useT()
  const { ports, isLoading, error } = useSandboxPorts(projectId, sandboxId)

  return (
    <div className="flex flex-col gap-3">
      <p className="text-[13px] text-muted-foreground">
        {t(
          'Servers you start in the sandbox show up here with a public preview URL.',
        )}
      </p>

      {ports.map(({ port, url }) => (
        <div
          key={port}
          className="flex flex-col gap-2 rounded-lg border border-border bg-card p-3"
        >
          <div className="flex items-center gap-2">
            <span
              aria-hidden="true"
              className="h-2 w-2 rounded-full bg-green-500"
            />
            <span className="font-mono text-[13px] font-medium text-foreground">
              {port}
            </span>
          </div>
          {url ? (
            <>
              <span
                dir="ltr"
                className="truncate font-mono text-[12px] text-muted-foreground"
              >
                {url}
              </span>
              <div className="flex gap-2">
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
              </div>
            </>
          ) : (
            <span className="text-[13px] text-muted-foreground">
              {t('Previews are not available in this region.')}
            </span>
          )}
        </div>
      ))}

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
