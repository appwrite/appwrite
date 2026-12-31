import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import {
  useDeleteAllUserSessions,
  useDeleteUserPassword,
} from '@/lib/react-query/hooks/users'
import { useT } from '@/lib/i18n/translate'

/**
 * Forces one user to set a new password. Signing them out is on by default:
 * whoever is still signed in and knows the old password could set the new one.
 */
export function ForcePasswordResetCard({
  projectId,
  userId,
}: {
  projectId: string
  userId: string
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [signOut, setSignOut] = useState(true)
  const resetPassword = useDeleteUserPassword(projectId, userId)
  const deleteSessions = useDeleteAllUserSessions(projectId, userId)
  const isPending = resetPassword.isPending || deleteSessions.isPending

  const handleOpen = () => {
    setSignOut(true)
    setOpen(true)
  }

  const handleConfirm = async () => {
    try {
      await resetPassword.mutateAsync()
    } catch (error) {
      toast.error(
        (error as Error).message || t('Failed to force a password reset'),
      )
      return
    }

    if (signOut) {
      try {
        await deleteSessions.mutateAsync()
      } catch {
        // Both calls can be repeated, so the dialog stays open for a retry
        toast.error(
          t(
            'The user must now reset their password, but could not be signed out. Try again.',
          ),
        )
        return
      }
    }

    setOpen(false)
    toast.success(
      signOut
        ? t('The user was signed out and must now reset their password.')
        : t('The user must now reset their password.'),
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Force password reset')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            'Require this user to set a new password before they can sign in with email and password again. Users without a password are not affected.',
          )}
        </p>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          variant="outline"
          size="sm"
          className="h-9 text-[13px]"
          onClick={handleOpen}
        >
          {t('Reset password')}
        </Button>
      </div>
      <Dialog
        open={open}
        onOpenChange={(nextOpen) => {
          if (!isPending) setOpen(nextOpen)
        }}
      >
        <DialogContent className="sm:max-w-md p-0">
          <DialogHeader className="px-6 pt-6 pb-4 text-start">
            <DialogTitle>{t('Force password reset')}</DialogTitle>
            <DialogDescription className="text-[13px] mt-2">
              {t(
                'The current password will stop working for sign-in until the user sets a new one through password recovery. No email is sent. This action cannot be undone.',
              )}
            </DialogDescription>
          </DialogHeader>
          <div className="border-t border-border" />
          <div className="px-6 pb-4 pt-0">
            <div className="flex items-start gap-2">
              <Checkbox
                id="force-password-reset-sign-out"
                className="mt-0.5"
                checked={signOut}
                onCheckedChange={(checked) => setSignOut(checked === true)}
                disabled={isPending}
              />
              <div className="space-y-1">
                <Label
                  htmlFor="force-password-reset-sign-out"
                  className="text-[13px] cursor-pointer"
                >
                  {t('Sign out of all sessions')}
                </Label>
                <p className="text-[12px] text-muted-foreground">
                  {t(
                    'Recommended if the account may be compromised. Otherwise, existing sessions stay active.',
                  )}
                </p>
              </div>
            </div>
          </div>
          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              className="h-9 text-[13px]"
              disabled={isPending}
              onClick={() => setOpen(false)}
            >
              {t('Cancel')}
            </Button>
            <Button
              type="button"
              variant="destructive"
              className="h-9 text-[13px]"
              disabled={isPending}
              onClick={handleConfirm}
            >
              {t('Reset password')}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  )
}
