import { useRef, useState, type ReactNode } from 'react'
import { Upload } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import type { VideoDrmProviderType } from '@/lib/videos/drm'
import {
  NOT_A_CERTIFICATE,
  readCertificateFile,
  type AxinomEndpoint,
  type VideoDrmProviderFieldErrors,
  type VideoDrmProviderForm,
} from '@/lib/videos/drm-providers'

type FieldsProps = {
  type: VideoDrmProviderType
  form: VideoDrmProviderForm
  onChange: (patch: Partial<VideoDrmProviderForm>) => void
  errors: VideoDrmProviderFieldErrors
  /** True when updating: the key starts blank and is kept unless typed. */
  updating: boolean
  /** True when a license service moved, so the stored key has to be typed again. */
  keyRequired: boolean
  disabled: boolean
}

/** The settings of one DRM provider type, below the drawer's name and switch. */
export function ProviderFields(props: FieldsProps) {
  switch (props.type) {
    case 'axinom':
      return <AxinomFields {...props} />
    case 'clearkey':
      return <ClearKeyNote />
  }
}

/** The license service of each DRM system an Axinom tenant has, in the order of the form. */
const AXINOM_SERVICES: Array<{
  endpoint: AxinomEndpoint
  label: string
  placeholder: string
}> = [
  {
    endpoint: 'widevineEndpoint',
    label: 'Widevine license service URL',
    placeholder:
      'https://[tenant].drm-widevine-licensing.axprod.net/AcquireLicense',
  },
  {
    endpoint: 'playreadyEndpoint',
    label: 'PlayReady license service URL',
    placeholder:
      'https://[tenant].drm-playready-licensing.axprod.net/AcquireLicense',
  },
  {
    endpoint: 'fairplayEndpoint',
    label: 'FairPlay license service URL',
    placeholder:
      'https://[tenant].drm-fairplay-licensing.axprod.net/AcquireLicense',
  },
]

function AxinomFields({
  form,
  onChange,
  errors,
  updating,
  keyRequired,
  disabled,
}: FieldsProps) {
  const t = useT()
  return (
    <>
      <Field
        id="video-provider-communication-key-id"
        label={t('Communication key ID')}
        error={errors.communicationKeyId}
        hint={t(
          'The ID of the communication key of your Axinom DRM tenant, a GUID.',
        )}
      >
        <Input
          id="video-provider-communication-key-id"
          value={form.communicationKeyId}
          onChange={(event) =>
            onChange({ communicationKeyId: event.target.value })
          }
          placeholder="01234567-89ab-cdef-0123-456789abcdef"
          className={cn('font-mono', inputClass(errors.communicationKeyId))}
          aria-invalid={errors.communicationKeyId ? true : undefined}
          autoComplete="off"
          spellCheck={false}
          disabled={disabled}
        />
      </Field>
      <Field
        id="video-provider-communication-key"
        label={t('Communication key')}
        error={errors.communicationKey}
        hint={
          !updating
            ? t(
                'Appwrite signs each license request with it. Stored encrypted and never shown again.',
              )
            : keyRequired
              ? t(
                  'Enter it again: a license service URL changed, and the key only signs for the service it was given for.',
                )
              : t(
                  'Leave empty to keep the current key. Enter it again when you change a license service URL.',
                )
        }
      >
        <SecretInput
          id="video-provider-communication-key"
          value={form.communicationKey}
          onChange={(communicationKey) => onChange({ communicationKey })}
          placeholder={t('32 bytes in base64')}
          error={errors.communicationKey}
          disabled={disabled}
        />
      </Field>

      <div className="space-y-4 rounded-lg border border-border p-4">
        <div className="space-y-1">
          <p className="text-[12px] font-medium text-foreground">
            {t('License services')}
          </p>
          <p
            className={cn(
              'text-[11px]',
              errors.endpoints ? 'text-destructive' : 'text-muted-foreground',
            )}
            data-testid="video-provider-endpoints-note"
          >
            {errors.endpoints
              ? t(errors.endpoints)
              : t(
                  'Your tenant has one license service per DRM system. Fill in the systems this project should license, and leave the others empty.',
                )}
          </p>
        </div>
        {AXINOM_SERVICES.map(({ endpoint, label, placeholder }) => (
          <Field
            key={endpoint}
            id={`video-provider-${endpoint}`}
            label={t(label)}
            optional
            error={errors[endpoint]}
          >
            <Input
              id={`video-provider-${endpoint}`}
              value={form[endpoint]}
              onChange={(event) => onChange({ [endpoint]: event.target.value })}
              placeholder={placeholder}
              className={inputClass(errors[endpoint])}
              aria-invalid={errors[endpoint] ? true : undefined}
              autoComplete="off"
              spellCheck={false}
              disabled={disabled}
            />
          </Field>
        ))}
        <CertificateField
          value={form.fairplayCertificate}
          onChange={(fairplayCertificate) => onChange({ fairplayCertificate })}
          error={errors.fairplayCertificate}
          hint={t(
            'Needed with the FairPlay URL: your FairPlay Streaming certificate from Apple. Apple devices fetch it before they ask for a license, so it is not a secret.',
          )}
          disabled={disabled}
        />
      </div>

      <DurationField
        form={form}
        onChange={onChange}
        error={errors.duration}
        disabled={disabled}
        hint={t(
          "Seconds a license stays usable on a device. Empty leaves it to your tenant's policy.",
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

function DurationField({
  form,
  onChange,
  error,
  hint,
  disabled,
}: {
  form: VideoDrmProviderForm
  onChange: (patch: Partial<VideoDrmProviderForm>) => void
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
      label={t('FairPlay certificate')}
      optional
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
