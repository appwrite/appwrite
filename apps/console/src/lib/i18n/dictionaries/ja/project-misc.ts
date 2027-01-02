/**
 * Japanese translations for project misc.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaProjectMiscDictionary: Record<string, string> = {
  'Copy ID': 'ID をコピー',
  'Copy name': '名前をコピー',
  'Copy as JSON': 'JSON としてコピー',
  'Copied to clipboard': 'クリップボードにコピーしました',
  'Name is required': '名前は必須です',
  'This action cannot be undone.': 'この操作は元に戻せません。',
  'Are you sure you want to delete': '次を削除してもよろしいですか',
  'Try a different search term.': '別の検索語をお試しください。',
  // API keys
  'API key created successfully': 'API キーを作成しました',
  'Failed to create API key': 'API キーの作成に失敗しました',
  'API key updated successfully': 'API キーを更新しました',
  'Failed to update API key': 'API キーの更新に失敗しました',
  'API key deleted successfully': 'API キーを削除しました',
  'Failed to delete API key': 'API キーの削除に失敗しました',
  'API key deleted': 'API キーを削除しました',
  'API keys': 'API キー',
  'Search API keys...': 'API キーを検索...',
  'Create API key': 'API キーの作成',
  'No API keys created': 'API キーが作成されていません',
  'Get started with your language of choice': 'お好みの言語で始めましょう',
  'No API keys match your search': '検索に一致する API キーがありません',
  'Delete API key': 'API キーの削除',
  'this API key': 'この API キー',
  'API key created': 'API キーを作成しました',
  'Update API key': 'API キーの更新',
  'Your new API key': '新しい API キー',
  'Enter API key name': 'API キー名を入力',
  'Last used': '最終使用',
  'API key': 'API キー',
  'Hide key': 'キーを非表示',
  'Show key': 'キーを表示',
  'Copy key': 'キーをコピー',
  'Expiration date': '有効期限',
  'Invalid date format': '無効な日付形式',
  'Expiration date must be in the future':
    '有効期限は未来の日付である必要があります',
  '1 week': '1 週間',
  '1 month': '1 か月',
  '6 months': '6 か月',
  '1 year': '1 年',
  'Custom date': 'カスタム日付',
  'Learn more about API key scopes': 'API キースコープの詳細',
  'Prefer ephemeral keys in Functions and Sites':
    'Functions とサイトでは一時的なキーを推奨',
  'Ephemeral keys are more secure than a long-lived API key. Appwrite generates a scoped key for every function execution, site build, and SSR request that expires on its own, so there is no secret to store or rotate.':
    '一時的なキーは、長期間有効な API キーよりも安全です。Appwrite は関数の実行、サイトのビルド、SSR リクエストごとに、スコープを限定し自動で期限切れになるキーを生成するため、シークレットを保管したりローテーションしたりする必要はありません。',
  'Learn more about ephemeral keys': '一時的なキーの詳細',
  // Onboarding
  'Progress by product': '製品別の進捗',
  'Connect your app first.': 'まずアプリを接続してください。',
  'Go to dashboard': 'ダッシュボードへ',
  'Not counted in overall progress': '全体の進捗には含まれません',
  'Collapse all': 'すべて折りたたむ',
  'Expand all': 'すべて展開',
  'Add platform': 'プラットフォームの追加',
  Manage: '管理',
  'Create a server API key': 'サーバー API キーを作成',
  'Add API key': 'API キーの追加',
  'Manage keys': 'キーの管理',
  'Add your first user': '最初のユーザーを追加',
  'Add user': 'ユーザーの追加',
  'Manage users': 'ユーザーの管理',
  'Create team': 'チームの作成',
  'Manage teams': 'チームの管理',
  'Create a database': 'データベースを作成',
  'Create database': 'データベースの作成',
  'Open databases': 'データベースを開く',
  'Define tables and load data': 'テーブルを定義してデータを読み込む',
  'Set up schema': 'スキーマの設定',
  'Create a bucket': 'バケットを作成',
  'Create bucket': 'バケットの作成',
  'Manage buckets': 'バケットの管理',
  'Upload a file': 'ファイルをアップロード',
  'Upload files': 'ファイルをアップロード',
  'Open storage': 'ストレージを開く',
  'Create a function': '関数を作成',
  'Create function': '関数の作成',
  'Manage functions': 'Functions の管理',
  'Ship a deployment': 'デプロイを実行',
  'Open deployments': 'デプロイを開く',
  'View function': '関数を表示',
  'Create a topic': 'トピックを作成',
  'Create topic': 'トピックの作成',
  'Manage topics': 'トピックの管理',
  'Add a provider': 'プロバイダーを追加',
  'Add provider': 'プロバイダーの追加',
  'Manage providers': 'プロバイダーの管理',
  'Create a site': 'サイトを作成',
  'Create site': 'サイトの作成',
  'Manage sites': 'サイトの管理',
  'Run a production deploy': '本番デプロイを実行',
  'View site': 'サイトを表示',
  // Onboarding: Init 5 products (Videos, Analytics, Monitors, Code review)
  'Upload video once and stream it everywhere, with adaptive renditions and captions.':
    '動画を一度アップロードするだけで、アダプティブなレンディションと字幕付きでどこにでも配信できます。',
  'Upload a video': '動画をアップロード',
  'Add a video file; Appwrite transcodes it into streaming renditions.':
    '動画ファイルを追加すると、Appwrite がストリーミング用のレンディションにトランスコードします。',
  'Upload video': '動画のアップロード',
  'Manage videos': '動画の管理',
  'Attach captions in any language so every viewer can follow along.':
    'どの言語の字幕も追加でき、すべての視聴者が内容を理解できます。',
  'Open videos': '動画を開く',
  'Play it in your app': 'アプリで再生',
  'Point your player at the HLS or DASH manifest to start streaming.':
    'プレーヤーに HLS または DASH のマニフェストを指定して、ストリーミングを開始します。',
  'Set up playback': '再生を設定',
  'See who visits your sites and apps, where they come from, and what they do.':
    'サイトやアプリの訪問者、流入元、行動を把握できます。',
  'Add a property': 'プロパティを追加',
  'Track a website, mobile app, or AI agent as its own property.':
    'Web サイト、モバイルアプリ、AI エージェントをそれぞれのプロパティとして計測します。',
  'Add property': 'プロパティの追加',
  'Manage properties': 'プロパティの管理',
  'Record your first visit': '最初の訪問を記録',
  'Turn on analytics for a site, or send page views and events from your app.':
    'サイトでアナリティクスを有効にするか、アプリからページビューとイベントを送信します。',
  'Start tracking': '計測を開始',
  'View traffic': 'トラフィックを表示',
  'Watch your endpoints and usage, and get alerted the moment something needs you.':
    'エンドポイントと使用量を監視し、対応が必要になった瞬間にアラートを受け取れます。',
  'Create a monitor': 'モニターを作成',
  'Check an endpoint, a domain, or a usage limit on a schedule.':
    'エンドポイント、ドメイン、使用量の上限をスケジュールに沿ってチェックします。',
  'Manage monitors': 'モニターの管理',
  'Get an AI review on every pull request, with findings that learn from your team.':
    'すべてのプルリクエストに AI レビューが付き、指摘はチームから学習します。',
  'Turn on code review': 'コードレビューを有効化',
  'Add a repository, and its next pull request gets a review.':
    'リポジトリを追加すると、次のプルリクエストからレビューされます。',
  'Manage repositories': 'リポジトリの管理',
  Observe: '監視',
  'Nice - you\\u2019re already moving.': '順調です。すでに進んでいます。',
  'You\\u2019re gaining steam - keep going.':
    '勢いが出てきました。このまま続けましょう。',
  'Momentum looks good from here.': 'ここからの勢いは良好です。',
  'Halfway there - and looking sharp.': '半分まで来ました。順調です。',
  'So close - you\\u2019re almost there.': 'あと少しです。もうすぐ完了です。',
  'Final stretch - finish strong.': '最後の仕上げです。力強く完了しましょう。',
  'Almost done - one last push.': 'もうすぐ完了です。あと一歩。',
  'Last lap - you\\u2019ve got this.': 'ラストスパートです。できます。',
  'Nice work - you\\u2019re all set to build.':
    'お疲れさまです。開発の準備が整いました。',
  'That\\u2019s the full tour. Go build.':
    'ツアーは完了です。開発を始めましょう。',
  // Imagine
  'Build something real': '本物を作る',
  'Describe what you want to build...': '作りたいものを説明...',
  'Send message': 'メッセージを送信',
  'Financial dashboard': '財務ダッシュボード',
  'Fitness tracker': 'フィットネストラッカー',
  'SaaS landing page': 'SaaS ランディングページ',
  'Visit Imagine.dev': 'Imagine.dev を訪問',
  'Sign in': 'サインイン',
  'Sign up': 'サインアップ',
  'Community projects': 'コミュニティプロジェクト',
  'View all': 'すべて表示',
  'Recipe manager': 'レシピマネージャー',
  'Task flow': 'タスクフロー',
  'Budget buddy': '予算管理',
  'Study notes': '学習ノート',
  'Imagine Logo': 'Imagine ロゴ',
  'You are signed in as': 'サインイン中:',
  'Sign out': 'サインアウト',
  'You are not signed in.': 'サインインしていません。',
  'Search rules...': 'ルールを検索...',
  'Search logs...': 'ログを検索...',
  'Create rule': 'ルールの作成',
  'Attack mode': '攻撃モード',
  'Turn on attack mode': '攻撃モードをオンにする',
  'Turn off attack mode': '攻撃モードをオフにする',
  'Turn on': 'オンにする',
  'Turn off': 'オフにする',
  'Attack mode is on': '攻撃モードがオンです',
  'Attack mode is off': '攻撃モードがオフです',
  'Failed to turn on attack mode': '攻撃モードをオンにできませんでした',
  'Failed to turn off attack mode': '攻撃モードをオフにできませんでした',
  'Challenge every visitor until you turn it off.':
    'オフにするまで、すべての訪問者をチャレンジします。',
  'Visitors must pass a challenge before they can continue.':
    '訪問者は続行する前にチャレンジを通過する必要があります。',
  'Bypass rules with a lower priority number still apply.':
    '優先度の数値がより小さいバイパスルールは引き続き適用されます。',
  'New requests will no longer be challenged by attack mode.':
    '新しいリクエストは攻撃モードではチャレンジされなくなります。',
  'Your other firewall rules stay in place.':
    '他のファイアウォールルールはそのまま残ります。',
  'Attack mode is on. Every visitor is challenged.':
    '攻撃モードがオンです。すべての訪問者がチャレンジされます。',
  'Apply as firewall rule': 'ファイアウォールルールとして適用',
  'No firewall rules': 'ファイアウォールルールがありません',
  'Configure rules': 'ルールを設定',
  'Rules that apply to this site appear here.':
    'このサイトに適用されるルールがここに表示されます。',
  'Rules that apply to this function appear here.':
    'この Function に適用されるルールがここに表示されます。',
  'No API firewall rules': 'API のファイアウォールルールがありません',
  'No function firewall rules':
    'Functions のファイアウォールルールがありません',
  'No site firewall rules': 'サイトのファイアウォールルールがありません',
  'Create a firewall rule for your project API to protect it from malicious requests.':
    '悪意のあるリクエストから保護するため、プロジェクト API 向けのファイアウォールルールを作成してください。',
  'Create a firewall rule scoped to a function to control how it handles requests.':
    'リクエストの扱いを制御するため、Function 向けのファイアウォールルールを作成してください。',
  'Create a firewall rule scoped to a site to control how it handles requests.':
    'リクエストの扱いを制御するため、サイト向けのファイアウォールルールを作成してください。',
  'Firewall rule scope': 'ファイアウォールルールの対象',
  'Firewall resource': 'ファイアウォールリソース',
  'Search resources...': 'リソースを検索...',
  'Showing first results. Refine your search to find more.':
    '最初の結果を表示しています。さらに見つけるには検索を絞り込んでください。',
  API: 'API',
  'Firewall protection': 'Firewall 保護',
  'Firewall is evaluating rules against incoming traffic for this project.':
    'このプロジェクトの受信トラフィックに対して Firewall がルールを評価しています。',
  'Enable Firewall to start evaluating rules against incoming traffic.':
    '受信トラフィックに対するルール評価を開始するには Firewall を有効にしてください。',
  'Firewall enabled': 'Firewall を有効にしました',
  'Firewall disabled': 'Firewall を無効にしました',
  'Failed to update firewall settings': 'Firewall 設定の更新に失敗しました',
  "You don't have permission to update firewall settings.":
    'Firewall 設定を更新する権限がありません。',
  'Applies to': '適用先',
  'Project-wide': 'プロジェクト全体',
  'All requests': 'すべてのリクエスト',
  Deny: '拒否',
  Bypass: 'バイパス',
  'Rate limit': 'レート制限',
  Denied: '拒否済み',
  Bypassed: 'バイパス済み',
  Passed: '通過',
  'Rate limited': 'レート制限済み',
  Redirected: 'リダイレクト済み',
  'Define how Firewall should handle matching requests for this project.':
    'このプロジェクトで一致するリクエストを Firewall がどう扱うかを定義します。',
  'e.g., Deny suspicious IPs': '例: 不審な IP を拒否',
  'Reject matching requests before they reach your project.':
    '一致するリクエストをプロジェクト到達前に拒否します。',
  'Skip remaining firewall checks for matching requests.':
    '一致するリクエストの残りの Firewall チェックをスキップします。',
  'Throttle matching requests that exceed a request quota.':
    'リクエスト上限を超えた一致リクエストを制限します。',
  'Send matching requests to another location.':
    '一致するリクエストを別の場所へ送信します。',
  'Challenge matching requests before allowing them through.':
    '一致するリクエストを通過させる前にチャレンジします。',
  'Lower numbers are evaluated first.': '数値が小さいほど先に評価されます。',
  'A rule with priority 10 is stronger than one with priority 100.':
    '優先度 10 のルールは、優先度 100 のルールより先に適用されます。',
  'Function ID': 'Function ID',
  'Site ID': 'サイト ID',
  'Request limit': 'リクエスト上限',
  'Interval (seconds)': '間隔 (秒)',
  'Fixed window': '固定ウィンドウ',
  'Sliding window': 'スライディングウィンドウ',
  'Token bucket': 'トークンバケット',
  'Max bucket size': 'バケットの最大サイズ',
  'The largest burst allowed. Defaults to the request limit when left unset.':
    '許可される最大バースト。未設定の場合はリクエスト上限が既定値になります。',
  'Rate limit strategy illustration': 'レート制限戦略の図',
  'first request': '最初のリクエスト',
  per: '/',
  'each request takes one token': 'リクエストごとにトークン1つ消費',
  'Windows align to the clock. Rate limit resets for everyone when the next time interval starts.':
    'ウィンドウは時計に揃えられます。次の時間間隔が始まると、全員のレート制限がリセットされます。',
  "Windows align to the user. Helps prevent traffic spikes since the reset doesn't occur for all users at the same time.":
    'ウィンドウはユーザーに揃えられます。リセットが全ユーザーで同時に発生しないため、トラフィックの急増を防ぎやすくなります。',
  'Windows align to human behaviour. Allows accumulated short bursts, and refills for sustained pace.':
    'ウィンドウは人間の行動に揃えられます。蓄積された短いバーストを許可し、持続的なペースに向けて補充されます。',
  'Redirect location': 'リダイレクト先',
  'Wrong guesses allowed': '許可する誤入力回数',
  '1 to 100 per visitor network.': '訪問者のネットワークごとに 1〜100 回。',
  'Counted over (seconds)': '集計期間 (秒)',
  '60 (1 minute) to 86400 (24 hours).': '60 (1 分) 〜 86400 (24 時間)。',
  '{count} guesses / {window}': '{window} あたり {count} 回',
  '1 guess / {window}': '{window} あたり 1 回',
  '{count} min': '{count} 分',
  '{count} h': '{count} 時間',
  '{count} sec': '{count} 秒',
  'Challenge type': 'チャレンジの種類',
  'Password challenges apply to sites and functions only.':
    'パスワードチャレンジはサイトと関数にのみ適用されます。',
  'Use 8 to 256 bytes. Some characters, like emoji or non-Latin letters, take more than one byte.':
    '8〜256 バイトで入力してください。絵文字や日本語などの文字は 1 文字で複数バイトになります。',
  'Visitors must enter this password before they can continue.':
    '訪問者は続行する前にこのパスワードを入力する必要があります。',
  'Match requests when all conditions are true.':
    'すべての条件が真のときにリクエストに一致します。',
  'Add condition': '条件を追加',
  'Remove condition': '条件を削除',
  'Select method': 'メソッドを選択',
  'e.g. curl/8.0': '例: curl/8.0',
  'Key, e.g. token': 'キー (例: token)',
  'Key, e.g. x-custom-header': 'キー (例: x-custom-header)',
  'e.g. 203.0.113.10': '例: 203.0.113.10',
  'e.g. 203.0.113.10 or CIDR range 203.0.113.0/24':
    '例: 203.0.113.10 または CIDR 範囲 203.0.113.0/24',
  If: 'If',
  Then: 'Then',
  And: 'And',
  'Choose which traffic this rule should evaluate.':
    'このルールが評価するトラフィックを選択してください。',
  'All API requests for this project':
    'このプロジェクトのすべての API リクエスト',
  'Requests to a specific function': '特定の Function へのリクエスト',
  'Requests to a specific site': '特定のサイトへのリクエスト',
  'Select function': 'Function を選択',
  'Select site': 'サイトを選択',
  Equals: '等しい',
  'Not equal': '等しくない',
  Contains: '含む',
  equals: '等しい',
  'does not equal': '等しくない',
  contains: '含む',
  'Firewall rule created': 'Firewall ルールを作成しました',
  'Failed to create firewall rule': 'Firewall ルールの作成に失敗しました',
  'Firewall rule updated': 'Firewall ルールを更新しました',
  'Failed to update firewall rule': 'Firewall ルールの更新に失敗しました',
  'Firewall rule deleted': 'Firewall ルールを削除しました',
  'Failed to delete firewall rule': 'Firewall ルールの削除に失敗しました',
  'Firewall rule disabled': 'Firewall ルールを無効にしました',
  'Firewall rule enabled': 'Firewall ルールを有効にしました',
  'Enable rule': 'ルールを有効化',
  'Disable rule': 'ルールを無効化',
  'Rule ID copied': 'ルール ID をコピーしました',
  'Rule name copied': 'ルール名をコピーしました',
  'Link copied': 'リンクをコピーしました',
  'Copied as JSON': 'JSON としてコピーしました',
  'Failed to copy': 'コピーに失敗しました',
  'Traffic overview': 'トラフィック概要',
  'Request volume and Firewall actions over the selected period.':
    '選択した期間のリクエスト量と Firewall アクションです。',
  'Mock traffic behavior matching your Firewall rules. Live metrics will replace this soon.':
    'Firewall ルールに対応するモックのトラフィック動作です。まもなくライブ指標に置き換わります。',
  'Estimated impact': '推定インパクト',
  'Mock estimate of requests this rule would match over the last 24 hours.':
    'このルールが過去 24 時間に一致したであろうリクエスト数のモック推定です。',
  'Estimated requests this rule would match over the last 24 hours.':
    'このルールが過去 24 時間に一致したであろうリクエスト数の推定です。',
  'Estimated requests this rule would match during the selected period.':
    '選択した期間にこのルールが一致したと推定されるリクエスト数です。',
  'No traffic data for this period': 'この期間のトラフィックデータはありません',
  'Matched requests': '一致リクエスト',
  'Share of traffic': 'トラフィック比率',
  'Total traffic': '総トラフィック',
  'Matched by rule': 'ルールで一致',
  'Add conditions to narrow which requests this rule matches.':
    '条件を追加して、このルールが一致するリクエストを絞り込みます。',
  'Matching estimate updates as you refine conditions.':
    '条件を調整すると一致の推定が更新されます。',
  'Deny rate': '拒否率',
  'Traffic broken down by Firewall action':
    'Firewall アクション別のトラフィック',
  'Top denied IPs': '拒否数上位の IP',
  'IP addresses with the most denied requests':
    '拒否されたリクエストが最も多い IP アドレス',
  'No denied IPs in this period': 'この期間に拒否された IP はありません',
  'Top denied countries': '拒否数上位の国',
  'Countries with the most denied requests': '拒否されたリクエストが最も多い国',
  'No denied countries in this period': 'この期間に拒否された国はありません',
  'Requests throttled by rate limit rules':
    'レート制限ルールで制限されたリクエスト',
  'Requests sent to a redirect location': 'リダイレクト先へ送られたリクエスト',
  'Bypass share': 'バイパス比率',
  'Share of traffic allowed past remaining rules':
    '残りのルールを通過したトラフィックの割合',
  'Request logs': 'リクエストログ',
  'Mock Firewall decisions for recent requests. Live logs will replace this soon.':
    '最近のリクエストに対する Firewall 判定のモックです。まもなくライブログに置き換わります。',
  'No firewall logs': 'Firewall ログがありません',
  'Try adjusting or clearing filters':
    'フィルタを調整またはクリアしてみてください',
  'Unknown rule': '不明なルール',
  'Last Triggered': '最終トリガー',
  'IP:': 'IP:',
  'Path:': 'パス:',
  'Country:': '国:',
  'Rate limit:': 'レート制限:',
  'OTP abuse protection': 'OTP の不正利用対策',
  'Regional compliance': '地域コンプライアンス',
  'Scraping prevention': 'スクレイピング対策',
  'Block API from countries': '国別に API をブロック',
  'Deny all project API traffic from selected countries.':
    '選択した国からのプロジェクト API トラフィックをすべて拒否します。',
  'Allow API only from countries': '選択した国からのみ API を許可',
  'Deny project API traffic outside selected countries.':
    '選択した国以外からのプロジェクト API トラフィックを拒否します。',
  'Rate limit project API': 'プロジェクト API のレート制限',
  'Cap total REST API requests per IP to slow bulk scraping.':
    'IP ごとの REST API リクエスト上限で大量スクレイピングを抑えます。',
  'Rate limit database API': 'データベース API のレート制限',
  'Cap TablesDB list and read traffic per IP to protect against data scraping.':
    'IP ごとに TablesDB の list/read トラフィックを上限設定し、データスクレイピングから保護します。',
  'Block hosting provider traffic': 'ホスティング事業者トラフィックをブロック',
  'Deny API requests from hosting provider networks.':
    'ホスティング事業者ネットワークからの API リクエストを拒否します。',
  'Add-on required': 'アドオンが必要',
  'Set a per-IP request quota for matching API traffic. Review the impact preview before tightening limits.':
    '一致する API トラフィックに IP ごとのリクエスト上限を設定します。制限を厳しくする前に影響プレビューを確認してください。',
  'Created from a scraping prevention preset. Review traffic in the impact preview before tightening limits.':
    'スクレイピング対策プリセットから作成されました。制限を厳しくする前に影響プレビューでトラフィックを確認してください。',
  'Creates one deny rule. Denies traffic when the country is not in your allow list. Unresolved geo is allowed.':
    '拒否ルールを 1 件作成します。許可リストにない国からのトラフィックを拒否します。未解決の geo は許可されます。',
  'Creates one deny rule per country. Matching API requests receive a 403 response.':
    '国ごとに拒否ルールを 1 件作成します。一致する API リクエストは 403 を返します。',
  'Block API': 'API をブロック',
  'Enable the Premium Geo DB addon for this project to use connection and ISP conditions in firewall rules.':
    '接続および ISP 条件を Firewall ルールで使うには、このプロジェクトで Premium Geo DB アドオンを有効にしてください。',
  'Created from a scraping prevention preset. Requires Premium Geo DB.':
    'スクレイピング対策プリセットから作成されました。Premium Geo DB が必要です。',
  'Block network traffic': 'ネットワークトラフィックをブロック',
  'Last 24 hours of project API traffic that matches these conditions.':
    'これらの条件に一致するプロジェクト API トラフィックの直近 24 時間です。',
  'Last 24 hours. Combined estimate for every rule this preset will create.':
    '直近 24 時間。このプリセットが作成するすべてのルールの合算見積もりです。',
  'Select options above to preview matched traffic.':
    '一致するトラフィックをプレビューするには、上でオプションを選択してください。',
  'Preview is approximate when multiple rules will be created. Total impact may be higher.':
    '複数ルールが作成される場合、プレビューは概算です。合計への影響はこれより大きい場合があります。',
  'This preset uses conditions that cannot be estimated from usage logs.':
    'このプリセットは使用ログから推定できない条件を使います。',
  'Too many conditions to estimate from usage logs for this preview.':
    'このプレビューでは使用ログから推定できる条件数を超えています。',
  'Cap SMS OTP token requests per IP address.':
    'IP アドレスごとに SMS OTP トークンリクエストを上限設定します。',
  'Cap email OTP token requests per IP address.':
    'IP アドレスごとに Email OTP トークンリクエストを上限設定します。',
  'Slow brute-force attempts on phone OTP verification.':
    'Phone OTP 検証への総当たり攻撃を遅らせます。',
  'Slow brute-force attempts on email OTP verification.':
    'Email OTP 検証への総当たり攻撃を遅らせます。',
  'Deny OTP traffic from selected countries.':
    '選択した国からの OTP トラフィックを拒否します。',
  'Deny OTP traffic outside selected countries.':
    '選択した国以外からの OTP トラフィックを拒否します。',
  'Rate limit phone OTP send': 'Phone OTP 送信のレート制限',
  'Rate limit email OTP send': 'Email OTP 送信のレート制限',
  'Rate limit phone OTP verification': 'Phone OTP 検証のレート制限',
  'Rate limit email OTP verification': 'Email OTP 検証のレート制限',
  'Block OTP from countries': '国別に OTP をブロック',
  'Allow OTP only from countries': '選択した国からのみ OTP を許可',
  'Rate limit OTP': 'OTP のレート制限',
  'Set a per-IP request quota for matching OTP traffic. Review traffic after creating the rule.':
    '一致する OTP トラフィックに IP ごとのリクエスト上限を設定します。ルール作成後にトラフィックを確認してください。',
  'Request limit and interval must be greater than zero.':
    'リクエスト上限と間隔は 0 より大きくしてください。',
  Interval: '間隔',
  'Maximum window is 24 hours.': 'ウィンドウの最大は 24 時間です。',
  'Interval must be between 1 second and 24 hours.':
    '間隔は 1 秒から 24 時間の範囲で指定してください。',
  'Created from an OTP protection preset. Adjust limits using the impact preview on future edits.':
    'OTP 保護プリセットから作成されました。今後の編集では影響プレビューで上限を調整してください。',
  'Rate limit OTP send': 'OTP 送信のレート制限',
  'Rate limit OTP verification': 'OTP 検証のレート制限',
  'Cap phone and email OTP token requests per IP address.':
    'IP アドレスごとに Phone/Email OTP トークンリクエストを上限設定します。',
  'Slow brute-force attempts on phone and email OTP verification.':
    'Phone/Email OTP 検証への総当たり攻撃を遅らせます。',
  'OTP send (phone and email)': 'OTP 送信 (Phone/Email)',
  'OTP verification (phone and email)': 'OTP 検証 (Phone/Email)',
  'Select at least one channel (phone or email).':
    'Phone または Email のいずれか 1 つ以上を選択してください。',
  'Select at least one OTP step (send or verification).':
    'OTP の送信または検証のいずれか 1 つ以上を選択してください。',
  'Cap phone and email OTP send and verification per IP address.':
    'IP アドレスごとに Phone/Email の OTP 送信と検証を上限設定します。',
  Steps: 'ステップ',
  'OTP send': 'OTP 送信',
  'OTP verification': 'OTP 検証',
  'Select at least one channel and step (phone, email, send, or verification).':
    'Phone、Email、送信、検証のいずれか 1 つ以上を選択してください。',
  'Select at least one OTP flow.': 'OTP フローを 1 つ以上選択してください。',
  'Select at least one country.': '国を 1 つ以上選択してください。',
  'Apply to': '適用先',
  'Phone OTP send': 'Phone OTP 送信',
  'Email OTP send': 'Email OTP 送信',
  'Phone OTP verification': 'Phone OTP 検証',
  'Email OTP verification': 'Email OTP 検証',
  'Add a country': '国を追加',
  'Country OTP restriction': 'OTP の国別制限',
  'Creates one deny rule per selected flow. Denies traffic when the country is not in your allow list. Unresolved geo is allowed.':
    '選択したフローごとに拒否ルールを 1 つ作成します。許可リストにない国からのトラフィックを拒否します。未解決の geo は許可されます。',
  'Last 24 hours of API traffic that would be denied because it is not from an allowed country.':
    '許可国以外からの、拒否される API トラフィックの直近 24 時間です。',
  'Last 24 hours of API traffic from selected countries that would be denied.':
    '選択した国からの、拒否される API トラフィックの直近 24 時間です。',
  'Requests that would be denied': '拒否されるリクエスト',
  'Creates one deny rule per country and flow. Matching OTP requests receive a 403 response.':
    '国とフローの組み合わせごとに拒否ルールを 1 つ作成します。一致する OTP リクエストは 403 を返します。',
  'Allow only selected countries': '選択した国のみ許可',
  'firewall rules created': 'ファイアウォールルールを作成しました',
  'Create rules': 'ルールを作成',
  'Create firewall rule': 'ファイアウォールルールの作成',
  'Rule name': 'ルール名',
  'e.g., Block suspicious IPs': '例: 不審な IP をブロック',
  'IP Address (optional)': 'IP アドレス (任意)',
  'Path (optional)': 'パス (任意)',
  'HTTP Method (optional)': 'HTTP メソッド (任意)',
  'Any method': 'すべてのメソッド',
  'Country (optional)': '国 (任意)',
  'Rate limiting': 'レート制限',
  'Limit requests per time window': '時間枠あたりのリクエスト数を制限',
  'Window (seconds)': 'ウィンドウ (秒)',
  'Rule will be active immediately': 'ルールはすぐに有効になります',
  'Update firewall rule': 'ファイアウォールルールの更新',
  'Update rule': 'ルールの更新',
  'Delete firewall rule': 'ファイアウォールルールの削除',
  'vs last period': '前期比',
  'No analytics data': '分析データがありません',
  'Total requests': 'リクエスト合計',
  'Block rate': 'ブロック率',
  'Challenge solves': 'Challenge 解決数',
  'Avg solve time': '平均解決時間',
  solved: '解決済み',
  'Request activity over time': '経時的なリクエストアクティビティ',
  'Top blocked IPs': 'ブロック数上位の IP',
  'No blocked IPs in this period': 'この期間にブロックされた IP はありません',
  'Top blocked countries': 'ブロック数上位の国',
  'No blocked countries in this period':
    'この期間にブロックされた国はありません',
  'All actions': 'すべてのアクション',
  'All rules': 'すべてのルール',
  'No logs found': 'ログが見つかりません',
  'IP Address': 'IP アドレス',
  'No distribution apps yet': 'Distribution アプリがまだありません',
  'Search apps...': 'アプリを検索...',
  'Create app': 'アプリの作成',
  'Loading apps...': 'アプリを読み込み中...',
  'In review': 'レビュー中',
  'Distribution app created': 'Distribution アプリを作成しました',
  'Failed to create distribution app':
    'Distribution アプリの作成に失敗しました',
  'Create distribution app': 'Distribution アプリの作成',
  'My app': 'マイアプリ',
  'Identifier (optional)': '識別子 (任意)',
  'Creating...': '作成中...',
  'App not found': 'アプリが見つかりません',
  'Back to Distribution': 'Distribution に戻る',
  'Default track': 'デフォルトトラック',
  'Auto submit': '自動送信',
  'Loading builds...': 'ビルドを読み込み中...',
  'No builds yet': 'ビルドがまだありません',
  'Loading submissions...': '送信を読み込み中...',
  'No submissions yet': '送信がまだありません',
  'IP address': 'IP アドレス',
  'Loading activities': 'アクティビティを読み込み中',
  'Activity log not found or unavailable.':
    'アクティビティログが見つからないか、利用できません。',
  '1 hour': '1 時間',
  '30 days': '30 日',
  'Activity retention': 'アクティビティ保持',
  'Limited activity history': '制限されたアクティビティ履歴',
  'of activity history.': 'のアクティビティ履歴。',
  'of activity history. Upgrade for longer retention.':
    'のアクティビティ履歴。より長い保持期間にアップグレードしてください。',
  '1 day': '1 日',
  'Open activity details': 'アクティビティの詳細を開く',
  'View event': 'イベントを表示',
  Reason: '理由',
  'Logged in': 'ログイン',
  'Logged out': 'ログアウト',
  'Project key': 'プロジェクトキー',
  'Account key': 'アカウントキー',
  'Org key': '組織キー',
  'Project API key': 'プロジェクト API キー',
  'Account API key': 'アカウント API キー',
  'Partners API key': 'パートナー API キー',
  'No activities yet': 'アクティビティがまだありません',
  'Failed to load activity': 'アクティビティの読み込みに失敗しました',
  "We couldn't retrieve activity logs. This might be a temporary issue. Please try again.":
    'アクティビティログを取得できませんでした。一時的な問題の可能性があります。再試行してください。',
  'Activity log': 'アクティビティログ',
  'Details for activity': 'アクティビティの詳細',
  'Copy link to this activity': 'このアクティビティへのリンクをコピー',
  'Link to this activity copied':
    'このアクティビティへのリンクをコピーしました',
  'Could not copy link': 'リンクをコピーできませんでした',
  'Actor ID': 'アクター ID',
  'Actor email': 'アクターのメール',
  'Actor type': 'アクタータイプ',
  'Via MCP': 'MCP 経由',
  'Via CLI': 'CLI 経由',
  'No matching activities on this page':
    'このページに一致するアクティビティはありません',
  Identity: 'アイデンティティ',
  Topic: 'トピック',
  Token: 'トークン',
  Labels: 'ラベル',
  'Mock phone': 'モック電話',
  'Email template': 'メールテンプレート',
  'Analytics property': 'アナリティクスプロパティ',
  'Affiliate link': 'アフィリエイトリンク',
  'Affiliate reward': 'アフィリエイト報酬',
  'Backup archive': 'バックアップアーカイブ',
  'Backup policy': 'バックアップポリシー',
  'Dedicated backup': '専用バックアップ',
  'Dedicated restoration': '専用リストア',
  'Git installation': 'Git インストール',
  Membership: 'メンバーシップ',
  'Organization API key': '組織 API キー',
  Restoration: 'リストア',
  Threat: '脅威',
  Cache: 'キャッシュ',
  'Resource type (API)': 'リソースタイプ (API)',
  'Resource path': 'リソースパス',
  'Resource parent': 'リソース親',
  'Request context': 'リクエストコンテキスト',
  'User agent': 'ユーザーエージェント',
  'Client & device': 'クライアントとデバイス',
  'Operating system': 'オペレーティングシステム',
  'Project ID': 'プロジェクト ID',
  'Team ID': 'チーム ID',
  'Event ID': 'イベント ID',
  'Raw payload': '生ペイロード',
  'Location unknown': '場所不明',
  'Recent Activity': '最近のアクティビティ',
  'Copy link': 'リンクをコピー',
  'Open in new tab': '新しいタブで開く',
  'Open in new window': '新しいウィンドウで開く',
  'Mock data': 'モックデータ',
  'Volume by resource': 'リソース別ボリューム',
  'Hide volume chart': 'ボリュームチャートを非表示',
  'Show volume chart': 'ボリュームチャートを表示',
  'No data for this date range': 'この日付範囲のデータがありません',
  'Drag on the chart to select a date range':
    'チャート上をドラッグして日付範囲を選択',
  'Filter activities by': 'アクティビティのフィルター',
  // Analytics
  'Linked to Appwrite Sites deployment': 'Appwrite Sites デプロイにリンク済み',
  'Search websites...': 'ウェブサイトを検索...',
  'Add Website': 'ウェブサイトの追加',
  'No data yet': 'データがまだありません',
  'Waiting for first visitor': '最初の訪問者を待機中',
  'No websites yet': 'ウェブサイトがまだありません',
  'Page Views': 'ページビュー',
  'Avg. Duration': '平均滞在時間',
  'Bounce Rate': '直帰率',
  'Last Activity': '最終アクティビティ',
  'active visitors': 'アクティブな訪問者',
  'Traffic composition': 'トラフィック構成',
  'AI agents': 'AI エージェント',
  'AI discovery impact': 'AI 発見の影響',
  'Traffic sources': 'トラフィックソース',
  'Organic Search': 'オーガニック検索',
  'Top Pages': '上位ページ',
  'Entry Pages': 'エントリーページ',
  'Exit Pages': '退出ページ',
  'Operating Systems': 'オペレーティングシステム',
  'Peak hours': 'ピーク時間',
  'Visitor types': '訪問者タイプ',
  'New visitors': '新規訪問者',
  'Returning visitors': 'リピーター',
  'Unique visitors': 'ユニーク訪問者',
  'Total visitors': '訪問者合計',
  'Page views': 'ページビュー',
  'Pages per visit': '訪問あたりのページ数',
  'Bounce rate': '直帰率',
  'Visit duration': '訪問時間',
  'Hide this report': 'このレポートを非表示',
  'Set up goals': 'ゴールの設定',
  'Settings content will be displayed here.': '設定内容がここに表示されます。',
  'Show less': '表示を減らす',
  'Show more': 'もっと表示',
  'Select date range': '日付範囲を選択',
  'Start time': '開始時刻',
  'End time': '終了時刻',
  'Quick select': 'クイック選択',
  'Last hour': '過去 1 時間',
  'Last 6 hours': '過去 6 時間',
  'Last 24 hours': '過去 24 時間',
  'Last 7 days': '過去 7 日',
  'Last 30 days': '過去 30 日',
  'To date': '期間累計',
  'Week to date': '週初から今日まで',
  'Month to date': '月初から今日まで',
  'Longer periods': '長期間',
  'Last 90 days': '過去 90 日',
  'Last 12 months': '過去 12 か月',
  'All time': '全期間',
  'No comparison': '比較なし',
  'Show only current period': '現在の期間のみ表示',
  'Previous period': '前期間',
  'Same length period before': '同じ長さの前期間',
  'Previous year': '前年',
  'Same dates, previous year': '前年の同じ日付',
  'Same period last year': '昨年同期',
  'Same dates, one year ago': '1 年前の同じ日付',

  // Analytics properties
  Property: 'プロパティ',
  properties: 'プロパティ',
  'Property ID': 'プロパティ ID',
  'No properties yet': 'プロパティがまだありません',
  'Create your first property to start tracking analytics for a website or app':
    '最初のプロパティを作成して、ウェブサイトやアプリのアナリティクス計測を開始しましょう',
  'Search properties...': 'プロパティを検索...',
  'Create property': 'プロパティを作成',
  'Property created': 'プロパティを作成しました',
  'Failed to create property': 'プロパティの作成に失敗しました',
  'Property not found': 'プロパティが見つかりません',
  'This analytics property no longer exists.':
    'このアナリティクスプロパティは存在しません。',
  'Track a website or application. Daily boundaries use your current timezone.':
    'ウェブサイトまたはアプリケーションを計測します。日次の区切りには現在のタイムゾーンを使用します。',
  'Enter property name': 'プロパティ名を入力',
  'Optional for native apps.': 'ネイティブアプリの場合は任意です。',
  'example.com': 'example.com',
  "You don't have permission to create analytics properties.":
    'アナリティクスプロパティを作成する権限がありません。',
  'Could not load analytics properties':
    'アナリティクスプロパティを読み込めませんでした',
  'Could not load analytics data': 'アナリティクスデータを読み込めませんでした',
  'Something went wrong': '問題が発生しました',
  'No domain': 'ドメインなし',
  'Tracking is disabled': '計測が無効です',
  Tracking: '計測',
  'Public stats': '統計の公開',
  Private: '非公開',
  'Allowed origins': '許可するオリジン',
  'Configuration for this property. These values are read-only in the Console.':
    'このプロパティの設定です。これらの値はコンソールでは読み取り専用です。',
  Pageviews: 'ページビュー',
  'Views per visit': '訪問あたりのビュー数',
  'Scroll depth': 'スクロール深度',
  Engagement: 'エンゲージメント',
  Count: '件数',
  'Distinct events recorded in the selected range':
    '選択した期間に記録された個別のイベント',
  'No events recorded in this range':
    'この期間に記録されたイベントはありません',
  'Data appears once the property receives its first event.':
    'プロパティが最初のイベントを受信すると、データが表示されます。',
  'Custom range': 'カスタム期間',

  // Analytics property settings
  'Property name': 'プロパティ名',
  "Update this property's display name.":
    'このプロパティの表示名を更新します。',
  'Name updated': '名前を更新しました',
  'Property details': 'プロパティの詳細',
  'Control whether this property accepts events.':
    'このプロパティがイベントを受け付けるかどうかを設定します。',
  'Tracking enabled': '計測を有効にしました',
  'Tracking disabled': '計測を無効にしました',
  'Browser versions': 'ブラウザのバージョン',
  'OS versions': 'OS のバージョン',
  Versions: 'バージョン',
  'Browser version': 'ブラウザのバージョン',
  'OS version': 'OS のバージョン',
  'Identified users, ranked by visitors': '識別されたユーザー (訪問者数順)',
  'No identified users in this range': 'この期間に識別されたユーザーはいません',
  'Event properties': 'イベントの属性',
  'Models and tools': 'モデルとツール',
  'Calls by model and by tool': 'モデル別・ツール別の呼び出し数',
  'No calls in this range': 'この期間の呼び出しはありません',
  'Installs and push': 'インストールとプッシュ',
  'Installs, updates and push notifications from the tracking SDK':
    '計測 SDK によるインストール、アップデート、プッシュ通知',
  'No installs tracked yet': 'まだインストールは計測されていません',
  'Add the latest tracking SDK to your app to count installs, updates and push notifications.':
    '最新の計測 SDK をアプリに追加すると、インストール、アップデート、プッシュ通知を計測できます。',
  'Add the tracking SDK': '計測 SDK を追加',
  Installs: 'インストール',
  Updates: 'アップデート',
  'Push received': 'プッシュ受信',
  'Push opened': 'プッシュ開封',
  'Push opened by message': 'メッセージ別のプッシュ開封',
  'No opened pushes with a message ID in this range':
    'この期間にメッセージ ID 付きで開封されたプッシュはありません',
  'Values of the props sent with your events':
    'イベントと一緒に送信された props の値',
  'No event props in this range': 'この期間にイベントの props はありません',
  'Not available with this filter': 'このフィルターでは利用できません',
  'User identification': 'ユーザーの識別',
  'Identify signed-in users': 'サインイン中のユーザーを識別する',
  'User identification enabled': 'ユーザーの識別を有効にしました',
  'User identification disabled': 'ユーザーの識別を無効にしました',
  'Distinct identified users. Only events that carry a user ID are counted; anonymous visitors are left out.':
    '識別されたユーザーの数 (重複なし)。ユーザー ID を含むイベントのみを数え、匿名の訪問者は含みません。',
  "Record the signed-in user's ID on events sent from a client session, so you can count and break down traffic by user. Anonymous visitors aren't affected. IDs are your project's user IDs, never emails or names. Turn this on only if your privacy policy covers linking analytics to user accounts.":
    'クライアントセッションから送信されたイベントに、サインイン中のユーザーの ID を記録します。これにより、ユーザー単位でトラフィックを集計・内訳表示できます。匿名の訪問者には影響しません。ID はプロジェクトのユーザー ID で、メールアドレスや名前は記録されません。プライバシーポリシーでアナリティクスとユーザーアカウントの紐付けを扱っている場合にのみ有効にしてください。',
  'Tracking is enabled': '計測は有効です',
  'Primary domain being tracked. May be empty for mobile and agent properties.':
    '計測対象の主要ドメインです。モバイルとエージェントのプロパティでは空欄でもかまいません。',
  'Domain updated': 'ドメインを更新しました',
  'Type updated': 'タイプを更新しました',
  'Only changes which panels the dashboard shows.':
    'ダッシュボードに表示するパネルだけが変わります。',
  'Origins allowed to send tracking events. Use * to allow all origins.':
    '計測イベントの送信を許可するオリジンです。* を指定するとすべてのオリジンを許可します。',
  'https://example.com': 'https://example.com',
  'Allowed origins updated': '許可するオリジンを更新しました',
  'Delete property': 'プロパティを削除',
  'Property deleted': 'プロパティを削除しました',
  'Type the property name to confirm':
    '確認のためプロパティ名を入力してください',
  'Permanently delete this property and every event and session collected for it. This action cannot be undone.':
    'このプロパティと、収集されたすべてのイベントおよびセッションを完全に削除します。この操作は取り消せません。',
  'This permanently deletes the property and every event and session collected for it. This action cannot be undone.':
    'プロパティと、収集されたすべてのイベントおよびセッションが完全に削除されます。この操作は取り消せません。',

  // Analytics add-property wizard and integration snippets
  'Add analytics property': 'アナリティクスプロパティを追加',
  'Add another property': '別のプロパティを追加',
  'Create and continue': '作成して続行',
  'Pick where you are tracking from. You can change this later.':
    'どこから計測するかを選択します。後から変更できます。',
  'Pick where you are tracking from.': 'どこから計測するかを選択します。',
  'Name and domain for the site or app.':
    'サイトまたはアプリの名前とドメイン。',
  'Install tracking': '計測を導入',
  'No events in the last 24 hours': '過去24時間にイベントがありません',
  'Tracking may not be installed yet, or it stopped sending. Add the snippet to your app and load a page.':
    '計測がまだ導入されていないか、送信が止まっています。スニペットをアプリに追加してページを読み込んでください。',
  'Tracking is live': '計測は稼働中です',
  'Listening for events': 'イベントを待っています',
  'Latest event': '最新のイベント',
  "Events go through a small proxy on your own domain, so ad blockers don't drop them.":
    'イベントは自社ドメイン上の小さなプロキシを経由するため、広告ブロッカーに止められません。',
  'Choose it when many visitors use ad blockers. It needs a server route and an API key.':
    '広告ブロッカーを使う訪問者が多い場合に選択してください。サーバーのルートと API キーが必要です。',
  'Ad blockers': '広告ブロッカー',
  'Ad blockers can stop requests to analytics services, so some visits are never counted. Serving tracking from a domain you own recovers most of them.':
    '広告ブロッカーはアナリティクスサービスへのリクエストを止めることがあり、一部の訪問はカウントされません。自社ドメインからトラッキングを配信すると、その大半を取り戻せます。',
  'Custom domain': 'カスタムドメイン',
  'Serve the Appwrite API on your own domain and use it as the endpoint in your tracking code. Visitor locations stay accurate with no extra setup.':
    'Appwrite の API を自社ドメインで提供し、トラッキングコードのエンドポイントとして使用します。追加の設定なしで訪問者の地域は正確に保たれます。',
  'Forward events through a small proxy on your site. Requests never leave your domain, so it holds up best against blocking.':
    'サイト上の小さなプロキシ経由でイベントを転送します。リクエストが自社ドメインの外に出ないため、ブロックに最も強い方法です。',
  'Set up proxy': 'プロキシを設定',
  'Identifiers and timestamps for this property.':
    'このプロパティの識別子とタイムスタンプ。',
  'Property ID:': 'プロパティ ID:',
  'Events are reaching Appwrite.': 'イベントが Appwrite に届いています。',
  'Install the code and load a page. Checks every few seconds.':
    'コードを導入してページを読み込んでください。数秒ごとに確認します。',
  'Prompt copied': 'プロンプトをコピーしました',
  'Could not copy to clipboard': 'クリップボードにコピーできませんでした',
  'Add the snippet, then wait for the first event.':
    'スニペットを追加し、最初のイベントを待ちます。',
  'Daily totals are bucketed in UTC. You can change every value later in settings.':
    '日次の集計は UTC で区切られます。すべての値は後から設定で変更できます。',
  'Add tracking to your app': 'アプリに計測を追加',
  'Add tracking to your site or app to start collecting events.':
    'サイトやアプリに計測を追加して、イベントの収集を開始します。',
  'Add this to your app, then load a page so the first event reaches Appwrite.':
    'アプリに追加してページを読み込むと、最初のイベントが Appwrite に届きます。',
  'Verify the first event': '最初のイベントを確認',
  'Waiting for the first event from your site…':
    'サイトからの最初のイベントを待っています…',
  'Event received': 'イベントを受信しました',
  'Your site sends events to the analytics endpoint using this property ID.':
    'サイトはこのプロパティ ID を使ってアナリティクスのエンドポイントにイベントを送信します。',
  'Keep this tab open and load a page on your site. Events usually appear within a few seconds.':
    'このタブを開いたままサイトのページを読み込んでください。イベントは通常数秒で表示されます。',
  'Loading property...': 'プロパティを読み込んでいます...',
  'Do Not Track is respected by default. Pass { respectDoNotTrack: false } to the constructor options to opt out. Automatic events are named pageview, outbound_link, file_download, scroll_depth and engagement_time.':
    'Do Not Track はデフォルトで尊重されます。無効にするにはコンストラクタのオプションに { respectDoNotTrack: false } を渡します。自動イベントの名前は pageview、outbound_link、file_download、scroll_depth、engagement_time です。',
  'Automatic events are named first_open, app_updated, screen_view, app_backgrounded and app_foregrounded.':
    '自動イベントの名前は first_open、app_updated、screen_view、app_backgrounded、app_foregrounded です。',
  'Requires react-native-appwrite 3.3.0 or later. Automatic events are named first_open, app_updated, screen_view, app_backgrounded and app_foregrounded. app_updated needs a development build, not Expo Go.':
    'react-native-appwrite 3.3.0 以降が必要です。自動イベントの名前は first_open、app_updated、screen_view、app_backgrounded、app_foregrounded です。app_updated には Expo Go ではなく development build が必要です。',
  'Requires the Apple SDK 21.3.0 or later. Automatic events are named first_open, app_updated, app_backgrounded and app_foregrounded.':
    'Apple SDK 21.3.0 以降が必要です。自動イベントの名前は first_open、app_updated、app_backgrounded、app_foregrounded です。',
  'Requires the Android SDK 31.3.0 or later. Automatic events are named first_open, app_updated, app_backgrounded and app_foregrounded.':
    'Android SDK 31.3.0 以降が必要です。自動イベントの名前は first_open、app_updated、app_backgrounded、app_foregrounded です。',
  'iOS and Android apps built with React Native or Expo.':
    'React Native または Expo で作る iOS と Android のアプリ。',
  'Native iOS, macOS and tvOS apps in Swift.':
    'Swift で作るネイティブの iOS、macOS、tvOS アプリ。',
  'Native Android apps in Kotlin or Java.':
    'Kotlin または Java で作るネイティブの Android アプリ。',
  // Analytics dimension panels
  'Top pages': '人気のページ',
  'Entry pages': '入口ページ',
  'Exit pages': '出口ページ',
  'Where visitors came from': '訪問者の流入元',
  'Most visited paths': '最も閲覧されたパス',
  Screens: '画面',
  'Most viewed screens': '最も閲覧された画面',
  'Where visitors are browsing from': '訪問者の閲覧地域',
  'Where your users are': 'ユーザーの所在地',
  'Users online now': '現在オンラインのユーザー',
  'user online': '人のユーザーがオンライン',
  'users online': '人のユーザーがオンライン',
  'Unique users active in the last': '直近でアクティブだったユニークユーザー:',
  'Could not load live users': 'ライブユーザーを読み込めませんでした',
  'Active screens': 'アクティブな画面',
  'No one is using the app right now.':
    '現在アプリを使用しているユーザーはいません。',
  'Users by country': '国別ユーザー',
  'Visitors and app users, pages and screens, sources, locations, and bots, plus any custom events you track.':
    '訪問者とアプリユーザー、ページと画面、参照元、地域、ボット、そしてトラッキングしているカスタムイベント。',
  'What visitors are browsing with': '訪問者の利用環境',
  'What your users are on': 'ユーザーの利用環境',
  'Active users': 'アクティブユーザー',
  'Screen views': '画面表示数',
  'Signed-in users': 'サインイン済みユーザー',
  'Screens/session': 'セッションあたりの画面数',
  'Human visitors versus bots': '人間の訪問者とボットの比較',
  'AI agents and crawlers': 'AI エージェントとクローラー',
  Agents: 'エージェント',
  'Named bots seen in this range, as classified by the API':
    'この期間に検出された既知のボット (API の分類による)',
  'No bot traffic in this range': 'この期間にボットのトラフィックはありません',
  'No data in this range': 'この期間のデータはありません',
  'Returning visitors were also seen in the preceding 180 days':
    'リピート訪問者は過去 180 日間にも訪問しています',
  'unique visitors in total': 'ユニーク訪問者の合計',
  'Event over time': 'イベントの推移',
  'Daily series for a single event. Property totals are in the summary below.':
    '単一イベントの日次データです。プロパティ全体の合計は下の概要にあります。',
  'Totals across every event in the selected range':
    '選択した期間のすべてのイベントの合計',
  Visits: '訪問数',
  'Engagement time': 'エンゲージメント時間',
  'This endpoint is public, so no API key is needed for client-side tracking. Only the server-side override fields (userId, ip, userAgent) require an API key with the analytics.write scope.':
    'このエンドポイントは公開されているため、クライアント側の計測に API キーは不要です。サーバー側の上書きフィールド (userId、ip、userAgent) のみ、analytics.write スコープを持つ API キーが必要です。',
  Flutter: 'Flutter',
  REST: 'REST',
  'Browser apps and static sites.': 'ブラウザアプリと静的サイト。',
  'iOS, Android, web and desktop from one codebase.':
    '1 つのコードベースから iOS、Android、web、デスクトップへ。',
  'Any language, straight against the HTTP API.':
    '任意の言語から HTTP API を直接呼び出します。',
  'Websites and browser apps.': 'Web サイトとブラウザアプリ。',
  'iOS and Android apps.': 'iOS と Android のアプリ。',
  'AI agents and backend services, over the API.':
    'AI エージェントやバックエンドサービスから API 経由で。',
  'Decides which panels the dashboard shows. You can change it later in settings.':
    'ダッシュボードに表示するパネルが決まります。後から設定で変更できます。',
  'The site you are tracking. Page paths in reports link to it.':
    '計測するサイトです。レポートのページパスはこのサイトにリンクします。',
  'Initialize tracking': '計測を初期化',
  'Turn on automatic tracking': '自動計測を有効化',
  'Send your own events': '独自のイベントを送信',
  'Add the package': 'パッケージを追加',
  'Track route changes': 'ルート変更を計測',
  'Track screens': '画面を計測',
  'Send an event': 'イベントを送信',
  'Send a custom event with properties':
    'プロパティ付きのカスタムイベントを送信',
  'Connection failed': '接続に失敗しました',
  'WebSocket URL copied': 'WebSocket URL をコピーしました',
  'Connection status': '接続ステータス',
  'Copy WebSocket URL': 'WebSocket URL をコピー',
  'No messages yet': 'メッセージがまだありません',
  'Waiting for subscriptions': 'サブスクリプションを待機中',
  'Listening for traffic': 'トラフィックを監視中',
  'No session or JWT': 'セッションまたは JWT がありません',
  'Act as': '次として動作',
  'Loading users…': 'ユーザーを読み込み中…',
  'Select guest or user': 'ゲストまたはユーザーを選択',
  'Search users or select guest...': 'ユーザーを検索するかゲストを選択…',
  'No users found': 'ユーザーが見つかりません',
  'SDK code': 'SDK コード',
  'Disconnect all': 'すべて切断',
  'No messages match your filters.':
    'フィルターに一致するメッセージがありません。',
  'Info message': '情報メッセージ',
  'Incoming message': '受信メッセージ',
  'Outgoing message': '送信メッセージ',
  'Table row update': 'テーブル行の更新',
  'Incoming event after a row is updated': '行が更新された後の受信イベント',
  'User update': 'ユーザーの更新',
  'File created': 'ファイルを作成しました',
  'Connected frame': '接続フレーム',
  'Add subscription': 'サブスクリプションの追加',
  'Add query': 'クエリの追加',
  'Filter events for this subscription only.':
    'このサブスクリプションのイベントのみをフィルターします。',
  'Remove subscription': 'サブスクリプションを削除',
  'Remove query': 'クエリを削除',
  'Remove filter': 'フィルターを削除',
  'Clear search': '検索をクリア',
  'Message direction': 'メッセージ方向',
  'Message filters': 'メッセージフィルター',
  'Clear all': 'すべてクリア',
  'Hide ping/pong': 'ping/pong を非表示',
  'Hide heartbeat frames from the log': 'ログからハートビートフレームを非表示',
  'Frame types': 'フレームタイプ',
  'Incoming only': '受信のみ',
  'Outgoing only': '送信のみ',
  'frame types': 'フレームタイプ',
  'Select value': '値を選択',
  'Search...': '検索…',
  'No results': '結果がありません',
  'Enter value': '値を入力',
  'Value type': '値のタイプ',
  'Search types...': 'タイプを検索…',
  'No types found': 'タイプが見つかりません',
  'Search operators...': '演算子を検索…',
  'No operators found': '演算子が見つかりません',
  'not equal': '等しくない',
  'less than': 'より小さい',
  'less than or equal': '以下',
  'greater than': 'より大きい',
  'greater than or equal': '以上',
  'is null': 'null である',
  'is not null': 'null でない',
  'Copy JSON': 'JSON をコピー',
  'Realtime connection code': 'Realtime 接続コード',
  'Reconnecting…': '再接続中…',
  'Connection lost. Reconnecting in': '接続が切断されました。再接続まで',
  'Loading channels...': 'チャンネルを読み込み中...',
  'No channels found': 'チャンネルが見つかりません',
  'Loading messages...': 'メッセージを読み込み中...',
  'Message ID': 'メッセージ ID',
  'Payload Size': 'ペイロードサイズ',
  'No messages found': 'メッセージが見つかりません',
  'Concurrent Connections': '同時接続数',
  'Messages Throughput': 'メッセージスループット',
  'Active Channels': 'アクティブチャンネル',
  'messages/min': 'メッセージ/分',
  'No data available': 'データは利用できません',
  'View channels': 'チャンネルを表示',
  'View messages': 'メッセージを表示',
  'Add app': 'アプリの追加',
  "You don't have permission to add apps.":
    'アプリを追加する権限がありません。',
  'No apps connected': '接続されたアプリがありません',
  'Connect with your stack': 'スタックと接続',
  'No apps match your search': '検索に一致するアプリがありません',
  'App deleted': 'アプリを削除しました',
  'Failed to delete app': 'アプリの削除に失敗しました',
  'Copy identifier': '識別子をコピー',
  'Delete app': 'アプリの削除',
  'this app': 'このアプリ',
  'App updated successfully': 'アプリを更新しました',
  'Failed to update app': 'アプリの更新に失敗しました',
  'App deleted successfully': 'アプリを削除しました',
  'Update app': 'アプリの更新',
  'App name': 'アプリ名',
  'The domain your app makes requests from. Use':
    'アプリがリクエストを送信するドメイン。使用:',
  'Troubleshoot CORS errors': 'CORS エラーのトラブルシューティング',
  "Any website can send requests to this project. Before going live, replace * with your app's domain, like app.example.com.":
    'どのウェブサイトからでもこのプロジェクトにリクエストを送信できます。本番公開の前に、* をアプリのドメイン（例: app.example.com）に置き換えてください。',
  'Bundle ID': 'バンドル ID',
  'Application ID': 'アプリケーション ID',
  'Package identifier': 'パッケージ識別子',
  'Package name': 'パッケージ名',
  'Remove this app from the project. This action cannot be undone.':
    'このアプリをプロジェクトから削除します。この操作は元に戻せません。',
  'Enter an app name': 'アプリ名を入力',
  'Enter a valid hostname (e.g. localhost or app.example.com)':
    '有効なホスト名を入力 (例: localhost または app.example.com)',
  'Enter a valid bundle ID (e.g. com.example.app)':
    '有効なバンドル ID を入力 (例: com.example.app)',
  'Enter a valid package name (e.g. com.example.app)':
    '有効なパッケージ名を入力 (例: com.example.app)',
  'Failed to register app': 'アプリの登録に失敗しました',
  'Choose target': 'ターゲットを選択',
  'Where this Flutter app runs.': 'この Flutter アプリの実行環境。',
  'Which Apple platform you are building for.':
    'ビルド対象の Apple プラットフォーム。',
  'Android or iOS for this React Native app.':
    'この React Native アプリの Android または iOS。',
  'Connect your app': 'アプリを接続',
  'Register and continue': '登録して続行',
  'Add another app': '別のアプリを追加',
  'Choose your platform': 'プラットフォームを選択',
  'Web, mobile, or desktop - pick what matches your project.':
    'Web、モバイル、デスクトップ。プロジェクトに合うものを選択してください。',
  'Choose a web framework': 'Web フレームワークを選択',
  'We match starters and AI prompts to the framework you pick.':
    '選択したフレームワークに合わせてスターターと AI プロンプトを提供します。',
  'App details': 'アプリの詳細',
  'These values are sent to Appwrite when you register this app.':
    'これらの値は、このアプリを登録するときに Appwrite に送信されます。',
  'App registered': 'アプリを登録しました',
  'Your project is ready to accept traffic from this app.':
    'プロジェクトはこのアプリからのトラフィックを受け付ける準備ができました。',
  'Set up with AI': 'AI でセットアップ',
  'Copy prompt': 'プロンプトをコピー',
  'Open in tool': 'ツールで開く',
  'Manual setup': '手動セットアップ',
  'Clone starter': 'スターターをクローン',
  'Install and run': 'インストールして実行',
  'Demo URL': 'デモ URL',
  'Send a ping': 'ping を送信',
  'Ping received - your SDK reached Appwrite.':
    'ping を受信しました。SDK が Appwrite に到達しました。',
  'Waiting for client.ping() from your app...':
    'アプリからの client.ping() を待機中...',
  'Why register an app?': 'アプリを登録する理由',
  'allowed hostnames (origins)': '許可されたホスト名 (オリジン)',
  'Mobile & desktop': 'モバイルとデスクトップ',
  'bundle ID or package name': 'バンドル ID またはパッケージ名',
  'Waiting for your app to ping Appwrite…':
    'アプリからの Appwrite への ping を待機中…',
  'Connected - your SDK reached this project.':
    '接続済み。SDK がこのプロジェクトに到達しました。',
  'More information': '詳細情報',
  'Choose platform': 'プラットフォームを選択',
  'Pick the client stack you are building.':
    'ビルドするクライアントスタックを選択してください。',
  'Hostname or bundle ID and display name.':
    'ホスト名またはバンドル ID と表示名。',
  'Connect locally': 'ローカルで接続',
  'Run a starter or use AI, then verify with a ping.':
    'スターターを実行するか AI を使用し、ping で確認してください。',
  // Shared project components
  'Loading API keys...': 'API キーを読み込み中...',
  'No API keys found': 'API キーが見つかりません',
  'Create your first API key to authenticate your applications':
    'アプリケーションを認証する最初の API キーを作成',
  'Expires soon': 'まもなく期限切れ',
  'No scopes': 'スコープなし',
  'View key': 'キーを表示',
  'No expiration': '有効期限なし',
  'API Key': 'API キー',
  'Copy the full API key below. Keep it secure and never share it publicly.':
    '以下の API キー全体をコピーしてください。安全に保管し、公開で共有しないでください。',
  'More info': '詳細情報',
  'Limit which pushes trigger deployments. Use globs; prefix with':
    'どのプッシュがデプロイをトリガーするかを制限します。グロブを使用し、次のプレフィックスを付けます',
  'to exclude.': '除外するには。',
  'Learn more': '詳細を見る',
  'Connect a repository in': 'リポジトリを接続:',
  'Git settings': 'Git 設定',
  'Current behavior': '現在の動作',
  'Empty = all branches. ! excludes.': '空 = すべてのブランチ。! で除外。',
  'Branch filters': 'ブランチフィルター',
  'Empty = all file changes. ! excludes.':
    '空 = すべてのファイル変更。! で除外。',
  'Path filters': 'パスフィルター',
  'Exclude files': 'ファイルを除外',
  'This feature is coming soon': 'この機能は近日公開予定です',
  'This section is under construction': 'このセクションは工事中です',
  'Connect to your project': 'プロジェクトに接続',
  'SDK / Platform': 'SDK / プラットフォーム',
  'Package manager': 'パッケージマネージャー',
  'Server and backend code need an API key with the right scopes. Create and manage keys in your project.':
    'サーバーとバックエンドコードには適切なスコープを持つ API キーが必要です。プロジェクトでキーを作成・管理してください。',
  'View API keys': 'API キーを表示',
  'Server setup guide': 'サーバーセットアップガイド',
  'Read the docs': 'ドキュメントを読む',
  'Use the Appwrite CLI to manage your project from the terminal. Install the CLI, log in, then point it at this project.':
    'Appwrite CLI を使用してターミナルからプロジェクトを管理します。CLI をインストールし、ログインして、このプロジェクトを指定してください。',
  'Manage this project from the terminal. Use an interactive browser login on your machine, or an API key in CI/CD.':
    'ターミナルからこのプロジェクトを管理します。手元ではブラウザでの対話ログイン、CI/CD では API キーを使います。',
  Interactive: '対話モード',
  'CI/CD': 'CI/CD',
  'Install the CLI': 'CLI のインストール',
  'Install script': 'インストールスクリプト',
  'Full installation guide': '完全なインストールガイド',
  'Log in': 'ログイン',
  '2. Log in': '2. ログイン',
  'Your email (blurred)': 'メールアドレス (ぼかし)',
  'Connect to this project': 'このプロジェクトに接続',
  '3. Connect to this project': '3. このプロジェクトに接続',
  'For non-interactive use (CI/CD), add':
    '非対話的な使用 (CI/CD) には、次を追加',
  'Create API keys in your project settings.':
    'プロジェクト設定で API キーを作成してください。',
  'Opens your browser to authorize the CLI with OAuth (device flow). No password in the terminal.':
    'ブラウザを開き、OAuth (デバイスフロー) で CLI を承認します。ターミナルにパスワードは不要です。',
  'Opens your browser for OAuth. No password in the terminal.':
    'ブラウザで OAuth 認証。ターミナルにパスワードは不要です。',
  'About device authorization': 'デバイス認証について',
  'Device auth': 'デバイス認証',
  'Interactive setup. Pick or create a project and write appwrite.config.json.':
    '対話セットアップ。プロジェクトを選択または作成し、appwrite.config.json を書き出します。',
  'Interactive init. Writes appwrite.config.json.':
    '対話 init。appwrite.config.json を書き出します。',
  'Authenticate with an API key': 'API キーで認証',
  '2. Authenticate with an API key': '2. API キーで認証',
  'Non-interactive mode for CI/CD. Sets endpoint, project, and key for headless commands.':
    'CI/CD 向けの非対話モード。エンドポイント、プロジェクト、キーを設定してヘッドレスコマンドを実行します。',
  'Headless CI/CD auth: endpoint, project, and key.':
    'ヘッドレス CI/CD 認証: エンドポイント、プロジェクト、キー。',
  'Non-interactive docs': '非対話ドキュメント',
  'CI docs': 'CI ドキュメント',
  'Install guide': 'インストールガイド',
  'Try it': '試す',
  'Common interactive commands after login and init:':
    'ログインと init のあとのよく使う対話コマンド:',
  'Common headless commands after configuring the client:':
    'client 設定後のよく使うヘッドレスコマンド:',
  'After login and init:': 'ログインと init のあと:',
  'After configuring the client:': 'client 設定のあと:',
  'Try in Appwrite Terminal': 'Appwrite Terminal で試す',
  'Open Appwrite Terminal': 'Appwrite Terminal を開く',
  'Run CLI commands in your browser against this project. Your Console session is already connected.':
    'ブラウザでこのプロジェクトに対して CLI コマンドを実行します。Console セッションはすでに接続済みです。',
  "You don't have permission to open the project terminal.":
    'プロジェクトターミナルを開く権限がありません。',
  'For local workflows like pull, push, init, and run, use your machine terminal after install.':
    'pull、push、init、run などのローカル作業は、インストール後に手元のターミナルを使ってください。',
  'Example commands': 'コマンド例',
  'Pull resources': 'リソースを pull',
  'Push resources': 'リソースを push',
  'Init a function': '関数を init',
  'Run a function locally': '関数をローカル実行',
  'List users': 'ユーザー一覧',
  'Create a team': 'チームを作成',
  'Create a function deployment': '関数デプロイを作成',
  'CLI commands': 'CLI コマンド',
  'Give your AI agent accurate Appwrite SDK context: method signatures, patterns, and best practices for your language. Run the setup once; you choose project or global scope in the prompts. Works with Cursor, Claude Code, and other compatible tools.':
    'AI エージェントに、使用言語向けの正確な Appwrite SDK コンテキスト（メソッドシグネチャ、パターン、ベストプラクティス）を提供します。セットアップは 1 回実行し、プロンプトでプロジェクトまたはグローバルのスコープを選びます。Cursor、Claude Code、その他の互換ツールで動作します。',
  'Skills are available for': 'スキルは次で利用可能:',
  'pick what you use during setup.':
    'セットアップ時に使用するものを選択してください。',
  'Install command': 'インストールコマンド',
  "Run in project root. You'll pick SDKs, tools, and scope.":
    'プロジェクトルートで実行してください。SDK、ツール、スコープを選択します。',
  'Then the CLI will ask:': 'その後、CLI が次を尋ねます:',
  'which SDKs to install (e.g. TypeScript, Go).':
    'インストールする SDK (例: TypeScript、Go)。',
  'which AI tools use them (Claude, Grok Build, etc.).':
    'それらを使用する AI ツール (Claude、Grok Build など)。',
  'project (this repo) or global.':
    'プロジェクト (このリポジトリ) またはグローバル。',
  'prefer symlink so skills stay up to date.':
    'スキルを最新に保つため、シンボリックリンクを推奨。',
  'Skills help your agent write Appwrite code. Ask one of these after installing. For live project actions like listing users, use MCP.':
    'Skills はエージェントが Appwrite のコードを書くのを助けます。インストール後に次のいずれかを聞いてください。ユーザー一覧などプロジェクト上のライブ操作には MCP を使います。',
  'SDK context for your AI agent: accurate methods, patterns, and best practices. For live project actions like listing users, use MCP.':
    'AI エージェント向けの SDK コンテキスト: 正確なメソッド、パターン、ベストプラクティス。ユーザー一覧などプロジェクト上のライブ操作には MCP を使います。',
  'Available for TypeScript, Dart, Go, and more.':
    'TypeScript、Dart、Go などで利用できます。',
  'Run in project root. Pick SDKs, tools, scope, and method.':
    'プロジェクトルートで実行。SDK、ツール、スコープ、方法を選択します。',
  'Run in project root.': 'プロジェクトルートで実行してください。',
  'Ask your agent to write Appwrite code:':
    'エージェントに Appwrite のコードを書いてもらう:',
  'Implement email/password sign-in with the Appwrite SDK':
    'Appwrite SDK でメール/パスワードのサインインを実装して',
  'Review my Appwrite auth implementation against best practices':
    '私の Appwrite 認証実装をベストプラクティスに照らしてレビューして',
  'Add Realtime updates to my dashboard with the Appwrite SDK':
    'Appwrite SDK でダッシュボードに Realtime 更新を追加して',
  'Use a project-scoped HTTPS endpoint with SigV4-compatible signing to attach Storage to rclone, IaC, or custom pipelines. Copyable endpoint, access key, and secret will appear here when the integration is ready.':
    'SigV4 互換の署名を持つプロジェクトスコープの HTTPS エンドポイントを使用して、Storage を rclone、IaC、またはカスタムパイプラインに接続します。統合の準備ができ次第、コピー可能なエンドポイント、アクセスキー、シークレットがここに表示されます。',
  'Work in progress - nothing to copy yet.':
    '作業中: まだコピーするものはありません。',
  'Create CLI deployment': 'CLI デプロイの作成',
  "If it's your first time using the CLI, remember to":
    'CLI を初めて使用する場合は、次を忘れずに',
  'install the CLI': 'CLI をインストール',
  'log in to your account': 'アカウントにログイン',
  'before running the deployment command.': 'デプロイコマンドを実行する前に。',
  'Create deployment': 'デプロイの作成',
  'Deployment is in progress. It will be automatically activated after build step completes.':
    'デプロイが進行中です。ビルドステップ完了後に自動的に有効化されます。',
  'Deployment is in progress. You can activate it after build step completes.':
    'デプロイが進行中です。ビルドステップ完了後に有効化できます。',
  'Failed to create deployment': 'デプロイの作成に失敗しました',
  'Please select an installation and repository':
    'インストールとリポジトリを選択してください',
  'Please select a branch': 'ブランチを選択してください',
  'Create git deployment': 'Git デプロイの作成',
  'Select a repository to deploy from. You can change it later in settings.':
    'デプロイ元のリポジトリを選択してください。後で設定から変更できます。',
  'Choose the production branch and whether to activate the deployment after the build completes.':
    '本番ブランチと、ビルド完了後にデプロイを有効化するかを選択してください。',
  'Last updated': '最終更新',
  'Change repository': 'リポジトリを変更',
  'Production branch': '本番ブランチ',
  'Select branch': 'ブランチを選択',
  'Activate deployment after build': 'ビルド後にデプロイを有効化',
  'Deployment docs': 'デプロイドキュメント',
  'Only .tar and .tar.gz files are allowed.':
    '.tar と .tar.gz ファイルのみ許可されています。',
  'Deployment created successfully': 'デプロイを作成しました',
  'Please select a .tar or .tar.gz file.':
    '.tar または .tar.gz ファイルを選択してください。',
  'Create manual deployment': '手動デプロイの作成',
  'Upload a .tar or .tar.gz archive of your code. Maximum file size is':
    'コードの .tar または .tar.gz アーカイブをアップロードしてください。最大ファイルサイズ:',
  'Upload a .tar or .tar.gz archive of your code.':
    'コードの .tar または .tar.gz アーカイブをアップロードしてください。',
  'Drop a .tar or .tar.gz file here or click to browse':
    '.tar または .tar.gz ファイルをここにドロップするか、クリックして参照',
  'Uploading…': 'アップロード中…',
  'Control how long inactive deployments are kept before they are automatically deleted. Active deployments are always retained.':
    '非アクティブなデプロイが自動削除されるまでの保持期間を制御します。アクティブなデプロイは常に保持されます。',
  'Keep deployments forever': 'デプロイを無期限保持',
  'Retention period': '保持期間',
  '1 Month': '1 か月',
  'Inactive deployments are deleted after':
    '非アクティブなデプロイは次の期間後に削除されます',
  'Inactive deployments will not be automatically deleted.':
    '非アクティブなデプロイは自動削除されません。',
  '1 Week': '1 週間',
  '3 Months': '3 か月',
  '6 Months': '6 か月',
  '1 Year': '1 年',
  '2 Years': '2 年',
  '5 Years': '5 年',
  '10 Years': '10 年',
  'Active deployment': 'アクティブなデプロイ',
  'Serves the active deployment': 'アクティブなデプロイを提供',
  'Connect repository first': 'まずリポジトリを接続',
  'Serve a specific branch': '特定のブランチを提供',
  'Redirect to another URL': '別の URL にリダイレクト',
  'Redirect URL': 'リダイレクト URL',
  'Status code': 'ステータスコード',
  '301/308 permanent, 302/307 temporary': '301/308 永久、302/307 一時',
  'Moved Permanently': '恒久的に移動',
  'Found (temporary)': '見つかりました (一時)',
  'Temporary Redirect': '一時リダイレクト',
  'Permanent Redirect': '恒久的リダイレクト',
  'Your success team': 'サクセスチーム',
  'Dedicated support for your organization': '組織向けの専用サポート',
  'Schedule a meeting': 'ミーティングを予約',
  'Your dedicated Slack channel is monitored during business hours (9am-6pm EST). For urgent issues, please use our':
    '専用 Slack チャンネルは営業時間 (EST 9:00-18:00) に監視されています。緊急の問題については、次をご利用ください',
  'priority support portal': '優先サポートポータル',
  "Appwrite offers an MCP server that allows LLMs to interact with Appwrite's API and documentation. Install with a single click or view the":
    'Appwrite は、LLM が Appwrite の API とドキュメントと対話できる MCP サーバーを提供しています。ワンクリックでインストールするか、次をご覧ください',
  'Run Appwrite MCP locally with uvx and a project API key. Replace YOUR_API_KEY, then see the':
    'Appwrite MCP を uvx とプロジェクト API キーでローカル実行します。YOUR_API_KEY を置き換えてから、次をご覧ください',
  'for instructions.': '手順について。',
  'MCP server': 'MCP サーバー',
  'MCP servers': 'MCP サーバー',
  '1. Install': '1. インストール',
  'More tools in the docs': 'その他のツールはドキュメントで',
  '2. Try it': '2. 試す',
  'Continue to Try it': '試すに進む',
  'Open your coding agent and ask one of these prompts to confirm Appwrite MCP is working.':
    'コーディングエージェントを開き、次のプロンプトのいずれかを試して Appwrite MCP が動作していることを確認してください。',
  'Explore Appwrite': 'Appwrite を探索',
  'Use Appwrite MCP to list the databases in project {projectName}':
    'Appwrite MCP でプロジェクト {projectName} のデータベースを一覧表示して',
  'Use Appwrite MCP to list the storage buckets in project {projectName}':
    'Appwrite MCP でプロジェクト {projectName} のストレージバケットを一覧表示して',
  'Use Appwrite MCP to list the users in project {projectName}':
    'Appwrite MCP でプロジェクト {projectName} のユーザーを一覧表示して',
  'I tried it': '試しました',
  'Marked as tried': '試行済みとしてマーク',
  'Nice. Your agent is connected.': 'エージェントが接続されました。',
  'Install Appwrite MCP': 'Appwrite MCP をインストール',
  'Build with an agent': 'エージェントで構築',
  'Connect your coding agent': 'コーディングエージェントを接続',
  'Run this in your terminal.': 'ターミナルで次のコマンドを実行してください。',
  'Install it with one click.': 'ワンクリックでインストールできます。',
  'Then run `/mcp` in Claude Code, select `appwrite` and choose Authenticate.':
    '続いて Claude Code で `/mcp` を実行し、`appwrite` を選択して Authenticate を選んでください。',
  'Or install the Appwrite plugin, which adds deploy commands too:':
    'または、デプロイ用のコマンドも追加される Appwrite プラグインをインストールします:',
  'To share it with everyone working in a repository, add it to the project:':
    'リポジトリで作業する全員と共有するには、プロジェクトに追加します:',
  'It adds Appwrite MCP and opens the sign-in in your browser. Start a new Codex session to use it.':
    'Appwrite MCP が追加され、ブラウザでサインイン画面が開きます。使用するには Codex の新しいセッションを開始してください。',
  'Or install the Appwrite plugin from the OpenAI catalog, then connect it in ChatGPT:':
    'または、OpenAI のカタログから Appwrite プラグインをインストールし、ChatGPT で接続します:',
  'Add this to your global OpenCode config, `~/.config/opencode/opencode.json`.':
    'OpenCode のグローバル設定 `~/.config/opencode/opencode.json` に次を追加してください。',
  'Then run `opencode mcp auth appwrite` and approve the sign-in in your browser.':
    '続いて `opencode mcp auth appwrite` を実行し、ブラウザでサインインを承認してください。',
  'Then start a new Grok session, run `/mcps`, select `appwrite` and press `i` to sign in.':
    '続いて Grok の新しいセッションを開始し、`/mcps` を実行して `appwrite` を選択し、`i` を押してサインインしてください。',
  'Cursor opens and asks to install it. Then open Cursor Settings, go to MCP and choose Needs login next to `appwrite`.':
    'Cursor が開き、インストールの確認が表示されます。続いて Cursor Settings を開き、MCP で `appwrite` の横にある Needs login を選んでください。',
  'Or add it to `~/.cursor/mcp.json`:':
    'または `~/.cursor/mcp.json` に追加します:',
  'VS Code asks you to trust the server and sign in when it starts.':
    'サーバーの起動時に、VS Code からサーバーの信頼とサインインを求められます。',
  'Or add it from a terminal:': 'またはターミナルから追加します:',
  'Run this in your terminal. Windsurf is now Devin Desktop, and the `devin` command comes with it.':
    'ターミナルで次のコマンドを実行してください。Windsurf は現在 Devin Desktop となり、`devin` コマンドが付属しています。',
  'Then run `devin mcp login appwrite`, or sign in from the MCP list in the agent panel.':
    '続いて `devin mcp login appwrite` を実行するか、エージェントパネルの MCP 一覧からサインインしてください。',
  'On an older Windsurf, add this to `~/.codeium/windsurf/mcp_config.json` instead:':
    '旧バージョンの Windsurf では、代わりに `~/.codeium/windsurf/mcp_config.json` に次を追加します:',
  'Add this to your Zed settings, `~/.config/zed/settings.json`.':
    'Zed の設定 `~/.config/zed/settings.json` に次を追加してください。',
  'Zed reloads its settings and asks you to sign in to Appwrite.':
    'Zed が設定を再読み込みし、Appwrite へのサインインを求めます。',
  'Add this to `~/.gemini/config/mcp_config.json`.':
    '`~/.gemini/config/mcp_config.json` に次を追加してください。',
  'Then open the MCP manager, reload the servers and sign in to `appwrite`.':
    '続いて MCP マネージャーを開き、サーバーを再読み込みして `appwrite` にサインインしてください。',
  'Add it as a custom connector in the Claude app or on claude.ai.':
    'Claude アプリまたは claude.ai でカスタムコネクタとして追加します。',
  'In Claude, open Settings, go to Connectors and choose Add custom connector. Name it `appwrite`, paste the URL and choose Connect.':
    'Claude で Settings を開き、Connectors で Add custom connector を選びます。名前を `appwrite` にして URL を貼り付け、Connect を選んでください。',
  'Connect the Appwrite app in ChatGPT.':
    'ChatGPT で Appwrite アプリを接続します。',
  'Open in ChatGPT': 'ChatGPT で開く',
  'Choose Connect and sign in with your Appwrite account. The same app works in Codex.':
    'Connect を選び、Appwrite アカウントでサインインしてください。同じアプリを Codex でも使えます。',
  'Or create a connector in developer mode with this URL:':
    'または、開発者モードでこの URL を使ってコネクタを作成します:',
  'Point your MCP client at this URL.':
    'MCP クライアントにこの URL を設定してください。',
  'Clients that support remote MCP servers sign in with your Appwrite account.':
    'リモート MCP サーバーに対応したクライアントは、Appwrite アカウントでサインインします。',
  'Clients that only support local servers can reach it through mcp-remote:':
    'ローカルサーバーにのみ対応したクライアントは、mcp-remote 経由で接続できます:',
  'Replace `YOUR_API_KEY` with an API key from this project. The server runs with uv, so install it first if you do not have it.':
    '`YOUR_API_KEY` をこのプロジェクトの API キーに置き換えてください。サーバーは uv で動作するため、未インストールの場合は先にインストールしてください。',
  'Add this to `~/.codex/config.toml`.':
    '`~/.codex/config.toml` に次を追加してください。',
  'Add this to `~/.cursor/mcp.json`.':
    '`~/.cursor/mcp.json` に次を追加してください。',
  'Add this to `claude_desktop_config.json`.':
    '`claude_desktop_config.json` に次を追加してください。',
  'Add this to your MCP client configuration.':
    'MCP クライアントの設定に次を追加してください。',
  'More ways and details': 'その他の方法と詳細',
  'Server URL': 'サーバー URL',
  'Your Appwrite account, through your browser. No API key needed.':
    'ブラウザ経由で Appwrite アカウントを使用します。API キーは不要です。',
  'Read the self-hosted MCP guide': 'セルフホスト版 MCP のガイドを読む',
  'Read the MCP server docs': 'MCP サーバーのドキュメントを読む',
  'Read the {agent} guide': '{agent} のガイドを読む',
  'Or let your agent set it up: copy a prompt that installs Appwrite MCP, the CLI and the SDK for this project.':
    'エージェントにセットアップを任せることもできます。このプロジェクト向けに Appwrite MCP、CLI、SDK をインストールするプロンプトをコピーしてください。',
  'Copy setup prompt': 'セットアップ用プロンプトをコピー',
  'Connect your agent': 'エージェントを接続',
  'Manage connection': '接続を管理',
  'Run Appwrite MCP on your machine with an API key from this project, and your agent can work with it.':
    'このプロジェクトの API キーを使ってお使いのマシンで Appwrite MCP を実行すると、エージェントがこのプロジェクトを操作できるようになります。',
  'Add Appwrite MCP to your agent. It signs in with your Appwrite account, no API key needed.':
    'お使いのエージェントに Appwrite MCP を追加します。Appwrite アカウントでサインインするため、API キーは不要です。',
  'Once your agent is connected, paste a prompt to see what it can do with Appwrite in this project.':
    'エージェントを接続したら、プロンプトを貼り付けて、このプロジェクトで Appwrite を使って何ができるかを試してみましょう。',
  'Code editors': 'コードエディター',
  'Chat apps': 'チャットアプリ',
  'Any MCP client': '任意の MCP クライアント',
  'Use Appwrite MCP to summarize my Appwrite project "{projectName}": its databases, storage buckets, functions, sites, and users.':
    'Appwrite MCP を使って、Appwrite プロジェクト「{projectName}」のデータベース、ストレージバケット、関数、サイト、ユーザーの概要をまとめてください。',
  'In my Appwrite project "{projectName}", create a database with a tasks table that has title, status, and due date columns, then add five sample rows.':
    'Appwrite プロジェクト「{projectName}」に、タイトル、ステータス、期限日の列を持つ tasks テーブルを含むデータベースを作成し、サンプル行を 5 件追加してください。',
  'In my Appwrite project "{projectName}", create three test users with verified emails, then list every user with the date they signed up.':
    'Appwrite プロジェクト「{projectName}」で、メールアドレス確認済みのテストユーザーを 3 人作成し、全ユーザーを登録日とともに一覧表示してください。',
  'In my Appwrite project "{projectName}", create a storage bucket named avatars that only accepts images up to 5 MB.':
    'Appwrite プロジェクト「{projectName}」に、5 MB までの画像のみを受け付ける avatars という名前のストレージバケットを作成してください。',
  'In my Appwrite project "{projectName}", create a Node.js function that returns the current time as JSON, deploy it, and run it once to show me the response.':
    'Appwrite プロジェクト「{projectName}」に、現在時刻を JSON で返す Node.js の関数を作成してデプロイし、一度実行してレスポンスを見せてください。',
  'Build a one-page landing site for my Appwrite project "{projectName}", deploy it to Appwrite Sites, and send me the live URL.':
    'Appwrite プロジェクト「{projectName}」用に 1 ページのランディングサイトを作成して Appwrite Sites にデプロイし、公開 URL を教えてください。',
  'Check the messaging providers in my Appwrite project "{projectName}" and tell me what I need to send a welcome email to new users.':
    'Appwrite プロジェクト「{projectName}」のメッセージングプロバイダーを確認し、新規ユーザーにウェルカムメールを送るために必要なことを教えてください。',
  'Review the permissions on every table and storage bucket in my Appwrite project "{projectName}" and flag anything anyone can read or write.':
    'Appwrite プロジェクト「{projectName}」のすべてのテーブルとストレージバケットの権限を確認し、誰でも読み書きできるものがあれば指摘してください。',
  'Search the Appwrite docs and explain how to add Google sign-in to my app, then check whether my Appwrite project "{projectName}" is ready for it.':
    'Appwrite のドキュメントを検索して、アプリに Google サインインを追加する方法を説明し、Appwrite プロジェクト「{projectName}」の準備ができているか確認してください。',
  'Choose your agent': 'エージェントを選択',
  'List databases, buckets, and users from your editor.':
    'エディターからデータベース、バケット、ユーザーを一覧表示できます。',
  'Run approved actions without leaving your agent.':
    'エージェントを離れることなく、承認済みの操作を実行できます。',
  'Authorize once with OAuth. No API key in the prompt.':
    'OAuth で一度承認するだけです。プロンプトに API キーは不要です。',
  'Authorize Appwrite MCP': 'Appwrite MCP を許可',
  'Install in your editor': 'エディターにインストール',
  'Ask your agent to list project resources':
    'エージェントにプロジェクトのリソース一覧を依頼',
  'Show details': '詳細を表示',
  'Hide details': '詳細を非表示',
  'Next: install MCP in your editor': '次へ: エディターに MCP をインストール',
  'Install Appwrite MCP in Claude Code, Codex, Grok Build, or VS Code so your agent can manage this project.':
    'Claude Code、Codex、Grok Build、または VS Code に Appwrite MCP をインストールすると、エージェントがこのプロジェクトを管理できます。',
  'What you get': 'できること',
  'Why connect': '接続する理由',
  'Without MCP': 'MCP なし',
  'With MCP': 'MCP あり',
  'The agent can explain Appwrite, but it cannot change this project.':
    'エージェントは Appwrite を説明できますが、このプロジェクトを変更することはできません。',
  'The agent can list resources and run approved actions in this project.':
    'エージェントはこのプロジェクトのリソースを一覧表示し、承認済みの操作を実行できます。',
  'Recommended next step': '推奨される次のステップ',
  'To do': '未完了',
  'Coding agent': 'コーディングエージェント',
  'Pick an editor, install Appwrite MCP, then authorize with OAuth.':
    'エディターを選び、Appwrite MCP をインストールしてから OAuth で承認します。',
  'MCP is authorized. Finish install in your editor if you still need to.':
    'MCP は承認済みです。まだならエディター側のインストールを完了してください。',
  'Failed to update preferences': '設定の更新に失敗しました',
  'Install MCP': 'MCP をインストール',
  'Open MCP': 'MCP を開く',
  'Register where your app runs, add API credentials, and connect a coding agent with MCP.':
    'アプリの実行環境を登録し、API 認証情報を追加して、MCP でコーディングエージェントを接続します。',
  'Connect a coding agent with MCP, add API credentials, and install the CLI when you are ready.':
    'MCP でコーディングエージェントを接続し、API 認証情報を追加します。準備ができたら CLI をインストールしてください。',
  'Install the Appwrite CLI': 'Appwrite CLI をインストール',
  'Use the CLI from your terminal to manage this project, deploy functions, and automate workflows.':
    'ターミナルから CLI を使い、このプロジェクトの管理、Functions のデプロイ、ワークフローの自動化を行います。',
  'Install CLI': 'CLI をインストール',
  'Open CLI': 'CLI を開く',
  "You've reached the limit of": '上限に達しました:',
  'Approaching the limit for': '上限に近づいています:',
  'Your plan': 'お使いのプラン',
  'includes up to': '最大',
  'to unlock more capacity.': 'して、さらに多くの容量を有効にしてください。',
  'Remaining:': '残り:',
  'Select project': 'プロジェクトを選択',
  'Loading...': '読み込み中...',
  'Find Organization...': '組織を検索...',
  'Create Organization': '組織の作成',
  'Find Project...': 'プロジェクトを検索...',
  'No projects found': 'プロジェクトが見つかりません',
  'Select an organization': '組織を選択',
  'Create Project': 'プロジェクトの作成',
  "You've reached the limit for this resource on your plan":
    'お使いのプランでこのリソースの上限に達しました',
  'Expand header': 'ヘッダーを展開',
  'Collapse header': 'ヘッダーを折りたたむ',
  'List view': 'リスト表示',
  'Grid view': 'グリッド表示',
  'Select specification': '仕様を選択',
  'Plan limit': 'プラン上限',
  'Infrastructure as code': 'Infrastructure as Code',
  'The official Appwrite Terraform provider lets you create and update project resources from':
    '公式の Appwrite Terraform プロバイダーを使用すると、次からプロジェクトリソースを作成・更新できます',
  'files instead of clicking through the console - ideal for staging and production parity, code review, and automated pipelines.':
    'ファイルから操作でき、コンソールをクリックする必要がありません。ステージングと本番の整合性、コードレビュー、自動化パイプラインに最適です。',
  'Use it when you want repeatable environments, documented changes in Git, or to wire Appwrite into a broader Terraform stack (VPC, DNS, functions, and more) in one workflow. The registry documents resources such as':
    '再現可能な環境、Git での変更の記録、または 1 つのワークフローで Appwrite をより広範な Terraform スタック (VPC、DNS、Functions など) に接続したい場合に使用します。レジストリには次のようなリソースが文書化されています',
  'and others, with full schemas and imports.':
    'など、完全なスキーマとインポート付き。',
  'Declare Appwrite resources in .tf files and apply them with Terraform. Use the examples for provider setup, TablesDB, and Functions.':
    'Appwrite リソースを .tf ファイルで宣言し、Terraform で適用します。プロバイダー設定、TablesDB、Functions の例を参照してください。',
  'Manage Appwrite resources as code. Copy an example on the right, then run terraform init and apply.':
    'Appwrite リソースをコードで管理します。右の例をコピーし、terraform init と apply を実行してください。',
  'Required for apply. Never commit secrets to Git.':
    'apply に必要です。シークレットを Git にコミットしないでください。',
  'Name after TF_VAR_ must match the variable (usually lowercase). .env files are not loaded.':
    'TF_VAR_ の後ろの名前は変数と一致させる必要があります (通常は小文字)。.env ファイルは読み込まれません。',
  // Terraform provider promo under the header's Connect button
  'Manage Appwrite with Terraform': 'Terraform で Appwrite を管理',
  'You can now use our Terraform provider to manage this project as code. Define databases, storage, functions, and sites in .tf files.':
    'Terraform プロバイダーで、このプロジェクトをコードとして管理できるようになりました。データベース、ストレージ、Functions、サイトを .tf ファイルで定義できます。',
  'Set up Terraform': 'Terraform をセットアップ',
  'Read docs': 'ドキュメントを読む',
  'Terraform loads terraform.tfvars next to your .tf files automatically. Gitignore *.tfvars.':
    'Terraform は .tf ファイルの隣の terraform.tfvars を自動で読み込みます。*.tfvars を .gitignore に追加してください。',
  'Pass your API key with TF_VAR_appwrite_api_key or the terraform.tfvars example. Never commit secrets to Git.':
    'API キーは TF_VAR_appwrite_api_key または terraform.tfvars の例で渡してください。シークレットを Git にコミットしないでください。',
  'Terraform needs an API key with scopes for the resources you manage. Pass it with':
    'Terraform には、管理するリソースのスコープを持つ API キーが必要です。次で渡します',
  'Terraform needs an API key with scopes for the resources you manage. Never commit secrets to Git.':
    'Terraform には、管理するリソースのスコープを持つ API キーが必要です。シークレットを Git にコミットしないでください。',
  'never commit secrets to Git.':
    'シークレットを Git にコミットしないでください。',
  'Environment variable': '環境変数',
  'Terraform maps TF_VAR_<name> to variable "<name>". The name after TF_VAR_ must match exactly (usually lowercase), so for var.appwrite_api_key run:':
    'Terraform は TF_VAR_<name> を variable "<name>" に対応付けます。TF_VAR_ の後ろの名前は正確に一致させる必要があり (通常は小文字)、var.appwrite_api_key の場合は次を実行します:',
  'A .env file is not read by Terraform. Export the variable in your shell (or use direnv) before terraform apply.':
    '.env ファイルは Terraform では読み込まれません。terraform apply の前にシェルで変数を export するか、direnv などを使ってください。',
  'Add a terraform.tfvars file next to your .tf files. Terraform loads it automatically. See the terraform.tfvars example tab, and gitignore *.tfvars.':
    '.tf ファイルの隣に terraform.tfvars を置きます。Terraform が自動で読み込みます。terraform.tfvars の例タブを参照し、*.tfvars を .gitignore に追加してください。',
  'Place next to your .tf files. Terraform loads terraform.tfvars automatically. Add *.tfvars to .gitignore so the API key is never committed.':
    '.tf ファイルの隣に置きます。Terraform は terraform.tfvars を自動で読み込みます。API キーをコミットしないよう *.tfvars を .gitignore に追加してください。',
  'TablesDB example: database, table, columns, and index. Add alongside your provider configuration.':
    'TablesDB の例: データベース、テーブル、カラム、インデックス。プロバイダー設定と一緒に追加してください。',
  'TablesDB example: database, table, column, and index. Add alongside your provider configuration.':
    'TablesDB の例: データベース、テーブル、カラム、インデックス。プロバイダー設定と一緒に追加してください。',
  'Storage example: buckets with size limits, extensions, and image transformations.':
    'Storage の例: サイズ制限、拡張子、画像変換付きのバケット。',
  'Storage example: buckets and a file upload from a local path on the machine running Terraform.':
    'Storage の例: バケットと、Terraform を実行するマシン上のローカルパスからのファイルアップロード。',
  'Functions example: a basic function, an event-driven function, and an environment variable.':
    'Functions の例: 基本的な関数、イベント駆動関数、環境変数。',
  'Auth example: a team and a user. Pass passwords through variables (see terraform.tfvars), not hard-coded strings.':
    'Auth の例: チームとユーザー。パスワードはハードコードせず、変数 (terraform.tfvars を参照) で渡してください。',
  'Provider docs on Terraform Registry':
    'Terraform Registry のプロバイダードキュメント',
  "Provider uses this project's endpoint and project ID. Run":
    'プロバイダーはこのプロジェクトのエンドポイントとプロジェクト ID を使用します。実行:',
  'Shell exports matching APPWRITE_* provider options. When set, you can skip duplicate fields in provider {}. Use secrets in CI, not committed files.':
    'APPWRITE_* プロバイダーオプションに一致するシェルエクスポート。設定すると、provider {} の重複フィールドをスキップできます。コミットされたファイルではなく、CI でシークレットを使用してください。',
  'Example database, table, columns, and index. Add alongside your provider configuration.':
    'データベース、テーブル、列、インデックスの例。プロバイダー設定と一緒に追加してください。',
  'Install the Web SDK': 'Web SDK のインストール',
  'Install the Node.js SDK': 'Node.js SDK のインストール',
  'Install the Deno SDK': 'Deno SDK のインストール',
  'Install the Flutter SDK': 'Flutter SDK のインストール',
  'Install the Apple SDK': 'Apple SDK のインストール',
  'Install the Android SDK': 'Android SDK のインストール',
  'Install the React Native SDK': 'React Native SDK のインストール',
  'Install the Python SDK': 'Python SDK のインストール',
  'Install the Dart SDK': 'Dart SDK のインストール',
  'Install the PHP SDK': 'PHP SDK のインストール',
  'Install the Ruby SDK': 'Ruby SDK のインストール',
  'Install the .NET SDK': '.NET SDK のインストール',
  'Install the Go SDK': 'Go SDK のインストール',
  'Install the Swift SDK': 'Swift SDK のインストール',
  'Install the Kotlin SDK': 'Kotlin SDK のインストール',
  "Deploy your function using the Appwrite CLI by running the following command inside your function's folder.":
    '関数フォルダー内で次のコマンドを実行し、Appwrite CLI を使用して関数をデプロイしてください。',
  "Deploy your site using the Appwrite CLI by running the following command inside your site's folder.":
    'サイトフォルダー内で次のコマンドを実行し、Appwrite CLI を使用してサイトをデプロイしてください。',
  'Common filename for provider {} blocks. Example: custom endpoint and self_signed when Appwrite is not at cloud.appwrite.io. Secrets stay in tfvars, env, or CI - not in .tf files. One required_providers block per root module (see main.tf).':
    'provider {} ブロックの一般的なファイル名。例: Appwrite が cloud.appwrite.io にない場合のカスタムエンドポイントと self_signed。シークレットは .tf ファイルではなく、tfvars、env、または CI に保持します。ルートモジュールごとに 1 つの required_providers ブロック (main.tf を参照)。',
  'About GBH': 'GBH について',
  Bandwidth: '帯域幅',
  'Bandwidth over time': '経時的な帯域幅',
  Buckets: 'バケット',
  'Chart interval': 'チャート間隔',
  '1m': '1 分',
  '15m': '15 分',
  '1h': '1 時間',
  '1d': '1 日',
  'Use a date range of': '日付範囲を次以下にしてください',
  'hours or less for this interval.': '時間以下 (この間隔の場合)。',
  'Ranges shorter than 15 minutes use the 1m interval.':
    '15分未満の範囲では1分間隔を使用します。',
  'Use a date range longer than this interval.':
    'この間隔より長い日付範囲を使用してください。',
  'days or less for this interval.': '日以下 (この間隔の場合)。',
  'This interval is larger than the selected date range.':
    'この間隔は選択した期間より大きいです。',
  Compute: 'コンピュート',
  'Compute over time': '経時的なコンピュート',
  'Copy API endpoint': 'API エンドポイントをコピー',
  'Copy project ID': 'プロジェクト ID をコピー',
  'Copy environment ID': '環境 ID をコピー',
  "Couldn't load bandwidth": '帯域幅を読み込めませんでした',
  "Couldn't load compute": 'コンピュートを読み込めませんでした',
  "Couldn't load executions": '実行を読み込めませんでした',
  "Couldn't load requests": 'リクエストを読み込めませんでした',
  "Couldn't load storage": 'ストレージを読み込めませんでした',
  "Couldn't load firewall traffic":
    'Firewall のトラフィックを読み込めませんでした',
  "Couldn't load impact estimate": '影響の見積もりを読み込めませんでした',
  Deployments: 'デプロイ',
  Executions: '実行',
  'Executions over time': '経時的な実行',
  Files: 'ファイル',
  'GB hours (GBH). Compute time based on memory allocated to functions and sites multiplied by execution duration.':
    'GB 時間 (GBH)。Functions とサイトに割り当てられたメモリに実行時間を掛けたコンピュート時間。',
  Inbound: '受信',
  'Loading usage data': '使用量データを読み込み中',
  Outbound: '送信',
  'Requests over time': '経時的なリクエスト',
  'Storage breakdown type': 'ストレージ内訳タイプ',
  'Storage over time': '経時的なストレージ',
  'Top bandwidth consumers': '帯域幅消費上位',
  'Top compute consumers': 'コンピュート消費上位',
  'Top consumers': '消費上位',
  'Top requested endpoints': 'リクエスト数上位のエンドポイント',
  'Top requests': 'リクエスト上位',
  'Try again': '再試行',
  'View all usage': 'すべての使用量を表示',
  "We couldn't fetch usage data from the server. Check your connection and try again.":
    'サーバーから使用量データを取得できませんでした。接続を確認して再試行してください。',
  'vs last week': '先週比',
  // Usage section
  Reads: '読み取り',
  'Read and write operations': '読み取りと書き込みのオペレーション',
  Writes: '書き込み',
  'API Requests': 'API リクエスト',
  'Approaching limit': '上限に近づいています',
  'Export as CSV': 'CSV としてエクスポート',
  'Export as JSON': 'JSON としてエクスポート',
  'Exported as CSV': 'CSV としてエクスポートしました',
  'Exported as JSON': 'JSON としてエクスポートしました',
  'Failed to load usage data': '使用量データの読み込みに失敗しました',
  'High usage': '高使用量',
  'Loading breakdown': '内訳を読み込み中',
  'No usage data available': '使用量データは利用できません',
  Retry: '再試行',
  'Select category': 'カテゴリを選択',
  'Showing up to': '最大表示',
  Unlimited: '無制限',
  Usage: '使用量',
  'Usage Categories': '使用量カテゴリ',
  'Usage categories': '使用量カテゴリ',
  'Usage metrics will appear here once your project starts receiving traffic. Deploy your first function or create some data to get started.':
    'プロジェクトがトラフィックを受信し始めると、使用量メトリクスがここに表示されます。最初の関数をデプロイするか、データを作成して始めましょう。',
  "We couldn't retrieve your usage metrics. This might be a temporary issue. Please try again.":
    '使用量メトリクスを取得できませんでした。一時的な問題の可能性があります。再試行してください。',
  inbound: '受信',
  items: '項目',
  outbound: '送信',
  requests: 'リクエスト',
  used: '使用済み',
  'vs previous period': '前期比',
  'since start of range': '期間の開始から',
  'Monthly active users': '月間アクティブユーザー',
  'OTP attempts': 'OTP 試行',
  'Sign-ups': 'サインアップ',
  'Screenshots generated': '生成されたスクリーンショット',
  'Database reads': 'データベース読み取り',
  'Database writes': 'データベース書き込み',
  Collections: 'コレクション',
  'Total documents': 'ドキュメント合計',
  'Deployment storage': 'デプロイストレージ',
  'Build storage': 'ビルドストレージ',
  'Image transformations': '画像変換',
  'Concurrent connections': '同時接続数',
  'Messages sent': '送信メッセージ',
  'Realtime bandwidth': 'Realtime 帯域幅',
  Topics: 'トピック',
  'SMS messages': 'SMS メッセージ',
  'Events sent': '送信イベント',
  'Events failed': '失敗イベント',
  'Streaming bandwidth': 'ストリーミング帯域幅',
  'Renditions encoded': 'エンコード済みレンディション',
  'Failed renditions': '失敗したレンディション',
  'Encoding GB-hours': 'エンコード GB 時間',
  'Video storage': '動画ストレージ',
  Endpoints: 'エンドポイント',
  'Video ID': '動画ID',
  'By status': 'ステータス別',
  'By model': 'モデル別',
  "Couldn't load AI usage": 'AI 使用量を読み込めませんでした',
  'What AI requests cost and the tokens they used, with breakdowns by model and by status.':
    'AI リクエストのコストと使用トークン数。モデル別とステータス別の内訳を表示します。',
  'AI requests made during the selected period. Every request counts, including the ones that failed.':
    '選択期間中に行われた AI リクエスト。失敗したものも含め、すべてのリクエストがカウントされます。',
  'AI requests during the selected period, by the HTTP status they ended with.':
    '選択期間中の AI リクエスト (終了時の HTTP ステータス別)。',
  'AI requests during the selected period, by the model they asked for.':
    '選択期間中の AI リクエスト (リクエストされたモデル別)。',
  'Input tokens consumed by AI requests during the selected period, including the ones read from the prompt cache. Only answered requests count.':
    '選択期間中に AI リクエストが消費した入力トークン（プロンプトキャッシュから読み込んだものを含む）。応答があったリクエストのみカウントされます。',
  'Output tokens generated by AI requests during the selected period. Only answered requests count.':
    '選択期間中に AI リクエストが生成した出力トークン。応答があったリクエストのみカウントされます。',
  Webhooks: 'Webhook',
  'Function executions': '関数の実行',
  'Site executions': 'サイトの実行',
  'Function GB-hours': '関数 GB 時間',
  'Site GB-hours': 'サイト GB 時間',
  'GB-hours': 'GB 時間',
  users: 'ユーザー',
  attempts: '試行',
  screenshots: 'スクリーンショット',
  reads: '読み取り',
  writes: '書き込み',
  collections: 'コレクション',
  documents: 'ドキュメント',
  bytes: 'バイト',
  'origin images': 'オリジン画像',
  topics: 'トピック',
  events: 'イベント',
  webhooks: 'Webhook',
  executions: '実行',
  GBH: 'GBH',
  GB: 'GB',
  operations: '操作',
  "Couldn't load auth usage": '認証使用量を読み込めませんでした',
  "Couldn't load avatars usage": 'Avatars 使用量を読み込めませんでした',
  "Couldn't load compute usage": 'コンピュート使用量を読み込めませんでした',
  "Couldn't load database usage": 'データベース使用量を読み込めませんでした',
  "Couldn't load messaging usage": 'メッセージング使用量を読み込めませんでした',
  "Couldn't load realtime usage": 'Realtime 使用量を読み込めませんでした',
  "Couldn't load storage usage": 'ストレージ使用量を読み込めませんでした',
  "Couldn't load webhooks usage": 'Webhook 使用量を読み込めませんでした',
  installs: 'インストール',
  'Organizations that installed this app plus users who authorized it, over the last 30 days.':
    '過去30日間にこのアプリをインストールした組織と、アプリを承認したユーザーの合計です。',
  "Couldn't load installs": 'インストール数を読み込めませんでした',
  'Organizations that installed this app plus users who authorized it.':
    'このアプリをインストールした組織と、アプリを承認したユーザーの合計です。',
  "Couldn't load apps usage": 'アプリの使用量を読み込めませんでした',
  'Installs across your OAuth2 apps: organizations that installed an app plus users who authorized one.':
    'OAuth2 アプリ全体のインストール数です。アプリをインストールした組織と、アプリを承認したユーザーの合計です。',
  'OAuth2 apps registered in your project.':
    'プロジェクトに登録されている OAuth2 アプリです。',
  'Installs and registered apps for your OAuth2 server.':
    'OAuth2 サーバーのインストール数と登録済みアプリです。',
  "Couldn't load agent usage": 'Agent 使用量を読み込めませんでした',
  Conversations: '会話',
  'Tool calls': 'ツール呼び出し',
  Memories: 'メモリ',
  Tokens: 'トークン',
  'Input tokens': '入力トークン',
  'Output tokens': '出力トークン',
  conversations: '会話',
  automations: 'オートメーション',
  tokens: 'トークン',
  'Agent runs finished during the selected period. Each completed, failed, or stopped LLM turn counts as one run.':
    '選択期間中に完了した Agent の実行。完了、失敗、または停止した各 LLM ターンが 1 回の実行としてカウントされます。',
  'User messages created during the selected period. Each message you send to the agent counts as one.':
    '選択期間中に作成されたユーザーメッセージ。エージェントに送信する各メッセージが 1 件としてカウントされます。',
  'Conversations created during the selected period. Each new agent conversation counts as one.':
    '選択期間中に作成された会話。新しい各 Agent 会話が 1 件としてカウントされます。',
  'Tool calls finished during the selected period. Each completed tool invocation by the agent counts as one.':
    '選択期間中に完了したツール呼び出し。エージェントが完了した各ツール呼び出しが 1 件としてカウントされます。',
  'Memories written during the selected period. Each memory the agent stores counts as one.':
    '選択期間中に書き込まれたメモリ。エージェントが保存する各メモリが 1 件としてカウントされます。',
  'Automation runs started during the selected period. Each automation execution counts as one.':
    '選択期間中に開始されたオートメーション実行。各オートメーション実行が 1 件としてカウントされます。',
  'Total tokens consumed by the agent during the selected period, including both input and output tokens.':
    '選択期間中にエージェントが消費したトークンの合計 (入力と出力の両方を含む)。',
  'Input tokens consumed by the agent during the selected period.':
    '選択期間中にエージェントが消費した入力トークン。',
  'Output tokens generated by the agent during the selected period.':
    '選択期間中にエージェントが生成した出力トークン。',
  'Agent runs, messages, conversations, tool calls, memories, automations, and token usage.':
    'Agent の実行、メッセージ、会話、ツール呼び出し、メモリ、オートメーション、トークン使用量。',
  'Your personal Agent activity: runs, messages, conversations, tool calls, memories, automations, and tokens.':
    '個人の Agent アクティビティ: 実行、メッセージ、会話、ツール呼び出し、メモリ、オートメーション、トークン。',
  'Your personal Agent activity: tokens, runs, messages, conversations, tool calls, and automations.':
    '個人の Agent アクティビティ: トークン、実行、メッセージ、会話、ツール呼び出し、オートメーション。',
  'Your personal Agent activity: tokens, messages, conversations, tool calls, and automations.':
    '個人の Agent アクティビティ: トークン、メッセージ、会話、ツール呼び出し、オートメーション。',
  'Input and output tokens consumed by the agent during the selected period.':
    '選択期間中にエージェントが消費した入力トークンと出力トークン。',
  'Messages, conversations, and tool calls during the selected period.':
    '選択期間中のメッセージ、会話、ツール呼び出し。',
  'Input and output tokens': '入力と出力のトークン',
  'Rolling monthly active user count over time. Each point is the MAU snapshot at that moment, not new users in that interval. MAU beyond your plan limit may incur additional charges.':
    '経時的な月間アクティブユーザー数。各ポイントはその時点の MAU スナップショットであり、その間隔の新規ユーザーではありません。プラン上限を超える MAU には追加料金が発生する場合があります。',
  'Active users period': 'アクティブユーザーの期間',
  'Daily active': '日間',
  'Weekly active': '週間',
  'Monthly active': '月間',
  'Daily active users': '日間アクティブユーザー',
  'Weekly active users': '週間アクティブユーザー',
  'Rolling weekly active user count over time. Each point is the count of users active since the start of the day 7 days earlier, not new users in that interval.':
    '経時的な週間アクティブユーザー数。各ポイントは 7 日前の日の始まり以降にアクティブだったユーザー数であり、その間隔の新規ユーザーではありません。',
  'Daily active user count over time. Each point is the count of users active since the start of the previous day, not new users in that interval.':
    '経時的な日間アクティブユーザー数。各ポイントは前日の始まり以降にアクティブだったユーザー数であり、その間隔の新規ユーザーではありません。',
  'Phone OTP verification attempts during the selected period. Each SMS or voice OTP sent counts toward your plan limit.':
    '選択期間中の電話 OTP 検証試行。送信された各 SMS または音声 OTP がプラン上限にカウントされます。',
  'New user registrations during the selected period. Net growth in total registered users (account deletions reduce this count).':
    '選択期間中の新規ユーザー登録。登録ユーザー総数の純増 (アカウント削除はこの数を減らします)。',
  'Webpage screenshots generated through the Avatars Screenshots API during the selected period. Each successful screenshot request counts toward your plan limit.':
    '選択期間中に Avatars Screenshots API で生成されたウェブページスクリーンショット。成功した各スクリーンショットリクエストがプラン上限にカウントされます。',
  'Document read operations across all databases. Each row returned counts as one read.':
    'すべてのデータベースにわたるドキュメント読み取り操作。返された各行が 1 回の読み取りとしてカウントされます。',
  'Create, update, and delete operations across all databases. Each mutation counts as one write.':
    'すべてのデータベースにわたる作成、更新、削除操作。各変更が 1 回の書き込みとしてカウントされます。',
  'Total collections (tables) across all databases in your project.':
    'プロジェクト内のすべてのデータベースにわたるコレクション (テーブル) の合計。',
  'Total rows stored across all collections in your project.':
    'プロジェクト内のすべてのコレクションに格納された行の合計。',
  'Total bytes stored across all buckets, including uploaded files and versions. Counts toward your plan storage limit.':
    'アップロードされたファイルとバージョンを含む、すべてのバケットに格納されたバイトの合計。プランのストレージ上限にカウントされます。',
  'Storage used by active function and site deployment artifacts. Deployment files count toward your plan storage limit.':
    'アクティブな関数とサイトのデプロイ成果物で使用されるストレージ。デプロイファイルはプランのストレージ上限にカウントされます。',
  'Storage used by function and site build artifacts and caches. Build files count toward your plan storage limit.':
    '関数とサイトのビルド成果物とキャッシュで使用されるストレージ。ビルドファイルはプランのストレージ上限にカウントされます。',
  'Unique origin images transformed during the selected period. Each origin image is billed once, regardless of how many variants you generate from it.':
    '選択期間中に変換されたユニークなオリジン画像。オリジン画像ごとに 1 回課金され、そこから生成するバリアントの数に関係ありません。',
  'Peak concurrent WebSocket connections during the selected period. Each open client connection counts toward your plan limit.':
    '選択期間中のピーク同時 WebSocket 接続数。開いている各クライアント接続がプラン上限にカウントされます。',
  'Messages sent through the Realtime service during the selected period. Includes server events delivered to subscribed clients.':
    '選択期間中に Realtime サービス経由で送信されたメッセージ。サブスクライブしたクライアントに配信されたサーバーイベントを含みます。',
  'Inbound and outbound data transferred through Realtime WebSocket connections during the selected period.':
    '選択期間中に Realtime WebSocket 接続を通じて転送された受信および送信データ。',
  'Messages sent across all channels (push, email, SMS) during the selected period. Each delivery to an end-user target counts as one message.':
    '選択期間中にすべてのチャンネル (プッシュ、メール、SMS) で送信されたメッセージ。エンドユーザーターゲットへの各配信が 1 メッセージとしてカウントされます。',
  'Messaging topics in your project. Topics group subscribers for broadcast and targeted notifications.':
    'プロジェクト内のメッセージングトピック。トピックはブロードキャストとターゲット通知用にサブスクライバーをグループ化します。',
  'SMS messages sent during the selected period. Each SMS segment delivered to a phone target counts as one message.':
    '選択期間中に送信された SMS メッセージ。電話ターゲットに配信された各 SMS セグメントが 1 メッセージとしてカウントされます。',
  '24h': '24時間',
  '30d': '30日',
  '90d': '90日',
  'Delivery rate': '配信率',
  Deliveries: '配信',
  'No messages sent yet': '送信されたメッセージはまだありません',
  "Couldn't load sent messages": '送信メッセージを読み込めませんでした',
  'No failed deliveries': '配信の失敗はありません',
  "Couldn't load failed deliveries": '失敗した配信を読み込めませんでした',
  "Couldn't load deliveries": '配信を読み込めませんでした',
  'View providers': 'プロバイダーを表示',
  'No provider sent anything in the last 24 hours':
    '過去 24 時間に送信したプロバイダーはありません',
  'Recent messages': '最近のメッセージ',
  'Last 24 hours, all {service} providers':
    '過去 24 時間、すべての {service} プロバイダー',
  'Failed messages': '失敗したメッセージ',
  'Top messages': '上位のメッセージ',
  'Deliveries that did not reach their target during the selected period, such as a provider error, an invalid address or an expired push token.':
    '選択した期間にターゲットへ届かなかった配信です。プロバイダーのエラー、無効なアドレス、期限切れのプッシュトークンなどが含まれます。',
  Sending: '送信中',
  'so far': 'これまで',
  'Scheduled delivery': '予約配信',
  'This message goes out on {date}.':
    'このメッセージは {date} に送信されます。',
  'This message is scheduled.': 'このメッセージは予約済みです。',
  'Reschedule it, or cancel to turn it back into a draft.':
    '日時を変更するか、予約をキャンセルして下書きに戻せます。',
  'What the providers returned for the deliveries that failed.':
    '失敗した配信についてプロバイダーが返したエラーです。',
  'Waiting for the first deliveries': '最初の配信を待っています',
  'No deliveries recorded for this message':
    'このメッセージの配信は記録されていません',
  'Past usage retention': '使用状況の保持期間外',
  'This message was sent more than {days} days ago, longer than your plan keeps usage.':
    'このメッセージは {days} 日以上前に送信されました。ご利用のプランが使用状況を保持する期間を過ぎています。',
  '{from} to {to}': '{from} 〜 {to}',
  'Per minute': '1 分ごと',
  'Per 15 minutes': '15 分ごと',
  'Per hour': '1 時間ごと',
  'Per day': '1 日ごと',
  'Push notification': 'プッシュ通知',
  'No subject': '件名なし',
  'No title': 'タイトルなし',
  CC: 'CC',
  BCC: 'BCC',
  HTML: 'HTML',
  'Plain text': 'プレーンテキスト',
  'Custom data': 'カスタムデータ',
  'Data only': 'データのみ',
  'Data-only push': 'データのみのプッシュ',
  "Devices don't show a notification for this push. Your app receives the custom data below and handles it.":
    'このプッシュではデバイスに通知が表示されません。アプリが下のカスタムデータを受け取って処理します。',
  'Content available': 'Content available',
  '1 character': '1 文字',
  '{count} characters': '{count} 文字',
  'No recipients': '受信者なし',
  'This message has no topics, users or targets.':
    'このメッセージにはトピック、ユーザー、ターゲットがありません。',
  '1 topic': '1 件のトピック',
  '{count} topics': '{count} 件のトピック',
  '1 user': '1 人のユーザー',
  '{count} users': '{count} 人のユーザー',
  '1 target': '1 件のターゲット',
  '{count} targets': '{count} 件のターゲット',
  '1 subscriber': '1 件の購読者',
  '{count} subscribers': '{count} 件の購読者',
  'No provider data': 'プロバイダーのデータはありません',
  'Push device': 'プッシュデバイス',
  Subscribed: '登録日時',
  'Messages that reached the most targets during the selected period.':
    '選択した期間に最も多くのターゲットへ届いたメッセージです。',
  'Deliveries per channel during the selected period, with the share that reached their target.':
    '選択した期間のチャネル別の配信と、ターゲットに届いた割合です。',
  'Deliveries per provider service during the selected period. Providers of the same service are counted together.':
    '選択した期間のプロバイダーサービス別の配信です。同じサービスのプロバイダーはまとめてカウントされます。',
  'Email addresses, phone numbers and push devices your users have registered as messaging targets.':
    'ユーザーがメッセージングのターゲットとして登録したメールアドレス、電話番号、プッシュデバイスです。',
  'Webhook events successfully delivered during the selected period. Each HTTP request sent to your endpoint counts as one event.':
    '選択期間中に正常に配信された Webhook イベント。エンドポイントに送信された各 HTTP リクエストが 1 イベントとしてカウントされます。',
  'Webhook delivery failures during the selected period. Failed attempts include non-2xx responses and connection errors.':
    '選択期間中の Webhook 配信失敗。失敗した試行には 2xx 以外のレスポンスと接続エラーが含まれます。',
  'Webhooks configured in your project. Each webhook subscribes to one or more Appwrite events.':
    'プロジェクトに設定された Webhook。各 Webhook は 1 つ以上の Appwrite イベントをサブスクライブします。',
  'Function and site executions during the selected period. Each HTTP trigger, schedule run, event invocation, or site request counts as one execution.':
    '選択期間中の関数とサイトの実行。各 HTTP トリガー、スケジュール実行、イベント呼び出し、またはサイトリクエストが 1 回の実行としてカウントされます。',
  'Compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to functions and sites multiplied by execution, request handling, and build duration.':
    '選択期間中のコンピュート時間 (ギガバイト時間 GBH で計測)。Functions とサイトに割り当てられたメモリに、実行、リクエスト処理、ビルド時間を掛けた値。',
  'Function executions during the selected period. Each HTTP trigger, schedule run, or event invocation counts as one execution.':
    '選択期間中の関数の実行。各 HTTP トリガー、スケジュール実行、またはイベント呼び出しが 1 回の実行としてカウントされます。',
  'Site executions during the selected period. Each HTTP request served by your site counts toward execution usage.':
    '選択期間中のサイトの実行。サイトが処理した各 HTTP リクエストが実行使用量にカウントされます。',
  'Function compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to functions multiplied by execution and build duration.':
    '選択期間中の関数コンピュート時間 (ギガバイト時間 GBH で計測)。Functions に割り当てられたメモリに実行時間とビルド時間を掛けた値。',
  'Site compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to sites multiplied by request handling and build duration.':
    '選択期間中のサイトコンピュート時間 (ギガバイト時間 GBH で計測)。サイトに割り当てられたメモリにリクエスト処理時間とビルド時間を掛けた値。',
  'Video encoding GB-hours': '動画エンコード GB 時間',
  'Video encoding compute during the selected period, measured in gigabyte-hours (GBH). Encoder memory multiplied by encode duration. Included in GB-hours.':
    '選択期間中の動画エンコードのコンピュート時間 (ギガバイト時間 GBH で計測)。エンコーダーのメモリにエンコード時間を掛けた値。GB 時間に含まれます。',
  'Storage used by video renditions, captions, and thumbnail timelines. Counts toward your plan storage limit.':
    '動画のレンディション、字幕、サムネイルタイムラインが使用するストレージ。プランのストレージ上限に含まれます。',
  'Top storage buckets': 'ストレージバケット上位',
  'Top buckets by origin images': 'オリジン画像別バケット上位',
  'Top executed functions': '実行数上位の関数',
  'Top executed sites': '実行数上位のサイト',
  'Top function compute consumers': '関数コンピュート消費上位',
  'Top site compute consumers': 'サイトコンピュート消費上位',
  'Total inbound and outbound network traffic during the selected period. Includes API responses, file transfers, and function I/O.':
    '選択期間中の受信および送信ネットワークトラフィックの合計。API レスポンス、ファイル転送、関数 I/O を含みます。',
  'Total API requests during the selected period. Each call to your project endpoint counts as one request.':
    '選択期間中の API リクエスト合計。プロジェクトエンドポイントへの各呼び出しが 1 リクエストとしてカウントされます。',
  Paths: 'パス',
  'HTTP methods': 'HTTP メソッド',
  'Status codes': 'ステータスコード',
  Services: 'サービス',
  Hostnames: 'ホスト名',
  'IP addresses': 'IP アドレス',
  'Operating systems': 'オペレーティングシステム',
  'Client types': 'クライアントタイプ',
  Clients: 'クライアント',
  Resources: 'リソース',
  'Resource types': 'リソースタイプ',
  'Resource ID': 'リソース ID',
  'Resource breakdown dimension': 'リソース内訳ディメンション',
  'Bandwidth (MB)': '帯域幅 (MB)',
  'Messages/min': 'メッセージ/分',
  'API endpoint paths with the highest request volume.':
    'リクエスト量が最も多い API エンドポイントパス。',
  'Request volume grouped by HTTP method.':
    'HTTP メソッド別にグループ化されたリクエスト量。',
  'Request volume grouped by HTTP response status.':
    'HTTP レスポンスステータス別にグループ化されたリクエスト量。',
  'Request volume grouped by Appwrite service segment.':
    'Appwrite サービスセグメント別にグループ化されたリクエスト量。',
  'Request volume grouped by caller country.':
    '呼び出し元の国別にグループ化されたリクエスト量。',
  'Request volume grouped by caller city.':
    '呼び出し元の都市別にグループ化されたリクエスト量。',
  'Request volume grouped by caller internet service provider.':
    '呼び出し元の ISP 別にグループ化されたリクエスト量。',
  'Request volume grouped by caller autonomous system number.':
    '呼び出し元の AS 番号別にグループ化されたリクエスト量。',
  'Request volume grouped by caller autonomous system organization.':
    '呼び出し元の AS 組織別にグループ化されたリクエスト量。',
  'Request volume grouped by caller connection type.':
    '呼び出し元の接続タイプ別にグループ化されたリクエスト量。',
  'Request volume grouped by caller connection usage type.':
    '呼び出し元の接続用途タイプ別にグループ化されたリクエスト量。',
  'Request volume grouped by caller connection organization.':
    '呼び出し元の接続組織別にグループ化されたリクエスト量。',
  'Request volume grouped by caller hostname.':
    '呼び出し元のホスト名別にグループ化されたリクエスト量。',
  'Request volume grouped by caller IP address.':
    '呼び出し元の IP アドレス別にグループ化されたリクエスト量。',
  'Request volume grouped by client operating system.':
    'クライアントのオペレーティングシステム別にグループ化されたリクエスト量。',
  'Request volume grouped by client type.':
    'クライアントタイプ別にグループ化されたリクエスト量。',
  'Request volume grouped by client name.':
    'クライアント名別にグループ化されたリクエスト量。',
  'Request volume grouped by device classification.':
    'デバイス分類別にグループ化されたリクエスト量。',
  'Request volume grouped by SDK and version.':
    'SDK とバージョン別にグループ化されたリクエスト量。',
  'Request volume grouped by resource ID.':
    'リソース ID 別にグループ化されたリクエスト量。',
  'Request volume grouped by resource type.':
    'リソースタイプ別にグループ化されたリクエスト量。',
  'Endpoint paths with the highest bandwidth consumption.':
    '帯域幅消費が最も多いエンドポイントパス。',
  'Bandwidth grouped by HTTP method.':
    'HTTP メソッド別にグループ化された帯域幅。',
  'Bandwidth grouped by HTTP response status.':
    'HTTP レスポンスステータス別にグループ化された帯域幅。',
  'Bandwidth grouped by Appwrite service segment.':
    'Appwrite サービスセグメント別にグループ化された帯域幅。',
  'Bandwidth grouped by caller country.':
    '呼び出し元の国別にグループ化された帯域幅。',
  'Bandwidth grouped by caller city.':
    '呼び出し元の都市別にグループ化された帯域幅。',
  'Bandwidth grouped by caller internet service provider.':
    '呼び出し元の ISP 別にグループ化された帯域幅。',
  'Bandwidth grouped by caller autonomous system number.':
    '呼び出し元の AS 番号別にグループ化された帯域幅。',
  'Bandwidth grouped by caller autonomous system organization.':
    '呼び出し元の AS 組織別にグループ化された帯域幅。',
  'Bandwidth grouped by caller connection type.':
    '呼び出し元の接続タイプ別にグループ化された帯域幅。',
  'Bandwidth grouped by caller connection usage type.':
    '呼び出し元の接続用途タイプ別にグループ化された帯域幅。',
  'Bandwidth grouped by caller connection organization.':
    '呼び出し元の接続組織別にグループ化された帯域幅。',
  'Bandwidth grouped by caller hostname.':
    '呼び出し元のホスト名別にグループ化された帯域幅。',
  'Bandwidth grouped by caller IP address.':
    '呼び出し元の IP アドレス別にグループ化された帯域幅。',
  'Bandwidth grouped by client operating system.':
    'クライアントのオペレーティングシステム別にグループ化された帯域幅。',
  'Bandwidth grouped by client type.':
    'クライアントタイプ別にグループ化された帯域幅。',
  'Bandwidth grouped by client name.':
    'クライアント名別にグループ化された帯域幅。',
  'Bandwidth grouped by device classification.':
    'デバイス分類別にグループ化された帯域幅。',
  'Bandwidth grouped by SDK and version.':
    'SDK とバージョン別にグループ化された帯域幅。',
  'Bandwidth grouped by resource ID.':
    'リソース ID 別にグループ化された帯域幅。',
  'Bandwidth grouped by resource type.':
    'リソースタイプ別にグループ化された帯域幅。',
  SDK: 'SDK',
  'SDK version': 'SDK バージョン',
  'Caller city': '呼び出し元の都市',
  'AS number': 'AS 番号',
  'AS organization': 'AS 組織',
  'Connection usage type': '接続用途タイプ',
  'Connection organization': '接続組織',
  ISPs: 'ISP',
  'AS numbers': 'AS 番号',
  'AS organizations': 'AS 組織',
  'Connection types': '接続タイプ',
  'Connection usage types': '接続用途タイプ',
  'Connection organizations': '接続組織',
  'API paths': 'API パス',
  'Operations grouped by database.': 'データベース別にグループ化された操作。',
  'Operations grouped by resource.': 'リソース別にグループ化された操作。',
  'Operations grouped by caller IP address.':
    '呼び出し元の IP アドレス別にグループ化された操作。',
  'Operations grouped by Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).':
    'Appwrite データベース API (TablesDB、DocumentsDB、VectorsDB、レガシー) 別にグループ化された操作。',
  'API endpoint paths driving database operations.':
    'データベース操作を駆動する API エンドポイントパス。',
  'API endpoint paths with the highest operation volume.':
    '操作量が最も多い API エンドポイントパス。',
  'Operations grouped by HTTP method.':
    'HTTP メソッド別にグループ化された操作。',
  'Reads breakdown': '読み取りの内訳',
  'Writes breakdown': '書き込みの内訳',
  'Operations grouped by Appwrite database API (TablesDB, DocumentsDB, VectorsDB).':
    'Appwrite データベース API (TablesDB、DocumentsDB、VectorsDB) 別にグループ化された操作。',
  'Operations grouped by caller country.':
    '呼び出し元の国別にグループ化された操作。',
  'Operations grouped by database or table.':
    'データベースまたはテーブル別にグループ化された操作。',
  'Top databases and tables by operation volume. Click a row to filter the charts.':
    '操作量が最も多いデータベースとテーブル。行をクリックするとチャートをフィルタできます。',
  'Top databases by operation volume. Click a row to filter the charts.':
    '操作量が最も多いデータベース。行をクリックするとチャートをフィルタできます。',
  'Top tables by operation volume. Click a row to filter the charts.':
    '操作量が最も多いテーブル。行をクリックするとチャートをフィルタできます。',
  'Share of operations on databases versus tables (collections).':
    'データベースとテーブル (コレクション) の操作の内訳。',
  'Operations by HTTP method. For writes, this separates creates, updates, and deletes.':
    'HTTP メソッド別の操作。書き込みでは作成・更新・削除を分けて表示します。',
  'API endpoint paths driving the most database operations.':
    'データベース操作が最も多い API エンドポイントパス。',
  'Operations by Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).':
    'Appwrite データベース API (TablesDB、DocumentsDB、VectorsDB、レガシー) 別の操作。',
  'Caller IP addresses with the highest operation volume.':
    '操作量が最も多い呼び出し元 IP アドレス。',
  Products: '製品',
  Avatars: 'アバター',
  'API request volume and breakdowns across paths, methods, status codes, and client attributes.':
    'パス、メソッド、ステータスコード、クライアント属性にわたる API リクエスト量と内訳。',
  'Network bandwidth consumption with breakdowns across paths, services, and client attributes.':
    'パス、サービス、クライアント属性にわたる内訳付きのネットワーク帯域幅消費。',
  'Database operations including reads, writes, and resource counts.':
    '読み取り、書き込み、リソース数を含むデータベース操作。',
  'WebSocket connections, messages sent, and bandwidth for live data synchronization.':
    'ライブデータ同期のための WebSocket 接続、送信メッセージ、帯域幅。',
  'Authentication metrics including daily, weekly and monthly active users, phone OTP usage, and sign-up activity.':
    '日間・週間・月間アクティブユーザー、電話 OTP 使用量、サインアップアクティビティを含む認証メトリクス。',
  'Combined function and site executions plus compute time across your project.':
    'プロジェクト全体の関数とサイトの実行とコンピュート時間の合計。',
  'Function executions and compute time during the selected period.':
    '選択期間中の関数の実行とコンピュート時間。',
  'Site executions and compute time during the selected period.':
    '選択期間中のサイトの実行とコンピュート時間。',
  'Avatars API usage for webpage screenshots and other generated assets.':
    'ウェブページスクリーンショットとその他の生成アセット向けの Avatars API 使用量。',
  'Push notifications, emails, and SMS messages sent through the messaging service.':
    'メッセージングサービス経由で送信されたプッシュ通知、メール、SMS メッセージ。',
  'Webhook event deliveries and configured endpoints for Appwrite event notifications.':
    'Appwrite イベント通知用の Webhook イベント配信と設定されたエンドポイント。',
  'File, deployment, and build storage usage, plus billable image transformations.':
    'ファイル、デプロイ、ビルドのストレージ使用量、および課金対象の画像変換。',
  'Function Executions': '関数の実行',
  'GB-Hours': 'GB 時間',
  'Monthly Active Users': '月間アクティブユーザー',
  'OTP Attempts': 'OTP 試行',
  'Database Reads': 'データベース読み取り',
  'Database Writes': 'データベース書き込み',
  'Total Documents': 'ドキュメント合計',
  'Storage Used': '使用ストレージ',
  'File Operations': 'ファイル操作',
  'Bandwidth Egress': '帯域幅送信',
  'Bandwidth Ingress': '帯域幅受信',
  'Messages Sent': '送信メッセージ',
  'SMS Messages': 'SMS メッセージ',
  'Screenshots Generated': '生成されたスクリーンショット',
  'Events Sent': '送信イベント',
  'Events Failed': '失敗イベント',
  'Function executions and compute resources consumed by your serverless functions.':
    'サーバーレス関数で消費される関数の実行とコンピュートリソース。',
  'Total number of function invocations during this billing cycle. Each time a function is triggered (via HTTP, schedule, or event), it counts as one execution. Executions beyond your plan limit are billed at $0.50 per 1,000 executions.':
    'この請求サイクル中の関数呼び出しの合計。関数がトリガーされるたび (HTTP、スケジュール、イベント経由)、1 回の実行としてカウントされます。プラン上限を超える実行は 1,000 回あたり $0.50 で課金されます。',
  'Compute time measured in gigabyte-hours. This represents the memory allocated to your functions multiplied by execution duration. A function using 512MB for 2 hours consumes 1 GB-hour. Additional GB-hours are billed at $0.15 per GB-hour.':
    'ギガバイト時間で計測されるコンピュート時間。Functions に割り当てられたメモリに実行時間を掛けた値を表します。512MB を 2 時間使用する関数は 1 GB 時間を消費します。追加の GB 時間は GB 時間あたり $0.15 で課金されます。',
  'Authentication metrics including active users, OTP usage, and sign-up activity.':
    'アクティブユーザー、OTP 使用量、サインアップアクティビティを含む認証メトリクス。',
  'Unique users who have authenticated at least once during the billing cycle. This includes all authentication methods (email, OAuth, phone, etc.). MAU beyond your plan limit are billed at $0.02 per user.':
    '請求サイクル中に少なくとも 1 回認証したユニークユーザー。すべての認証方法 (メール、OAuth、電話など) を含みます。プラン上限を超える MAU はユーザーあたり $0.02 で課金されます。',
  'One-time password verification attempts via SMS or email. Each OTP sent counts toward this limit. Additional OTP messages are billed at $0.05 per message for email and $0.10 for SMS.':
    'SMS またはメール経由のワンタイムパスワード検証試行。送信された各 OTP がこの上限にカウントされます。追加の OTP メッセージは、メール $0.05/件、SMS $0.10/件で課金されます。',
  'New user registrations during this billing cycle. This metric helps you track user growth and onboarding patterns. Sign-ups are not directly limited but contribute to your MAU count.':
    'この請求サイクル中の新規ユーザー登録。このメトリクスはユーザー成長とオンボーディングパターンの追跡に役立ちます。サインアップは直接制限されませんが、MAU 数に寄与します。',
  'Total document read operations across all databases. Each query that retrieves documents counts as reads (one per document returned). Reads beyond your plan limit are billed at $0.30 per 1,000,000 reads.':
    'すべてのデータベースにわたるドキュメント読み取り操作の合計。ドキュメントを取得する各クエリが読み取りとしてカウントされます (返されたドキュメントごとに 1 回)。プラン上限を超える読み取りは 100 万回あたり $0.30 で課金されます。',
  'Total document write operations (create, update, delete) across all databases. Each mutation counts as one write. Writes beyond your plan limit are billed at $1.00 per 1,000,000 writes.':
    'すべてのデータベースにわたるドキュメント書き込み操作 (作成、更新、削除) の合計。各変更が 1 回の書き込みとしてカウントされます。プラン上限を超える書き込みは 100 万回あたり $1.00 で課金されます。',
  'Total number of collections (tables) across all databases. Collections define your data schema and indexes. Additional collections beyond your plan limit require a plan upgrade.':
    'すべてのデータベースにわたるコレクション (テーブル) の合計。コレクションはデータスキーマとインデックスを定義します。プラン上限を超える追加コレクションにはプランのアップグレードが必要です。',
  'Total number of documents stored across all collections. This represents your data volume. Document storage is not directly limited but contributes to your storage usage.':
    'すべてのコレクションに格納されたドキュメントの合計。データ量を表します。ドキュメントストレージは直接制限されませんが、ストレージ使用量に寄与します。',
  'File storage usage and operations for your storage buckets.':
    'ストレージバケットのファイルストレージ使用量と操作。',
  'Total bytes stored across all buckets. This includes all uploaded files and their versions. Storage beyond your plan limit is billed at $0.03 per GB per month.':
    'すべてのバケットに格納されたバイトの合計。アップロードされたすべてのファイルとそのバージョンを含みます。プラン上限を超えるストレージは GB あたり月 $0.03 で課金されます。',
  'Total file operations including uploads, downloads, and deletions. Each API call to the storage service counts as one operation. Additional operations are billed at $0.10 per 10,000 operations.':
    'アップロード、ダウンロード、削除を含むファイル操作の合計。ストレージサービスへの各 API 呼び出しが 1 操作としてカウントされます。追加操作は 10,000 回あたり $0.10 で課金されます。',
  'Network bandwidth consumption for API requests and file transfers.':
    'API リクエストとファイル転送のネットワーク帯域幅消費。',
  'Data transferred out from Appwrite to your users. This includes API responses, file downloads, and function outputs. Egress beyond your plan limit is billed at $0.09 per GB.':
    'Appwrite からユーザーに転送されたデータ。API レスポンス、ファイルダウンロード、関数出力を含みます。プラン上限を超える送信は GB あたり $0.09 で課金されます。',
  'Data transferred into Appwrite from your users. This includes API requests, file uploads, and function inputs. Ingress is typically unlimited and not billed separately.':
    'ユーザーから Appwrite に転送されたデータ。API リクエスト、ファイルアップロード、関数入力を含みます。受信は通常無制限で、別途課金されません。',
  'WebSocket connections for real-time data synchronization.':
    'リアルタイムデータ同期のための WebSocket 接続。',
  'Peak number of simultaneous WebSocket connections. This represents users actively subscribed to real-time updates. Connections beyond your plan limit may be queued or rejected.':
    '同時 WebSocket 接続のピーク数。リアルタイム更新をアクティブにサブスクライブしているユーザーを表します。プラン上限を超える接続はキューに入れられるか拒否される場合があります。',
  'Total messages sent across all channels (push, email, SMS). Each notification or message counts toward this limit. Additional messages are billed based on the channel type.':
    'すべてのチャンネル (プッシュ、メール、SMS) で送信されたメッセージの合計。各通知またはメッセージがこの上限にカウントされます。追加メッセージはチャンネルタイプに基づいて課金されます。',
  'Number of messaging topics for organizing subscribers. Topics allow you to group users for targeted notifications. Additional topics beyond your plan limit require a plan upgrade.':
    'サブスクライバーを整理するためのメッセージングトピック数。トピックにより、ターゲット通知用にユーザーをグループ化できます。プラン上限を超える追加トピックにはプランのアップグレードが必要です。',
  'SMS messages sent for authentication or notifications. SMS is billed separately at carrier rates. Each SMS segment (160 characters) counts as one message.':
    '認証または通知用に送信された SMS メッセージ。SMS はキャリア料金で別途課金されます。各 SMS セグメント (160 文字) が 1 メッセージとしてカウントされます。',
  'Webpage screenshots captured through the Avatars Screenshots API. Each successful request counts toward your monthly plan limit. Additional screenshots are billed per capture on paid plans.':
    'Avatars Screenshots API でキャプチャされたウェブページスクリーンショット。成功した各リクエストが月間プラン上限にカウントされます。追加のスクリーンショットは有料プランでキャプチャごとに課金されます。',
  'Webhook events successfully delivered to your endpoints. Each HTTP request sent counts as one event.':
    'エンドポイントに正常に配信された Webhook イベント。送信された各 HTTP リクエストが 1 イベントとしてカウントされます。',
  'Webhook delivery failures including non-2xx responses and connection errors.':
    '2xx 以外のレスポンスと接続エラーを含む Webhook 配信失敗。',
  'Number of webhooks configured in your project. Each webhook can subscribe to multiple Appwrite events.':
    'プロジェクトに設定された Webhook の数。各 Webhook は複数の Appwrite イベントをサブスクライブできます。',
  // Settings (domains, webhooks, migrations, SMTP, overview, git)
  '(Database name, Username, Password). Admin Secret is used for files.':
    '(データベース名、ユーザー名、パスワード)。ファイルには Admin Secret を使用します。',
  '(Endpoint and API key). Use the': '(エンドポイントと API キー)。次を使用:',
  '(Host, Port, Username, Password) and':
    '(ホスト、ポート、ユーザー名、パスワード) と',
  '(Region, Subdomain, Admin Secret) and':
    '(リージョン、サブドメイン、Admin Secret) と',
  'A list of domain providers and their DNS settings is available':
    'ドメインプロバイダーとその DNS 設定のリストが利用可能です',
  'API Endpoint': 'API エンドポイント',
  'API credentials': 'API 認証情報',
  Access: 'アクセス',
  Account: 'アカウント',
  'Actions for': 'アクション:',
  'Add API domain': 'API ドメインの追加',
  'Add a Git installation to your project so you can connect repositories later through your function or site settings.':
    'Git インストールをプロジェクトに追加し、後で関数またはサイト設定からリポジトリを接続できるようにします。',
  'Add a custom domain to serve your Appwrite API on your own domain':
    '独自ドメインで Appwrite API を提供するカスタムドメインを追加',
  'Add an installation to connect repositories':
    'リポジトリを接続するインストールを追加',
  'Add installation': 'インストールの追加',
  'Add the following nameservers on your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.':
    'DNS プロバイダーに次のネームサーバーを追加してください。DNS の変更が完全に反映されるまで最大 48 時間かかる場合があります。',
  'Add the following record(s) to your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.':
    'DNS プロバイダーに次のレコードを追加してください。DNS の変更が完全に反映されるまで最大 48 時間かかる場合があります。',
  'Adding...': '追加中...',
  'Admin secret': 'Admin secret',
  'All project protocols will be enabled.':
    'すべてのプロジェクトプロトコルが有効になります。',
  'All protocols for': 'すべてのプロトコル:',
  'All services for': 'すべてのサービス:',
  'Are you sure you want to disable all protocols? This will disable client access over those protocols until they are re-enabled.':
    'すべてのプロトコルを無効にしてもよろしいですか? 再有効化されるまで、これらのプロトコル経由のクライアントアクセスが無効になります。',
  'Are you sure you want to disconnect this git installation?':
    'この Git インストールを切断してもよろしいですか?',
  'Are you sure you want to disconnect this git installation? This will affect future deployments to the following sites and functions:':
    'この Git インストールを切断してもよろしいですか? 次のサイトと Functions への今後のデプロイに影響します:',
  Authentication: '認証',
  'Before installing Git in a locally hosted Appwrite project, ensure your environment variables are configured.':
    'ローカルホストの Appwrite プロジェクトに Git をインストールする前に、環境変数が設定されていることを確認してください。',
  'Certificate verification (SSL/TLS)': '証明書の検証 (SSL/TLS)',
  'Choose services you wish to enable or disable for the client API. When disabled, the services are not accessible to client SDKs but remain accessible to server SDKs.':
    'クライアント API で有効または無効にするサービスを選択してください。無効にすると、クライアント SDK からはアクセスできませんが、サーバー SDK からは引き続きアクセス可能です。',
  'Choose which resources to migrate. You do not need to keep the Console open; the migration continues in the background. After migrating, add platforms in Overview → Integrations → Platforms and set permissions on migrated resources.':
    '移行するリソースを選択してください。コンソールを開いたままにする必要はありません。移行はバックグラウンドで続行されます。移行後、概要 → 統合 → プラットフォームでプラットフォームを追加し、移行されたリソースに権限を設定してください。',
  Complete: '完了',
  Configure: '設定',
  'Configure a custom SMTP server to send emails from your own domain. This allows you to customize email templates and prevents emails from being labeled as spam.':
    '独自ドメインからメールを送信するカスタム SMTP サーバーを設定します。メールテンプレートをカスタマイズでき、メールがスパムとしてラベル付けされるのを防ぎます。',
  'Configure security settings for your webhook':
    'Webhook のセキュリティ設定を構成',
  'Connect to GitHub': 'GitHub に接続',
  'Connect to GitLab': 'GitLab に接続',
  'Connect with GitHub': 'GitHub と接続',
  'Connect with GitLab': 'GitLab と接続',
  'Add GitHub account': 'GitHub アカウントを追加',
  'Add GitLab account': 'GitLab アカウントを追加',
  'Switch Git Provider': 'Git プロバイダーを切り替え',
  'Consider the following before transferring your project:':
    'プロジェクトを転送する前に、次を考慮してください:',
  'Copy domain': 'ドメインをコピー',
  'Copy secret': 'シークレットをコピー',
  'Create webhook': 'Webhook の作成',
  'Custom SMTP is available on Appwrite Cloud Pro and higher plans.':
    'カスタム SMTP は Appwrite Cloud Pro 以上のプランで利用できます。',
  'Custom SMTP server': 'カスタム SMTP サーバー',
  'Custom domains': 'カスタムドメイン',
  'DNS Records': 'DNS レコード',
  'Database (optional)': 'データベース (任意)',
  'Database host': 'データベースホスト',
  'Database settings': 'データベース設定',
  Date: '日付',
  'Defaults to subdomain': 'デフォルトはサブドメイン',
  'Delete Project': 'プロジェクトの削除',
  'Delete domain': 'ドメインの削除',
  'Delete project': 'プロジェクトの削除',
  'Delete webhook': 'Webhook の削除',
  'Depending on your role in the target organization, your level of access may change after transfer.':
    '転送先組織での役割によって、アクセスレベルが変更される場合があります。',
  Destination: '転送先',
  'Disable all': 'すべて無効化',
  'Disable all protocols': 'すべてのプロトコルを無効化',
  'Disconnect installation': 'インストールの切断',
  'Domain added successfully': 'ドメインを追加しました',
  'Domain is required': 'ドメインは必須です',
  'Domain verification failed. Please check your domain settings or try again later.':
    'ドメインの検証に失敗しました。ドメイン設定を確認するか、後でもう一度お試しください。',
  'Domain verified successfully': 'ドメインを検証しました',
  'Duplicate rows': '行の重複',
  'Enable all': 'すべて有効化',
  'Enable all protocols': 'すべてのプロトコルを有効化',
  'Enable custom SMTP server': 'カスタム SMTP サーバーを有効化',
  'Enable custom SMTP to send a test email.':
    'テストメールを送信するにはカスタム SMTP を有効にしてください。',
  Endpoint: 'エンドポイント',
  'Enter a webhook URL.': 'Webhook URL を入力してください。',
  'Enter a webhook name.': 'Webhook 名を入力してください。',
  'Enter password': 'パスワードを入力',
  'Enter project name': 'プロジェクト名を入力',
  'Enter the domain name you want to use for your API endpoint.':
    'API エンドポイントに使用するドメイン名を入力してください。',
  'Enter the webhook name and URL': 'Webhook 名と URL を入力',
  'Enter username': 'ユーザー名を入力',
  'Enter webhook name': 'Webhook 名を入力',
  Fail: '失敗',
  'Failed to create webhook': 'Webhook の作成に失敗しました',
  'Failed to delete domain': 'ドメインの削除に失敗しました',
  'Failed to delete project': 'プロジェクトの削除に失敗しました',
  'Failed to delete webhook': 'Webhook の削除に失敗しました',
  'Failed to disconnect installation': 'インストールの切断に失敗しました',
  'Failed to load DNS instructions. Please try again.':
    'DNS 手順の読み込みに失敗しました。再試行してください。',
  'The resource counts could not be loaded. You can still start the migration.':
    'リソース数を読み込めませんでした。移行はこのまま開始できます。',
  'Failed to load report': 'レポートの読み込みに失敗しました',
  'Failed to retry verification': '検証の再試行に失敗しました',
  'Failed to rotate secret': 'シークレットのローテーションに失敗しました',
  'Failed to send test email': 'テストメールの送信に失敗しました',
  'Failed to start migration': '移行の開始に失敗しました',
  'Failed to update SMTP settings': 'SMTP 設定の更新に失敗しました',
  'Failed to update project name': 'プロジェクト名の更新に失敗しました',
  'Failed to update protocol': 'プロトコルの更新に失敗しました',
  'Failed to update protocols': 'プロトコルの更新に失敗しました',
  'Failed to update service': 'サービスの更新に失敗しました',
  'Failed to update services': 'サービスの更新に失敗しました',
  'Failed to update webhook': 'Webhook の更新に失敗しました',
  'Features and usage': '機能と使用量',
  'Fill in sender name, sender email, server host, port, and password (for new setups) before sending a test email.':
    'テストメールを送信する前に、送信者名、送信者メール、サーバーホスト、ポート、パスワード (新規セットアップの場合) を入力してください。',
  'Find these in your NHost project:': 'NHost プロジェクトで次を確認:',
  'Git installation has been successfully updated':
    'Git インストールを更新しました',
  'Git installation has imported to your project':
    'Git インストールをプロジェクトにインポートしました',
  'Global variables': 'グローバル変数',
  'GraphQL API access for queries and mutations.':
    'クエリとミューテーション用の GraphQL API アクセス。',
  'Manage project variables': 'プロジェクト変数を管理',
  'Import all deployments that are not currently active.':
    '現在アクティブでないすべてのデプロイをインポートします。',
  'Import all environment variables.': 'すべての環境変数をインポートします。',
  'Import all rows inside tables.':
    'テーブル内のすべての行をインポートします。',
  'Import all teams and the team memberships of your users.':
    'すべてのチームとユーザーのチームメンバーシップをインポートします。',
  'Import data': 'データのインポート',
  'Import data from another platform or export your project data':
    '別のプラットフォームからデータをインポートするか、プロジェクトデータをエクスポート',
  'Import from': 'インポート元',
  'Import from Appwrite Cloud. Enter the endpoint (with region), project ID, and a server API key with read scopes for the resources you want to migrate.':
    'Appwrite Cloud からインポートします。エンドポイント (リージョン付き)、プロジェクト ID、移行するリソースの読み取りスコープを持つサーバー API キーを入力してください。',
  'Import from a self-hosted Appwrite instance. Enter the endpoint, project ID, and a server API key with read scopes for the resources you want to migrate.':
    'セルフホストの Appwrite インスタンスからインポートします。エンドポイント、プロジェクト ID、移行するリソースの読み取りスコープを持つサーバー API キーを入力してください。',
  'In Supabase:': 'Supabase で:',
  'Include environment variables': '環境変数を含める',
  'Include inactive deployments': '非アクティブなデプロイを含める',
  'Include rows': '行を含める',
  'Include teams': 'チームを含める',
  'Installing Git on a self-hosted instance':
    'セルフホストインスタンスへの Git のインストール',
  'Invalid format': '無効な形式',
  'It will stop receiving events immediately. This action cannot be undone.':
    'イベントの受信はすぐに停止します。この操作は元に戻せません。',
  'Last deployed:': '最終デプロイ:',
  'Leave blank to keep the current password. Re-enter it when changing the host, port, or secure protocol.':
    '空欄のままにすると、現在のパスワードが保持されます。ホスト、ポート、またはセキュアプロトコルを変更する場合は、パスワードを再入力してください。',
  'Leave blank to keep existing': '空欄のままにすると既存の値を保持',
  'Leave empty to auto-generate': '空欄の場合は自動生成',
  'Leave empty to clear the whole project':
    '空欄のままにするとプロジェクト全体をクリア',
  'Leave empty to clear the whole collection':
    '空欄のままにするとコレクション全体をクリア',
  'Leave empty to block all': '空欄のままにするとすべてをブロック',
  'Enter project ID': 'プロジェクト ID を入力',
  'Leave this empty to rotate the webhook secret automatically, or enter a value to set a custom secret.':
    '空欄のままにすると Webhook シークレットが自動的にローテーションされます。値を入力するとカスタムシークレットを設定できます。',
  'Loading organizations...': '組織を読み込み中...',
  Locale: 'ロケール',
  'Maximum recipients reached.': '受信者の上限に達しました。',
  'Members who are not part of the destination organization will lose access and must be invited to the new organization to regain access.':
    '転送先組織のメンバーでないメンバーはアクセスを失い、新しい組織に招待されてアクセスを回復する必要があります。',
  'Migration ID': '移行 ID',
  'Migration details': '移行の詳細',
  'Migration errors': '移行エラー',
  'Migration started': '移行を開始しました',
  Migrations: 'マイグレーション',
  'Migrations are non-destructive. $createdAt and $updatedAt may be set to the migration date.':
    'マイグレーションは非破壊的です。$createdAt と $updatedAt は移行日に設定される場合があります。',
  'Migrations import users, databases, and storage from an external platform into this project. Data is not deleted from the source.':
    'マイグレーションは外部プラットフォームからユーザー、データベース、ストレージをこのプロジェクトにインポートします。ソースからデータは削除されません。',
  'Move this project to another organization in your account. Ownership updates immediately; no data is imported.':
    'このプロジェクトをアカウント内の別の組織に移動します。所有権はすぐに更新されます。データはインポートされません。',
  'Move to': '移動先',
  'Name must be between 1 and': '名前は 1 から',
  'No events selected': 'イベントが選択されていません',
  'No installation was added to the project yet':
    'プロジェクトにインストールがまだ追加されていません',
  'No installations found': 'インストールが見つかりません',
  'No logs available': 'ログは利用できません',
  'No migrations yet': 'マイグレーションがまだありません',
  'No other organizations available': '他に利用可能な組織がありません',
  'No status data yet': 'ステータスデータがまだありません',
  'No webhooks yet': 'Webhook がまだありません',
  'Only Firestore is supported; Realtime Database is not. OAuth users and functions are not migrated automatically.':
    'Firestore のみサポートされています。Realtime Database はサポートされていません。OAuth ユーザーと Functions は自動的に移行されません。',
  'Optional. Email address where replies will be sent.':
    '任意。返信先のメールアドレス。',
  Or: 'または',
  Organization: '組織',
  Overwrite: '上書き',
  Owner: 'オーナー',
  'POST URL': 'POST URL',
  'Paste the full service account JSON object...':
    'サービスアカウント JSON オブジェクト全体を貼り付け...',
  Pending: '保留中',
  'Permanently delete this project and all associated data. This action cannot be undone.':
    'このプロジェクトと関連するすべてのデータを完全に削除します。この操作は元に戻せません。',
  'Permanently delete this webhook. It will stop receiving events immediately. This action cannot be undone.':
    'この Webhook を完全に削除します。イベントの受信はすぐに停止します。この操作は元に戻せません。',
  'Please fill endpoint, project ID, and API key':
    'エンドポイント、プロジェクト ID、API キーを入力してください',
  'Please fill required NHost fields':
    '必須の NHost フィールドを入力してください',
  'Please fill required Supabase fields':
    '必須の Supabase フィールドを入力してください',
  'Please paste the service account JSON':
    'サービスアカウント JSON を貼り付けてください',
  'PostgreSQL-specific features are not migrated. OAuth users and functions are not migrated automatically.':
    'PostgreSQL 固有の機能は移行されません。OAuth ユーザーと Functions は自動的に移行されません。',
  'Press Enter, Space, or comma to add each address. You can paste multiple addresses separated by commas or spaces. Up to':
    '各アドレスを追加するには Enter、Space、またはカンマを押してください。カンマまたはスペースで区切られた複数のアドレスを貼り付けできます。最大',
  Progress: '進捗',
  'Project Settings → API': 'プロジェクト設定 → API',
  'Project Settings → Database': 'プロジェクト設定 → データベース',
  'Project name has been updated': 'プロジェクト名を更新しました',
  'Project not found': 'プロジェクトが見つかりません',
  'Project variables': 'プロジェクト変数',
  Protocol: 'プロトコル',
  'Protocol settings control access through REST, GraphQL, and WebSocket APIs independently from service-level access.':
    'プロトコル設定は、サービスレベルのアクセスとは独立して、REST、GraphQL、WebSocket API 経由のアクセスを制御します。',
  Protocols: 'プロトコル',
  'Realtime subscriptions over WebSocket connections.':
    'WebSocket 接続経由の Realtime サブスクリプション。',
  Recipients: '受信者',
  'Region:': 'リージョン:',
  'Reply to': '返信先',
  'Resolve migration issues': '移行の問題を解決',
  'Retry domain verification for': 'ドメイン検証を再試行:',
  'Retry verification': '検証の再試行',
  'Rotate secret': 'シークレットのローテーション',
  'Rotate webhook secret': 'Webhook シークレットのローテーション',
  SMTP: 'SMTP',
  'SMTP server has been disabled.': 'SMTP サーバーを無効にしました。',
  'SMTP server has been enabled.': 'SMTP サーバーを有効にしました。',
  "SSL certificate is being issued. This usually takes a few minutes. If the logs ask for a DNS record, add it where your domain's DNS is managed.":
    'SSL 証明書を発行中です。通常数分かかります。ログで DNS レコードの追加を求められた場合は、ドメインの DNS を管理しているサービスで追加してください。',
  'Search domains...': 'ドメインを検索...',
  'Search migrations...': 'マイグレーションを検索...',
  'Search webhooks...': 'Webhook を検索...',
  'Secure protocol': 'セキュアプロトコル',
  'Select at least one event': '少なくとも 1 つのイベントを選択',
  'Select at least one resource': '少なくとも 1 つのリソースを選択',
  'Select destination': '転送先を選択',
  'Select events that will trigger your webhook.':
    'Webhook をトリガーするイベントを選択してください。',
  'Select protocol': 'プロトコルを選択',
  'Select the events that will trigger your webhook':
    'Webhook をトリガーするイベントを選択',
  Send: '送信',
  'Send test email': 'テストメールを送信',
  'Sender email': '送信者メール',
  'Sender information': '送信者情報',
  'Sender name': '送信者名',
  'Sending test email…': 'テストメールを送信中…',
  'Server API key with read scopes': '読み取りスコープを持つサーバー API キー',
  'Server API key with read scopes for users, databases, storage, etc. The source project must be reachable from the internet.':
    'ユーザー、データベース、ストレージなどの読み取りスコープを持つサーバー API キー。ソースプロジェクトはインターネットから到達可能である必要があります。',
  'Server configuration': 'サーバー設定',
  'Server host': 'サーバーホスト',
  'Server port': 'サーバーポート',
  'Service account JSON': 'サービスアカウント JSON',
  'Service account must be valid JSON':
    'サービスアカウントは有効な JSON である必要があります',
  'Set an optional basic HTTP authentication username and password to protect your endpoint from unauthorized access.':
    'エンドポイントを不正アクセスから保護するため、任意の基本 HTTP 認証のユーザー名とパスワードを設定します。',
  'Set custom secret': 'カスタムシークレットを設定',
  'Set the environment variables or secret keys that will be passed to all Functions and Sites within your project.':
    'プロジェクト内のすべての Functions とサイトに渡される環境変数またはシークレットキーを設定します。',
  'Set the events that will trigger your webhook. Maximum':
    'Webhook をトリガーするイベントを設定します。最大',
  'Set up webhooks to receive real-time notifications about events in your project':
    'プロジェクトのイベントに関するリアルタイム通知を受信する Webhook を設定',
  'Shared with all Functions and Sites in this project.':
    'このプロジェクト内のすべての Functions とサイトで共有されます。',
  'Showing first': '最初の',
  'Some PostgreSQL features are not migrated. OAuth users and functions are not migrated automatically.':
    '一部の PostgreSQL 機能は移行されません。OAuth ユーザーと Functions は自動的に移行されません。',
  'Some entities failed to migrate. Check status counts above.':
    '一部のエンティティの移行に失敗しました。上記のステータス数を確認してください。',
  'Source project ID': 'ソースプロジェクト ID',
  'Standard HTTP API requests from client SDKs.':
    'クライアント SDK からの標準 HTTP API リクエスト。',
  'Start migration': '移行の開始',
  'Starting...': '開始中...',
  Subdomain: 'サブドメイン',
  Summary: '概要',
  'Supabase endpoint': 'Supabase エンドポイント',
  TablesDB: 'TablesDB',
  Embeddings: 'Embeddings',
  Teams: 'チーム',
  'Test email sent to': 'テストメールの送信先',
  'The target organization’s pricing plan may limit features or usage (e.g. executions, storage, or team size) for this project.':
    '転送先組織の料金プランにより、このプロジェクトの機能または使用量 (実行、ストレージ、チームサイズなど) が制限される場合があります。',
  'This secret is only shown once after webhook creation or secret rotation.':
    'このシークレットは、Webhook 作成またはシークレットローテーション後に 1 回のみ表示されます。',
  'This secret is only shown once after webhook creation or secret rotation. Copy it now.':
    'このシークレットは、Webhook 作成またはシークレットローテーション後に 1 回のみ表示されます。今すぐコピーしてください。',
  'Transfer between organizations': '組織間の転送',
  'Transfer project': 'プロジェクトの転送',
  'URL is required': 'URL は必須です',
  'Update webhook': 'Webhook の更新',
  'Use a service account JSON key. In Firebase Console: Project Settings → Service Accounts → Create service account, then add keys and create a new JSON key. Required roles: Firebase Viewer (Database and Storage), Identity Toolkit Viewer (users).':
    'サービスアカウント JSON キーを使用してください。Firebase Console で: プロジェクト設定 → サービスアカウント → サービスアカウントを作成し、キーを追加して新しい JSON キーを作成します。必要なロール: Firebase Viewer (Database and Storage)、Identity Toolkit Viewer (users)。',
  'Used to validate incoming webhook payloads with the X-Appwrite-Webhook-Signature header.':
    'X-Appwrite-Webhook-Signature ヘッダーで受信 Webhook ペイロードを検証するために使用されます。',
  'Used to validate incoming webhook payloads.':
    '受信 Webhook ペイロードを検証するために使用されます。',
  Users: 'ユーザー',
  Verification: '検証',
  'Verify your SMTP configuration by sending a test email to one or more recipients.':
    '1 人以上の受信者にテストメールを送信して、SMTP 設定を検証してください。',
  'View full list in Logs': 'ログで完全なリストを表示',
  'Webhook ID': 'Webhook ID',
  'Webhook created': 'Webhook を作成しました',
  'Webhook created. Secret ready to copy.':
    'Webhook を作成しました。シークレットをコピーできます。',
  'Webhook has been created': 'Webhook を作成しました',
  'Webhook has been deleted': 'Webhook を削除しました',
  'Webhook has been updated': 'Webhook を更新しました',
  'Webhook secret': 'Webhook シークレット',
  'Webhook secret rotated': 'Webhook シークレットをローテーションしました',
  'Webhook secret rotated.': 'Webhook シークレットをローテーションしました。',
  'Webhook secret updated.': 'Webhook シークレットを更新しました。',
  'When a row with an existing ID is encountered during import.':
    'インポート中に既存の ID を持つ行に遭遇した場合。',
  'When enabled, all emails will be sent through your configured SMTP server.':
    '有効にすると、すべてのメールは設定した SMTP サーバー経由で送信されます。',
  'and all its databases, functions, and files? This action cannot be undone.':
    'とそのすべてのデータベース、Functions、ファイル? この操作は元に戻せません。',
  characters: '文字',
  error: 'エラー',
  errors: 'エラー',
  'errors.': 'エラー。',
  'events allowed.': 'イベントが許可されています。',
  failed: '失敗',
  global: 'グローバル',
  'has been disconnected from this project':
    'をこのプロジェクトから切断しました',
  'has been transferred to': 'に転送しました',
  'has been verified': 'を検証しました',
  'have been disabled.': 'を無効にしました。',
  'have been enabled.': 'を有効にしました。',
  here: 'こちら',
  installations: 'インストール',
  item: '項目',
  'key for the API key.': 'API キーのキー。',
  'protocol has been disabled': 'プロトコルを無効にしました',
  'protocol has been enabled': 'プロトコルを有効にしました',
  recipient: '受信者',
  recipients: '受信者',
  'recipients.': '受信者。',
  recorded: '記録済み',
  'service has been disabled': 'サービスを無効にしました',
  'service has been enabled': 'サービスを有効にしました',
  succeeded: '成功',
  'this webhook': 'この Webhook',
  'to confirm': '確認するには',
  variables: '変数',
  warning: '警告',
  'API keys and provider-specific fields from the console API.':
    'コンソール API からの API キーとプロバイダー固有のフィールド。',
  'API secret': 'API シークレット',
  'Account SID': 'Account SID',
  'Add attachment': '添付ファイルの追加',
  "Add files from your project's Storage buckets.":
    'プロジェクトのストレージバケットからファイルを追加します。',
  'Add project users to deliver to every matching channel target on their account (email, SMS, or push), alongside any topics you selected.':
    '選択したトピックに加えて、プロジェクトユーザーを追加し、アカウント上の一致するすべてのチャンネルターゲット (メール、SMS、プッシュ) に配信します。',
  'Add subscriber': 'サブスクライバーの追加',
  'Add subscribers': 'サブスクライバーの追加',
  'Add subscribers to this topic': 'このトピックにサブスクライバーを追加',
  'Add subscribers to this topic to start sending messages':
    'メッセージの送信を開始するには、このトピックにサブスクライバーを追加してください',
  'Add users': 'ユーザーの追加',
  'Are you sure you want to cancel the scheduling of':
    '次のスケジュールをキャンセルしてもよろしいですか',
  'Are you sure you want to delete this message? This action cannot be undone.':
    'このメッセージを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this provider? This action cannot be undone.':
    'このプロバイダーを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this topic? This action cannot be undone.':
    'このトピックを削除してもよろしいですか? この操作は元に戻せません。',
  Attachments: '添付ファイル',
  'Audit log entries for this message.': 'このメッセージの監査ログエントリ。',
  'Audit log events for subscriber': 'サブスクライバーの監査ログイベント',
  'Auth Key': 'Auth Key',
  'Auth Key ID': 'Auth Key ID',
  'Auth key': 'Auth key',
  'Auth key ID': 'Auth key ID',
  'Auth token': 'Auth token',
  'BCC targets': 'BCC ターゲット',
  'Back to providers': 'プロバイダー一覧に戻る',
  'Back to topics': 'トピック一覧に戻る',
  'Badge (iOS)': 'バッジ (iOS)',
  'Build title, body, optional image and custom data. Advanced fields control action, appearance, and iOS-specific options.':
    'タイトル、本文、任意の画像とカスタムデータを構築します。詳細フィールドでアクション、外観、iOS 固有のオプションを制御します。',
  'CC targets': 'CC ターゲット',
  'Cancel scheduling': 'スケジュールのキャンセル',
  'Channel type': 'チャンネルタイプ',
  'Choose email targets for copy. Targets must match the email channel.':
    'コピー用のメールターゲットを選択してください。ターゲットはメールチャンネルと一致する必要があります。',
  'Choose one or more topics to send this message to.':
    'このメッセージの送信先となる 1 つ以上のトピックを選択してください。',
  'Choose user targets for this message. Each user can have multiple targets per channel.':
    'このメッセージのユーザーターゲットを選択してください。各ユーザーはチャンネルごとに複数のターゲットを持てます。',
  'Choose users using Add to target every matching channel target for each user.':
    '追加を使用してユーザーを選択し、各ユーザーの一致するすべてのチャンネルターゲットを対象にします。',
  'Choose when this message should be delivered.':
    'このメッセージの配信時刻を選択してください。',
  Color: '色',
  Compose: '作成',
  'Confirm sending message': 'メッセージ送信の確認',
  'Connect any SMTP server.': '任意の SMTP サーバーに接続します。',
  'Connection details for this provider instance.':
    'このプロバイダーインスタンスの接続詳細。',
  Content: 'コンテンツ',
  'Content available (iOS)': 'コンテンツ利用可能 (iOS)',
  'Could not create message': 'メッセージを作成できませんでした',
  'Could not create provider': 'プロバイダーを作成できませんでした',
  'Could not create topic': 'トピックを作成できませんでした',
  'Create message': 'メッセージの作成',
  'Create provider': 'プロバイダーの作成',
  'Create your first message to start sending notifications':
    '通知の送信を開始するには、最初のメッセージを作成してください',
  'Create your first provider to send messages':
    'メッセージを送信するには、最初のプロバイダーを作成してください',
  'Create your first topic to organize subscribers':
    'サブスクライバーを整理するには、最初のトピックを作成してください',
  'Credentials (JSON)': '認証情報 (JSON)',
  'Credentials and options must be valid JSON':
    '認証情報とオプションは有効な JSON である必要があります',
  'Critical (iOS)': 'クリティカル (iOS)',
  'Current image:': '現在の画像:',
  'Custom Data': 'カスタムデータ',
  'Customer ID': 'Customer ID',
  'Delete Provider': 'プロバイダーの削除',
  'Delete message': 'メッセージの削除',
  'Delete provider': 'プロバイダーの削除',
  'Delete topic': 'トピックの削除',
  'Deliver in the background when possible.':
    '可能な場合はバックグラウンドで配信します。',
  'Delivered at': '配信日時',
  'Delivery errors': '配信エラー',
  Draft: '下書き',
  'Draft message created': '下書きメッセージを作成しました',
  'Draft updated': '下書きを更新しました',
  'EU region': 'EU リージョン',
  'Email content': 'メールコンテンツ',
  'Email preview': 'メールプレビュー',
  'Email subject': 'メール件名',
  'Enable for development builds, disable for production.':
    '開発ビルドでは有効、本番では無効にしてください。',
  'Enable or disable this provider for your project.':
    'このプロバイダーをプロジェクトで有効または無効にします。',
  'Enable the HTML mode if your message contains HTML tags.':
    'メッセージに HTML タグが含まれる場合は HTML モードを有効にしてください。',
  'Enable when your Mailgun account is hosted in the EU.':
    'Mailgun アカウントが EU でホストされている場合に有効にしてください。',
  'Select the AWS region of your verified SES identity.':
    '検証済み SES ID がある AWS リージョンを選択してください。',
  'Enter the SMS body for this message. Delivery uses topics, users, and targets you add on this page.':
    'このメッセージの SMS 本文を入力してください。配信には、このページで追加したトピック、ユーザー、ターゲットを使用します。',
  'Failed to add subscribers': 'サブスクライバーの追加に失敗しました',
  'Failed to cancel scheduling': 'スケジュールのキャンセルに失敗しました',
  'Failed to delete items': '項目の削除に失敗しました',
  'Failed to delete message': 'メッセージの削除に失敗しました',
  'Failed to delete provider': 'プロバイダーの削除に失敗しました',
  'Failed to delete topic': 'トピックの削除に失敗しました',
  'Failed to remove subscriber': 'サブスクライバーの削除に失敗しました',
  'Failed to schedule message': 'メッセージのスケジュールに失敗しました',
  'Failed to send message': 'メッセージの送信に失敗しました',
  'Failed to update draft': '下書きの更新に失敗しました',
  'Failed to update message': 'メッセージの更新に失敗しました',
  'Failed to update provider name': 'プロバイダー名の更新に失敗しました',
  'Failed to update provider settings': 'プロバイダー設定の更新に失敗しました',
  'Failed to update provider status':
    'プロバイダーステータスの更新に失敗しました',
  'Failed to update topic name': 'トピック名の更新に失敗しました',
  'From Email': '送信元メール',
  'From Name': '送信者名',
  'HTML mode': 'HTML モード',
  High: '高',
  Icon: 'アイコン',
  'Include the leading + and country code.':
    '先頭の + と国コードを含めてください。',
  'Invalid attachment': '無効な添付ファイル',
  'Keep scheduled': 'スケジュールを維持',
  'Link topics so this message reaches their subscribers when you send. Subscriber counts reflect targets registered on each topic.':
    'トピックをリンクして、送信時にこのメッセージがサブスクライバーに届くようにします。サブスクライバー数は各トピックに登録されたターゲットを反映します。',
  'Loading logs…': 'ログを読み込み中…',
  'Loading provider...': 'プロバイダーを読み込み中...',
  'Loading subscribers...': 'サブスクライバーを読み込み中...',
  'Loading target details…': 'ターゲット詳細を読み込み中…',
  'Loading topic...': 'トピックを読み込み中...',
  'Loading topics...': 'トピックを読み込み中...',
  'Log entries': 'ログエントリ',
  Marketing: 'マーケティング',
  'Media (Optional)': 'メディア (任意)',
  'Message ID and delivery timestamps.': 'メッセージ ID と配信タイムスタンプ。',
  'Message deleted': 'メッセージを削除しました',
  'Message error': 'メッセージエラー',
  'Message logs': 'メッセージログ',
  'Message not found': 'メッセージが見つかりません',
  'Message updated successfully': 'メッセージを更新しました',
  'No BCC targets': 'BCC ターゲットがありません',
  'No CC targets': 'CC ターゲットがありません',
  'No attachments': '添付ファイルがありません',
  'No content': 'コンテンツがありません',
  'No log entries': 'ログエントリがありません',
  'No log entries for this subscriber.':
    'このサブスクライバーのログエントリがありません。',
  'No log entries returned for this message.':
    'このメッセージのログエントリは返されませんでした。',
  'No log entries.': 'ログエントリがありません。',
  'No new targets selected (or all are already subscribed)':
    '新しいターゲットが選択されていないか、すべて既にサブスクライブ済みです',
  'No providers yet': 'プロバイダーがまだありません',
  'No subscribers found': 'サブスクライバーが見つかりません',
  'No subscribers yet': 'サブスクライバーがまだありません',
  'No targets': 'ターゲットがありません',
  'No targets have been selected for this message.':
    'このメッセージにターゲットが選択されていません。',
  'No targets yet': 'ターゲットがまだありません',
  'No topics': 'トピックがありません',
  'No topics yet': 'トピックがまだありません',
  'No users': 'ユーザーがありません',
  Normal: '通常',
  'Notification body': '通知本文',
  'Notification title': '通知タイトル',
  'Optional provider options object.':
    '任意のプロバイダーオプションオブジェクト。',
  'Options (JSON)': 'オプション (JSON)',
  'Paste the contents of the FCM service account JSON file from the Firebase console.':
    'Firebase コンソールの FCM サービスアカウント JSON ファイルの内容を貼り付けてください。',
  'Permanently delete this message. This action cannot be undone.':
    'このメッセージを完全に削除します。この操作は元に戻せません。',
  'Permanently delete this topic and all its subscribers. This action cannot be undone.':
    'このトピックとすべてのサブスクライバーを完全に削除します。この操作は元に戻せません。',
  'Phone number with the leading + and country code, or an alphanumeric sender ID.':
    '先頭の + と国コードを含む電話番号、または英数字の Sender ID。',
  'Pick a bucket and file from Storage. It will be referenced as bucketId:fileId on the message.':
    'ストレージからバケットとファイルを選択してください。メッセージでは bucketId:fileId として参照されます。',
  'Pick specific channel targets for this message. Targets must match the message provider (email, SMS, or push).':
    'このメッセージの特定のチャンネルターゲットを選択してください。ターゲットはメッセージプロバイダー (メール、SMS、プッシュ) と一致する必要があります。',
  'Please confirm you want to send this message now. It will be delivered to an estimated':
    '今すぐこのメッセージを送信することを確認してください。推定',
  'Provider ID, channel type, and timestamps.':
    'プロバイダー ID、チャンネルタイプ、タイムスタンプ。',
  'Provider ID:': 'プロバイダー ID:',
  'Provider deleted': 'プロバイダーを削除しました',
  'Provider deleted successfully': 'プロバイダーを削除しました',
  'Provider name': 'プロバイダー名',
  'Provider name updated successfully': 'プロバイダー名を更新しました',
  'Provider not found': 'プロバイダーが見つかりません',
  'Provider settings updated successfully': 'プロバイダー設定を更新しました',
  'Provider status updated successfully':
    'プロバイダーステータスを更新しました',
  Providers: 'プロバイダー',
  'Remove subscriber?': 'サブスクライバーを削除しますか?',
  'Reply Name': '返信者名',
  'Reply To Email': '返信先メール',
  'Reply To Name': '返信先名',
  'Requires critical notification entitlement.':
    'クリティカル通知の権限が必要です。',
  Reschedule: '再スケジュール',
  SMS: 'SMS',
  'SMS content': 'SMS コンテンツ',
  SSL: 'SSL',
  'Save selection': '選択を保存',
  'Schedule a time in the future': '将来の時刻をスケジュール',
  'Schedule message': 'メッセージのスケジュール',
  Scheduled: 'スケジュール済み',
  'Scheduled at': 'スケジュール日時',
  'Scheduled for': 'スケジュール:',
  'Search by name, email, phone or ID...': '名前、メール、電話、ID で検索…',
  'Search messages...': 'メッセージを検索...',
  'Search subscribers...': 'サブスクライバーを検索...',
  'Search topics...': 'トピックを検索...',
  'Search users by name, email, or ID...': '名前、メール、ID でユーザーを検索…',
  'Select BCC targets': 'BCC ターゲットを選択',
  'Select CC targets': 'CC ターゲットを選択',
  'Select bucket for image upload': '画像アップロード用バケットを選択',
  'Select targets': 'ターゲットを選択',
  'Select targets using Add to deliver this message on the matching channel.':
    '追加を使用してターゲットを選択し、一致するチャンネルでこのメッセージを配信します。',
  'Select topics': 'トピックを選択',
  'Select topics using Add to reach their subscribers when you send.':
    '追加を使用してトピックを選択し、送信時にサブスクライバーに届けます。',
  'Select user targets to subscribe to this topic. Targets already subscribed are skipped.':
    'このトピックにサブスクライブするユーザーターゲットを選択してください。既にサブスクライブ済みのターゲットはスキップされます。',
  'Send SMS through MSG91.': 'MSG91 経由で SMS を送信します。',
  'Send SMS through Telesign.': 'Telesign 経由で SMS を送信します。',
  'Send SMS through Textmagic.': 'Textmagic 経由で SMS を送信します。',
  'Send SMS through Twilio.': 'Twilio 経由で SMS を送信します。',
  'Send SMS through Vonage.': 'Vonage 経由で SMS を送信します。',
  'Send at': '送信日時',
  'Send push notifications via APNS (iOS).':
    'APNS (iOS) 経由でプッシュ通知を送信します。',
  'Send push notifications via FCM (Android, iOS, web).':
    'FCM (Android、iOS、Web) 経由でプッシュ通知を送信します。',
  'Send push notifications through the Appwrite push service.':
    'Appwrite のプッシュサービス経由でプッシュ通知を送信します。',
  'Quality of service': 'QoS',
  'Let the subscriber choose': 'サブスクライバーに選択させる',
  'At most once (QoS 0)': '最大1回 (QoS 0)',
  'At least once (QoS 1)': '最低1回 (QoS 1)',
  'Default delivery guarantee for topics on this provider.':
    'このプロバイダーのトピックに対するデフォルトの配信保証です。',
  'Message expiry (seconds)': 'メッセージの有効期限 (秒)',
  'Message expiry must be a whole number of seconds, up to 604800.':
    'メッセージの有効期限は 604800 以下の秒単位の整数で指定してください。',
  'How long undelivered messages are kept for offline devices. Max 7 days (604800).':
    'オフラインデバイス向けに未配信メッセージを保持する期間です。最大7日 (604800)。',
  'Send transactional email through Amazon SES.':
    'Amazon SES 経由でトランザクションメールを送信します。',
  'Send transactional email through Mailgun.':
    'Mailgun 経由でトランザクションメールを送信します。',
  'Send transactional email through Resend.':
    'Resend 経由でトランザクションメールを送信します。',
  'Send SMS through Bird.': 'Bird 経由で SMS を送信します。',
  'A Bird API key with the sms:write scope.':
    'sms:write スコープを持つ Bird の API キー。',
  'A sender your Bird workspace owns: a number with its country code, or an alphanumeric sender ID.':
    'Bird ワークスペースが所有する送信元: 国番号付きの電話番号、または英数字の送信者 ID。',
  'One-click Bird SMS': 'ワンクリック Bird SMS',
  'Let Appwrite create the API key and fill in one of your senders.':
    'Appwrite が API キーを作成し、送信元を入力します。',
  'Loading senders…': '送信元を読み込み中…',
  'Add a sender, then check again.':
    '送信元を追加して、もう一度確認してください。',
  'Manage senders': '送信元を管理',
  'Failed to load senders from the SMS provider':
    'SMS プロバイダーから送信元を読み込めませんでした',
  'Failed to create the API key with the SMS provider':
    'SMS プロバイダーでの API キーの作成に失敗しました',
  'Send email through Bird.': 'Bird 経由でメールを送信します。',
  'A Bird API key with the emails:write scope.':
    'emails:write スコープを持つ Bird の API キー。',
  'Bird API keys start with bk_ and their region, for example bk_eu1_.':
    'Bird の API キーは bk_ とリージョンで始まります（例: bk_eu1_）。',
  'Send transactional email through SendGrid.':
    'SendGrid 経由でトランザクションメールを送信します。',
  'Sender ID': 'Sender ID',
  'Sender Name': '送信者名',
  'Sender phone': '送信元電話番号',
  Sent: '送信済み',
  'Service Account JSON': 'Service Account JSON',
  'Service account JSON must be valid JSON':
    'サービスアカウント JSON は有効な JSON である必要があります',
  Sound: 'サウンド',
  'Subscriber ID': 'サブスクライバー ID',
  'Subscriber actions': 'サブスクライバーアクション',
  'Subscriber logs': 'サブスクライバーログ',
  'Subscriber removed': 'サブスクライバーを削除しました',
  TLS: 'TLS',
  Tag: 'タグ',
  'Template ID': 'テンプレート ID',
  'The draft message has been deleted': '下書きメッセージを削除しました',
  'The message failed to deliver. See the details below.':
    'メッセージの配信に失敗しました。以下の詳細をご確認ください。',
  'The message has already been sent. After deleting it, you will no longer see it here.':
    'メッセージは既に送信されています。削除後はここに表示されなくなります。',
  'The message has been deleted': 'メッセージを削除しました',
  'The message has been scheduled and will be sent to an estimated':
    'メッセージをスケジュールしました。推定',
  'The message has been sent to an estimated': 'メッセージを推定',
  'The message has been sent with errors. After deleting it, you will no longer see it here.':
    'メッセージはエラー付きで送信されました。削除後はここに表示されなくなります。',
  'The message returns to draft.': 'メッセージは下書きに戻ります。',
  "The provider's instance will be permanently deleted. This action is irreversible.":
    'プロバイダーのインスタンスは完全に削除されます。この操作は元に戻せません。',
  'The scheduled message has been deleted, and its delivery was cancelled':
    'スケジュールされたメッセージを削除し、配信をキャンセルしました',
  'The scheduling has been cancelled.': 'スケジュールをキャンセルしました。',
  'This action is irreversible.': 'この操作は元に戻せません。',
  'This file is already attached': 'このファイルは既に添付されています',
  'This is a scheduled message. Deleting it will result in the cancellation of its delivery.':
    'これはスケジュールされたメッセージです。削除すると配信がキャンセルされます。',
  'This is a scheduled message. Deleting it will result in the cancellation of its delivery. This action is irreversible.':
    'これはスケジュールされたメッセージです。削除すると配信がキャンセルされます。この操作は元に戻せません。',
  'This message has no linked topics.':
    'このメッセージにリンクされたトピックがありません。',
  'This message has no selected users.':
    'このメッセージに選択されたユーザーがありません。',
  'This message may have been deleted or the link is incorrect.':
    'このメッセージは削除されたか、リンクが正しくない可能性があります。',
  'This subscriber will be removed from the topic. You can add them again later.':
    'このサブスクライバーはトピックから削除されます。後で再度追加できます。',
  Title: 'タイトル',
  'Topic ID': 'トピック ID',
  'Topic created': 'トピックを作成しました',
  'Topic deleted': 'トピックを削除しました',
  'Topic deleted successfully': 'トピックを削除しました',
  'Topic name': 'トピック名',
  'Topic name updated successfully': 'トピック名を更新しました',
  'Topic not found': 'トピックが見つかりません',
  'Subscriber not found': 'サブスクライバーが見つかりません',
  'Topics group subscribers for email, SMS, or push.':
    'トピックはメール、SMS、プッシュ用にサブスクライバーをグループ化します。',
  'Type:': 'タイプ:',
  'Update draft': '下書きの更新',
  "Update your provider's display name. This will be visible to all organization members.":
    'プロバイダーの表示名を更新します。組織のすべてのメンバーに表示されます。',
  "Update your topic's display name. This will be visible to all organization members.":
    'トピックの表示名を更新します。組織のすべてのメンバーに表示されます。',
  'Upload bucket': 'バケットをアップロード',
  'Uploading replaces the push image with a Storage file reference (bucket:file).':
    'アップロードすると、プッシュ画像がストレージファイル参照 (bucket:file) に置き換えられます。',
  'Use sandbox environment': 'サンドボックス環境を使用',
  'Users receive this message on every target matching the message channel for their account.':
    'ユーザーは、アカウントのメッセージチャンネルに一致するすべてのターゲットでこのメッセージを受信します。',
  'When delivery fails, API errors are included below when available.':
    '配信に失敗した場合、利用可能な API エラーが以下に含まれます。',
  'Write the subject and body, enable HTML if your content uses tags, add optional CC and BCC targets, and attach files from Storage.':
    '件名と本文を記述し、コンテンツにタグを使用する場合は HTML を有効にし、任意の CC と BCC ターゲットを追加し、ストレージからファイルを添付してください。',
  'You do not have permission to create this resource.':
    'このリソースを作成する権限がありません。',
  "You don't have permission to create messages.":
    'メッセージを作成する権限がありません。',
  "You don't have permission to create providers.":
    'プロバイダーを作成する権限がありません。',
  "You don't have permission to create topics.":
    'トピックを作成する権限がありません。',
  "You don't have permission to manage topic subscribers.":
    'トピックのサブスクライバーを管理する権限がありません。',
  added: '追加しました',
  'created successfully': 'を作成しました',
  entries: 'エントリ',
  from: 'から',
  subscriber: 'サブスクライバー',
  subscribers: 'サブスクライバー',
  targets: 'ターゲット',
  'targets.': 'ターゲット。',
  'this message': 'このメッセージ',
  "Access Appwrite services using this project's API Endpoint and Project ID.":
    'このプロジェクトの API エンドポイントとプロジェクト ID を使用して Appwrite サービスにアクセスします。',
  "You don't have permission to add domains.":
    'ドメインを追加する権限がありません。',
  "You don't have permission to create migrations.":
    'マイグレーションを作成する権限がありません。',
  "You don't have permission to create webhooks.":
    'Webhook を作成する権限がありません。',
  'Organization:': '組織:',
  'Loading more...': 'さらに読み込み中...',
  'Import from JSR': 'JSR からインポート',
  '1. Add to pubspec.yaml': '1. pubspec.yaml に追加',
  '2. Install packages': '2. パッケージをインストール',
  '1. Add to build.gradle.kts (module)':
    '1. build.gradle.kts (モジュール) に追加',
  '2. Sync project': '2. プロジェクトを同期',
  'Add to pubspec.yaml': 'pubspec.yaml に追加',
  'Add to build.gradle.kts': 'build.gradle.kts に追加',
  'Config (env or xcconfig)': '設定 (env または xcconfig)',
  '.env or launchSettings': '.env または launchSettings',
  '.env or xcconfig': '.env または xcconfig',
  '.env or env vars': '.env または環境変数',
  'Build config / env': 'ビルド設定 / 環境変数',
  "You don't have permission to create API keys.":
    'API キーを作成する権限がありません。',
  'Create an API key to authenticate your applications and access Appwrite services. API keys provide secure access to your project resources.':
    'アプリケーションを認証し、Appwrite サービスへアクセスするための API キーを作成します。API キーはプロジェクトリソースへの安全なアクセスを提供します。',
  'Copy and store it securely. You can view the full key anytime from the API keys list.':
    'コピーして安全に保存してください。完全なキーは API キー一覧からいつでも表示できます。',
  "The full key value isn't shown here. Find this key in the API keys list to view and copy it.":
    '完全なキー値はここには表示されません。表示してコピーするには、API キー一覧でこのキーを見つけてください。',
  'Select the scopes this API key will have access to.':
    'この API キーがアクセスできるスコープを選択してください。',
  'Connect this project, then complete each product area - one clear action at a time.':
    'このプロジェクトを接続し、各プロダクト領域を 1 つずつ明確なアクションで完了しましょう。',
  "We're focused on building a product Appwriters love. The best way we grow is when the community helps spread the word.":
    '私たちは Appwriters に愛されるプロダクトづくりに集中しています。成長の最善の道は、コミュニティが口コミで広めてくれることです。',
  'Register where your app runs and add API credentials so your code can call Appwrite.':
    'アプリの実行場所を登録し、コードから Appwrite を呼び出せるように API 認証情報を追加します。',
  'Add a scoped secret for servers and CI; client apps use sessions instead.':
    'サーバーと CI 用にスコープ付きシークレットを追加します。クライアントアプリでは代わりにセッションを使用します。',
  'Sign users in, organize teams, and control who can access each part of your product.':
    'ユーザーをサインインさせ、チームを整理し、プロダクトの各部分にアクセスできるユーザーを制御します。',
  'Register, import, or invite someone so Auth is in use.':
    'Auth を使い始めるには、ユーザーの登録、インポート、または招待を行ってください。',
  'Group users and assign roles for access control.':
    'ユーザーをグループ化し、アクセス制御のためにロールを割り当てます。',
  'Store and query structured data - add indexes and vector search when you need them.':
    '構造化データを保存してクエリします。必要に応じてインデックスやベクトル検索を追加できます。',
  'Spin up a database (tables or documents) for your app data.':
    'アプリデータ用のデータベース (テーブルまたはドキュメント) を作成します。',
  'Add collections or tables, attributes, and indexes; then insert rows.':
    'コレクションまたはテーブル、属性、インデックスを追加してから、行を挿入します。',
  'Upload files to buckets and serve or download them with secure, scoped access.':
    'ファイルをバケットにアップロードし、安全なスコープ付きアクセスで配信またはダウンロードします。',
  'Add a bucket and set who can read or write files.':
    'バケットを追加し、ファイルを読み書きできるユーザーを設定します。',
  'Put an object in a bucket; use signed URLs or previews as needed.':
    'バケットにオブジェクトを配置します。必要に応じて署名付き URL やプレビューを使用できます。',
  'Run backend code on HTTP requests, schedules, or events from other services.':
    'HTTP リクエスト、スケジュール、または他のサービスからのイベントでバックエンドコードを実行します。',
  'Add serverless code and choose a runtime.':
    'サーバーレスコードを追加し、ランタイムを選択します。',
  'Deploy your code so executions can run.':
    '実行を開始できるようにコードをデプロイします。',
  'Send email, push, and SMS by routing messages through topics and providers.':
    'トピックとプロバイダーを通じてメッセージをルーティングし、メール、プッシュ、SMS を送信します。',
  'Add a channel for push, email, or SMS broadcasts.':
    'プッシュ、メール、または SMS 配信用のチャンネルを追加します。',
  'Connect SMTP, FCM, APNS, or another provider to send messages.':
    'メッセージ送信用に SMTP、FCM、APNS、または別のプロバイダーを接続します。',
  'Connect a Git repo and ship your frontend with builds, deploys, and custom domains.':
    'Git リポジトリを接続し、ビルド、デプロイ、カスタムドメインでフロントエンドをリリースします。',
  'Connect a repository and configure your build.':
    'リポジトリを接続し、ビルドを設定します。',
  'Ship a build to production and tune environments.':
    'ビルドを本番環境へリリースし、環境を調整します。',
  'Great start - every big app begins with step one.':
    '良いスタートです。大きなアプリも最初の一歩から始まります。',
  'You\\u2019re on your way - small steps add up fast.':
    '順調に進んでいます。小さな一歩がすぐに大きな進捗になります。',
  'Solid beginning. Keep the momentum going.':
    'しっかりした出だしです。この勢いを保ちましょう。',
  'This is how shipping starts - one checkbox at a time.':
    'リリースはこうして始まります。チェックボックスを 1 つずつ進めましょう。',
  'Love the energy - keep stacking those wins.':
    'いい勢いです。成功を積み重ねていきましょう。',
  'Nice progress - the foundation is taking shape.':
    '順調です。土台が形になってきました。',
  'Keep at it - you\\u2019re building something real.':
    'そのまま続けましょう。確かなものを作っています。',
  'You\\u2019re past the awkward early bit - nice.':
    '最初の難しい部分を越えました。いい感じです。',
  'Every checkbox is a vote for shipping - keep it up.':
    'すべてのチェックがリリースへの一票です。その調子で進めましょう。',
  'More than halfway - you\\u2019re in the zone.':
    '半分以上進みました。集中できています。',
  'Strong progress - the finish line is in sight.':
    '大きく進みました。ゴールが見えてきました。',
  'You\\u2019re past the halfway mark. Don\\u2019t stop now.':
    '半分を越えました。ここで止まらず進めましょう。',
  'This is where projects start to feel real.':
    'ここからプロジェクトが本格的に形になってきます。',
  'Huge progress - a few more wins to go.':
    '大きな進捗です。あと少し成功を重ねましょう。',
  'You\\u2019re inches from the finish line.': 'ゴールは目前です。',
  'The hard part\\u2019s behind you - wrap it up.':
    '難しい部分は終わりました。仕上げましょう。',
  'Everything\\u2019s wired. Time to ship something great.':
    'すべて接続されました。すばらしいものをリリースしましょう。',
  'Checklist complete. You\\u2019ve got this.':
    'チェックリストが完了しました。準備は万端です。',
  'You did it - your stack is ready when you are.':
    '完了です。準備ができ次第、このスタックを使い始められます。',
  'All green - now go make something people love.':
    'すべて完了です。ユーザーに愛されるものを作りましょう。',
  'You\u2019re ready - and the community helps Appwrite grow.':
    '準備は整いました。コミュニティが Appwrite の成長を支えています。',
  'Turn your ideas into functional products with the most complete AI builder ever made.':
    'これまでで最も充実した AI ビルダーで、アイデアを実用的なプロダクトに変えましょう。',
  'Organize and discover recipes with AI suggestions':
    'AI の提案でレシピを整理して見つける',
  'Kanban-style project management with automations':
    '自動化付きのカンバン形式プロジェクト管理',
  'Personal finance tracker with spending insights':
    '支出インサイト付きの個人向け家計トラッカー',
  'AI-powered note taking with flashcard generation':
    'フラッシュカード生成付きの AI ノート作成',
  "You don't have permission to create firewall rules.":
    'ファイアウォールルールを作成する権限がありません。',
  "You don't have permission to update firewall rules.":
    'ファイアウォールルールを更新する権限がありません。',
  'Create your first firewall rule to protect your project from malicious requests.':
    '悪意のあるリクエストからプロジェクトを保護するために、最初のファイアウォールルールを作成してください。',
  'Define a new rule to protect your project from malicious requests.':
    '悪意のあるリクエストからプロジェクトを保護する新しいルールを定義します。',
  'Optional description of what this rule does':
    'このルールの内容を説明する任意の説明',
  'Modify the rule configuration and conditions.':
    'ルールの設定と条件を変更します。',
  'Analytics data will appear here once your firewall rules start processing requests.':
    'ファイアウォールルールがリクエストを処理し始めると、ここに分析データが表示されます。',
  'Real-time view of requests processed by firewall rules':
    'ファイアウォールルールで処理されたリクエストのリアルタイム表示',
  'IP addresses with the most blocked requests':
    'ブロックされたリクエストが最も多い IP アドレス',
  'Countries with the most blocked requests':
    'ブロックされたリクエストが最も多い国',
  'Firewall logs will appear here once rules start processing requests':
    'ルールがリクエストを処理し始めると、ここにファイアウォールログが表示されます',
  'Create an app to build and submit to Google Play, the App Store, and the Microsoft Store.':
    'Google Play、App Store、Microsoft Store 向けにビルドして提出するアプリを作成します。',
  'Pick a framework and platforms to start shipping builds to the app stores.':
    'アプリストアへビルドを配信し始めるために、Framework とプラットフォームを選択してください。',
  'This distribution app does not exist or has been removed.':
    'この Distribution アプリは存在しないか、削除されています。',
  'Trigger a build to create an artifact for the stores.':
    'ストア向けのアーティファクトを作成するためにビルドをトリガーします。',
  'Submit a ready build to a store to track its review status here.':
    '準備できたビルドをストアに提出すると、ここでレビュー状況を追跡できます。',
  'Upgrade for longer retention.':
    'より長い保持期間が必要な場合は、アップグレードしてください。',
  'Longer retention is available on Enterprise.':
    'Enterprise プランでは、より長い保持期間をご利用いただけます。',
  'Activity will appear here as you use your project':
    'プロジェクトを使用すると、ここにアクティビティが表示されます',
  'Human vs AI traffic (last 30 days)': '人間と AI のトラフィック (過去 30 日)',
  'Add your first website to start tracking analytics':
    '分析の追跡を始めるには、最初の Web サイトを追加してください',
  'Human visitors vs AI agents and crawlers':
    '人間の訪問者と AI エージェントおよびクローラー',
  'Human sign-ups attributed to AI agent discovery':
    'AI エージェント経由の発見に起因する人間のサインアップ',
  'of human conversions came from users who discovered you via AI agents':
    'の人間によるコンバージョンは、AI エージェント経由で発見したユーザーから発生しました',
  'Optimize docs and key pages for AI visibility to increase discovery-driven sign-ups':
    'AI からの可視性を高めるためにドキュメントと主要ページを最適化し、発見経由のサインアップを増やしましょう',
  'Top AI platforms crawling and accessing your site':
    'サイトをクロールまたはアクセスしている上位 AI プラットフォーム',
  'Measure how often visitors complete specific actions. Goals allow you to track registrations, button clicks, form completions, external link clicks, file downloads, 404 error pages and more.':
    '訪問者が特定のアクションを完了する頻度を測定します。目標を使うと、登録、ボタンクリック、フォーム完了、外部リンククリック、ファイルダウンロード、404 エラーページなどを追跡できます。',
  'Connect as guest or a project user, then subscribe to channels to inspect WebSocket traffic. You can also insert sample frames to preview payload structure.':
    'ゲストまたはプロジェクトユーザーとして接続し、チャンネルを購読して WebSocket トラフィックを確認します。サンプルフレームを挿入してペイロード構造をプレビューすることもできます。',
  'Add a channel subscription to start receiving and logging Realtime frames.':
    'Realtime フレームの受信とログ記録を開始するには、チャンネル購読を追加してください。',
  'Incoming and outgoing WebSocket frames will appear here as they arrive.':
    '送受信された WebSocket フレームは、到着するとここに表示されます。',
  'Select guest or a project user to connect as.':
    '接続に使用するゲストまたはプロジェクトユーザーを選択してください。',
  'Guest connections do not send a session or JWT. Subscribe only to channels with public read permissions.':
    'ゲスト接続ではセッションや JWT は送信されません。公開読み取り権限のあるチャンネルのみ購読してください。',
  'User connections create a JWT for the selected project user when you connect.':
    'ユーザー接続では、接続時に選択したプロジェクトユーザー用の JWT が作成されます。',
  'Sample frame for reference only. Nothing was sent over the network and no project data was changed.':
    'サンプルフレームは参照用です。ネットワークには何も送信されず、プロジェクトデータも変更されていません。',
  'Sample frames are added locally for reference. Nothing is sent over the network.':
    'サンプルフレームは参照用にローカルで追加されます。ネットワークには何も送信されません。',
  'Incoming event after a user record changes':
    'ユーザーレコード変更後の受信イベント',
  'Incoming event after a storage file is uploaded':
    'ストレージファイルアップロード後の受信イベント',
  'Server handshake after the WebSocket opens':
    'WebSocket オープン後のサーバーハンドシェイク',
  'Subscribe to a channel. Add query filters to each subscription separately.':
    'チャンネルを購読します。クエリフィルターは各購読に個別に追加してください。',
  'Configure a channel now. Add queries per subscription, then connect.':
    '今すぐチャンネルを設定してください。購読ごとにクエリを追加してから接続します。',
  'Add a subscription to configure channels and query filters.':
    'チャンネルとクエリフィルターを設定するには、購読を追加してください。',
  'One subscribe call per configured subscription':
    '設定済み購読ごとに 1 回の購読呼び出し',
  'Query filters are included per subscription where configured.':
    '設定されている場合、クエリフィルターは購読ごとに含まれます。',
  'Authenticated channels require an active session or JWT on the client.':
    '認証済みチャンネルには、クライアント上のアクティブなセッションまたは JWT が必要です。',
  'Add a subscription in the debugger to generate channel-specific subscribe calls. Add query filters on each subscription as needed.':
    'チャンネル固有の購読呼び出しを生成するには、デバッガーで購読を追加してください。必要に応じて各購読にクエリフィルターを追加します。',
  'Active realtime channels will appear here when they are created':
    'アクティブな Realtime チャンネルが作成されるとここに表示されます',
  'Realtime messages will appear here when they are received':
    'Realtime メッセージを受信するとここに表示されます',
  'Select a date range to view connection data':
    '接続データを表示する日付範囲を選択してください',
  'Select a date range to view messages data':
    'メッセージデータを表示する日付範囲を選択してください',
  'Select a date range to view channels data':
    'チャンネルデータを表示する日付範囲を選択してください',
  'Real-time connection count over time. Shows the number of active WebSocket connections at any given moment.':
    '時間経過に伴うリアルタイム接続数です。任意の時点でアクティブな WebSocket 接続数を表示します。',
  'Messages per minute over time. Tracks the rate at which realtime messages are being sent through the system.':
    '時間経過に伴う 1 分あたりのメッセージ数です。Realtime メッセージがシステムを通じて送信される速度を追跡します。',
  'Number of active channels over time. Displays how many different realtime channels are currently being listened to.':
    '時間経過に伴うアクティブチャンネル数です。現在リッスンされている Realtime チャンネルの数を表示します。',
  'Connect your first app to start building with Appwrite. Add web apps, mobile apps, or server SDKs to get started.':
    'Appwrite で開発を始めるには、最初のアプリを接続してください。Web アプリ、モバイルアプリ、またはサーバー SDK を追加して始めましょう。',
  'for development (no port or protocol). Add a separate platform for each origin (e.g. localhost and production).':
    '開発用です (ポートやプロトコルは不要)。各オリジンごとに別のプラットフォームを追加してください (例: localhost と本番環境)。',
  'Origin your app will call Appwrite from (no protocol or port). Use localhost for local development.':
    'アプリが Appwrite を呼び出す元のオリジンです (プロトコルやポートは不要)。ローカル開発には localhost を使用してください。',
  'Hand off a ready-made prompt with your endpoint and project ID to your favourite AI tool, or copy it anywhere.':
    'エンドポイントとプロジェクト ID を含む準備済みプロンプトをお好みの AI ツールに渡すか、任意の場所にコピーできます。',
  'Clone the starter, drop in your credentials, then run the app and send a ping to confirm the link.':
    'スターターをクローンし、認証情報を設定してからアプリを実行し、ping を送信して接続を確認してください。',
  'Apps tell Appwrite which origins or bundle IDs are allowed to call your project API. Choose the kind of client you are building - you can register more apps later.':
    'アプリは、どのオリジンまたはバンドル ID がプロジェクト API を呼び出せるかを Appwrite に伝えます。作成するクライアントの種類を選択してください。後からさらにアプリを登録できます。',
  'Your app talks to Appwrite from the hostname or bundle you register, using the project API endpoint.':
    'アプリは、登録したホスト名またはバンドルから、プロジェクト API エンドポイントを使って Appwrite と通信します。',
  'Keep this tab open while your app is running so Appwrite can confirm the connection.':
    'Appwrite が接続を確認できるように、アプリの実行中はこのタブを開いたままにしてください。',
  Cancel: 'キャンセル',
  Delete: '削除',
  Update: '更新',
  Copy: 'コピー',
  Done: '完了',
  Name: '名前',
  Never: 'なし',
  Scopes: 'スコープ',
  Explorer: 'Explorer',
  'Playground mode': 'プレイグラウンドのモード',
  APIs: 'API',
  Other: 'その他',
  Breakdown: '内訳',
  Skipped: 'スキップ済み',
  skipped: 'スキップ済み',
  Skip: 'スキップ',
  Open: '開く',
  Soon: '近日公開',
  Connect: '接続',
  Auth: '認証',
  Databases: 'データベース',
  Storage: 'ストレージ',
  Functions: '関数',
  Messaging: 'メッセージング',
  Sites: 'サイト',
  Build: 'ビルド',
  Deploy: 'デプロイ',
  'You’re on your way - small steps add up fast.':
    '順調に進んでいます。小さな一歩がすぐに大きな進捗になります。',
  'Nice - you’re already moving.': 'いいですね。すでに進み始めています。',
  'You’re gaining steam - keep going.':
    '勢いが出てきました。その調子で進めましょう。',
  'Keep at it - you’re building something real.':
    'そのまま続けましょう。確かなものを作っています。',
  'You’re past the awkward early bit - nice.':
    '最初の難しい部分を越えました。いい感じです。',
  'More than halfway - you’re in the zone.':
    '半分以上進みました。集中できています。',
  'You’re past the halfway mark. Don’t stop now.':
    '半分を越えました。ここで止まらず進めましょう。',
  'So close - you’re almost there.': 'あと少しです。もうすぐ完了です。',
  'You’re inches from the finish line.': 'ゴールは目前です。',
  'The hard part’s behind you - wrap it up.':
    '難しい部分は終わりました。仕上げましょう。',
  'Last lap - you’ve got this.': 'ラストスパートです。きっとできます。',
  'Nice work - you’re all set to build.':
    'お疲れさまでした。開発を始める準備が整いました。',
  'Everything’s wired. Time to ship something great.':
    'すべて接続されました。すばらしいものをリリースしましょう。',
  'Checklist complete. You’ve got this.':
    'チェックリストが完了しました。準備は万端です。',
  'That’s the full tour. Go build.':
    'ツアーはこれで完了です。さあ、作り始めましょう。',
  by: 'による',
  Firewall: 'Firewall',
  'Open Firewall': 'Firewall を開く',
  'Turn off sound': '音声をオフ',
  'Turn on sound': '音声をオン',
  'Skip to console': 'コンソールへスキップ',
  'Project rules that run before traffic reaches your API, Functions, or Sites.':
    'API、Functions、Sites へのトラフィックに到達する前に適用されるプロジェクトルール。',
  'Deny, rate limit, redirect, or challenge requests before they hit your API, Functions, or Sites.':
    'API、Functions、サイトに届く前に、リクエストを拒否、レート制限、リダイレクト、またはチャレンジできます。',
  'This one is harmless. Firewall stops the rest before they reach your API, Functions, or Sites.':
    'このクモは無害です。それ以外は API、Functions、サイトに届く前に Firewall が止めます。',
  'Block this crawler': 'このクローラーをブロック',
  'Blocked by Firewall': 'Firewall によりブロック',
  'Keep unwanted bots out of your app': '不要なボットをアプリから締め出す',
  'Deny crawlers and scrapers': 'クローラーやスクレイパーを拒否',
  'Return a 403 to any request that matches your conditions.':
    '条件に一致するリクエストに 403 を返します。',
  'Rate limit noisy clients': '過剰なリクエストをレート制限',
  'Throttle each client IP and return a 429 once it goes over quota.':
    'クライアント IP ごとにリクエストを抑制し、上限を超えると 429 を返します。',
  'Preview impact first': '事前に影響をプレビュー',
  'See how much recent traffic a rule would match before you enable it.':
    'ルールを有効にする前に、最近のトラフィックのうち一致する量を確認できます。',
  Rules: 'ルール',
  Analytics: 'アナリティクス',
  Logs: 'ログ',
  Status: 'ステータス',
  Rule: 'ルール',
  Action: 'アクション',
  Priority: '優先度',
  Conditions: '条件',
  Stats: '統計',
  total: '合計',
  blocked: 'ブロック済み',
  allowed: '許可済み',
  Disable: '無効化',
  Enable: '有効化',
  Copied: 'コピー済み',
  Block: 'ブロック',
  Allow: '許可',
  Challenge: 'チャレンジ',
  Description: '説明',
  Requests: 'リクエスト',
  Enabled: '有効',
  Blocked: 'ブロック済み',
  Allowed: '許可済み',
  Challenged: 'チャレンジ済み',
  Refresh: '更新',
  Export: 'エクスポート',
  Timestamp: 'タイムスタンプ',
  Path: 'パス',
  Method: 'メソッド',
  Country: '国',
  Distribution: 'Distribution',
  App: 'アプリ',
  Platforms: 'プラットフォーム',
  Identifier: '識別子',
  Updated: '更新日',
  apps: 'アプリ',
  Building: 'ビルド中',
  Ready: '準備完了',
  Failed: '失敗',
  Canceled: 'キャンセル済み',
  Queued: 'キュー済み',
  Processing: '処理中',
  Published: '公開済み',
  Rejected: '拒否済み',
  Framework: 'Framework',
  Create: '作成',
  Configuration: '設定',
  Builds: 'ビルド',
  Platform: 'プラットフォーム',
  Version: 'バージョン',
  Duration: '所要時間',
  Created: '作成日',
  Submissions: '提出',
  Provider: 'プロバイダー',
  Track: 'トラック',
  Release: 'リリース',
  Submitted: '提出済み',
  Activity: 'アクティビティ',
  Event: 'イベント',
  Actor: '実行者',
  Type: 'タイプ',
  Resource: 'リソース',
  Time: '時刻',
  Retention: '保持',
  Upgrade: 'アップグレード',
  Deleted: '削除済み',
  Executed: '実行済み',
  Uploaded: 'アップロード済み',
  Viewed: '表示済み',
  User: 'ユーザー',
  Admin: '管理者',
  Guest: 'ゲスト',
  System: 'システム',
  document: 'ドキュメント',
  collection: 'コレクション',
  database: 'データベース',
  file: 'ファイル',
  bucket: 'バケット',
  function: '関数',
  user: 'ユーザー',
  team: 'チーム',
  site: 'サイト',
  rule: 'ルール',
  project: 'プロジェクト',
  activities: 'アクティビティ',
  Email: 'メール',
  Hostname: 'ホスト名',
  Client: 'クライアント',
  Engine: 'エンジン',
  Device: 'デバイス',
  Location: 'ロケーション',
  Scope: 'スコープ',
  Unknown: '不明',
  Overview: '概要',
  Total: '合計',
  Hide: '非表示',
  Show: '表示',
  Database: 'データベース',
  Table: 'テーブル',
  Function: '関数',
  File: 'ファイル',
  Bucket: 'バケット',
  Document: 'ドキュメント',
  Collection: 'コレクション',
  Team: 'チーム',
  Site: 'サイト',
  Project: 'プロジェクト',
  Desktop: 'デスクトップ',
  Mobile: 'モバイル',
  Tablet: 'タブレット',
  Website: 'Web サイト',
  Visitors: '訪問者',
  Traffic: 'トラフィック',
  websites: 'Web サイト',
  Visit: '訪問',
  Remove: '削除',
  Disabled: '無効',
  Human: '人間',
  visits: '訪問',
  Channels: 'チャンネル',
  Sources: 'ソース',
  Campaigns: 'キャンペーン',
  Social: 'ソーシャル',
  Direct: '直接',
  Referral: '参照元',
  Pages: 'ページ',
  Locations: 'ロケーション',
  Map: '地図',
  Countries: '国',
  Regions: 'リージョン',
  Cities: '都市',
  unique: 'ユニーク',
  Technology: 'テクノロジー',
  Browsers: 'ブラウザー',
  Devices: 'デバイス',
  visitors: '訪問者',
  Goals: '目標',
  Settings: '設定',
  more: 'その他',
  Days: '日',
  Today: '今日',
  Clear: 'クリア',
  Apply: '適用',
  Compare: '比較',
  vs: 'vs',
  Realtime: 'Realtime',
  Connected: '接続済み',
  Connecting: '接続中',
  Disconnected: '切断済み',
  Offline: 'オフライン',
  Disconnect: '切断',
  Subscriptions: 'サブスクリプション',
  Messages: 'メッセージ',
  Resume: '再開',
  Pause: '一時停止',
  Sample: 'サンプル',
  Suggested: '推奨',
  Live: 'ライブ',
  Query: 'クエリ',
  All: 'すべて',
  In: '受信',
  Out: '送信',
  Filters: 'フィルター',
  None: 'なし',
  Search: '検索',
  Value: '値',
  True: '真',
  False: '偽',
  Attribute: '属性',
  Operator: '演算子',
  String: '文字列',
  Integer: '整数',
  Float: '浮動小数点',
  Boolean: 'ブール値',
  Datetime: '日時',
  equal: '等しい',
  Expand: '展開',
  Collapse: '折りたたむ',
  for: '対象',
  Close: '閉じる',
  attempt: '試行',
  of: '/',
  Channel: 'チャンネル',
  Subscribers: 'サブスクライバー',
  channels: 'チャンネル',
  Events: 'イベント',
  messages: 'メッセージ',
  Connections: '接続',
  connections: '接続',
  Apps: 'アプリ',
  Continue: '続行',
  Recommended: '推奨',
  Prompt: 'プロンプト',
  Web: 'Web',
  Connection: '接続',
  Change: '変更',
  Expired: '期限切れ',
  scopes: 'スコープ',
  scope: 'スコープ',
  Expires: '期限',
  Triggers: 'トリガー',
  Preview: 'プレビュー',
  Production: '本番',
  Prefix: 'プレフィックス',
  Exclude: '除外',
  Folder: 'フォルダー',
  Monorepo: 'モノレポ',
  Server: 'サーバー',
  Using: '使用中',
  Terminal: 'ターミナル',
  Docs: 'ドキュメント',
  Skills: 'スキル',
  Tools: 'ツール',
  and: 'と',
  Manual: '手動',
  Repository: 'リポジトリ',
  Back: '戻る',
  Redeploy: '再デプロイ',
  Timeout: 'タイムアウト',
  Waiting: '待機中',
  Target: 'ターゲット',
  Branch: 'Branch',
  Redirect: 'リダイレクト',
  Custom: 'カスタム',
  docs: 'ドキュメント',
  buckets: 'バケット',
  databases: 'データベース',
  domains: 'ドメイン',
  functions: '関数',
  sites: 'サイト',
  'firewall rule': 'ファイアウォールルール',
  'firewall rules': 'ファイアウォールルール',
  'Firewall rules': 'ファイアウォールルール',
  Downgraded: 'ダウングレード済み',
  Import: 'インポート',
  Memory: 'メモリ',
  Availability: '可用性',
  Available: '利用可能',
  or: 'または',
  then: '次に',
  avatars: 'アバター',
  Organizations: '組織',
  Install: 'インストール',
  // SMTP quick setup (universal card: Resend and Bird today, Mailgun next)
  'Connect an email provider and Appwrite fills in your SMTP settings automatically.':
    'メールプロバイダーを接続すると、Appwrite が SMTP 設定を自動で入力します。',
  'Set up': 'セットアップ',
  'Creates a sending-only API key for a verified domain.':
    '検証済みドメイン用の送信専用 API キーを作成します。',
  'Creates an API key that can only send email.':
    'メール送信のみ行える API キーを作成します。',
  'Creates a domain sending key for a verified domain.':
    '検証済みドメイン用のドメイン送信キーを作成します。',
  'Failed to connect the email provider':
    'メールプロバイダーへの接続に失敗しました',
  'The provider was authorized for a different Appwrite account. Try again while signed in to this account.':
    'プロバイダーは別の Appwrite アカウントに対して認可されました。このアカウントにサインインした状態でもう一度お試しください。',
  'Loading domains…': 'ドメインを読み込み中…',
  'Failed to load domains from the email provider':
    'メールプロバイダーからドメインを読み込めませんでした',
  'No verified domains': '検証済みのドメインがありません',
  'Add and verify a sending domain, then check again.':
    '送信ドメインを追加して検証し、もう一度確認してください。',
  'Manage domains': 'ドメインを管理',
  'Check again': '再確認',
  'The credential is restricted to this domain and can only send email.':
    'この認証情報はこのドメインに制限され、メール送信のみ行えます。',
  'The credential can only send email. It is not tied to a domain, so pick the one your sender address uses.':
    'この認証情報はメール送信のみ行えます。特定のドメインには紐づかないため、送信者アドレスのドメインを選択してください。',
  'Must use the selected domain.': '選択したドメインを使用する必要があります。',
  'Enter a sender name.': '送信者名を入力してください。',
  'Enter a sender email on the selected domain.':
    '選択したドメインの送信者メールアドレスを入力してください。',
  'Authorization expired': '認可の有効期限が切れました',
  'Reconnect your provider account to continue.':
    '続行するにはプロバイダーアカウントを再接続してください。',
  'Failed to set up SMTP with the email provider':
    'メールプロバイダーでの SMTP セットアップに失敗しました',
  'Let Appwrite create the API key for a verified domain and fill these fields.':
    'Appwrite が検証済みドメイン用の API キーを作成し、これらの項目を入力します。',
  'Generate API key': 'API キーを生成',
  'One-click Resend sender': 'ワンクリック Resend 送信者',
  'One-click Bird sender': 'ワンクリック Bird 送信者',
  'Creating the sending credential…': '送信用の認証情報を作成中…',
  'Failed to create the API key with the email provider':
    'メールプロバイダーでの API キーの作成に失敗しました',
  'API key created and filled in below. Review and create the provider.':
    'API キーを作成し、以下に入力しました。内容を確認してプロバイダーを作成してください。',
  'One-click setup': 'ワンクリックセットアップ',
  'Notify me': '通知を受け取る',
  'You will be notified': '通知されます',
  "You'll no longer be notified about this provider.":
    'このプロバイダーについては今後通知しません。',
  'Failed to update notification preferences': '通知設定を更新できませんでした',
  "You'll be notified when this provider is available.":
    'このプロバイダーが利用可能になったらお知らせします。',
  'Sending domain': '送信ドメイン',
  Sender: '送信者',
  'Disconnect Resend': 'Resend を切断',
  'Disconnect Bird': 'Bird を切断',
  'Disconnect Mailgun': 'Mailgun を切断',
  'Provider actions': 'プロバイダーの操作',
  'Set up SMTP with Resend': 'Resend で SMTP をセットアップ',
  'Set up SMTP with Bird': 'Bird で SMTP をセットアップ',
  'Set up SMTP with Mailgun': 'Mailgun で SMTP をセットアップ',
  'Creating credential and saving SMTP settings…':
    '認証情報を作成して SMTP 設定を保存中…',
  'Custom SMTP is enabled and your project now sends emails through this provider.':
    'カスタム SMTP が有効になり、プロジェクトはこのプロバイダー経由でメールを送信するようになりました。',
  'Connect with Resend': 'Resend に接続',
  'Connect with Bird': 'Bird に接続',
  'Connect with Mailgun': 'Mailgun に接続',
  'Appwrite will no longer be able to create sending credentials for this provider. Credentials already saved in your SMTP settings keep working.':
    'Appwrite はこのプロバイダーの送信用認証情報を作成できなくなります。SMTP 設定に保存済みの認証情報は引き続き動作します。',
  'Provider disconnected': 'プロバイダーを切断しました',
  'Failed to disconnect the provider': 'プロバイダーの切断に失敗しました',
  'Confirm setup': 'セットアップの確認',
  'This browser has no record of starting this authorization, so we will not sign you in automatically.':
    'このブラウザーにはこの認可を開始した記録がないため、自動的にはサインインしません。',
  'Continuing signs you in to the Appwrite account that authorized this provider.':
    '続行すると、このプロバイダーを認可した Appwrite アカウントにサインインします。',
  'This authorization link was already used or has expired. Start the setup again from the console.':
    'この認可リンクは既に使用されたか、有効期限が切れています。コンソールからもう一度セットアップを開始してください。',
  'Back to setup': 'セットアップに戻る',
  'Unable to finish setup': 'セットアップを完了できません',
  'Finishing setup': 'セットアップを完了しています',
  'Restoring your session and returning to the setup.':
    'セッションを復元してセットアップに戻ります。',
  'This link is missing required parameters.':
    'このリンクには必要なパラメーターがありません。',
  // Usage log retention
  'Usage history limit reached': '利用履歴の上限に達しました',
  'Your plan includes': 'ご利用中のプランには',
  'days of usage history. Choose a shorter date range or upgrade for longer retention.':
    '日分の利用履歴が含まれます。短い期間を選択するか、プランをアップグレードしてより長い保持期間をご利用ください。',
  'Too much data for this interval': 'この間隔ではデータが多すぎます',
  'Choose a coarser interval or a shorter date range.':
    'より粗い間隔か、より短い期間を選択してください。',
  'Too many resources to chart': 'グラフにするリソースが多すぎます',
  'This chart sums more resources per interval than one usage read returns.':
    'このグラフは、1 回の使用状況の読み取りで返される数より多いリソースを間隔ごとに合計します。',
  'Too many usage requests': '使用状況のリクエストが多すぎます',
  'Usage reads for this project are rate limited. Try again in a minute.':
    'このプロジェクトの使用状況の読み取りはレート制限されています。1 分後にもう一度お試しください。',
  'days of usage history. Use a shorter range or upgrade for more.':
    '日分の利用履歴が含まれます。短い期間を選ぶか、アップグレードで延長できます。',
  'Use shorter range': '期間を短くする',
  'Date range exceeds log retention': '期間がログ保持期間を超えています',
  'Premium Geo DB required': 'Premium Geo DB が必要です',
  'Enable the Premium Geo DB addon for this project to view city and country usage breakdowns.':
    '都市・国別の使用状況内訳を表示するには、このプロジェクトで Premium Geo DB アドオンを有効にしてください。',
  'Enable Premium Geo DB': 'Premium Geo DB を有効にする',
  'Upgrade plan': 'プランのアップグレード',
  'Premium Geo DB': 'Premium Geo DB',
  'Strengthen security with precise Firewall rules and improve observability across sessions, activity, and usage analytics.':
    'Firewall ルールを精密化してセキュリティを強化し、セッション、アクティビティ、使用状況分析のオブザーバビリティを向上させます。',
  'How this affects your app': 'アプリへの影響',
  'Stronger firewall rules': 'より強力な Firewall ルール',
  'Block or allow traffic by city, state, ISP, ASN, and connection type for precise access control.':
    '都市、州、ISP、ASN、接続タイプでトラフィックをブロックまたは許可し、きめ細かなアクセス制御を実現します。',
  'Richer session and request context':
    'より詳細なセッションとリクエストのコンテキスト',
  'Attach detailed geolocation to Auth sessions, activity logs, and audit trails on every request.':
    'すべてのリクエストで Auth セッション、アクティビティログ、監査証跡に詳細な位置情報を付与します。',
  'Deeper usage insights': 'より深い使用状況の分析',
  'Break down API traffic by city, ISP, and network attributes to spot abuse and regional patterns.':
    '都市、ISP、ネットワーク属性別に API トラフィックを分析し、不正利用や地域パターンを把握します。',
  'Geolocation attributes': '位置情報の属性',
  'Included on every plan': 'すべてのプランに含まれる',
  'Added with Premium Geo DB': 'Premium Geo DB で追加',
  'Location details': '位置情報の詳細',
  'Network details': 'ネットワークの詳細',
  'Enrich sessions, activity, and usage with detailed geolocation from every request.':
    'セッション、アクティビティ、使用状況を、リクエストごとの詳細な位置情報で補強します。',
  'Not enabled': '未有効',
  Continent: '大陸',
  'EU membership': 'EU 加盟',
  Currency: '通貨',
  'State / region': '州 / 地域',
  Timezone: 'タイムゾーン',
  Coordinates: '座標',
  ISP: 'ISP',
  ASN: 'ASN',
  'Connection type': '接続タイプ',
  'Connection usage': '接続の用途',
  'Add premium geolocation details to sessions and requests, including city, timezone, postal code, and ISP.':
    'セッションとリクエストに都市、タイムゾーン、郵便番号、ISP などの詳細な位置情報を追加します。',
  'Premium Geo DB is not available on your current plan. Upgrade your plan to enable it.':
    'Premium Geo DB は現在のプランでは利用できません。有効にするにはプランをアップグレードしてください。',
  'Premium Geo DB is not available on your current plan.':
    'Premium Geo DB は現在のプランでは利用できません。',
  'Payment pending': '支払い保留中',
  "A payment is awaiting confirmation. If you've completed authentication, click refresh to check the payment status.":
    '支払いの確認待ちです。認証が完了している場合は、更新をクリックして支払い状況を確認してください。',
  'Scheduled for removal': '削除予定',
  'Enabled for this project at {price}/month.':
    'このプロジェクトで有効です ({price}/月)。',
  'Enabled for this project.': 'このプロジェクトで有効です。',
  '{price}/month': '{price}/月',
  'Enrich request and session data with premium geolocation. {price}/month, prorated for the current billing cycle.':
    'リクエストとセッションデータを詳細な位置情報で補強します。{price}/月、現在の請求サイクルに按分。',
  'Enrich request and session data with premium geolocation. Billed prorated for the current cycle.':
    'リクエストとセッションデータを詳細な位置情報で補強します。現在のサイクルに按分して請求されます。',
  'Premium Geo DB will be removed at the end of your current billing cycle.':
    'Premium Geo DB は現在の請求サイクル終了時に削除されます。',
  'Keep Premium Geo DB': 'Premium Geo DB を維持',
  'Disable Premium Geo DB': 'Premium Geo DB を無効にする',
  'Premium Geo DB addon has been enabled':
    'Premium Geo DB アドオンが有効になりました',
  'Premium Geo DB addon is already active for this project':
    'Premium Geo DB アドオンはこのプロジェクトですでに有効です',
  'Premium Geo DB addon has been re-enabled':
    'Premium Geo DB アドオンが再有効化されました',
  'Premium Geo DB addon will be removed at the end of your current billing cycle':
    'Premium Geo DB アドオンは現在の請求サイクル終了時に削除されます',
  'Unable to verify Premium Geo DB addon status. Please retry.':
    'Premium Geo DB アドオンの状態を確認できませんでした。再試行してください。',
  "With this add-on, your app's users sign in through their company's identity provider. Each team in this project can verify domains, connect identity providers and turn on Require SSO.":
    'このアドオンを使うと、アプリのユーザーは会社の ID プロバイダー経由でサインインできます。このプロジェクトの各チームは、ドメインの検証、ID プロバイダーの接続、SSO の必須化を行えます。',
  'Starts next cycle': '次のサイクルから開始',
  'The add-on starts with your next billing cycle. Single sign-on can be set up from then.':
    'アドオンは次の請求サイクルから開始されます。それ以降、シングルサインオンを設定できます。',
  '{price}/month, prorated for the current billing cycle.':
    '{price}/月、現在の請求サイクルに按分されます。',
  'Billed monthly, prorated for the current billing cycle.':
    '月額で請求され、現在の請求サイクルに按分されます。',
  'This add-on is not available on your current plan. Upgrade your plan to enable it.':
    'このアドオンは現在のプランでは利用できません。有効にするにはプランをアップグレードしてください。',
  'This add-on is not available on your current plan.':
    'このアドオンは現在のプランでは利用できません。',
  'The add-on will be removed at the end of your current billing cycle.':
    'このアドオンは現在の請求サイクルの終了時に削除されます。',
  "This environment has the add-on of its project. Change it in the project's settings.":
    'この環境ではプロジェクトのアドオンが使われます。変更はプロジェクトの設定で行ってください。',
  "You don't have permission to manage this project's add-ons.":
    'このプロジェクトのアドオンを管理する権限がありません。',
  "Couldn't load the add-on's status.":
    'アドオンの状態を読み込めませんでした。',
  'Keep add-on': 'アドオンを維持',
  'Disable add-on': 'アドオンを無効にする',
  'Enable the Single sign-on add-on': 'シングルサインオンアドオンを有効にする',
  'Disable the Single sign-on add-on': 'シングルサインオンアドオンを無効にする',
  'Single sign-on add-on has been enabled':
    'シングルサインオンアドオンが有効になりました',
  'Single sign-on add-on has been re-enabled':
    'シングルサインオンアドオンが再度有効になりました',
  'Single sign-on add-on is already active for this project':
    'シングルサインオンアドオンはこのプロジェクトですでに有効です',
  'Single sign-on add-on will be removed at the end of your current billing cycle':
    'シングルサインオンアドオンは現在の請求サイクルの終了時に削除されます',
  "Are you sure you want to disable the Single sign-on add-on? It stays active until the end of your current billing cycle and is not renewed. Then nobody signs in to your app through the identity providers of this project's teams, and the teams can no longer verify domains, connect identity providers or turn on Require SSO.":
    'シングルサインオンアドオンを無効にしますか? 現在の請求サイクル終了まで有効のままで、更新されません。その後、このプロジェクトのチームの ID プロバイダー経由でアプリにサインインできなくなり、チームはドメインの検証、ID プロバイダーの接続、SSO の必須化を行えなくなります。',
  'Sign in to Appwrite with your company login':
    '会社のログインで Appwrite にサインイン',
  'People on your verified domains sign in to the Console through your identity provider, and join this organization with the roles you choose.':
    '検証済みドメインのユーザーは ID プロバイダー経由でコンソールにサインインし、選択したロールでこの組織に参加します。',
  'Teammates join on their first sign-in': 'チームメイトは初回サインインで参加',
  'No invites to send. Anyone on your domains gets in with the roles you set.':
    '招待を送る必要はありません。ドメインのユーザーは、設定したロールで参加できます。',
  'Make it the only way in': '唯一のサインイン方法にする',
  'Require SSO, so people on your domains reach the organization only through your identity provider. Owners always keep access.':
    'SSO を必須にすると、ドメインのユーザーは ID プロバイダー経由でのみ組織にアクセスできます。オーナーは常にアクセスできます。',
  'Bring your identity provider': 'お使いの ID プロバイダーをそのまま利用',
  'Okta, Microsoft Entra ID, Google Workspace, Keycloak, or anything that speaks OpenID Connect.':
    'Okta、Microsoft Entra ID、Google Workspace、Keycloak など、OpenID Connect 対応のプロバイダーを利用できます。',
  'Let your customers sign in with their company login':
    '顧客が会社のログインでサインインできるようにする',
  "Users on a team's verified domains sign in to your app through that team's identity provider, and join the team with its roles.":
    'チームの検証済みドメインのユーザーは、そのチームの ID プロバイダー経由でアプリにサインインし、チームのロールで参加します。',
  'An identity provider for each customer': '顧客ごとに ID プロバイダー',
  'Give every customer a team with its own domains and its own identity provider.':
    '顧客ごとに、独自のドメインと ID プロバイダーを持つチームを用意できます。',
  'Users join on their first sign-in': 'ユーザーは初回サインインで参加',
  'No invites to send. They land in the team with the roles you chose.':
    '招待を送る必要はありません。選択したロールでチームに参加します。',
  'Require SSO, team by team': 'チームごとに SSO を必須化',
  "Members on a team's domains get its roles only after signing in through its identity provider.":
    'チームのドメインのメンバーは、そのチームの ID プロバイダー経由でサインインした後にのみロールを取得します。',
  'One add-on covers every team in this project, in each of its environments.':
    '1 つのアドオンで、このプロジェクトのすべてのチームと各環境をカバーします。',
  'Prorated for the current billing cycle.':
    '現在の請求サイクルに合わせて日割り計算されます。',
  'Your company': 'あなたの会社',
  'Your customer': 'あなたの顧客',
  "With this add-on, people on your organization's verified domains sign in to the Console through its identity providers.":
    'このアドオンを使うと、組織の検証済みドメインのユーザーは組織の ID プロバイダー経由でコンソールにサインインします。',
  'This add-on is available on {plans}. Upgrade your plan to enable it.':
    'このアドオンは {plans} で利用できます。有効にするにはプランをアップグレードしてください。',
  "You don't have permission to manage this organization's add-ons.":
    'この組織のアドオンを管理する権限がありません。',
  'Single sign-on add-on is already active for this organization':
    'シングルサインオンアドオンはこの組織ですでに有効です',
  'Set it up for each team on its Single sign-on tab, under Auth.':
    '認証の各チームにある「シングルサインオン」タブで、チームごとに設定します。',
  'Go to teams': 'チームへ移動',
  "Until the add-on is active, nobody signs in through the identity providers of this project's teams and Require SSO has no effect. You can still delete domains and identity providers, and turn Require SSO off.":
    'アドオンが有効になるまで、このプロジェクトのチームの ID プロバイダー経由でサインインするユーザーはおらず、SSO の必須化も適用されません。ドメインと ID プロバイダーの削除、および SSO の必須化をオフにすることは引き続き可能です。',
  "Single sign-on in a project needs the Single sign-on add-on. Enable it in the project's settings.":
    'プロジェクトのシングルサインオンにはシングルサインオンアドオンが必要です。プロジェクトの設定で有効にしてください。',
  'Are you sure you want to disable the Single sign-on add-on? It stays active until the end of your current billing cycle and is not renewed. Then single sign-on for the organization stops, and people who can only sign in through your identity providers can no longer sign in.':
    'シングルサインオンアドオンを無効にしますか? 現在の請求サイクル終了まで有効のままで、更新されません。その後、組織のシングルサインオンは停止し、ID プロバイダー経由でしかサインインできないユーザーはサインインできなくなります。',
  'Payment could not be authorized. Please try enabling the addon again.':
    '支払いを承認できませんでした。アドオンの有効化を再試行してください。',
  'Add a payment method to your organization before enabling this addon.':
    'このアドオンを有効にする前に、組織に支払い方法を追加してください。',
  'By clicking Enable, the monthly addon amount will be added to your subscription and your payment method will be charged the prorated amount immediately for the remaining days in your billing cycle.':
    '「有効にする」をクリックすると、月額アドオン料金がサブスクリプションに追加され、請求サイクルの残日数分の按分額がすぐに支払い方法に請求されます。',
  'By clicking Enable, your payment method will be charged for the prorated amount for the remaining days in your billing cycle, and the addon will be added to this project subscription for future cycles.':
    '「有効にする」をクリックすると、請求サイクルの残日数分の按分額が支払い方法に請求され、今後のサイクル向けにこのプロジェクトのサブスクリプションへアドオンが追加されます。',
  'Richer geolocation on users and usage for better security and observability.':
    'ユーザーと利用状況の位置情報を強化し、セキュリティとオブザーバビリティを向上します。',
  'Due today (prorated)': '本日お支払い (按分)',
  '* Plus applicable tax and fees':
    '* 税および手数料が別途かかる場合があります',
  'Are you sure you want to disable the Premium Geo DB addon? The addon will remain active until the end of your current billing cycle and will not be renewed.':
    'Premium Geo DB アドオンを無効にしますか? アドオンは現在の請求サイクル終了まで有効のままで、更新されません。',
  'Upgrade required': 'アップグレードが必要です',
  'This feature requires an upgrade to access.':
    'この機能を利用するにはアップグレードが必要です。',

  // Git contributor authorization (GitHub PR check)
  'Approve deployment': 'デプロイを承認',
  'Authorize Git deployment': 'Git デプロイを承認',
  'Git deployment authorized': 'Git デプロイを承認しました',
  'A contributor opened this pull request. Approve it to start the Git deployment.':
    'コントリビューターがこのプルリクエストを開きました。承認すると Git デプロイが開始されます。',
  'The build will start shortly.': 'まもなくビルドが開始されます。',
  Approved: '承認済み',
  'Merge request': 'マージリクエスト',
  'Pull request': 'プルリクエスト',
  'Failed to approve deployment': 'デプロイの承認に失敗しました',
  'Pause live updates': 'ライブ更新を一時停止',
  'Pause live updates to refresh manually':
    '手動で更新するにはライブ更新を一時停止してください',
  'Resume live updates': 'ライブ更新を再開',
  'Updating…': '更新中…',
  Paused: '一時停止',
  'AI discovery': 'AI ディスカバリー',
  'Agent crawler breakdown is not available on this dataset yet':
    'このデータセットではエージェントクローラーの内訳はまだ利用できません',
  'This view does not include mock ChatGPT, Claude, or Perplexity counts. Measure coding-agent fetches on llms.txt and Markdown docs in Plausible instead of chatgpt.com referrers.':
    'このビューに ChatGPT、Claude、Perplexity のモック件数は含まれません。chatgpt.com リファラではなく、llms.txt と Markdown ドキュメントへのコーディングエージェント取得を Plausible で計測してください。',

  // Project environment switcher
  Environments: '環境',
  'Switch environment': '環境を切り替え',
  'Create environment': '環境を作成',
  'Rename environment': '環境の名前を変更',
  'Delete environment': '環境を削除',
  'Enter environment name': '環境名を入力',
  'Only the name changes. The environment ID stays the same.':
    '変更されるのは名前だけです。環境 ID はそのままです。',
  'Are you sure you want to delete this environment? Its resources and users are removed with it. This action cannot be undone.':
    'この環境を削除してもよろしいですか? リソースとユーザーもあわせて削除されます。この操作は元に戻せません。',
  'Environment created': '環境を作成しました',
  'Environment renamed': '環境の名前を変更しました',
  'Environment deleted': '環境を削除しました',
  'Failed to create environment': '環境の作成に失敗しました',
  'Failed to rename environment': '環境の名前の変更に失敗しました',
  'Failed to delete environment': '環境の削除に失敗しました',
  'Too many environments created for this project in the last hour. Try again later.':
    'このプロジェクトで過去 1 時間に作成された環境が多すぎます。しばらくしてからもう一度お試しください。',
  // Migration resource types copied into an environment
  'Function variable': 'Function の変数',
  'Function variables': 'Function の変数',
  'Messaging providers': 'メッセージングプロバイダー',
  'OAuth2 provider': 'OAuth2 プロバイダー',
  'Project variable': 'プロジェクト変数',
  'SMTP settings': 'SMTP 設定',
  'Security policies': 'セキュリティポリシー',
  'Site deployment': 'サイトのデプロイ',
  'Site deployments': 'サイトのデプロイ',
  'Site variable': 'サイト変数',
  'Site variables': 'サイト変数',
  // Environment switcher order, banner and creation wizard
  'The copy from the project is under way. Its progress shows in the corner of the environment.':
    'プロジェクトからのコピーを実行中です。進行状況は環境の隅に表示されます。',
  'Failed to update environment order': '環境の順序を更新できませんでした',
  'Project environment': 'プロジェクト環境',
  'Switch to production': '本番に切り替え',
  'Environment ID': '環境 ID',
  // Environments by plan: Pro and above, and the cap per project
  'Project environments are available on Pro':
    'プロジェクト環境は Pro プランで利用できます',
  'does not include project environments. Upgrade to give each project environments such as staging and preview, with resources and users of their own.':
    'にはプロジェクト環境が含まれていません。アップグレードすると、各プロジェクトに staging や preview などの環境を作成でき、それぞれが独自のリソースとユーザーを持ちます。',
  environments: '個の環境',
  'environments per project.': '個の環境をプロジェクトごとに作成できます。',
  'Delete an environment to create another.':
    '別の環境を作成するには、環境を 1 つ削除してください。',
  // Environments for a plan without them: examples in the switcher and the upgrade they open
  'Add an environment': '環境を追加',
  'Test before you release': 'リリース前にテスト',
  'Share work in progress': '作業中の内容を共有',
  'Break things freely': '気兼ねなく試せる',
  'Try changes before your users do': 'ユーザーより先に変更を試す',
  'An environment is a separate copy of your project, with its own resources and users.':
    '環境はプロジェクトの独立したコピーで、独自のリソースとユーザーを持ちます。',
  '{plan} includes up to {limit} environments per project.':
    '{plan} プランでは、プロジェクトごとに最大 {limit} 個の環境を作成できます。',
  'Start from a copy of production': '本番のコピーから始める',
  'Copy databases, functions and settings. Bringing data is optional.':
    'データベース、Functions、設定をコピーできます。データのコピーは任意です。',
  'Keep production untouched': '本番には影響しません',
  'Each environment has its own data, files and users.':
    '環境ごとにデータ、ファイル、ユーザーが分かれています。',
  'Switch with one line': '1 行で切り替え',
  'Same project ID and endpoint. Set the environment ID in your SDK.':
    'プロジェクト ID とエンドポイントはそのままです。SDK に環境 ID を設定するだけです。',
  'Upgrade to {plan}': '{plan} にアップグレード',
  // Settings of an environment: its name, its ID, and deleting it
  'Environment name has been updated': '環境名を更新しました',
  'Failed to update environment name': '環境名の更新に失敗しました',
  "Access this environment with the project's API Endpoint and Project ID, and the Environment ID that tells it apart from production.":
    'この環境には、プロジェクトの API エンドポイントとプロジェクト ID に加え、本番と区別するための環境 ID を使用してアクセスします。', // pragma: allowlist secret
  'Permanently delete this environment with its resources and users. The project it belongs to and its other environments are not affected. This action cannot be undone.':
    'この環境をリソースとユーザーごと完全に削除します。この環境が属するプロジェクトと他の環境には影響しません。この操作は元に戻せません。',
  Environment: '環境',
  'Project:': 'プロジェクト:',
  'Failed to load migrations': 'マイグレーションの読み込みに失敗しました',
  'Failed to refresh migrations': 'マイグレーションの更新に失敗しました',
  'The list below may be out of date.':
    '以下の一覧は最新でない可能性があります。',
  'An environment with this ID already exists in this project.':
    'この ID の環境はこのプロジェクトに既に存在します。',
  'Use lowercase letters, numbers and hyphens, starting with a letter or a number.':
    '英小文字、数字、ハイフンを使い、先頭は英字か数字にしてください。',
  'What your apps pass as the environment next to the project ID, so pick one you can type: staging, preview, qa.':
    'アプリがプロジェクト ID と一緒に環境として渡す値です。staging、preview、qa のように入力しやすいものを選んでください。',
  'Use your project ID and environment ID, joined by a slash, as the access key and an API key with these Storage scopes as the secret:':
    'プロジェクト ID と環境 ID をスラッシュでつないだものをアクセスキーに、次の Storage スコープを持つ API キーをシークレットに使います:',
  'Connect to this environment': 'この環境に接続',
  'Same endpoint and project ID as production. The environment ID is what tells them apart.':
    'エンドポイントとプロジェクト ID は本番と同じです。環境 ID で区別します。',
  'Changes here do not affect production.':
    'ここでの変更は本番に影響しません。',
  'Name the environment and choose where it starts.':
    '環境に名前を付け、開始方法を選択します。',
  'An environment is a separate project. Copying keeps the IDs of what it brings over.':
    '環境は別のプロジェクトです。コピーしたものの ID はそのまま残ります。',
  'Structure and settings are cloned, data only where you ask for it.':
    '構成と設定がクローンされます。データは指定した分だけです。',
  'Structure is selected by default. Include data only where you need it.':
    '構成は最初から選択されています。データは必要な分だけ含めてください。',
  'Pick what to copy from the project.':
    'プロジェクトからコピーする内容を選択します。',
  'Point your app at the new environment.': 'アプリを新しい環境に接続します。',
  'Open environment': '環境を開く',
  'An environment is a project of its own. Point an app at it with this project ID; the API endpoint is the one your project already uses.':
    '環境はそれ自体が1つのプロジェクトです。このプロジェクト ID を使ってアプリを接続してください。API エンドポイントはプロジェクトで使用しているものと同じです。',
  'API endpoint': 'API エンドポイント',
  'Send your first message': '最初のメッセージを送信',
  'Reach your users by email, SMS, and push notifications from one place.':
    'メール、SMS、プッシュ通知でユーザーに届けられます。すべて 1 か所で管理できます。',
  'Connect an email, SMS, or push provider like SendGrid, Twilio, or FCM.':
    'SendGrid、Twilio、FCM などのメール、SMS、プッシュのプロバイダーを接続します。',
  'Group users into topics so you can reach all of them with one message.':
    'ユーザーをトピックにまとめると、1 通のメッセージで全員に届けられます。',
  'Send a message': 'メッセージを送信',
  'Write it once, then send it now or schedule it for later.':
    '一度作成したら、すぐに送信することも、後で送信するよう予約することもできます。',
  'Create your first topic': '最初のトピックを作成',
  'Topics group subscribers so you can message everyone who opted in at once.':
    'トピックは購読者をまとめます。登録したすべての人に一度にメッセージを送れます。',
  'Name it after what people subscribe to, like product updates or alerts.':
    '製品のお知らせやアラートなど、購読内容がわかる名前を付けます。',
  'Subscribe users through their email, phone, or push targets.':
    'メール、電話番号、プッシュのターゲットを通じてユーザーを登録します。',
  'Message the topic': 'トピックにメッセージを送信',
  'Choose the topic as the audience when you create a message.':
    'メッセージを作成するときに、トピックを送信先として選択します。',
  'Connect your first provider': '最初のプロバイダーを接続',
  'Providers deliver your messages. Connect services like SendGrid, Twilio, or Firebase Cloud Messaging.':
    'プロバイダーがメッセージを配信します。SendGrid、Twilio、Firebase Cloud Messaging などのサービスを接続しましょう。',
  'Choose a channel': 'チャネルを選択',
  'Pick email, SMS, or push, then a provider for it.':
    'メール、SMS、プッシュのいずれかを選び、そのプロバイダーを選択します。',
  'Add credentials': 'アクセス資格情報を追加',
  'Paste the API key or credentials from your provider account.':
    'プロバイダーのアカウントから API キーまたはアクセス資格情報を貼り付けます。',
  'Start sending': '送信を開始',
  'Messages on that channel go through the provider you enabled.':
    'そのチャネルのメッセージは、有効にしたプロバイダー経由で送信されます。',
  'Every change is recorded': 'すべての変更を記録',
  'Creates, updates, deletes, and sign-ins from the Console, SDKs, CLI, and API all land here.':
    'コンソール、SDK、CLI、API からの作成、更新、削除、サインインがすべてここに記録されます。',
  'Filter what matters': '必要な情報に絞り込む',
  'Narrow the log by actor, event, resource, or time range to answer who changed what.':
    '実行者、イベント、リソース、期間でログを絞り込み、誰が何を変更したかを確認できます。',
  'Inspect any entry': '各エントリを詳しく確認',
  'Open an event to see the IP address, location, device, and the full payload.':
    'イベントを開くと、IP アドレス、場所、デバイス、ペイロード全体を確認できます。',
  'Your project audit trail': 'プロジェクトの監査ログ',
  'Every change to this project is logged here: who made it, from where, and when. New activity shows up as soon as you or your apps start working with the project.':
    'このプロジェクトへのすべての変更が、誰が、どこから、いつ行ったかとともにここに記録されます。あなたやアプリがプロジェクトを使い始めると、すぐに新しいアクティビティが表示されます。',
  'Pick the scopes': 'スコープを選択',
  'Grant only what your server needs, from reading users to writing rows. You can change scopes later.':
    'ユーザーの読み取りから行の書き込みまで、サーバーに必要な権限だけを付与します。スコープは後から変更できます。',
  'Set an expiration': '有効期限を設定',
  'Keys can live forever or expire on a date, so short-lived scripts never leave access behind.':
    'キーは無期限にも、指定日に失効させることもできます。一時的なスクリプトのアクセスが残ることはありません。',
  'Use it on your server': 'サーバーで使用',
  'Pass the secret to a server SDK or the CLI. Keep it out of browsers and mobile apps.':
    'シークレットはサーバー SDK または CLI に渡します。ブラウザーやモバイルアプリには含めないでください。',
  'Create your first API key': '最初の API キーを作成',
  'API keys let your servers, scripts, and CI talk to Appwrite with exactly the access you grant, without a user session.':
    'API キーを使うと、サーバー、スクリプト、CI から、ユーザーセッションなしで、付与した権限の範囲だけで Appwrite にアクセスできます。',
  'Register your app': 'アプリを登録',
  'Add its hostname, bundle ID, or package name so Appwrite accepts requests from it.':
    'ホスト名、バンドル ID、パッケージ名を追加すると、Appwrite がそのアプリからのリクエストを受け付けます。',
  'Install the SDK': 'SDK をインストール',
  'Pick the SDK for your stack and point it at this project with its ID and endpoint.':
    'スタックに合った SDK を選び、プロジェクト ID と Endpoint でこのプロジェクトに接続します。',
  'Make your first request': '最初のリクエストを送信',
  'Ping Appwrite from your app to confirm the connection, then start using Auth, Databases, and more.':
    'アプリから Appwrite に ping を送って接続を確認し、認証やデータベースなどを使い始めましょう。',
  'Connect your first app': '最初のアプリを接続',
  'Register the web, mobile, or desktop apps that talk to this project. Appwrite only accepts client requests from apps you add here.':
    'このプロジェクトと通信する Web、モバイル、デスクトップのアプリを登録します。Appwrite は、ここで追加したアプリからのクライアントリクエストのみを受け付けます。',
  'Connect to Realtime': 'Realtime に接続',
  'Act as a guest or a project user, then press Connect.':
    'ゲストまたはプロジェクトユーザーとして実行し、接続を押します。',
  'Subscribe to a channel': 'チャンネルをサブスクライブ',
  'Pick channels such as rows, files, or account events.':
    '行、ファイル、アカウントイベントなどのチャンネルを選択します。',
  'Watch frames arrive': '受信フレームを確認',
  'Every event and heartbeat is logged here with its payload.':
    'すべてのイベントとハートビートが、ペイロードとともにここに記録されます。',
  'Match requests': 'リクエストを照合',
  'Target traffic by IP, country, path, method, headers, or user agent.':
    'IP、国、パス、メソッド、ヘッダー、ユーザーエージェントでトラフィックを絞り込みます。',
  'Choose an action': 'アクションを選択',
  'Deny, challenge, rate limit, redirect, or bypass whatever the rule matches.':
    'ルールに一致したリクエストを、拒否、チャレンジ、レート制限、リダイレクト、バイパスできます。',
  'Set the priority': '優先度を設定',
  'Lower numbers run first, and the first rule that matches decides what happens to a request.':
    '数値の小さいルールから評価され、最初に一致したルールでリクエストの扱いが決まります。',
  'Protect your project API': 'プロジェクトの API を保護',
  'Firewall rules run on every request before it reaches Appwrite. Block countries, rate limit sign-ins, challenge bots, or allow only trusted IPs.':
    'Firewall のルールは、Appwrite に届く前のすべてのリクエストに適用されます。国のブロック、サインインのレート制限、ボットへのチャレンジ、信頼できる IP のみの許可などが可能です。',
  'Protect this function': 'この Function を保護',
  'Firewall rules run on every request to this function before your code executes, so abusive traffic never costs you an execution.':
    'Firewall のルールは、コードが実行される前にこの Function へのすべてのリクエストに適用されるため、悪意のあるトラフィックで実行回数を消費することはありません。',
  'Protect this site': 'このサイトを保護',
  'Firewall rules run on every request to this site before it is served. Block scrapers, rate limit forms, or put the site behind a maintenance page.':
    'Firewall のルールは、配信前にこのサイトへのすべてのリクエストに適用されます。スクレイパーのブロック、フォームのレート制限、メンテナンスページの表示などが可能です。',
  'Pick the events': 'イベントを選ぶ',
  'Subscribe to the changes you care about, from new users to uploaded files and finished executions.':
    '新規ユーザーからアップロードされたファイル、完了した実行まで、必要な変更を購読できます。',
  'Point it at your endpoint': 'エンドポイントを指定する',
  'Appwrite sends a POST request with the event payload to your URL as soon as the event happens.':
    'イベントが発生するとすぐに、Appwrite がイベントのペイロードを含む POST リクエストを URL に送信します。',
  'Verify the signature': '署名を検証する',
  'Check the X-Appwrite-Webhook-Signature header to confirm every request came from your project.':
    'X-Appwrite-Webhook-Signature ヘッダーを確認して、すべてのリクエストがプロジェクトから送信されたことを確かめます。',
  'React to changes in your project': 'プロジェクトの変更に反応する',
  'Webhooks notify your servers the moment something happens in your project, so you can sync data, send notifications, or kick off workflows.':
    'Webhook はプロジェクトで何かが起きた瞬間にサーバーへ通知するため、データの同期、通知の送信、ワークフローの開始ができます。',
  'Add your domain': 'ドメインを追加する',
  'Use a subdomain you own, like api.example.com, as the endpoint for your project.':
    'api.example.com のような所有するサブドメインを、プロジェクトのエンドポイントとして使用します。',
  'Update your DNS': 'DNS を更新する',
  'Add the CNAME record we show you at your DNS provider, then verify the domain.':
    '表示される CNAME レコードを DNS プロバイダーに追加し、ドメインを検証します。',
  'Get a certificate': '証明書を取得する',
  'Appwrite issues a TLS certificate once the domain verifies, so traffic is served over HTTPS.':
    'ドメインの検証後に Appwrite が TLS 証明書を発行し、トラフィックは HTTPS で配信されます。',
  'Serve your API on your own domain': '独自ドメインで API を提供',
  'Point a domain you own at this project so your apps call your brand instead of a shared endpoint. Cookies stay first party, which keeps sessions working in every browser.':
    '所有するドメインをこのプロジェクトに向けると、アプリは共有エンドポイントではなく自社ブランドのドメインを呼び出します。Cookie はファーストパーティのままなので、どのブラウザでもセッションが機能します。',
  'Connect a source': '移行元を接続する',
  'Choose another Appwrite project, Firebase, Supabase, or NHost and enter its access credentials.':
    '別の Appwrite プロジェクト、Firebase、Supabase、NHost のいずれかを選び、アクセス資格情報を入力します。',
  'Review the report': 'レポートを確認する',
  'See how many users, tables, files, and functions the source has before anything moves.':
    '移行を始める前に、移行元のユーザー、テーブル、ファイル、Functions の数を確認できます。',
  'Pick what to import': 'インポート対象を選ぶ',
  'Select the resources you want and follow the progress here while the migration runs.':
    '必要なリソースを選択し、マイグレーションの実行中はここで進行状況を確認できます。',
  'Bring your data to Appwrite': 'データを Appwrite に移行',
  'Move users, databases, files, and functions from another Appwrite project or a different platform. Your source stays untouched while the import runs.':
    '別の Appwrite プロジェクトや他のプラットフォームから、ユーザー、データベース、ファイル、Functions を移行できます。インポート中も移行元は変更されません。',
  'Create the app': 'アプリを作成する',
  'Pick the framework, from Flutter and React Native to native Android, iOS, or .NET MAUI, and the platforms you ship to.':
    'Flutter や React Native からネイティブの Android、iOS、.NET MAUI までのフレームワークと、配布先のプラットフォームを選びます。',
  'Build every platform': '全プラットフォームをビルドする',
  'Each version gets its own build per platform, with status and duration tracked here.':
    '各バージョンはプラットフォームごとにビルドされ、ステータスと所要時間をここで確認できます。',
  'Submit to the stores': 'ストアに提出する',
  'Send builds to Google Play, App Store Connect, and the Microsoft Store, or turn on auto submit.':
    'ビルドを Google Play、App Store Connect、Microsoft Store に送信するか、自動送信をオンにします。',
  'Ship your apps to every store': 'アプリをすべてのストアに配信',
  'Build Android, iOS, and Windows releases from one place and submit them to Google Play, the App Store, and the Microsoft Store.':
    'Android、iOS、Windows のリリースを 1 か所でビルドし、Google Play、App Store、Microsoft Store に提出できます。',
  'Create a link that lets another organization claim this project. Each link can be claimed once.':
    '別の組織がこのプロジェクトを受け取れるリンクを作成します。各リンクは 1 回だけ使用できます。',
  'Failed to load transfer links': '転送リンクの読み込みに失敗しました',
  'No active transfer links': '有効な転送リンクはありません',
  Recipient: '受取先',
  'Any organization': '任意の組織',
  'Transfer link actions': '転送リンクの操作',
  'transfer links': '件の転送リンク',
  'Create transfer link': '転送リンクを作成',
  'Share this link with the recipient organization. You can copy it again from the list.':
    '受取先の組織にこのリンクを共有してください。一覧からもう一度コピーできます。',
  'Choose how long the link is valid and which organization can claim the project.':
    'リンクの有効期間と、プロジェクトを受け取れる組織を選択します。',
  'Transfer link': '転送リンク',
  'Expires in': '有効期間',
  'Recipient organization ID (optional)': '受取先の組織 ID (任意)',
  'Recommended. Only this organization can claim the project, so the link is useless to anyone else who gets it. Leave empty to let any organization with the link claim it.':
    '推奨。この組織だけがプロジェクトを受け取れるため、リンクが他の人に渡っても使われることはありません。空欄にすると、リンクを持つどの組織でもプロジェクトを受け取れます。',
  'Failed to create transfer link': '転送リンクの作成に失敗しました',
  'Delete transfer link': '転送リンクを削除',
  'The link will stop working and the project can no longer be claimed with it.':
    'リンクは無効になり、このリンクでプロジェクトを受け取ることはできなくなります。',
  'Transfer link has been deleted': '転送リンクを削除しました',
  'Failed to delete transfer link': '転送リンクの削除に失敗しました',
  'Claim project': 'プロジェクトを受け取る',
  'Choose the organization that should receive this project.':
    'このプロジェクトを受け取る組織を選択してください。',
  'Target organization': '受取先の組織',
  'has been claimed': 'を受け取りました',
  'Failed to claim project': 'プロジェクトの受け取りに失敗しました',
  'This transfer link is incomplete. Ask the sender to share it again.':
    'この転送リンクは不完全です。送信者にもう一度共有するよう依頼してください。',
  'You need an organization to claim this project. Create one, then open the link again.':
    'このプロジェクトを受け取るには組織が必要です。組織を作成してから、もう一度リンクを開いてください。',
  'Link expires': 'リンクの有効期限',
  'This transfer link is no longer valid.':
    'この転送リンクは無効になりました。',
  'The project already belongs to this organization. Select a different one.':
    'プロジェクトはすでにこの組織に属しています。別の組織を選択してください。',
  'will move from': 'は次の組織から移動します:',
  'to the organization you choose.': '移動先は選択した組織です。',
  'Only this organization can claim this link.':
    'このリンクを受け取れるのはこの組織だけです。',
  'You can rename it anytime.': '名前はいつでも変更できます。',
  'Already claimed': 'すでに受け取り済みです',
  'was claimed into': 'は次の組織に受け取られました:',
  'Claim links work once.': '転送リンクは 1 回しか使用できません。',
  'Open project': 'プロジェクトを開く',
  'This project was already claimed':
    'このプロジェクトはすでに受け取られています',
  'The link was used': 'このリンクは使用済みです。使用日時:',
  "and won't work again. If you claimed it with another account, sign in with that one.":
    'もう一度使用することはできません。別のアカウントで受け取った場合は、そのアカウントでサインインしてください。',
  'This transfer is reserved for an organization you are not part of:':
    'この転送は、あなたが所属していない組織専用です:',
  "Resolve this organization's billing issues before transferring.":
    '転送する前に、この組織の請求に関する問題を解決してください。',
  'This organization has a failed or unauthorized payment. Resolve its billing issues before transferring this project.':
    'この組織には失敗した支払い、または承認されていない支払いがあります。このプロジェクトを転送する前に、請求に関する問題を解決してください。',
  'Go to billing': '請求へ移動',
  'Checking...': '確認中...',
  'Billing issue': '請求の問題',
  'Project limit reached': 'プロジェクト数の上限に達しています',
  "You don't have permission to add projects to this organization.":
    'この組織にプロジェクトを追加する権限がありません。',
  'This organization has billing issues. Resolve them before it can receive projects.':
    'この組織には請求に関する問題があります。プロジェクトを受け取るには、先に問題を解決してください。',
  "This organization has reached its plan's project limit. Upgrade its plan to claim this project.":
    'この組織はプランのプロジェクト数の上限に達しています。このプロジェクトを受け取るには、プランをアップグレードしてください。',
  "Change which organization owns this project. Its resources and data move with it, and the new organization's plan and members apply from then on.":
    'このプロジェクトを所有する組織を変更します。リソースとデータはプロジェクトと一緒に移動し、以降は新しい組織のプランとメンバーが適用されます。',
  'Move to another organization': '別の組織に移動',
  'Move this project to another organization you are a member of. The move happens right away.':
    'このプロジェクトを、あなたが所属する別の組織に移動します。移動はすぐに反映されます。',
  'Destination organization': '移動先の組織',
  'Move project': 'プロジェクトを移動',
  'Failed to move project': 'プロジェクトの移動に失敗しました',
  'You are not a member of any other organization.':
    'ほかに所属している組織がありません。',
  'Select an organization to move this project to.':
    'プロジェクトの移動先の組織を選択してください。',
  'Hand off with a transfer link': '転送リンクで引き渡す',
  "Share a single-use link with someone in another organization. The project moves when they claim it, and you don't need to be a member of their organization.":
    '別の組織のユーザーに 1 回限りのリンクを共有します。相手が受け取るとプロジェクトが移動します。相手の組織に所属している必要はありません。',
  'Pending transfer links': '保留中の転送リンク',
  'Links that have not been claimed yet. Expired links can no longer be claimed. Delete a link to stop it from working sooner.':
    'まだ受け取られていないリンクです。期限切れのリンクでは受け取れません。期限より前に無効にするには、リンクを削除してください。',
  'The project already belongs to this organization.':
    'プロジェクトはすでにこの組織に属しています。',
  'Only organization owners can transfer this project. Ask an organization owner to transfer it or to update your role.':
    'このプロジェクトを転送できるのは組織のオーナーだけです。組織のオーナーに転送を依頼するか、ロールの変更を依頼してください。',
  'No permission': '権限なし',
  "You don't have permission to transfer projects in this organization.":
    'この組織でプロジェクトを転送する権限がありません。',
  'Transfer links': '転送リンク',
  'Active transfer links for this project stop working after the move.':
    '移動後、このプロジェクトの有効な転送リンクは使用できなくなります。',
  'Choose how long to keep inactive deployments. Active deployments and deployments linked to a custom domain are always retained.':
    '非アクティブなデプロイの保持期間を選択します。アクティブなデプロイとカスタムドメインに紐づくデプロイは常に保持されます。',
  'From November 5, 2026, Appwrite Cloud will delete inactive deployments after 30 days by default. To keep more history, choose a longer retention period and click Update before then.':
    '2026年11月5日から、Appwrite Cloud では非アクティブなデプロイがデフォルトで30日後に削除されます。履歴をより長く残すには、それまでに保持期間を延長して「更新」をクリックしてください。',
  'Retention limits are unavailable. Try reloading this page.':
    '保持期間の上限を取得できません。ページを再読み込みしてください。',
  'Your plan keeps up to 100 inactive deployments for up to 90 days.':
    'ご利用のプランでは、非アクティブなデプロイを最大100件、最長90日間保持できます。',
  'Your plan allows retention for up to 3 years.':
    'ご利用のプランでは最長3年間保持できます。',
  'Your organization has a custom retention policy.':
    '組織にはカスタムの保持ポリシーが適用されています。',
  'Your saved retention exceeds your plan limit. Save a supported period to update it.':
    '保存済みの保持期間がプランの上限を超えています。対応する期間を選択して保存してください。',
  '3 Years': '3 年',

  // Environment copy at creation, its progress card, and backups in environments
  'Start from': '開始方法',
  'Empty environment': '空の環境',
  'Nothing is copied from the project. You handle the scaffolding.':
    'プロジェクトからは何もコピーしません。スキャフォールディングはご自身で行います。',
  'Clone of the project': 'プロジェクトのクローン',
  'Structure and settings are copied, data only where you ask for it. The copy runs after the environment is created and keeps the IDs of what it copies.':
    '構造と設定をコピーし、データは指定した場合のみコピーします。コピーは環境の作成後に実行され、コピーしたものの ID はそのまま保持されます。',
  'What to copy': 'コピーする内容',
  'Pick what to copy, or start from an empty environment.':
    'コピーする内容を選択するか、空の環境から開始してください。',
  'Databases, tables, columns and indexes':
    'データベース、テーブル、カラム、インデックス',
  'Rows and documents': '行とドキュメント',
  'Buckets and their settings': 'バケットとその設定',
  'Teams, auth settings, security policies and OAuth2 providers':
    'チーム、認証設定、セキュリティポリシー、OAuth2 プロバイダー',
  'Users and memberships': 'ユーザーとメンバーシップ',
  'The newest 90 users, with their passwords. An environment holds 100 users at most, so 10 places stay free for test accounts.':
    '最新のユーザー 90 件を、パスワードごとコピーします。環境のユーザー数は最大 100 件のため、テストアカウント用に 10 件分の空きが残ります。',
  'Functions, their variables and their active deployment':
    '関数、その変数、アクティブなデプロイメント',
  'Every deployment': 'すべてのデプロイメント',
  'Sites, their variables and their active deployment':
    'サイト、その変数、アクティブなデプロイメント',
  'Providers and topics': 'プロバイダーとトピック',
  'Platforms, SMTP, enabled services, project variables and email templates':
    'プラットフォーム、SMTP、有効なサービス、プロジェクト変数、メールテンプレート',
  'Copying from the project': 'プロジェクトからコピー中',
  'Copied from the project': 'プロジェクトからコピーしました',
  'Could not copy from the project': 'プロジェクトからコピーできませんでした',
  Dismiss: '閉じる',
  'Backups are not available in environments. Back up the project the environment belongs to.':
    'バックアップは環境では利用できません。環境が属するプロジェクトをバックアップしてください。',
  'Backed up with the project': 'プロジェクトと一緒にバックアップされます',
  'Backup policies and archives are managed on the project this environment belongs to.':
    'バックアップポリシーとアーカイブは、この環境が属するプロジェクトで管理します。',
  'Open the project': 'プロジェクトを開く',
  // Alert rules
  '5 minutes': '5 分',
  '6 hours': '6 時間',
  Cooldown: 'クールダウン',
  'Database storage': 'データベースストレージ',
  'Egress spike': '送信トラフィックの急増',
  'Enter a threshold of 0 or more.': '0 以上のしきい値を入力してください。',
  Firing: '発生中',
  'Greater than': 'より大きい',
  'Greater than or equal': '以上',
  'Inbound bandwidth': '受信帯域幅',
  'Know when something needs attention': '対応が必要なときに把握する',
  'Last value': '最新の値',
  'Less than': 'より小さい',
  'Less than or equal': '以下',
  Metric: 'メトリクス',
  OK: '正常',
  'Outbound bandwidth': '送信帯域幅',
  'Read IOPS': '読み取り IOPS',
  'Select resource': 'リソースを選択',
  'Select the resource to watch.': '監視するリソースを選択してください。',
  'No data': 'データなし',
  'No usage recorded to compare yet':
    '比較できる使用量はまだ記録されていません',
  'This project has no buckets yet.':
    'このプロジェクトにはまだバケットがありません。',
  'This project has no databases of this type yet.':
    'このプロジェクトにはまだこの種類のデータベースがありません。',
  'Execution GB-hours': '実行の GB 時間',
  'Files, databases and deployments grow past 50 GB.':
    'ファイル、データベース、デプロイの合計が 50 GB を超えたとき。',
  'Messages failed': '失敗メッセージ',
  'More than 10 webhook deliveries fail in an hour.':
    '1 時間に Webhook の配信が 10 件を超えて失敗したとき。',
  'SMS messages sent': '送信 SMS メッセージ',
  'This project has no functions yet.':
    'このプロジェクトにはまだ関数がありません。',
  'This project has no sites yet.':
    'このプロジェクトにはまだサイトがありません。',
  'Webhook events failed': '失敗した Webhook イベント',
  'Webhook events sent': '送信した Webhook イベント',
  'Webhook failures': 'Webhook の失敗',
  Window: '期間',
  'Write IOPS': '書き込み IOPS',
  'Get notified when a usage metric crosses a threshold, and again when it recovers.':
    '使用量のメトリクスがしきい値を超えたとき、そして回復したときに通知を受け取ります。',
  'Could not load resources.': 'リソースを読み込めませんでした。',
  Comparator: '比較条件',
  Console: 'コンソール',
  'Could not load usage history.': '使用状況の履歴を読み込めませんでした。',
  'Counted over the window and compared at every check.':
    '期間内の合計をチェックごとに比較します。',
  'Get notified when usage crosses a threshold, and again when it recovers.':
    '使用量がしきい値を超えたときと、回復したときに通知を受け取ります。',
  'Last checked': '最終チェック',
  'Last fired': '最終発生',
  Monitoring: 'モニタリング',
  'More than a million database reads in an hour.':
    '1 時間のデータベース読み取りが 100 万回を超えたとき。',
  'No history is available for this metric yet.':
    'このメトリクスの履歴はまだありません。',
  'Not checked yet': '未チェック',
  Notify: '通知',
  'Outbound bandwidth above 10 GB in an hour.':
    '1 時間の送信帯域幅が 10 GB を超えたとき。',
  'Paused rules are not checked and never notify.':
    '一時停止中のルールはチェックされず、通知も送信されません。',
  'Project owners': 'プロジェクトのオーナー',
  'Read surge': '読み取りの急増',
  'Select a resource to see its history.':
    '履歴を表示するリソースを選択してください。',
  'The latest reading is compared at every check.':
    'チェックごとに最新の値を比較します。',
  'The whole project': 'プロジェクト全体',
  Threshold: 'しきい値',
  When: '条件',
  'Would have fired once in the {range}.': '{range}に 1 回発生していました。',
  'Would have fired {count} times in the {range}.':
    '{range}に {count} 回発生していました。',
  'Would not have fired in the {range}.': '{range}には発生していませんでした。',
  is: 'が',
  'last 12 hours': '過去 12 時間',
  'last 24 hours': '過去 24 時間',
  'last 30 days': '過去 30 日間',
  'last 7 days': '過去 7 日間',
  on: '対象',
  'the whole project': 'プロジェクト全体',
  within: '期間',
  'Waiting for the first check': '最初のチェックを待っています',
  peak: 'ピーク',
  '{count} sent': '{count} 件送信',
  ongoing: '継続中',
  'Would not have fired in the {range}': '{range}には発火しなかったはずです',
  'Would have fired {count}× in the {range}':
    '{range}に {count} 回発火したはずです',
  'History range': '履歴の範囲',
  'Name, cooldown': '名前、クールダウン',
  'Firing since': '発火開始',
  Checked: 'チェック',
  '{ratio} the {threshold} threshold': 'しきい値 {threshold} の {ratio}',
  'Threshold {threshold}': 'しきい値 {threshold}',
  Notifies: '通知先',
  'at most once per {cooldown}': '{cooldown}に最大 1 回',
  'Peak hour': 'ピーク時間',
  'Suggested from your last 7 days of usage': '過去 7 日間の使用量からの提案',
  'Sent when additional usage reaches each threshold. They follow the budget cap and alerts above.':
    '追加使用量が各しきい値に達すると送信されます。上の予算上限とアラートに従います。',
  'Cap reached': '上限に到達',
  '{percent}% of {budget}': '{budget} の {percent}%',
  'Managed by budget': '予算で管理',
  'Last sent': '最終送信',
  Alert: 'アラート',
  'Alert not found': 'アラートが見つかりません',
  'Budget monitors': '予算モニター',
  'Checks run every few minutes, so this monitor is not being evaluated.':
    'チェックは数分ごとに実行されるため、このモニターは評価されていません。',
  'Create monitor': 'モニターを作成',
  'Create monitor above {value}': '{value} を超えたら通知するモニターを作成',
  'Add monitor threshold': 'モニターのしきい値を追加',
  'Alert above {value}': '{value} を超えたら通知',
  'per minute': '（1分あたり）',
  'per 15 minutes': '（15分あたり）',
  'per hour': '（1時間あたり）',
  'per day': '（1日あたり）',
  'New monitor': '新しいモニター',
  'Realtime messages sent': 'Realtime 送信メッセージ',
  'Block this country': 'この国をブロック',
  'Allow only this country': 'この国のみ許可',
  'Block this IP': 'この IP をブロック',
  'Add threshold here': 'ここにしきい値を追加',
  'Custom monitor': 'カスタムモニター',
  'Create a monitor for this site': 'このサイトのモニターを作成',
  'Create a monitor for this function': 'この関数のモニターを作成',
  'Monitor uptime': '稼働状況を監視',
  'Verify the domain to monitor its uptime.':
    '稼働状況を監視するにはドメインを検証してください。',
  'Add a domain to check its uptime.':
    '稼働状況を確認するにはドメインを追加してください。',
  Uptime: '稼働状況',
  'Execution spike': '実行数の急増',
  'Compute usage': 'コンピュート使用量',
  'Executions in an hour pass a limit.': '1時間の実行数が上限を超えたとき。',
  'GB-hours in a day pass a limit.': '1日の GB 時間が上限を超えたとき。',
  'Deployments and builds grow past a size.':
    'デプロイとビルドが一定のサイズを超えたとき。',
  'Checks the site responds every minute.':
    'サイトが応答するかを1分ごとに確認します。',
  'Delete monitor': 'モニターを削除',
  'Every time a monitor fired: when, how far over its threshold, and when it recovered.':
    'モニターが発生したすべての記録: 発生時刻、しきい値をどれだけ超えたか、回復した時刻。',
  'Failed to create monitor': 'モニターを作成できませんでした',
  'Failed to delete monitor': 'モニターを削除できませんでした',
  'Failed to update monitor': 'モニターを更新できませんでした',
  'Filter alerts': 'アラートを絞り込む',
  'Filter monitors': 'モニターを絞り込む',
  'Fired for': '発生期間',
  'Firing for': '発生中の期間',
  'Latest reading': '最新の値',
  'Monitor has been created': 'モニターを作成しました',
  'Monitor has been deleted': 'モニターを削除しました',
  'Monitor has been paused': 'モニターを一時停止しました',
  'Monitor has been resumed': 'モニターを再開しました',
  'Monitor has been updated': 'モニターを更新しました',
  'Monitor not found': 'モニターが見つかりません',
  Monitors: 'モニター',
  'Monitors watch your project usage and your endpoints, and notify you when a metric crosses your threshold or a check fails.':
    'モニターはプロジェクトの使用量とエンドポイントを監視し、メトリクスがしきい値を超えたときやチェックが失敗したときに通知します。',
  'No alerts yet': 'まだアラートはありません',
  Ongoing: '継続中',
  Peak: 'ピーク',
  Resolved: '解決済み',
  "Resolves when the monitor's rules stop holding.":
    'モニターのルールが成立しなくなると解決します。',
  'Search monitors...': 'モニターを検索...',
  'Started firing': '発生開始',
  'Still firing': '発生中',
  'View monitor': 'モニターを表示',
  'View monitors': 'モニターを表示',
  'Waiting for recovery': '回復待ち',
  Watches: '監視対象',
  Acknowledge: '確認済みにする',
  'Acknowledged by {name}': '{name} が確認済み',
  'Acknowledged by a member': 'メンバーが確認済み',
  'Acknowledged with an API key': 'API キーで確認済み',
  'Failed to acknowledge the alert': 'アラートを確認済みにできませんでした',
  'Failed to undo the acknowledgement': '確認済みを取り消せませんでした',
  'Let your team know someone is on it. It keeps firing until its monitor recovers.':
    '誰かが対応中であることをチームに知らせます。モニターが回復するまでアラートは発生し続けます。',
  'Nobody has acknowledged this alert':
    'このアラートはまだ誰も確認していません',
  Acknowledged: '確認済み',
  'Alert acknowledged': 'アラートを確認済みにしました',
  "Your team sees that you're on it. It keeps firing until its monitor recovers.":
    'あなたが対応中であることがチームに表示されます。モニターが回復するまでアラートは発生し続けます。',
  'This alert has already resolved': 'このアラートはすでに解決しています',
  'Only a firing alert can be acknowledged.':
    '確認済みにできるのは発生中のアラートだけです。',
  "Your role can't change alerts. Ask an owner or a developer.":
    'あなたのロールではアラートを変更できません。オーナーまたは開発者に依頼してください。',
  "You don't have permission to manage monitors.":
    'モニターを管理する権限がありません。',
  'between two alerts from this monitor.':
    '(このモニターからの 2 つのアラートの間隔)。',
  'the threshold': 'しきい値',
  '{count} notifications sent, one per cooldown':
    '{count} 件の通知を送信 (クールダウンごとに 1 件)',
  'Its alerts stay in the history.': 'アラートは履歴に残ります。',
  'Send alerts to a webhook': 'アラートを Webhook に送信',
  'Deploy an alert function': 'アラート用の関数をデプロイ',
  Owners: 'オーナー',
  Editors: '編集者',
  Analysts: 'アナリスト',
  'Members with these roles get an email and a console notification when the monitor fires and again when it resolves.':
    'これらのロールのメンバーには、モニターが発火したときと解決したときにメールとコンソール通知が届きます。',
  'Nobody is emailed or notified. The alerts still fire their events for project webhooks and functions.':
    '誰にもメールや通知は届きません。アラートはプロジェクトの Webhook や Functions 向けのイベントを引き続き発生させます。',
  'Project webhooks and functions can also listen to its alert events.':
    'プロジェクトの Webhook や Functions もアラートイベントを受け取れます。',
  'Nobody, only its events': 'なし（イベントのみ）',
  Critical: '重要',
  "Rings on your phone even when it's on silent or in Do Not Disturb.":
    'スマートフォンがサイレントやおやすみモードでも鳴ります。',
  Severity: '重大度',
  Warning: '警告',
  'Worth knowing about. Nothing needs doing yet.':
    '知っておくべき情報です。まだ対応は不要です。',
  'Look into it soon, before it becomes a problem.':
    '問題になる前に、早めに確認してください。',
  'Something is broken and needs fixing.': '何かが壊れていて、修正が必要です。',
  'Critical. Rings on phones even on silent.':
    '重要。サイレントでもスマートフォンが鳴ります。',
  'Rings on phones even on silent': 'サイレントでもスマートフォンが鳴ります',
  'Notifies nobody': '通知先なし',
  'Notifies nobody. Its alerts only fire their events.':
    '通知先はありません。アラートはイベントのみを発生させます。',
  'Each monitor emails and notifies the organization roles it names. Every alert is also a project event your own systems can receive.':
    '各モニターは指定した組織ロールにメールと通知を送ります。各アラートはプロジェクトのイベントでもあり、独自のシステムで受け取れます。',
  'Unsubscribe from alert emails': 'アラートメールの配信停止',
  'This monitor was deleted.': 'このモニターは削除されました。',
  'Stop emails for this monitor': 'このモニターのメールを停止',
  'Emails for this monitor are stopped.':
    'このモニターのメールは停止されています。',
  'Stop all usage alert emails': '使用量アラートのメールをすべて停止',
  'Stop all alert emails of this kind': 'この種類のアラートメールをすべて停止',
  'All usage alert emails are stopped.':
    '使用量アラートのメールはすべて停止されています。',
  'All alert emails of this kind are stopped.':
    'この種類のアラートメールはすべて停止されています。',
  'This link is invalid or has expired': 'このリンクは無効か、期限切れです',
  'Open the Unsubscribe link in a more recent alert email.':
    'より新しいアラートメールの配信停止リンクを開いてください。',
  "You'll still see these alerts in console notifications.":
    'これらのアラートは引き続きコンソール通知に表示されます。',
  'Saving...': '保存中...',
  // Firewall rule schedules
  'Times are in your local time zone:':
    '時刻はローカルのタイムゾーンで表示されます:',
  'Times follow the time zone this schedule was created in:':
    '時刻はこのスケジュールを作成したタイムゾーンに従います:',
  'Your local time zone:': 'ローカルのタイムゾーン:',
  'This rule has a schedule this version of the Console cannot show. It is kept unless you remove it or set a new one.':
    'このルールには、このバージョンのコンソールでは表示できないスケジュールがあります。削除するか新しいスケジュールを設定しない限り、そのまま保持されます。',
  'Remove schedule': 'スケジュールを削除',
  'The schedule will be removed when you save.':
    '保存するとスケジュールが削除されます。',
  'Apply this rule only on certain days or at certain times. When off, the rule is always active.':
    '特定の曜日や時間帯にのみこのルールを適用します。オフの場合、ルールは常に有効です。',
  Repeat: '繰り返し',
  'Selected days every week': '毎週の選択した曜日',
  'Selected days every other week': '隔週の選択した曜日',
  'Weekends (Sat and Sun)': '週末（土・日）',
  'Every few days': '数日ごと',
  'Days of the week': '曜日',
  'Select at least one day.': '曜日を 1 つ以上選択してください。',
  'Repeat every (days)': '繰り返し間隔（日）',
  'Starting on': '開始日',
  'The week of this date is the first active week.':
    'この日付を含む週が最初の有効な週になります。',
  'The first active day. The rule is never active before it.':
    '最初の有効日です。この日より前はルールが有効になりません。',
  'All day': '終日',
  'Start and end times must differ. Turn on All day for the whole day.':
    '開始時刻と終了時刻は異なる値にしてください。1 日中有効にするには「終日」をオンにします。',
  'This window crosses midnight: it starts on each selected day and ends the next morning.':
    'この時間帯は午前 0 時をまたぎます。選択した各曜日に始まり、翌朝に終わります。',

  // Project dashboard: resources, apps and API keys
  'Your resources': 'プロジェクトのリソース',
  'View all databases': 'すべてのデータベースを表示',
  'View all sites': 'すべてのサイトを表示',
  'Files up to': 'ファイル上限',
  'View all functions': 'すべての関数を表示',
  'View all buckets': 'すべてのバケットを表示',
  'View all users': 'すべてのユーザーを表示',
  'View all topics': 'すべてのトピックを表示',
  'View all API keys': 'すべての API キーを表示',
  'Failed to load sites': 'サイトの読み込みに失敗しました',
  'Failed to load functions': '関数の読み込みに失敗しました',
  'Failed to load buckets': 'バケットの読み込みに失敗しました',
  'Failed to load users': 'ユーザーの読み込みに失敗しました',
  'Failed to load topics': 'トピックの読み込みに失敗しました',
  'Store, query, and sync your app data with a managed database.':
    'マネージドデータベースで、アプリのデータを保存、クエリ、同期できます。',
  'Run backend code on HTTP requests, events, or a schedule.':
    'HTTP リクエスト、イベント、スケジュールに応じてバックエンドのコードを実行します。',
  'Keep data apart by environment, customer, or workload.':
    '環境、顧客、ワークロードごとにデータを分けて管理できます。',
  'Deploy another app, a landing page, or your docs.':
    '別のアプリ、ランディングページ、ドキュメントをデプロイできます。',
  'Add a webhook, a scheduled job, or an event handler.':
    'Webhook、スケジュールジョブ、イベントハンドラーを追加できます。',
  'Group files with their own permissions and limits.':
    '権限と制限を個別に設定して、ファイルをまとめられます。',
  'Add a user by hand, or let people sign up from your app.':
    'ユーザーを手動で追加するか、アプリからサインアップしてもらえます。',
  'Group subscribers to message them all at once.':
    'サブスクライバーをまとめて、一度にメッセージを送信できます。',
  'Add each web, mobile, or desktop app that calls this project.':
    'このプロジェクトを呼び出すウェブ、モバイル、デスクトップアプリをそれぞれ追加します。',
  'Give your servers and scripts scoped access to this project.':
    'サーバーやスクリプトに、スコープを限定したこのプロジェクトへのアクセスを付与します。',
  'Use a key per server or environment, with only the scopes it needs.':
    'サーバーや環境ごとにキーを分け、必要なスコープだけを付与しましょう。',
  'Upload and serve files with permissions, encryption, and image previews.':
    '権限、暗号化、画像プレビューを備えたファイルのアップロードと配信ができます。',
  'Sign users in with email, OAuth providers, phone, or passkeys.':
    'メール、OAuth プロバイダー、電話番号、パスキーでユーザーをサインインさせます。',
  'Send email, SMS, and push notifications to your users.':
    'ユーザーにメール、SMS、プッシュ通知を送信します。',
  'Auto-deploy on every push': 'push のたびに自動デプロイ',
  // Identity servers (LDAP)
  'Identity servers': 'ID サーバー',
  'Enable LDAP sign-in': 'LDAP サインインを有効化',
  'When enabled, users can sign in with their directory username and password.':
    '有効にすると、ユーザーはディレクトリのユーザー名とパスワードでサインインできます。',
  'Tried in order until one answers, up to 10. Pasting an LDAP URL also fills in encryption, port and base DN.':
    '応答があるまで順に試します。最大 10 件。LDAP URL を貼り付けると、暗号化、ポート、ベース DN も入力されます。',
  'Leave empty for 636 with LDAPS, or 389 otherwise.':
    '空にすると、LDAPS は 636、それ以外は 389 を使用します。',
  'Use None only on a trusted private network.':
    '「なし」は信頼できるプライベートネットワークでのみ使用してください。',
  "Check the directory's certificate before sending any password.":
    'パスワードを送信する前に、ディレクトリの証明書を検証します。',
  'The CA or self-signed certificate to trust. Leave empty to use the system trust store.':
    '信頼する CA 証明書または自己署名証明書。空にするとシステムの信頼ストアを使用します。',
  'How long to wait for each answer, from 1 to 30.':
    '各応答を待つ時間。1 から 30 まで。',
  'Service account for the search, or empty for anonymous.':
    '検索に使うサービスアカウント。空にすると匿名で検索します。',
  'Never shown again. Re-enter it when the connection changes.':
    '再表示されません。接続を変更する際は再入力してください。',
  'Enter the bind password again to save.':
    '保存するにはバインドパスワードを再入力してください。',
  'Only its members can sign in. Leave empty to allow everyone.':
    'このグループのメンバーだけがサインインできます。空にするとすべてのユーザーを許可します。',
  'An ID that never changes, such as entryUUID.':
    '変更されない ID。entryUUID など。',
  'Attribute holding the display name, usually cn.':
    '表示名を保持する属性。通常は cn。',
  'Attribute holding an E.164 phone number. Optional.':
    'E.164 形式の電話番号を保持する属性。任意。',
  'Using Active Directory?': 'Active Directory を使用していますか?',
  'Search identity servers...': 'ID サーバーを検索...',
  'Identity servers section': 'ID サーバーセクション',
  'Identity servers navigation': 'ID サーバーナビゲーション',
  LDAP: 'LDAP',
  'Let users sign in with the credentials of your LDAP directory, such as Active Directory or OpenLDAP.':
    'Active Directory や OpenLDAP などの LDAP ディレクトリの認証情報でユーザーがサインインできるようにします。',
  Directory: 'ディレクトリ',
  Hosts: 'ホスト',
  'Use {dn} as the base DN?': '{dn} をベース DN として使用しますか?',
  Use: '使用',
  'Verify certificate': '証明書を検証',
  'Timeout (seconds)': 'タイムアウト (秒)',
  'Certificate (PEM)': '証明書 (PEM)',
  'Base DN': 'ベース DN',
  'Subtree the user search starts from, for example ou=people,dc=example,dc=com.':
    'ユーザー検索の起点となるサブツリー。例: ou=people,dc=example,dc=com',
  'Bind DN': 'バインド DN',
  'Bind password': 'バインドパスワード',
  'User filter': 'ユーザーフィルター',
  'Finds the person signing in. {username} is replaced with what they type.':
    'サインインするユーザーを検索します。{username} は入力された内容に置き換えられます。',
  'The user filter must contain {username}.':
    'ユーザーフィルターには {username} を含める必要があります。',
  'Sign-in rules': 'サインインのルール',
  'Attribute mapping': '属性のマッピング',
  'ID attribute': 'ID 属性',
  'Email attribute': 'メール属性',
  'Attribute holding the email address, usually mail.':
    'メールアドレスを保持する属性。通常は mail。',
  'Name attribute': '名前属性',
  'Phone attribute': '電話番号属性',
  'Required group DN': '必須グループ DN',
  'Port must be between 1 and 65535.':
    'ポートは 1 から 65535 の範囲で指定してください。',
  'LDAP settings have been updated.': 'LDAP 設定を更新しました。',
  'LDAP sign-in has been enabled.': 'LDAP サインインを有効にしました。',
  'LDAP sign-in has been disabled.': 'LDAP サインインを無効にしました。',
  'Failed to update LDAP settings': 'LDAP 設定の更新に失敗しました',
  'Test connection': '接続をテスト',
  'Update the configuration with at least one host and a base DN before testing the connection.':
    '接続をテストする前に、少なくとも 1 つのホストとベース DN を設定して更新してください。',
  'Test LDAP connection': 'LDAP 接続のテスト',
  'Checks the configuration saved on this project: it connects to the directory, binds as the service account and reads the base DN.':
    'このプロジェクトに保存された設定を確認します。ディレクトリに接続し、サービスアカウントでバインドして、ベース DN を読み取ります。',
  'Unsaved changes in the form are not included: update first to test them.':
    'フォームの未保存の変更は含まれません。テストするには先に更新してください。',
  'Username (optional)': 'ユーザー名 (任意)',
  'Also looks this user up and checks the required group.':
    'このユーザーを検索し、必須グループも確認します。',
  'Password (optional)': 'パスワード (任意)',
  'Also verifies the password of that user.':
    'そのユーザーのパスワードも検証します。',
  'Run test': 'テストを実行',
  'Testing the connection…': '接続をテストしています…',
  'Connection, service account and base DN look good.':
    '接続、サービスアカウント、ベース DN に問題はありません。',
  'User found, group check passed, password accepted.':
    'ユーザーが見つかり、グループの確認に合格し、パスワードが受け入れられました。',
  'User found, group check passed.':
    'ユーザーが見つかり、グループの確認に合格しました。',
  'Failed to test the LDAP connection': 'LDAP 接続のテストに失敗しました',
  'Add at least one host and a base DN to enable LDAP sign-in.':
    'LDAP サインインを有効にするには、少なくとも 1 つのホストとベース DN を追加してください。',
  'Add at least one host and a base DN under Settings > Identity servers to enable LDAP sign-in.':
    'LDAP サインインを有効にするには、[設定] > [ID サーバー] で少なくとも 1 つのホストとベース DN を追加してください。',
  // Probe monitors
  'Enter a URL starting with http:// or https://.':
    'http:// または https:// で始まる URL を入力してください。',
  'Write each header on its own line as Name: value.':
    'ヘッダーは 1 行に 1 つずつ Name: value の形式で記述してください。',
  'Enter status codes between 100 and 599.':
    '100 から 599 までのステータスコードを入力してください。',
  'Enter the domain to query.': 'クエリするドメインを入力してください。',
  'Enter the host to connect to.': '接続先のホストを入力してください。',
  'Enter a port between 1 and 65535.':
    '1 から 65535 までのポートを入力してください。',
  'The timeout must not be longer than the interval.':
    'タイムアウトはチェック間隔より長くできません。',
  'Monitor type': 'モニターの種類',
  'Expected status codes': '想定するステータスコード',
  'Separate codes with commas.': 'コードはカンマで区切ります。',
  'Any 2xx status': '任意の 2xx ステータス',
  'Certificate expiry warning': '証明書の有効期限の警告',
  'Days before an HTTPS certificate expires to fire. 0 never warns early.':
    'HTTPS 証明書の有効期限の何日前に発生させるか。0 の場合は事前に警告しません。',
  'One per line, as Name: value.':
    '1 行に 1 つ、Name: value の形式で記述します。',
  'Record type': 'レコードタイプ',
  'Expected answer': '想定する応答',
  'Leave empty to accept any answer.': '空欄の場合はどの応答も受け入れます。',
  Resolver: 'リゾルバー',
  "Leave empty to use the server's resolver.":
    '空欄の場合はサーバーのリゾルバーを使用します。',
  Checks: 'チェック',
  'The monitor fires when a check fails, and resolves when one passes again.':
    'チェックが失敗するとモニターが発生し、再び成功すると解決します。',
  'Check every': 'チェック間隔',
  'Check interval': 'チェック間隔',
  'and fail after': 'タイムアウト',
  'Check timeout': 'チェックのタイムアウト',
  'Last check': '最新のチェック',
  'Code {code}': 'コード {code}',
  'Every {interval}, failing after {timeout}':
    '{interval}ごと、{timeout}でタイムアウト',
  Expects: '想定',
  Certificate: '証明書',
  'No certificate seen yet': 'まだ証明書は確認されていません',
  'fires {days} days before it expires': '有効期限の {days} 日前に発生',
  'Any answer': '任意の応答',
  "The server's resolver": 'サーバーのリゾルバー',
  'Checks run on the monitor interval, so this monitor is not being checked.':
    'チェックはモニターの間隔で実行されるため、このモニターはチェックされていません。',
  '{type} check': '{type} チェック',
  'Check that your endpoints respond': 'エンドポイントが応答しているか確認する',
  '{type} monitor': '{type} モニター',
  'Latest latency': '最新のレイテンシ',
  'Peak latency': '最大レイテンシ',
  Result: '結果',
  'Resolves when a check passes again.': 'チェックが再び成功すると解決します。',
  'A monitor raises an alert when its rules hold or its check fails, and resolves it when they recover.':
    'モニターはルールが成立するかチェックが失敗するとアラートを発生させ、回復すると解決します。',
  'peak latency': '最大レイテンシ',
  'Get notified when a URL stops answering with the status you expect, or its certificate is about to expire.':
    'URL が想定したステータスで応答しなくなったとき、または証明書の有効期限が近づいたときに通知を受け取ります。',
  'Get notified when a domain stops resolving, or stops answering with the value you expect.':
    'ドメインが名前解決できなくなったとき、または想定した値で応答しなくなったときに通知を受け取ります。',
  'Get notified when a host stops accepting connections on a port.':
    'ホストがポートへの接続を受け付けなくなったときに通知を受け取ります。',
  'Get notified when a mail server stops accepting sessions or its TLS handshake fails.':
    'メールサーバーがセッションを受け付けなくなったとき、または TLS ハンドシェイクが失敗したときに通知を受け取ります。',
  Responding: '応答あり',
  'Name did not resolve': '名前解決に失敗',
  'Connection refused': '接続が拒否されました',
  'Connection timed out': '接続がタイムアウトしました',
  'TLS handshake failed': 'TLS ハンドシェイクに失敗',
  'TLS certificate expiring': 'TLS 証明書の有効期限切れ間近',
  'Unexpected status code': '想定外のステータスコード',
  'Unexpected answer': '想定外の応答',
  'Server refused the session': 'サーバーがセッションを拒否しました',
  'Target is in a denied network': '対象が拒否されたネットワーク内にあります',
  'Timed out': 'タイムアウトしました',
  'A rule matched': 'ルールに一致しました',
  'Returned {code}': '{code} が返されました',
  'Returned {code}, expected {expected}':
    '{code} が返されました (想定: {expected})',
  'Unexpected status code, expected {expected}':
    '想定外のステータスコード (想定: {expected})',
  'Unexpected answer, expected {expected}': '想定外の応答 (想定: {expected})',
  'Look for this request in your logs at the time of the check.':
    'チェック時刻のログで、このリクエストを確認してください。',
  'The request was refused. Check whether a firewall, rate limit or login blocks requests with the user agent Appwrite-Monitors/1.0.':
    'リクエストが拒否されました。ファイアウォール、レート制限、ログインが、ユーザーエージェント Appwrite-Monitors/1.0 のリクエストをブロックしていないか確認してください。',
  'The server reported an error. Look for this request in your logs at the time of the check.':
    'サーバーがエラーを返しました。チェック時刻のログで、このリクエストを確認してください。',
  'Check that the URL and method are still right and that the page still exists.':
    'URL とメソッドが正しいか、ページがまだ存在するか確認してください。',
  'If this status is fine, add it to the statuses the monitor expects.':
    'このステータスで問題なければ、モニターが想定するステータスに追加してください。',
  "Check that the domain's DNS record exists and its nameservers answer.":
    'ドメインの DNS レコードが存在し、ネームサーバーが応答しているか確認してください。',
  'Compare the DNS record with the answer the monitor expects. A recent change can take time to spread.':
    'DNS レコードと、モニターが想定する応答を比べてください。最近の変更は反映に時間がかかることがあります。',
  'Check that the server is running and that its firewall allows connections on this port.':
    'サーバーが稼働しており、ファイアウォールがこのポートへの接続を許可しているか確認してください。',
  'Check that the certificate is valid and covers this hostname.':
    '証明書が有効で、このホスト名を対象としているか確認してください。',
  'Renew the certificate, or check why its automatic renewal has not run.':
    '証明書を更新するか、自動更新が実行されていない理由を確認してください。',
  "Look for this session in the mail server's logs at the time of the check.":
    'チェック時刻のメールサーバーのログで、このセッションを確認してください。',
  'Monitors cannot reach private or reserved addresses. Use a public address.':
    'モニターはプライベートアドレスや予約済みアドレスに接続できません。パブリックアドレスを使用してください。',
  "The target did not finish answering within the monitor's timeout. Look for slow requests at the time of the check.":
    '対象がモニターのタイムアウト内に応答を完了しませんでした。チェック時刻の遅いリクエストを確認してください。',
  "Compare the check with the rules in the monitor's settings.":
    'チェック結果と、モニターの設定にあるルールを比べてください。',
  '30 seconds': '30 秒',
  '1 minute': '1 分',
  '5 seconds': '5 秒',
  '10 seconds': '10 秒',
  'From the port': 'ポートから判断',
  'Upgrade with STARTTLS': 'STARTTLS でアップグレード',
  'Implicit TLS': '暗黙的 TLS',
  'Days older than 180 days show daily totals':
    '180 日より前の日は日次の集計で表示されます',
  'Imported data is only available by day':
    'インポートしたデータは日単位でのみ表示できます',
  "Imported data isn't included with these filters":
    'これらのフィルターではインポートしたデータは含まれません',
  'This view covers the last 180 days only':
    'この表示は直近 180 日間のみが対象です',
  'Hourly charts and some filters need event detail, which is kept for 180 days.':
    '時間単位のグラフと一部のフィルターにはイベントの詳細が必要で、詳細は 180 日間保持されます。',
  'Add note': 'メモを追加',
  'Edit note': 'メモを編集',
  'Delete note': 'メモを削除',
  'Show notes': 'メモを表示',
  'Note added': 'メモを追加しました',
  'Note updated': 'メモを更新しました',
  'Note deleted': 'メモを削除しました',
  'Note text': 'メモの内容',
  'Notes mark releases, campaigns or incidents on the chart for everyone in the project.':
    'メモはリリース、キャンペーン、障害などをグラフ上に記録し、プロジェクトの全員に表示されます。',
  'Launched the new pricing page': '新しい料金ページを公開',
  'The note is removed from the chart for everyone.':
    'このメモは全員のグラフから削除されます。',
  'Former member': '元メンバー',
  Notes: 'メモ',
  Escalations: 'エスカレーション',
  Escalation: 'エスカレーション',
  Escalating: 'エスカレーション中',
  'Alert when the value is': '値が次の条件のときにアラート',
  'Counted over': '集計期間',
  'Undo acknowledgement': '確認を取り消す',
  'Someone needs to act now, even at night.':
    '夜間でも、今すぐ誰かが対応する必要があります。',
  'The push plays a siren through silent mode and Do Not Disturb.':
    'プッシュ通知はサイレントモードやおやすみモードでもサイレンを鳴らします。',
  'Every level is emailed, shown in the console and pushed to phones, with the level in the title. Webhooks and functions receive it with the alert events. A critical push rings only on phones that allowed critical alerts.':
    'すべてのレベルはメールで送信され、コンソールに表示され、タイトルにレベルを含めてスマートフォンにプッシュ通知されます。Webhook と関数はアラートイベントとともにレベルを受け取ります。重大なプッシュ通知は、重大な通知を許可したスマートフォンでのみ鳴ります。',
  'Notify roles once': 'ロールに 1 回通知',
  'Select an escalation.': 'エスカレーションを選択してください。',
  'Each step of the escalation is notified in turn until someone acknowledges the alert.':
    '誰かがアラートを確認するまで、エスカレーションの各ステップに順番に通知します。',
  'Create an escalation': 'エスカレーションを作成',
  'Manage escalations': 'エスカレーションを管理',
  'Could not load escalations.': 'エスカレーションを読み込めませんでした。',
  'Your organization has no escalations yet.':
    'この組織にはまだエスカレーションがありません。',
  'Select an escalation': 'エスカレーションを選択',
  'repeats {count}×': '{count} 回繰り返し',
  'Acknowledging stops the escalation. It keeps firing until its monitor recovers.':
    '確認するとエスカレーションが止まります。アラートはモニターが回復するまで発生し続けます。',
  'No step notified yet': 'まだ通知されたステップはありません',
  'Step {step} of {total}': 'ステップ {step}/{total}',
  Notified: '通知済み',
  'Step {step}': 'ステップ {step}',
  'round {round}': '{round} 巡目',
  'Stopped, acknowledged': '停止済み（確認済み）',
  'Stopped, resolved': '停止済み（解決済み）',
  'All steps notified': 'すべてのステップに通知済み',
  'Escalation has been deleted': 'エスカレーションを削除しました',
  'Monitors use this escalation. Move them to another escalation or to roles first.':
    'モニターがこのエスカレーションを使用しています。先に別のエスカレーションまたはロールに切り替えてください。',
  'Failed to delete escalation': 'エスカレーションを削除できませんでした',
  'Notify your team step by step until someone acknowledges the alert. Pick an escalation on any monitor.':
    '誰かがアラートを確認するまで、チームに段階的に通知します。エスカレーションは任意のモニターで選択できます。',
  'No escalations yet.': 'エスカレーションはまだありません。',
  'Delete escalation': 'エスカレーションを削除',
  'Add members': 'メンバーを追加',
  'Enter a name.': '名前を入力してください。',
  'Each step needs a role or a member.':
    '各ステップにはロールまたはメンバーが必要です。',
  'Escalation has been updated': 'エスカレーションを更新しました',
  'Escalation has been created': 'エスカレーションを作成しました',
  'Failed to update escalation': 'エスカレーションを更新できませんでした',
  'Failed to create escalation': 'エスカレーションを作成できませんでした',
  'Edit escalation': 'エスカレーションを編集',
  'Create escalation': 'エスカレーションを作成',
  'Steps are notified in turn until someone acknowledges the alert.':
    '誰かがアラートを確認するまで、ステップに順番に通知します。',
  'On-call': 'オンコール',
  'Remove step {step}': 'ステップ {step} を削除',
  'Seconds to wait': '待機する秒数',
  'seconds after the alert fires': '秒後（アラート発生から）',
  'seconds after the previous step': '秒後（前のステップから）',
  'Add step': 'ステップを追加',
  Once: '1 回',
  '{count} times': '{count} 回',
  "Starts again from the first step, a monitor's cooldown after the last one.":
    '最後のステップからモニターのクールダウン後に、最初のステップから再開します。',
  now: '今すぐ',
  'after {delay}': '{delay} 後',
  'analytics properties': 'アナリティクスプロパティ',
  'analytics property': 'アナリティクスプロパティ',
  'per project.': '(プロジェクトごと)。',
  'to create another.': 'して、さらに作成してください。',
  'to enable analytics on this site.':
    'して、このサイトでアナリティクスを有効にしてください。',
  'Your plan checks at most every {interval}.':
    'ご利用のプランでは、チェック間隔は最短で{interval}です。',
  'Synthetic checks: {used} of {limit} allowed on your plan.':
    'Synthetic チェック: プランの上限 {limit} 件中 {used} 件を使用中です。',
  'Synthetic checks: {used} of {included} included.':
    'Synthetic チェック: プランに含まれる {included} 件中 {used} 件を使用中です。',
  'Each extra check costs {price} per month.':
    '追加のチェックは 1 件あたり月額 {price} です。',
  'Upgrade your plan to add more synthetic checks.':
    'Synthetic チェックを追加するには、プランをアップグレードしてください。',
  'HTTP, DNS, TCP and SMTP monitors are available on paid plans.':
    'HTTP、DNS、TCP、SMTP のモニターは有料プランで利用できます。',
  'Escalations: {used} of {limit} allowed on your plan.':
    'エスカレーション: プランの上限 {limit} 件中 {used} 件を使用中です。',
  'On-call responders: {used} of {included} included.':
    'オンコール対応者: プランに含まれる {included} 人中 {used} 人です。',
  'Each extra responder costs {price} per month.':
    '追加の対応者は 1 人あたり月額 {price} です。',
  'Upgrade your plan to create more escalations.':
    'エスカレーションをさらに作成するには、プランをアップグレードしてください。',
  'Your plan allows up to {count} steps per escalation.':
    'ご利用のプランでは、1 つのエスカレーションに設定できるステップは {count} 個までです。',
  'Upgrade your plan to repeat escalations.':
    'エスカレーションを繰り返すには、プランをアップグレードしてください。',
  'Usage monitors: {used} of {limit} allowed on your plan.':
    '使用量モニター: プランの上限 {limit} 件中 {used} 件を使用中です。',
  'Upgrade your plan to add more usage monitors.':
    '使用量モニターを追加するには、プランをアップグレードしてください。',
  // Analytics for signed-in users
  'Signed-in users, ranked by visits': 'サインイン済みユーザー (訪問数順)',
  'View user': 'ユーザーを表示',
  'Could not load analytics': 'アナリティクスを読み込めませんでした',
  'No analytics yet': 'アナリティクスはまだありません',
  "Add an analytics property and turn on User identification to see each signed-in user's pages and events here.":
    'アナリティクスプロパティを追加してユーザー識別を有効にすると、サインイン済みユーザーごとのページとイベントがここに表示されます。',
  'Add analytics': 'アナリティクスを追加',
  'Link {name} to their analytics': '{name} をアナリティクスにリンク',
  "Turn on User identification in a property's settings to record the signed-in user on every event, so their pages, events and sessions show here.":
    'プロパティの設定でユーザー識別を有効にすると、すべてのイベントにサインイン中のユーザーが記録され、そのページ、イベント、セッションがここに表示されます。',
  'Open property settings': 'プロパティ設定を開く',
  'Last active': '最終アクティブ',
  Calls: '呼び出し',
  'Active days': 'アクティブ日数',
  'No events from this user in the last 30 days':
    '過去 30 日間、このユーザーのイベントはありません',
  '30 days ago': '30 日前',
  'No custom events': 'カスタムイベントはありません',
  'No model calls': 'モデル呼び出しはありません',
  'No screens viewed': '表示された画面はありません',
  'No pages viewed': '表示されたページはありません',
  'View in analytics': 'アナリティクスで表示',
  'New installs and updates of your app':
    'アプリの新規インストールとアップデート',
  'Add the latest tracking SDK to your app to count installs and updates.':
    '最新のトラッキング SDK をアプリに追加すると、インストールとアップデートを計測できます。',
  'Pushes received on devices, and how many were opened':
    'デバイスで受信したプッシュ通知と開封数',
  'No push notifications tracked yet': 'プッシュ通知はまだ計測されていません',
  'Pushes sent with Messaging show their reach and opens here once the tracking SDK is in your app.':
    'トラッキング SDK をアプリに追加すると、Messaging で送信したプッシュ通知の到達数と開封数がここに表示されます。',
  'Open Messaging': 'Messaging を開く',
  Received: '受信',
  Opened: '開封',
  'Open rate': '開封率',
  Rate: '率',
  'No pushes with a message ID in this range':
    'この期間にメッセージ ID 付きのプッシュはありません',
  '{count} delivered': '{count} 件配信',
  Newest: '新しい順',
  'Most opened': '開封数順',
  'Sort messages': 'メッセージの並べ替え',
  'Filter messages...': 'メッセージを絞り込み...',
  'No messages match this filter':
    'このフィルターに一致するメッセージはありません',
  '1 message': '1 件のメッセージ',
  '{count} messages': '{count} 件のメッセージ',
  'Messages with pushes in this range': 'この期間にプッシュがあったメッセージ',
  'View message': 'メッセージを表示',
  Views: '表示',
  'Last seen': '最終確認',
  'Not in this period': 'この期間はなし',
  'of {count}': '/ {count}',
  'Events per day, last 30 days': '1 日あたりのイベント (過去 30 日間)',
  Properties: 'プロパティ',
  'Where this user was active, last 30 days':
    'このユーザーがアクティブだった場所 (過去 30 日間)',
  'No activity': 'アクティビティなし',
  'No locations': '場所はありません',
  'No sources': 'ソースはありません',
  'No browsers': 'ブラウザはありません',
  'No operating systems': 'OS はありません',
  'No devices': 'デバイスはありません',
  'No OS versions': 'OS バージョンはありません',
  views: '表示',
  'signed in': '人がサインイン中',
  'Signed in now': '現在サインイン中',
  'and {count} more': 'ほか {count} 人',
  // Runtime logs
  '1 line': '1 行',
  '1 line loaded': '1 行を読み込み済み',
  'All levels': 'すべてのレベル',
  'All resources': 'すべてのリソース',
  'All sites': 'すべてのサイト',
  'All streams': 'すべてのストリーム',
  'Copy line': '行をコピー',
  'Could not copy to the clipboard': 'クリップボードにコピーできませんでした',
  'Could not load logs': 'ログを読み込めませんでした',
  Debug: 'デバッグ',
  'Details for log line': 'ログ行の詳細',
  'Drag across the bars to zoom in':
    'バーをドラッグすると、その範囲を拡大できます',
  'Every line in this time range is loaded':
    'この時間範囲の行はすべて読み込み済みです',
  Fields: 'フィールド',
  'ID copied': 'ID をコピーしました',
  'JSON copied': 'JSON をコピーしました',
  'Last 15 minutes': '過去 15 分',
  'Line copied': '行をコピーしました',
  'Live tail paused on an error and will retry:':
    'ライブ表示はエラーで一時停止しました。自動で再試行します:',
  'Load older': '古い行を読み込む',
  'Log ID': 'ログ ID',
  'Log line': 'ログ行',
  'Log volume': 'ログ量',
  'Message copied': 'メッセージをコピーしました',
  'Newer line': '新しい行',
  'No lines in this time range': 'この時間範囲に行はありません',
  'No matching lines': '一致する行はありません',
  'No resources found': 'リソースが見つかりません',
  'Older line': '古い行',
  'Only the lines loaded so far are searched and filtered. Load older lines or widen the time range to search further back.':
    '検索と絞り込みの対象は、読み込み済みの行だけです。さらに過去を検索するには、古い行を読み込むか、時間範囲を広げてください。',
  'Only this resource': 'このリソースのみ',
  'Open function': '関数を開く',
  'Open site': 'サイトを開く',
  'Reset zoom': 'ズームをリセット',
  'Search logs': 'ログを検索',
  'Search resources': 'リソースを検索',
  'The line names no level, so stderr counts as an error.':
    'この行にはレベルがないため、stderr はエラーとして扱われます。',
  'The line names no level, so stdout counts as info.':
    'この行にはレベルがないため、stdout は情報として扱われます。',
  'Wrap lines': '行を折り返す',
  'is any of': 'が次のいずれか',
  '{count} lines': '{count} 行',
  '{count} lines loaded': '{count} 行を読み込み済み',
  '{count} on stderr': 'stderr に {count} 行',
  '{shown} of {loaded} loaded lines': '読み込み済み {loaded} 行中 {shown} 行',
  'Older than your plan keeps logs': 'プランのログ保持期間より前の範囲です',
  'Your plan keeps logs for a limited time. Pick a more recent range, or upgrade your plan for longer retention.':
    'ご利用のプランでは、ログを一定期間だけ保持します。より新しい範囲を選択するか、プランをアップグレードして保持期間を延ばしてください。',
  'Show the last 24 hours': '過去 24 時間を表示',
  "Your project's runtime logs": 'プロジェクトのランタイムログ',
  'Lines your functions, sites and dedicated databases write show up here within seconds, ready to search, filter and inspect. Nothing has been written in the last 24 hours.':
    '関数、サイト、専用データベースが出力した行は数秒でここに表示され、検索、絞り込み、詳細の確認ができます。過去 24 時間には何も出力されていません。',
  'Nothing was written in this range. Pick a longer one to look further back.':
    'この範囲には何も出力されていません。さらにさかのぼるには、より長い範囲を選択してください。',
  "Logs may not be collected in this project's region yet.":
    'このプロジェクトのリージョンでは、まだログが収集されていない可能性があります。',
  'Every line, as it is written': '出力されたすべての行をすぐに',
  'What your functions, sites and dedicated databases write to stdout and stderr lands here, newest first. Turn on Live to follow along.':
    '関数、サイト、専用データベースが stdout と stderr に出力した内容が、新しい順にここに届きます。ライブをオンにすると、リアルタイムで追えます。',
  'Narrow it down': '絞り込む',
  'Filter by resource, level, stream and time, or search the lines you have loaded.':
    'リソース、レベル、ストリーム、時間で絞り込むか、読み込み済みの行を検索できます。',
  'Inspect any line': '行の詳細を確認',
  'Open a line to read its fields, where it ran, and the line exactly as it was written.':
    '行を開くと、フィールド、実行場所、出力されたままの行を確認できます。',
  'No logs in this time range': 'この時間範囲にログはありません',
  'Lines your functions, sites and databases write to stdout and stderr show up here.':
    '関数、サイト、データベースが stdout と stderr に出力した行がここに表示されます。',
  'Lines your function writes to stdout and stderr show up here.':
    '関数が stdout と stderr に出力した行がここに表示されます。',
  'Lines your site writes to stdout and stderr show up here.':
    'サイトが stdout と stderr に出力した行がここに表示されます。',
  'Lines your database writes show up here.':
    'データベースが出力した行がここに表示されます。',
  'App version': 'アプリのバージョン',
  'All versions': 'すべてのバージョン',
  Releases: 'リリース',
  'Share of active users': 'アクティブユーザーに占める割合',
  'First seen': '初回確認',
  'Sessions per user': 'ユーザーあたりのセッション数',
  'Events per session': 'セッションあたりのイベント数',
  'No events with an appVersion prop in this range':
    'この期間に appVersion プロパティを持つイベントはありません',
  'Order unknown: some versions have no first-seen date':
    '順序不明: 初回確認日のないバージョンがあります',
  'Newest first. Red cells are worse than the release before.':
    '新しい順です。赤いセルは直前のリリースより悪化しています。',
  'Version adoption': 'バージョンの普及',
  'share of daily active users': '1 日ごとのアクティブユーザーに占める割合',
  'share of daily active users since {date}':
    '{date} 以降の 1 日ごとのアクティブユーザーに占める割合',
  'share of hourly active users': '1 時間ごとのアクティブユーザーに占める割合',
  'Older versions': '以前のバージョン',
  'No active users': 'アクティブユーザーはいません',
  Stage: 'ステージ',
  Adopted: '普及済み',
  'Rolling out': '展開中',
  Superseded: '置き換え済み',
  'Low adoption': '普及率が低い',
  'Show only this version': 'このバージョンのみ表示',
  '{shown} of {total} releases': '{total} 件中 {shown} 件のリリース',
  'Show this version in Overview': 'このバージョンを概要で表示',
  '{version} reached {share} of active users in {duration}.':
    '{version} は {duration} でアクティブユーザーの {share} に到達しました。',
  '{version} is on {share} of active users.':
    '{version} はアクティブユーザーの {share} が使用しています。',
  '{metric} went from {before} to {after} compared with {version}.':
    '{metric} は {version} と比べて {before} から {after} に変化しました。',
  '{count} hours': '{count} 時間',
  '{count} days': '{count} 日',
  '{count} releases': '{count} 件のリリース',
  'Release {version}': 'リリース {version}',
  'Show releases': 'リリースを表示',
  'Hide releases': 'リリースを非表示',
  // Project activation bar (project header)
  'Project activation': 'プロジェクトの有効化',
  'Project created': 'プロジェクト作成:',
  'Hide for 24 hours': '24時間非表示',
  'First request received.': '最初のリクエストを受信しました。',
  'Prompt copied. Paste it into your coding agent.':
    'プロンプトをコピーしました。コーディングエージェントに貼り付けてください。',
  'Your app reached Appwrite through the SDK.':
    'アプリが SDK 経由で Appwrite に接続しました。',
  'Your coding agent reached Appwrite through MCP.':
    'コーディングエージェントが MCP 経由で Appwrite に接続しました。',
  '{amount} in credits pending.': '{amount} のクレジットが保留中です。',
  '{amount} in credits added to your organization.':
    '{amount} のクレジットが組織に追加されました。',
  'Your project is live.': 'プロジェクトが稼働しています。',
  'Waiting for your first request.': '最初のリクエストを待っています。',
  'Connect with an SDK': 'SDK で接続',
  'Connect with MCP': 'MCP で接続',
  'Copy MCP prompt': 'MCP 用プロンプトをコピー',
  'Your agent is connected to Appwrite MCP. Paste this prompt into it to build your first app.':
    'エージェントは Appwrite MCP に接続済みです。このプロンプトを貼り付けて、最初のアプリを作成しましょう。',
  // Monitors: Uptime
  'How reliable your endpoints were: uptime against your target, the downtime it still allows, and how fast incidents were resolved.':
    'エンドポイントの信頼性: 目標に対する稼働率、残りの許容ダウンタイム、インシデントが解決されるまでの速さ。',
  'See how reliable your endpoints are':
    'エンドポイントの信頼性を確認しましょう',
  'Add an HTTP, DNS, TCP or SMTP check. Its uptime, incidents and error budget show up here as soon as it runs.':
    'HTTP、DNS、TCP、SMTP のチェックを追加してください。実行が始まると、稼働率、インシデント、エラーバジェットがここに表示されます。',
  'Create endpoint check': 'エンドポイントチェックを作成',
  "Couldn't load uptime": '稼働状況を読み込めませんでした',
  "We couldn't fetch the alert history. Check your connection and try again.":
    'アラート履歴を取得できませんでした。接続を確認して、もう一度お試しください。',
  'All endpoints are up': 'すべてのエンドポイントが稼働中です',
  '{name} is down': '{name} がダウンしています',
  '{count} of {total} endpoints are down':
    '{total} 件中 {count} 件のエンドポイントがダウンしています',
  'Waiting for the first checks': '最初のチェックを待っています',
  'All endpoint checks are paused':
    'すべてのエンドポイントチェックが一時停止中です',
  '1 endpoint': '1 件のエンドポイント',
  '{count} endpoints': '{count} 件のエンドポイント',
  '{count} paused': '{count} 件一時停止中',
  'Uptime target': '稼働率の目標',
  'Meets {target} target': '目標 {target} を達成',
  'Below {target} target': '目標 {target} を下回っています',
  'Error budget': 'エラーバジェット',
  '{target} target': '目標 {target}',
  '{duration} left': '残り {duration}',
  '{duration} over': '{duration} 超過',
  '{used} of {allowed} allowed downtime used':
    '許容ダウンタイム {allowed} のうち {used} を使用',
  'No checks ran in this period': 'この期間にチェックは実行されていません',
  Incidents: 'インシデント',
  Downtime: 'ダウンタイム',
  'Mean time to recover': '平均復旧時間',
  'Longest incident': '最長のインシデント',
  'Last incident': '直近のインシデント',
  'Uptime of each endpoint check over the selected period. Select one to see its alerts.':
    '選択した期間における各エンドポイントチェックの稼働率です。選択するとアラートを表示します。',
  'Certificate expires in {count} days': '証明書の有効期限まであと {count} 日',
  'An endpoint counts as down from the check that fired its alert until the check that resolved it. Time before a check was created is not counted, and paused checks are left out of the totals.':
    'エンドポイントは、アラートを発生させたチェックから、それを解決したチェックまでの間ダウンとみなされます。チェック作成前の時間は含まれず、一時停止中のチェックは合計から除外されます。',
  Up: '稼働中',
  Degraded: '低下',
  Outage: '障害',
  'Down for': 'ダウン時間',
  'Endpoints affected': '影響を受けたエンドポイント',
  'The operation already finished.': 'この操作はすでに完了しています。',
  'Scan the collection and its indexes for corruption and inconsistencies. The standard check runs in the background without blocking reads and writes. The full check is slower and locks the collection while it runs.':
    'コレクションとそのインデックスをスキャンし、破損や不整合がないかを検査します。標準の検査はバックグラウンドで実行され、読み取りと書き込みを妨げません。完全検査は時間がかかり、実行中はコレクションをロックします。',
}
