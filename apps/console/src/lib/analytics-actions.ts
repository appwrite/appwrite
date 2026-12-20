import type { SalesSource } from '@/lib/sales/contact-sales'

/**
 * Curated analytics actions for low-cardinality, specific Plausible event names.
 *
 * Prefer tagging important controls with `analyticsAttrs('…')` instead of deriving
 * names from visible text (resource names, IDs, etc. must never become event names).
 *
 * Add new entries here when instrumenting a control. Keys are stable IDs; values are
 * the exact Plausible event names.
 */
export const ANALYTICS_ACTIONS = {
  // Shell / switchers
  'project-switcher': 'Project Switcher Clicked',
  'organization-switcher': 'Organization Switcher Clicked',
  'command-center': 'Command Center Opened',
  'user-menu': 'User Menu Clicked',
  'theme-toggle': 'Theme Toggle Clicked',
  'sidebar-collapse': 'Sidebar Collapse Clicked',
  'database-admin-nav-collapse': 'Database Admin Nav Collapse Clicked',
  'connect-project': 'Connect Project Clicked',
  'copy-connect-sdk-prompt': 'Connect SDK Prompt Copied',
  'copy-connect-ai-prompt': 'Connect AI Prompt Copied',
  'connect-tab-mcp': 'Connect MCP Tab Clicked',
  'connect-tab-app': 'Connect SDK Tab Clicked',
  'connect-tab-cli': 'Connect CLI Tab Clicked',
  'connect-tab-skills': 'Connect Skills Tab Clicked',
  'connect-tab-terraform': 'Connect Terraform Tab Clicked',
  'connect-tab-s3': 'Connect S3 Tab Clicked',
  'connect-tab-ai': 'Connect AI Tab Clicked',
  'copy-connect-agent-mcp-prompt': 'Connect Agent MCP Prompt Copied',
  'agents-select-agent': 'Agents Agent Selected',
  'agents-install-link': 'Agents Install Link Clicked',
  'agents-copy-setup': 'Agents Setup Copied',
  'agents-copy-try-prompt': 'Agents Try Prompt Copied',
  'header-create-menu': 'Header Create Menu Clicked',
  'support-open': 'Support Opened',
  'notifications-open': 'Notifications Opened',
  'notifications-beep-app-store': 'Notifications Beep App Store Clicked',
  'notifications-beep-google-play': 'Notifications Beep Google Play Clicked',
  'notifications-beep-dismiss': 'Notifications Beep Promotion Dismissed',
  'monitors-beep-app-store': 'Monitors Beep App Store Clicked',
  'monitors-beep-google-play': 'Monitors Beep Google Play Clicked',
  'monitors-beep-dismiss': 'Monitors Beep Promotion Dismissed',
  'create-monitor-beep-app-store': 'Create Monitor Beep App Store Clicked',
  'create-monitor-beep-google-play': 'Create Monitor Beep Google Play Clicked',
  'create-monitor-beep-dismiss': 'Create Monitor Beep Promotion Dismissed',
  'beep-header-promo-phone': 'Beep Header Promo Phone Clicked',
  'beep-header-promo-dismiss': 'Beep Header Promo Dismissed',
  'beep-header-promo-app-store': 'Beep Header Promo App Store Clicked',
  'beep-header-promo-google-play': 'Beep Header Promo Google Play Clicked',
  'beep-header-promo-learn-more': 'Beep Header Promo Learn More Clicked',
  'ai-agent-open': 'AI Agent Opened',
  'auth-sign-in': 'Sign In Clicked',
  'auth-sign-up': 'Sign Up Clicked',
  'zero-claim': 'Zero Claim Clicked',
  'account-menu-account': 'Account Menu Account Clicked',
  'account-menu-feedback': 'Account Menu Feedback Clicked',
  'header-console': 'Header Console Clicked',
  'header-home': 'Header Home Clicked',
  'header-docs': 'Header Docs Clicked',
  'create-affiliate-link': 'Create Affiliate Link Clicked',
  'copy-affiliate-link': 'Copy Affiliate Link Clicked',
  'impersonation-share': 'Impersonation Share Clicked',
  'delete-affiliate-link': 'Delete Affiliate Link Clicked',
  'claim-affiliate-reward': 'Claim Affiliate Reward Clicked',

  // Agent (chat page + console right pane)
  'create-agent': 'Create Agent Clicked',
  'create-agent-automation': 'Create Agent Automation Clicked',
  'create-agent-model': 'Create Agent Model Clicked',
  'create-agent-memory': 'Create Agent Memory Clicked',
  'agent-send': 'Agent Send Clicked',
  'agent-stop': 'Agent Stop Clicked',
  'agent-suggestion': 'Agent Suggestion Clicked',
  'agent-attach': 'Agent Attach Clicked',
  'agent-voice': 'Agent Voice Clicked',
  'agent-settings': 'Agent Settings Clicked',
  'agent-open-new-tab': 'Agent Open In New Tab Clicked',
  'agent-close': 'Agent Close Clicked',
  'agent-sidebar-close': 'Agent Sidebar Close Clicked',
  'agent-sidebar-open': 'Agent Sidebar Open Clicked',
  'agent-back': 'Agent Back Clicked',
  'agent-tab-agents': 'Agent Agents Tab Clicked',
  'agent-tab-automations': 'Agent Automations Tab Clicked',
  'agent-model-picker': 'Agent Model Picker Clicked',
  'agent-project-picker': 'Agent Project Picker Clicked',
  'agent-manage-models': 'Agent Manage Models Clicked',
  'agent-mcp-connect': 'Agent MCP Connect Clicked',
  'agent-mcp-disconnect': 'Agent MCP Disconnect Clicked',
  'agent-copy-message': 'Agent Copy Message Clicked',
  'agent-speak-message': 'Agent Speak Message Clicked',
  'agent-thumbs-up': 'Agent Thumbs Up Clicked',
  'agent-thumbs-down': 'Agent Thumbs Down Clicked',
  'agent-retry': 'Agent Retry Clicked',
  'agent-edit-resend': 'Agent Edit Resend Clicked',

  // Marketing page CTAs
  'marketing-get-started': 'Marketing Get Started Clicked',
  'marketing-view-pricing': 'Marketing View Pricing Clicked',
  'home-start-project': 'Home Start Project Clicked',
  'home-view-docs': 'Home View Docs Clicked',
  'home-agent-zero': 'Home Agent Zero Clicked',
  'home-agent-zero-copy': 'Home Agent Zero Copy Clicked',
  'home-mcp-connect': 'Home MCP Connect Clicked',
  'home-console-open': 'Home Console Open Clicked',
  'home-factory-station': 'Home Factory Station Clicked',
  'home-start-building': 'Home Start Building Clicked',
  'home-view-pricing': 'Home View Pricing Clicked',
  'home-join-init': 'Home Join Init Clicked',
  'home-pricing-start-free': 'Home Pricing Start Free Clicked',
  'home-pricing-start-start': 'Home Pricing Start Start Clicked',
  'home-pricing-start-pro': 'Home Pricing Start Pro Clicked',
  'home-pricing-contact-enterprise': 'Home Pricing Contact Enterprise Clicked',
  'product-start-building': 'Product Start Building Clicked',
  'product-view-docs': 'Product View Docs Clicked',
  'product-view-pricing': 'Product View Pricing Clicked',
  'product-app-store': 'Product App Store Clicked',
  'product-google-play': 'Product Google Play Clicked',
  'alternative-start-building': 'Alternative Start Building Clicked',
  'alternative-view-pricing': 'Alternative View Pricing Clicked',
  'alternative-migrate': 'Alternative Migrate Clicked',
  'alternative-compare-other': 'Alternative Compare Other Clicked',
  'secret-start-building': 'Secret Campaign Start Building Clicked',
  'secret-sticky-start-building':
    'Secret Campaign Sticky Start Building Clicked',
  'secret-read-docs': 'Secret Campaign Read Docs Clicked',
  'secret-open-files': 'Secret Campaign Open Files Clicked',
  'secret-source': 'Secret Campaign Source Clicked',
  'secret-full-comparison': 'Secret Campaign Full Comparison Clicked',
  'secret-view-pricing': 'Secret Campaign View Pricing Clicked',
  'secret-migrate': 'Secret Campaign Migrate Clicked',
  'enterprise-contact-sales': 'Enterprise Contact Sales Clicked',
  'enterprise-compare-plans': 'Enterprise Compare Plans Clicked',
  'enterprise-form-submit': 'Enterprise Form Submit Clicked',
  'education-sign-up': 'Education Sign Up Clicked',
  'education-connect-github': 'Education Connect GitHub Clicked',
  'startups-get-started': 'Startups Get Started Clicked',
  'startups-view-pricing': 'Startups View Pricing Clicked',
  'agencies-get-started': 'Agencies Get Started Clicked',
  'agencies-contact-sales': 'Agencies Contact Sales Clicked',
  'innovation-get-started': 'Innovation Teams Get Started Clicked',
  'innovation-contact-sales': 'Innovation Teams Contact Sales Clicked',
  'partners-form-submit': 'Partners Form Submit Clicked',
  'feedback-github-issue': 'Feedback GitHub Issue Clicked',
  'feedback-customer-story-submit': 'Feedback Customer Story Submit Clicked',
  'partners-become': 'Become Partner Clicked',
  'affiliates-join': 'Affiliates Join Clicked',
  'init-claim-ticket': 'Init Claim Ticket Clicked',
  'mcp-connect': 'MCP Connect Clicked',
  'skills-install': 'Skills Install Clicked',
  'for-agents-install-skills': 'For Agents Install Skills Clicked',
  'for-agents-connect-mcp': 'For Agents Connect MCP Clicked',
  'for-agents-view-docs': 'For Agents View Docs Clicked',
  'for-agents-zero-docs': 'For Agents Zero Docs Clicked',
  'for-agents-zero-page': 'For Agents Zero Page Clicked',
  'zero-copy-command': 'Zero Copy Command Clicked',
  'zero-copy-entry': 'Zero Copy Entry Clicked',
  'zero-copy-prompt': 'Zero Copy Prompt Clicked',
  'zero-open-agent': 'Zero Open Agent Clicked',
  'zero-sign-up': 'Zero Sign Up Clicked',

  // Pricing page CTAs
  'pricing-start-free': 'Pricing Start Free Clicked',
  'pricing-start-start': 'Pricing Start Start Clicked',
  'pricing-start-pro': 'Pricing Start Pro Clicked',
  'pricing-contact-enterprise': 'Pricing Contact Enterprise Clicked',
  'pricing-promo-start-free': 'Pricing Promo Start Free Clicked',
  'pricing-promo-start-start': 'Pricing Promo Start Start Clicked',
  'pricing-promo-start-pro': 'Pricing Promo Start Pro Clicked',
  'pricing-promo-contact-enterprise':
    'Pricing Promo Contact Enterprise Clicked',
  'pricing-compare-start-free': 'Pricing Compare Start Free Clicked',
  'pricing-compare-start-start': 'Pricing Compare Start Start Clicked',
  'pricing-compare-start-pro': 'Pricing Compare Start Pro Clicked',
  'pricing-compare-contact-enterprise':
    'Pricing Compare Contact Enterprise Clicked',
  'pricing-ask-chatgpt': 'Pricing Ask ChatGPT Clicked',
  'pricing-ask-claude': 'Pricing Ask Claude Clicked',
  'pricing-copy-markdown': 'Pricing Copy Markdown Clicked',

  // Docs CTAs
  'docs-get-started': 'Docs Get Started Clicked',
  'docs-api-references': 'Docs API References Clicked',
  'docs-mcp-cta': 'Docs MCP CTA Clicked',
  'docs-all-quick-starts': 'Docs All Quick Starts Clicked',

  // Upgrade buttons: one action per button that opens the plan upgrade wizard.
  // Every name ends in "Upgrade Clicked" so reports can match the whole set.
  // Each id is used in exactly one file (tests/unit/upgrade-analytics.test.ts).
  'header-upgrade': 'Header Upgrade Clicked',
  'account-menu-upgrade': 'Account Menu Upgrade Clicked',
  'support-upgrade': 'Support Panel Upgrade Clicked',
  'plan-limit-banner-upgrade': 'Plan Limit Banner Upgrade Clicked',
  'paused-project-upgrade': 'Paused Project Upgrade Clicked',
  'usage-limit-project-upgrade': 'Usage Limit Project Upgrade Clicked',
  'education-graduation-upgrade': 'Education Graduation Upgrade Clicked',
  'education-join-upgrade': 'Education Join Upgrade Clicked',
  'billing-upgrade': 'Billing Upgrade Clicked',
  'billing-resource-upgrade': 'Billing Resource Upgrade Clicked',
  'baa-upgrade': 'BAA Upgrade Clicked',
  'compliance-upgrade': 'Compliance Upgrade Clicked',
  'compliance-enable-baa': 'Compliance Enable BAA Clicked',
  'compliance-manage-baa': 'Compliance Manage BAA Clicked',
  'compliance-enable-sso': 'Compliance Enable SSO Clicked',
  'compliance-manage-sso': 'Compliance Manage SSO Clicked',
  'compliance-download-dpa': 'Compliance Download DPA Clicked',
  'member-limit-upgrade': 'Member Limit Upgrade Clicked',
  'member-limit-reached-link-upgrade': 'Member Limit Reached Link Upgrade Clicked',
  'member-limit-approaching-link-upgrade':
    'Member Limit Approaching Link Upgrade Clicked',
  'project-limit-upgrade': 'Project Limit Upgrade Clicked',
  'project-limit-link-upgrade': 'Project Limit Link Upgrade Clicked',
  'projects-usage-upgrade': 'Projects Usage Upgrade Clicked',
  'projects-usage-details': 'Projects Usage Details Clicked',
  'invite-members-upgrade': 'Invite Members Upgrade Clicked',
  'buy-domain-upgrade': 'Buy Domain Upgrade Clicked',
  'domain-checkout-upgrade': 'Domain Checkout Upgrade Clicked',
  'transfer-domain-upgrade': 'Transfer Domain Upgrade Clicked',
  'resource-limit-upgrade': 'Resource Limit Upgrade Clicked',
  'resource-limit-reached-link-upgrade':
    'Resource Limit Reached Link Upgrade Clicked',
  'resource-limit-approaching-link-upgrade':
    'Resource Limit Approaching Link Upgrade Clicked',
  'chart-error-upgrade': 'Chart Error Upgrade Clicked',
  'activity-retention-upgrade': 'Activity Retention Upgrade Clicked',
  'log-retention-upgrade': 'Log Retention Upgrade Clicked',
  'premium-geo-settings-upgrade': 'Premium Geo Settings Upgrade Clicked',
  'premium-geo-usage-upgrade': 'Premium Geo Usage Upgrade Clicked',
  'firewall-premium-geo-upgrade': 'Firewall Premium Geo Upgrade Clicked',
  'mock-numbers-upgrade': 'Mock Numbers Upgrade Clicked',
  'smtp-upgrade': 'SMTP Upgrade Clicked',
  'backups-upgrade': 'Backups Upgrade Clicked',
  'ai-upgrade': 'AI Upgrade Clicked',
  'bucket-file-size-upgrade': 'Bucket File Size Upgrade Clicked',
  'bucket-file-size-error-upgrade': 'Bucket File Size Error Upgrade Clicked',
  'databases-empty-upgrade': 'Databases Empty State Upgrade Clicked',
  'database-sidebar-upgrade': 'Database Sidebar Upgrade Clicked',
  'create-database-backups-upgrade': 'Create Database Backups Upgrade Clicked',
  'database-backup-policies-upgrade': 'Database Backup Policies Upgrade Clicked',
  'database-wizard-type-upgrade': 'Database Wizard Type Upgrade Clicked',
  'database-wizard-spec-upgrade': 'Database Wizard Spec Upgrade Clicked',
  'database-wizard-spec-note-upgrade':
    'Database Wizard Spec Note Upgrade Clicked',
  'database-spec-dedicated-upgrade': 'Database Spec Dedicated Upgrade Clicked',
  'database-spec-type-upgrade': 'Database Spec Type Upgrade Clicked',
  'database-spec-note-upgrade': 'Database Spec Note Upgrade Clicked',
  'postgres-spec-upgrade': 'Postgres Spec Upgrade Clicked',
  'postgres-spec-note-upgrade': 'Postgres Spec Note Upgrade Clicked',
  'mysql-spec-upgrade': 'MySQL Spec Upgrade Clicked',
  'mysql-spec-note-upgrade': 'MySQL Spec Note Upgrade Clicked',
  'mongo-spec-note-upgrade': 'MongoDB Spec Note Upgrade Clicked',
  'site-build-spec-upgrade': 'Site Build Spec Upgrade Clicked',
  'site-runtime-spec-upgrade': 'Site Runtime Spec Upgrade Clicked',
  'function-build-spec-upgrade': 'Function Build Spec Upgrade Clicked',
  'function-deployment-spec-upgrade': 'Function Deployment Spec Upgrade Clicked',
  'function-create-manual-spec-upgrade':
    'Function Create Manual Spec Upgrade Clicked',
  'function-create-repository-spec-upgrade':
    'Function Create Repository Spec Upgrade Clicked',
  'function-create-template-spec-upgrade':
    'Function Create Template Spec Upgrade Clicked',
  'function-create-url-spec-upgrade': 'Function Create URL Spec Upgrade Clicked',
  'function-cron-upgrade': 'Function Cron Upgrade Clicked',
  'function-cron-locked-upgrade': 'Function Cron Locked Upgrade Clicked',
  'function-interval-upgrade': 'Function Interval Upgrade Clicked',
  'function-interval-below-minimum-upgrade':
    'Function Interval Below Minimum Upgrade Clicked',
  'function-runtime-spec-upgrade': 'Function Runtime Spec Upgrade Clicked',
  'sandbox-spec-upgrade': 'Sandbox Spec Upgrade Clicked',
  'credits-expiry-banner-upgrade': 'Credits Expiry Banner Upgrade Clicked',
  'sso-addon-upgrade': 'SSO Addon Upgrade Clicked',
  'sso-addon-toast-upgrade': 'SSO Addon Toast Upgrade Clicked',
  'environments-upgrade': 'Environments Upgrade Clicked',
  'environment-wizard-upgrade': 'Environment Wizard Upgrade Clicked',
  'monitor-allowance-upgrade': 'Monitor Allowance Upgrade Clicked',
  'monitor-limit-toast-upgrade': 'Monitor Limit Toast Upgrade Clicked',
  'reviews-credits-upgrade': 'Reviews Credits Upgrade Clicked',
  'auth-policies-upgrade': 'Auth Policies Upgrade Clicked',
  'apex-domain-limit-upgrade': 'Apex Domain Limit Upgrade Clicked',
  'site-analytics-upgrade': 'Site Analytics Upgrade Clicked',
  'site-create-analytics-upgrade': 'Site Create Analytics Upgrade Clicked',
  'analytics-property-limit-upgrade':
    'Analytics Property Limit Upgrade Clicked',
  'invite-members-dialog-upgrade': 'Invite Members Dialog Upgrade Clicked',

  // Upgrade / change-plan wizard
  'billing-change-plan': 'Billing Change Plan Clicked',
  'delete-downgrade-instead': 'Delete Downgrade Instead Clicked',
  'upgrade-select-free': 'Upgrade Select Free Clicked',
  'upgrade-select-start': 'Upgrade Select Start Clicked',
  'upgrade-select-pro': 'Upgrade Select Pro Clicked',
  'upgrade-select-scale': 'Upgrade Select Scale Clicked',
  'upgrade-select-enterprise': 'Upgrade Select Enterprise Clicked',
  'upgrade-contact-sales': 'Upgrade Contact Sales Clicked',
  'upgrade-enterprise-learn-more': 'Upgrade Enterprise Learn More Clicked',
  'upgrade-view-pricing': 'Upgrade View Pricing Clicked',
  'upgrade-cancel': 'Upgrade Cancel Clicked',
  'upgrade-done-organization': 'Upgrade Done Organization Clicked',
  'upgrade-done-billing': 'Upgrade Done Billing Clicked',
  'upgrade-submit': 'Upgrade Submit Clicked',
  'upgrade-create-org': 'Upgrade Create Org Clicked',
  'upgrade-add-payment': 'Upgrade Add Payment Clicked',
  'upgrade-apply-coupon': 'Upgrade Apply Coupon Clicked',
  'upgrade-apply-coupon-confirm': 'Upgrade Apply Coupon Confirm Clicked',
  'upgrade-free-conflict-choice': 'Upgrade Free Conflict Choice Selected',

  // Upgrade page lifecycle: sent from code, not clicks
  // (src/hooks/use-upgrade-page-analytics.ts). Every `upgrade-*` id is an
  // event on the upgrade page, so one report query can group them all.
  'upgrade-page-viewed': 'Upgrade Page Viewed',
  'upgrade-page-plan-selected': 'Upgrade Page Plan Selected',
  'upgrade-page-payment-added': 'Upgrade Page Payment Method Added',
  'upgrade-page-payment-failed': 'Upgrade Page Payment Method Failed',
  'upgrade-page-coupon-applied': 'Upgrade Page Coupon Applied',
  'upgrade-page-estimate-failed': 'Upgrade Page Estimate Failed',
  'upgrade-page-submitted': 'Upgrade Page Submitted',
  'upgrade-page-authentication': 'Upgrade Page Payment Authentication',
  'upgrade-page-completed': 'Upgrade Page Completed',
  'upgrade-page-failed': 'Upgrade Page Failed',
  'upgrade-page-left': 'Upgrade Page Left',

  // In-console sales links (see `SALES_SOURCES`)
  'billing-contact-sales': 'Billing Contact Sales Clicked',
  'settings-contact-sales': 'Settings Contact Sales Clicked',
  'members-contact-sales': 'Members Contact Sales Clicked',
  'backups-contact-sales': 'Backups Contact Sales Clicked',
  'activity-contact-sales': 'Activity Contact Sales Clicked',
  'videos-contact-sales': 'Videos Contact Sales Clicked',
  'videos-gpu-dismiss': 'Videos GPU Upsell Dismissed',
  'specs-contact-sales': 'Specifications Contact Sales Clicked',
  'replicas-contact-sales': 'Replicas Contact Sales Clicked',
  'compliance-contact-sales': 'Compliance Contact Sales Clicked',
  'preview-domains-contact-sales': 'Preview Domains Contact Sales Clicked',
  'support-contact-sales': 'Support Contact Sales Clicked',
  'support-ticket-contact-sales': 'Support Ticket Contact Sales Clicked',

  // Console project sidebar
  'nav-sidebar-overview': 'Sidebar Overview Clicked',
  'nav-sidebar-apps': 'Sidebar Apps Clicked',
  'nav-sidebar-agents': 'Sidebar Agents Clicked',
  'nav-sidebar-api-keys': 'Sidebar API Keys Clicked',
  'nav-sidebar-playground': 'Sidebar Playground Clicked',
  'nav-sidebar-auth': 'Sidebar Auth Clicked',
  'nav-sidebar-databases': 'Sidebar Databases Clicked',
  'nav-sidebar-storage': 'Sidebar Storage Clicked',
  'nav-sidebar-functions': 'Sidebar Functions Clicked',
  'nav-sidebar-sandboxes': 'Sidebar Sandboxes Clicked',
  'nav-sidebar-messaging': 'Sidebar Messaging Clicked',
  'nav-sidebar-videos': 'Sidebar Videos Clicked',
  'nav-sidebar-ai': 'Sidebar AI Clicked',
  'nav-sidebar-sites': 'Sidebar Sites Clicked',
  'nav-sidebar-distribution': 'Sidebar Distribution Clicked',
  'nav-sidebar-activity': 'Sidebar Activity Clicked',
  'nav-sidebar-logs': 'Sidebar Logs Clicked',
  'nav-sidebar-usage': 'Sidebar Usage Clicked',
  'nav-sidebar-monitors': 'Sidebar Monitors Clicked',
  'nav-sidebar-analytics': 'Sidebar Analytics Clicked',
  'nav-sidebar-errors': 'Sidebar Errors Clicked',
  'nav-sidebar-firewall': 'Sidebar Firewall Clicked',
  'nav-sidebar-reviews': 'Sidebar Reviews Clicked',
  'nav-sidebar-advisor': 'Sidebar Advisor Clicked',
  'nav-sidebar-settings': 'Sidebar Settings Clicked',

  // Organization tabs
  'nav-org-projects': 'Org Projects Tab Clicked',
  'nav-org-members': 'Org Members Tab Clicked',
  'nav-org-domains': 'Org Domains Tab Clicked',
  'nav-org-billing': 'Org Billing Tab Clicked',
  'nav-org-usage': 'Org Usage Tab Clicked',
  'nav-org-settings': 'Org Settings Tab Clicked',
  'nav-org-apps': 'Org Apps Tab Clicked',
  'nav-org-marketplace': 'Org Marketplace Tab Clicked',

  // Marketing / public nav
  'marketing-nav-products': 'Marketing Products Nav Clicked',
  'marketing-nav-docs': 'Marketing Docs Nav Clicked',
  'marketing-nav-pricing': 'Marketing Pricing Nav Clicked',
  'marketing-nav-solutions': 'Marketing Solutions Nav Clicked',
  'marketing-nav-startups': 'Marketing Startups Nav Clicked',
  'marketing-nav-agencies': 'Marketing Agencies Nav Clicked',
  'marketing-nav-innovation-teams': 'Marketing Innovation Teams Nav Clicked',
  'marketing-nav-enterprise': 'Marketing Enterprise Nav Clicked',
  'marketing-nav-customers': 'Marketing Customers Nav Clicked',
  'marketing-nav-blog': 'Marketing Blog Nav Clicked',
  'marketing-nav-changelog': 'Marketing Changelog Nav Clicked',
  'marketing-nav-github': 'Marketing GitHub Nav Clicked',
  'marketing-nav-github-hover': 'Marketing GitHub Nav Hovered',
  'marketing-nav-github-star': 'Marketing GitHub Star Clicked',
  'marketing-product-auth': 'Marketing Product Auth Clicked',
  'marketing-product-databases': 'Marketing Product Databases Clicked',
  'marketing-product-postgres': 'Marketing Product Postgres Clicked',
  'marketing-product-storage': 'Marketing Product Storage Clicked',
  'marketing-product-functions': 'Marketing Product Functions Clicked',
  'marketing-product-messaging': 'Marketing Product Messaging Clicked',
  'marketing-product-videos': 'Marketing Product Videos Clicked',
  'marketing-product-realtime': 'Marketing Product Realtime Clicked',
  'marketing-product-sites': 'Marketing Product Sites Clicked',
  'marketing-product-domains': 'Marketing Product Domains Clicked',
  'marketing-product-analytics': 'Marketing Product Analytics Clicked',
  'marketing-product-monitors': 'Marketing Product Monitors Clicked',
  'marketing-product-beep': 'Marketing Product Beep Clicked',
  'marketing-product-firewall': 'Marketing Product Firewall Clicked',
  'marketing-product-reviews': 'Marketing Product Reviews Clicked',
  'marketing-product-advisor': 'Marketing Product Advisor Clicked',
  'marketing-product-agent': 'Marketing Product Agent Clicked',
  'marketing-product-zero': 'Marketing Product Zero Clicked',

  // Docs nav
  'docs-audience-developers': 'Docs Audience Developers Clicked',
  'docs-audience-partners': 'Docs Audience Partners Clicked',
  'docs-sidebar-collapse': 'Docs Sidebar Collapse Clicked',
  'docs-nav-home': 'Docs Home Nav Clicked',
  'docs-nav-quick-start': 'Docs Quick Start Nav Clicked',
  'docs-nav-tutorials': 'Docs Tutorials Nav Clicked',
  'docs-nav-mcp': 'Docs MCP Nav Clicked',
  'docs-nav-sdks': 'Docs SDKs Nav Clicked',
  'docs-nav-products': 'Docs Products Nav Clicked',
  'docs-nav-apis': 'Docs APIs Nav Clicked',
  'docs-nav-tooling': 'Docs Tooling Nav Clicked',
  'docs-nav-advanced': 'Docs Advanced Nav Clicked',
  'docs-nav-partners': 'Docs Partners Nav Clicked',

  // Project settings
  'smtp-quick-setup-resend': 'SMTP One-Click Setup Resend Clicked',
  'smtp-quick-setup-bird': 'SMTP One-Click Setup Bird Clicked',
  'smtp-quick-setup-mailgun': 'SMTP One-Click Setup Mailgun Clicked',

  // Messaging
  'messaging-quick-setup-resend': 'Messaging One-Click Setup Resend Clicked',
  'messaging-quick-setup-bird': 'Messaging One-Click Setup Bird Clicked',
  'messaging-quick-setup-bird-sms':
    'Messaging One-Click Setup Bird SMS Clicked',

  // Resource creation
  'create-project': 'Create Project Clicked',
  // Project-sized card at the end of a small organization's project grid
  'new-project-card-create': 'New Project Card Create Clicked',
  'new-project-card-upgrade': 'New Project Card Upgrade Clicked',
  'project-activation-connect-sdk': 'Project Activation SDK Connect Clicked',
  'project-activation-connect-mcp': 'Project Activation MCP Connect Clicked',
  'project-activation-copy-mcp-prompt': 'Project Activation MCP Prompt Copied',
  'project-activation-snooze': 'Project Activation Snoozed',
  'project-activation-dismiss': 'Project Activation Dismissed',
  'create-organization': 'Create Organization Clicked',
  'create-database': 'Create Database Clicked',
  'postgres-promo-banner-try-now': 'PostgreSQL Promo Banner Try Now Clicked',
  'start-promo-banner-learn-more': 'Start Promo Banner Learn More Clicked',
  'product-hunt-banner-upvote': 'Product Hunt Banner Upvote Clicked',
  'mcp1-launch-banner-try': 'MCP1 Launch Banner Try Clicked',
  'roadmap-feedback-banner-open': 'Roadmap Feedback Banner Clicked',
  'roadmap-feedback-banner-dismiss': 'Roadmap Feedback Banner Dismissed',
  'roadmap-feedback-submit': 'Roadmap Feedback Submit Clicked',
  'terraform-promo-set-up': 'Terraform Promo Set Up Clicked',
  'terraform-promo-docs': 'Terraform Promo Docs Clicked',
  'terraform-promo-dismiss': 'Terraform Promo Dismissed',
  'init-recap-promo-banner-view-recap':
    'Init Recap Promo Banner View Recap Clicked',
  'native-oauth-promo-banner-open-settings':
    'Native OAuth Promo Banner Open Settings Clicked',
  'native-oauth-promo-banner-learn-more':
    'Native OAuth Promo Banner Learn More Clicked',
  'firewall-promo-banner-learn-more':
    'Firewall Promo Banner Learn More Clicked',
  'premium-geo-overview-promo-learn-more':
    'Premium Geo Overview Promo Learn More Clicked',
  'firewall-promo-banner-open-firewall':
    'Firewall Promo Banner Open Firewall Clicked',
  'firewall-promo-banner-skip': 'Firewall Promo Banner Skip Clicked',
  'firewall-promo-banner-sound': 'Firewall Promo Banner Sound Toggled',
  'firewall-spider-promo-block': 'Firewall Spider Promo Block Clicked',
  'firewall-spider-promo-learn-more':
    'Firewall Spider Promo Learn More Clicked',
  'firewall-spider-promo-dismiss': 'Firewall Spider Promo Dismissed',
  'firewall-spider-promo-create-rule':
    'Firewall Spider Promo Create Rule Clicked',
  'firewall-spider-promo-modal-learn-more':
    'Firewall Spider Promo Modal Learn More Clicked',
  'firewall-spider-promo-sound': 'Firewall Spider Promo Sound Toggled',
  'github-star-wizard-star': 'GitHub Star Wizard Star Clicked',
  'github-star-wizard-skip': 'GitHub Star Wizard Skip Clicked',
  'create-table': 'Create Table Clicked',
  'create-row': 'Create Row Clicked',
  'create-bucket': 'Create Bucket Clicked',
  'upload-file': 'Upload File Clicked',
  'create-function': 'Create Function Clicked',
  'create-sandbox': 'Create Sandbox Clicked',
  'functions-always-on-contact-sales':
    'Functions Always On Contact Sales Clicked',
  'create-execution': 'Create Execution Clicked',
  'create-site': 'Create Site Clicked',
  'create-video': 'Create Video Clicked',
  'create-generation': 'Create Generation Clicked',
  'create-ai-provider': 'Create AI Provider Clicked',
  'create-ai-guardrail': 'Create AI Guardrail Clicked',
  'create-deployment': 'Create Deployment Clicked',
  'approve-git-deployment': 'Approve Git Deployment Clicked',
  'create-site-domain': 'Create Site Domain Clicked',
  'create-user': 'Create User Clicked',
  'create-team': 'Create Team Clicked',
  'add-team-member': 'Add Team Member Clicked',
  'create-membership': 'Create Membership Clicked',
  'create-message': 'Create Message Clicked',
  'create-topic': 'Create Topic Clicked',
  'create-provider': 'Create Provider Clicked',
  'add-subscriber': 'Add Subscriber Clicked',
  'create-api-key': 'Create API Key Clicked',
  'create-org-api-key': 'Create Org API Key Clicked',
  'create-email-domain': 'Create Email Domain Clicked',
  'create-sso-provider': 'Create SSO Provider Clicked',
  'require-sso': 'Require SSO Clicked',
  'notify-sso-saml': 'Notify SSO SAML Clicked',
  'notify-ai-router': 'Notify AI Router Clicked',
  'open-team-sso-setup': 'Team SSO Setup Link Clicked',
  'create-webhook': 'Create Webhook Clicked',
  'add-project-domain': 'Add Project Domain Clicked',
  'add-platform': 'Add Platform Clicked',
  'create-monitor': 'Create Monitor Clicked',
  'create-firewall-rule': 'Create Firewall Rule Clicked',
  'add-review-repository': 'Add Review Repository Clicked',
  'firewall-attack-mode': 'Firewall Attack Mode Clicked',
  'buy-domain': 'Buy Domain Clicked',
  'add-org-domain': 'Add Org Domain Clicked',
  'create-dns-record': 'Create DNS Record Clicked',
  'invite-org-member': 'Invite Org Member Clicked',
  'create-backup-policy': 'Create Backup Policy Clicked',
  'restore-pitr': 'Restore PITR Clicked',
  'import-data': 'Import Data Clicked',
  'create-marketplace-app': 'Create Marketplace App Clicked',
  'create-analytics-property': 'Create Analytics Property Clicked',

  // Distribution
  'distribution-create-build': 'Create Distribution Build Clicked',
  'distribution-cancel-build': 'Cancel Distribution Build Clicked',
  'distribution-retry-build': 'Retry Distribution Build Clicked',
  'distribution-upload-artifact': 'Upload Distribution Artifact Clicked',
  'distribution-download-artifact': 'Download Distribution Artifact Clicked',
  'distribution-create-release': 'Create Distribution Release Clicked',
  'distribution-create-submission': 'Create Distribution Submission Clicked',
  'distribution-halt-submission': 'Halt Distribution Submission Clicked',
  'distribution-resume-submission': 'Resume Distribution Submission Clicked',
  'distribution-publish-submission': 'Publish Distribution Submission Clicked',
  'distribution-cancel-submission': 'Cancel Distribution Submission Clicked',
  'distribution-update-rollout': 'Update Distribution Rollout Clicked',
  'distribution-run-checks': 'Run Distribution Checks Clicked',
  'distribution-publish': 'Publish Distribution App Clicked',
} as const

