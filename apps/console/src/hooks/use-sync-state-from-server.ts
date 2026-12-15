import {
  useEffect,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from 'react'

export function serverValueKey(value: unknown): string {
  if (value == null) return String(value)
  if (typeof value !== 'object') return `${typeof value}:${String(value)}`
  return JSON.stringify(value)
}

/**
 * Local form state that follows the saved server value, but does not reset
 * when the parent resource object is replaced (realtime / refetch) with the
 * same field value.
 */
export function useSyncStateFromServer<T>(
  serverValue: T,
): [T, Dispatch<SetStateAction<T>>] {
  const [value, setValue] = useState(serverValue)
  const key = serverValueKey(serverValue)
  const savedKey = useRef(key)

  useEffect(() => {
    if (savedKey.current === key) return
    savedKey.current = key
    setValue(serverValue)
  }, [key, serverValue])

  return [value, setValue]
}
