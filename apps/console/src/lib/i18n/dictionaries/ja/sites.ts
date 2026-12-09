/**
 * Japanese translations for sites.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaSitesDictionary: Record<string, string> = {
  // Placeholder pages
  'Add Domain': 'ドメインの追加',
  'Add a custom domain to your site': 'サイトにカスタムドメインを追加',
  'Verify Domain': 'ドメインの検証',
  'Search sites...': 'サイトを検索...',
  'Create site': 'サイトの作成',
  "You don't have permission to create sites.":
    'サイトを作成する権限がありません。',
  'Loading sites...': 'サイトを読み込み中...',
  'Last deployed': '最終デプロイ',
  'Unnamed Site': '名前未設定のサイト',
  'No sites yet': 'サイトがまだありません',
  'Preview not available': 'プレビューは利用できません',
  'Delete Sites': 'サイトの削除',
  'Delete log': 'ログを削除',
  'Delete logs': 'ログを削除',
  'Are you sure you want to delete': '次を削除してもよろしいですか',
  'Are you sure you want to delete this log? This action cannot be undone.':
    'このログを削除してもよろしいですか? この操作は元に戻せません。',
  'This action cannot be undone.': 'この操作は元に戻せません。',
  'Site deleted successfully': 'サイトを削除しました',
  'Successfully deleted': '削除しました',
  'Log deleted': 'ログを削除しました',
  'Failed to delete log': 'ログの削除に失敗しました',
  'Failed to delete logs': 'ログの削除に失敗しました',
  'Failed to delete sites': 'サイトの削除に失敗しました',
  // Deployments
  'Loading deployments...': 'デプロイを読み込み中...',
  'Download started': 'ダウンロードを開始しました',
  'Failed to download source code': 'ソースコードのダウンロードに失敗しました',
  'Failed to download build output': 'ビルド出力のダウンロードに失敗しました',
  'Deployment rebuild started': 'デプロイの再ビルドを開始しました',
  'Failed to redeploy': '再デプロイに失敗しました',
  'Settings changes are not live yet': '設定の変更はまだ反映されていません',
  "You've updated site settings, but they won't take effect until you redeploy. The current deployment is still running with the previous settings.":
    'サイトの設定を更新しましたが、再デプロイするまで反映されません。現在のデプロイは、以前の設定のまま実行され続けています。',
  'Deployment activated successfully': 'デプロイを有効化しました',
  'Failed to activate deployment': 'デプロイの有効化に失敗しました',
  'Build cancelled': 'ビルドをキャンセルしました',
  'Failed to cancel build': 'ビルドのキャンセルに失敗しました',
  'Deployment deleted successfully': 'デプロイを削除しました',
  'Failed to delete deployment': 'デプロイの削除に失敗しました',
  'Failed to delete deployments': 'デプロイの削除に失敗しました',
  'Active deployment': 'アクティブなデプロイ',
  'Cancel build': 'ビルドのキャンセル',
  'Deployment screenshot': 'デプロイのスクリーンショット',
  'Light screenshot': 'ライトモードのスクリーンショット',
  'Dark screenshot': 'ダークモードのスクリーンショット',
  'Build duration': 'ビルド時間',
  'Total size': '合計サイズ',
  'Global CDN': 'グローバル CDN',
  'Content Delivery Network': 'コンテンツ配信ネットワーク（CDN）',
  'Learn more →': '詳細を見る →',
  'DDoS protection': 'DDoS 保護',
  'DDoS Mitigation': 'DDoS 緩和',
  'View all domains': 'すべてのドメインを表示',
  'Add domain': 'ドメインの追加',
  'View all': 'すべて表示',
  'Source code': 'ソースコード',
  'Build output': 'ビルド出力',
  'Build logs': 'ビルドログ',
  'There is no active deployment': 'アクティブなデプロイがありません',
  'Deployment ID': 'デプロイ ID',
  'Total Size': '合計サイズ',
  'Build must be ready before activating':
    '有効化する前にビルドが完了している必要があります',
  'No deployments yet': 'デプロイがまだありません',
  'Delete Deployments': 'デプロイの削除',
  'Delete deployment': 'デプロイの削除',
  'Keep building': 'ビルドを続行',
  'Redeploy deployment': 'デプロイの再実行',
  'Activate deployment': 'デプロイの有効化',
  // Logs pages
  'No logs yet': 'ログがまだありません',
  'No executions yet': '実行がまだありません',
  // Domains pages
  'No domains yet': 'ドメインがまだありません',
  'Redirect to': 'リダイレクト先',
  'Deployed from': 'デプロイ元',
  'View logs': 'ログを表示',
  'Update domain': 'ドメインを更新',
  'Its DNS records and certificate stay the same.':
    'DNS レコードと証明書は変更されません。',
  'Domain has been updated': 'ドメインを更新しました',
  'Failed to update domain': 'ドメインの更新に失敗しました',
  'A domain cannot switch between serving a deployment and redirecting. Delete it and add it again.':
    'ドメインをデプロイの配信とリダイレクトの間で切り替えることはできません。削除してから追加し直してください。',
  'Domain has been deleted': 'ドメインを削除しました',
  'Loading domains...': 'ドメインを読み込み中...',
  'Generating certificate': '証明書を発行中',
  'Verification failed': '検証に失敗しました',
  'Certificate generation failed': '証明書の発行に失敗しました',
  'A DNS record has the wrong value or name. Open Records to see which one and what to change it to.':
    'DNS レコードの値または名前が正しくありません。「レコード」を開いて、どのレコードを何に変更するかを確認してください。',
  Propagating: '反映中',
  "Some regions don't see your new record yet. Appwrite keeps checking, and you don't need to change anything.":
    '一部のリージョンではまだ新しいレコードが見えていません。Appwrite が確認を続けるため、変更は不要です。',
  'Waiting for DNS': 'DNS を待機中',
  'Appwrite checks the DNS records every few minutes for 3 days after the domain is added. Use Check now to look again right away.':
    'Appwrite はドメインの追加後 3 日間、数分ごとに DNS レコードを確認します。すぐに確認するには「今すぐ確認」を使用してください。',
  'Appwrite stopped checking 3 days after the domain was added. Fix the DNS records, then Retry.':
    'Appwrite はドメインの追加から 3 日後に確認を停止しました。DNS レコードを修正してから、再試行してください。',
  'Last check:': '最終確認:',
  'Check now': '今すぐ確認',
  'Not verified yet. Appwrite keeps checking.':
    'まだ検証されていません。Appwrite は確認を続けます。',
  'Not needed. Your {type} record is set.':
    '不要です。{type} レコードは設定済みです。',
  'Called CNAME flattening on Cloudflare (set it to DNS only) and Alias on Route 53. Some providers name it ANAME.':
    'Cloudflare では CNAME flattening（DNS only に設定）、Route 53 では Alias と呼ばれます。ANAME と呼ぶプロバイダーもあります。',
  'It points to {found}. Change it to {value}.':
    '現在は {found} を指しています。{value} に変更してください。',
  'It was added as {found}. In your DNS provider, enter only {name} as the host.':
    '{found} として追加されています。DNS プロバイダーではホストに {name} だけを入力してください。',
  "Enter only {name} in your DNS provider's Host or Name field. Most providers add {apex} for you.":
    'DNS プロバイダーのホストまたは名前の欄には {name} だけを入力してください。ほとんどのプロバイダーは {apex} を自動で付け加えます。',
  'Your domain points somewhere else. Set this record to {value}.':
    'ドメインは別の宛先を指しています。このレコードを {value} に設定してください。',
  'and {n} more': 'ほか {n} 件',
  'DNS is set up': 'DNS の設定が完了しました',
  'Certificate expired': '証明書の期限切れ',
  'Renewal failed': '証明書の更新に失敗しました',
  'Certificate blocked': '証明書の発行が保留中',
  'The certificate is waiting on a DNS record. Add the record shown in View logs, then Retry.':
    '証明書は DNS レコードを待っています。ログに表示されたレコードを追加してから、再試行してください。',
  'The certificate is waiting on a DNS record. Add the record shown in View logs.':
    '証明書は DNS レコードを待っています。ログに表示されたレコードを追加してください。',
  'The SSL certificate could not be issued. Check View logs, then Retry.':
    'SSL 証明書を発行できませんでした。ログを確認してから、再試行してください。',
  'Renewal blocked': '証明書の更新が保留中',
  'Certificate renewal started': '証明書の更新を開始しました',
  'Certificate expires on {date}.': '証明書の有効期限は{date}です。',
  "This certificate has expired. Check that the domain's DNS still points to Appwrite.":
    'この証明書は期限切れです。ドメインの DNS が引き続き Appwrite を指しているか確認してください。',
  "View logs for details. Check that the domain's DNS still points to Appwrite.":
    '詳細はログを確認してください。ドメインの DNS が引き続き Appwrite を指しているか確認してください。',
  'Renewal is waiting on a DNS record. View logs to see which record to add.':
    '証明書の更新は DNS レコードの追加を待っています。追加するレコードはログで確認できます。',
  'Back to sites': 'サイト一覧に戻る',
  'Your site is currently being deployed.': 'サイトは現在デプロイ中です。',
  'Filters coming soon': 'フィルターは近日公開',
  'Loading settings...': '設定を読み込み中...',
  'Site name used for identification': '識別用のサイト名',
  'Enter site name': 'サイト名を入力',
  'Site name updated successfully': 'サイト名を更新しました',
  'Failed to update site name': 'サイト名の更新に失敗しました',
  'Site name is required': 'サイト名は必須です',
  // Settings: status card
  'Enable or disable this site without deleting it.':
    'このサイトを削除せずに有効化・無効化できます。',
  'Site has been enabled': 'サイトを有効化しました',
  'Site has been disabled': 'サイトを無効化しました',
  'Site is disabled': 'サイトは無効です',
  'This site is disabled and not accessible to visitors. Console actions remain available.':
    'このサイトは無効になっており、訪問者がアクセスすることはできません。コンソールからの操作は引き続き利用できます。',
  'Enable this site in the Settings tab':
    '設定タブでこのサイトを有効にしてください',
  'to make it available to visitors.': '訪問者が利用できるようにしてください。',
  // Settings: danger zone
  'Delete site': 'サイトの削除',
  'this site': 'このサイト',
  'Failed to delete site': 'サイトの削除に失敗しました',
  'No repository connected': 'リポジトリが接続されていません',
  'Connect repository': 'リポジトリの接続',
  'Last updated': '最終更新',
  'Open repository in new tab': '新しいタブでリポジトリを開く',
  'Disconnect repository': 'リポジトリの切断',
  'Are you sure you want to disconnect': '次を切断してもよろしいですか',
  'Branch Settings': 'Branch 設定',
  'Production branch': '本番 Branch',
  'Root directory': 'ルートディレクトリ',
  'Repository settings updated successfully': 'リポジトリ設定を更新しました',
  'Failed to update repository settings': 'リポジトリ設定の更新に失敗しました',
  'Repository connected successfully': 'リポジトリを接続しました',
  'Failed to connect repository': 'リポジトリの接続に失敗しました',
  'Repository disconnected successfully': 'リポジトリを切断しました',
  'Failed to disconnect repository': 'リポジトリの切断に失敗しました',
  'No changes to save': '保存する変更がありません',
  'Please select an installation and repository':
    'インストールとリポジトリを選択してください',
  // Settings: framework card
  'Learn more': '詳細を見る',
  'Server side rendering': 'サーバーサイドレンダリング',
  'Static site': '静的サイト',
  'Select framework': 'Framework を選択',
  'Output directory': '出力ディレクトリ',
  'Enter output directory': '出力ディレクトリを入力',
  'Fallback file': 'フォールバックファイル',
  'Select a framework to configure the fallback file':
    'フォールバックファイルを設定するには Framework を選択してください',
  'Framework settings updated successfully': 'Framework 設定を更新しました',
  'Failed to update framework settings': 'Framework 設定の更新に失敗しました',
  'Framework is required': 'Framework は必須です',
  'Install command': 'インストールコマンド',
  'Enter install command': 'インストールコマンドを入力',
  'Build command': 'ビルドコマンド',
  'Enter build command': 'ビルドコマンドを入力',
  'Build commands updated successfully': 'ビルドコマンドを更新しました',
  'Failed to update build commands': 'ビルドコマンドの更新に失敗しました',
  'Specification updated successfully': '仕様を更新しました',
  'Failed to update specification': '仕様の更新に失敗しました',
  'Select an image': 'Image を選択',
  'Runtime settings updated successfully': 'ランタイム設定を更新しました',
  'Failed to update runtime settings': 'ランタイム設定の更新に失敗しました',
  // Settings: start command card
  'Start command': '起動コマンド',
  'Enter start command': '起動コマンドを入力',
  'Start command updated successfully': '起動コマンドを更新しました',
  'Failed to update start command': '起動コマンドの更新に失敗しました',
  'Seconds per request': 'リクエストあたりの秒数',
  'Request timeout updated successfully':
    'リクエストタイムアウトを更新しました',
  'Failed to update request timeout':
    'リクエストタイムアウトの更新に失敗しました',
  'Full request logging': 'リクエストの完全ログ',
  'Logging updated successfully': 'ログ設定を更新しました',
  'Failed to update logging': 'ログ設定の更新に失敗しました',
  'Identifiers and timestamps for this site.':
    'このサイトの識別子とタイムスタンプ。',
  'Site ID:': 'サイト ID:',
  'Created:': '作成日:',
  'Last updated:': '最終更新:',
  // Settings: retention and triggers
  'Retention has been updated': '保持設定を更新しました',
  'Failed to update retention': '保持設定の更新に失敗しました',
  'Triggers updated.': 'トリガーを更新しました。',
  'Failed to update triggers': 'トリガーの更新に失敗しました',
  // Settings: silent mode card
  'Silent mode': 'サイレントモード',
  'Skip pull request comments, checks and deployment reports':
    'プルリクエストへのコメント、チェック、デプロイの報告をスキップ',
  // Settings: variables card
  'Environment variables': '環境変数',
  // Overview extras
  'Loading site...': 'サイトを読み込み中...',
  'Recent deployments': '最近のデプロイ',
  'Deployments will appear here when available':
    'デプロイが利用可能になるとここに表示されます',
  // Start command label
  '(optional)': '（任意）',
  'About start command (optional)': '起動コマンドについて（任意）',
  'Copy ID': 'ID のコピー',
  'Copy name': '名前のコピー',
  'Copy link': 'リンクのコピー',
  'Copy as JSON': 'JSON としてコピー',
  'Open in new tab': '新しいタブで開く',
  'Open in new window': '新しいウィンドウで開く',
  'Site deleted': 'サイトを削除しました',
  'Verify domain': 'ドメインの検証',
  'Domain name': 'ドメイン名',
  'Domain verified': 'ドメインを検証しました',
  'Verifying...': '検証中...',
  'Verification in progress': '検証中',
  'Failed to verify domain': 'ドメインの検証に失敗しました',
  'Failed to remove domain': 'ドメインの削除に失敗しました',
  'Failed to add domain': 'ドメインの追加に失敗しました',
  'Failed to register domain': 'ドメインの登録に失敗しました',
  'Verify domain ownership': 'ドメイン所有権の検証',
  'This domain already points to Appwrite. Add this TXT record to prove it is yours, then verify.':
    'このドメインはすでに Appwrite を指しています。所有者であることを証明するため、この TXT レコードを追加してから検証してください。',
  'This domain is used by another project. Add this TXT record to prove it is yours, then verify to move it here.':
    'このドメインは別のプロジェクトで使用されています。所有者であることを証明するため、この TXT レコードを追加してから検証し、このプロジェクトに移動してください。',
  "This domain's DNS is managed by another organization. Add this TXT record to that domain's DNS, or ask that organization's owners to add it, then verify. The domain stays in that organization.":
    'このドメインの DNS は別の組織が管理しています。そのドメインの DNS にこの TXT レコードを追加するか、その組織のオーナーに追加を依頼してから検証してください。ドメインはその組織に残ります。',
  'Invalid URL': '無効な URL',
  'Enter URL': 'URL を入力',
  'Select branch': 'Branch を選択',
  'Connect repository first': '先にリポジトリを接続してください',
  // Template gallery
  'Search templates...': 'テンプレートを検索...',
  'No templates found': 'テンプレートが見つかりません',
  'No templates available': '利用可能なテンプレートがありません',
  'Search use cases...': 'ユースケースを検索...',
  'No use case found.': 'ユースケースが見つかりません。',
  'Search frameworks...': 'Framework を検索...',
  'No framework found.': 'Framework が見つかりません。',
  'All frameworks': 'すべての Framework',
  'All use cases': 'すべてのユースケース',
  'Dev tools': '開発ツール',
  // Create wizard: entry view
  'Import repository': 'リポジトリのインポート',
  'Connect Git provider': 'Git プロバイダーの接続',
  'Connect GitHub': 'GitHub の接続',
  'Connect GitLab': 'GitLab の接続',
  'Connect Bitbucket': 'Bitbucket の接続',
  'Connect Gitea': 'Gitea の接続',
  'Connect Origin': 'Origin の接続',
  'Select organization': 'Organization を選択',
  'Add account': 'アカウントの追加',
  'Search...': '検索...',
  'No repositories found': 'リポジトリが見つかりません',
  'No repositories available': '利用可能なリポジトリがありません',
  "Can't find a repository?": 'リポジトリが見つかりませんか?',
  'Update GitHub permissions': 'GitHub 権限の更新',
  'Update GitLab permissions': 'GitLab 権限の更新',
  'Clone template': 'テンプレートのクローン',
  'Upload your website manually': 'Web サイトを手動でアップロード',
  // Create wizard: manual upload
  'Only .tar and .tar.gz files are supported':
    '.tar と .tar.gz ファイルのみサポートしています',
  'Please enter a valid domain': '有効なドメインを入力してください',
  'Failed to create site': 'サイトの作成に失敗しました',
  'Other options': 'その他のオプション',
  'Import from Git': 'Git からインポート',
  'Browse templates': 'テンプレートを閲覧',
  'Upload file': 'ファイルのアップロード',
  'Only .tar and .tar.gz files up to': '.tar と .tar.gz ファイルのみ、最大',
  'File is too large. Maximum size:': 'ファイルが大きすぎます。最大サイズ:',
  'Site name': 'サイト名',
  'Site ID': 'サイト ID',
  'My awesome site': 'すばらしいサイト',
  'Auto-generated': '自動生成',
  // Create wizard: quick deploy and repository config
  'Please fill in all required fields': '必須項目をすべて入力してください',
  'GitHub Repository': 'GitHub リポジトリ',
  'GitLab Repository': 'GitLab リポジトリ',
  'View on GitHub': 'GitHub で表示',
  'View repository': 'リポジトリを表示',
  'Detecting framework...': 'Framework を検出中...',
  'Git configuration': 'Git 設定',
  'Ready to deploy': 'デプロイの準備完了',
  // Create wizard: template config
  'Template not found': 'テンプレートが見つかりません',
  'Please select a repository': 'リポジトリを選択してください',
  'Template is missing repository information':
    'テンプレートにリポジトリ情報がありません',
  'View source': 'ソースを表示',
  'Live demo': 'ライブデモ',
  'Connect your repository': 'リポジトリを接続',
  'Connect later': '後で接続',
  'Connect Git repository': 'Git リポジトリの接続',
  'Template variables': 'テンプレート変数',
  'Optional variables': '任意の変数',
  // Create wizard: deploying and finish
  'Deployment cancelled': 'デプロイをキャンセルしました',
  'Failed to cancel deployment': 'デプロイのキャンセルに失敗しました',
  'Cancel deployment': 'デプロイのキャンセル',
  'Go to dashboard': 'ダッシュボードへ',
  'Loading preview…': 'プレビューを読み込み中…',
  'Generating preview…': 'プレビューを生成中…',
  'Visit site': 'サイトを開く',
  'Next steps': '次のステップ',
  'Add repository': 'リポジトリの追加',
  'Connect Git for automatic deployments': 'Git を接続して自動デプロイ',
  'Add custom domain': 'カスタムドメインの追加',
  'Use your own domain name': '独自のドメイン名を使用',
  'Configure your own domain name': '独自のドメイン名を設定',
  'Copy site URL': 'サイト URL のコピー',
  'Copy URL to clipboard': 'URL をクリップボードにコピー',
  'Copy the site URL to clipboard': 'サイト URL をクリップボードにコピー',
  'URL copied to clipboard': 'URL をクリップボードにコピーしました',
  'Open on mobile': 'モバイルで開く',
  'Scan QR code': 'QR コードをスキャン',
  'Scan QR code to view on your phone':
    'QR コードをスキャンしてスマートフォンで表示',
  'View on mobile': 'モバイルで表示',
  'QR code to open site on mobile': 'モバイルでサイトを開く QR コード',
  'Site URL is not available yet': 'サイト URL はまだ利用できません',
  'Deployment successful!': 'デプロイに成功しました!',
  'Your site is now live': 'サイトが公開されました',
  'Configure DNS settings to verify your domain':
    'ドメインを検証するために DNS 設定を構成',
  'Create your first site to get started': '最初のサイトを作成して始めましょう',
  'Cannot delete the active deployment. Please activate another deployment first.':
    'アクティブなデプロイは削除できません。先に別のデプロイを有効化してください。',
  "Appwrite's CDN provides global coverage with 120+ points of presence worldwide, reducing latency through edge caching and content optimization. All content is delivered over TLS for secure, encrypted connections.":
    'Appwrite の CDN は世界 120 以上の PoP でグローバルにカバーし、エッジキャッシュとコンテンツ最適化でレイテンシを低減します。すべてのコンテンツは TLS 経由で安全に暗号化配信されます。',
  "Appwrite's network includes built-in DDoS mitigation to protect against distributed denial-of-service attacks, ensuring uninterrupted access to your sites and maintaining high availability even during high traffic loads.":
    'Appwrite のネットワークには DDoS 緩和が組み込まれており、分散型サービス拒否攻撃からサイトを保護し、高トラフィック時でも高可用性を維持します。',
  'Build output is only available for ready deployments.':
    'ビルド出力は、準備完了のデプロイでのみ利用できます。',
  'Create your first deployment to activate this site.':
    'このサイトを有効化するには最初のデプロイを作成してください。',
  'The active deployment cannot be deleted from the list':
    'アクティブなデプロイは一覧から削除できません',
  'Wait for the build to finish or cancel it first':
    'ビルドの完了を待つか、先にキャンセルしてください',
  'Create your first deployment to get started':
    '最初のデプロイを作成して始めましょう',
  'Are you sure you want to delete this deployment? This action cannot be undone.':
    'このデプロイを削除してもよろしいですか? この操作は元に戻せません。',
  'Stop the current deployment? You can deploy again later.':
    '現在のデプロイを停止しますか? 後で再デプロイできます。',
  "This will create a new build for this deployment using the current site configuration. The original deployment's code will be preserved and used for the new build.":
    '現在のサイト設定を使用して、このデプロイの新しいビルドを作成します。元のデプロイのコードは保持され、新しいビルドに使用されます。',
  'This will switch the active deployment to this one. All traffic will be routed to this deployment once activated.':
    'アクティブなデプロイをこれに切り替えます。有効化後、すべてのトラフィックがこのデプロイにルーティングされます。',
  'Logs will appear here when your site runs.':
    'サイトが実行されると、ここにログが表示されます。',
  'Executions will appear here when your site runs.':
    'サイトが実行されると、ここに実行が表示されます。',
  'Connect a custom domain to your site for a branded experience':
    'ブランド体験のためにサイトにカスタムドメインを接続',
  'SSL certificate is being issued. This usually takes a couple of minutes.':
    'SSL 証明書を発行中です。通常、数分かかります。',
  'Permanently delete this site and all its data. This action cannot be undone.':
    'このサイトとすべてのデータを完全に削除します。この操作は元に戻せません。',
  'and all its data? This action cannot be undone.':
    'とすべてのデータを削除してもよろしいですか? この操作は元に戻せません。',
  'Connect your site to a Git repository for automatic deployments':
    '自動デプロイのためにサイトを Git リポジトリに接続',
  'Connect a repository to enable automatic deployments':
    '自動デプロイを有効にするためにリポジトリを接続',
  'Select a Git installation and repository to connect to this site. You can connect an existing repository or create a new site from a template.':
    'このサイトに接続する Git インストールとリポジトリを選択してください。既存のリポジトリを接続するか、テンプレートから新しいサイトを作成できます。',
  "from this site? This will remove the Git integration but won't affect your deployments.":
    'をこのサイトから切断してもよろしいですか? Git 連携は削除されますが、デプロイには影響しません。',
  'Choose the directory containing your site code':
    'サイトコードを含むディレクトリを選択',
  'Choose how your site is rendered at runtime.':
    'ランタイムでサイトをどのようにレンダリングするかを選択',
  'Choose your stack, adapter mode, and where build output is written.':
    'スタック、アダプターモード、ビルド出力先を選択',
  "File to serve for routes that don't match any static files":
    '静的ファイルに一致しないルートで配信するファイル',
  'Shell commands run on the build worker (defaults follow your framework).':
    'ビルドワーカーで実行するシェルコマンド (デフォルトは Framework に従います)。',
  'CPU and memory allocated on the build worker for dependency install and compile steps.':
    '依存関係のインストールとコンパイル用にビルドワーカーに割り当てる CPU とメモリ。',
  'CPU and memory allocated when your site handles requests, including server-side rendering (SSR).':
    'サイトがリクエストを処理するとき (サーバーサイドレンダリング (SSR) を含む) に割り当てる CPU とメモリ。',
  'Base image used when your site runs in production (SSR, API routes, and dynamic handlers). Pick an image that matches your stack. Changes take effect after the next successful deploy.':
    'サイトが本番で実行されるとき (SSR、API ルート、動的ハンドラー) に使用するベース Image。スタックに合った Image を選択してください。変更は次回のデプロイ成功後に反映されます。',
  'No images are available for this framework yet.':
    'この Framework 向けの Image はまだありません。',
  'Choose a framework in build settings to see compatible images.':
    '互換性のある Image を表示するには、ビルド設定で Framework を選択してください。',
  'Command used to start your SSR server after a successful deploy. Leave it empty to use the framework default.':
    'デプロイ成功後に SSR サーバーを起動するコマンド。Framework のデフォルトを使う場合は空のままにしてください。',
  'Upper bound on how long a single request may run before the platform stops it. Use a higher value for slow SSR or data-heavy pages; use a lower value to fail fast when something hangs. Allowed range is 1–30 seconds.':
    'プラットフォームがリクエストを停止するまでの上限時間。SSR が遅い場合やデータ量の多いページには高い値、ハング時に早く失敗させたい場合は低い値を使用してください。許容範囲は 1 から 30 秒です。',
  'Timeout must be between 1 and 30 seconds':
    'タイムアウトは 1 から 30 秒の間である必要があります',
  'Controls how much detail is captured for each request. Full logging helps you debug production issues with stdout, stderr, and stack traces in the console. Turning logging off reduces overhead and can slightly improve response time when you do not need that detail.':
    '各リクエストでどれだけ詳細を記録するかを制御します。完全ログは stdout、stderr、スタックトレースをコンソールで確認でき、本番問題のデバッグに役立ちます。ログをオフにするとオーバーヘッドが減り、詳細が不要な場合は応答時間がわずかに改善されることがあります。',
  'Enabled - logs and errors from your site are recorded.':
    '有効: サイトからのログとエラーが記録されます。',
  'Disabled - lighter request records; responses may be slightly faster.':
    '無効: 軽量なリクエスト記録。応答がわずかに速くなる場合があります。',
  "When on, Appwrite doesn't comment on pull requests or report checks and deployments to your Git provider. Builds and deployments run as usual.":
    'オンにすると、Appwrite はプルリクエストにコメントせず、チェックやデプロイを Git プロバイダーに報告しません。ビルドとデプロイは通常どおり実行されます。',
  'Configure environment variables for your site deployments. Site-specific variables override global project variables. Set the environment variables or secret keys that will be passed to this site during deployment.':
    'サイトデプロイの環境変数を構成します。サイト固有の変数はプロジェクト全体の変数を上書きします。デプロイ時にこのサイトへ渡す環境変数またはシークレットキーを設定してください。',
  'Shell command that starts your SSR app after deploy (for example, npm run start). If left empty, your framework default is used. This field is optional.':
    'デプロイ後に SSR アプリを起動するシェルコマンド (例: npm run start)。空のままにすると Framework のデフォルトが使われます。このフィールドは任意です。',
  'Are you sure you want to delete this site? This action cannot be undone.':
    'このサイトを削除してもよろしいですか? この操作は元に戻せません。',
  'Verification failed. Check DNS and retry.':
    '検証に失敗しました。DNS を確認して再試行してください。',
  'Import repositories for automatic deployments':
    '自動デプロイ用にリポジトリをインポート',
  'If you selected specific repositories during setup, you may need to update your permissions to include additional ones.':
    'セットアップ時に特定のリポジトリのみを選択した場合、追加のリポジトリを含めるために権限の更新が必要なことがあります。',
  'Want to deploy without connecting a repository or using a template?':
    'リポジトリ接続やテンプレートを使わずにデプロイしますか?',
  'Please fill in all required fields and upload a file':
    '必須項目をすべて入力し、ファイルをアップロードしてください',
  'Upload a .tar or .tar.gz file containing your site source code':
    'サイトのソースコードを含む .tar または .tar.gz ファイルをアップロード',
  'Drop your file here or click to browse':
    'ファイルをここにドロップするか、クリックして参照',
  'Your site will be accessible at this URL':
    'サイトはこの URL でアクセスできます',
  'Want to use your own domain? After deployment, you can connect a custom domain via CNAME record or let Appwrite manage your DNS.':
    '独自ドメインを使いますか? デプロイ後、CNAME レコードでカスタムドメインを接続するか、Appwrite に DNS 管理を任せられます。',
  'Could not detect framework. Select one manually.':
    'Framework を検出できませんでした。手動で選択してください。',
  'Repository not connected. Go back and select a repository.':
    'リポジトリが接続されていません。戻ってリポジトリを選択してください。',
  'Repository information is missing from the URL.':
    'URL にリポジトリ情報がありません。',
  'Production branch for the repo linked to the site. Successful deployments from this branch get activated automatically.':
    'サイトにリンクされたリポジトリの本番 Branch。ここからのデプロイ成功時は自動的に有効化されます。',
  'Path to site code in the linked repo. Use the repository root (./) or a subdirectory that contains your app (e.g. ./apps/web).':
    'リンクされたリポジトリ内のサイトコードへのパス。リポジトリルート (./) またはアプリを含むサブディレクトリ (例: ./apps/web) を使用してください。',
  'Clone this template into a new Git repository or link it to an existing one.':
    'このテンプレートを新しい Git リポジトリにクローンするか、既存のリポジトリにリンク',
  'Deploy now and connect your version control later via CLI or Git integration in your settings.':
    '今すぐデプロイし、CLI または設定の Git 連携で後からバージョン管理を接続',
  'Create and deploy a Site with a connected git repository.':
    '接続された Git リポジトリでサイトを作成してデプロイ',
  'Configure the environment variables for this template':
    'このテンプレートの環境変数を構成',
  'This template grants these scopes to the ephemeral key generated for every site build and SSR execution. You can change them in the site settings.':
    'このテンプレートは、サイトのビルドと SSR の実行ごとに生成される一時的なキーにこれらのスコープを付与します。スコープはサイトの設定で変更できます。',
  'Screenshot may take a few moments after build completes':
    'ビルド完了後、スクリーンショットの生成に少し時間がかかることがあります',
  'Configure your site or share it with others':
    'サイトを構成するか、他のユーザーと共有',
  'Connect a Git repository for automatic deployments':
    '自動デプロイ用に Git リポジトリを接続',
  'Scan this QR code to open your site on a mobile device':
    'この QR コードをスキャンしてモバイルデバイスでサイトを開く',
  'QR code could not be generated. Try again in a moment.':
    'QR コードを生成できませんでした。しばらくしてから再試行してください。',
  Usage: '使用量',
  Sites: 'サイト',
  Preview: 'プレビュー',
  Site: 'サイト',
  Status: 'ステータス',
  Created: '作成日',
  Updated: '更新日',
  Never: 'なし',
  Deployed: 'デプロイ済み',
  preview: 'プレビュー',
  sites: 'サイト',
  site: 'サイト',
  selected: '選択済み',
  Cancel: 'キャンセル',
  Delete: '削除',
  Building: 'ビルド中',
  Source: 'ソース',
  Connected: '接続済み',
  Active: 'アクティブ',
  Domains: 'ドメイン',
  more: 'その他',
  domains: 'ドメイン',
  Download: 'ダウンロード',
  Redeploy: '再デプロイ',
  Visit: '訪問',
  Type: 'タイプ',
  Duration: '所要時間',
  Manual: '手動',
  by: 'による',
  Activate: '有効化',
  deployments: 'デプロイ',
  deployment: 'デプロイ',
  Ready: '準備完了',
  Processing: '処理中',
  Waiting: '待機中',
  Failed: '失敗',
  Canceled: 'キャンセル済み',
  Timeout: 'タイムアウト',
  log: 'ログ',
  logs: 'ログ',
  Domain: 'ドメイン',
  Retry: '再試行',
  Logs: 'ログ',
  Records: 'レコード',
  Verified: '検証済み',
  Deployments: 'デプロイ',
  Variables: '変数',
  Settings: '設定',
  Name: '名前',
  Update: '更新',
  Repository: 'リポジトリ',
  Connect: '接続',
  Disconnect: '切断',
  Adapter: 'アダプター',
  Framework: 'Framework',
  Commands: 'コマンド',
  Specification: '仕様',
  Image: 'Image',
  Logging: 'ログ記録',
  Details: '詳細',
  Global: 'グローバル',
  Copy: 'コピー',
  Verify: '検証',
  Change: '変更',
  Add: '追加',
  Required: '必須',
  Invalid: '無効',
  Starter: 'スターター',
  AI: 'AI',
  Databases: 'データベース',
  Messaging: 'メッセージング',
  Utilities: 'ユーティリティ',
  Deploy: 'デプロイ',
  Back: '戻る',
  Detect: '検出',
  Branch: 'Branch',
  configured: '設定済み',
  Build: 'ビルド',
  Reset: 'リセット',
  Version: 'バージョン',
  required: '必須',
  Secret: 'シークレット',
  Size: 'サイズ',
  Close: '閉じる',

  // Protected preview authorization
  'Opening preview…': 'プレビューを開いています…',
  'Checking your access to this preview deployment.':
    'このプレビューデプロイへのアクセス権を確認しています。',
  'Preview is private': 'このプレビューは非公開です',
  "Your account isn't in the organization that owns this site. Ask an organization member to invite you.":
    'このサイトを所有する組織に所属していないアカウントです。組織のメンバーに招待を依頼してください。',
  'Invalid preview link': 'プレビューリンクが無効です',
  'This link is missing or has a malformed preview address. Open the preview URL again to start over.':
    'このリンクにはプレビューのアドレスがないか、アドレスが正しくありません。プレビューの URL をもう一度開いてやり直してください。',
  "Couldn't open preview": 'プレビューを開けませんでした',
  'Something went wrong while checking your access to this preview. Try again in a moment.':
    'このプレビューへのアクセス権の確認中に問題が発生しました。しばらくしてからもう一度お試しください。',
  'Create your first site': '最初のサイトを作成',
  'Deploy web apps from Git or a template. Every push gets a build, a preview URL, and fast global delivery.':
    'Git またはテンプレートから Web アプリをデプロイします。プッシュごとにビルド、プレビュー URL、高速なグローバル配信が提供されます。',
  'Connect a Git provider to deploy on every push.':
    'Git プロバイダーを接続すると、プッシュのたびにデプロイされます。',
  'Deploy a working site in a few clicks, then make it yours.':
    '数クリックで動作するサイトをデプロイし、自由にカスタマイズできます。',
  "This site's Git installation can no longer reach its repository, so pushes can't deploy. If the repository was removed from the installation's repository access, add it back with Update repository access. If it was deleted or moved to another installation, disconnect it and connect it again.":
    'このサイトの Git インストールからリポジトリにアクセスできなくなったため、プッシュはデプロイされません。インストールのリポジトリアクセスから外された場合は、「リポジトリアクセスを更新」で追加し直してください。削除または別のインストールに移動された場合は、接続を解除してから接続し直してください。',
  'Action needed': '対応が必要',
  'Found:': '検出値:',
  'Wrong value': '値が正しくありません',
  'Wrong name': '名前が正しくありません',
  'Found at:': '検出場所:',
  'Wrong type': '種類が正しくありません',
  'Found {type}:': '検出された {type}:',
  'Your domain has an {type} record ({found}) instead of a CNAME, often a URL redirect or parking record at your DNS provider. Delete it, then add the CNAME below.':
    'ドメインには CNAME ではなく {type} レコード ({found}) があります。多くの場合、DNS プロバイダーの URL リダイレクトまたはパーキングのレコードです。これを削除してから、下の CNAME を追加してください。',
  'Blocks certificate': '証明書の発行を妨げる',
  "Couldn't check": '確認できません',
  Alternative: '代替手段',
  'CAA record': 'CAA レコード',
  '{type} record': '{type} レコード',
  'ALIAS or ANAME': 'ALIAS または ANAME',
  'DNS lookup': 'DNS の確認',
  'Domain verification': 'ドメインの検証',
  'Point your domain': 'ドメインの向き先',
  'Allow the SSL certificate': 'SSL 証明書の許可',
  'Required · any one': '必須 · いずれか 1 つ',
  "We couldn't check DNS. This is on our side; Appwrite will try again.":
    'DNS を確認できませんでした。Appwrite 側の問題のため、Appwrite が再試行します。',
  'A CAA record on your domain blocks the certificate. Add the CAA record below next to it (recommended), or delete your existing CAA records.':
    'ドメインの CAA レコードが証明書の発行を妨げています。下記の CAA レコードを追加する（推奨）か、既存の CAA レコードを削除してください。',
  'Add the records below at your DNS provider. Appwrite checks again automatically for 3 days.':
    'DNS プロバイダーで下記のレコードを追加してください。Appwrite が 3 日間、自動的に再確認します。',
  'Automatic checks have stopped. Fix the records below, then verify again.':
    '自動確認は停止しました。下記のレコードを修正してから、もう一度検証してください。',
  "We couldn't check the CAA record. This is on our side; Appwrite will try again.":
    'CAA レコードを確認できませんでした。Appwrite 側の問題のため、Appwrite が再試行します。',
  'Your {type} record is set. Add the CAA record below to finish.':
    '{type} レコードは設定済みです。下記の CAA レコードを追加して完了してください。',
  'All records are verified.': 'すべてのレコードが検証されました。',
  'Appwrite will issue the SSL certificate next.':
    '次に Appwrite が SSL 証明書を発行します。',
  'Not detected yet': 'まだ検出されていません',
  'Not detected': '検出されません',
  '{n} of {total} regions see your record':
    '{total} リージョン中 {n} リージョンでレコードを確認できます',
  'Sees your record': 'レコードを確認済み',
  'Not there yet': 'まだ反映されていません',
  'Lookup failed': '確認に失敗しました',
  'lookup failed': '確認に失敗しました',
  'sees it': '確認済み',
  'not visible yet': 'まだ見えていません',
  'still sees {value}': 'まだ {value} が見えています',
  'DNS is still propagating': 'DNS はまだ反映中です',
  '{n} of {total} regions see your new record.':
    '{total} リージョン中 {n} リージョンで新しいレコードを確認できます。',
  "This usually finishes within an hour, and Appwrite keeps checking. You don't need to change anything.":
    '通常は 1 時間以内に完了し、Appwrite が確認を続けます。変更は不要です。',
  'Checked from {n} regions': '{n} リージョンから確認',
  'Tracked pageviews and events are billed as analytics usage, which adds up quickly on a high-traffic site.':
    '計測されたページビューとイベントはアナリティクスの使用量として課金されます。トラフィックの多いサイトでは料金がすぐに増えます。',
  'Enable analytics': 'アナリティクスを有効化',
  'Production domains only. Preview deployments are not tracked.':
    '本番ドメインのみが対象です。プレビューデプロイは計測されません。',
  'Failed to enable analytics': 'アナリティクスを有効化できませんでした',
  'Creates a property for this site and adds the tracker to its production pages.':
    'このサイト用のプロパティを作成し、本番ドメインのページにトラッカーを追加します。',
  'Pageviews and events are billed as analytics usage.':
    'ページビューとイベントはアナリティクスの使用量として課金されます。',
  "You don't have permission to enable analytics on this site.":
    'このサイトでアナリティクスを有効化する権限がありません。',
  'Analytics enabled': 'アナリティクスを有効化しました',

  // Preview domain settings card (sites and functions)
  'Preview domain': 'プレビュードメイン',
  'Deployment and branch previews get a generated URL on a shared Appwrite domain.':
    'デプロイとブランチのプレビューには、共有の Appwrite ドメイン上で自動生成された URL が割り当てられます。',
  'Current preview domain:': '現在のプレビュードメイン:',
  'Serve previews from a domain you own so every preview link matches your brand. Custom preview domains are available on Enterprise plans.':
    '所有するドメインからプレビューを配信すると、すべてのプレビューリンクをブランドに合わせられます。カスタムプレビュードメインは Enterprise プランで利用できます。',
  'Use an account already connected in another project of this organization, or install the app on a new one.':
    'この組織の別のプロジェクトで接続済みのアカウントを使うか、新しいアカウントにアプリをインストールしてください。',
  Personal: '個人',
  Use: '使用',
  'Connecting...': '接続中...',
  'Install on another account': '別のアカウントにインストール',
  'Failed to connect GitHub account': 'GitHub アカウントの接続に失敗しました',
  'Preview database': 'プレビュー用データベース',
  'Give each preview deployment of this site its own branch of a database, so previews never touch production data.':
    'このサイトのプレビューデプロイごとにデータベースの専用ブランチを用意し、プレビューが本番データに触れないようにします。',
  'Preview deployments are built from any git branch other than the production branch. Each git branch gets its own database branch.':
    'プレビューデプロイは、本番ブランチ以外の Git ブランチからビルドされます。Git ブランチごとに専用のデータベースブランチが作成されます。',
  'In preview deployments, DATABASE_URL and the APPWRITE_DATABASE_* variables are overridden to connect to the branch.':
    'プレビューデプロイでは、DATABASE_URL と APPWRITE_DATABASE_* 変数がブランチに接続する値で上書きされます。',
  'The branch is deleted when its pull request closes, or after 7 days without a push.':
    'ブランチは、そのプルリクエストがクローズされたとき、または 7 日間プッシュがないと削除されます。',
  'Branch storage and running hours are billed.':
    'ブランチのストレージと稼働時間は課金されます。',
  'Databases could not be loaded. Try reloading this page.':
    'データベースを読み込めませんでした。ページを再読み込みしてください。',
  'This project has no PostgreSQL or MySQL databases yet. Create one to give previews their own branch.':
    'このプロジェクトにはまだ PostgreSQL または MySQL のデータベースがありません。作成すると、プレビューに専用のブランチを用意できます。',
  'Preview database updated': 'プレビュー用データベースを更新しました',
  'Preview database turned off': 'プレビュー用データベースをオフにしました',
  'Failed to update preview database':
    'プレビュー用データベースを更新できませんでした',
  'Pull requests from forks do not get a preview branch.':
    'フォークからのプルリクエストにはプレビュー用ブランチは作成されません。',
  'Production deployments are not changed and get no injected variables.':
    '本番デプロイは変更されず、変数も注入されません。',
  'The first deployment from a new git branch may build before its database branch is ready, so build-time migrations should retry or run at start-up. Later pushes reuse the branch.':
    '新しい Git ブランチからの最初のデプロイは、データベースブランチの準備が整う前にビルドされることがあります。そのため、ビルド時のマイグレーションは再試行するか、起動時に実行するようにしてください。以降のプッシュでは同じブランチが再利用されます。',
}
