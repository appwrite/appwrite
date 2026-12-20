import { PhpConstants, phpArray, phpString } from './php-constants'

export const INSTALLER_GENERATOR = 'Appwrite\\Docker\\Compose\\Generator'

const SERVICE = 'HTTPS_REDIRECT_SERVICE'

const LABELS = 'HTTPS_REDIRECT_LABELS'

export type HttpsRedirect = { service: string | null; labels: string[] }

/**
 * The labels Generator::addHttpsRedirect() appends at the default HTTPS port,
 * rendered as `key=value` in the installer's order. A release whose installer
 * predates the redirect declares neither constant and renders no labels.
 */
export function installerHttpsRedirect(installer: PhpConstants): HttpsRedirect {
  if (!installer.has(INSTALLER_GENERATOR, LABELS)) {
    return { service: null, labels: [] }
  }
  const constant = (name: string) => ({
    label: `${INSTALLER_GENERATOR}::${name}`,
    value: installer.get(INSTALLER_GENERATOR, name),
  })
  const service = constant(SERVICE)
  const labels = constant(LABELS)
  return {
    service: phpString(service.value, service.label),
    labels: [...phpArray(labels.value, labels.label)].map(
      ([key, value]) => `${key}=${phpString(value, labels.label)}`,
    ),
  }
}
