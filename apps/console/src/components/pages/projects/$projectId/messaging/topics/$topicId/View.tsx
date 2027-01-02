import { useState, useMemo, useEffect, useRef } from 'react'
import { useParams, useNavigate, useLocation } from '@tanstack/react-router'
import {
  Hash,
  Mail,
  Phone,
  Bell,
  Trash2} from 'lucide-react'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import {
  providersQueryOptions,
  useTopic,
  useTopicSubscribers,
  useProject,
  useOrganizationScopes} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import {
  canShowTopicSettingsTab,
  canWriteTopics} from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ServiceHeader, type Tab } from '../../../shared/ServiceHeader'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DetailResourceHeaderTitle } from '@/components/global/shared/ResourceTitleSwitcher'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { MessagingProviderIcon } from '@/components/global/shared/MessagingProviderIcon'
import { Badge } from '@/components/ui/badge'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow} from '@/components/ui/table'

import { toast } from 'sonner'
import { useT } from '@/lib/i18n/translate'
import { sdk } from '@/lib/appwrite/sdk'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import type { Models } from '@appwrite.io/console'
import { ID } from '@appwrite.io/console'
import { MessagingTargetsModal } from '../../_components/MessagingTargetsModal'
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle} from '@/components/ui/alert-dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger} from '@/components/ui/dropdown-menu'
const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

export type TopicSubscribersInitialData = {
  subscribers: Models.Subscriber[]
  total: number
}

