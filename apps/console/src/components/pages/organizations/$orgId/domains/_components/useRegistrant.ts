import { useEffect, useState } from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  useBillingAddresses,
  useOrganizationById,
} from '@/lib/react-query/hooks'
import type { DomainRegistrant } from '@/lib/react-query/hooks/domains'
import { useT } from '@/lib/i18n/translate'

function splitAccountName(name: string): {
  firstName: string
  lastName: string
} {
  const t = name.trim()
  if (!t) return { firstName: '', lastName: '' }
  const i = t.indexOf(' ')
  if (i <= 0) return { firstName: t, lastName: '' }
  return {
    firstName: t.slice(0, i),
    lastName: t.slice(i + 1).trim(),
  }
}

export type Registrant = ReturnType<typeof useRegistrant>

/** Who a domain is registered to, prefilled from the account and organization. */
export function useRegistrant(orgId: string | undefined) {
  const t = useT()
  const { account } = useAuth()
  const { organization } = useOrganizationById(orgId)
  const { addresses } = useBillingAddresses()

  const [firstName, setFirstName] = useState('')
  const [lastName, setLastName] = useState('')
  const [email, setEmail] = useState('')
  const [phone, setPhone] = useState('')
  const [companyName, setCompanyName] = useState('')
  const [billingAddressId, setBillingAddressId] = useState('')

  useEffect(() => {
    if (!account) return
    const { firstName: f, lastName: l } = splitAccountName(account.name || '')
    setFirstName((prev) => prev || f)
    setLastName((prev) => prev || l)
    setEmail((prev) => prev || account.email || '')
    setPhone((prev) => prev || account.phone || '')
  }, [account])

  // Pick a valid billing address once addresses load (org default or first).
  useEffect(() => {
    if (addresses.length === 0) return
    setBillingAddressId((prev) => {
      if (prev && addresses.some((a) => a.$id === prev)) return prev
      const orgAddr = organization?.billingAddressId
      if (orgAddr && addresses.some((a) => a.$id === orgAddr)) return orgAddr
      return addresses[0].$id
    })
  }, [addresses, organization?.billingAddressId])

  /** The details to send, or an error naming the first one missing. */
  const getContact = (): DomainRegistrant => {
    if (!billingAddressId) {
      throw new Error(t('Select a billing address'))
    }
    if (!firstName.trim() || !lastName.trim()) {
      throw new Error(t('First and last name are required'))
    }
    if (!email.trim()) {
      throw new Error(t('Email is required'))
    }
    if (!phone.trim()) {
      throw new Error(t('Phone is required (E.164, e.g. +15551234567)'))
    }
    return {
      firstName: firstName.trim(),
      lastName: lastName.trim(),
      email: email.trim(),
      phone: phone.trim(),
      billingAddressId,
      companyName: companyName.trim() || undefined,
    }
  }

  return {
    firstName,
    setFirstName,
    lastName,
    setLastName,
    email,
    setEmail,
    phone,
    setPhone,
    companyName,
    setCompanyName,
    billingAddressId,
    setBillingAddressId,
    addresses,
    hasAddress: addresses.length > 0 && !!billingAddressId,
    getContact,
  }
}
