import { Link, useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import {
  Copy,
  ExternalLink,
  FileJson,
  Link2,
  Pencil,
  Square,
  Trash2,
} from 'lucide-react'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  MenuItemContent,
  MenuItemIcon,
} from '@/components/global/shared/ContextMenuIcon'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { useT } from '@/lib/i18n/translate'
import { fetchDistributionListing } from '@/lib/react-query/hooks'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { PlatformIcon, platformLabel } from '../../../_components/platform'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

type ListingsTableProps = {
  projectId: string
  appId: string
  listings: Models.DistributionListing[]
  canWrite: boolean
  onDelete: (listing: Models.DistributionListing) => void
}

function listingPath(
  projectId: string,
  appId: string,
  listingId: string,
): string {
  return `/projects/${projectId}/distribution/${appId}/listings/${listingId}`
}

export function ListingsTable({
  projectId,
  appId,
  listings,
  canWrite,
  onDelete,
}: ListingsTableProps) {
  const t = useT()
  const navigate = useNavigate()
  const writeReason = canWrite
    ? undefined
    : t("You don't have permission to update listings.")

  const open = (listing: Models.DistributionListing) =>
    void navigate({
      to: '/projects/$projectId/distribution/$appId/listings/$listingId',
      params: { projectId, appId, listingId: listing.$id },
    })

  return (
    <div className="rounded-lg border border-border bg-card">
      <Table>
        <TableHeader>
          <TableRow className="hover:bg-transparent border-b border-border">
            <TableHead className={HEAD_CLASS}>{t('Platform')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Locale')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Revision')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Screenshots')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Updated')}</TableHead>
            <TableHead className={`${HEAD_CLASS} text-end w-[80px]`} />
          </TableRow>
        </TableHeader>
        <TableBody>
          {listings.map((listing) => {
            const url = buildConsoleUrl(
              listingPath(projectId, appId, listing.$id),
            )
            const name = `${platformLabel(listing.platform)} ${listing.locale}`
            return (
              <TableRow
                key={listing.$id}
                data-testid={`listing-${listing.$id}`}
                className="cursor-pointer"
                onClick={() => open(listing)}
              >
                <TableCell className="px-4 py-3">
                  <span className="flex items-center gap-1.5 text-[13px] font-medium text-foreground">
                    <PlatformIcon
                      platform={listing.platform}
                      className="text-muted-foreground"
                    />
                    {platformLabel(listing.platform)}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <Link
                    to="/projects/$projectId/distribution/$appId/listings/$listingId"
                    params={{ projectId, appId, listingId: listing.$id }}
                    className="font-mono text-[13px] text-foreground hover:underline"
                    dir="ltr"
                    onClick={(event) => event.stopPropagation()}
                  >
                    {listing.locale}
                  </Link>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <span className="text-[13px] tabular-nums">
                    {listing.revision}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <span className="text-[13px] tabular-nums">
                    {listing.screenshots.length}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <DateTooltip date={listing.$updatedAt} />
                </TableCell>
                <TableCell
                  className="px-4 py-3 text-end"
                  onClick={(event) => event.stopPropagation()}
                >
                  <div className="flex justify-end">
                    <DropdownMenu>
                      <DropdownMenuTrigger asChild>
                        <RowActionsMenuTrigger
                          aria-label={`${t('Actions for')} ${name}`}
                        />
                      </DropdownMenuTrigger>
                      <DropdownMenuContent align="end" className="w-56">
                        <DropdownMenuItem
                          disabled={!canWrite}
                          title={writeReason}
                          onSelect={() => open(listing)}
                        >
                          <MenuItemContent icon={Pencil}>
                            {t('Update')}
                          </MenuItemContent>
                        </DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuSub>
                          <DropdownMenuSubTrigger>
                            <MenuItemIcon icon={Copy} />
                            {t('Copy')}
                          </DropdownMenuSubTrigger>
                          <DropdownMenuSubContent>
                            <DropdownMenuItem
                              onClick={() =>
                                void copyToClipboard('ID', listing.$id)
                              }
                            >
                              <MenuItemContent icon={Copy}>
                                {t('Copy ID')}
                              </MenuItemContent>
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              onClick={() => void copyToClipboard('Link', url)}
                            >
                              <MenuItemContent icon={Link2}>
                                {t('Copy link')}
                              </MenuItemContent>
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              onClick={() =>
                                void copyResourceAsJson(() =>
                                  fetchDistributionListing(
                                    projectId,
                                    appId,
                                    listing.$id,
                                  ),
                                )
                              }
                            >
                              <MenuItemContent icon={FileJson}>
                                {t('Copy as JSON')}
                              </MenuItemContent>
                            </DropdownMenuItem>
                          </DropdownMenuSubContent>
                        </DropdownMenuSub>
                        <DropdownMenuItem onClick={() => openInNewTab(url)}>
                          <MenuItemContent icon={ExternalLink}>
                            {t('Open in new tab')}
                          </MenuItemContent>
                        </DropdownMenuItem>
                        <DropdownMenuItem onClick={() => openInNewWindow(url)}>
                          <MenuItemContent icon={Square}>
                            {t('Open in new window')}
                          </MenuItemContent>
                        </DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem
                          disabled={!canWrite}
                          title={writeReason}
                          onSelect={() =>
                            openDialogAfterOverlayCloses(() =>
                              onDelete(listing),
                            )
                          }
                        >
                          <MenuItemContent icon={Trash2}>
                            {t('Delete')}
                          </MenuItemContent>
                        </DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </div>
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}
