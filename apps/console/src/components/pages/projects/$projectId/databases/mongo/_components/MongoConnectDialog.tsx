import { useEffect, useMemo, useState } from 'react'
import {
  AlertCircle,
  AlertTriangle,
  ExternalLink,
  RefreshCw,
} from 'lucide-react'
import { toast } from 'sonner'
import {
  useMongoCollections,
  useMongoDatabase,
  useMongoDatabaseCredentials,
  useResetMongoDatabaseCredentials,
} from '@/lib/react-query/hooks'
import {
  MONGO_CONNECT_SNIPPET_LANGUAGES,
  MONGO_CONNECT_TABS,
  buildMongoConnectSnippet,
  buildMongoCopyAllText,
  buildMongoEnv,
  getMongoConnectionString,
  maskMongoConnectionStringPassword,
  type MongoConnectSnippetContext,
  type MongoConnectTab,
} from '@/lib/mongo-connect-snippets'
import type { DedicatedDatabaseCredentials } from '@/lib/databases/dedicated-engine'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { ConnectCodePanel } from '@/components/global/shared/ConnectCodeExample'
import { CodeSnippetCopyButton } from '@/components/global/shared/CodeSnippetCopyButton'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Tabs, TabsContent } from '@/components/ui/tabs'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useDatabaseAdminOperationsAccess } from '../../_components/DatabaseOperationsLockContext'
import { MongoCopyableField } from './MongoCopyableField'
import { useT } from '@/lib/i18n/translate'

const MONGO_DOCS_URL = '/docs/products/databases'
const CONNECT_TAB_CONTENT_HEIGHT = 'h-[400px]'

/** TLS is on when the URI asks for it (`tls=true` or the older `ssl=true`). */
function mongoTlsEnabled(credentials: DedicatedDatabaseCredentials): boolean {
  if (credentials.ssl) return true
  try {
    const url = new URL(getMongoConnectionString(credentials))
    return (
      url.searchParams.get('tls') === 'true' ||
      url.searchParams.get('ssl') === 'true'
    )
  } catch {
    return false
  }
}

async function copyText(
  successMessage: string,
  value: string,
  errorMessage: string,
) {
  try {
    await navigator.clipboard.writeText(value)
    toast.success(successMessage)
  } catch {
    toast.error(errorMessage)
  }
}

function ConnectDetails({
  credentials,
  context,
  canResetPassword,
  resetPasswordDisabledTooltip,
  resetPasswordPending,
  onResetPassword,
}: {
  credentials: DedicatedDatabaseCredentials
  context: MongoConnectSnippetContext
  canResetPassword: boolean
  resetPasswordDisabledTooltip?: string
  resetPasswordPending: boolean
  onResetPassword: () => void
}) {
  const t = useT()
  const tls = mongoTlsEnabled(credentials)

  return (
    <div className="-m-1 flex h-full flex-col gap-4 overflow-y-auto p-1">
      <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_6.5rem]">
        <MongoCopyableField label={t('Host')} value={credentials.host} />
        <MongoCopyableField
          label={t('Port')}
          value={credentials.port ? String(credentials.port) : ''}
        />
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <MongoCopyableField
          label={t('Username')}
          value={credentials.username}
        />
        <MongoCopyableField
          label={t('Password')}
          value={credentials.password}
          masked
          labelAction={
            <button
              type="button"
              className="shrink-0 text-[11px] font-medium text-muted-foreground transition-colors hover:text-foreground disabled:cursor-not-allowed disabled:opacity-50"
              disabled={!canResetPassword || resetPasswordPending}
              title={resetPasswordDisabledTooltip}
              onClick={onResetPassword}
            >
              {t('Reset password')}
            </button>
          }
        />
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <MongoCopyableField
          label={t('Database')}
          value={credentials.database}
        />
        <MongoCopyableField
          label={t('Authentication database')}
          value={credentials.database}
        />
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <MongoCopyableField
          label={t('TLS')}
          value={tls ? t('Required') : t('Off')}
          mono={false}
        />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-9 text-[13px]"
          onClick={() =>
            void copyText(
              t('.env entry copied'),
              buildMongoEnv(context, false),
              t('Failed to copy'),
            )
          }
        >
          {t('Copy .env')}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-9 text-[13px]"
          onClick={() =>
            void copyText(
              t('Credentials copied'),
              buildMongoCopyAllText(credentials),
              t('Failed to copy'),
            )
          }
        >
          {t('Copy all')}
        </Button>
      </div>
    </div>
  )
}

