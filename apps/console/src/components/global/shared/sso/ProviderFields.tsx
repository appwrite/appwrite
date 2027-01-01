import type { ReactNode } from 'react'
import { CodeSnippetCopyButton } from '@/components/global/shared/CodeSnippetCopyButton'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { useT, type Translator } from '@/lib/i18n/translate'
import { EmailDomainRoles } from './EmailDomainRoles'
import { SSO_ERROR_TEXT } from './SSOCardHelpers'

/** Fields the OIDC and SAML provider forms share. */

export function httpsURLError(value: string, t: Translator): string | null {
  const trimmed = value.trim()
  if (trimmed === '') return null
  try {
    return new URL(trimmed).protocol === 'https:'
      ? null
      : t('Use an https:// URL.')
  } catch {
    return t('Enter a full URL, starting with https://')
  }
}

/** A value to copy to the identity provider. */
export function ReadOnlyURLField({
  id,
  label,
  value,
  hint,
}: {
  id: string
  label: string
  value: string
  hint?: ReactNode
}) {
  return (
    <div className="space-y-2">
      <Label htmlFor={id} className="text-[13px] font-medium">
        {label}
      </Label>
      <div className="flex items-center gap-2">
        <Input
          id={id}
          dir="ltr"
          value={value}
          readOnly
          aria-describedby={hint ? `${id}-hint` : undefined}
          className="font-mono text-[12px]"
        />
        <CodeSnippetCopyButton content={value} />
      </div>
      {hint ? (
        <p id={`${id}-hint`} className="text-[12px] text-muted-foreground">
          {hint}
        </p>
      ) : null}
    </div>
  )
}

export function ProviderNameField({
  value,
  onChange,
  error,
  disabled,
  forTeam = false,
}: {
  value: string
  onChange: (value: string) => void
  error: string | null
  disabled: boolean
  forTeam?: boolean
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <Label htmlFor="sso-name" className="text-[13px] font-medium">
        {t('Name')}
      </Label>
      <Input
        id="sso-name"
        value={value}
        placeholder="Okta"
        maxLength={128}
        onChange={(event) => onChange(event.target.value)}
        aria-invalid={!!error}
        aria-describedby="sso-name-message"
        disabled={disabled}
      />
      <p
        id="sso-name-message"
        className={`text-[12px] ${error ? SSO_ERROR_TEXT : 'text-muted-foreground'}`}
      >
        {error ??
          (forTeam
            ? t('Your app can show this name when users choose how to sign in.')
            : t('People see the name when they choose how to sign in.'))}
      </p>
    </div>
  )
}

export function OrganizationRolesField({
  value,
  onChange,
  submitted,
  disabled,
}: {
  value: string[]
  onChange: (value: string[]) => void
  /** Missing roles turn red once the person tried to save. */
  submitted: boolean
  disabled: boolean
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <Label id="sso-roles-label" className="text-[13px] font-medium">
        {t('Roles')}
      </Label>
      <EmailDomainRoles
        value={value}
        onChange={onChange}
        disabled={disabled}
        labelledBy="sso-roles-label"
        describedBy="sso-roles-message"
      />
      <p
        id="sso-roles-message"
        className={`text-[12px] ${
          submitted && value.length === 0
            ? SSO_ERROR_TEXT
            : 'text-muted-foreground'
        }`}
      >
        {value.length === 0
          ? t('Pick at least one role.')
          : t(
              'Roles people get when they join through this identity provider.',
            )}
      </p>
    </div>
  )
}

export function ProviderEnabledField({
  checked,
  onChange,
  disabled,
  forTeam = false,
}: {
  checked: boolean
  onChange: (checked: boolean) => void
  disabled: boolean
  forTeam?: boolean
}) {
  const t = useT()
  return (
    <div className="flex items-center justify-between gap-4">
      <div>
        <Label htmlFor="sso-enabled" className="text-[13px] font-medium">
          {t('Enabled')}
        </Label>
        <p id="sso-enabled-hint" className="text-[12px] text-muted-foreground">
          {forTeam
            ? t('Users can sign in through this identity provider.')
            : t('People can sign in through this identity provider.')}
        </p>
      </div>
      <Switch
        id="sso-enabled"
        aria-describedby="sso-enabled-hint"
        checked={checked}
        onCheckedChange={onChange}
        disabled={disabled}
      />
    </div>
  )
}
