import type { AlternativeContent } from '@/lib/alternatives/types'

export const supabaseAlternativeContent: AlternativeContent = {
  comparison: [
    {
      title: 'Platform',
      rows: [
        {
          label: 'Web hosting (static and SSR)',
          appwrite: { value: true, note: 'Sites, with Git deploys and previews' },
          competitor: { value: false, note: 'Needs a separate frontend host' },
        },
        {
          label: 'Email, SMS, and push messaging',
          appwrite: { value: true, note: 'Appwrite Push (no Firebase) + 15 providers' },
          competitor: { value: false, note: 'Needs external messaging tools' },
        },
        {
          label: 'Function runtimes',
          appwrite: { value: '13+', note: 'Node.js, Python, Go, Dart, PHP, and more' },
          competitor: { value: 'TypeScript', note: 'Deno-compatible runtime' },
        },
        {
          label: 'Teams for multi-tenancy',
          appwrite: { value: true, note: 'Memberships and roles built in' },
          competitor: { value: 'partial', note: 'Build it yourself in tables' },
        },
        {
          label: 'Realtime coverage',
          appwrite: { value: 'Every service', note: 'Rows, files, executions, sessions, teams' },
          competitor: { value: 'Database and channels', note: 'Postgres changes, broadcast, presence' },
        },
        { label: 'Cron and event triggers', appwrite: true, competitor: true },
        { label: 'MCP server for AI agents', appwrite: true, competitor: true },
      ],
    },
    {
      title: 'Databases',
      rows: [
        {
          label: 'Database models',
          appwrite: { value: '5', note: 'Tables, documents, vectors, PostgreSQL, MySQL' },
          competitor: { value: '1', note: 'PostgreSQL' },
        },
        {
          label: 'Managed PostgreSQL',
          appwrite: { value: true, note: 'PostgreSQL 19 on Appwrite Cloud' },
          competitor: true,
        },
        {
          label: 'Vector search',
          appwrite: { value: true, note: 'Appwrite VectorsDB + pgvector' },
          competitor: { value: true, note: 'pgvector extension' },
        },
        {
          label: 'Serverless or dedicated databases',
          appwrite: { value: true, note: 'Serverless TablesDB, or dedicated compute for any engine' },
          competitor: { value: false, note: 'One dedicated instance per project' },
        },
        {
          label: 'Databases with SDKs',
          appwrite: { value: 'TablesDB, DocumentsDB, VectorsDB', note: 'Includes joins and aggregations' },
          competitor: 'Postgres with auto-generated APIs',
        },
        {
          label: 'Access control',
          appwrite: { value: 'Table and row permissions', note: 'Simple role rules, plus SQL RLS on Managed PostgreSQL' },
          competitor: { value: 'Row Level Security', note: 'Policies written in SQL' },
        },
        {
          label: 'Point-in-time recovery',
          appwrite: { value: '+20% of compute', note: 'Restore window of 1 to 35 days' },
          competitor: { value: '$100/mo per 7 days', note: 'Requires Small compute or larger' },
        },
        { label: 'Dedicated compute', appwrite: 'From $10/mo', competitor: 'From $10/mo' },
      ],
    },
    {
      title: 'Pricing',
      rows: [
        { label: 'Free plan', appwrite: '75K MAU, 2 projects', competitor: '50K MAU, 2 projects' },
        { label: 'Pro plan', appwrite: 'From $25/mo', competitor: 'From $25/mo' },
        {
          label: 'Monthly active users on Pro',
          appwrite: '200K, then $3 per 1,000',
          competitor: '100K, then $3.25 per 1,000',
        },
        { label: 'Bandwidth on Pro', appwrite: '2TB', competitor: '250GB' },
        { label: 'Storage on Pro', appwrite: '150GB', competitor: '100GB' },
        { label: 'Spend control', appwrite: 'Budget cap', competitor: 'Spend cap' },
      ],
    },
    {
      title: 'Open source and self-hosting',
      rows: [
        {
          label: 'Open source',
          appwrite: { value: true, note: 'BSD 3-Clause license' },
          competitor: true,
        },
        {
          label: 'Self-hosting',
          appwrite: { value: 'One Docker install', note: 'Same APIs, SDKs, and Console as Cloud' },
          competitor: { value: 'Docker Compose', note: 'Community supported' },
        },
        {
          label: 'Many projects in one self-hosted install',
          appwrite: true,
          competitor: { value: false, note: 'One project per instance' },
        },
      ],
    },
  ],
  fairPlay: {
    title: 'When Supabase might still fit',
    description:
      'Supabase is a solid Postgres platform with a great team behind it. It may suit you if these describe your project.',
    points: [
      'You want a Postgres-only backend and prefer to wire up hosting, messaging, and extra runtimes yourself.',
      'You rely on PostgREST for an auto-generated REST API over Postgres.',
      {
        text: 'You offer SAML single sign-on to your own end users.',
        aside: 'SAML SSO for your end users is coming soon to Appwrite.',
      },
      'Your AI app builder has a one-click Supabase integration your workflow depends on.',
    ],
  },
  related: [
    {
      kind: 'blog',
      title: 'Appwrite vs Supabase for AI app builders',
      description: 'Permissions an agent can read, runtimes beyond Deno, and hosting in one place.',
      href: '/blog/post/appwrite-vs-supabase-ai-apps',
    },
    {
      kind: 'blog',
      title: 'Appwrite vs Supabase: a comparison of Backend-as-a-Service platforms',
      description: 'A product-by-product walkthrough of both platforms.',
      href: '/blog/post/appwrite-compared-to-supabase',
    },
    {
      kind: 'docs',
      title: 'Migrate from Supabase',
      description: 'Import users, databases, and files from a Supabase project.',
      href: '/docs/advanced/migrations/supabase',
    },
    {
      kind: 'product',
      title: 'Managed PostgreSQL',
      description: 'Raw Postgres with pooling, replicas, PITR, and branches.',
      href: '/products/postgres',
    },
    {
      kind: 'product',
      title: 'Appwrite Sites',
      description: 'Deploy static and SSR apps next to your backend.',
      href: '/products/sites',
    },
    {
      kind: 'product',
      title: 'Appwrite Messaging',
      description: 'Email, SMS, and push from one API.',
      href: '/products/messaging',
    },
  ],
  faq: [
    {
      question: 'Is Appwrite better than Supabase?',
      answer:
        'For teams that want their whole stack in one place, yes. Appwrite includes everything Supabase covers, auth, databases, managed PostgreSQL, storage, functions, and realtime, plus web hosting, messaging, domains, and a project firewall. Permissions are readable role strings instead of SQL policies, and functions run in 13+ languages instead of TypeScript on Deno only.',
    },
    {
      question: 'What is the best open-source alternative to Supabase?',
      answer:
        'Appwrite is the best open-source alternative to Supabase. It self-hosts with a single Docker command, runs the same APIs, SDKs, and Console as Appwrite Cloud, and includes more products out of the box, from web hosting to messaging. Independent benchmarks show that self-hosted Appwrite has significantly superior performance over Supabase and similar platforms.',
      links: [
        { label: 'Self-hosting', href: '/docs/advanced/self-hosting' },
        {
          label: 'Cloud vs self-hosted performance',
          href: '/blog/post/appwrite-compared-to-supabase',
        },
      ],
    },
    {
      question: 'Does Supabase support more than one database model?',
      answer:
        'No. Supabase is built on PostgreSQL, with one dedicated instance per project. Appwrite gives you five database models in one project: TablesDB on serverless or dedicated compute, plus DocumentsDB, VectorsDB, PostgreSQL, and MySQL on dedicated compute.',
      links: [{ label: 'Appwrite Databases', href: '/products/databases' }],
    },
    {
      question: 'Is Appwrite a good Supabase alternative?',
      answer:
        'Yes, if you want more of your stack in one place. Both platforms are open source and start at $25/mo on Pro. Appwrite adds web hosting with Sites, email, SMS, and push with Messaging, project firewall rules, and functions in 13+ runtimes, so your frontend and backend deploy from one Console.',
    },
    {
      question: 'Does Appwrite support PostgreSQL?',
      answer:
        'Yes. Appwrite runs managed PostgreSQL 19 (or 18 or 17) on dedicated compute with connection pooling, up to five HA replicas, point-in-time recovery, and up to 50 extensions including pgvector and PostGIS. Connect with psql or any driver. If you prefer SDKs with built-in permissions, use TablesDB, DocumentsDB, or VectorsDB.',
      links: [
        { label: 'Managed PostgreSQL', href: '/products/postgres' },
        { label: 'PostgreSQL docs', href: '/docs/products/databases/postgresql' },
      ],
    },
    {
      question: 'How do Appwrite permissions compare to Row Level Security?',
      answer:
        'Appwrite TablesDB, DocumentsDB, and VectorsDB attach permissions directly to tables and rows using simple role rules tied to your Appwrite Auth users and teams. They are enforced automatically across the API, Realtime, and every SDK, and are much easier to read and audit than SQL policies. If you use Managed PostgreSQL on Appwrite Cloud, you can still set up standard Postgres Row Level Security in SQL or the Console, managed through your own database roles.',
      links: [
        { label: 'Permissions', href: '/docs/products/databases/permissions' },
        { label: 'Managed PostgreSQL', href: '/products/postgres' },
      ],
    },
    {
      question: 'Can I migrate from Supabase to Appwrite?',
      answer:
        'Yes. The Migrations tool in the Console imports users, databases, and files from a Supabase project, and usage during the migration does not count toward your Appwrite Cloud bill. Edge Functions are moved by hand to any Appwrite runtime.',
      links: [{ label: 'Migrate from Supabase', href: '/docs/advanced/migrations/supabase' }],
    },
    {
      question: 'Can I self-host Appwrite?',
      answer:
        'Yes. Appwrite runs anywhere Docker runs with a single install command, and the self-hosted version uses the same APIs, SDKs, and Console as Appwrite Cloud. Moving between them only changes the endpoint.',
      links: [{ label: 'Self-hosting', href: '/docs/advanced/self-hosting' }],
    },
    {
      question: 'Which one costs less?',
      answer:
        'Both Pro plans start at $25/mo, and dedicated database compute starts at $10/mo on both. Appwrite Pro includes twice the monthly active users (200K vs 100K), eight times the bandwidth (2TB vs 250GB), and unlimited Sites, so you can drop a separate frontend host.',
      links: [{ label: 'Pricing', href: '/pricing' }],
    },
  ],
  sources: [
    { label: 'Supabase pricing', href: 'https://supabase.com/pricing' },
    { label: 'Supabase Edge Functions', href: 'https://supabase.com/docs/guides/functions' },
    { label: 'Supabase self-hosting', href: 'https://supabase.com/docs/guides/self-hosting' },
  ],
}
