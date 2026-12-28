import { useCallback, useLayoutEffect, useRef } from 'react'

/**
 * A stable event handler that reads the latest committed props and state.
 * Use for listeners and one-off actions whose inputs can change without
 * restarting the subscription or repeating the action. Call after commit.
 */
export function useEventCallback<Args extends unknown[], Result>(
  handler: (...args: Args) => Result,
): (...args: Args) => Result {
  const ref = useRef(handler)
  useLayoutEffect(() => {
    ref.current = handler
  }, [handler])
  return useCallback((...args: Args) => ref.current(...args), [])
}
