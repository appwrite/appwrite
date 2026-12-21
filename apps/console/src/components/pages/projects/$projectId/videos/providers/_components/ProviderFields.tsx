import { useRef, useState, type ReactNode } from 'react'
import { Upload } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import type { VideoProviderType } from '@/lib/videos/drm'
import {
  NOT_A_CERTIFICATE,
  PLAYREADY_PLACEHOLDERS,
  readCertificateFile,
  WIDEVINE_TEST_ENDPOINT,
  type VideoProviderFieldErrors,
  type VideoProviderForm,
} from '@/lib/videos/drm-providers'

type FieldsProps = {
  type: VideoProviderType
  form: VideoProviderForm
  onChange: (patch: Partial<VideoProviderForm>) => void
  errors: VideoProviderFieldErrors
  /** True when updating: secrets start blank and are kept unless typed. */
  updating: boolean
  /** True when the URL changed, so the stored secrets have to be typed again. */
  secretsRequired: boolean
  disabled: boolean
}

/** The settings of one DRM provider type, below the drawer's name and switch. */
export function ProviderFields(props: FieldsProps) {
  switch (props.type) {
    case 'widevine':
      return <WidevineFields {...props} />
    case 'playready':
      return <PlayReadyFields {...props} />
    case 'fairplay':
      return <FairPlayFields {...props} />
    case 'clearkey':
      return <ClearKeyNote />
  }
}

function WidevineFields({
  form,
  onChange,
  errors,
  updating,
  secretsRequired,
  disabled,
}: FieldsProps) {
  const t = useT()
  const secretHint = useSecretHint(updating, secretsRequired)
  return (
    <>
      <Field
        id="video-provider-signer"
        label={t('Account name')}
        error={errors.signer}
        hint={t(
          'The provider name Google gave your Widevine account. It signs every license request.',
        )}
      >
        <Input
          id="video-provider-signer"
          value={form.signer}
          onChange={(event) => onChange({ signer: event.target.value })}
          placeholder="widevine_test"
          className={inputClass(errors.signer)}
          aria-invalid={errors.signer ? true : undefined}
          autoComplete="off"
          disabled={disabled}
        />
      </Field>
      <Field
        id="video-provider-secret"
        label={t('Signing key')}
        error={errors.secret}
        hint={secretHint}
      >
        <SecretInput
          id="video-provider-secret"
          value={form.secret}
          onChange={(secret) => onChange({ secret })}
          placeholder={t('64 hex characters')}
          error={errors.secret}
          disabled={disabled}
        />
      </Field>
      <Field
        id="video-provider-iv"
        label={t('Signing IV')}
        error={errors.iv}
        hint={secretHint}
      >
        <SecretInput
          id="video-provider-iv"
          value={form.iv}
          onChange={(iv) => onChange({ iv })}
          placeholder={t('32 hex characters')}
          error={errors.iv}
          disabled={disabled}
        />
      </Field>
      <Field
        id="video-provider-endpoint"
        label={t('License service URL')}
        optional
        error={errors.endpoint}
        hint={t(
          "Leave empty for Google's production service. Google's test account uses its test service.",
        )}
        action={
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-6 px-2 text-[12px]"
            onClick={() => onChange({ endpoint: WIDEVINE_TEST_ENDPOINT })}
            disabled={disabled}
          >
            {t("Use Google's test service")}
          </Button>
        }
      >
        <Input
          id="video-provider-endpoint"
          value={form.endpoint}
          onChange={(event) => onChange({ endpoint: event.target.value })}
          placeholder="https://license.widevine.com"
          className={inputClass(errors.endpoint)}
          aria-invalid={errors.endpoint ? true : undefined}
          autoComplete="off"
          disabled={disabled}
        />
      </Field>
      <DurationField
        form={form}
        onChange={onChange}
        error={errors.duration}
        disabled={disabled}
        hint={t(
          "Seconds a license stays usable on a device. Empty uses your account's policy.",
        )}
      />
    </>
  )
}