export function View({
  initialSubscribers,
  initialTopic}: {
  initialSubscribers?: TopicSubscribersInitialData
  initialTopic?: Models.Topic
} = {}) {
  const t = useT()
  const { projectId, topicId } = useParams({
    strict: false})
  const navigate = useNavigate()
  const location = useLocation()
  const queryClient = useQueryClient()

  const [addTargetsOpen, setAddTargetsOpen] = useState(false)
  const [subscriberPendingDelete, setSubscriberPendingDelete] =
    useState<Models.Subscriber | null>(null)

  const { data: topic } = useTopic(projectId, topicId, initialTopic)
  const topicResolved = topic ?? initialTopic

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const showSettingsTab = canShowTopicSettingsTab(access, features)
  const canManageSubscribers = canWriteTopics(access, features)
  const subscribersPermissionTooltip = !canManageSubscribers
    ? t("You don't have permission to manage topic subscribers.")
    : undefined

  const [searchValue, setSearchValue] = useState('')
  const [debouncedSearch, setDebouncedSearch] = useState('')
  const searchDebounceRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  useEffect(() => {
    if (searchDebounceRef.current) clearTimeout(searchDebounceRef.current)
    searchDebounceRef.current = setTimeout(() => {
      setDebouncedSearch(searchValue.trim())
    }, 300)
    return () => {
      if (searchDebounceRef.current) clearTimeout(searchDebounceRef.current)
    }
  }, [searchValue])

  const [requestedPage, setRequestedPage] = useState(1)
  const [displayedPage, setDisplayedPage] = useState(1)
  const [pageSize, setPageSize] = useState(DEFAULT_PAGE_SIZE)

  useEffect(() => {
    setRequestedPage(1)
    setDisplayedPage(1)
  }, [debouncedSearch, topicId])

  const pageIndexedRequested = requestedPage - 1
  const pageIndexedDisplayed = displayedPage - 1

  const {
    isLoading: requestedLoading,
    isFetching: requestedFetching} = useTopicSubscribers(
    projectId,
    topicId,
    pageIndexedRequested,
    pageSize,
    debouncedSearch || undefined,
  )

  const {
    subscribers: displayedSubscribersRaw,
    total: displayedTotalRaw,
    isLoading: displayedLoading,
    isFetched: displayedFetched} = useTopicSubscribers(
    projectId,
    topicId,
    pageIndexedDisplayed,
    pageSize,
    debouncedSearch || undefined,
  )

  useEffect(() => {
    if (requestedFetching || requestedLoading) return
    if (requestedPage !== displayedPage) {
      setDisplayedPage(requestedPage)
    }
  }, [
    requestedFetching,
    requestedLoading,
    requestedPage,
    displayedPage,
  ])

  const subscribers = useMemo(() => {
    if (displayedFetched || displayedSubscribersRaw.length > 0) {
      return displayedSubscribersRaw
    }
    if (
      displayedPage === 1 &&
      !debouncedSearch &&
      initialSubscribers?.subscribers?.length
    ) {
      return initialSubscribers.subscribers
    }
    return []
  }, [
    displayedFetched,
    displayedSubscribersRaw,
    displayedPage,
    debouncedSearch,
    initialSubscribers,
  ])

  const subscribersTotal = useMemo(() => {
    if (displayedFetched || displayedTotalRaw > 0) {
      return displayedTotalRaw
    }
    if (
      displayedPage === 1 &&
      !debouncedSearch &&
      initialSubscribers != null
    ) {
      return initialSubscribers.total
    }
    return displayedTotalRaw
  }, [
    displayedFetched,
    displayedTotalRaw,
    displayedPage,
    debouncedSearch,
    initialSubscribers,
  ])

  // Same first page the Providers tab opens on, to name each target's provider.
  const { data: providersData } = useQuery({
    ...providersQueryOptions(projectId),
    enabled: !!projectId,
  })
  const providersById = useMemo(() => {
    const map: Record<string, Models.Provider> = {}
    for (const provider of providersData?.providers ?? []) {
      map[provider.$id] = provider
    }
    return map
  }, [providersData])

  const existingSubscriberTargetIds = useMemo(
    () => new Set(subscribers.map((s) => s.targetId)),
    [subscribers],
  )

  const addSubscribersMutation = useMutation({
    mutationFn: async (targetIds: string[]) => {
      if (!projectId || !topicId) {
        throw new Error('Project ID and Topic ID are required')
      }
      const projectSdk = sdk.forProject(projectId)
      await Promise.all(
        targetIds.map((targetId) =>
          projectSdk.messaging.createSubscriber({
            topicId,
            subscriberId: ID.unique(),
            targetId}),
        ),
      )
    },
    onSuccess: async (_, targetIds) => {
      await queryClient.refetchQueries({
        queryKey: ['subscribers', 'project', projectId, 'topic', topicId]})
      toast.success(
        targetIds.length === 1
          ? t('1 subscriber added')
          : t('{count} subscribers added').replace(
              '{count}',
              String(targetIds.length),
            ),
      )
      setAddTargetsOpen(false)
    },
    onError: (e: Error) => {
      toast.error(getErrorMessage(e) || t('Failed to add subscribers'))
    }})

  const deleteSubscriberMutation = useMutation({
    mutationFn: async (subscriber: Models.Subscriber) => {
      if (!projectId || !topicId) {
        throw new Error('Project ID and Topic ID are required')
      }
      const projectSdk = sdk.forProject(projectId)
      await projectSdk.messaging.deleteSubscriber({
        topicId,
        subscriberId: subscriber.$id})
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['subscribers', 'project', projectId, 'topic', topicId]})
      toast.success(t('Subscriber removed'))
      setSubscriberPendingDelete(null)
    },
    onError: (e: Error) => {
      toast.error(getErrorMessage(e) || t('Failed to remove subscriber'))
    }})

  const handleBack = () => {
    navigate({
      to: '/projects/$projectId/messaging/topics',
      params: { projectId: projectId! }})
  }

  const activeTab = useMemo(() => {
    const pathParts = location.pathname.split('/').filter(Boolean)
    const topicIndex = pathParts.findIndex(
      (part, idx) => part === 'topics' && pathParts[idx + 1] === topicId,
    )

    if (topicIndex >= 0 && pathParts[topicIndex + 2]) {
      const tabFromPath = pathParts[topicIndex + 2]
      if (tabFromPath === 'settings') {
        return 'settings'
      }
    }

    return 'subscribers'
  }, [location.pathname, topicId])

  const tabs: Tab[] = useMemo(
    () => [
      {
        id: 'subscribers',
        label: t('Subscribers'),
        to: '/projects/$projectId/messaging/topics/$topicId',
        params: {
          projectId: projectId as string,
          topicId: topicId as string}},
      ...(showSettingsTab
        ? [
            {
              id: 'settings' as const,
              label: t('Settings'),
              to: '/projects/$projectId/messaging/topics/$topicId/settings',
              params: {
                projectId: projectId as string,
                topicId: topicId as string}},
          ]
        : []),
    ],
    [projectId, topicId, showSettingsTab, t],
  )

  useEffect(() => {
    if (showSettingsTab || !projectId || !topicId) return
    if (activeTab === 'settings') {
      navigate({
        to: '/projects/$projectId/messaging/topics/$topicId',
        params: { projectId, topicId },
        replace: true})
    }
  }, [showSettingsTab, activeTab, projectId, topicId, navigate])

  if (!topicResolved) {
    return (
      <div className="flex items-center justify-center py-16">
        <div className="rounded-lg border border-border bg-card py-12 px-6 text-center">
          <p className="text-[13px] text-muted-foreground">{t('Topic not found')}</p>
        </div>
      </div>
    )
  }

  const showSubscribersFullLoading =
    activeTab === 'subscribers' &&
    displayedLoading &&
    subscribers.length === 0 &&
    !(initialSubscribers && displayedPage === 1 && !debouncedSearch)

  const handlePageChange = (page: number) => {
    setRequestedPage(page)
  }

  const handlePageSizeChange = (size: number) => {
    setPageSize(size)
    setRequestedPage(1)
    setDisplayedPage(1)
  }

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={
          <DetailResourceHeaderTitle
            kind="topic"
            label={topicResolved.name}
            resourceId={topicResolved.$id}
            projectId={projectId}
            back={{
              onClick: handleBack,
              'aria-label': t('Back to topics')}}
          />
        }
        tabs={tabs}
        activeTab={activeTab}
        searchPlaceholder={
          activeTab === 'subscribers' ? t('Search subscribers...') : undefined
        }
        searchValue={activeTab === 'subscribers' ? searchValue : undefined}
        onSearchChange={
          activeTab === 'subscribers'
            ? (value) => {
                setSearchValue(value)
                setRequestedPage(1)
                setDisplayedPage(1)
              }
            : undefined
        }
        createLabel={activeTab === 'subscribers' ? t('Add subscriber') : undefined}
        createAnalyticsAction={
          activeTab === 'subscribers' ? 'add-subscriber' : undefined
        }
        onCreate={
          activeTab === 'subscribers'
            ? () => setAddTargetsOpen(true)
            : undefined
        }
        createDisabled={
          activeTab === 'subscribers' ? !canManageSubscribers : undefined
        }
        createDisabledTooltip={
          activeTab === 'subscribers' ? subscribersPermissionTooltip : undefined
        }
        fullWidthBorder
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {activeTab === 'subscribers' ? (
          <>
            {showSubscribersFullLoading ? (
              <div className="rounded-lg border border-border bg-card py-12 text-center">
                <p className="text-[13px] text-muted-foreground">
                  {t('Loading subscribers...')}
                </p>
              </div>
            ) : subscribers.length > 0 ? (
              <>
                <div className="rounded-lg border border-border bg-card overflow-hidden">
                  <Table>
                    <TableHeader>
                      <TableRow className="hover:bg-transparent border-b border-border">
                        <TableHead className={HEAD_CLASS}>
                          {t('Subscriber')}
                        </TableHead>
                        <TableHead className={`${HEAD_CLASS} hidden md:table-cell`}>
                          {t('User')}
                        </TableHead>
                        <TableHead className={`${HEAD_CLASS} hidden sm:table-cell`}>
                          {t('Channel')}
                        </TableHead>
                        <TableHead className={`${HEAD_CLASS} hidden text-end lg:table-cell`}>
                          {t('Subscribed')}
                        </TableHead>
                        <TableHead className="px-4 py-3 w-[52px]" />
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {subscribers.map((subscriber) => (
                        <SubscriberRow
                          key={subscriber.$id}
                          projectId={projectId!}
                          subscriber={subscriber}
                          provider={
                            subscriber.target?.providerId
                              ? providersById[subscriber.target.providerId]
                              : undefined
                          }
                          canManage={canManageSubscribers}
                          permissionTooltip={subscribersPermissionTooltip}
                          onRemove={() => setSubscriberPendingDelete(subscriber)}
                        />
                      ))}
                    </TableBody>
                  </Table>
                </div>
                <Pagination
                  className="py-2"
                  currentPage={displayedPage}
                  totalItems={subscribersTotal}
                  pageSize={pageSize}
                  pageSizeOptions={[10, 25, 50, 100]}
                  onPageChange={handlePageChange}
                  onPageSizeChange={handlePageSizeChange}
                  itemLabel={t('subscribers')}
                />
              </>
            ) : (
              <EmptyState
                icon={Hash}
                title={t('No subscribers yet')}
                description={t('Add subscribers to this topic to start sending messages') /* pragma: allowlist secret */}
                isEmpty={!debouncedSearch}
                hasFilters={!!debouncedSearch}
                variant="card"
              />
            )}
          </>
        ) : null}
      </div>

      <MessagingTargetsModal
        open={addTargetsOpen}
        onOpenChange={setAddTargetsOpen}
        title={t('Add subscribers')}
        description={t('Select user targets to subscribe to this topic. Targets already subscribed are skipped.')}
        projectId={projectId}
        initialSelectedById={{} as Record<string, Models.Target | undefined>}
        onConfirm={(selectedById) => {
          const newTargetIds = Object.keys(selectedById).filter(
            (id) => !existingSubscriberTargetIds.has(id),
          )
          if (newTargetIds.length === 0) {
            toast.info(t('No new targets selected (or all are already subscribed)'))
            return
          }
          addSubscribersMutation.mutate(newTargetIds)
        }}
      />

      <AlertDialog
        open={subscriberPendingDelete != null}
        onOpenChange={(open) => {
          if (!open) setSubscriberPendingDelete(null)
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t('Remove subscriber?')}</AlertDialogTitle>
            <AlertDialogDescription className="text-[13px]">
              {t(
                'This subscriber will be removed from the topic. You can add them again later.',
              )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={deleteSubscriberMutation.isPending}>
              {t('Cancel')}
            </AlertDialogCancel>
            <Button
              disabled={
                !canManageSubscribers || deleteSubscriberMutation.isPending
              }
              onClick={() => {
                if (subscriberPendingDelete) {
                  deleteSubscriberMutation.mutate(subscriberPendingDelete)
                }
              }}
            >
              {t('Remove')}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}

const CHANNEL_ICONS = { email: Mail, sms: Phone, push: Bell } as const
const CHANNEL_LABELS = { email: 'Email', sms: 'SMS', push: 'Push' } as const

/**
 * A push target is named after its device when the app set a name; the
 * default name is its token, which says nothing to a person.
 */
function subscriberLabel(target: Models.Target | undefined) {
  if (!target) return null
  if (target.providerType !== 'push') return target.identifier || null
  const name = target.name?.trim()
  return name && name !== target.identifier ? name : null
}

/**
 * One subscriber: the address or device the topic reaches, who it belongs
 * to, and the channel and provider it goes out through. Opens the user.
 */
function SubscriberRow({
  projectId,
  subscriber,
  provider,
  canManage,
  permissionTooltip,
  onRemove,
}: {
  projectId: string
  subscriber: Models.Subscriber
  provider: Models.Provider | undefined
  canManage: boolean
  permissionTooltip?: string
  onRemove: () => void
}) {
  const t = useT()
  const navigate = useNavigate()
  const target = subscriber.target
  const channel = subscriber.providerType as keyof typeof CHANNEL_ICONS
  const ChannelIcon = CHANNEL_ICONS[channel] ?? Hash
  const label = subscriberLabel(target) ?? t('Push device')
  const userName = subscriber.userName?.trim()

  return (
    <TableRow
      className={subscriber.userId ? 'cursor-pointer' : undefined}
      onClick={(event) => {
        // Copy buttons and the row menu keep their own clicks.
        if ((event.target as HTMLElement).closest('button, [role="menuitem"]')) {
          return
        }
        if (!subscriber.userId) return
        void navigate({
          to: '/projects/$projectId/auth/users/$userId',
          params: { projectId, userId: subscriber.userId },
        })
      }}
    >
      <TableCell className="px-4 py-3">
        <div className="flex min-w-0 items-center gap-3">
          <span
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40"
            aria-hidden
          >
            {provider ? (
              <MessagingProviderIcon
                serviceKey={provider.provider}
                providerType={channel}
                className="h-4 w-4"
              />
            ) : (
              <ChannelIcon className="h-4 w-4 text-muted-foreground" />
            )}
          </span>
          <div className="min-w-0">
            <div className="flex min-w-0 items-center gap-2">
              <p
                className="max-w-[360px] truncate text-[13px] font-medium text-foreground"
                title={target?.identifier || label}
              >
                {label}
              </p>
              {target?.expired && (
                <Badge variant="warning" className="text-[10px] shrink-0">
                  {t('Expired')}
                </Badge>
              )}
            </div>
            <div className="mt-0.5">
              <CopyableId id={subscriber.targetId} size="xs" />
            </div>
          </div>
        </div>
      </TableCell>
      <TableCell className="hidden px-4 py-3 md:table-cell">
        <span
          className="block max-w-[240px] truncate text-[13px] text-foreground"
          title={userName || subscriber.userId}
        >
          {userName || subscriber.userId || '-'}
        </span>
      </TableCell>
      <TableCell className="hidden px-4 py-3 sm:table-cell">
        <div className="flex items-center gap-2">
          <ChannelIcon className="h-4 w-4 shrink-0 text-muted-foreground" />
          <div className="min-w-0">
            <p className="text-[13px] text-foreground">
              {t(CHANNEL_LABELS[channel] ?? subscriber.providerType)}
            </p>
            {provider && (
              <p
                className="max-w-[200px] truncate text-[12px] text-muted-foreground"
                title={provider.name}
              >
                {provider.name}
              </p>
            )}
          </div>
        </div>
      </TableCell>
      <TableCell className="hidden px-4 py-3 text-end lg:table-cell">
        <DateTooltip
          date={subscriber.$createdAt}
          className="text-[12px] text-muted-foreground"
        />
      </TableCell>
      <TableCell className="px-4 py-3 text-end">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <RowActionsMenuTrigger aria-label={t('Subscriber actions')} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem
              disabled={!canManage}
              title={permissionTooltip}
              onClick={onRemove}
            >
              <MenuItemContent icon={Trash2}>{t('Remove')}</MenuItemContent>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </TableCell>
    </TableRow>
  )
}
