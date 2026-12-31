import { useState, type ReactNode } from 'react'
import { useLocation } from '@tanstack/react-router'
import { Check, Link2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { adminShareUrl, type AdminSearch } from '@/lib/admin/search'
import { cn } from '@/lib/utils'
import { adminErrorMessage } from '../_components/AdminTable'

/**
 * Frame of every Admin action. "Copy link" shares the action with the values
 * filled in so far, for another operator or a runbook to open as is.
 */
export function ActionDialog({
  title,
  description,
  children,
  confirmLabel,
  closeLabel = 'Cancel',
  destructive,
  pending,
  disabled,
  onConfirm,
  share,
  onClose,
}: {
  title: string
  description: ReactNode
  children?: ReactNode
  confirmLabel: string
  /** Label of the button that closes the dialog, when "Cancel" could mean the action itself. */
  closeLabel?: string
  destructive?: boolean
  pending?: boolean
  disabled?: boolean
  onConfirm: () => void
  /** The URL search that reopens this action as filled in; without it, no Copy link. */
  share?: AdminSearch
  onClose: () => void
}) {
  const pathname = useLocation({ select: (location) => location.pathname })

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !pending) onClose()
      }}
    >
      {/* Above the threat panel, which actions can open over. */}
      <DialogContent className="sm:max-w-lg p-0 z-[130]" overlayClassName="z-[130]">
        <DialogHeader className="px-6 pt-6 pb-4 text-left">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {description}
          </DialogDescription>
        </DialogHeader>
        {children ? (
          <>
            <div className="border-t border-border" />
            {/* Scrolls on a short screen, so the footer stays in view. */}
            <form
              className="max-h-[calc(100dvh-16rem)] space-y-4 overflow-y-auto px-6 py-4"
              onSubmit={(event) => {
                event.preventDefault()
                if (!disabled && !pending) onConfirm()
              }}
            >
              {children}
              <button type="submit" className="hidden" aria-hidden tabIndex={-1} />
            </form>
          </>
        ) : null}
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:items-center sm:justify-end">
          {share ? (
            <CopyLinkButton url={() => adminShareUrl(pathname, share)} className="sm:me-auto" />
          ) : null}
          <Button
            type="button"
            variant="outline"
            className="h-9 text-[13px]"
            disabled={pending}
            onClick={onClose}
          >
            {closeLabel}
          </Button>
          <Button
            type="button"
            variant={destructive ? 'destructive' : 'default'}
            className="h-9 text-[13px]"
            disabled={disabled || pending}
            onClick={onConfirm}
          >
            {pending ? 'Working' : confirmLabel}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** Copies a link that opens the action again, with the values filled in so far. */
export function CopyLinkButton({
  url,
  className,
}: {
  url: () => string
  className?: string
}) {
  const [copied, setCopied] = useState(false)

  const copy = () => {
    void navigator.clipboard.writeText(url())
    setCopied(true)
    toast.success('Link copied')
    window.setTimeout(() => setCopied(false), 2000)
  }

  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      className={cn('h-9 gap-1.5 text-[13px]', className)}
      onClick={copy}
    >
      {copied ? <Check className="h-3.5 w-3.5" /> : <Link2 className="h-3.5 w-3.5" />}
      Copy link
    </Button>
  )
}

export function Field({
  label,
  hint,
  children,
  htmlFor,
}: {
  label: string
  hint?: ReactNode
  children: ReactNode
  htmlFor?: string
}) {
  return (
    <div className="space-y-1.5">
      <Label htmlFor={htmlFor} className="text-[13px] font-medium">
        {label}
      </Label>
      {children}
      {hint ? (
        <p className="text-[12px] text-muted-foreground">{hint}</p>
      ) : null}
    </div>
  )
}

export function OptionSelect<T extends string>({
  value,
  onChange,
  options,
  placeholder,
  id,
}: {
  value: T | ''
  onChange: (value: T) => void
  options: readonly { value: T; label: string }[]
  placeholder?: string
  id?: string
}) {
  return (
    <Select value={value || undefined} onValueChange={(next) => onChange(next as T)}>
      <SelectTrigger id={id} className="h-9 w-full text-[13px]">
        <SelectValue placeholder={placeholder ?? 'Select'} />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value} className="text-[13px]">
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/** Cloud's limit on an audit reason (`APP_LIMIT_AUDIT_REASON_LENGTH`). */
const REASON_MAX_LENGTH = 256

/**
 * Why the action is taken, kept on its audit log. One line: Cloud refuses
 * line breaks, and an empty reason where it requires one.
 */
export function ReasonField({
  id,
  value,
  onChange,
}: {
  id: string
  value: string
  onChange: (value: string) => void
}) {
  return (
    <Field label="Reason" htmlFor={id} hint="For the audit log: a ticket link or a short note.">
      <Input
        id={id}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        maxLength={REASON_MAX_LENGTH}
        className="h-9 text-[13px]"
        autoComplete="off"
      />
    </Field>
  )
}

/** The subject of an action, shown above its fields. */
export function Subject({
  label,
  children,
  className,
}: {
  label: string
  children: ReactNode
  className?: string
}) {
  return (
    <div
      className={cn(
        'flex items-center justify-between gap-3 rounded-lg border border-border bg-muted/30 px-3 py-2 text-[13px]',
        className,
      )}
    >
      <span className="text-muted-foreground">{label}</span>
      <span className="min-w-0 truncate font-medium text-foreground">{children}</span>
    </div>
  )
}

export function toastActionError(error: unknown) {
  toast.error(adminErrorMessage(error))
}
