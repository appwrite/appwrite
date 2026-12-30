import { useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { Plus } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { AddressModal } from '@/components/pages/account/Payments/Address'
import { useT } from '@/lib/i18n/translate'
import type { Registrant } from './useRegistrant'

function addressLabel(a: Models.BillingAddress) {
  const parts = [
    a.streetAddress,
    a.addressLine2,
    a.city,
    a.state,
    a.postalCode,
    a.country,
  ]
    .filter(Boolean)
    .join(', ')
  return parts || a.$id
}

/** Contact and address cards for buying a domain or transferring one in. */
export function RegistrantContact({
  orgId,
  registrant,
  description,
}: {
  orgId: string
  registrant: Registrant
  description?: string
}) {
  const t = useT()
  const [addressModalOpen, setAddressModalOpen] = useState(false)

  return (
    <>
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Registrant contact')}
          </h3>
          {description ? (
            <p className="text-[13px] text-muted-foreground mt-2">
              {description}
            </p>
          ) : null}
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 space-y-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="registrant-first" className="text-[13px]">
                {t('First name')}
              </Label>
              <Input
                id="registrant-first"
                value={registrant.firstName}
                onChange={(e) => registrant.setFirstName(e.target.value)}
                className="h-9 text-[13px]"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="registrant-last" className="text-[13px]">
                {t('Last name')}
              </Label>
              <Input
                id="registrant-last"
                value={registrant.lastName}
                onChange={(e) => registrant.setLastName(e.target.value)}
                className="h-9 text-[13px]"
              />
            </div>
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="registrant-email" className="text-[13px]">
              {t('Email')}
            </Label>
            <Input
              id="registrant-email"
              type="email"
              value={registrant.email}
              onChange={(e) => registrant.setEmail(e.target.value)}
              className="h-9 text-[13px]"
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="registrant-phone" className="text-[13px]">
              {t('Phone (E.164)')}
            </Label>
            <Input
              id="registrant-phone"
              value={registrant.phone}
              onChange={(e) => registrant.setPhone(e.target.value)}
              placeholder="+15551234567"
              className="h-9 text-[13px] font-mono"
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="registrant-company" className="text-[13px]">
              {t('Company (optional)')}
            </Label>
            <Input
              id="registrant-company"
              value={registrant.companyName}
              onChange={(e) => registrant.setCompanyName(e.target.value)}
              className="h-9 text-[13px]"
            />
          </div>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Billing address')}
          </h3>
          <p className="text-[13px] text-muted-foreground mt-2">
            {t('Used for registry contact and invoicing.')}
          </p>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 space-y-3">
          {registrant.addresses.length > 0 ? (
            <Select
              value={registrant.billingAddressId || undefined}
              onValueChange={registrant.setBillingAddressId}
            >
              <SelectTrigger className="h-9 w-full min-w-0 text-[13px]">
                <SelectValue placeholder={t('Select billing address')} />
              </SelectTrigger>
              <SelectContent>
                {registrant.addresses.map((a) => (
                  <SelectItem key={a.$id} value={a.$id}>
                    {addressLabel(a)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ) : (
            <div className="rounded-md border border-border bg-background px-3 py-2 text-[13px] text-muted-foreground">
              {t('No billing addresses on file.')}
            </div>
          )}
          <Button
            variant="ghost"
            size="sm"
            className="h-8 text-[13px]"
            onClick={() => setAddressModalOpen(true)}
          >
            <Plus className="me-1.5 h-4 w-4" />
            {t('Add billing address')}
          </Button>
        </div>
      </div>

      <AddressModal
        open={addressModalOpen}
        onOpenChange={setAddressModalOpen}
        organizationId={orgId}
        elevatedForWizard
        onSuccess={(address) => {
          setAddressModalOpen(false)
          if (address?.$id) {
            registrant.setBillingAddressId(address.$id)
          }
        }}
      />
    </>
  )
}
