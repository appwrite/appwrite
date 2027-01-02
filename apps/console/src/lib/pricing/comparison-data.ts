import { priced } from './priced-text'
import type { ComparisonTable } from './types'

/**
 * Keep every price in step with the cloud repo: overages in
 * app/config/plans/usage.json, add-ons in plans/addons.json and plans.php.
 */
export const comparisonTables: ComparisonTable[] = [
        {
            title: 'Resources',
            rows: [
                {
                    title: 'API bandwidth',
                    free: '5GB / month',
                    pro: '2TB / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional API bandwidth',
                    free: '-',
                    pro: priced('{price} per 100GB / month', { USD: 15, GBP: 12, EUR: 14 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Storage',
                    free: '2GB',
                    pro: '150GB',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional storage',
                    free: '-',
                    pro: priced('{price} per 100GB', { USD: 2.8, GBP: 2.19, EUR: 2.62 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Executions',
                    free: '750K / month',
                    pro: '3.5M / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Execution logs',
                    free: '100',
                    pro: '1000',
                    enterprise: 'Custom',
                    info: 'Number of execution logs retained per function/site'
                }
            ]
        },
        {
            title: 'Platform',
            rows: [
                {
                    title: 'Number of projects',
                    free: '2 (Shared resources)',
                    pro: '1 (Dedicated resources)',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional projects',
                    free: '-',
                    pro: priced('{price}', { USD: 15, GBP: 12, EUR: 14 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Environments',
                    free: '-',
                    pro: '3 per project',
                    enterprise: 'Custom'
                },
                {
                    title: 'Organization members',
                    free: '1',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Connected websites and apps',
                    free: '3 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'No Appwrite branding on emails',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Custom SMTP',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Webhooks',
                    free: '2 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Logs retention',
                    free: '1 hour',
                    pro: '7 days',
                    enterprise: 'Custom'
                },
                {
                    title: 'Budget caps and alerts',
                    free: 'Not needed',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Pay as you go',
                    free: '-',
                    pro: true,
                    enterprise: true
                }
            ]
        },
        {
            title: 'Auth',
            rows: [
                {
                    title: 'Users',
                    free: '75K MAU',
                    pro: '200K MAU',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional users',
                    free: '-',
                    pro: priced('{price} per 1,000 users', { USD: 3 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Phone OTP',
                    free: '-',
                    pro: { text: 'View rates', href: '/docs/advanced/billing/phone-otp#rates' },
                    enterprise: 'Custom'
                },
                {
                    title: 'Teams',
                    free: '100 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'SSO',
                    free: '-',
                    pro: priced('Add-on, {price} / month per project', { USD: 150, GBP: 118, EUR: 140 }),
                    enterprise: true
                }
            ]
        },
        {
            title: 'Databases',
            rows: [
                {
                    title: 'Databases',
                    free: '1 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Documents',
                    free: 'Unlimited',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Reads',
                    free: '500K / month',
                    pro: '1750K / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Writes',
                    free: '250K / month',
                    pro: '750K / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional reads',
                    free: '-',
                    pro: priced('{price} per 100k reads', { USD: 0.06, GBP: 0.05, EUR: 0.06 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional writes',
                    free: '-',
                    pro: priced('{price} per 100k writes', { USD: 0.1, GBP: 0.08, EUR: 0.09 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Text embeddings (Nomic)',
                    free: '1M tokens / month',
                    pro: '10M tokens / month',
                    enterprise: 'Custom',
                    info: 'Tokens processed by the Nomic (768 dim) text embedding model. Each model has its own monthly allowance.'
                },
                {
                    title: 'Additional Nomic embeddings',
                    free: '-',
                    pro: priced('{price} per 1M tokens', { USD: 0.1, GBP: 0.08, EUR: 0.09 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Text embeddings (MiniLM)',
                    free: '1M tokens / month',
                    pro: '10M tokens / month',
                    enterprise: 'Custom',
                    info: 'Tokens processed by the MiniLM (384 dim) text embedding model. Each model has its own monthly allowance.'
                },
                {
                    title: 'Additional MiniLM embeddings',
                    free: '-',
                    pro: priced('{price} per 1M tokens', { USD: 0.05, GBP: 0.04, EUR: 0.05 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Backups',
                    free: '-',
                    pro: 'Daily',
                    enterprise: 'Custom'
                },
                {
                    title: 'Backups retention',
                    free: '-',
                    pro: '7 days retention',
                    enterprise: 'Custom'
                },
                {
                    title: 'Data encryption',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Bulk operations',
                    free: '100 rows / request',
                    pro: '1,000 rows / request',
                    enterprise: 'Custom'
                },
                {
                    title: 'Embedding tokens',
                    free: '1M / model / month',
                    pro: '10M / model / month',
                    enterprise: 'Custom',
                    info: 'Text embedding tokens are metered per model. Free plans are capped and stop generating embeddings once the cap is reached.'
                },
                {
                    title: 'Additional embedding tokens',
                    free: '-',
                    pro: priced('From {price}/1M', { USD: 0.05, GBP: 0.04, EUR: 0.05 }),
                    enterprise: 'Custom',
                    info: {
                        text: 'nomic-embed-text is {nomic} per 1M tokens and all-minilm is {minilm} per 1M tokens, billed per started million above the plan allowance.',
                        prices: {
                            nomic: { USD: 0.1, GBP: 0.08, EUR: 0.09 },
                            minilm: { USD: 0.05, GBP: 0.04, EUR: 0.05 }
                        }
                    }
                },
                {
                    title: 'Dedicated databases',
                    free: '-',
                    pro: priced('From {price}/mo', { USD: 10, GBP: 8, EUR: 9 }),
                    enterprise: 'Custom',
                    info: 'Fixed monthly compute tiers with reserved CPU, memory, and connections. See Database pricing for tier details and add-ons.'
                }
            ]
        },
        {
            title: 'Storage',
            rows: [
                {
                    title: 'Buckets',
                    free: '1 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'File size limit',
                    free: '50MB',
                    pro: '5GB',
                    enterprise: 'Custom'
                },
                {
                    title: 'Image transformations',
                    free: '-',
                    pro: '100 origin images / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional transformations',
                    free: '-',
                    pro: priced('{price} per 1000 origin images', { USD: 5, GBP: 3.92, EUR: 4.68 }),
                    enterprise: 'Custom'
                }
            ]
        },
        {
            title: 'Videos',
            rows: [
                {
                    title: 'Encoding',
                    free: 'Counts toward GB-hours',
                    pro: 'Counts toward GB-hours',
                    enterprise: 'Counts toward GB-hours',
                    info: 'Transcoding uploads into streaming renditions runs on compute and uses GB-hours.'
                },
                {
                    title: 'Video storage',
                    free: 'Counts toward storage',
                    pro: 'Counts toward storage',
                    enterprise: 'Counts toward storage',
                    info: 'Source files, renditions, and captions.'
                },
                {
                    title: 'Streaming',
                    free: 'Counts toward bandwidth',
                    pro: 'Counts toward bandwidth',
                    enterprise: 'Counts toward bandwidth',
                    info: 'HLS and DASH playback delivered through the Appwrite CDN.'
                }
            ]
        },
        {
            title: 'Compute',
            rows: [
                {
                    title: 'Functions',
                    free: '2 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Sites',
                    free: 'Unlimited',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Function schedules',
                    free: 'Every 60 minutes or more',
                    pro: 'Any cron schedule',
                    enterprise: 'Any cron schedule'
                },
                {
                    title: 'Executions',
                    free: '750K / month',
                    pro: '3.5M / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'GB-hours',
                    free: '100 GB-hour / month',
                    pro: '1,000 GB-hour / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional GB-hours',
                    free: '-',
                    pro: priced('{price} per GB-hour', { USD: 0.06, GBP: 0.05, EUR: 0.06 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Compute options',
                    free: '0.5 CPUs - 512MB RAM',
                    pro: 'Up to 4 CPUs - 4GB RAM',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional executions',
                    free: '-',
                    pro: priced('{price} per 1m', { USD: 2, GBP: 1.57, EUR: 1.87 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Build duration',
                    info: 'Maximum time available for each Sites or Functions build',
                    free: '15 minutes',
                    pro: '45 minutes',
                    enterprise: 'Custom'
                },
                {
                    title: 'Express builds',
                    info: 'Dedicated priority queues for build jobs',
                    free: '-',
                    pro: true,
                    enterprise: true
                }
            ]
        },
        {
            title: 'Realtime',
            rows: [
                {
                    title: 'Concurrent connections',
                    free: '250',
                    pro: '500',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional connections',
                    free: '-',
                    pro: priced('{price} per 1,000', { USD: 5, GBP: 3.92, EUR: 4.68 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Messages',
                    free: '2M',
                    pro: '6M',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional messages',
                    free: '-',
                    pro: priced('{price} per 1m', { USD: 2.5, GBP: 1.96, EUR: 2.34 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Max message size',
                    free: '256 KB',
                    pro: '3 MB',
                    enterprise: 'Custom'
                }
            ]
        },
        {
            title: 'Messaging',
            rows: [
                {
                    title: 'Messages',
                    free: '1000 / month',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Topics',
                    free: '1',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Targets',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'In app notifications',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Chat',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Push notifications',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Email',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'SMS',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Discord',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'WhatsApp',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Slack',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Analytics',
                    free: '-',
                    pro: 'Coming soon',
                    enterprise: 'Coming soon'
                }
            ]
        },
        {
            title: 'Analytics',
            rows: [
                {
                    title: 'Events',
                    free: '50K / month',
                    pro: '100K / month',
                    enterprise: 'Custom',
                    info: 'Pageviews and custom events across all properties in the organization.'
                },
                {
                    title: 'Additional events',
                    free: '-',
                    pro: priced('{price} per 100K events', { USD: 3, GBP: 2.35, EUR: 2.81 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Properties',
                    free: '1 per project',
                    pro: 'Unlimited',
                    enterprise: 'Unlimited'
                },
                {
                    title: 'Data retention',
                    free: '30 days',
                    pro: '2 years',
                    enterprise: 'Custom'
                }
            ]
        },
        {
            title: 'Monitors',
            rows: [
                {
                    title: 'Usage monitors',
                    free: '3 per project',
                    pro: '25 per project',
                    enterprise: 'Custom',
                    info: 'Alert when a project crosses a usage or budget threshold.'
                },
                {
                    title: 'Usage monitor checks',
                    free: 'Every 15 minutes',
                    pro: 'Every minute',
                    enterprise: 'Every minute'
                },
                {
                    title: 'Synthetic checks',
                    free: '-',
                    pro: '10 per organization',
                    enterprise: 'Custom',
                    info: 'HTTP, DNS, TCP, and SMTP checks of your endpoints.'
                },
                {
                    title: 'Additional synthetic checks',
                    free: '-',
                    pro: priced('{price} per check / month', { USD: 2, GBP: 2, EUR: 2 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Synthetic check interval',
                    free: '-',
                    pro: 'Down to 60 seconds',
                    enterprise: 'Down to 30 seconds'
                },
                {
                    title: 'Escalations',
                    free: '1, up to 2 steps',
                    pro: '10, up to 10 steps each',
                    enterprise: 'Custom',
                    info: 'Who is notified about an alert, in which order, and how often it repeats.'
                },
                {
                    title: 'On-call responders',
                    free: '1',
                    pro: '3 included',
                    enterprise: 'Custom',
                    info: 'Members named in any step of an escalation.'
                },
                {
                    title: 'Additional on-call responders',
                    free: '-',
                    pro: priced('{price} per responder / month', { USD: 25, GBP: 20, EUR: 23 }),
                    enterprise: 'Custom'
                },
                {
                    title: 'Alert history',
                    free: '30 days',
                    pro: '90 days',
                    enterprise: '365 days'
                }
            ]
        },
        {
            title: 'Reviews',
            rows: [
                {
                    title: 'Code review credits',
                    free: '100 / month',
                    pro: '2,000 / month',
                    enterprise: 'Custom',
                    info: 'A basic review uses 10 credits, a normal review 50, and an expert review 500. An answer to a review comment costs 1 credit, and failed reviews are free.'
                },
                {
                    title: 'Additional credits',
                    free: '-',
                    pro: priced('{price} per 100 credits', { USD: 1, GBP: 0.78, EUR: 0.94 }),
                    enterprise: 'Custom'
                }
            ]
        },
        {
            title: 'Others',
            rows: [
                {
                    title: 'Screenshots',
                    free: '50 / month',
                    pro: '5,000 / month',
                    enterprise: 'Custom'
                },
                {
                    title: 'Additional screenshots',
                    free: '-',
                    pro: priced('{price} per screenshot', { USD: 0.004, GBP: 0.003, EUR: 0.004 }),
                    enterprise: 'Custom'
                }
            ]
        },
        {
            title: 'Domains',
            rows: [
                {
                    title: 'Domains per organization',
                    info: 'Limit for Appwrite-registered, transferred, and external domains with Appwrite DNS in an organization.',
                    free: '1',
                    pro: '50',
                    enterprise: 'Custom'
                },
                {
                    title: 'Domain registration',
                    info: 'Register or transfer domains through Appwrite at registry pricing. Quotes appear before checkout.',
                    free: {
                        text: 'View pricing',
                        href: '/docs/products/domains/pricing'
                    },
                    pro: {
                        text: 'View pricing',
                        href: '/docs/products/domains/pricing'
                    },
                    enterprise: {
                        text: 'View pricing',
                        href: '/docs/products/domains/pricing'
                    }
                },
                {
                    title: 'Appwrite DNS',
                    free: true,
                    pro: true,
                    enterprise: true
                }
            ]
        },
        {
            title: 'Network',
            rows: [
                {
                    title: 'Content delivery network',
                    info: 'Available across all Appwrite services, with 200+ global PoP locations for low-latency delivery across Backend API, Serverless Functions, Storage files, and hosted websites.',
                    free: 'Basic',
                    pro: 'Advanced',
                    enterprise: 'Advanced'
                },
                {
                    title: 'Edge compute',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'DDoS mitigation',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Content compression',
                    info: 'Support for brotli, zstd, and gzip for text compression and webp for image compression',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'TLS encryption',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Firewall rules',
                    free: '2 per project',
                    pro: '50 per project',
                    enterprise: 'Custom'
                },
                {
                    title: 'Logs',
                    free: '-',
                    pro: '-',
                    enterprise: 'Coming soon'
                }
            ]
        },
        {
            title: 'Security',
            rows: [
                {
                    title: 'Organization roles',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Console SSO',
                    free: '-',
                    pro: { text: '$350 per organization / month', href: '/docs/advanced/security/sso' },
                    enterprise: 'Custom',
                    info: 'An add-on that lets your organization\'s members sign in to the Appwrite Console through your company\'s identity provider.'
                },
                {
                    title: 'SOC-2, HIPAA, and BAA',
                    free: '-',
                    pro: 'Add-on',
                    enterprise: true
                },
                {
                    title: 'Custom organization roles',
                    free: '-',
                    pro: '-',
                    enterprise: 'Coming soon'
                },
                {
                    title: 'Activity logs',
                    free: '-',
                    pro: '-',
                    enterprise: 'Coming soon'
                }
            ]
        },
        {
            title: 'Support',
            rows: [
                {
                    title: 'Community',
                    free: true,
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'Email',
                    free: '-',
                    pro: true,
                    enterprise: true
                },
                {
                    title: 'SLA',
                    free: '-',
                    pro: '-',
                    enterprise: 'Custom'
                },
                {
                    title: 'Private Slack channel',
                    free: '-',
                    pro: '-',
                    enterprise: 'Custom'
                }
            ]
        }
    ]
