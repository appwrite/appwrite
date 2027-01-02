import { useState, useEffect, useMemo, useRef } from 'react'
import { AlertTriangle, Key } from 'lucide-react'
import { getRouteApi, useParams } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { ServiceHeader } from '../shared/ServiceHeader'
import { ApiKeysList } from '../shared/ApiKeysList'
import { ApiKeyDrawer, type ApiKeyFormData } from './ApiKeyDrawer'
import { ApiKeysEmptyState } from './_components/ApiKeysEmptyState'
import {
  useApiKeys,
  useCreateApiKey,
  useUpdateApiKey,
  useDeleteApiKey,
  fetchApiKeys,
  useProject,
  useOrganizationScopes,
  consoleProjectScopesQueryOptions,
} from '@/lib/react-query/hooks'
import { parseApiKeyPrefill } from '@/lib/api-keys/create-link'
import { canCreateKey } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import type { ApiKey } from '../shared/ApiKeysList'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { closeDialogBeforeOverlayUnmount } from '@/lib/utils/overlay-lock'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/global/shared/EmptyState'
import type { Models } from '@appwrite.io/console'

export type ApiKeysInitialData = {
  project?: Awaited<
    ReturnType<typeof import('@/lib/react-query/hooks').fetchProject>
  >
  apiKeys: ApiKey[]
  /** Raw listKeys response from loader; passed to useApiKeys to avoid duplicate fetch */
  apiKeysRaw?: Models.KeyList | null
}

type ViewProps = {
  initialData?: ApiKeysInitialData
}

const apiKeysRouteApi = getRouteApi('/_public/projects/$projectId/api-keys')

