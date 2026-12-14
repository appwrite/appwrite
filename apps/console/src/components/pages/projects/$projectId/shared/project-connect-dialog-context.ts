import { createContext, useContext } from 'react'
import type { ConnectProjectTab } from './ConnectProject'

export type ProjectConnectDialogContextValue = {
  openConnect: (tab?: ConnectProjectTab) => void
  isOpen: boolean
}

export const ProjectConnectDialogContext =
  createContext<ProjectConnectDialogContextValue | null>(null)

export function useProjectConnectDialog() {
  return useContext(ProjectConnectDialogContext)
}
