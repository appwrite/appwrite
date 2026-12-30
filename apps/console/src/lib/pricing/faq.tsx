import type { ReactNode } from 'react'
import { BlogPageAnchor } from '@/components/global/shared/BlogPageAnchor'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { useT } from '@/lib/i18n/translate'
import type { PricingFlag } from './flags'
import { getPricingAnnualSavings, pricingPlans } from './plans'
import { formatPricedText, priced, type PricedText } from './priced-text'

export type FaqItem = {
  question: string
  /** A function when the answer quotes prices. */
  answer:
    | ReactNode
    | ((currency: string, t: (text: string) => string) => ReactNode)
  /** Shown only while this Console feature flag is on. */
  flag?: PricingFlag
}

const linkClassName =
  'link-neutral'

/** Translates a text fragment inside JSX answers at render time. */
function T({ children }: { children: string }) {
  const t = useT()
  return <>{t(children.trim())}</>
}

const pro = pricingPlans.find((plan) => plan.id === 'pro')

const ANNUAL_BILLING_ANSWER: PricedText = {
  text: 'You pay for the whole year at once. Pro is {annual} instead of {monthly}, which saves {savings}%. Add-ons and usage beyond your plan are still billed monthly. You can switch back to monthly at any time, and the unused part of the year becomes credit for your organization.',
  prices: {
    annual: pro?.annualPrices ?? {},
    monthly: Object.fromEntries(
      Object.entries(pro?.prices ?? {}).map(([currency, price]) => [
        currency,
        (price ?? 0) * 12,
      ]),
    ),
  },
}

