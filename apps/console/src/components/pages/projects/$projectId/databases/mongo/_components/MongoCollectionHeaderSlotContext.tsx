import {
  createContext,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  type ReactNode,
} from 'react'

export type MongoCollectionHeaderSlotProps = {
  searchPlaceholder?: string
  searchValue?: string
  onSearchChange?: (value: string) => void
  createLabel?: string
  onCreate?: () => void
  createDisabled?: boolean
  createDisabledTooltip?: string
  showRefresh?: boolean
  onRefresh?: () => void
  isRefreshing?: boolean
  filterTrigger?: ReactNode
  beforeRefreshButtons?: ReactNode
  afterRefreshButtons?: ReactNode
}

type MongoCollectionHeaderSlotContextValue = {
  setSlot: (slot: MongoCollectionHeaderSlotProps) => void
}

const MongoCollectionHeaderSlotContext =
  createContext<MongoCollectionHeaderSlotContextValue | null>(null)

export function MongoCollectionHeaderSlotProvider({
  setSlot,
  children,
}: {
  setSlot: (slot: MongoCollectionHeaderSlotProps) => void
  children: ReactNode
}) {
  const setSlotRef = useRef(setSlot)
  setSlotRef.current = setSlot

  const value = useMemo(
    () => ({
      setSlot: (slot: MongoCollectionHeaderSlotProps) => {
        setSlotRef.current(slot)
      },
    }),
    [],
  )

  return (
    <MongoCollectionHeaderSlotContext.Provider value={value}>
      {children}
    </MongoCollectionHeaderSlotContext.Provider>
  )
}

export function useMongoCollectionHeaderSlot(
  slot: MongoCollectionHeaderSlotProps,
) {
  const context = useContext(MongoCollectionHeaderSlotContext)
  const slotRef = useRef(slot)
  slotRef.current = slot

  useLayoutEffect(() => {
    if (!context) return
    context.setSlot(slotRef.current)
    return () => {
      context.setSlot({})
    }
  }, [
    context,
    slot.searchPlaceholder,
    slot.searchValue,
    slot.onSearchChange,
    slot.createLabel,
    slot.onCreate,
    slot.createDisabled,
    slot.createDisabledTooltip,
    slot.showRefresh,
    slot.onRefresh,
    slot.isRefreshing,
    slot.filterTrigger,
    slot.beforeRefreshButtons,
    slot.afterRefreshButtons,
  ])
}