function PlayReadyFields({ form, onChange, errors, disabled }: FieldsProps) {
  const t = useT()
  return (
    <Field
      id="video-provider-endpoint"
      label={t('License server URL')}
      error={errors.endpoint}
      hint={
        <>
          {t(
            'Appwrite forwards each license request here, with the content key in the URL. Include {key:base64} or {key:hex}.',
          )}{' '}
          {t('Optional placeholders:')}{' '}
          <code className="font-mono">
            {PLAYREADY_PLACEHOLDERS.filter(
              (placeholder) => !placeholder.startsWith('{key'),
            ).join(', ')}
          </code>
        </>
      }
    >
      <Textarea
        id="video-provider-endpoint"
        value={form.endpoint}
        onChange={(event) => onChange({ endpoint: event.target.value })}
        placeholder="https://playready.example.com/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:base64},ckt:{type})"
        className={cn(
          'min-h-20 font-mono text-[12px]',
          errors.endpoint && 'border-destructive',
        )}
        aria-invalid={errors.endpoint ? true : undefined}
        autoComplete="off"
        spellCheck={false}
        disabled={disabled}
      />
    </Field>
  )
}

function FairPlayFields({
  form,
  onChange,
  errors,
  updating,
  secretsRequired,
  disabled,
}: FieldsProps) {
  const t = useT()
  const secretHint = useSecretHint(updating, secretsRequired)
  return (
    <>
      <CertificateField
        value={form.certificate}
        onChange={(certificate) => onChange({ certificate })}
        error={errors.certificate}
        hint={
          updating
            ? secretHint
            : t(
                'Your FairPlay Streaming application certificate from Apple. Apple devices fetch it before they ask for a license.',
              )
        }
        disabled={disabled}
      />
      <Field
        id="video-provider-endpoint"
        label={t('Key server URL')}
        error={errors.endpoint}
        hint={t(
          'Your FairPlay key server. Appwrite posts each license request to it, signed with the shared secret.',
        )}
      >
        <Input
          id="video-provider-endpoint"
          value={form.endpoint}
          onChange={(event) => onChange({ endpoint: event.target.value })}
          placeholder="https://keys.example.com/fairplay"
          className={inputClass(errors.endpoint)}
          aria-invalid={errors.endpoint ? true : undefined}
          autoComplete="off"
          disabled={disabled}
        />
      </Field>
      <Field
        id="video-provider-secret"
        label={t('Shared secret')}
        error={errors.secret}
        hint={secretHint}
      >
        <SecretInput
          id="video-provider-secret"
          value={form.secret}
          onChange={(secret) => onChange({ secret })}
          placeholder={t('32 to 256 characters')}
          error={errors.secret}
          disabled={disabled}
        />
      </Field>
      <DurationField
        form={form}
        onChange={onChange}
        error={errors.duration}
        disabled={disabled}
        hint={t(
          'Seconds a license stays usable on a device. Empty means no limit.',
        )}
      />
    </>
  )
}

function ClearKeyNote() {
  const t = useT()
  return (
    <p className="text-[13px] text-muted-foreground">
      {t(
        'Clear Key hands the content key to the browser without protecting it. Use it to try protected playback while Appwrite runs in development mode; it has no settings.',
      )}
    </p>
  )
}

function useSecretHint(updating: boolean, required: boolean): string {
  const t = useT()
  if (!updating) return t('Stored encrypted and never shown again.')
  if (required)
    return t(
      'Enter it again: the URL changed, and a secret only works with the server it was given for.',
    )
  return t(
    'Leave empty to keep the current value. Enter it again when you change the URL.',
  )
}

