import { createContext, useContext } from 'react'
import type { ConnectProjectTab } from './ConnectProject'

export type ConnectDialogOptions = {
  /** The model the AI tab shows */
  aiModel?: string
}

export type ProjectConnectDialogContextValue = {
  openConnect: (tab?: ConnectProjectTab, options?: ConnectDialogOptions) => void
  /**
   * Loads the dialog ahead of a button that opens it in place of something
   * else, such as a drawer, so the page doesn't show between the two.
   */
  prepareConnect: () => void
  isOpen: boolean
}

export const ProjectConnectDialogContext =
  createContext<ProjectConnectDialogContextValue | null>(null)

export function useProjectConnectDialog() {
  return useContext(ProjectConnectDialogContext)
}