export type AnalyticsActionId = keyof typeof ANALYTICS_ACTIONS

const SIDEBAR_NAV_ACTIONS: Record<string, AnalyticsActionId> = {
  overview: 'nav-sidebar-overview',
  apps: 'nav-sidebar-apps',
  agents: 'nav-sidebar-agents',
  'api-keys': 'nav-sidebar-api-keys',
  playground: 'nav-sidebar-playground',
  auth: 'nav-sidebar-auth',
  databases: 'nav-sidebar-databases',
  storage: 'nav-sidebar-storage',
  functions: 'nav-sidebar-functions',
  sandboxes: 'nav-sidebar-sandboxes',
  messaging: 'nav-sidebar-messaging',
  videos: 'nav-sidebar-videos',
  ai: 'nav-sidebar-ai',
  sites: 'nav-sidebar-sites',
  distribution: 'nav-sidebar-distribution',
  activity: 'nav-sidebar-activity',
  logs: 'nav-sidebar-logs',
  usage: 'nav-sidebar-usage',
  monitors: 'nav-sidebar-monitors',
  analytics: 'nav-sidebar-analytics',
  errors: 'nav-sidebar-errors',
  firewall: 'nav-sidebar-firewall',
  reviews: 'nav-sidebar-reviews',
  advisor: 'nav-sidebar-advisor',
  settings: 'nav-sidebar-settings',
}

