import { describe, expect, test } from 'bun:test'
import { AppwriteException } from '@appwrite.io/console'
import {
  getClaimRecord,
  getOrganizationDomainClaimRecord,
  getOwnershipCheck,
  getOwnershipHostname,
  getRecordName,
  getVerificationMethods,
  isDomainClaimError,
  isOrganizationDomainClaimError,
  isOwnershipPending,
} from '@/lib/utils/proxy-domains'

describe('getRecordName', () => {
  test('names an apex domain @', () => {
    expect(getRecordName('example.com')).toBe('@')
    expect(getRecordName('example.co.uk')).toBe('@')
    expect(getRecordName(' Example.COM ')).toBe('@')
  })

  test('keeps every label in front of the registrable domain', () => {
    expect(getRecordName('app.example.com')).toBe('app')
    expect(getRecordName('a.b.example.com')).toBe('a.b')
    expect(getRecordName('in.mail.example.co.uk')).toBe('in.mail')
  })
})

describe('getVerificationMethods', () => {
  const targets = {
    cname: 'cloud.appwrite.io',
    a: '1.2.3.4',
    aaaa: '::1',
    nameservers: ['ns1.appwrite.zone', 'ns2.appwrite.zone'],
  }

  test('offers an apex on Cloud an ALIAS, then the nameservers, never A or AAAA', () => {
    expect(
      getVerificationMethods({
        domain: 'example.com',
        cloud: true,
        ...targets,
      }),
    ).toEqual(['alias', 'nameservers'])
  })

  test('leads a subdomain on Cloud with the CNAME and keeps A, AAAA and nameservers hidden', () => {
    expect(
      getVerificationMethods({
        domain: 'app.example.com',
        cloud: true,
        ...targets,
      }),
    ).toEqual(['cname'])
  })

  test('offers an apex on self-hosted an ALIAS, not A and AAAA', () => {
    expect(
      getVerificationMethods({
        domain: 'example.com',
        cloud: false,
        ...targets,
      }),
    ).toEqual(['alias'])
  })

  test('leaves out what the server does not report', () => {
    expect(
      getVerificationMethods({
        domain: 'example.com',
        cloud: true,
        cname: 'cloud.appwrite.io',
        nameservers: [],
      }),
    ).toEqual(['alias'])
    expect(
      getVerificationMethods({
        domain: 'app.example.com',
        cloud: false,
        a: '1.2.3.4',
        aaaa: '::1',
        nameservers: [],
      }),
    ).toEqual(['a', 'aaaa'])
  })
})

describe('getClaimRecord', () => {
  test('puts the project ID at _appwrite relative to the zone', () => {
    expect(getClaimRecord('example.com', 'project1')).toEqual({
      type: 'TXT',
      name: '_appwrite',
      value: 'project1',
      ttl: 3600,
    })
    expect(getClaimRecord('app.example.com', 'project1').name).toBe(
      '_appwrite.app',
    )
    expect(getClaimRecord('in.mail.example.co.uk', 'project1').name).toBe(
      '_appwrite.in.mail',
    )
  })
})

describe('ownership record of a contested rule', () => {
  const cname = { type: 'CNAME', status: 'verified', required: false }

  test('names the TXT record at _appwrite in front of the full domain', () => {
    expect(getOwnershipHostname('app.example.com')).toBe(
      '_appwrite.app.example.com',
    )
  })

  test('finds no ownership check on an uncontested rule', () => {
    const rule = { records: [cname] }
    expect(getOwnershipCheck(rule)).toBeUndefined()
    expect(isOwnershipPending(rule)).toBe(false)
    expect(isOwnershipPending({ records: null })).toBe(false)
  })

  test('waits on a required TXT record until it is verified', () => {
    const txt = { type: 'TXT', status: 'missing', required: true }
    expect(getOwnershipCheck({ records: [cname, txt] })).toBe(txt)
    expect(isOwnershipPending({ records: [cname, txt] })).toBe(true)
    expect(
      isOwnershipPending({
        records: [cname, { ...txt, status: 'mismatch' }],
      }),
    ).toBe(true)
  })

  test('stops waiting once the holder proved it owns the domain', () => {
    expect(
      isOwnershipPending({
        records: [cname, { type: 'TXT', status: 'verified', required: false }],
      }),
    ).toBe(false)
  })
})

describe('getOrganizationDomainClaimRecord', () => {
  test('puts domain:<organizationId> at _appwrite, not the team:<id> of a sign-on domain', () => {
    expect(getOrganizationDomainClaimRecord('example.com', 'org1')).toEqual({
      type: 'TXT',
      name: '_appwrite',
      value: 'domain:org1',
      ttl: 3600,
    })
    expect(
      getOrganizationDomainClaimRecord('shop.example.co.uk', 'org1').name,
    ).toBe('_appwrite.shop')
  })
})

describe('isOrganizationDomainClaimError', () => {
  test('asks for a claim only when another organization holds the domain', () => {
    expect(
      isOrganizationDomainClaimError(
        new AppwriteException(
          'This domain belongs to another organization.',
          409,
          'domain_claim_required',
        ),
      ),
    ).toBe(true)
    expect(
      isOrganizationDomainClaimError(
        new AppwriteException(
          'Domain with provided name already exists.',
          409,
          'domain_already_exists',
        ),
      ),
    ).toBe(false)
    expect(isOrganizationDomainClaimError(new Error('network'))).toBe(false)
  })
})

describe('isDomainClaimError', () => {
  test('asks for a claim on a pointed domain or one another project holds', () => {
    expect(
      isDomainClaimError(
        new AppwriteException(
          'This domain already points to Appwrite.',
          400,
          'rule_verification_failed',
        ),
      ),
    ).toBe(true)
    expect(
      isDomainClaimError(
        new AppwriteException(
          'Domain is already used by another project.',
          409,
          'rule_claim_required',
        ),
      ),
    ).toBe(true)
  })

  test('leaves every other create failure alone', () => {
    expect(
      isDomainClaimError(
        new AppwriteException(
          'Domain already assigned to a different project.',
          409,
          'rule_already_exists',
        ),
      ),
    ).toBe(false)
    expect(isDomainClaimError(new Error('Network request failed'))).toBe(false)
    expect(isDomainClaimError(null)).toBe(false)
  })
})