export const pricingFaqItems: readonly FaqItem[] = [
  {
    question: 'What payment methods does Appwrite support?',
    answer: (
      <>
        <T>Appwrite currently supports</T>{' '} {/* pragma: allowlist secret */}
        <DocsRouteLink
          className={linkClassName}
          href="/docs/advanced/billing/payments#payment-methods"
        >
          <T>credit and debit card payments</T>
        </DocsRouteLink>
        . <T>We are actively working on adding support for more methods. Please</T>{' '}
        <ContactSalesLink className={linkClassName}>
          <T>contact us</T>
        </ContactSalesLink>{' '}
        <T>in case this is an issue for you.</T>
      </>
    ),
  },
  {
    question: 'How does annual billing work?',
    answer: (currency, t) =>
      formatPricedText(
        ANNUAL_BILLING_ANSWER,
        currency,
        t,
      ).replace('{savings}', String(getPricingAnnualSavings(pricingPlans, currency))),
  },
  {
    question: 'What happens if I reach a resource limit in my Pro plan?',
    answer: (
      <>
        <T>
          Your project will continue to run, and additional charges will apply. You can find the costs for additional resources in the pricing plans comparison below. We will also send you email reminders when you hit 75% and 100% of your resource limits. To avoid unexpected payments, you can set up a
        </T>{' '}
        <DocsRouteLink
          className={linkClassName}
          href="/docs/advanced/billing/pro#budget-cap"
        >
          <T>budget cap</T>
        </DocsRouteLink>{' '}
        <T>on your organization.</T>{' '}
        <DocsRouteLink
          className={linkClassName}
          href="/docs/advanced/billing/pro#reaching-resource-limits"
        >
          <T>Learn more in our docs</T>
        </DocsRouteLink>
        .
      </>
    ),
  },
  {
    question: 'What happens if I reach a resource limit in my Free plan?',
    answer: (
      <>
        <T>
          Your project will freeze, and Appwrite Console will continue running in read-only mode. You need to upgrade to Pro, remove resources that exceed their limit, or wait for the next billing cycle, which resets usage limits. {/* pragma: allowlist secret */}
        </T>{' '}
        <DocsRouteLink
          className={linkClassName}
          href="/docs/advanced/billing/pro#reaching-resource-limits"
        >
          <T>Learn more in our docs</T>
        </DocsRouteLink>
        .
      </>
    ),
  },
  {
    question: 'Why does Appwrite ask for payment verification for up to $150?',
    answer: (
      <>
        <T>
          The Reserve Bank of India (RBI) mandates additional security measures for recurring payments on Indian cards. Appwrite is obligated to ask for verification before billing your card. Appwrite asks for verification for up to $150 in case you use add-ons, but will not charge more than the actual amount used or your budget cap. If you need higher limits, {/* pragma: allowlist secret */}
        </T>{' '}
        <a className={linkClassName} href="mailto:billing@appwrite.io">
          <T>contact us</T>
        </a>
        .
      </>
    ),
  },
  {
    question: 'How can I join the OSS program?',
    answer: (
      <>
        <T>
          The OSS program is exclusively for active open-source maintainers using Appwrite Cloud. You can find more information on how to join the program in our {/* pragma: allowlist secret */}
        </T>{' '}
        <BlogPageAnchor
          className={linkClassName}
          href="/blog/post/announcing-the-appwrite-oss-program"
        >
          <T>announcement blog</T>
        </BlogPageAnchor>
        .
      </>
    ),
  },
  {
    question: 'Is Appwrite a fit for startups?',
    answer: (
      <>
        <T>
          Founders ship auth, data, files, functions, and hosting from one Appwrite project. See how on the
        </T>{' '}
        <MarketingSiteLink className={linkClassName} href="/startups">
          <T>Startups page</T>
        </MarketingSiteLink>
        .
      </>
    ),
  },
  {
    question: 'How much does an Appwrite Zero project cost?',
    flag: 'zero',
    answer:
      'Nothing. A Zero project needs no signup and runs on Free plan limits for one hour, and you can extend it by an hour up to three times. Claim it within 24 hours after it stops to keep it: it then joins your organization and is billed on your plan like any other project. Projects nobody claims are deleted.',
  },
  {
    question: 'How are code review credits counted?',
    answer: (currency, t) =>
      formatPricedText(
        priced(
          'Each completed review uses credits by its strength: 10 for basic, 50 for normal, and 500 for expert. An answer to a review comment costs 1 credit, and failed reviews are free. Free includes 100 credits a month and Pro 2,000. On Pro, extra credits cost {price} per 100; on Free, using the month\'s credits blocks the organization\'s projects until the next billing cycle, like any other Free plan limit.',
          { USD: 1, GBP: 0.78, EUR: 0.94 },
        ),
        currency,
        t,
      ),
  },
  {
    question: 'I have a Free plan account. How do I upgrade to a paid plan?',
    answer:
      'If you want to upgrade to a paid plan, you can do so in your Appwrite dashboard, select your organization, and change your plan in the Billing section.',
  },
  {
    question: 'How can I apply credits to my organization?',
    answer:
      'Go to the Appwrite Console and select the organization you wish to add credits to. In your organization overview, you can switch to the billing tab. Here, you need to go to the bottom of the page, where you will find the ability to add credits, as well as see the status of your credits. Credits are only relevant to Pro organizations since Free organizations are 100% free.',
  },
  {
    question: 'Where can I find an overview of my organization usage stats?',
    answer:
      "Go to the Appwrite Console and select the organization you wish to view. Here, you will find a usage tab with an overview of all your project's usage stats.",
  },
  {
    question:
      'Where can I find information about my invoices and other billing information?',
    answer:
      'Go to the Appwrite Console and use the drop-down menu in the top right corner to navigate to your organization overview by clicking on your organization. This will bring you to your overview, where you can select the billing tab. Here you will find your overview, payment history and methods, billing address, set a budget cap, and add your credits.',
  },
  {
    question:
      'I work with sensitive data and need to sign a BAA. Does Appwrite provide this?',
    answer: (
      <>
        <T>
          Yes, you can sign a BAA with Appwrite. Learn more about our security and compliance in our {/* pragma: allowlist secret */}
        </T>{' '}
        <DocsRouteLink className={linkClassName} href="/docs/advanced/security">
          <T>documentation</T>
        </DocsRouteLink>
        .
      </>
    ),
  },
]
