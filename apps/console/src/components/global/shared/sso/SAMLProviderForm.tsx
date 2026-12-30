import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { samlACSURL, type SSOProvider } from '@/lib/appwrite/team-sso'
import { useT } from '@/lib/i18n/translate'
import { teamsFor, useSaveSamlSSOProvider } from '@/lib/react-query/hooks'
import type { SSOTarget } from '@/lib/sso-target'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  httpsURLError,
  OrganizationRolesField,
  ProviderEnabledField,
  ProviderNameField,
  ReadOnlyURLField,
} from './ProviderFields'
import {
  SSO_ERROR_TEXT,
  useSingleSubmit,
  useSSOAddonErrorHandler,
} from './SSOCardHelpers'

/**
 * Add an organization's SAML provider, or update one. Appwrite's entity ID
 * carries the provider's ID, so it exists only once the provider does: adding
 * one ends on a step that shows it instead of closing the dialog.
 */
export function SAMLProviderForm({
  provider,
  target,
  onDone,
}: {
  provider: SSOProvider | null
  target: SSOTarget
  onDone: () => void
}) {
  const t = useT()
  const save = useSaveSamlSSOProvider(target)
  const onAddonError = useSSOAddonErrorHandler(target)
  const submitOnce = useSingleSubmit()
  const [created, setCreated] = useState<SSOProvider | null>(null)
  const [name, setName] = useState(provider?.name ?? '')
  const [roles, setRoles] = useState<string[]>(provider?.roles ?? ['developer'])
  const [metadataURL, setMetadataURL] = useState(
    provider?.samlMetadataURL ?? '',
  )
  const [entityId, setEntityId] = useState(provider?.samlEntityId ?? '')
  const [ssoURL, setSSOURL] = useState(provider?.samlSSOURL ?? '')
  const [certificate, setCertificate] = useState(
    provider?.samlCertificate ?? '',
  )
  const [enabled, setEnabled] = useState(provider?.enabled ?? true)
  const [manual, setManual] = useState(
    !!(
      provider?.samlEntityId ||
      provider?.samlSSOURL ||
      provider?.samlCertificate
    ),
  )
  // Missing fields are named once the person tries to save.
  const [submitted, setSubmitted] = useState(false)

  const hasSettings =
    metadataURL.trim() !== '' ||
    [entityId, ssoURL, certificate].every((value) => value.trim() !== '')
  const errors = {
    name: submitted && name.trim() === '' ? t('Required') : null,
    metadataURL:
      httpsURLError(metadataURL, t) ??
      (submitted && !hasSettings
        ? t('Enter the metadata URL, or set all three fields manually.')
        : null),
    ssoURL: httpsURLError(ssoURL, t),
  }

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    const valid =
      name.trim() !== '' &&
      roles.length > 0 &&
      hasSettings &&
      !errors.ssoURL &&
      httpsURLError(metadataURL, t) === null
    if (!valid) return
    submitOnce((settle) =>
      save.mutate(
        {
          providerId: provider?.$id,
          params: {
            name: name.trim(),
            roles,
            metadataURL: metadataURL.trim(),
            entityId: entityId.trim(),
            ssoURL: ssoURL.trim(),
            certificate: certificate.trim(),
            enabled,
          },
        },
        {
          onSuccess: (saved) => {
            toast.success(
              provider
                ? t('Identity provider updated')
                : t('Identity provider added'),
            )
            if (provider) onDone()
            else setCreated(saved)
          },
          onError: (failure: Error) => {
            if (onAddonError(failure)) {
              onDone()
              return
            }
            toast.error(
              getErrorMessage(failure) || t('Failed to save identity provider'),
            )
          },
          onSettled: settle,
        },
      ),
    )
  }

  const saved = created ?? provider
  const acsURL = saved?.samlACSURL || samlACSURL(teamsFor(target).client)
  const registerFields = (
    <>
      {saved?.samlSPEntityId ? (
        <ReadOnlyURLField
          id="sso-saml-sp-entity-id"
          label={t('Appwrite entity ID')}
          value={saved.samlSPEntityId}
          hint={t('This is also the URL of the Appwrite metadata.')}
        />
      ) : null}
      <ReadOnlyURLField id="sso-saml-acs" label={t('ACS URL')} value={acsURL} />
    </>
  )

  if (created) {
    return (
      <div>
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Finish at your identity provider')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'Add these to the SAML application at your identity provider. You can find them again when you update this identity provider.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-4 px-6 py-4">
          {registerFields}
          <p className="text-[13px] text-muted-foreground">
            {t(
              "People can't sign in without an email address. Send it as the NameID or in an attribute named email.",
            )}
          </p>
        </div>
        <div className="flex justify-end border-t border-border bg-muted/30 px-6 py-4">
          <Button type="button" onClick={onDone}>
            {t('Done')}
          </Button>
        </div>
      </div>
    )
  }

  const enabledRow = (
    <ProviderEnabledField
      checked={enabled}
      onChange={setEnabled}
      disabled={save.isPending}
    />
  )

  return (
    <form onSubmit={handleSubmit}>
      <DialogHeader className="px-6 pt-6 pb-4 text-start">
        <DialogTitle>
          {provider
            ? t('Update SAML identity provider')
            : t('Add SAML identity provider')}
        </DialogTitle>
        <DialogDescription className="text-[13px] mt-2">
          {provider
            ? t('Change how people sign in through this identity provider.')
            : t(
                'Create a SAML 2.0 application at your identity provider, add the ACS URL there, then fill in its details. You get the entity ID to add there once you save.',
              )}
        </DialogDescription>
      </DialogHeader>
      <div className="border-t border-border" />
      <div className="max-h-[60vh] space-y-4 overflow-y-auto px-6 py-4">
        {/* Turning a provider on or off is the usual reason to update one. */}
        {provider ? enabledRow : null}
        {registerFields}
        <ProviderNameField
          value={name}
          onChange={setName}
          error={errors.name}
          disabled={save.isPending}
        />
        <OrganizationRolesField
          value={roles}
          onChange={setRoles}
          submitted={submitted}
          disabled={save.isPending}
        />
        <div className="space-y-2">
          <Label
            htmlFor="sso-saml-metadata"
            className="text-[13px] font-medium"
          >
            {t('Metadata URL')}
          </Label>
          <Input
            id="sso-saml-metadata"
            dir="ltr"
            value={metadataURL}
            placeholder="https://example.okta.com/app/abc123/sso/saml/metadata"
            maxLength={2048}
            onChange={(event) => setMetadataURL(event.target.value)}
            aria-invalid={!!errors.metadataURL}
            aria-describedby={
              errors.metadataURL ? 'sso-saml-metadata-message' : undefined
            }
            disabled={save.isPending}
          />
          {errors.metadataURL ? (
            <p
              id="sso-saml-metadata-message"
              className={`text-[12px] ${SSO_ERROR_TEXT}`}
            >
              {errors.metadataURL}
            </p>
          ) : null}
          {!manual ? (
            <button
              type="button"
              className="text-[12px] text-muted-foreground underline underline-offset-2 hover:text-foreground"
              onClick={() => setManual(true)}
            >
              {t('Set the fields manually')}
            </button>
          ) : null}
        </div>
        {manual ? (
          <div className="space-y-4 rounded-md border border-border p-4">
            <p className="text-[12px] text-muted-foreground">
              {t(
                'Set all three when your identity provider has no metadata URL. They are not used while a metadata URL is set.',
              )}
            </p>
            <div className="space-y-2">
              <Label
                htmlFor="sso-saml-entity-id"
                className="text-[13px] font-medium"
              >
                {t('Identity provider entity ID')}
              </Label>
              <Input
                id="sso-saml-entity-id"
                dir="ltr"
                value={entityId}
                maxLength={1024}
                onChange={(event) => setEntityId(event.target.value)}
                disabled={save.isPending}
              />
            </div>
            <div className="space-y-2">
              <Label
                htmlFor="sso-saml-sso-url"
                className="text-[13px] font-medium"
              >
                {t('Single sign-on URL')}
              </Label>
              <Input
                id="sso-saml-sso-url"
                dir="ltr"
                value={ssoURL}
                maxLength={2048}
                onChange={(event) => setSSOURL(event.target.value)}
                aria-invalid={!!errors.ssoURL}
                aria-describedby={
                  errors.ssoURL ? 'sso-saml-sso-url-message' : undefined
                }
                disabled={save.isPending}
              />
              {errors.ssoURL ? (
                <p
                  id="sso-saml-sso-url-message"
                  className={`text-[12px] ${SSO_ERROR_TEXT}`}
                >
                  {errors.ssoURL}
                </p>
              ) : null}
            </div>
            <div className="space-y-2">
              <Label
                htmlFor="sso-saml-certificate"
                className="text-[13px] font-medium"
              >
                {t('Signing certificate')}
              </Label>
              <Textarea
                id="sso-saml-certificate"
                dir="ltr"
                value={certificate}
                placeholder="-----BEGIN CERTIFICATE-----"
                maxLength={16384}
                spellCheck={false}
                onChange={(event) => setCertificate(event.target.value)}
                className="max-h-40 font-mono text-[12px] md:text-[12px]"
                disabled={save.isPending}
              />
            </div>
          </div>
        ) : null}
        {provider ? null : enabledRow}
      </div>
      <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
        <Button type="button" variant="outline" onClick={onDone}>
          {t('Cancel')}
        </Button>
        <Button type="submit" disabled={save.isPending}>
          {save.isPending ? t('Saving...') : provider ? t('Update') : t('Add')}
        </Button>
      </div>
    </form>
  )
}
