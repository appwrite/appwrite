/**
 * Japanese translations for the Auth and Storage console areas.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaAuthStorageDictionary: Record<string, string> = {
  'Enter the Web application client ID from Google Cloud. Your app sends the same ID to Google as the server client ID. Android client IDs do not go here.':
    'Google Cloud の Web application タイプのクライアント ID を入力します。アプリは同じ ID を server client ID として Google に送信します。Android のクライアント ID はここに入力しません。',
  "Enter your app's bundle ID, such as com.example.app.":
    'アプリの bundle ID を入力します（例: com.example.app）。',
  'Learn more about native sign-in': 'ネイティブサインインの詳細',
  'Web client IDs': 'Web クライアント ID',
  'Add a web client ID and press Enter':
    'Web クライアント ID を追加して Enter を押します',
  'Bundle IDs': 'Bundle ID',
  'Add a bundle ID and press Enter': 'bundle ID を追加して Enter を押します',
  'Add native OAuth to your app': 'アプリに Native OAuth を追加',
  'Configure OAuth': 'OAuth を設定',
  'Read announcement': '告知を読む',
  'Ship native sign-in dialogs for Apple, Google, and more. Your users never leave the app, and you never ship client secrets.':
    'Apple、Google などのネイティブサインインダイアログをそのまま組み込めます。ユーザーはアプリから離れず、クライアントシークレットも配布しません。',
  'Native sign-in': 'ネイティブサインイン',
  'Sessions can be created from ID tokens obtained on device':
    'デバイス上で取得した ID トークンからセッションを作成できます',
  'Native sign-in is turned off for this project':
    'このプロジェクトではネイティブサインインは無効です',
  'Verifies ID tokens from Credential Manager on Android, without a client secret.':
    'Android の Credential Manager から取得した ID トークンを、クライアントシークレットなしで検証します。',
  'Verifies ID tokens from Sign in with Apple on iOS, without a client secret.':
    'iOS の Sign in with Apple から取得した ID トークンを、クライアントシークレットなしで検証します。',
  'Verifies ID tokens from the native SDK, without a client secret.':
    'ネイティブ SDK から取得した ID トークンを、クライアントシークレットなしで検証します。',
  'Add a client ID and press Enter':
    'クライアント ID を入力して Enter を押してください',
  'Add at least one native client ID, or set the client ID, so tokens can be matched to your app.':
    'トークンをアプリに照合できるよう、ネイティブクライアント ID を 1 つ以上追加するか、クライアント ID を設定してください。',
  native: 'ネイティブ',
  Claims: 'クレーム',
  'ID token': 'ID トークン',
  'Provider ID token': 'プロバイダーの ID トークン',
  Issuer: '発行者',
  Issued: '発行日時',
  'Raw token': '生のトークン',
  'The signed token the app obtained on device and sent to Appwrite to create this identity. Appwrite verified it at sign-in; it is decoded here for reference only.':
    'アプリがデバイス上で取得し、この ID を作成するために Appwrite に送信した署名済みトークンです。Appwrite はサインイン時に検証済みで、ここでは参照用にデコードして表示しています。',
  'This token could not be decoded, so only the raw value is shown.':
    'このトークンはデコードできなかったため、生の値のみを表示しています。',
  'Browser sign-in': 'ブラウザサインイン',
  'Sessions can be created through the redirect flow':
    'リダイレクトフローでセッションを作成できます',
  'Browser sign-in is turned off for this project':
    'このプロジェクトではブラウザサインインは無効です',
  'Browser and native sign-in enabled':
    'ブラウザサインインとネイティブサインインが有効',
  'Browser sign-in enabled, native sign-in disabled':
    'ブラウザサインインが有効、ネイティブサインインが無効',
  'Native sign-in enabled, browser sign-in disabled':
    'ネイティブサインインが有効、ブラウザサインインが無効',
  'Browser and native sign-in disabled':
    'ブラウザサインインとネイティブサインインが無効',
  '(365 days)': '(365 日)',
  '(optional)': '(任意)',
  '(required)': '(必須)',
  '0 for unlimited': '0 で無制限',
  '0 for the maximum limit': '0 で最大上限',
  '1 hour': '1 時間',
  '10 characters with letters and numbers': '英数字 10 文字',
  '10k most commonly used passwords': '最もよく使われる 1 万のパスワード',
  '12 characters with all character types': 'すべての文字種を含む 12 文字',
  '24 hours': '24 時間',
  '2FA Verification': '2FA 確認',
  '30 days': '30 日',
  '7 days': '7 日',
  '8 characters with all character types': 'すべての文字種を含む 8 文字',
  '8 characters, 3 of 4 character types': '8 文字、4 種類中 3 種類の文字',
  '8 characters, no character-type requirements': '8 文字、文字種の要件なし',
  '8 characters, no mandatory complexity': '8 文字、必須の複雑さ要件なし',
  'A password must contain at least 8 characters.':
    'パスワードは 8 文字以上である必要があります。',
  'A private key is configured. Upload a file or use Paste key to replace it.':
    '秘密鍵が設定されています。ファイルをアップロードするか、キーを貼り付けて置き換えてください。',
  'A third-party app registers as a client and keeps client_secret on their backend.':
    'サードパーティアプリはクライアントとして登録し、client_secret をバックエンドで保持します。',
  AVIF: 'AVIF',
  'Access token TTL': 'アクセストークンの TTL',
  Accessed: '最終アクセス',
  Active: 'アクティブ',
  'Active tokens for this client will stop working.':
    'このクライアントのアクティブなトークンは動作しなくなります。',
  'All active tokens for this client will stop working immediately. This cannot be undone.':
    'このクライアントのすべてのアクティブなトークンは直ちに無効になります。この操作は元に戻せません。',
  'App disabled': 'アプリを無効にしました',
  'App enabled': 'アプリを有効にしました',
  'App updated': 'アプリを更新しました',
  Activity: 'アクティビティ',
  'Auto crops around the main subject when both width and height are set.':
    '幅と高さの両方を指定すると、Auto は主要な被写体を中心にクロップします。',
  'Back to apps': 'アプリ一覧に戻る',
  'Disabled apps cannot start new authorization flows. Existing tokens remain until revoked.':
    '無効なアプリは新しい認可フローを開始できません。既存のトークンは取り消されるまで有効です。',
  'Failed to revoke tokens': 'トークンの取り消しに失敗しました',
  'Invalidate all access and refresh tokens issued to this client. Users will need to authorize the app again.':
    'このクライアントに発行されたすべてのアクセストークンとリフレッシュトークンを無効にします。ユーザーはアプリを再度認可する必要があります。',
  'Logo URL': 'ロゴ URL',
  'Name and descriptions shown on the OAuth2 consent screen.':
    'OAuth2 同意画面に表示される名前と説明。',
  'Optional description for the consent screen': '同意画面用の任意の説明',
  'Optional description for the marketplace listing':
    'マーケットプレイス掲載用の任意の説明',
  'Revoke all tokens': 'すべてのトークンを取り消す',
  'Revoke tokens': 'トークンを取り消す',
  'Short summary for the consent screen': '同意画面用の短い概要',
  'This client can request authorization.':
    'このクライアントは認可をリクエストできます。',
  'This client is disabled.': 'このクライアントは無効です。',
  'Tokens revoked': 'トークンを取り消しました',
  'Client settings': 'クライアント設定',
  'Core OAuth2 client configuration used by your integration.':
    '連携で使う OAuth2 クライアントの基本設定。',
  Branding: 'ブランディング',
  'May appear on the OAuth2 consent screen.':
    'OAuth2 の同意画面に表示される場合があります。',
  'Additional listing details for the marketplace.':
    'マーケットプレイス掲載用の追加詳細。',
  'Optional labels for marketplace discovery.':
    'マーケットプレイスでの発見用の任意ラベル。',
  'Optional screenshots shown on the marketplace listing.':
    'マーケットプレイス掲載に表示される任意のスクリーンショット。',
  'Marketplace image': 'Marketplace 画像',
  'Privacy and support': 'プライバシーとサポート',
  'Links and contacts for marketplace, compliance, and support.':
    'マーケットプレイス、コンプライアンス、サポート用のリンクと連絡先。',
  'Consent screen': '同意画面',
  'OAuth2 client settings and consent screen details.':
    'OAuth2 クライアント設定と同意画面の詳細。',
  'OAuth2 client settings, consent screen, and marketplace details.':
    'OAuth2 クライアント設定、同意画面、Marketplace の詳細。',
  'Update app': 'アプリを更新',
  Add: '追加',
  'Add Label': 'ラベルを追加',
  'Add a new messaging target for this user.':
    'このユーザーに新しいメッセージングターゲットを追加します。',
  'Add a role to get started': 'ロールを追加して開始',
  'Add by role string': 'ロール文字列で追加',
  'Add custom scopes': 'カスタムスコープを追加',
  'Add member': 'メンバーを追加',
  'Add number': '番号を追加',
  'Add preference': '設定を追加',
  'Add role': 'ロールを追加',
  'Add roles': 'ロールを追加',
  'Add roles to choose who can execute':
    '実行できるユーザーを選択するロールを追加',
  'Advanced configuration': '詳細設定',
  Algorithm: 'アルゴリズム',
  'Aliased emails': 'エイリアスメール',
  'All guests': 'すべてのゲスト',
  'All parameters reset to defaults':
    'すべてのパラメーターをデフォルトにリセットしました',
  'All providers': 'すべてのプロバイダー',
  'All sessions have been deleted': 'すべてのセッションを削除しました',
  'All users': 'すべてのユーザー',
  'All users have been signed out.': 'すべてのユーザーをサインアウトしました。',
  'Allow RFC 8628 device authorization for TVs and CLIs.':
    'TV や CLI 向けに RFC 8628 デバイス認可を許可します。',
  'Allow invalidation on password change': 'パスワード変更時の無効化を許可',
  'Allow session alerts': 'セッションアラートを許可',
  'Allow unlimited sessions per user':
    'ユーザーあたりのセッション数を無制限にする',
  'Allow unlimited users (Recommended)': 'ユーザー数を無制限にする (推奨)',
  'Allowed file extensions': '許可するファイル拡張子',
  'Allowed file extensions have been updated':
    '許可するファイル拡張子を更新しました',
  'Allowed:': '許可:',
  Amazon: 'Amazon',
  Anonymous: '匿名',
  Any: 'すべて',
  'App ID': 'アプリ ID',
  Apple: 'Apple',
  'Applied preset:': '適用したプリセット:',
  Apply: '適用',
  'Apply preset': 'プリセットを適用',
  'Apply preset?': 'プリセットを適用しますか?',
  'Apply saved preset?': '保存済みプリセットを適用しますか?',
  'Apply transformations or filters. Good for thumbnails or previews.':
    '変換やフィルターを適用します。サムネイルやプレビューに適しています。',
  Applying: '適用中',
  Apps: 'アプリ',
  'Appwrite default': 'Appwrite デフォルト', // pragma: allowlist secret
  'Are you sure you want to delete': '本当に削除しますか',
  'Are you sure you want to delete this authentication method? This action cannot be undone.':
    'この認証方法を削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this bucket? This action cannot be undone.':
    'このバケットを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this file? This action cannot be undone.':
    'このファイルを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this session? This action cannot be undone.':
    'このセッションを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this team? This action cannot be undone.':
    'このチームを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this token? This action cannot be undone.':
    'このトークンを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to delete this user? This action cannot be undone.':
    'このユーザーを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to remove': '本当に削除しますか',
  'Are you sure you want to remove this membership? This action cannot be undone.':
    'このメンバーシップを削除してもよろしいですか? この操作は元に戻せません。',
  'Are you sure you want to reset the email template?':
    'メールテンプレートをリセットしてもよろしいですか?',
  'Article / card · 640 px wide': '記事 / カード · 幅 640 px',
  'At least 8 characters': '8 文字以上',
  Auth: '認証',
  'Auth methods': '認証方法',
  Auth0: 'Auth0',
  'Authentication method has been deleted': '認証方法を削除しました',
  'Authentication method updated:': '認証方法を更新しました:',
  'Authenticator app': '認証アプリ',
  Authentik: 'Authentik',
  'Authorization URL': '認可 URL',
  'Authorization URL is required when the server is enabled.':
    'サーバーを有効にする場合、認可 URL は必須です。',
  'Available Variables': '利用可能な変数',
  'Back to project': 'プロジェクトに戻る',
  'Back to teams': 'チームに戻る',
  'Back to users': 'ユーザーに戻る',
  'Backend-for-frontend': 'Backend-for-frontend',
  Background: '背景',
  'Balanced (OWASP)': 'バランス型 (OWASP)',
  'Baseline web application guidance with an 8-character minimum.':
    '8 文字以上を最低要件とする Web アプリケーションの基本ガイダンス。',
  'Between 1 and': '1 から',
  Bitbucket: 'Bitbucket',
  'Block Account': 'アカウントをブロック',
  Blocked: 'ブロック済み',
  'Border color': '枠線の色',
  'Border radius (px)': '角丸 (px)',
  'Border width (px)': '枠線の幅 (px)',
  'Browser and mobile clients. PKCE is always required; no client secret is issued.':
    'ブラウザおよびモバイルクライアント。PKCE は常に必須で、クライアントシークレットは発行されません。',
  'Browser completes the flow with PKCE because JavaScript cannot store a client secret.':
    'JavaScript ではクライアントシークレットを保存できないため、ブラウザは PKCE でフローを完了します。',
  Bucket: 'バケット',
  'Bucket ID': 'バケット ID',
  'Bucket ID:': 'バケット ID:',
  'Bucket deleted': 'バケットを削除しました',
  'Bucket has been deleted': 'バケットを削除しました',
  'Bucket has been disabled': 'バケットを無効化しました',
  'Bucket has been enabled': 'バケットを有効化しました',
  'Bucket is disabled': 'バケットは無効です',
  'Bucket limit reached for your plan.': 'プランのバケット上限に達しました。',
  'Bucket name': 'バケット名',
  'Bucket name has been updated': 'バケット名を更新しました',
  'Bucket not found': 'バケットが見つかりません',
  'Bucket permissions have been updated': 'バケットの権限を更新しました',
  'Buckets isolate files, permissions, and delivery rules. Create one from the sidebar to start uploading.':
    'バケットはファイル、権限、配信ルールを分離します。サイドバーから作成してアップロードを開始してください。',
  'Built-in': '組み込み',
  Bytes: 'バイト',
  Cancel: 'キャンセル',
  'Categorize and manage your users based on specific criteria by assigning them customizable labels. New label-based roles will be assigned.':
    'カスタマイズ可能なラベルを割り当て、特定の基準に基づいてユーザーを分類・管理します。新しいラベルベースのロールが割り当てられます。',
  'Checked fields are private and hidden from other team members unless your app explicitly needs them.':
    'チェックされたフィールドはプライベートで、アプリで明示的に必要な場合を除き、他のチームメンバーには非表示になります。',
  'Choose .p8 file': '.p8 ファイルを選択',
  'Choose a bucket in the left sidebar to browse files, security, and settings. This layout mirrors the database console workspace.':
    '左サイドバーでバケットを選択し、ファイル、セキュリティ、設定を閲覧します。このレイアウトはデータベースコンソールのワークスペースと同じです。',
  'Choose a compression algorithm for files in this bucket. Compression reduces file sizes, lowering storage costs and bandwidth usage while improving transfer speeds. This change will only apply to new files uploaded after the update.':
    'このバケット内のファイルの圧縮アルゴリズムを選択します。圧縮によりファイルサイズが小さくなり、ストレージコストと帯域幅の使用量が削減され、転送速度が向上します。この変更は更新後にアップロードされる新しいファイルにのみ適用されます。',
  'Choose one or more teams to add permissions for.':
    '権限を追加するチームを 1 つ以上選択してください。',
  'Choose one or more users to add permissions for.':
    '権限を追加するユーザーを 1 人以上選択してください。',
  'Choose which membership details stay private in team workflows. Many apps do not need other members to see names, emails, or MFA status - private fields stay hidden without affecting auth or team features.':
    'チームワークフローで非公開にするメンバーシップ情報を選択します。多くのアプリでは、他のメンバーが名前、メール、MFA ステータスを見る必要はありません。プライベートフィールドは非表示のままで、認証やチーム機能に影響しません。',
  'Choose who can access this file.':
    'このファイルにアクセスできるユーザーを選択してください。',
  'Choose who can access your bucket and files.':
    'バケットとファイルにアクセスできるユーザーを選択してください。',
  Clear: 'クリア',
  'Clear key': 'キーをクリア',
  'Clear search': '検索をクリア',
  'Clear when unused (e.g. transparent PNG).':
    '未使用時はクリア (例: 透過 PNG)。',
  'Click to upload or drag and drop':
    'クリックしてアップロード、またはドラッグ&ドロップ',
  'Client ID': 'クライアント ID',
  'Client ID and secret filled from your Appwrite app':
    'Appwrite アプリからクライアント ID とシークレットを入力しました',
  'Client name': 'クライアント名',
  'Client type': 'クライアントタイプ',
  'Backend or SSR apps that can keep a client secret (Node, Next.js, Nuxt).':
    'クライアントシークレットを保持できるバックエンドまたは SSR アプリ (Node、Next.js、Nuxt)。',
  'Native or static web apps that cannot store a client secret (iOS, Android, SPA).':
    'クライアントシークレットを保存できないネイティブまたは静的 Web アプリ (iOS、Android、SPA)。',
  'For TVs, CLIs on a remote server, and other devices where typing a password is difficult.':
    'テレビ、リモートサーバー上の CLI、パスワード入力が難しいその他のデバイス向けです。',
  Close: '閉じる',
  'Close file preview': 'ファイルプレビューを閉じる',
  Code: 'コード',
  Compare: '比較',
  Compliance: 'コンプライアンス',
  Compliant: '準拠',
  Compression: '圧縮',
  'Compression setting has been updated': '圧縮設定を更新しました',
  Confidential: '機密',
  'Confidential clients': '機密クライアント',
  'Confidential clients use a client secret on a backend. Public clients (SPAs, mobile) use PKCE only.':
    '機密クライアントはバックエンドでクライアントシークレットを使用します。パブリッククライアント (SPA、モバイル) は PKCE のみを使用します。',
  'Configure OAuth2 provider credentials and redirect URI for this project.':
    'このプロジェクトの OAuth2 プロバイダー認証情報とリダイレクト URI を設定します。',
  'Consumer account minimum of 8 characters at sign-up.':
    'サインアップ時のコンシューマーアカウント最低 8 文字。',
  Contact: '連絡先',
  Copied: 'コピーしました',
  'Copied to clipboard': 'クリップボードにコピーしました',
  Copy: 'コピー',
  'Copy File URL': 'ファイル URL をコピー',
  'Copy ID': 'ID をコピー',
  'Copy URL': 'URL をコピー',
  'Copy as JSON': 'JSON としてコピー',
  'Copy code example': 'コード例をコピー',
  'Copy file view URL': 'ファイル表示 URL をコピー',
  'Copy link': 'リンクをコピー',
  'Copy name': '名前をコピー',
  'Copy phone number': '電話番号をコピー',
  'Copy secret': 'シークレットをコピー',
  'Copy team name': 'チーム名をコピー',
  'Copy the full token below. Keep it secure and never share it publicly.':
    '以下のトークン全体をコピーしてください。安全に保管し、公開しないでください。',
  'Copy user name': 'ユーザー名をコピー',
  'Copy verification code': '確認コードをコピー',
  'Copy view URL': '表示 URL をコピー',
  'Corner radius: drag toward the image to increase radius, or use Up and Down arrow keys. Shift for larger steps, Alt for largest steps.':
    '角丸: 画像方向にドラッグして半径を大きくするか、上下矢印キーを使用します。Shift で大きなステップ、Alt で最大ステップ。',
  'Corporate emails': '企業メール',
  'Could not download preview': 'プレビューをダウンロードできませんでした',
  'Could not load file': 'ファイルを読み込めませんでした',
  'Country name': '国名',
  Create: '作成',
  'Create OAuth2 app': 'OAuth2 アプリを作成',
  'Create Team': 'チームを作成',
  'Create Template': 'テンプレートを作成',
  'Create User': 'ユーザーを作成',
  'Create a new storage bucket to organize your files.':
    '新しいストレージバケットを作成してファイルを整理します。',
  'Create a token to share this file publicly. Choose when the token should expire.':
    'このファイルを公開共有するトークンを作成します。トークンの有効期限を選択してください。',
  'Create an account': 'アカウントを作成',
  'Create an app to register redirect URIs and issue client credentials for this project.':
    'リダイレクト URI を登録し、このプロジェクトのクライアント認証情報を発行するアプリを作成します。',
  'Create app': 'アプリを作成',
  'Create bucket': 'バケットを作成',
  'Create file': 'ファイルを作成',
  'Create file token': 'ファイルトークンを作成',
  'Create files': 'ファイルを作成',
  'Create membership': 'メンバーシップを作成',
  'Create permission for': '作成権限:',
  'Create target': 'ターゲットを作成',
  'Create the user in Users first, then add them to this team.':
    'まずユーザー画面でユーザーを作成し、このチームに追加してください。',
  'Create token': 'トークンを作成',
  'Create your first bucket': '最初のバケットを作成',
  'Create your first file to start storing files':
    '最初のファイルを作成してストレージを開始',
  'Create your first team to organize users into groups':
    '最初のチームを作成してユーザーをグループ化',
  'Create your first user to get started with authentication':
    '最初のユーザーを作成して認証を開始',
  Created: '作成日時',
  'Created (newest first)': '作成日時 (新しい順)',
  'Created (oldest first)': '作成日時 (古い順)',
  'Created:': '作成:',
  'Crop gravity': 'クロップ位置',
  Current: '現在',
  'Current:': '現在:',
  Custom: 'カスタム',
  'Custom SMTP server is required to edit email templates.':
    'メールテンプレートを編集するにはカスタム SMTP サーバーが必要です。',
  'Custom settings': 'カスタム設定',
  'Date and time': '日時',
  Days: '日',
  'Days with activity in': 'アクティビティのある日数:',
  'Decrease minimum length': '最小長を減らす',
  'Default cloud identity policy: 8+ characters and at least 3 of 4 character types.':
    'デフォルトのクラウド ID ポリシー: 8 文字以上、4 種類中 3 種類以上の文字。',
  'Default values will be set in all inputs.':
    'すべての入力欄にデフォルト値が設定されます。',
  'Default: 1 hour when empty.': 'デフォルト: 空欄の場合 1 時間。',
  'Default: 30 days when empty.': 'デフォルト: 空欄の場合 30 日。',
  'Default: 365 days when empty.': 'デフォルト: 空欄の場合 365 日。',
  'Default: 8 hours when empty.': 'デフォルト: 空欄の場合 8 時間。',
  Delete: '削除',
  'Delete Files': 'ファイルを削除',
  'Delete OAuth2 app': 'OAuth2 アプリを削除',
  'Delete Teams': 'チームを削除',
  'Delete Users': 'ユーザーを削除',
  'Delete all sessions': 'すべてのセッションを削除',
  'Delete authentication method': '認証方法を削除',
  'Delete bucket': 'バケットを削除',
  'Delete file': 'ファイルを削除',
  'Delete permission for': '削除権限:',
  'Delete session': 'セッションを削除',
  'Delete team': 'チームを削除',
  'Delete token': 'トークンを削除',
  'Delete user': 'ユーザーを削除',
  'Demo sign-up': 'デモサインアップ',
  'Deny aliased emails': 'エイリアスメールを拒否',
  'Deny common passwords': '一般的なパスワードを拒否',
  'Deny corporate emails': '企業メールを拒否',
  'Deny disposable emails': '使い捨てメールを拒否',
  'Deny free emails': '無料メールを拒否',
  'Deny password reuse': 'パスワードの再利用を拒否',
  'Deny personal data in passwords': 'パスワード内の個人データを拒否',
  Design: 'デザイン',
  'Design canvas mode': 'デザインキャンバスモード',
  'Device & Auth': 'デバイスと認証',
  'Device flow': 'Device flow',
  'Device name': 'デバイス名',
  Dictionary: '辞書',
  Disabled: '無効',
  Discord: 'Discord',
  'Display the file in the browser. Good for images and documents.':
    'ブラウザでファイルを表示します。画像やドキュメントに適しています。',
  'Disposable emails': '使い捨てメール',
  "Do not allow passwords that contain any part of the user's personal data. This includes the user's":
    'ユーザーの個人データの一部を含むパスワードは許可しないでください。これにはユーザーの',
  Documentation: 'ドキュメント',
  Download: 'ダウンロード',
  'Download from Apple Developer → Keys → Download':
    'Apple Developer → Keys → Download からダウンロード',
  'Download the file directly. Good for files that need to be saved.':
    'ファイルを直接ダウンロードします。保存が必要なファイルに適しています。',
  'Drag and drop files anywhere in this view, or use Create file in the header to upload your first file.':
    'この画面の任意の場所にファイルをドラッグ&ドロップするか、ヘッダーのファイルを作成で最初のファイルをアップロードしてください。',
  'Drag in a circle to rotate. Keyboard: Left or Right arrow (Shift for 15° steps). Same as rotation in the sidebar.':
    '円を描くようにドラッグして回転します。キーボード: 左右矢印 (Shift で 15° 刻み)。サイドバーの回転と同じです。',
  'Drag toward the image along the diagonal to increase corner radius (away from the image to decrease). Keyboard: Up or Down arrow (Shift or Alt for bigger steps).':
    '対角線方向に画像へドラッグして角丸を大きくします (画像から離すと小さくなります)。キーボード: 上下矢印 (Shift または Alt で大きなステップ)。',
  'Drop files to upload': 'ファイルをドロップしてアップロード',
  'Drop your AuthKey .p8 file here': 'AuthKey .p8 ファイルをここにドロップ',
  Edit: '編集',
  Email: 'メール',
  'Email OTP': 'Email OTP',
  'Email has been updated': 'メールアドレスを更新しました',
  'Email template has been reset': 'メールテンプレートをリセットしました',
  'Email template updated:': 'メールテンプレートを更新しました:',
  'Email templates': 'メールテンプレート',
  'Email unverified': 'メール未確認',
  'Email verified': 'メール確認済み',
  'Email/Password': 'メール/パスワード',
  Emails: 'メール',
  'Enable OAuth 2 providers so users can sign in with external accounts. Open a provider to set credentials, control availability for this project, and copy the redirect URI for its developer console.':
    'OAuth 2 プロバイダーを有効にして、ユーザーが外部アカウントでサインインできるようにします。プロバイダーを開いて認証情報を設定し、このプロジェクトでの利用可否を制御し、開発者コンソール用のリダイレクト URI をコピーします。',
  'Enable OAuth2 server': 'OAuth2 サーバーを有効化',
  'Enable image transformation features': '画像変換機能を有効化',
  'Enable image transformation features for files in this bucket.':
    'このバケット内のファイルの画像変換機能を有効化します。',
  'Enable in bucket Security': 'バケットのセキュリティで有効化',
  'Enable it in the Settings tab': '設定タブで有効化してください',
  'Enable the authentication methods you wish to use.':
    '使用する認証方法を有効にしてください。',
  Enabled: '有効',
  "Enabling this option prevents users from setting insecure passwords by comparing the user's password with the":
    'このオプションを有効にすると、ユーザーのパスワードを次と比較して、安全でないパスワードの設定を防ぎます:',
  'Enabling this option will clear all existing sessions when the user changes their password.':
    'このオプションを有効にすると、ユーザーがパスワードを変更した際にすべての既存セッションがクリアされます。',
  'Enabling this option will send an email to the users when a new session is created.':
    'このオプションを有効にすると、新しいセッションが作成された際にユーザーにメールが送信されます。',
  'Encrypt files stored in this bucket':
    'このバケットに保存されたファイルを暗号化',
  'Encrypt files stored in this bucket. This change will only apply to new files uploaded after the update.':
    'このバケットに保存されたファイルを暗号化します。この変更は更新後にアップロードされる新しいファイルにのみ適用されます。',
  Encryption: '暗号化',
  'Encryption setting has been updated': '暗号化設定を更新しました',
  "Enhance the user's account security by requiring a second sign-in method.":
    '2 つ目のサインイン方法を必須にして、アカウントのセキュリティを強化します。',
  'Enter a label name to create a label-based permission.':
    'ラベル名を入力してラベルベースの権限を作成します。',
  'Enter a password to validate': '検証するパスワードを入力',
  'Enter a valid date and time': '有効な日時を入力してください',
  'Enter bucket name': 'バケット名を入力',
  'Enter custom target ID': 'カスタムターゲット ID を入力',
  'Enter email': 'メールアドレスを入力',
  'Enter email address': 'メールアドレスを入力',
  'Enter extension (e.g., jpg)': '拡張子を入力 (例: jpg)',
  'Enter label (e.g., admin)': 'ラベルを入力 (例: admin)',
  'Enter name': '名前を入力',
  'Enter new password': '新しいパスワードを入力',
  'Enter phone number': '電話番号を入力',
  'Enter provider ID': 'プロバイダー ID を入力',
  'Enter push token': 'プッシュトークンを入力',
  'Enter sender email': '送信者メールを入力',
  'Enter sender name': '送信者名を入力',
  'Enter subject': '件名を入力',
  'Enter target name': 'ターゲット名を入力',
  'Enter team name': 'チーム名を入力',
  'Enter the client ID and secret from your OpenID provider, then the well-known metadata URL. Manual endpoint URLs are only needed under Advanced configuration.':
    'OpenID プロバイダーのクライアント ID とシークレット、well-known メタデータ URL を入力してください。手動のエンドポイント URL は詳細設定でのみ必要です。',
  'Enter your details to test password rules':
    'パスワードルールをテストする詳細を入力',
  'Enter your message': 'メッセージを入力',
  'Enterprise hardening guidance recommending 14+ characters for privileged access.':
    '特権アクセスに 14 文字以上を推奨するエンタープライズ強化ガイダンス。',
  'Error loading team': 'チームの読み込みエラー',
  'Error loading user': 'ユーザーの読み込みエラー',
  'Example use cases': '使用例',
  'Excellent compression ratios with fast decompression.':
    '高速展開で優れた圧縮率。',
  Expiration: '有効期限',
  Expired: '期限切れ',
  Expires: '有効期限',
  'Expires soon': 'まもなく期限切れ',
  'Extra protection if an auth code is intercepted.':
    '認可コードが傍受された場合の追加保護。',
  Facebook: 'Facebook',
  'Failed to add member': 'メンバーの追加に失敗しました',
  'Failed to copy variable': '変数のコピーに失敗しました',
  'Failed to create OAuth2 app': 'OAuth2 アプリの作成に失敗しました',
  'Failed to create membership': 'メンバーシップの作成に失敗しました',
  'Failed to create target': 'ターゲットの作成に失敗しました',
  'Failed to create team': 'チームの作成に失敗しました',
  'Failed to create user': 'ユーザーの作成に失敗しました',
  'Failed to delete OAuth2 app': 'OAuth2 アプリの削除に失敗しました',
  'Failed to delete all sessions': 'すべてのセッションの削除に失敗しました',
  'Failed to delete authenticator': '認証アプリの削除に失敗しました',
  'Failed to delete bucket': 'バケットの削除に失敗しました',
  'Failed to delete file': 'ファイルの削除に失敗しました',
  'Failed to delete files': 'ファイルの削除に失敗しました',
  'Failed to delete members': 'メンバーの削除に失敗しました',
  'Failed to delete session': 'セッションの削除に失敗しました',
  'Failed to delete team': 'チームの削除に失敗しました',
  'Failed to delete teams': 'チームの削除に失敗しました',
  'Failed to delete user': 'ユーザーの削除に失敗しました',
  'Failed to delete users': 'ユーザーの削除に失敗しました',
  'Failed to read file. Please try again.':
    'ファイルの読み込みに失敗しました。もう一度お試しください。',
  'Failed to remove membership': 'メンバーシップの削除に失敗しました',
  'Failed to reset template': 'テンプレートのリセットに失敗しました',
  'Failed to sign out users': 'ユーザーのサインアウトに失敗しました',
  'Failed to update MFA': 'MFA の更新に失敗しました',
  'Failed to update OAuth2 provider': 'OAuth2 プロバイダーの更新に失敗しました',
  'Failed to update OAuth2 server settings':
    'OAuth2 サーバー設定の更新に失敗しました',
  'Failed to update authentication method': '認証方法の更新に失敗しました',
  'Failed to update deny aliased emails policy':
    'エイリアスメール拒否ポリシーの更新に失敗しました',
  'Failed to update deny corporate emails policy':
    '企業メール拒否ポリシーの更新に失敗しました',
  'Failed to update deny disposable emails policy':
    '使い捨てメール拒否ポリシーの更新に失敗しました',
  'Failed to update deny free emails policy':
    '無料メール拒否ポリシーの更新に失敗しました',
  'Failed to update email': 'メールの更新に失敗しました',
  'Failed to update email verification': 'メール確認の更新に失敗しました',
  'Failed to update impersonation setting':
    'なりすまし設定の更新に失敗しました',
  'Failed to update labels': 'ラベルの更新に失敗しました',
  'Failed to update membership': 'メンバーシップの更新に失敗しました',
  'Failed to update mock phone numbers': 'モック電話番号の更新に失敗しました',
  'Failed to update name': '名前の更新に失敗しました',
  'Failed to update password': 'パスワードの更新に失敗しました',
  'Failed to update password dictionary': 'パスワード辞書の更新に失敗しました',
  'Failed to update password history': 'パスワード履歴の更新に失敗しました',
  'Failed to update password strength': 'パスワード強度の更新に失敗しました',
  'Failed to update personal data check':
    '個人データチェックの更新に失敗しました',
  'Failed to update phone': '電話番号の更新に失敗しました',
  'Failed to update phone verification': '電話番号確認の更新に失敗しました',
  'Failed to update preferences': '設定の更新に失敗しました',
  'Failed to update privacy': 'プライバシーの更新に失敗しました',
  'Failed to update session alerts': 'セッションアラートの更新に失敗しました',
  'Failed to update session invalidation':
    'セッション無効化の更新に失敗しました',
  'Failed to update session length': 'セッション長の更新に失敗しました',
  'Failed to update sessions limit': 'セッション上限の更新に失敗しました',
  'Failed to update status': 'ステータスの更新に失敗しました',
  'Failed to update template': 'テンプレートの更新に失敗しました',
  'Failed to update users limit': 'ユーザー上限の更新に失敗しました',
  File: 'ファイル',
  'File ID': 'ファイル ID',
  'File IDs will be auto-generated for bulk uploads.':
    '一括アップロードではファイル ID は自動生成されます。',
  'File Token': 'ファイルトークン',
  'File deleted': 'ファイルを削除しました',
  'File does not contain a valid PEM private key.':
    'ファイルに有効な PEM 形式の秘密鍵が含まれていません。',
  'File extensions': 'ファイル拡張子',
  'File has been deleted': 'ファイルを削除しました',
  'File is too large. Private key files are typically under 4 KB.':
    'ファイルが大きすぎます。秘密鍵ファイルは通常 4 KB 未満です。',
  'File level security': 'ファイルレベルのセキュリティ',
  'File level security is disabled': 'ファイルレベルのセキュリティは無効です',
  'File not found': 'ファイルが見つかりません',
  'File permissions have been updated': 'ファイル権限を更新しました',
  'File permissions will be ignored.': 'ファイル権限は無視されます。',
  'File preview': 'ファイルプレビュー',
  'File size exceeds maximum of': 'ファイルサイズが最大値を超えています:',
  'File size exceeds plan limit': 'ファイルサイズがプラン上限を超えています',
  'File tokens allow you to share files publicly with anyone without configuring bucket or file permissions. They work around browser restrictions on third-party cookies and can be set to expire on a specific date or work indefinitely.':
    'ファイルトークンを使うと、バケット権限やファイル権限を設定しなくても、誰とでもファイルを公開共有できます。サードパーティ Cookie に関するブラウザ制限を回避でき、特定日時で期限切れにすることも、無期限で使うこともできます。',
  'File-level permissions only apply when file level security is enabled on the bucket.':
    'ファイルレベル権限は、バケットでファイルレベルのセキュリティが有効な場合にのみ適用されます。',
  Files: 'ファイル',
  'Find the allowed redirect URIs, callback URLs, or equivalent authorized redirect field.':
    '許可済みリダイレクト URI、コールバック URL、または同等の承認済みリダイレクト項目を見つけてください。',
  'For example: +14155552671': '例: +14155552671',
  'For me': '自分用',
  'For team': 'チーム用',
  Format: '形式',
  "Format with a leading '+' and country code, e.g., +16175551212":
    "先頭に '+' と国番号を付けた形式で入力してください。例: +16175551212",
  'Found a translation issue or want to contribute a new language?':
    '翻訳の問題を見つけた、または新しい言語に貢献したいですか?',
  'Free emails': '無料メール',
  'Force sign out': '強制サインアウト',
  Fri: '金',
  'Full HD · 1920 px wide': 'Full HD · 幅 1920 px',
  GIF: 'GIF',
  'Gallery thumbnail · 256 px wide': 'ギャラリーサムネイル · 幅 256 px',
  Generate: '生成',
  'Generate number': '番号を生成',
  GitHub: 'GitHub',
  GitLab: 'GitLab',
  'Go to users': 'ユーザーへ移動',
  'Good balance between compression ratio and speed.':
    '圧縮率と速度のバランスが良好です。',
  Google: 'Google',
  'Grant access using a user, team, or membership ID. Use':
    'ユーザー ID、チーム ID、またはメンバーシップ ID を使ってアクセスを付与します。次を使用:',
  'Grant this only for trusted operator or support-style accounts. Audit logs still attribute actions to the account that started impersonation, not only the impersonated user.':
    'これは信頼できるオペレーターまたはサポート用途のアカウントにのみ付与してください。監査ログでは、なりすまし対象ユーザーだけでなく、なりすましを開始したアカウントにも操作が紐づきます。',
  Gravity: '重力',
  'HD · 1280 px wide': 'HD · 幅 1280 px',
  HEIC: 'HEIC',
  "HTTP header. Templates are automatically selected based on the user's locale.":
    'HTTP ヘッダー。テンプレートはユーザーのロケールに基づいて自動選択されます。',
  'Height (px)': '高さ (px)',
  "Hide email addresses so members cannot see each other's contact details.":
    'メンバー同士がお互いの連絡先詳細を見られないよう、メールアドレスを非表示にします。',
  'Hide member display names in team and membership views.':
    'チームおよびメンバーシップ画面でメンバー表示名を非表示にします。',
  'Hide password': 'パスワードを非表示',
  'Hide whether a member has multi-factor authentication enabled.':
    'メンバーの多要素認証が有効かどうかを非表示にします。',
  'Higher assurance applications should use at least 12 characters.':
    'より高い保証レベルが必要なアプリケーションでは、少なくとも 12 文字を使用してください。',
  History: '履歴',
  Hours: '時間',
  'IP Address': 'IP アドレス',
  'IP address': 'IP アドレス',
  Identifier: '識別子',
  Identities: 'ID 連携',
  'Identity ID': 'ID 連携 ID',
  'If file security is disabled, users can access files':
    'ファイルセキュリティが無効な場合、ユーザーはファイルにアクセスできます',
  'If you reduce the limit, users who are currently logged in will be logged out of the application.':
    '上限を下げると、現在ログイン中のユーザーはアプリケーションからログアウトされます。',
  'Image metadata': '画像メタデータ',
  'Image metadata setting has been updated': '画像メタデータ設定を更新しました',
  'Image transformations': '画像変換',
  'Image transformations setting has been updated':
    '画像変換設定を更新しました',
  'Immediately invalidate every active session in the project. Users are signed out of all their clients and can sign in again afterwards. API keys are not affected.':
    'プロジェクト内のすべてのアクティブなセッションを即時に無効化します。ユーザーはすべてのクライアントからサインアウトされ、後から再度サインインできます。API キーには影響しません。',
  'Impersonation capability': 'なりすまし機能',
  Inactive: '非アクティブ',
  'Increase minimum length': '最小長を増やす',
  Integration: '統合',
  'Integration settings have been updated.': '統合設定を更新しました。',
  'Invalid expiration date': '無効な有効期限です',
  'Invalidate sessions': 'セッションを無効化',
  'Invitation not yet accepted': '招待はまだ承認されていません',
  'Invite User': 'ユーザーを招待',
  'Invite members to this team to get started.':
    'このチームにメンバーを招待して開始してください。',
  Invited: '招待済み',
  JPEG: 'JPEG',
  JWT: 'JWT',
  'John Doe': 'John Doe',
  Joined: '参加日時',
  'Joined:': '参加:',
  Key: 'キー',
  Label: 'ラベル',
  'Label Name': 'ラベル名',
  Labels: 'ラベル',
  'Larger payload': '大きなペイロード',
  'Last Active': '最終アクティブ',
  'Last activity:': '最終アクティビティ:',
  'Last activity: never': '最終アクティビティ: なし',
  'Last updated:': '最終更新:',
  'Learn more': '詳細を見る',
  'Learn more about message templates': 'メッセージテンプレートの詳細を見る',
  'Learn more about permissions': '権限の詳細を見る',
  'Leave blank to auto-generate': '空欄で自動生成',
  Length: '長さ',
  Less: '少ない',
  'Let external apps authenticate users through this project. They register as OAuth clients, use your user directory, and receive tokens you issue.':
    '外部アプリがこのプロジェクト経由でユーザー認証できるようにします。これらのアプリは OAuth クライアントとして登録され、あなたのユーザーディレクトリを利用し、あなたが発行するトークンを受け取ります。',
  Limit: '上限',
  'Limit new users from signing up for your project, regardless of authentication method. You can still create users and team memberships from your Appwrite console.':
    '認証方法に関係なく、新規ユーザーのプロジェクト登録を制限します。Appwrite コンソールからユーザーとチームメンバーシップは引き続き作成できます。', // pragma: allowlist secret
  LinkedIn: 'LinkedIn',
  'Loading files...': 'ファイルを読み込み中...',
  'Loading files…': 'ファイルを読み込み中…',
  'Loading file…': 'ファイルを読み込み中…',
  'Loading members...': 'メンバーを読み込み中...',
  'Loading team...': 'チームを読み込み中...',
  'Loading teams...': 'チームを読み込み中...',
  'Loading users...': 'ユーザーを読み込み中...',
  'Loading...': '読み込み中...',
  'Loading…': '読み込み中…',
  Location: '場所',
  'Lowercase letters (a-z)': '小文字 (a-z)',
  'MD5 signature': 'MD5 署名',
  MFA: 'MFA',
  'MFA is currently disabled': 'MFA は現在無効です',
  'MFA is currently enabled': 'MFA は現在有効です',
  'MFA status': 'MFA ステータス',
  'MIME type': 'MIME タイプ',
  'Magic URL': 'Magic URL',
  'Max size:': '最大サイズ:',
  'Maximum allowed value is': '許可される最大値は',
  'Maximum file size': '最大ファイルサイズ',
  'Maximum file size cannot exceed': '最大ファイルサイズは次を超えられません:',
  'Maximum file size has been updated': '最大ファイルサイズを更新しました',
  'Maximum is': '最大値:',
  'Maximum number of active sessions allowed per user.':
    'ユーザーごとに許可されるアクティブセッションの最大数です。',
  'Maximum number of users': '最大ユーザー数',
  'Maximum:': '最大:',
  'Measuring preview size…': 'プレビューサイズを計測中…',
  'Member added successfully': 'メンバーを追加しました',
  'Member deleted successfully': 'メンバーを削除しました',
  Members: 'メンバー',
  Membership: 'メンバーシップ',
  'Membership ID': 'メンバーシップ ID',
  'Membership created for team': 'チームのメンバーシップを作成しました',
  'Membership removed': 'メンバーシップを削除しました',
  'Membership updated': 'メンバーシップを更新しました',
  Memberships: 'メンバーシップ',
  Message: 'メッセージ',
  Microsoft: 'Microsoft',
  'Microsoft Entra ID': 'Microsoft Entra ID',
  Mine: '自分',
  'Minimum 8 characters. No mandatory complexity rules; length is the primary control.':
    '最小 8 文字。必須の複雑性ルールはなく、長さが主な制御要素です。',
  'Minimum length': '最小長',
  'Minimum password length': '最小パスワード長',
  Minutes: '分',
  'Missing project ID or team ID':
    'プロジェクト ID またはチーム ID がありません',
  'Missing project ID or user ID':
    'プロジェクト ID またはユーザー ID がありません',
  'Mock phone numbers': 'モック電話番号',
  'Mock phone numbers are available on Appwrite Cloud Pro and higher plans.':
    'モック電話番号は Appwrite Cloud Pro 以上のプランで利用できます。', // pragma: allowlist secret
  'Mock phone numbers have been updated': 'モック電話番号を更新しました',
  Mon: '月',
  More: 'さらに表示',
  'Multi-factor authentication': '多要素認証',
  'Multi-factor authentication enabled': '多要素認証が有効',
  'Multi-factor authentication has been disabled': '多要素認証を無効にしました',
  'Multi-factor authentication has been enabled': '多要素認証を有効にしました',
  'Multi-factor authentication not enabled': '多要素認証は有効ではありません',
  'My Team': '自分のチーム',
  'My application': '自分のアプリケーション',
  'N/A': 'N/A',
  'NIST SP 800-63B': 'NIST SP 800-63B',
  Name: '名前',
  'Name (A → Z)': '名前 (A → Z)',
  'Name (Z → A)': '名前 (Z → A)',
  'Name has been updated': '名前を更新しました',
  'Name is required': '名前は必須です',
  'Native mobile app': 'ネイティブモバイルアプリ',
  'Need a new user?': '新しいユーザーが必要ですか?',
  Never: 'なし',
  'New password': '新しいパスワード',
  'Next page': '次のページ',
  'No identities linked to this user.':
    'このユーザーに連携された ID はありません。',
  'No OAuth2 apps': 'OAuth2 アプリはありません',
  'Connect with': '接続先',
  'Connect with Appwrite': 'Appwrite に接続',
  'Connect with S3': 'S3 と接続',
  'Connect with this project': 'このプロジェクトへの接続',
  'Register OAuth2 clients here when you want other products to let users connect with this project. Organization apps serve a different purpose. Create those under your organization when you want your users to connect their Appwrite account with your application.':
    '他のプロダクトからユーザーをこのプロジェクトへ接続させたい場合は、ここに OAuth2 クライアントを登録します。組織アプリの用途は異なります。ユーザーが Appwrite アカウントをあなたのアプリケーションに接続できるようにしたい場合は、組織側で作成します。',
  'No active sessions': 'アクティブなセッションはありません',
  'No activity on': '次の日にアクティビティはありません:',
  'No authenticator app has been connected yet.':
    '認証アプリはまだ接続されていません。',
  'No available teams': '利用可能なチームはありません',
  'No available users': '利用可能なユーザーはありません',
  'No buckets found.': 'バケットが見つかりません。',
  'No buckets match your search.': '検索条件に一致するバケットはありません。',
  'No buckets yet.': 'バケットはまだありません。',
  'No compression applied. Files are stored as-is.':
    '圧縮は適用されません。ファイルはそのまま保存されます。',
  'No expiration date.': '有効期限はありません。',
  'No file selected': 'ファイルが選択されていません',
  'No files found': 'ファイルが見つかりません',
  'No files match your filters': 'フィルターに一致するファイルはありません',
  'No files yet': 'ファイルはまだありません',
  'No identities available': '利用可能な ID 連携はありません',
  'No language found.': '言語が見つかりません。',
  'No limit for your plan. Set to 0 for unlimited.':
    'このプランには上限がありません。無制限にするには 0 を設定してください。',
  'No matching policies': '一致するポリシーはありません',
  'No members match your search.': '検索条件に一致するメンバーはありません。',
  'No memberships available': '利用可能なメンバーシップはありません',
  'No messaging targets configured for this user.':
    'このユーザーに設定されたメッセージングターゲットはありません。',
  'No mock phone numbers configured': 'モック電話番号は設定されていません',
  'No name': '名前なし',
  'No providers match': '一致するプロバイダーはありません',
  'No results for': '次の結果はありません:',
  'No targets available': '利用可能なターゲットはありません',
  'No team presets yet. Owners and developers can add presets for everyone in the organization using':
    'チームプリセットはまだありません。オーナーと開発者は次を使って、組織内の全員向けプリセットを追加できます:',
  'No teams yet': 'チームはまだありません',
  'No template found.': 'テンプレートが見つかりません。',
  'No tokens found. Create a token to share this file publicly.':
    'トークンが見つかりません。このファイルを公開共有するトークンを作成してください。',
  'No users match your filters.': 'フィルターに一致するユーザーはありません。',
  'No users yet': 'ユーザーはまだいません',
  None: 'なし',
  'Not compliant': '非準拠',
  Note: '注意',
  Null: 'Null',
  'Null width or height omits that dimension from the preview URL so the API derives sizing (often from the other side). A number is an explicit pixel target.':
    '幅または高さが Null の場合、その次元はプレビュー URL から省略され、API がサイズを推定します (多くの場合は反対側の値から)。数値は明示的なピクセル指定です。',
  'Numbers (0-9)': '数字 (0-9)',
  'OAuth libraries fetch this once to learn authorize, token, and JWKS endpoints. It should return JSON when opened in a browser.':
    'OAuth ライブラリはこれを 1 回取得して、authorize、token、JWKS エンドポイントを学習します。ブラウザで開いたときに JSON を返す必要があります。',
  'OAuth2 app created': 'OAuth2 アプリを作成しました',
  'OAuth2 app deleted': 'OAuth2 アプリを削除しました',
  "OAuth2 clients registered against this project. These apps authenticate users through your project's authorization server.":
    'このプロジェクトに登録された OAuth2 クライアントです。これらのアプリは、プロジェクトの認可サーバーを通じてユーザーを認証します。',
  'OAuth2 providers': 'OAuth2 プロバイダー',
  'OAuth2 server': 'OAuth2 サーバー',
  'OAuth2 server docs': 'OAuth2 サーバードキュメント',
  'OAuth2 server navigation': 'OAuth2 サーバーナビゲーション',
  'OAuth2 server section': 'OAuth2 サーバーセクション',
  'OAuth2 settings': 'OAuth2 設定',
  OIDC: 'OIDC',
  'OIDC discovery': 'OIDC ディスカバリー',
  'OIDC discovery URL': 'OIDC ディスカバリー URL',
  'Authorization endpoint': '認可エンドポイント',
  'Token endpoint': 'トークンエンドポイント',
  'Introspection endpoint': 'イントロスペクションエンドポイント',
  'JWKS URI': 'JWKS URI',
  'UserInfo endpoint': 'UserInfo エンドポイント',
  'Revocation endpoint': '取り消しエンドポイント',
  'Common endpoints from the discovery document. Most OAuth libraries only need the discovery URL.':
    'ディスカバリードキュメントに含まれる主なエンドポイントです。多くの OAuth ライブラリはディスカバリー URL だけで十分です。',
  'Share this URL with integrators. OAuth libraries fetch it once to learn authorize, token, and JWKS endpoints.':
    'この URL を連携先に共有してください。OAuth ライブラリは認可・トークン・JWKS の各エンドポイントを一度取得します。',
  'Point your consent screen at the authorization URL and choose which scopes clients can request.':
    '同意画面を認可 URL に向け、クライアントがリクエストできるスコープを選択します。',
  'OTP Session': 'OTP セッション',
  Okta: 'Okta',
  'One-time password code': 'ワンタイムパスワードコード',
  Only: 'のみ',
  'Only alphanumeric characters are allowed': '英数字のみ使用できます',
  Opacity: '不透明度',
  Open: '開く',
  'Open in Connect': 'Connect で開く',
  'Open in new tab': '新しいタブで開く',
  'Open in Videos': '動画で開く',
  'Open in new window': '新しいウィンドウで開く',
  'Open preview': 'プレビューを開く',
  'Open your': 'あなたの',
  'Operating system name': 'オペレーティングシステム名',
  'Optional custom ID': '任意のカスタム ID',
  'Optional. If not provided, user will need to set password via recovery.':
    '任意。指定しない場合、ユーザーはリカバリー経由でパスワードを設定する必要があります。',
  Original: 'オリジナル',
  'Original (no conversion)': 'オリジナル (変換なし)',
  Output: '出力',
  'Output format': '出力形式',
  Overview: '概要',
  'PCI DSS': 'PCI DSS',
  PNG: 'PNG',
  'Pan and zoom preview. Use the scroll wheel to zoom, drag to pan. Keys: + or = zoom in, - zoom out, 0 reset.':
    'パンとズームのプレビューです。スクロールホイールでズーム、ドラッグでパンします。キー: + または = で拡大、- で縮小、0 でリセット。',
  'Partner "Sign in with your product"': 'パートナー向け「製品でサインイン」',
  Password: 'パスワード',
  'Password has been updated': 'パスワードを更新しました',
  'Password must include at least one lowercase letter (a-z)':
    'パスワードには小文字 (a-z) を少なくとも 1 文字含める必要があります',
  'Password must include at least one number (0-9)':
    'パスワードには数字 (0-9) を少なくとも 1 文字含める必要があります',
  'Password must include at least one symbol (non-alphanumeric character)':
    'パスワードには記号 (英数字以外) を少なくとも 1 文字含める必要があります',
  'Password must include at least one uppercase letter (A-Z)':
    'パスワードには大文字 (A-Z) を少なくとも 1 文字含める必要があります',
  Passwords: 'パスワード',
  'Paste key': 'キーを貼り付け',
  'Paste the URI below exactly and save. Mismatched URLs will cause sign-in to fail.':
    '以下の URI を正確に貼り付けて保存してください。URL が一致しないとサインインは失敗します。',
  PayPal: 'PayPal',
  'Payment environments typically require 8+ characters with mixed character types.':
    '決済環境では通常、文字種を混在させた 8 文字以上が必要です。',
  Pending: '保留中',
  'Pending upload': 'アップロード保留中',
  'Permanently delete this bucket and all its files. This action cannot be undone.':
    'このバケットとすべてのファイルを完全に削除します。この操作は元に戻せません。',
  'Permanently delete this file. This action cannot be undone.':
    'このファイルを完全に削除します。この操作は元に戻せません。',
  'Permanently delete this team from the project. This action cannot be undone.':
    'このチームをプロジェクトから完全に削除します。この操作は元に戻せません。',
  'Permanently delete this user from the project. This action cannot be undone.':
    'このユーザーをプロジェクトから完全に削除します。この操作は元に戻せません。',
  'Permission string': '権限文字列',
  Permissions: '権限',
  'Personal data': '個人データ',
  Phone: '電話番号',
  'Phone has been updated': '電話番号を更新しました',
  'Phone number': '電話番号',
  "Phone number must start with '+' and maximum of 15 digits.":
    "電話番号は '+' で始まり、最大 15 桁である必要があります。",
  'Phone unverified': '電話番号未確認',
  'Phone verified': '電話番号確認済み',
  'Picker or hex (no #). Up to 12 API chars. Clear to omit.':
    'ピッカーまたは hex (# なし)。API 文字数は最大 12。省略するにはクリアします。',
  'Plan limit:': 'プラン上限:',
  'Please select a locale': 'ロケールを選択してください',
  'Please select at least one file to upload':
    'アップロードするファイルを少なくとも 1 つ選択してください',
  Policies: 'ポリシー',
  'Policies navigation': 'ポリシーナビゲーション',
  'Policies section': 'ポリシーセクション',
  Popular: '人気',
  'Preferences have been updated': '設定を更新しました',
  Preset: 'プリセット',
  'Preset name': 'プリセット名',
  'Preset removed': 'プリセットを削除しました',
  'Preset saved': 'プリセットを保存しました',
  'Preset saved for team': 'チーム向けプリセットを保存しました',
  Presets: 'プリセット',
  'Presets adjust the fields below. Review and click Update to save.':
    'プリセットは以下の項目を調整します。確認して「更新」をクリックして保存してください。',
  Preview: 'プレビュー',
  'Preview URL copied': 'プレビュー URL をコピーしました',
  'Preview downloaded': 'プレビューをダウンロードしました',
  'Preview only. No account is created.':
    'プレビューのみです。アカウントは作成されません。',
  'Preview size unavailable · original':
    'プレビューサイズ取得不可 · オリジナル',
  'Previous page': '前のページ',
  Privacy: 'プライバシー',
  'Private key loaded. Upload another file or paste to replace.':
    '秘密鍵を読み込みました。別のファイルをアップロードするか、貼り付けて置き換えてください。',
  'Profile avatar · 128 × 128': 'プロフィールアバター · 128 × 128',
  Project: 'プロジェクト',
  'Project ID is required': 'プロジェクト ID は必須です',
  'Project endpoint and credentials for external tooling - in progress.':
    '外部ツール向けのプロジェクトエンドポイントと認証情報。準備中です。',
  'Project endpoint and credentials for rclone, Terraform, AWS CLI, and custom pipelines.':
    'rclone、Terraform、AWS CLI、カスタムパイプライン向けのプロジェクトエンドポイントと認証情報。',
  'Connect Appwrite Storage to rclone, AWS CLI, and custom pipelines with a project-scoped HTTPS endpoint and SigV4 signing.':
    'プロジェクト単位の HTTPS エンドポイントと SigV4 署名で、Appwrite Storage を rclone、AWS CLI、カスタムパイプラインに接続できます。',
  'Use your project ID as the access key and an API key with these Storage scopes as the secret:':
    'アクセスキーはプロジェクト ID、シークレットは次の Storage スコープを持つ API キー:',
  'API keys are only shown once at creation.':
    'API キーは作成時に一度だけ表示されます。',
  'Required Storage scopes:': '必要な Storage スコープ:',
  'An API key with buckets.read, buckets.write, files.read, and files.write scopes.':
    'buckets.read、buckets.write、files.read、files.write スコープを持つ API キー。',
  'S3 clients verify SigV4 signatures with your API key. The key must include all four Storage scopes above so clients can list buckets and read or write objects.':
    'S3 クライアントは API キーで SigV4 署名を検証します。バケットの一覧取得やオブジェクトの読み書きには、上記 4 つの Storage スコープすべてが必要です。',
  'Create S3 API key': 'S3 API キーを作成',
  'S3 Storage access': 'S3 Storage アクセス',
  'The AWS CLI cannot attach X-Appwrite-Api-Key. Use the same project ID and API key for SigV4 signing.':
    'AWS CLI では X-Appwrite-Api-Key を付与できません。SigV4 署名には同じプロジェクト ID と API キーを使用してください。',
  'Project name': 'プロジェクト名',
  Provider: 'プロバイダー',
  'Provider ID': 'プロバイダー ID',
  'Provider ID, identifier, and name are required for push targets':
    'プッシュターゲットにはプロバイダー ID、識別子、名前が必要です',
  'Provider Type': 'プロバイダータイプ',
  Public: '公開',
  'Public clients': 'パブリッククライアント',
  Push: 'プッシュ',
  Quality: '品質',
  'Quality & format': '品質と形式',
  'Quality & format reset': '品質と形式をリセット',
  Read: '読み取り',
  'Read permission for': '読み取り権限:',
  'Redirect URI': 'リダイレクト URI',
  'Redirect URIs': 'リダイレクト URI',
  'Redirect URL': 'リダイレクト URL',
  Redo: 'やり直す',
  'Refresh token TTL': 'リフレッシュトークン TTL',
  'Regenerate phone number': '電話番号を再生成',
  'Regenerate verification code': '確認コードを再生成',
  "Register a client that can authenticate users through this project's OAuth2 server.":
    'このプロジェクトの OAuth2 サーバー経由でユーザー認証できるクライアントを登録します。',
  'Register this callback URL in the':
    'このコールバック URL を次に登録してください:',
  'Reject sign-ups and email updates from free providers such as Gmail, Yahoo, and Outlook. Useful when seats should tie to a work organization. Applies at sign-up and email change only - not to existing sessions.':
    'Gmail、Yahoo、Outlook などの無料プロバイダーからのサインアップとメール更新を拒否します。シートを勤務先組織に紐づけたい場合に有効です。適用されるのはサインアップ時とメール変更時のみで、既存セッションには影響しません。',
  'Reject sign-ups and email updates that use corporate or organization-managed domains. Useful when your project should only accept personal email addresses.':
    '企業または組織管理ドメインを使ったサインアップとメール更新を拒否します。プロジェクトで個人メールアドレスのみ受け付けたい場合に有効です。',
  'Reject sign-ups and email updates that use disposable or temporary inbox providers (e.g. Mailinator). Appwrite validates each address against a provider database maintained by the Appwrite team, built from public blocklists and other trusted online sources, and refreshed on a regular cadence.':
    '使い捨てまたは一時的な受信箱プロバイダー (例: Mailinator) を使ったサインアップとメール更新を拒否します。Appwrite は、公開ブロックリストや信頼できるオンラインソースから構築され、定期的に更新される Appwrite チーム管理のプロバイダーデータベースを使って各アドレスを検証します。', // pragma: allowlist secret
  'Reject sign-ups and email updates that use subaddresses, tags, or other provider-specific variations of the same inbox (e.g. user+folder@outlook.com, user+tag@yahoo.com).':
    '同じ受信箱のサブアドレス、タグ、またはプロバイダー固有の表記ゆれ (例: user+folder@outlook.com、user+tag@yahoo.com) を使ったサインアップとメール更新を拒否します。',
  Remove: '削除',
  'Remove authenticator': '認証アプリを削除',
  'Remove from team': 'チームから削除',
  'Remove metadata from uploaded images':
    'アップロードされた画像からメタデータを削除',
  "Remove metadata such as location, device, and capture time from images uploaded to this bucket. The color profile and orientation are kept. For file size above 20MB metadata is not removed even if it's enabled. This change will only apply to new files uploaded after the update.":
    'このバケットにアップロードされる画像から、位置情報、デバイス、撮影日時などのメタデータを削除します。カラープロファイルと向きは保持されます。20MB を超えるファイルは有効でもメタデータは削除されません。この変更は更新後にアップロードされる新しいファイルにのみ適用されます。',
  'Remove mock phone number': 'モック電話番号を削除',
  'Remove private key': '秘密鍵を削除',
  'Remove this membership. The user will lose access to this team. This action cannot be undone.':
    'このメンバーシップを削除します。ユーザーはこのチームへのアクセスを失います。この操作は元に戻せません。',
  'Replace file': 'ファイルを置換',
  'Reply to': '返信先',
  'Require PKCE': 'PKCE を必須にする',
  'Required character types': '必須文字種',
  Reset: 'リセット',
  'Reset Password': 'パスワードをリセット',
  'Reset all': 'すべてリセット',
  'Reset email template?': 'メールテンプレートをリセットしますか?',
  'Reset pan and zoom': 'パンとズームをリセット',
  'Reset quality and format': '品質と形式をリセット',
  'Reset size and crop': 'サイズとクロップをリセット',
  'Reset style and effects': 'スタイルと効果をリセット',
  'Reset to default': 'デフォルトにリセット',
  Resize: 'サイズ変更',
  'Resize file table and preview': 'ファイルテーブルとプレビューをサイズ変更',
  'Resize from': 'ここからサイズ変更',
  'Restrict file uploads to specific file extensions. Maximum of 100 extensions are allowed, each 64 characters long. Leave empty to allow all.':
    'ファイルアップロードを特定の拡張子に制限します。拡張子は最大 100 個まで、各 64 文字まで指定できます。空欄の場合はすべて許可されます。',
  'Review and upload in the dialog that opens next.':
    '次に開くダイアログで確認してアップロードしてください。',
  'Revoke session': 'セッションを取り消し',
  Role: 'ロール',
  Roles: 'ロール',
  'Roles are used to manage access permissions.':
    'ロールはアクセス権限の管理に使用されます。',
  'Rotate: drag in a circle, or use Left and Right arrow keys. Shift with arrows rotates 15 degrees.':
    '回転: 円を描くようにドラッグするか、左右矢印キーを使用します。矢印キーと Shift で 15 度ずつ回転します。',
  'Rotation (degrees)': '回転 (度)',
  'S3-compatible access': 'S3 互換アクセス',
  'SDK example': 'SDK 例',
  'SMTP required': 'SMTP が必要',
  'SMTP server required': 'SMTP サーバーが必要',
  Salesforce: 'Salesforce',
  Sat: '土',
  'Save current parameters': '現在のパラメーターを保存',
  'Save preset': 'プリセットを保存',
  'Saved to your account. Team presets require owner or developer access.':
    'アカウントに保存しました。チームプリセットにはオーナーまたは開発者のアクセス権が必要です。',
  Scopes: 'スコープ',
  'Search OAuth2 server...': 'OAuth2 サーバーを検索...',
  'Search buckets...': 'バケットを検索…',
  'Search files...': 'ファイルを検索...',
  'Search languages...': '言語を検索...',
  'Search members...': 'メンバーを検索...',
  'Search policies...': 'ポリシーを検索...',
  'Search providers...': 'プロバイダーを検索...',
  'Search teams by name or ID...': '名前または ID でチームを検索...',
  'Search teams...': 'チームを検索...',
  'Search templates...': 'テンプレートを検索...',
  'Search users by name, email, or ID...':
    '名前、メール、ID でユーザーを検索...',
  'Search users...': 'ユーザーを検索...',
  Seconds: '秒',
  Security: 'セキュリティ',
  'Security has been updated': 'セキュリティを更新しました',
  'See whether your current settings meet widely used password guidance. Stricter policies than a standard still count as compliant.':
    '現在の設定が広く使われるパスワードガイダンスを満たしているか確認できます。標準より厳しいポリシーも準拠として扱われます。',
  'Select Teams': 'チームを選択',
  'Select Users': 'ユーザーを選択',
  'Select a .p8 file downloaded from Apple Developer.':
    'Apple Developer からダウンロードした .p8 ファイルを選択してください。',
  'Select a bucket': 'バケットを選択',
  'Select a row in the table to view preview and metadata, or use Create file in the header to upload.':
    '表の行を選択してプレビューとメタデータを表示するか、ヘッダーの「ファイルを作成」からアップロードしてください。',
  'Select a team': 'チームを選択',
  'Select a team and assign roles for this user.':
    'チームを選択し、このユーザーにロールを割り当ててください。',
  'Select a user': 'ユーザーを選択',
  'Select algorithm': 'アルゴリズムを選択',
  'Select an existing user and assign team roles.':
    '既存ユーザーを選択してチームロールを割り当ててください。',
  'Select bucket': 'バケットを選択',
  'Select language...': '言語を選択...',
  'Select teams': 'チームを選択',
  'Select template...': 'テンプレートを選択...',
  'Select users': 'ユーザーを選択',
  'Send a recovery email to users that forget their password.':
    'パスワードを忘れたユーザーにリカバリーメールを送信します。',
  'Send a two-factor authentication email to a user.':
    'ユーザーに二要素認証メールを送信します。',
  'Send a verification email to users that sign in with their email and password.':
    'メールとパスワードでサインインするユーザーに確認メールを送信します。',
  'Send an email to users that sign in with a magic URL.':
    'Magic URL でサインインするユーザーにメールを送信します。',
  'Send an email to users that sign in with an email OTP.':
    'Email OTP でサインインするユーザーにメールを送信します。',
  'Send an email to users when a new session is created.':
    '新しいセッションが作成されたときにユーザーへメールを送信します。',
  'Send an invitation email to become a member of your project.':
    'プロジェクトメンバーになるための招待メールを送信します。',
  'Sender email': '送信者メール',
  'Sender name': '送信者名',
  'Server status': 'サーバーステータス',
  'Server status has been updated.': 'サーバーステータスを更新しました。',
  'Server-side apps that store a': '次を保存するサーバーサイドアプリ:',
  'Session Alert': 'セッションアラート',
  'Session alerts': 'セッションアラート',
  'Session has been deleted': 'セッションを削除しました',
  'Session length': 'セッション長',
  'Session length cannot exceed 365 days (1 year)':
    'セッション長は 365 日 (1 年) を超えられません',
  Sessions: 'セッション',
  'Sessions limit': 'セッション上限',
  'Sessions limit has been updated': 'セッション上限を更新しました',
  'Set an authorization URL below, then click Update.':
    '下の認可 URL を設定してから「更新」をクリックしてください。',
  'Set authorization, token, and user info URLs manually only when your provider does not expose a well-known metadata URL.':
    'プロバイダーが well-known メタデータ URL を公開していない場合にのみ、認可、トークン、ユーザー情報 URL を手動で設定してください。',
  'Set minimum length and character requirements for user passwords. Rules apply when users sign up, reset their password, or change their password through your app. Existing passwords stay valid until the user sets a new one. Password updates from the Appwrite console also validate against this policy.':
    'ユーザーパスワードの最小長と文字要件を設定します。ルールは、ユーザーのサインアップ、パスワードリセット、アプリ経由のパスワード変更時に適用されます。既存パスワードは、ユーザーが新しいものを設定するまで有効です。Appwrite コンソールからのパスワード更新もこのポリシーで検証されます。', // pragma: allowlist secret
  'Set the locale using': '次を使用してロケールを設定:',
  'Set the maximum file size allowed.':
    '許可する最大ファイルサイズを設定します。',
  'Set the maximum number of passwords saved per user. Enabling this option prevents users from reusing recent passwords by comparing the new password with their password history.':
    'ユーザーごとに保存するパスワード履歴の最大数を設定します。このオプションを有効にすると、新しいパスワードを履歴と比較して最近のパスワード再利用を防止します。',
  "Set to 0 to use the server's maximum limit":
    'サーバーの最大上限を使うには 0 を設定します',
  'Set up SMTP server': 'SMTP サーバーを設定',
  'Set up SMTP to reset email templates':
    'メールテンプレートをリセットするため SMTP を設定',
  'Set up an SMTP server to edit the message body':
    'メッセージ本文を編集するには SMTP サーバーを設定してください',
  Settings: '設定',
  'Share the discovery URL with integrators. Point your consent screen at the authorization URL.':
    'discovery URL を連携先に共有してください。同意画面は認可 URL を向くように設定します。',
  'Show password': 'パスワードを表示',
  'Sign out all users': 'すべてのユーザーをサインアウト',
  'Single-page app': 'シングルページアプリ',
  Size: 'サイズ',
  'Size & crop': 'サイズとクロップ',
  'Size & crop reset': 'サイズとクロップをリセット',
  'Skipped file:': 'スキップしたファイル:',
  'Skipped files:': 'スキップしたファイル:',
  Slack: 'Slack',
  'Social preview · 1200 × 630': 'ソーシャルプレビュー · 1200 × 630',
  'Social providers': 'OAuth プロバイダー',
  "Sorry, we couldn't find": '見つかりませんでした:',
  'Sort buckets': 'バケットを並び替え',
  'Sort by attribute and direction': '属性と方向で並び替え',
  Spotify: 'Spotify',
  'Standard requires lowercase letters': '標準では小文字が必要です',
  'Standard requires numbers': '標準では数字が必要です',
  'Standard requires symbols': '標準では記号が必要です',
  'Standard requires uppercase letters': '標準では大文字が必要です',
  Status: 'ステータス',
  Storage: 'ストレージ',
  Strength: '強度',
  Strong: '強い',
  'Style & effects': 'スタイルと効果',
  'Style & effects reset': 'スタイルと効果をリセット',
  Subject: '件名',
  'Submit a PR': 'PR を送信',
  'Successfully deleted': '削除しました',
  'Suggested:': '推奨:',
  Sun: '日',
  'Symbols (non-alphanumeric)': '記号 (英数字以外)',
  Target: 'ターゲット',
  'Target ID': 'ターゲット ID',
  'Target has been created': 'ターゲットを作成しました',
  Targets: 'ターゲット',
  Team: 'チーム',
  'Team ID': 'チーム ID',
  'Team ID:': 'チーム ID:',
  'Team ID is required': 'チーム ID は必須です',
  'Team Invites': 'チーム招待',
  'Team created successfully': 'チームを作成しました',
  'Team deleted': 'チームを削除しました',
  'Team deleted successfully': 'チームを削除しました',
  'Team name': 'チーム名',
  'Team name is required': 'チーム名は必須です',
  'Team not found': 'チームが見つかりません',
  'Membership not found': 'メンバーシップが見つかりません',
  'Target not found': 'ターゲットが見つかりません',
  'Team presets are available when the project belongs to an organization.':
    'プロジェクトが組織に属している場合、チームプリセットを利用できます。',
  Teams: 'チーム',
  Templates: 'テンプレート',
  'Test a password against the settings on the left before you save. This preview uses the same rules as Appwrite auth validation.':
    '保存前に左側の設定でパスワードをテストしてください。このプレビューは Appwrite 認証検証と同じルールを使用します。', // pragma: allowlist secret
  'The app binary is the client. PKCE is required because the secret cannot be protected.':
    'アプリバイナリ自体がクライアントです。シークレットを保護できないため PKCE が必須です。',
  'The preview reflects opacity when the output format supports transparency.':
    '出力形式が透明度をサポートしている場合、プレビューに不透明度が反映されます。',
  'This action cannot be undone.': 'この操作は元に戻せません。',
  'This bucket is disabled and not accessible to end users through the API. Console actions remain available.':
    'このバケットは無効で、API 経由でエンドユーザーはアクセスできません。コンソール操作は引き続き利用できます。',
  'This password does not meet your policy.':
    'このパスワードはポリシーを満たしていません。',
  'This password meets your current policy settings.':
    'このパスワードは現在のポリシー設定を満たしています。',
  'This provider can be used for new sessions':
    'このプロバイダーは新しいセッションで使用できます',
  'This provider is turned off for this project':
    'このプロバイダーはこのプロジェクトで無効です',
  "This token doesn't expire. Be cautious when sharing links.":
    'このトークンは期限切れになりません。リンク共有には注意してください。',
  'This user cannot impersonate others':
    'このユーザーは他ユーザーになりすませません',
  "This user doesn't have any active sessions at the moment.":
    'このユーザーには現在アクティブなセッションがありません。',
  'This user is not a member of any teams.':
    'このユーザーはどのチームにも所属していません。',
  'This user may impersonate others in this project':
    'このユーザーはこのプロジェクト内で他ユーザーになりすまし可能です',
  'This video could not be played inline. Try Open preview or Download.':
    'この動画はインライン再生できませんでした。「プレビューを開く」または「ダウンロード」を試してください。',
  'This will immediately sign out every user in the project by invalidating all their active sessions. Users can sign in again afterwards, and API keys are not affected.':
    'これにより、プロジェクト内のすべてのユーザーのアクティブなセッションを無効化し、即座にサインアウトさせます。ユーザーは後から再度サインインできます。API キーには影響しません。',
  'This will permanently delete the bucket and all its files. This action cannot be undone.':
    'これによりバケットとすべてのファイルが完全に削除されます。この操作は元に戻せません。',
  Thu: '木',
  'Time period': '期間',
  Today: '今日',
  'Toggled personal data checks for passwords':
    'パスワードの個人データチェックを切り替えました',
  Token: 'トークン',
  'Token actions': 'トークン操作',
  'Token has been created': 'トークンを作成しました',
  'Token has been deleted': 'トークンを削除しました',
  'Token lifetimes': 'トークン有効期間',
  'Token lifetimes have been updated.': 'トークン有効期間を更新しました。',
  Tokens: 'トークン',
  'Total active days:': '合計アクティブ日数:',
  'Total sessions:': '合計セッション数:',
  Transform: '変換',
  'Transform image': '画像を変換',
  'Try a different search.': '別の検索を試してください。',
  'Try a password...': 'パスワードを試す...',
  'Try adjusting or clearing filters. You can also drop files anywhere here to upload new ones.':
    'フィルターを調整またはクリアしてみてください。ここならどこにファイルをドロップしても新規アップロードできます。',
  'Try adjusting your search': '検索条件を調整してください',
  Tue: '火',
  Twitter: 'Twitter',
  Type: 'タイプ',
  'Type and press Enter or comma to add extensions':
    '入力して Enter またはカンマで拡張子を追加',
  'Type and press Enter or comma to add labels':
    '入力して Enter またはカンマでラベルを追加',
  'Type the bucket name to confirm': '確認のためバケット名を入力',
  URL: 'URL アドレス',
  'URL of the OpenID Provider metadata document (/.well-known/openid-configuration). Appwrite loads authorization, token, and userinfo endpoints from the JSON response.':
    'OpenID Provider メタデータドキュメント (/.well-known/openid-configuration) の URL。Appwrite は JSON レスポンスから認可、トークン、userinfo の各エンドポイントを読み込みます。', // pragma: allowlist secret
  'Unblock Account': 'アカウントのブロックを解除',
  Undo: '元に戻す',
  Unit: '単位',
  Unknown: '不明',
  'Unknown device': '不明なデバイス',
  'Unknown error': '不明なエラー',
  Unlimited: '無制限',
  Unverified: '未確認',
  'Unverify Email': 'メール確認を解除',
  'Unverify Phone': '電話確認を解除',
  Update: '更新',
  'Update email': 'メールを更新',
  'Update labels': 'ラベルを更新',
  'Update membership': 'メンバーシップを更新',
  'Update name': '名前を更新',
  'Update password': 'パスワードを更新',
  'Update permission for': '権限を更新:',
  'Update phone': '電話番号を更新',
  'Update preferences': '設定を更新',
  'Update team preferences as key-value pairs.':
    'チーム設定をキーと値のペアで更新します。',
  'Update template': 'テンプレートを更新',
  "Update the team's display name.": 'チームの表示名を更新します。',
  "Update the user's display name.": 'ユーザーの表示名を更新します。',
  "Update the user's email address.": 'ユーザーのメールアドレスを更新します。',
  "Update the user's password.": 'ユーザーのパスワードを更新します。',
  "Update the user's phone number.": 'ユーザーの電話番号を更新します。',
  'Update user preferences as key-value pairs.':
    'ユーザー設定をキーと値のペアで更新します。',
  "Update your bucket's display name. This will be visible to all organization members.":
    'バケットの表示名を更新します。これは組織内のすべてのメンバーに表示されます。',
  Updated: '更新日時',
  'Updated (newest first)': '更新日時 (新しい順)',
  'Updated (oldest first)': '更新日時 (古い順)',
  'Updated deny aliased emails policy':
    'エイリアスメール拒否ポリシーを更新しました',
  'Updated deny corporate emails policy':
    '企業メール拒否ポリシーを更新しました',
  'Updated deny disposable emails policy':
    '使い捨てメール拒否ポリシーを更新しました',
  'Updated deny free emails policy': '無料メール拒否ポリシーを更新しました',
  'Updated password dictionary check.':
    'パスワード辞書チェックを更新しました。',
  'Updated password history limit.': 'パスワード履歴上限を更新しました。',
  'Updated password strength requirements': 'パスワード強度要件を更新しました',
  'Updated privacy': 'プライバシーを更新しました',
  'Updated project users limit successfully':
    'プロジェクトのユーザー上限を更新しました',
  'Updated session alerts.': 'セッションアラートを更新しました。',
  'Updated session invalidation check.':
    'セッション無効化チェックを更新しました。',
  'Updated session length successfully': 'セッション長を更新しました',
  Upgrade: 'アップグレード',
  'Upload a new .p8 file to replace the current key':
    '現在のキーを置き換える新しい .p8 ファイルをアップロード',
  'Upload file': 'ファイルをアップロード',
  'Upload files to this bucket.':
    'このバケットにファイルをアップロードします。',
  'Upload operations': 'アップロード操作',
  'Upload progress': 'アップロード進行状況',
  'Upload your first file to this bucket':
    'このバケットに最初のファイルをアップロード',
  'Uppercase letters (A-Z)': '大文字 (A-Z)',
  'Use arrow keys to nudge; Alt for larger steps. Hold Shift with corner handles to keep aspect. Pointer drag with Shift locks aspect.':
    '矢印キーで微調整できます。Alt で大きく移動します。コーナーハンドル操作中に Shift を押すと比率を維持します。ポインタードラッグ中に Shift でも比率固定されます。',
  'Use custom target ID': 'カスタムターゲット ID を使用',
  'Use format': '形式を使用',
  'Use the field labels below as they appear in the provider dashboard when entering client credentials.':
    'クライアント認証情報を入力する際は、プロバイダーダッシュボードに表示される項目名に合わせて以下のラベルを使用してください。',
  'Use the token-based URL below to access this file securely.':
    'このファイルへ安全にアクセスするには、以下のトークン付き URL を使用してください。',
  'Use these variables in your message to insert dynamic content. Click a variable to insert it at the cursor in the subject or message, or to copy it.':
    'メッセージ内でこれらの変数を使うと動的コンテンツを挿入できます。変数をクリックすると、件名またはメッセージのカーソル位置に挿入されます。挿入先がない場合はコピーされます。',
  User: 'ユーザー',
  'User ID': 'ユーザー ID',
  'User ID:': 'ユーザー ID:',
  'User ID is required': 'ユーザー ID は必須です',
  'User created successfully': 'ユーザーを作成しました',
  'User deleted': 'ユーザーを削除しました',
  'User deleted successfully': 'ユーザーを削除しました',
  'User has connected an authenticator app for two-factor authentication.':
    'ユーザーは二要素認証用の認証アプリを接続しています。',
  'Identities link this user to accounts they sign in with elsewhere, such as an OAuth2 provider or an LDAP directory.':
    'ID 連携は、OAuth2 プロバイダーや LDAP ディレクトリなど、このユーザーが他の場所でサインインに使うアカウントとの関連付けです。',
  'User impersonation': 'ユーザーなりすまし',
  'User impersonation has been disabled for this account':
    'このアカウントのユーザーなりすましを無効にしました',
  'User impersonation has been enabled for this account':
    'このアカウントのユーザーなりすましを有効にしました',
  'User labels have been updated': 'ユーザーラベルを更新しました',
  'User name': 'ユーザー名',
  'User not found': 'ユーザーが見つかりません',
  'User targets': 'ユーザーターゲット',
  'User targets include emails, phone numbers, and devices with your app installed. These targets can subscribe to a topic and receive messages published to it.':
    'ユーザーターゲットには、メール、電話番号、アプリがインストールされたデバイスが含まれます。これらのターゲットはトピックを購読し、公開されたメッセージを受信できます。', // pragma: allowlist secret
  Users: 'ユーザー',
  'Users limit': 'ユーザー上限',
  'Using templates in your app': 'アプリでテンプレートを使う',
  'Validate password': 'パスワードを検証',
  Value: '値',
  Verification: '確認',
  'Verification code': '確認コード',
  Verified: '確認済み',
  'Verify Email': 'メールを確認',
  'Verify Phone': '電話番号を確認',
  'Video preview:': '動画プレビュー:',
  View: '表示',
  'View and manage the selected storage file':
    '選択したストレージファイルを表示・管理',
  'View token': 'トークンを表示',
  WebP: 'WebP',
  Wed: '水',
  Weeks: '週',
  "When enabled, this user may use the Appwrite client SDK's impersonation support in your app: you designate which other project user a session should run as, and the SDK applies that context on outgoing requests so the API treats each call like it came from the impersonated user - permissions, data access, and limits follow that identity.":
    '有効にすると、このユーザーはアプリ内で Appwrite クライアント SDK のなりすまし機能を使用できます。セッションをどのプロジェクトユーザーとして実行するかを指定すると、SDK はそのコンテキストを送信リクエストに適用し、API は各呼び出しをなりすまし対象ユーザーからのものとして扱います。権限、データアクセス、各種上限はその ID に従います。', // pragma: allowlist secret
  'When file security is enabled, users can access a file if they have':
    'ファイルセキュリティが有効な場合、ユーザーがファイルにアクセスするには、',
  Why: '理由',
  'Width (px)': '幅 (px)',
  Write: '書き込み',
  'Write permission for': '書き込み権限:',
  Yesterday: '昨日',
  "You don't have permission to create buckets.":
    'バケットを作成する権限がありません。',
  "You don't have permission to create teams.":
    'チームを作成する権限がありません。',
  "You don't have permission to create users.":
    'ユーザーを作成する権限がありません。',
  "You don't have permission to perform this action.":
    'この操作を実行する権限がありません。',
  "You don't have permission to remove team presets.":
    'チームプリセットを削除する権限がありません。',
  "You don't have permission to save team presets.":
    'チームプリセットを保存する権限がありません。',
  "You don't have permission to update OAuth2 server settings.":
    'OAuth2 サーバー設定を更新する権限がありません。',
  'You have not saved any presets yet. Use':
    'まだプリセットを保存していません。次を使用:',
  'Your API is the OAuth client; mobile or SPA apps get a session without holding secrets.':
    'あなたの API が OAuth クライアントです。モバイルや SPA アプリはシークレットを保持せずにセッションを取得します。',
  'Your consent screen URL. Users are redirected here during authorization.':
    '同意画面の URL です。認可中にユーザーはここへリダイレクトされます。',
  'Zoom in': '拡大',
  'Zoom out': '縮小',
  'all sessions of': '次のすべてのセッション:',
  'always require bucket-level permissions, regardless of file security settings.':
    'ファイルセキュリティ設定に関係なく、常にバケットレベルの権限が必要です。',
  'and more.': 'など。',
  "application in the provider's developer console.":
    'プロバイダーの開発者コンソールのアプリケーション。',
  'below to store your current transform parameters.':
    '以下を使って現在の変換パラメーターを保存します。',
  'below.': '以下。',
  blocked: 'ブロック済み',
  'either file permissions or bucket permissions':
    'ファイル権限またはバケット権限のいずれかがあれば十分です',
  buckets: 'バケット',
  characters: '文字',
  'characters.': '文字。',
  'chunks uploaded': 'チャンクをアップロード済み',
  'color picker': 'カラーピッカー',
  'column width': '列幅',
  compliant: '準拠',
  connected: '接続済み',
  days: '日',
  'developer console so OAuth sign-in can return to this project.':
    'OAuth サインインがこのプロジェクトに戻れるよう、開発者コンソールに設定してください。',
  disabled: '無効',
  'e.g., premium, admin, moderator': '例: premium, admin, moderator',
  'email has been unverified': 'メール確認を解除しました',
  'email has been verified': 'メールを確認しました',
  enabled: '有効',
  fictional: '架空',
  file: 'ファイル',
  'file selected': 'ファイルを選択済み',
  files: 'ファイル',
  'files allowed': '許可ファイル数',
  'files selected': 'ファイルを選択済み',
  'for your plan': 'あなたのプランの',
  'for your plan.': 'あなたのプランの。',
  'from execute list': '実行リストから',
  gap: '間隔',
  gaps: '不足',
  'has been blocked': 'をブロックしました',
  'has been created': 'を作成しました',
  'has been deleted': 'を削除しました',
  'has been unblocked': 'のブロックを解除しました',
  'has been updated': 'を更新しました',
  hours: '時間',
  'in SDKs or the': 'SDK または次の',
  'is not available on this server.': 'はこのサーバーでは利用できません。',
  member: 'メンバー',
  'member selected': 'メンバーを選択済み',
  members: 'メンバー',
  'members deleted successfully': 'メンバーを削除しました',
  'members selected': 'メンバーを選択済み',
  'merges saved parameters into your current transform. You can use Undo afterward. Continue?':
    '保存済みパラメーターを現在の変換にマージします。後で「元に戻す」を使えます。続行しますか?',
  minutes: '分',
  months: 'か月',
  'numbers to simulate phone verification when testing demo accounts for submitting your application to the App Store or Google Play.':
    'App Store または Google Play に提出するデモアカウントのテスト時に、電話番号確認をシミュレートする番号です。',
  of: 'の',
  'of original': 'オリジナルの',
  'only if they have bucket permissions': 'バケット権限がある場合のみ',
  'openid, profile, email, and phone are always included. Add up to':
    'openid、profile、email、phone は常に含まれます。追加できるのは最大',
  or: 'または',
  passwords: 'パスワード',
  permissions: '権限',
  'phone has been unverified': '電話番号確認を解除しました',
  'phone has been verified': '電話番号を確認しました',
  policies: 'ポリシー',
  'privately.': '非公開で。',
  'scopes total, each up to': '個のスコープまで。各スコープは最大',
  seconds: '秒',
  'session on': '次のセッション:',
  sessions: 'セッション',
  'sessions on': '次のセッション:',
  team: 'チーム',
  'team selected': 'チームを選択済み',
  teams: 'チーム',
  'teams deleted successfully': 'チームを削除しました',
  'teams selected': 'チームを選択済み',
  templates: 'テンプレート',
  'this member': 'このメンバー',
  'this preset': 'このプリセット',
  'this project': 'このプロジェクト',
  'this team': 'このチーム',
  'this user': 'このユーザー',
  'File permissions grant extra access on top of bucket permissions, they are not required in addition to them.':
    'ファイル権限はバケット権限に追加のアクセスを付与するものであり、バケット権限と併せて必要になるわけではありません。',
  'to customize your email templates.':
    'メールテンプレートをカスタマイズするには。',
  "to increase the limit. Set to 0 to use your plan's maximum limit":
    'して上限を引き上げてください。プランの最大上限を使うには 0 を設定します',
  'to make it available to end users.':
    'エンドユーザーが利用できるようにするには。',
  tokens: 'トークン',
  unverified: '未確認',
  'updates your transform parameters. You can use Undo afterward. Continue?':
    '変換パラメーターを更新します。後で「元に戻す」を使えます。続行しますか?',
  user: 'ユーザー',
  'user selected': 'ユーザーを選択済み',
  users: 'ユーザー',
  'users deleted successfully': 'ユーザーを削除しました',
  'users selected': 'ユーザーを選択済み',
  verified: '確認済み',
  'verified email': '確認済みメール',
  'verified phone': '確認済み電話番号',
  weeks: '週',
  years: '年',
  'A new client secret is created for this app so the value can be filled in securely.':
    'このアプリ用に新しいクライアントシークレットを作成し、値を安全に入力できるようにします。',
  'Create an Appwrite app or choose an existing one from your organization. We register the redirect URI and fill client ID and secret for you.':
    'Appwrite アプリを作成するか、組織内の既存アプリを選択してください。リダイレクト URI を登録し、クライアント ID とシークレットを自動入力します。',
  'Create and fill credentials': '作成して認証情報を入力',
  'Create or select an Appwrite app to fill credentials, or enter client ID and secret manually.':
    'Appwrite アプリを作成または選択して認証情報を入力するか、クライアント ID とシークレットを手動で入力してください。',
  'Failed to create Appwrite app': 'Appwrite アプリの作成に失敗しました',
  'Failed to use selected Appwrite app':
    '選択した Appwrite アプリの利用に失敗しました',
  'My project sign-in': 'マイプロジェクトのサインイン',
  'No Appwrite apps in this organization yet. Create one from the Create app tab.':
    'この組織にはまだ Appwrite アプリがありません。作成タブからアプリを作成してください。',
  'OAuth app for Sign in with Appwrite on this project.':
    'このプロジェクトの Sign in with Appwrite 用 OAuth アプリ。',
  'OAuth secret was created but the plaintext value was empty':
    'OAuth シークレットは作成されましたが、平文の値が空でした',
  'Organization app': '組織アプリ',
  'Organization context is required to create or select an Appwrite app. Enter client ID and secret manually below.':
    'Appwrite アプリを作成または選択するには組織コンテキストが必要です。下でクライアント ID とシークレットを手動入力してください。',
  'Quick setup': 'クイックセットアップ',
  'Quick setup registers this callback URL on your Appwrite app automatically. Verify it matches if you configure credentials manually.':
    'クイックセットアップはこのコールバック URL を Appwrite アプリに自動登録します。手動で認証情報を設定する場合は一致を確認してください。',
  'Select an app': 'アプリを選択',
  'Select app': 'アプリを選択',
  'Sign in with Appwrite': 'Appwrite でサインイン',
  'Use app and fill credentials': 'アプリを使って認証情報を入力',

  'AI prompt': 'AI プロンプト',
  'Sign-in with': 'サインイン（',
  prompt: '）プロンプト',
  'Copy SVG': 'SVG をコピー',
  'Download SVG': 'SVG をダウンロード',
  'Download PNG': 'PNG をダウンロード',
  'Client SDK': 'クライアント SDK',
  Web: 'Web',
  Flutter: 'Flutter',
  'React Native': 'React Native',
  Android: 'Android',
  Hide: '非表示',
  'Copy a ready-made prompt for your coding agent to add this provider sign-in button to your app.':
    'このプロバイダーのサインインボタンをアプリに追加するための、コーディングエージェント向けの完成プロンプトをコピーします。',
  'Failed to copy provider icon': 'プロバイダーアイコンのコピーに失敗しました',
  'Includes project ID, endpoint, provider ID, and the icon SVG when available.':
    'プロジェクト ID、エンドポイント、プロバイダー ID、および可能な場合はアイコン SVG を含みます。',
  'Provider icon': 'プロバイダーアイコン',
  'Provider icon SVG': 'プロバイダーアイコン SVG',

  'Copy or download this provider icon to use on your OAuth sign-in button.':
    'OAuth サインインボタンで使うための、このプロバイダーのアイコンをコピーまたはダウンロードします。',
  'Failed to download provider icon':
    'プロバイダーアイコンのダウンロードに失敗しました',
  'Provider icon downloaded': 'プロバイダーアイコンをダウンロードしました',

  'View prompt': 'プロンプトを表示',

  // Breached (pwned) password policy and per-user breach check result
  'Breached passwords': '漏洩したパスワード',
  'Check every password your users sign up, sign in, or reset with against the Have I Been Pwned breach database and record the result on the user. Only the first five characters of the password hash are ever shared.':
    'ユーザーが登録、サインイン、リセットに使用するすべてのパスワードを Have I Been Pwned の漏洩データベースと照合し、結果をユーザーに記録します。共有されるのはパスワードハッシュの先頭5文字のみです。',
  'Check passwords against known data breaches':
    '既知のデータ漏洩とパスワードを照合する',
  'Reject breached passwords': '漏洩したパスワードを拒否',
  'A password found in a known breach cannot be set when a user signs up or changes their password.':
    '既知の漏洩で見つかったパスワードは、ユーザーの登録時やパスワード変更時に設定できません。',
  'Block sign-in with a breached password':
    '漏洩したパスワードでのサインインをブロック',
  'Users whose password appears in a known breach cannot sign in until they reset it.':
    'パスワードが既知の漏洩に含まれるユーザーは、リセットするまでサインインできません。',
  'Updated breached password policy': '漏洩パスワードポリシーを更新しました',
  'Failed to update breached password policy':
    '漏洩パスワードポリシーの更新に失敗しました',
  'Password found in a known data breach':
    'パスワードが既知のデータ漏洩で見つかりました',
  'Password not found in known data breaches':
    'パスワードは既知のデータ漏洩では見つかりませんでした',
  'Password not checked against known data breaches':
    'パスワードは既知のデータ漏洩と照合されていません',
  'breached password': '漏洩したパスワード',

  // Periodic password change (rotation) policy
  'Periodic password change': 'パスワードの定期変更',
  'Require users to set a new password once the one they have reaches the maximum age. An email/password sign-in with a password past that age is refused until the user resets it through password recovery. Sign-ins with other methods are not affected.':
    '使用中のパスワードが最大有効期間に達したユーザーに、新しいパスワードの設定を求めます。その期間を過ぎたパスワードでのメール/パスワードによるサインインは、ユーザーがパスワードリカバリーでリセットするまで拒否されます。他の方法でのサインインには影響しません。',
  'Require a periodic password change': 'パスワードの定期変更を必須にする',
  'Maximum password age': 'パスワードの最大有効期間',
  'Between 1 day and 10 years': '1日から10年の間',
  'Minimum is 1 day': '最小は1日です',
  'Maximum is 10 years': '最大は10年です',
  'Updated periodic password change policy':
    'パスワード定期変更ポリシーを更新しました',
  'Failed to update periodic password change policy':
    'パスワード定期変更ポリシーの更新に失敗しました',

  // Passkey relying party policy and auth method
  Passkey: 'パスキー',
  Passkeys: 'パスキー',
  'Relying party': 'Relying Party',
  'Passkeys are bound to the domain of your app. Users can only sign in with a passkey once a relying party ID and at least one origin are set, and the Passkey auth method is enabled.':
    'パスキーはアプリのドメインに紐付けられます。Relying Party ID と 1 つ以上のオリジンが設定され、パスキー認証方法が有効になっている場合にのみ、ユーザーはパスキーでサインインできます。',
  'Relying party ID': 'Relying Party ID',
  'The domain of the app where users sign in, not your Appwrite endpoint. Use localhost for local development.':
    'ユーザーがサインインするアプリのドメインです（Appwrite エンドポイントではありません）。ローカル開発では localhost を使用してください。',
  'Allowed origins': '許可されたオリジン',
  'The exact origins your app is served from, on the relying party ID or one of its subdomains.':
    'アプリが配信される正確なオリジンです。Relying Party ID またはそのサブドメイン上である必要があります。',
  'Origin URL': 'オリジン URL',
  'This origin is already in the list.':
    'このオリジンはすでにリストにあります。',
  'The relying party ID must be a domain, not an IP address.':
    'Relying Party ID は IP アドレスではなくドメインである必要があります。',
  'Add origin': 'オリジンを追加',
  'Remove origin': 'オリジンを削除',
  'Enter a domain without a scheme or path, like example.com.':
    'example.com のように、スキームやパスを含まないドメインを入力してください。',
  'The relying party ID must be lowercase.':
    'Relying Party ID は小文字である必要があります。',
  'The relying party ID cannot include a port.':
    'Relying Party ID にポートを含めることはできません。',
  'Enter a domain like example.com, or localhost.':
    'example.com のようなドメイン、または localhost を入力してください。',
  'Enter a full origin, like https://example.com.':
    'https://example.com のような完全なオリジンを入力してください。',
  'Origins must use https://, or http:// on localhost.':
    'オリジンは https:// を使用する必要があります（localhost では http:// も可）。',
  'Origins cannot include credentials.':
    'オリジンに認証情報を含めることはできません。',
  'Origins cannot include a path, query or fragment.':
    'オリジンにパス、クエリ、フラグメントを含めることはできません。',
  'Origins must be on the relying party ID or one of its subdomains.':
    'オリジンは Relying Party ID またはそのサブドメイン上にある必要があります。',
  'Updated passkey settings': 'パスキー設定を更新しました',
  'Passkey auth method': 'パスキー認証方法',
  'The Passkey auth method is enabled. Without a relying party ID and at least one origin, users cannot sign in with a passkey.':
    'パスキー認証方法が有効になっています。Relying Party ID と 1 つ以上のオリジンがないと、ユーザーはパスキーでサインインできません。',
  'Failed to update passkey settings': 'パスキー設定の更新に失敗しました',
  'Set a relying party ID and origins in passkey policies to enable.':
    '有効にするには、パスキーポリシーで Relying Party ID とオリジンを設定してください。',
  'QR code': 'QR コード',
  'Passkey policies': 'パスキーポリシー',
  'Membership policies': 'メンバーシップポリシー',
  '1 to 30 minutes. Default: 10 minutes when empty.':
    '1 分から 30 分まで。デフォルト: 空欄の場合 10 分。',
  '6 to 12 characters, excluding the separator. Default: 8 when empty.':
    '6 文字から 12 文字まで (区切り文字を除く)。デフォルト: 空欄の場合 8 文字。',
  'Add a type and press Enter': 'タイプを追加して Enter を押してください',
  'Add installation scope and press Enter':
    'インストールスコープを追加して Enter を押してください',
  Alphabetic: '英字のみ',
  Alphanumeric: '英数字',
  Numeric: '数字のみ',
  'App installation settings have been updated.':
    'アプリのインストール設定を更新しました。',
  'App installations': 'アプリのインストール',
  'Apps can be installed on teams in this project to act on their behalf. Choose which scopes an installed app may request and how long installation access tokens live.':
    'アプリはこのプロジェクトのチームにインストールして、チームに代わって動作させることができます。インストールされたアプリが要求できるスコープと、インストールアクセストークンの有効期間を選択します。',
  'Authorization details types': 'authorization details のタイプ',
  'Default scopes': 'デフォルトスコープ',
  'Device authorization endpoint': 'デバイス認可エンドポイント',
  'Device code lifetime': 'デバイスコードの有効期間',
  'Device code lifetime must be between 1 and 30 minutes.':
    'デバイスコードの有効期間は 1 分から 30 分の間で指定してください。',
  'Device flow settings have been updated.':
    'デバイスフローの設定を更新しました。',
  'Digits only. Best for numeric keypads and TV remotes.':
    '数字のみ。テンキーやテレビのリモコンに最適です。',
  'Dynamic client registration endpoint': '動的クライアント登録エンドポイント',
  'End session endpoint': 'セッション終了エンドポイント',
  'Endpoints from the discovery document. Most OAuth libraries only need the discovery URL.':
    'ディスカバリードキュメントに記載されたエンドポイントです。ほとんどの OAuth ライブラリはディスカバリー URL だけで動作します。',
  'Granted when an authorization request omits the scope parameter. Leave empty to require clients to request scopes explicitly.':
    '認可リクエストで scope パラメーターが省略された場合に付与されます。空欄にすると、クライアントはスコープを明示的に要求する必要があります。',
  'Installation access token TTL': 'インストールアクセストークンの TTL',
  'Installation redirect URL': 'インストール後のリダイレクト URL',
  'Installation scopes': 'インストールスコープ',
  'Installation settings': 'インストール設定',
  'Installation token lifetime must be between 1 minute and 1 year.':
    'インストールトークンの有効期間は 1 分から 1 年の間で指定してください。',
  'Lets TVs, CLIs, and other input-constrained clients sign in with a short code. Each app must also have Device flow enabled.':
    'テレビや CLI など入力が制限されたクライアントが、短いコードでサインインできるようにします。各アプリ側でもデバイスフローを有効にする必要があります。',
  'Letters and digits. Highest entropy per character.':
    '英字と数字。1 文字あたりのエントロピーが最も高くなります。',
  'Letters only.': '英字のみ。',
  'Managed by Appwrite': 'Appwrite が管理',
  'No installation scopes are configured for this project. Configure them on the Server tab first.':
    'このプロジェクトにはインストールスコープが設定されていません。先にサーバータブで設定してください。',
  'OAuth authorization server metadata URL': 'OAuth 認可サーバーメタデータ URL',
  'OAuth2 app not found': 'OAuth2 アプリが見つかりません',
  'Official apps are maintained by Appwrite and cannot be changed here.':
    '公式アプリは Appwrite が管理しているため、ここでは変更できません。',
  'Optional. Users land here after creating or updating an installation.':
    '任意。インストールの作成または更新後にユーザーが移動するページです。',
  'Page in your app where users enter the code shown on the device. Leave empty to keep the device authorization grant off.':
    'デバイスに表示されたコードをユーザーが入力する、アプリ内のページです。空欄にするとデバイス認可グラントは無効のままになります。',
  'Pushed authorization request endpoint':
    'プッシュ型認可リクエスト (PAR) エンドポイント',
  'Requires device flow': 'デバイスフローが必要',
  'Scopes an app may request when it is installed on a team. Leave empty to disallow installations.':
    'チームにインストールされたときにアプリが要求できるスコープです。空欄にするとインストールできません。',
  'Set a verification URL on the Server tab to enable the device authorization grant.':
    'デバイス認可グラントを有効にするには、サーバータブで検証 URL を設定してください。',
  'Some granted scopes are no longer allowed by the project and will be removed on update:':
    '付与済みのスコープの一部はプロジェクトで許可されなくなったため、更新時に削除されます:',
  'Teams in this project can install the app to let it act on their behalf with the scopes below.':
    'このプロジェクトのチームはアプリをインストールして、以下のスコープでチームに代わって動作させることができます。',
  'Token lifetimes must be between 1 minute and 1 year.':
    'トークンの有効期間は 1 分から 1 年の間で指定してください。',
  'Types accepted in RFC 9396 authorization_details requests. Leave empty to reject rich authorization requests.':
    'RFC 9396 の authorization_details リクエストで受け付けるタイプです。空欄にすると、リッチ認可リクエストは拒否されます。',
  'Up to 100 authorization details types are allowed, each 128 characters or fewer.':
    'authorization details のタイプは最大 100 件、各 128 文字以内です。',
  'Up to 100 installation scopes are allowed, each 128 characters or fewer.':
    'インストールスコープは最大 100 件、各 128 文字以内です。',
  'Up to 100 scopes are allowed, each 128 characters or fewer.':
    'スコープは最大 100 件、各 128 文字以内です。',
  'User code format': 'ユーザーコードの形式',
  'User code length': 'ユーザーコードの長さ',
  'User code length must be between 6 and 12 characters.':
    'ユーザーコードの長さは 6 文字から 12 文字の間で指定してください。',
  'Verification URL': '検証 URL',
  'openid, profile, email, and phone are always included. Add up to 100 scopes in total, each up to 128 characters.':
    'openid、profile、email、phone は常に含まれます。合計 100 件まで、各 128 文字以内のスコープを追加できます。',
  'Could not load installation scopes. Existing scopes are kept.':
    'インストールスコープを読み込めませんでした。既存のスコープはそのまま保持されます。',
  'Create your first user': '最初のユーザーを作成',
  'Sign users up from your app with the Appwrite SDKs, or create one here to test your auth flows.':
    'Appwrite SDK を使ってアプリからユーザーを登録するか、ここでユーザーを作成して認証フローをテストできます。',
  'Choose sign-in methods': 'サインイン方法を選択',
  'Turn on email and password, magic URL, phone, or anonymous sign-in.':
    'メールとパスワード、Magic URL、電話番号、匿名サインインを有効にできます。',
  'Connect OAuth providers': 'OAuth プロバイダーを接続',
  'Let people sign in with Google, GitHub, Apple, and more.':
    'Google、GitHub、Apple などでサインインできるようにします。',
  'Set security policies': 'セキュリティポリシーを設定',
  'Control session length, password rules, and limits for your users.':
    'セッションの長さ、パスワードルール、ユーザーの上限を管理します。',
  'Create your first team': '最初のチームを作成',
  'Teams let groups of users share access to your data. Use them for multi-tenancy, workspaces, organizations, or any shared space in your app.':
    'チームを使うと、ユーザーのグループでデータへのアクセスを共有できます。Multi-tenancy、ワークスペース、組織など、アプリ内の共有スペースに利用できます。',
  'Group users who share access, like a workspace or an organization in your app.':
    'ワークスペースや組織など、アクセスを共有するユーザーをまとめます。',
  'Invite members': 'メンバーを招待',
  'Add users by email and give them roles such as owner or editor.':
    'メールアドレスでユーザーを追加し、オーナーや編集者などのロールを付与します。',
  'Grant access': 'アクセスを付与',
  'Use team roles in permissions on rows, files, and functions.':
    '行、ファイル、Functions の権限にチームのロールを使用します。',
  'Store images, videos, documents, and any other files. Control who can access them and serve them anywhere.':
    '画像、動画、ドキュメントなど、あらゆるファイルを保存できます。アクセスできるユーザーを管理し、どこからでも配信できます。',
  'Each bucket has its own permissions, size limit, and allowed file types.':
    'バケットごとに権限、サイズ上限、許可するファイル形式を設定できます。',
  'Upload from the console or from your app with the SDKs. Large files upload in chunks.':
    'コンソールから、または SDK を使ってアプリからアップロードします。大きなファイルは分割してアップロードされます。',
  'Transform images': '画像を変換',
  'Resize, crop, and convert images on the fly with preview URLs.':
    'プレビュー URL を使って、画像のサイズ変更、切り抜き、形式変換をその場で行えます。',
  'Register the client': 'クライアントを登録する',
  'Name the app, add its redirect URIs, and create a secret for server-side clients.':
    'アプリに名前を付けてリダイレクト URI を追加し、サーバーサイドのクライアント用にシークレットを作成します。',
  'Send users to authorize': 'ユーザーを認可に誘導する',
  'Users sign in with this project and approve the scopes the client asks for on a branded consent screen.':
    'ユーザーはこのプロジェクトでサインインし、ブランド付きの同意画面でクライアントが要求するスコープを承認します。',
  'Exchange the code': 'コードを交換する',
  'The client trades the authorization code for tokens and reads the signed-in user from the userinfo endpoint.':
    'クライアントは認可コードをトークンと交換し、userinfo エンドポイントからサインイン中のユーザー情報を取得します。',
  'Let other apps sign in with your project':
    '他のアプリからプロジェクトでサインイン',
  'Register OAuth2 clients so other products can let users connect with this project. To let your users connect their Appwrite account with your application, create an app under your organization instead.':
    'OAuth2 クライアントを登録すると、他のプロダクトでユーザーがこのプロジェクトと連携できるようになります。ユーザーの Appwrite アカウントをアプリケーションと連携させたい場合は、代わりに組織でアプリを作成してください。',
  Guests: 'ゲスト',
  'Deny guests': 'ゲストを拒否',
  'Require a session to subscribe to realtime channels. Guest connections that list channels are refused, and other guests must sign in before subscribing. Channels readable by any role stop updating for signed-out users. Applies to new subscriptions.':
    'リアルタイムチャネルの購読にセッションを必須にします。チャネルを指定したゲスト接続は拒否され、それ以外のゲストは購読する前にサインインする必要があります。任意のロールが読み取れるチャネルは、サインインしていないユーザーには更新されなくなります。新しい購読に適用されます。',
  'Updated deny realtime guests policy':
    'リアルタイムのゲスト拒否ポリシーを更新しました',
  'Failed to update deny realtime guests policy':
    'リアルタイムのゲスト拒否ポリシーの更新に失敗しました',

  // Project-wide security actions (force sign out, force password reset)
  'Security actions': 'セキュリティ操作',
  'Apply an action to every user in the project at once, for example when responding to a security incident.':
    'プロジェクト内のすべてのユーザーに一括で操作を適用します。セキュリティインシデントへの対応時などに使用します。',
  'Force password reset': '強制パスワードリセット',
  'Require every user to set a new password before they can sign in with email and password again. Existing sessions stay active, and users without a password are not affected.':
    'メールとパスワードで再度サインインする前に、すべてのユーザーに新しいパスワードの設定を求めます。既存のセッションは有効なままで、パスワードを持たないユーザーには影響しません。',
  'Reset all passwords': 'すべてのパスワードをリセット',
  'Every user will have to set a new password through password recovery before they can sign in with email and password again. Existing sessions stay active, so sign out all users as well if sessions may be compromised. This action cannot be undone.':
    'すべてのユーザーは、メールとパスワードで再度サインインする前に、パスワードリカバリーで新しいパスワードを設定する必要があります。既存のセッションは有効なままのため、セッションが侵害されている可能性がある場合は、すべてのユーザーのサインアウトもあわせて実行してください。この操作は元に戻せません。',
  'All users must now reset their password.':
    'すべてのユーザーはパスワードのリセットが必要になりました。',
  'Failed to reset passwords': 'パスワードのリセットに失敗しました',
  // Auth overview
  'The Free plan includes {count} monthly active users.':
    'Free プランには月間アクティブユーザー {count} 人が含まれます。',
  'Upgrade for more': 'アップグレードして上限を増やす',
  '1 social provider': 'OAuth プロバイダー 1 件',
  '{count} social providers': 'OAuth プロバイダー {count} 件',
  'Recent users': '最近のユーザー',
  'Users will appear here when they sign up':
    'ユーザーがサインアップするとここに表示されます',
  'Last sign-up': '最終サインアップ',
  '{enabled} of {total}': '{total} 件中 {enabled} 件',
  '{enabled} of {total} enabled': '{total} 件中 {enabled} 件が有効',
  'No social providers enabled': '有効な OAuth プロバイダーはありません',
  'Configure methods': '認証方法を設定',
  'Configure providers': 'OAuth プロバイダーを設定',
  'Configure policies': 'ポリシーを設定',
  'Sessions, passwords and limits': 'セッション、パスワード、上限',
  'No active users yet': 'アクティブユーザーはまだいません',
  "Couldn't load active users": 'アクティブユーザーを読み込めませんでした',
  'No sign-ups yet': 'サインアップはまだありません',
  "Couldn't load sign-ups": 'サインアップを読み込めませんでした',
  'sign-ups': 'サインアップ',
  second: '秒',
  // Single sign-on for a team of a project
  "Prove the domains this team owns. The team's identity providers sign in only users with an email on a verified domain.":
    'このチームが所有するドメインを証明します。チームの ID プロバイダーは、検証済みドメインのメールアドレスを持つユーザーのみをサインインさせます。',
  "Add the domain of your users' emails, then connect an identity provider so they sign in to your app with single sign-on.":
    'ユーザーのメールアドレスのドメインを追加してから ID プロバイダーを接続すると、ユーザーがシングルサインオンでアプリにサインインできます。',
  "Users with an email on it can no longer sign in through the team's identity providers. Users who already joined stay members.":
    'このドメインのメールアドレスを持つユーザーは、チームの ID プロバイダー経由でサインインできなくなります。参加済みのユーザーはメンバーのままです。',
  "Require SSO is on and this is the team's only verified domain: deleting it pauses Require SSO, and members keep the team's roles however they sign in.":
    'SSO の必須化が有効で、これがチームの唯一の検証済みドメインです。削除すると SSO の必須化が一時停止され、メンバーはどの方法でサインインしてもチームのロールを保持します。',
  "Prove this team owns this domain with a DNS record. The team's identity providers then sign in users with an email on it.":
    'DNS レコードで、このドメインがチームのものであることを証明します。その後、チームの ID プロバイダーはこのドメインのメールアドレスを持つユーザーをサインインさせます。',
  "Users on the team's verified domains sign in to your app through an identity provider, like Okta, Microsoft Entra ID, Google Workspace or Keycloak, and join the team with its roles.":
    'チームの検証済みドメインのユーザーは、Okta、Microsoft Entra ID、Google Workspace、Keycloak などの ID プロバイダー経由でアプリにサインインし、そのロールでチームに参加します。',
  "Connect an identity provider so users on the team's domains sign in to your app with single sign-on.":
    'ID プロバイダーを接続すると、チームのドメインのユーザーがシングルサインオンでアプリにサインインできます。',
  'Users can no longer sign in through it. Users who already joined stay members.':
    'このプロバイダーではサインインできなくなります。参加済みのユーザーはメンバーのままです。',
  "Require SSO is on and this is the team's only enabled identity provider: deleting it pauses Require SSO, and members keep the team's roles however they sign in.":
    'SSO の必須化が有効で、これがチームの唯一の有効な ID プロバイダーです。削除すると SSO の必須化が一時停止され、メンバーはどの方法でサインインしてもチームのロールを保持します。',
  'Your app can show this name when users choose how to sign in.':
    'ユーザーがサインイン方法を選ぶときに、アプリでこの名前を表示できます。',
  'Add at least one role.': 'ロールを1つ以上追加してください。',
  'Roles users get in this team when they sign in through this identity provider.':
    'この ID プロバイダー経由でサインインしたユーザーに、このチームで付与されるロールです。',
  'A role can be at most 36 characters.': 'ロールは最大 36 文字です。',
  'Use letters, numbers, periods, hyphens and underscores, starting with a letter or number.':
    '英字、数字、ピリオド、ハイフン、アンダースコアを使い、先頭は英字か数字にしてください。',
  "Members with an email on the team's verified domains keep their account, but get the team's roles only after signing in through one of its identity providers. Team owners keep their roles however they sign in, so a broken identity provider never locks the team out. Members on other domains are not affected.":
    'チームの検証済みドメインのメールアドレスを持つメンバーは、アカウントはそのままですが、チームの ID プロバイダーのいずれかでサインインした後にのみチームのロールを得られます。チームのオーナーはどの方法でサインインしてもロールを保持するため、ID プロバイダーに問題が起きてもチームから締め出されることはありません。他のドメインのメンバーには影響しません。',
  "Enabled - members on the team's verified domains get its roles only through single sign-on.":
    '有効 - チームの検証済みドメインのメンバーは、シングルサインオンでのみチームのロールを得られます。',
  "Disabled - members get the team's roles however they sign in.":
    '無効 - メンバーはどの方法でサインインしてもチームのロールを得られます。',
  "Members on the team's verified domains who signed in another way keep their account but lose the team's roles until they sign in through one of its identity providers. Their other teams are not affected. Team owners keep their roles, so a broken identity provider never locks the team out.":
    '別の方法でサインインしたチームの検証済みドメインのメンバーは、アカウントはそのままですが、チームの ID プロバイダーのいずれかでサインインするまでチームのロールを失います。他のチームには影響しません。チームのオーナーはロールを保持するため、ID プロバイダーに問題が起きてもチームから締め出されることはありません。',
  'Add sign-in to your app': 'アプリにサインインを追加',
  'Declare the API key':
    'API キーを宣言する',
  'SvelteKit reads it from the environment when the app starts. Put it in .env locally.':
    'SvelteKit はアプリの起動時に環境変数から読み込みます。ローカルでは .env に記述してください。',
  'Turn on desugaring':
    'desugaring を有効にする',
  'Android only: the Appwrite SDK needs core library desugaring, or the build fails.':
    'Android のみ: Appwrite SDK には core library desugaring が必要です。有効にしないとビルドが失敗します。',
  'Build settings':
    'ビルド設定',
  'People type their work email, sign in at their identity provider and come back signed in, as members of this team. Hand the setup to your AI tool, or follow the steps.':
    'ユーザーは仕事用のメールアドレスを入力し、ID プロバイダーでサインインして、このチームのメンバーとしてサインインした状態で戻ってきます。セットアップを AI ツールに任せるか、手順に沿って進めてください。',
  'Find the identity providers for an email':
    'メールアドレスの ID プロバイダーを調べる',
  'People type their work email. None found: offer your other sign-in methods. Several: let them choose by name.':
    'ユーザーが仕事用のメールアドレスを入力します。見つからない場合は他のサインイン方法を案内し、複数ある場合は名前で選んでもらいます。',
  'Send the browser to the chosen one':
    '選んだプロバイダーへブラウザーを送る',
  'With a fresh random state, so your app only accepts sign-ins it started.':
    '毎回新しいランダムな state を付けて、アプリが自分で開始したサインインだけを受け付けるようにします。',
  'Create the session when it comes back':
    '戻ってきたらセッションを作成する',
  'The success URL gets userId, secret and state. Check the state, then trade the rest for the session.':
    'success URL には userId、secret、state が付きます。state を確認してから、残りをセッションに交換します。',
  'Handle the callback scheme':
    'コールバックスキームを処理する',
  'Android only: let flutter_web_auth_2 receive the callback. iOS needs nothing.':
    'Android のみ: flutter_web_auth_2 がコールバックを受け取れるようにします。iOS では不要です。',
  'Register the scheme so the system hands the callback back to the app.':
    'システムがコールバックをアプリに返せるように、スキームを登録します。',
  'The Custom Tab hands the callback to this activity.':
    'Custom Tab はコールバックをこのアクティビティに渡します。',
  'Find providers':
    'プロバイダーを調べる',
  'Create session':
    'セッションを作成',
  'Callback scheme':
    'コールバックスキーム',
  "Add your site as a Web platform of this project first: Appwrite only sends people back to its platforms' hostnames, and localhost.":
    'まずサイトをこのプロジェクトの Web プラットフォームとして追加してください。Appwrite が戻り先にするのは、プラットフォームのホスト名と localhost だけです。',
  'The server trades the token for the session with an API key that has the sessions.write scope, then keeps the session in its own cookie.':
    'サーバーは sessions.write スコープを持つ API キーでトークンをセッションに交換し、そのセッションを自身の Cookie に保存します。',
  'The sign-in opens in a system browser sheet and comes back to the appwrite-callback scheme, which every app of this project may use.':
    'サインインはシステムのブラウザーシートで開き、このプロジェクトのすべてのアプリが使える appwrite-callback スキームに戻ります。',
  'ASWebAuthenticationSession catches the appwrite-callback scheme itself, so there is nothing to register in Info.plist.':
    'ASWebAuthenticationSession が appwrite-callback スキームを自分で受け取るため、Info.plist に登録するものはありません。',
  'The sign-in opens in a Custom Tab and comes back to an activity that handles the appwrite-callback scheme.':
    'サインインは Custom Tab で開き、appwrite-callback スキームを処理するアクティビティに戻ります。',
  'Any language works: two requests and one browser redirect. With an API key, the session response includes its secret for your own cookie.':
    'どの言語でも使えます。リクエスト 2 つとブラウザーのリダイレクト 1 つだけです。API キーを使うと、セッションのレスポンスに自分の Cookie 用の secret が含まれます。',
  'Installation':
    'インストール',
  'Add to your app':
    'アプリに追加',
  'Select step':
    'ステップを選択',
  'Users can sign in through this identity provider.':
    'ユーザーはこの ID プロバイダーでサインインできます。',
  '{name} policies':
    '{name}のポリシー',
  'Subject ID':
    'サブジェクト ID',

  // Force one user to reset their password
  'Require this user to set a new password before they can sign in with email and password again. Users without a password are not affected.':
    'メールとパスワードで再度サインインする前に、このユーザーに新しいパスワードの設定を求めます。パスワードを持たないユーザーには影響しません。',
  'The current password will stop working for sign-in until the user sets a new one through password recovery. No email is sent. This action cannot be undone.':
    'ユーザーがパスワードリカバリーで新しいパスワードを設定するまで、現在のパスワードではサインインできなくなります。メールは送信されません。この操作は元に戻せません。',
  'Sign out of all sessions': 'すべてのセッションからサインアウト',
  'Recommended if the account may be compromised. Otherwise, existing sessions stay active.':
    'アカウントが侵害された可能性がある場合に推奨します。オフの場合、既存のセッションは有効なままです。',
  'The user was signed out and must now reset their password.':
    'ユーザーはサインアウトされ、パスワードのリセットが必要になりました。',
  'The user must now reset their password.': 'ユーザーはパスワードのリセットが必要になりました。',
  'The user must now reset their password, but could not be signed out. Try again.':
    'ユーザーはパスワードのリセットが必要になりましたが、サインアウトできませんでした。もう一度お試しください。',
  'Failed to force a password reset': 'パスワードの強制リセットに失敗しました',

  // Notices beside roles with wide permissions
  'Anyone can update and delete':
    '誰でも更新・削除可能',
  'Anyone can update':
    '誰でも更新可能',
  'Anyone can delete':
    '誰でも削除可能',
  'Anyone can create':
    '誰でも作成可能',
  'Anyone can read':
    '誰でも読み取り可能',
  'Anyone can execute':
    '誰でも実行可能',
  'Users can update and delete':
    'ユーザーが更新・削除可能',
  'Users can update':
    'ユーザーが更新可能',
  'Users can delete':
    'ユーザーが削除可能',
  'No account is needed. This works for open, shared data, such as a public demo. To limit it, give access to specific users or teams instead.':
    'アカウントは不要です。公開デモのような、オープンな共有データに適しています。制限するには、特定のユーザーまたはチームにだけアクセス権を付与してください。',
  'No account is needed. This works for public forms and uploads. Expect some spam, and keep an eye on your usage.':
    'アカウントは不要です。公開フォームやアップロードに適しています。スパムが届くことも想定し、使用量に注意してください。',
  'No account is needed. This works for public content, such as posts and images. Avoid it for personal or private data.':
    'アカウントは不要です。投稿や画像などの公開コンテンツに適しています。個人データや非公開データには使わないでください。',
  "No account is needed. Requests to the function's domain rely on this. To limit who can run it, check each request inside the function.":
    'アカウントは不要です。関数のドメインへのリクエストにはこの権限が必要です。実行できるユーザーを制限するには、関数内で各リクエストを確認してください。',
  'This includes people who sign up later, and covers data that other users created. To limit it, give access to specific users or teams instead.':
    '今後登録するユーザーも含まれ、他のユーザーが作成したデータも対象になります。制限するには、特定のユーザーまたはチームにだけアクセス権を付与してください。',
}
