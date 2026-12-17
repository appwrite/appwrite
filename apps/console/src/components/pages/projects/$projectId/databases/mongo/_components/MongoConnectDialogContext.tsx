import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useQueryClient } from '@tanstack/react-query'
import {
  mongoDatabaseCredentialsQueryOptions,
  mongoDatabaseQueryOptions,
} from '@/lib/react-query/hooks'
import { MongoConnectDialog } from './MongoConnectDialog'

type MongoConnectDialogContextValue = {
  openConnect: () => void
}

const MongoConnectDialogContext =
  createContext<MongoConnectDialogContextValue | null>(null)

export function useMongoConnectDialog() {
  return useContext(MongoConnectDialogContext)
}

export function MongoConnectDialogProvider({
  projectId,
  databaseId,
  children,
}: {
  projectId: string
  databaseId: string
  children: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const queryClient = useQueryClient()

  const openConnect = useCallback(() => {
    setOpen(true)
    void Promise.all([
      queryClient.ensureQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId),
      ),
      queryClient.ensureQueryData(
        mongoDatabaseCredentialsQueryOptions(projectId, databaseId),
      ),
    ])
  }, [databaseId, projectId, queryClient])

  const value = useMemo(() => ({ openConnect }), [openConnect])

  return (
    <MongoConnectDialogContext.Provider value={value}>
      {children}
      <MongoConnectDialog
        open={open}
        onOpenChange={setOpen}
        projectId={projectId}
        databaseId={databaseId}
      />
    </MongoConnectDialogContext.Provider>
  )
}
