import type { Models } from '@appwrite.io/console'

// Indian GST identification number: state code, PAN, entity number, a fixed Z, checksum.
export const GSTIN_PATTERN = /^[0-9]{2}[A-Z]{5}[0-9]{4}[A-Z][1-9A-Z]Z[0-9A-Z]$/

/**
 * Whether a paid organization still owes the details GST invoices need. With
 * no address on file, only the visitor's country says the organization is Indian.
 */
export function needsGstBillingDetails({
  billingAddressId,
  address,
  visitorCountry,
}: {
  billingAddressId: string | null | undefined
  address: Pick<Models.BillingAddress, 'country' | 'state'> | null | undefined
  visitorCountry: string | null
}): boolean {
  if (!billingAddressId) return visitorCountry === 'IN'
  return address?.country === 'IN' && !address.state
}
