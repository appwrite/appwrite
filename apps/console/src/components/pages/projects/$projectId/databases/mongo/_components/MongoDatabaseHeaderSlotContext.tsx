import {
  createContext,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  type ReactNode,
} from 'react'

export type MongoDatabaseHeaderSlotProps = {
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
}

type MongoDatabaseHeaderSlotContextValue = {
  setSlot: (slot: MongoDatabaseHeaderSlotProps) => void
}

const MongoDatabaseHeaderSlotContext =
  createContext<MongoDatabaseHeaderSlotContextValue | null>(null)

export function MongoDatabaseHeaderSlotProvider({
  setSlot,
  children,
}: {
  setSlot: (slot: MongoDatabaseHeaderSlotProps) => void
  children: ReactNode
}) {
  const setSlotRef = useRef(setSlot)
  setSlotRef.current = setSlot

  const value = useMemo(
    () => ({
      setSlot: (slot: MongoDatabaseHeaderSlotProps) => {
        setSlotRef.current(slot)
      },
    }),
    [],
  )

  return (
    <MongoDatabaseHeaderSlotContext.Provider value={value}>
      {children}
    </MongoDatabaseHeaderSlotContext.Provider>
  )
}

export function useMongoDatabaseHeaderSlot(slot: MongoDatabaseHeaderSlotProps) {
  const context = useContext(MongoDatabaseHeaderSlotContext)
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
  ])
}
