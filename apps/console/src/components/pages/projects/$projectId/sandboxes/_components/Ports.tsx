import { ExternalLink, RefreshCw } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { useSandboxPorts } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

interface PortsProps {
  projectId: string
  sandboxId: string
}

/** Ports processes in the sandbox listen on, read from the sandbox as it runs. */
export function Ports({ projectId, sandboxId }: PortsProps) {
  const t = useT()
  const { ports, isLoading, isFetching, error, refetch } = useSandboxPorts(
    projectId,
    sandboxId,
  )

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-[13px] text-muted-foreground">
          {t(
            'Servers you start in the sandbox show up here with a public preview URL.',
          )}
        </p>
        <Button
          variant="outline"
          size="sm"
          className="h-8 w-8 p-0"
          aria-label={t('Refresh')}
          disabled={isFetching}
          onClick={() => void refetch()}
        >
          <RefreshCw className="h-3.5 w-3.5" />
        </Button>
      </div>

      <div className="rounded-lg border border-border bg-card overflow-hidden">
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent border-b border-border">
              <TableHead className={`${HEAD_CLASS} w-[120px]`}>
                {t('Port')}
              </TableHead>
              <TableHead className={HEAD_CLASS}>{t('Preview URL')}</TableHead>
              <TableHead className={`${HEAD_CLASS} text-end w-[100px]`} />
            </TableRow>
          </TableHeader>
          <TableBody>
            {ports.map(({ port, url }) => (
              <TableRow
                key={port}
                className="border-b border-border/50 hover:bg-muted/30"
              >
                <TableCell className="px-4 py-2.5 font-mono text-[13px] text-foreground">
                  {port}
                </TableCell>
                <TableCell className="px-4 py-2.5">
                  {url ? (
                    <CopyableId
                      id={url}
                      variant="inline"
                      size="md"
                      dir="ltr"
                      constrainToContainer
                      copyToastLabel={t('Preview URL')}
                    />
                  ) : (
                    <span className="text-[13px] text-muted-foreground">
                      {t('Previews are not available in this region.')}
                    </span>
                  )}
                </TableCell>
                <TableCell className="px-4 py-2.5 text-end">
                  {url && (
                    <Button
                      asChild
                      variant="ghost"
                      size="sm"
                      className="h-7 w-7 p-0"
                    >
                      <a
                        href={url}
                        target="_blank"
                        rel="noopener noreferrer"
                        aria-label={t('Open preview')}
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                      </a>
                    </Button>
                  )}
                </TableCell>
              </TableRow>
            ))}
            {!isLoading && ports.length === 0 && (
              <TableRow className="hover:bg-transparent">
                <TableCell
                  colSpan={3}
                  className="px-4 py-8 text-center text-[13px] text-muted-foreground"
                >
                  {error
                    ? getErrorMessage(error)
                    : t(
                        'Nothing listens on a port yet. Start a server in the terminal, for example npm run dev, and it appears here.',
                      )}
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
    </div>
  )
}