const MARKETING_PRODUCT_ACTIONS: Record<string, AnalyticsActionId> = {
  auth: 'marketing-product-auth',
  databases: 'marketing-product-databases',
  postgres: 'marketing-product-postgres',
  storage: 'marketing-product-storage',
  functions: 'marketing-product-functions',
  messaging: 'marketing-product-messaging',
  videos: 'marketing-product-videos',
  realtime: 'marketing-product-realtime',
  sites: 'marketing-product-sites',
  domains: 'marketing-product-domains',
  analytics: 'marketing-product-analytics',
  monitors: 'marketing-product-monitors',
  beep: 'marketing-product-beep',
  firewall: 'marketing-product-firewall',
  reviews: 'marketing-product-reviews',
  advisor: 'marketing-product-advisor',
  agent: 'marketing-product-agent',
  zero: 'marketing-product-zero',
}

const ORG_TAB_ACTIONS: Record<string, AnalyticsActionId> = {
  projects: 'nav-org-projects',
  members: 'nav-org-members',
  domains: 'nav-org-domains',
  billing: 'nav-org-billing',
  usage: 'nav-org-usage',
  settings: 'nav-org-settings',
  apps: 'nav-org-apps',
  marketplace: 'nav-org-marketplace',
}

const PRICING_PLAN_CTA_ACTIONS: Record<string, AnalyticsActionId> = {
  free: 'pricing-start-free',
  start: 'pricing-start-start',
  pro: 'pricing-start-pro',
  enterprise: 'pricing-contact-enterprise',
}