function ConnectUri({
  credentials,
}: {
  credentials: DedicatedDatabaseCredentials
}) {
  const t = useT()
  const uri = getMongoConnectionString(credentials)
  if (!uri) {
    return (
      <div className="flex h-full items-center justify-center text-[13px] text-muted-foreground">
        {t('Connection string unavailable.')}
      </div>
    )
  }
  return (
    <div className="flex h-full flex-col gap-4">
      <p className="text-[13px] text-muted-foreground">
        {t(
          'A MongoDB connection string for drivers, Compass, mongosh and any client that accepts a URI.',
        )}
      </p>
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-border">
        <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border px-3 py-2">
          <span className="text-[12px] font-medium text-muted-foreground">
            URI
          </span>
          <CodeSnippetCopyButton content={uri} />
        </div>
        <ConnectCodePanel
          code={maskMongoConnectionStringPassword(uri, credentials.password)}
          language="plaintext"
          headless
          fixedHeight="100%"
          wrapLines
          className="min-h-0 flex-1"
        />
      </div>
      <div className="flex shrink-0 items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/5 px-2.5 py-2">
        <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
        <p className="text-[11px] leading-relaxed text-amber-800/90 dark:text-amber-200/90">
          {t(
            'Treat this URI like a password. Do not commit it to source control or share it publicly.',
          )}
        </p>
      </div>
    </div>
  )
}

