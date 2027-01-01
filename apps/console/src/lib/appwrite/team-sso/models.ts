import type { Models } from '@appwrite.io/console'

/** An email domain an organization claimed for single sign-on. */
export type SSODomain = Models.SsoDomain

export type SSODomainList = Models.SsoDomainList

export type SSOProviderType = 'oidc' | 'saml'

/**
 * An organization's identity provider. The client secret never leaves the server.
 * The SAML fields are not in a Console SDK release yet, see `./saml`.
 */
export type SSOProvider = Omit<Models.SsoProvider, 'type'> & {
  type: SSOProviderType
  samlMetadataURL?: string
  samlEntityId?: string
  samlSSOURL?: string
  samlCertificate?: string
  /** Appwrite's entity ID, to register at the identity provider. */
  samlSPEntityId?: string
  /** Appwrite's ACS URL, to register at the identity provider. */
  samlACSURL?: string
}

export type SSOProviderList = Omit<Models.SsoProviderList, 'providers'> & {
  providers: SSOProvider[]
}

/** One way to sign in, as offered for an email on the sign-in page. */
export type SSOSignInProvider = Models.SsoSignInProvider

export type SSOSignInProviderList = Models.SsoSignInProviderList

export type OidcProviderParams = {
  name: string
  roles: string[]
  clientId: string
  /** Omit on update to keep the stored secret. */
  clientSecret?: string
  wellKnownURL?: string
  authorizationURL?: string
  tokenURL?: string
  userInfoURL?: string
  enabled?: boolean
}

/** The metadata URL, or all of the entity ID, SSO URL and certificate. */
export type SamlProviderParams = {
  name: string
  roles: string[]
  metadataURL?: string
  entityId?: string
  ssoURL?: string
  certificate?: string
  enabled?: boolean
}