const UPGRADE_PLAN_SELECT_ACTIONS: Record<string, AnalyticsActionId> = {
  free: 'upgrade-select-free',
  'tier-0': 'upgrade-select-free',
  start: 'upgrade-select-start',
  'tier-1-1': 'upgrade-select-start',
  pro: 'upgrade-select-pro',
  'tier-1': 'upgrade-select-pro',
  scale: 'upgrade-select-scale',
  'tier-2': 'upgrade-select-scale',
  enterprise: 'upgrade-select-enterprise',
  'tier-enterprise': 'upgrade-select-enterprise',
}

const CONTACT_SALES_ACTIONS: Record<SalesSource, AnalyticsActionId> = {
  billing: 'billing-contact-sales',
  settings: 'settings-contact-sales',
  members: 'members-contact-sales',
  backups: 'backups-contact-sales',
  activity: 'activity-contact-sales',
  specs: 'specs-contact-sales',
  replicas: 'replicas-contact-sales',
  compliance: 'compliance-contact-sales',
  'preview-domains': 'preview-domains-contact-sales',
  support: 'support-contact-sales',
  'support-ticket': 'support-ticket-contact-sales',
  'plan-picker': 'upgrade-contact-sales',
  videos: 'videos-contact-sales',
}

/** Exact docs global-nav hrefs → curated actions (top-level section entries only). */
const DOCS_NAV_ACTIONS: Record<string, AnalyticsActionId> = {
  '/docs': 'docs-nav-home',
  '/docs/quick-starts': 'docs-nav-quick-start',
  '/docs/tutorials': 'docs-nav-tutorials',
  '/docs/tooling/ai/mcp-servers': 'docs-nav-mcp',
  '/docs/sdks': 'docs-nav-sdks',
  '/docs/partners': 'docs-nav-partners',
  '/docs/partners/quick-start': 'docs-nav-quick-start',
}