export function MongoConnectDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
}) {
  const t = useT()
  const [tab, setTab] = useState<MongoConnectTab>('details')
  const [resetPasswordOpen, setResetPasswordOpen] = useState(false)
  const {
    canWrite: canResetPassword,
    writeTooltip: resetPasswordDisabledTooltip,
  } = useDatabaseAdminOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to reset the database password.",
    ),
  })
  const { database } = useMongoDatabase(projectId, databaseId)
  const {
    data: credentials,
    error: credentialsError,
    refetch: refetchCredentials,
  } = useMongoDatabaseCredentials(projectId, databaseId)
  const { data: collections } = useMongoCollections(
    open ? projectId : null,
    databaseId,
  )
  const resetPassword = useResetMongoDatabaseCredentials(projectId, databaseId)

  const context = useMemo<MongoConnectSnippetContext | null>(() => {
    if (!credentials) return null
    const collection =
      collections?.find((item) => item.type === 'collection')?.name ?? 'items'
    return { credentials, collection }
  }, [collections, credentials])

  useEffect(() => {
    if (open) return
    setTab('details')
    setResetPasswordOpen(false)
  }, [open])

  const handleResetPassword = () => {
    resetPassword.mutate(undefined, {
      onSuccess: () => {
        setResetPasswordOpen(false)
        toast.success(t('Database password reset'))
      },
      onError: (error) => {
        toast.error(
          getErrorMessage(error, t('Failed to reset database password')),
        )
      },
    })
  }

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="flex max-h-[min(90dvh,800px)] flex-col gap-0 overflow-hidden p-0 sm:max-w-2xl">
          <DialogHeader className="shrink-0 px-6 pt-6 pb-4 text-start">
            <DialogTitle>{t('Credentials')}</DialogTitle>
            <DialogDescription className="mt-2 text-[13px]">
              {t(
                'Credentials, connection strings and driver examples for external clients.',
              )}
            </DialogDescription>
          </DialogHeader>

          {credentialsError && !credentials ? (
            <div className="shrink-0 px-6 py-4">
              <Alert variant="destructive">
                <AlertCircle className="h-4 w-4" />
                <AlertTitle>{t('Failed to load credentials')}</AlertTitle>
                <AlertDescription className="text-[13px]">
                  {getErrorMessage(credentialsError)}
                </AlertDescription>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="mt-4 h-9 gap-1.5 text-[13px]"
                  onClick={() => void refetchCredentials()}
                >
                  <RefreshCw className="h-3.5 w-3.5 shrink-0" />
                  {t('Retry')}
                </Button>
              </Alert>
            </div>
          ) : credentials && context && database ? (
            <Tabs
              value={tab}
              onValueChange={(value) => setTab(value as MongoConnectTab)}
              className="flex shrink-0 flex-col"
            >
              <div
                className="flex shrink-0 gap-0 overflow-x-auto border-b border-border px-6"
                role="tablist"
              >
                {MONGO_CONNECT_TABS.map((item) => {
                  const active = tab === item.id
                  return (
                    <button
                      key={item.id}
                      type="button"
                      role="tab"
                      aria-selected={active}
                      onClick={() => setTab(item.id)}
                      className={cn(
                        'relative flex shrink-0 cursor-pointer items-center gap-1.5 rounded-sm px-3 py-2.5 text-[13px] font-medium transition-colors',
                        'focus:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset',
                        active
                          ? 'text-foreground'
                          : 'text-muted-foreground hover:text-foreground/80',
                      )}
                    >
                      {item.id === 'mongosh' ? item.label : t(item.label)}
                      {active ? (
                        <div className="absolute start-0 end-0 bottom-0 h-[2px] bg-foreground" />
                      ) : null}
                    </button>
                  )
                })}
              </div>

              <div className="shrink-0 px-6 py-4">
                <TabsContent
                  value="details"
                  className={cn(
                    'mt-0 data-[state=inactive]:hidden',
                    CONNECT_TAB_CONTENT_HEIGHT,
                  )}
                >
                  <ConnectDetails
                    credentials={credentials}
                    context={context}
                    canResetPassword={canResetPassword}
                    resetPasswordDisabledTooltip={resetPasswordDisabledTooltip}
                    resetPasswordPending={resetPassword.isPending}
                    onResetPassword={() => setResetPasswordOpen(true)}
                  />
                </TabsContent>
                <TabsContent
                  value="uri"
                  className={cn(
                    'mt-0 data-[state=inactive]:hidden',
                    CONNECT_TAB_CONTENT_HEIGHT,
                  )}
                >
                  <ConnectUri credentials={credentials} />
                </TabsContent>
                {(
                  Object.keys(
                    MONGO_CONNECT_SNIPPET_LANGUAGES,
                  ) as (keyof typeof MONGO_CONNECT_SNIPPET_LANGUAGES)[]
                ).map((id) => {
                  const label =
                    MONGO_CONNECT_TABS.find((item) => item.id === id)?.label ??
                    id
                  return (
                    <TabsContent
                      key={id}
                      value={id}
                      className={cn(
                        'mt-0 data-[state=inactive]:hidden',
                        CONNECT_TAB_CONTENT_HEIGHT,
                      )}
                    >
                      <div className="flex h-full flex-col overflow-hidden rounded-xl border border-border">
                        <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border px-3 py-2">
                          <span className="text-[12px] font-medium text-muted-foreground">
                            {id === 'mongosh'
                              ? label
                              : `${t(label)} ${t('example')}`}
                          </span>
                          <CodeSnippetCopyButton
                            content={buildMongoConnectSnippet(
                              id,
                              context,
                              false,
                            )}
                          />
                        </div>
                        <ConnectCodePanel
                          code={buildMongoConnectSnippet(id, context, true)}
                          language={MONGO_CONNECT_SNIPPET_LANGUAGES[id]}
                          headless
                          fixedHeight="100%"
                          className="min-h-0 flex-1"
                        />
                      </div>
                    </TabsContent>
                  )
                })}
              </div>
            </Tabs>
          ) : (
            <div className={cn('shrink-0', CONNECT_TAB_CONTENT_HEIGHT)} />
          )}

          <div className="shrink-0 border-t border-border bg-muted/30 px-6 py-4">
            <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 gap-1.5 text-[13px]"
                asChild
              >
                <DocsRouteLink href={MONGO_DOCS_URL}>
                  {t('Docs')}
                  <ExternalLink className="h-3.5 w-3.5 shrink-0" />
                </DocsRouteLink>
              </Button>
              <Button
                type="button"
                size="sm"
                className="h-9 text-[13px]"
                onClick={() => onOpenChange(false)}
              >
                {t('Done')}
              </Button>
            </div>
          </div>
        </DialogContent>
      </Dialog>

      <AlertDialog open={resetPasswordOpen} onOpenChange={setResetPasswordOpen}>
        <AlertDialogContent className="p-0 sm:max-w-md">
          <AlertDialogHeader className="px-6 pt-6 pb-4 text-left">
            <AlertDialogTitle>{t('Reset database password?')}</AlertDialogTitle>
            <AlertDialogDescription className="mt-2 text-[13px]">
              {t(
                'A new password will be generated immediately. Apps and clients using the current password will stop connecting until you update them.',
              )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            <AlertDialogCancel disabled={resetPassword.isPending}>
              {t('Cancel')}
            </AlertDialogCancel>
            <Button
              variant="destructive"
              size="sm"
              className="h-9 text-[13px]"
              disabled={resetPassword.isPending}
              onClick={handleResetPassword}
            >
              {t('Reset database password')}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