function DurationField({
  form,
  onChange,
  error,
  hint,
  disabled,
}: {
  form: VideoProviderForm
  onChange: (patch: Partial<VideoProviderForm>) => void
  error?: string
  hint: string
  disabled: boolean
}) {
  const t = useT()
  return (
    <Field
      id="video-provider-duration"
      label={t('License duration')}
      optional
      error={error}
      hint={hint}
    >
      <Input
        id="video-provider-duration"
        value={form.duration}
        onChange={(event) => onChange({ duration: event.target.value })}
        placeholder="86400"
        inputMode="numeric"
        className={inputClass(error)}
        aria-invalid={error ? true : undefined}
        autoComplete="off"
        disabled={disabled}
      />
    </Field>
  )
}

function CertificateField({
  value,
  onChange,
  error,
  hint,
  disabled,
}: {
  value: string
  onChange: (value: string) => void
  error?: string
  hint: string
  disabled: boolean
}) {
  const t = useT()
  const fileInput = useRef<HTMLInputElement>(null)
  // An upload that is not a certificate never reaches the form: a private key
  // picked by mistake is neither shown nor sent.
  const [uploadError, setUploadError] = useState<string | null>(null)
  return (
    <Field
      id="video-provider-certificate"
      label={t('Application certificate')}
      error={uploadError ?? error}
      hint={hint}
      action={
        <>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-6 gap-1.5 px-2 text-[12px]"
            onClick={() => fileInput.current?.click()}
            disabled={disabled}
          >
            <Upload className="h-3.5 w-3.5" />
            {t('Upload file')}
          </Button>
          <input
            ref={fileInput}
            type="file"
            accept=".cer,.der,.crt,.pem"
            className="hidden"
            data-testid="video-provider-certificate-file"
            onChange={async (event) => {
              const file = event.target.files?.[0]
              event.target.value = ''
              if (!file) return
              try {
                onChange(await readCertificateFile(file))
                setUploadError(null)
              } catch {
                setUploadError(NOT_A_CERTIFICATE)
              }
            }}
          />
        </>
      }
    >
      <Textarea
        id="video-provider-certificate"
        value={value}
        onChange={(event) => {
          setUploadError(null)
          onChange(event.target.value)
        }}
        placeholder={t(
          'Paste the certificate as base64, or upload the .cer file',
        )}
        className={cn(
          'min-h-20 font-mono text-[12px]',
          (uploadError ?? error) && 'border-destructive',
        )}
        aria-invalid={(uploadError ?? error) ? true : undefined}
        autoComplete="off"
        spellCheck={false}
        disabled={disabled}
      />
    </Field>
  )
}

function SecretInput({
  id,
  value,
  onChange,
  placeholder,
  error,
  disabled,
}: {
  id: string
  value: string
  onChange: (value: string) => void
  placeholder: string
  error?: string
  disabled: boolean
}) {
  return (
    <Input
      id={id}
      type="password"
      value={value}
      onChange={(event) => onChange(event.target.value)}
      placeholder={placeholder}
      className={cn('font-mono', inputClass(error))}
      aria-invalid={error ? true : undefined}
      autoComplete="new-password"
      spellCheck={false}
      disabled={disabled}
    />
  )
}

function Field({
  id,
  label,
  optional,
  error,
  hint,
  action,
  children,
}: {
  id: string
  label: string
  optional?: boolean
  error?: string
  hint?: ReactNode
  action?: ReactNode
  children: ReactNode
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-2">
        <Label htmlFor={id} className="text-[12px] font-medium">
          {label}
          {optional ? (
            <span className="font-normal text-muted-foreground">
              {' '}
              {t('(optional)')}
            </span>
          ) : null}
        </Label>
        {action ? <div className="flex items-center">{action}</div> : null}
      </div>
      {children}
      {error ? (
        <p className="text-[12px] text-destructive">{t(error)}</p>
      ) : hint ? (
        <p className="text-[11px] text-muted-foreground">{hint}</p>
      ) : null}
    </div>
  )
}

const inputClass = (error?: string) =>
  cn('text-[13px]', error && 'border-destructive')