export function View({ initialData }: ViewProps = {}) {
  const t = useT()
  const { projectId } = useParams({
    strict: false,
  })
  const navigate = apiKeysRouteApi.useNavigate()
  const search = apiKeysRouteApi.useSearch()
  const prefill = useMemo(
    () => parseApiKeyPrefill({ name: search.name, scopes: search.scopes }),
    [search.name, search.scopes],
  )
  const [searchValue, setSearchValue] = useState('')
  const [createDrawerOpen, setCreateDrawerOpen] = useState(false)
  const [updateDrawerOpen, setUpdateDrawerOpen] = useState(false)
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false)
  const [selectedKeyId, setSelectedKeyId] = useState<string | null>(null)
  const [copiedField, setCopiedField] = useState<string | null>(null)
  const [createdKeySecret, setCreatedKeySecret] = useState<string | null>(null)

  // Fetch API keys; pass loader prefetch as initialData to avoid duplicate fetch
  const { apiKeys: apiKeysFromHook, isLoading } = useApiKeys(projectId, {
    initialData: initialData?.apiKeysRaw,
  })
  const apiKeys =
    apiKeysFromHook?.length || initialData?.apiKeysRaw
      ? apiKeysFromHook
      : (initialData?.apiKeys ?? [])
  const showLoading = isLoading && apiKeys.length === 0 && !initialData

  // Filter API keys based on search
  const filteredApiKeys = apiKeys.filter((key) =>
    key.name.toLowerCase().includes(searchValue.toLowerCase()),
  )

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access, isLoading: accessLoading } = useOrganizationScopes(
    project?.teamId,
  )
  const noCreatePermission = !canCreateKey(access, features)

  // Prefilled links keep only scopes the server lists, so a typo never fails the create.
  const scopeCatalogQuery = useQuery({
    ...consoleProjectScopesQueryOptions(),
    enabled: !!prefill?.scopes,
  })
  const scopeCatalog = scopeCatalogQuery.data
  // Loaded or failed. The drawer waits for it, so its scopes never change while it is open.
  const scopeCatalogSettled = !prefill?.scopes || !scopeCatalogQuery.isPending
  // Without the catalog none of the link's scopes are checked, so none apply;
  // the scope picker shows the load error instead.
  const prefillScopes = useMemo(() => {
    if (!prefill?.scopes || !scopeCatalog) return undefined
    const known = new Set(scopeCatalog.scopes.map((scope) => scope.$id))
    return prefill.scopes.filter((scope) => known.has(scope))
  }, [prefill, scopeCatalog])

  // Open the create drawer once for a prefilled link, after access and the scope catalog are known.
  const prefillHandledRef = useRef(false)
  useEffect(() => {
    if (
      !prefill ||
      prefillHandledRef.current ||
      !project ||
      accessLoading ||
      !scopeCatalogSettled
    ) {
      return
    }
    prefillHandledRef.current = true
    if (noCreatePermission) return
    setCreateDrawerOpen(true)
  }, [prefill, project, accessLoading, scopeCatalogSettled, noCreatePermission])
  // A member without keys.write sees why on the page, not in a toast: on a
  // first load the effect above can run before the lazily loaded toaster
  // listens, and sonner drops toasts fired before then.
  const prefillDenied =
    !!prefill && !!project && !accessLoading && noCreatePermission

  // Clear selection when search changes
  useEffect(() => {
    setSelectedKeyId(null)
    setDeleteDialogOpen(false)
  }, [searchValue])

  // A generation links here with the key it was created with: its drawer opens
  // once, then the param leaves the URL.
  const linkedKeyId = search.keyId
  const isLinkedKeyListed = apiKeys.some((key) => key.id === linkedKeyId)
  useEffect(() => {
    if (!projectId || !linkedKeyId || isLoading) return
    if (isLinkedKeyListed) {
      setSelectedKeyId(linkedKeyId)
      setUpdateDrawerOpen(true)
    }
    void navigate({
      to: '/projects/$projectId/api-keys',
      params: { projectId },
      replace: true,
    })
  }, [projectId, linkedKeyId, isLinkedKeyListed, isLoading, navigate])

  const handleSearchChange = (value: string) => {
    setSearchValue(value)
  }

  // Create mutation
  const createMutation = useCreateApiKey(projectId)

  // Update mutation
  const updateMutation = useUpdateApiKey(projectId)

  // Delete mutation
  const deleteMutation = useDeleteApiKey(projectId)

  const handleCreate = (data: ApiKeyFormData) => {
    createMutation.mutate(data, {
      onSuccess: (createdKey) => {
        toast.success(t('API key created successfully'))
        if (createdKey?.secret) {
          setCreatedKeySecret(createdKey.secret)
          // Keep drawer open so user can copy the key
        } else {
          setCreateDrawerOpen(false)
        }
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error) || t('Failed to create API key'))
      },
    })
  }

  const handleUpdate = (keyId: string) => {
    setSelectedKeyId(keyId)
    setUpdateDrawerOpen(true)
  }

  const handleUpdateSubmit = (data: ApiKeyFormData) => {
    if (!selectedKeyId) return

    updateMutation.mutate(
      {
        keyId: selectedKeyId,
        ...data,
      },
      {
        onSuccess: () => {
          toast.success(t('API key updated successfully'))
          setUpdateDrawerOpen(false)
          setSelectedKeyId(null)
        },
        onError: (error: Error) => {
          toast.error(getErrorMessage(error) || t('Failed to update API key'))
        },
      },
    )
  }

  const handleDelete = (keyId: string) => {
    setSelectedKeyId(keyId)
    setDeleteDialogOpen(true)
  }

  const confirmDelete = () => {
    if (!selectedKeyId) return

    const keyId = selectedKeyId
    closeDialogBeforeOverlayUnmount(() => {
      setDeleteDialogOpen(false)
      setSelectedKeyId(null)
    })

    deleteMutation.mutate(keyId, {
      onSuccess: () => {
        toast.success(t('API key deleted successfully'))
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error) || t('Failed to delete API key'))
      },
    })
  }

  const handleCopy = (text: string, field: string) => {
    navigator.clipboard.writeText(text)
    setCopiedField(field)
    setTimeout(() => setCopiedField(null), 2000)
  }

  const selectedKey = selectedKeyId
    ? apiKeys.find((key) => key.id === selectedKeyId)
    : null

  // Get the full key data for update (we need to fetch it from the API)
  const [updateKeyData, setUpdateKeyData] = useState<Models.Key | null>(null)

  useEffect(() => {
    if (updateDrawerOpen && selectedKeyId) {
      // Fetch the full key data for update
      const fetchKeyData = async () => {
        try {
          const response = await fetchApiKeys(projectId!)
          const key = response.keys.find(
            (k: Models.Key) => k.$id === selectedKeyId,
          )
          setUpdateKeyData(key || null)
        } catch (error) {
          console.error('Failed to fetch key data:', error)
          setUpdateKeyData(null)
        }
      }
      fetchKeyData()
    } else {
      setUpdateKeyData(null)
    }
  }, [updateDrawerOpen, selectedKeyId, projectId])

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={t('API keys')}
        searchPlaceholder={t('Search API keys...')}
        searchValue={searchValue}
        onSearchChange={handleSearchChange}
        createLabel={t('Create API key')}
        createAnalyticsAction="create-api-key"
        onCreate={() => setCreateDrawerOpen(true)}
        createDisabled={noCreatePermission}
        createDisabledTooltip={
          noCreatePermission
            ? t("You don't have permission to create API keys.")
            : undefined
        }
        showFilters={false}
        fullWidthBorder
        hideToolbar={!showLoading && apiKeys.length === 0}
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {prefillDenied ? (
          <Alert className="my-4">
            <AlertTriangle className="h-4 w-4" />
            <AlertDescription className="text-[13px]">
              {t("You don't have permission to create API keys.")}
            </AlertDescription>
          </Alert>
        ) : null}
        {showLoading ? (
          <div className="rounded-xl border border-border bg-card/50">
            <div className="divide-y divide-border">
              {Array.from({ length: 2 }).map((_, i) => (
                <div
                  key={i}
                  className="flex items-center justify-between gap-3 p-4"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <div className="h-4 w-4 shrink-0 animate-pulse rounded bg-muted" />
                      <div className="h-4 w-24 animate-pulse rounded bg-muted" />
                      <div className="h-4 w-16 animate-pulse rounded-full bg-muted" />
                    </div>
                    <div className="mt-1.5 flex items-center gap-2">
                      <div className="h-5 w-32 animate-pulse rounded bg-muted" />
                      <div className="h-3.5 w-3.5 animate-pulse rounded bg-muted" />
                      <div className="h-3.5 w-3.5 animate-pulse rounded bg-muted" />
                      <div className="ms-auto h-3 w-24 animate-pulse rounded bg-muted" />
                    </div>
                  </div>
                  <div className="h-6 w-6 shrink-0 animate-pulse rounded bg-muted" />
                </div>
              ))}
            </div>
          </div>
        ) : filteredApiKeys.length === 0 ? (
          apiKeys.length === 0 ? (
            <ApiKeysEmptyState
              onCreate={() => setCreateDrawerOpen(true)}
              createDisabled={noCreatePermission}
              createDisabledTooltip={t(
                "You don't have permission to create API keys.",
              )}
            />
          ) : (
            <EmptyState
              icon={Key}
              variant="card"
              isEmpty={false}
              hasFilters={true}
              title={t('No API keys match your search')}
              description={t('Try a different search term.')}
            />
          )
        ) : (
          <ApiKeysList
            apiKeys={filteredApiKeys}
            isLoading={false}
            onUpdate={handleUpdate}
            onDelete={handleDelete}
            onCopy={handleCopy}
            copiedField={copiedField}
            showActions={true}
            projectId={projectId}
          />
        )}
      </div>

      {/* Create Drawer */}
      <ApiKeyDrawer
        open={createDrawerOpen}
        onOpenChange={(open) => {
          setCreateDrawerOpen(open)
          if (!open) {
            setCreatedKeySecret(null)
            if (prefill) navigate({ search: {}, replace: true })
          }
        }}
        onSubmit={handleCreate}
        isLoading={createMutation.isPending}
        createdKeySecret={createdKeySecret}
        onCopy={handleCopy}
        copiedField={copiedField}
        initialName={prefill?.name}
        initialScopes={prefillScopes}
        projectId={projectId}
      />

      {/* Update Drawer */}
      <ApiKeyDrawer
        open={updateDrawerOpen}
        onOpenChange={(open) => {
          setUpdateDrawerOpen(open)
          if (!open) {
            setSelectedKeyId(null)
            setUpdateKeyData(null)
          }
        }}
        onSubmit={handleUpdateSubmit}
        isLoading={updateMutation.isPending}
        apiKey={updateKeyData}
        onCopy={handleCopy}
        copiedField={copiedField}
        projectId={projectId}
      />

      {/* Delete Confirmation Dialog */}
      <Dialog open={deleteDialogOpen} onOpenChange={setDeleteDialogOpen}>
        <DialogContent className="sm:max-w-md p-0">
          <DialogHeader className="px-6 pt-6 text-start">
            <DialogTitle>{t('Delete API key')}</DialogTitle>
            <DialogDescription className="text-[13px] mt-2">
              {t('Are you sure you want to delete')} "{selectedKey?.name}"?{' '}
              {t('This action cannot be undone.')}
            </DialogDescription>
          </DialogHeader>

          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              variant="outline"
              onClick={() => setDeleteDialogOpen(false)}
              disabled={deleteMutation.isPending}
            >
              {t('Cancel')}
            </Button>
            <Button
              variant="destructive"
              onClick={confirmDelete}
              disabled={deleteMutation.isPending}
            >
              {t('Delete')}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  )
}
