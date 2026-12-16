import type { ReactNode } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { GatewayProviderIcon } from '@/components/global/shared/GatewayProviderIcon'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { AIDataPolicy } from '@/lib/appwrite/ai'
import type { GatewayProvider } from '@/lib/appwrite/gateway'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { DataTermsBadges } from './DataTermsBadges'
import { ProviderStatusBadge } from './ProviderStatusBadge'
import { getProviderTypeName, isAppwriteProvider } from './use-gateway-access'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

interface ProvidersTableProps {
  projectId: string
  /** The project's providers, `appwrite` first. */
  providers: GatewayProvider[]
  /** The project's AI data policy, which a provider's terms are checked against. */
  policy: Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>
  /**
   * Row actions menu of a provider the project added. Without it the table is
   * a static preview: rows open nothing.
   */
  renderActions?: (provider: GatewayProvider) => ReactNode
  className?: string
}

/** The providers of a project: Appwrite's own and the ones it brought keys for. */
export function ProvidersTable({
  projectId,
  providers,
  policy,
  renderActions,
  className,
}: ProvidersTableProps) {
  const t = useT()
  const navigate = useNavigate()
  const interactive = !!renderActions

  return (
    <div
      className={cn(
        'overflow-hidden rounded-lg border border-border bg-card',
        className,
      )}
    >
      <Table>
        <TableHeader>
          <TableRow className="border-b border-border hover:bg-transparent">
            <TableHead className={HEAD_CLASS}>{t('Provider ID')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Provider')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Type')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Models')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Data terms')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('API key')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
            <TableHead className={cn(HEAD_CLASS, 'w-[60px] text-end')} />
          </TableRow>
        </TableHeader>
        <TableBody>
          {providers.map((provider) => {
            const builtIn = isAppwriteProvider(provider.$id)
            const params = { projectId, providerId: provider.$id }
            const name = (
              <div className="flex items-center gap-2">
                <GatewayProviderIcon type={provider.provider} size="md" />
                <span className="text-[13px] font-medium text-foreground">
                  {provider.name}
                </span>
              </div>
            )

            return (
              <TableRow
                key={provider.$id}
                className={cn(
                  'border-b border-border/50 transition-colors',
                  interactive && 'cursor-pointer hover:bg-muted/30',
                )}
                onClick={(event) => {
                  if (!interactive) return
                  const target = event.target as HTMLElement
                  if (
                    target.closest('button') ||
                    target.closest('a') ||
                    target.closest('[role="menu"]')
                  ) {
                    return
                  }
                  void navigate({
                    to: '/projects/$projectId/gateway/providers/$providerId',
                    params,
                  })
                }}
              >
                <TableCell className="px-4 py-3">
                  <CopyableId id={provider.$id} size="xs" />
                </TableCell>
                <TableCell className="px-4 py-3">
                  {interactive ? (
                    <Link
                      to="/projects/$projectId/gateway/providers/$providerId"
                      params={params}
                      className="block"
                    >
                      {name}
                    </Link>
                  ) : (
                    name
                  )}
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                  {getProviderTypeName(provider.provider, t)}
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] text-foreground">
                  {provider.models.length === 0
                    ? t('All')
                    : provider.models.length === 1
                      ? t('1 model allowed')
                      : t('{count} models allowed').replace(
                          '{count}',
                          String(provider.models.length),
                        )}
                </TableCell>
                <TableCell className="px-4 py-3">
                  {builtIn ? (
                    <span className="text-[13px] text-muted-foreground">
                      {t('Per model')}
                    </span>
                  ) : (
                    <DataTermsBadges terms={provider} />
                  )}
                </TableCell>
                <TableCell className="px-4 py-3 font-mono text-[12px] text-muted-foreground">
                  {provider.hint || '-'}
                </TableCell>
                <TableCell className="px-4 py-3">
                  <ProviderStatusBadge provider={provider} policy={policy} />
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
                  {!builtIn && renderActions ? (
                    <div
                      className="flex justify-end"
                      onClick={(event) => event.stopPropagation()}
                    >
                      {renderActions(provider)}
                    </div>
                  ) : null}
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}
