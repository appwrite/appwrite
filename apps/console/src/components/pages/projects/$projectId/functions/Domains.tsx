import { useState, useMemo, useRef, useEffect } from 'react'
import { useParams, useSearch } from '@tanstack/react-router'
import {
  AlertCircle,
  Loader2,
  FileText,
  Trash2,
  ExternalLink,
  Globe,
  Mail,
  Pencil,
} from 'lucide-react'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { Button } from '@/components/ui/button'
import { Pagination } from '@/components/global/shared/Pagination'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { EmptyState } from '@/components/global/shared/EmptyState'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  useFunctionDomains,
  useProject,
  useProjectFunction,
  useOrganizationDomains,
} from '@/lib/react-query/hooks'
import { VerifyDomain } from './_components/VerifyDomain'
import { DomainRecordsDialog } from '@/components/pages/projects/$projectId/settings/domains/DomainRecords'
import { ViewLogsDialog } from '@/components/pages/projects/$projectId/settings/domains/ViewLogs'
import { UpdateDomain } from '@/components/pages/projects/$projectId/settings/domains/UpdateDomain'
import { DeleteDomainDialog } from '@/components/pages/projects/$projectId/settings/domains/DeleteDomain'
import { ProxyRuleContextMenu } from '@/components/pages/projects/$projectId/settings/domains/ProxyRuleContextMenu'
import { RuleStatusBadge } from '@/components/pages/projects/$projectId/settings/domains/RuleStatusBadge'
import { CheckDomain } from '@/components/pages/projects/$projectId/settings/domains/CheckDomain'
import {
  isWaitingForDns,
} from '@/lib/utils/status-badge'
import {
  canRetryRule,
  canViewRuleLogs,
  getApexDomain,
} from '@/lib/utils/proxy-domains'
import { toast } from 'sonner'
import type { Models } from '@appwrite.io/console'
import { queryParamToMap } from '@/lib/table-filters'
import { DOMAINS_DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { useVisitUrl } from '@/hooks/use-visit-url'
import {
  DomainMonitorCell,
  DomainMonitorMenuItem,
  useDomainMonitorsShown,
} from '@/components/pages/projects/$projectId/monitors/_components/DomainMonitor'
import { isSmtpRule } from '@/lib/function-smtp-domain'
import { VerifySmtpDomain } from './domains/VerifySmtpDomain'

export function View() {
  const t = useT()
  const visitUrl = useVisitUrl()
  const monitorsShown = useDomainMonitorsShown()
  const { projectId, functionId } = useParams({ strict: false })
  const search = useSearch({ strict: false }) as {
    search?: string
    query?: string
  }
  const { project } = useProject(projectId)
  const [currentPage, setCurrentPage] = useState(0)
  const [pageSize, setPageSize] = useState(DOMAINS_DEFAULT_PAGE_SIZE)
  const [verifyOpen, setVerifyOpen] = useState(false)
  const [recordsOpen, setRecordsOpen] = useState(false)
  const [smtpVerifyOpen, setSmtpVerifyOpen] = useState(false)
  const [viewLogsOpen, setViewLogsOpen] = useState(false)
  const [deleteDomainOpen, setDeleteDomainOpen] = useState(false)
  const [updateRule, setUpdateRule] = useState<Models.ProxyRule | null>(null)
  const { data: func } = useProjectFunction(projectId, functionId)
  const [selectedRule, setSelectedRule] = useState<Models.ProxyRule | null>(
    null,
  )
  const [viewLogsRule, setViewLogsRule] = useState<Models.ProxyRule | null>(
    null,
  )

  const searchValue = search?.search ?? ''
  const filterMap = useMemo(
    () => queryParamToMap(search?.query ?? null),
    [search?.query],
  )
  const filterQueries =
    filterMap.size > 0 ? Array.from(filterMap.values()) : undefined

  const {
    data: domainsData,
    isLoading: domainsLoading,
    isFetching: domainsFetching,
    error: domainsError,
    refetch: refetchDomains,
  } = useFunctionDomains(
    projectId,
    functionId,
    currentPage,
    pageSize,
    searchValue,
    filterQueries,
  )

  const rulesFromApi = useMemo(
    () => domainsData?.rules ?? [],
    [domainsData?.rules],
  )
  const total = domainsData?.total || 0

  // Deleting the last domain on the last page leaves that page empty; step
  // back to the last page that still has rows so the table stays reachable.
  useEffect(() => {
    if (!domainsData || currentPage === 0) return
    const lastPage = Math.max(0, Math.ceil(domainsData.total / pageSize) - 1)
    if (currentPage > lastPage) setCurrentPage(lastPage)
  }, [domainsData, currentPage, pageSize])

  // Keep showing previous results while fetching new filter results (no empty state flash)
  const lastRulesRef = useRef<typeof rulesFromApi>([])
  useEffect(() => {
    if (!domainsFetching && rulesFromApi.length > 0) {
      lastRulesRef.current = rulesFromApi
    }
  }, [domainsFetching, rulesFromApi])
  const rules =
    domainsFetching && lastRulesRef.current.length > 0
      ? lastRulesRef.current
      : rulesFromApi

  const { domains: orgDomains } = useOrganizationDomains(
    project?.teamId,
    0,
    500,
  )
  const apexToOrgDomainId = useMemo(() => {
    const map = new Map<string, string>()
    for (const d of orgDomains) {
      if (d.domain) map.set(d.domain.toLowerCase(), d.$id)
    }
    return map
  }, [orgDomains])

  const handleRetry = (rule: Models.ProxyRule) => {
    openDialogAfterOverlayCloses(() => {
      setSelectedRule(rule)
      if (isSmtpRule(rule)) {
        setSmtpVerifyOpen(true)
      } else {
        setVerifyOpen(true)
      }
    })
  }

  const handleRecords = (rule: Models.ProxyRule) => {
    // While DNS is pending, the records dialog is where the domain is verified
    if (isWaitingForDns(rule)) return handleRetry(rule)
    openDialogAfterOverlayCloses(() => {
      setSelectedRule(rule)
      setRecordsOpen(true)
    })
  }

  const handleViewLogs = (rule: Models.ProxyRule) => {
    openDialogAfterOverlayCloses(() => {
      setViewLogsRule(rule)
      setViewLogsOpen(true)
    })
  }

  const handleUpdate = (rule: Models.ProxyRule) => {
    openDialogAfterOverlayCloses(() => setUpdateRule(rule))
  }

  const handleDelete = (rule: Models.ProxyRule) => {
    openDialogAfterOverlayCloses(() => {
      setSelectedRule(rule)
      setDeleteDomainOpen(true)
    })
  }

  const getOrganizationDomainId = (rule: Models.ProxyRule) => {
    const apex = getApexDomain(rule.domain)
    return apex ? apexToOrgDomainId.get(apex.toLowerCase()) : undefined
  }

  if (domainsLoading && rules.length === 0 && !domainsFetching) {
    return (
      <div className="mx-auto w-full max-w-7xl px-4 pb-4 sm:px-6 sm:pb-6">
        <div className="flex items-center justify-center py-12">
          <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
        </div>
      </div>
    )
  }

  const hasFilters = filterMap.size > 0 || !!searchValue
  const domainsErrorContent = (
    <div className="mx-auto w-full max-w-7xl px-4 py-4 sm:px-6">
      <EmptyState
        icon={AlertCircle}
        title={t('Failed to load domains')}
        description={getErrorMessage(domainsError)}
        variant="card"
        iconSize="md"
        action={
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              void refetchDomains()
            }}
          >
            {t('Try again')}
          </Button>
        }
      />
    </div>
  )
  const domainsContent =
    rules.length === 0 ? (
      <div className="mx-auto w-full max-w-7xl px-4 pb-4 sm:px-6 sm:pb-6">
        <EmptyState
          icon={Globe}
          title={hasFilters ? undefined : t('No domains yet')}
          description={
            hasFilters
              ? undefined
              : t(
                  'Connect a custom domain to your function for a branded experience',
                )
          }
          isEmpty={!hasFilters}
          hasFilters={hasFilters}
          variant="card"
          iconSize="md"
        />
      </div>
    ) : (
      <div className="mx-auto w-full max-w-7xl px-4 pb-4 sm:px-6 sm:pb-6">
        <div className="space-y-0">
          <div className="rounded-lg border border-border bg-card overflow-hidden">
            <Table>
              <TableHeader>
                <TableRow className="hover:bg-transparent border-b border-border">
                  <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                    {t('Domain')}
                  </TableHead>
                  <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                    {t('Type')}
                  </TableHead>
                  <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                    {t('Status')}
                  </TableHead>
                  {monitorsShown && (
                    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                      {t('Monitor')}
                    </TableHead>
                  )}
                  <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                    {t('Created')}
                  </TableHead>
                  <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end w-[80px]"></TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rules.map((rule) => {
                  const isEmail = isSmtpRule(rule)

                  return (
                    <ProxyRuleContextMenu
                      key={rule.$id}
                      projectId={projectId!}
                      rule={rule}
                      onViewLogs={handleViewLogs}
                      onUpdate={isSmtpRule(rule) ? undefined : setUpdateRule}
                      onRecords={handleRecords}
                      onDelete={handleDelete}
                      uptime
                    >
                      <TableRow
                        className="cursor-pointer"
                        // The row opens its DNS records; its links and buttons keep their own action.
                        onClick={(event) => {
                          if (
                            (event.target as HTMLElement).closest('a, button')
                          )
                            return
                          handleRecords(rule)
                        }}
                      >
                        <TableCell className="px-4 py-3">
                          {isEmail ? (
                            <span className="inline-flex items-center gap-1.5 font-mono text-[13px] font-medium">
                              {rule.domain}
                              <Mail className="h-3 w-3 text-muted-foreground shrink-0" />
                            </span>
                          ) : (
                            <a
                              href={visitUrl(rule.domain)}
                              target="_blank"
                              rel="noopener noreferrer"
                              className="inline-flex items-center gap-1.5 font-mono text-[13px] font-medium link-neutral"
                            >
                              {rule.domain}
                              <ExternalLink className="h-3 w-3 text-muted-foreground shrink-0" />
                            </a>
                          )}
                        </TableCell>
                        <TableCell className="px-4 py-3 text-[13px]">
                          {isEmail ? (
                            <span>{t('Email')}</span>
                          ) : rule.redirectUrl ? (
                            <span>
                              {t('Redirect to')} {rule.redirectUrl}
                            </span>
                          ) : rule.deploymentVcsProviderBranch ? (
                            <span>
                              {t('Deployed from')}{' '}
                              {rule.deploymentVcsProviderBranch}
                            </span>
                          ) : (
                            <span>{t('Active deployment')}</span>
                          )}
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <div className="flex items-center gap-2">
                            <RuleStatusBadge rule={rule} />
                            <CheckDomain
                              projectId={projectId ?? ''}
                              region={project?.region}
                              rule={rule}
                              organizationDomainId={getOrganizationDomainId(
                                rule,
                              )}
                            />
                            {canRetryRule(rule) && !isWaitingForDns(rule) && (
                              <Button
                                variant="link"
                                size="sm"
                                className="h-auto p-0 text-[13px]"
                                onClick={() => handleRetry(rule)}
                              >
                                {t('Retry')}
                              </Button>
                            )}
                          </div>
                        </TableCell>
                        {monitorsShown && (
                          <TableCell className="px-4 py-3">
                            <DomainMonitorCell
                              projectId={projectId!}
                              rule={rule}
                            />
                          </TableCell>
                        )}
                        <TableCell className="px-4 py-3">
                          <DateTooltip
                            date={rule.$createdAt}
                            className="text-[12px] text-muted-foreground"
                            live
                          />
                        </TableCell>
                        <TableCell
                          className="px-4 py-3 text-end"
                          // Its menu renders in a portal, whose clicks still bubble to the row.
                          onClick={(event) => event.stopPropagation()}
                        >
                          <div className="flex justify-end">
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <RowActionsMenuTrigger />
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end">
                                <DropdownMenuItem
                                  onClick={() => handleRecords(rule)}
                                >
                                  <MenuItemContent icon={Globe}>
                                    {t('Records')}
                                  </MenuItemContent>
                                </DropdownMenuItem>
                                {canViewRuleLogs(rule) && (
                                  <DropdownMenuItem
                                    onClick={() => handleViewLogs(rule)}
                                  >
                                    <MenuItemContent icon={FileText}>
                                      {t('Logs')}
                                    </MenuItemContent>
                                  </DropdownMenuItem>
                                )}
                                {!isSmtpRule(rule) && (
                                  <DropdownMenuItem
                                    onClick={() => handleUpdate(rule)}
                                  >
                                    <MenuItemContent icon={Pencil}>
                                      {t('Update')}
                                    </MenuItemContent>
                                  </DropdownMenuItem>
                                )}
                                <DomainMonitorMenuItem
                                  projectId={projectId!}
                                  rule={rule}
                                />
                                <DropdownMenuItem
                                  onClick={() => handleDelete(rule)}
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
                    </ProxyRuleContextMenu>
                  )
                })}
              </TableBody>
            </Table>
          </div>

          <Pagination
            currentPage={currentPage + 1}
            totalItems={total}
            pageSize={pageSize}
            pageSizeOptions={[10, 25, 50, 100]}
            onPageChange={(page) => setCurrentPage(page - 1)}
            onPageSizeChange={(size) => {
              setPageSize(size)
              setCurrentPage(0)
            }}
            itemLabel="domains"
            className="mt-0"
          />
        </div>
      </div>
    )

  return (
    <>
      {domainsError ? domainsErrorContent : domainsContent}
      {selectedRule && (
        <>
          {isSmtpRule(selectedRule) ? (
            <VerifySmtpDomain
              open={smtpVerifyOpen}
              onOpenChange={setSmtpVerifyOpen}
              projectId={projectId ?? ''}
              region={project?.region}
              rule={selectedRule}
              onVerifySuccess={() => setSelectedRule(null)}
            />
          ) : null}
          <VerifyDomain
            open={verifyOpen}
            onOpenChange={setVerifyOpen}
            projectId={projectId ?? ''}
            rule={rules.find((r) => r.$id === selectedRule.$id) ?? selectedRule}
            region={project?.region}
            organizationDomainId={getOrganizationDomainId(selectedRule)}
            onVerifySuccess={() => setSelectedRule(null)}
          />
          <DomainRecordsDialog
            open={recordsOpen}
            onOpenChange={setRecordsOpen}
            rule={rules.find((r) => r.$id === selectedRule.$id) ?? selectedRule}
            region={project?.region}
            resourceType="function"
          />
          <DeleteDomainDialog
            open={deleteDomainOpen}
            onOpenChange={setDeleteDomainOpen}
            projectId={projectId ?? ''}
            region={project?.region}
            rule={selectedRule}
            onDeleteSuccess={() => {
              toast.success(t('Domain has been deleted'))
              setDeleteDomainOpen(false)
              setSelectedRule(null)
            }}
          />
        </>
      )}
      {updateRule && (
        <UpdateDomain
          key={updateRule.$id}
          open
          onOpenChange={(open) => {
            if (!open) setUpdateRule(null)
          }}
          projectId={projectId ?? ''}
          region={project?.region}
          rule={updateRule}
          resourceType="function"
          resourceId={functionId ?? ''}
          installationId={func?.installationId}
          providerRepositoryId={func?.providerRepositoryId}
        />
      )}
      {viewLogsRule && (
        <ViewLogsDialog
          open={viewLogsOpen}
          onOpenChange={(open) => {
            setViewLogsOpen(open)
            if (!open) setViewLogsRule(null)
          }}
          rule={rules.find((r) => r.$id === viewLogsRule.$id) ?? viewLogsRule}
        />
      )}
    </>
  )
}