export function isAnalyticsActionId(value: string): value is AnalyticsActionId {
  return value in ANALYTICS_ACTIONS
}

export function getAnalyticsActionEventName(
  actionId: string,
): string | undefined {
  if (!isAnalyticsActionId(actionId)) return undefined
  return ANALYTICS_ACTIONS[actionId]
}

export function getSidebarNavAnalyticsAction(
  navItemId: string,
): AnalyticsActionId | undefined {
  return SIDEBAR_NAV_ACTIONS[navItemId]
}

export function getMarketingProductAnalyticsAction(
  productId: string,
): AnalyticsActionId | undefined {
  return MARKETING_PRODUCT_ACTIONS[productId]
}

export function getOrgTabAnalyticsAction(
  tabId: string,
): AnalyticsActionId | undefined {
  return ORG_TAB_ACTIONS[tabId]
}

export function getPricingPlanCtaAnalyticsAction(
  planId: string,
): AnalyticsActionId | undefined {
  return PRICING_PLAN_CTA_ACTIONS[planId]
}

export function getUpgradePlanSelectAnalyticsAction(
  planIdOrName: string,
): AnalyticsActionId | undefined {
  const key = planIdOrName.trim().toLowerCase()
  return (
    UPGRADE_PLAN_SELECT_ACTIONS[key] ??
    UPGRADE_PLAN_SELECT_ACTIONS[key.replace(/\s+/g, '-')]
  )
}

export function getContactSalesAnalyticsAction(
  source: SalesSource,
): AnalyticsActionId {
  return CONTACT_SALES_ACTIONS[source]
}

export function getDocsNavAnalyticsAction(
  href: string,
): AnalyticsActionId | undefined {
  const normalized = href.replace(/\/+$/, '') || '/'
  return DOCS_NAV_ACTIONS[normalized]
}

/** Spread onto interactive elements (or a close ancestor) for automatic tracking. */
export function analyticsAttrs(action: AnalyticsActionId): {
  'data-analytics': AnalyticsActionId
} {
  return { 'data-analytics': action }
}
