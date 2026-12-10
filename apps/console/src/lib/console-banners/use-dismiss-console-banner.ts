import { useMutation, useQueryClient } from '@tanstack/react-query'

/**
 * Lazy banner dismissal mutation for shared header/layout banners.
 * Loads the full auth mutation module (`sdk.ts` + `@appwrite.io/console`)
 * only when a signed-in user actually clicks Dismiss.
 */
export function useLazyDismissConsoleBanner() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (bannerId: string) => {
      const { dismissConsoleBannerForAccount } = await import(
        '@/lib/react-query/hooks/auth'
      )
      return dismissConsoleBannerForAccount(queryClient, bannerId)
    },
  })
}
