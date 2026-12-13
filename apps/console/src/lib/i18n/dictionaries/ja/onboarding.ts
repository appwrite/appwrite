/**
 * Japanese translations for the new-account onboarding flow (/onboarding).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaOnboardingDictionary: Record<string, string> = {
  // Frame
  'Final step': '最終ステップ',
  'Step {current} of {total}': 'ステップ {current}/{total}',
  "You're all set. Happy building!":
    '準備が整いました。さっそく開発を始めましょう。',

  // Step 1: community
  'Welcome to Appwrite': 'Appwrite へようこそ',
  'Join the developers building with Appwrite: get help, follow launches, and help more people find us.':
    'Appwrite で開発する仲間に加わりましょう。サポートを受けたり、最新リリースを追ったり、Appwrite をより多くの人に広めたりできます。',
  'Your account is ready to build on.': 'アカウントの準備ができました。',
  '{amount} credits added': '{amount} のクレジット追加済み',
  '+{amount} credits': '+{amount} のクレジット',
  'Earn {amount} in credits for each, up to {total}.':
    'それぞれ {amount} のクレジット、最大 {total} を獲得できます。',
  '{earned} of {total} in credits earned.':
    '{total} 中 {earned} のクレジットを獲得しました。',
  'Credits are added to your organization and apply when you upgrade to Pro. They stay valid for 6 months.':
    'クレジットは組織に追加され、Pro にアップグレードすると適用されます。有効期間は 6 か月です。',
  '{amount} added': '{amount} 追加済み',
  '{amount} pending': '{amount} 保留中',
  '{amount} in credits added': '{amount} のクレジットを追加しました',
  '{amount} in credits pending': '{amount} のクレジットが保留中',
  'They are in your organization, ready for when you upgrade.':
    '組織に追加済みで、アップグレード時に使えます。',
  '{done} of {total} done': '{total} 件中 {done} 件完了',
  'Sign in to Appwrite from your agent over MCP.':
    'エージェントから MCP で Appwrite にサインインします。',
  'Make your first API request': '最初の API リクエストを送信',
  'From your app with an SDK, or from your agent with a prompt.':
    'アプリから SDK で、またはエージェントからプロンプトで送信します。',
  'Added to your organization as soon as each step happens.':
    '各ステップが完了するとすぐに組織に追加されます。',
  'Both happen on the last step, once your project is ready.':
    'どちらもプロジェクトの準備ができた後、最終ステップで行います。',
  'Join {count} developers who starred the open source code.':
    'オープンソースのコードにスターを付けた {count} 人の開発者に加わりましょう。',
  Star: 'スターする',
  Starred: 'スター済み',
  'Get help and meet {count} developers building with Appwrite.':
    'サポートを受けながら、Appwrite で開発する {count} 人の開発者とつながれます。',
  Join: '参加する',
  'Follow us on X': 'X でフォロー',
  'Launches, tips, and product news for {count} followers.':
    '{count} 人のフォロワーに、リリース情報、ヒント、製品ニュースをお届けしています。',
  Follow: 'フォローする',
  Following: 'フォロー中',
  'Follow us on LinkedIn': 'LinkedIn でフォロー',
  'Company news, events, and open roles.':
    '会社のニュース、イベント、募集中の職種をお届けしています。',
  'Subscribe on YouTube': 'YouTube でチャンネル登録',
  'Tutorials, launches, and demos for {count} subscribers.':
    '{count} 人の登録者に、チュートリアル、リリース、デモをお届けしています。',
  Subscribe: '登録する',
  Subscribed: '登録済み',

  // Step 2: source
  'How did you first hear about us?': 'Appwrite を最初に知ったきっかけは？',
  'Help us understand how developers discover Appwrite.':
    '開発者が Appwrite を知るきっかけを把握するためにご協力ください。',
  'Pick an option to continue': '続けるには、いずれかを選んでください',
  'Search engine (Google, Bing)': '検索エンジン（Google、Bing）',
  'AI assistant (ChatGPT, Claude, Perplexity)':
    'AI アシスタント（ChatGPT、Claude、Perplexity）',
  'Coding agent (Claude Code, Codex, Grok Build)':
    'コーディングエージェント（Claude Code、Codex、Grok Build）',
  'Blog, docs, or tutorial': 'ブログ、ドキュメント、チュートリアル',
  'Social media (X, LinkedIn, Reddit)':
    'ソーシャルメディア（X、LinkedIn、Reddit）',
  YouTube: 'YouTube',
  'Friend or colleague': '友人や同僚',
  'Event or hackathon': 'イベントやハッカソン',
  'An ad': '広告',
  'Please specify': '具体的に入力',
  'What did you ask it? Paste your prompt if you have it (optional).':
    '何を質問しましたか？ プロンプトが手元にあれば貼り付けてください（任意）。',
  'e.g. best open source backend for a Next.js app with auth and a database':
    '例: 認証とデータベースがある Next.js アプリに最適なオープンソースのバックエンド',
  'Your prompt': 'プロンプト',

  // Step 3: role
  'Who are you building for?': '誰のために開発していますか？',
  'Pick the closest fit so we can tailor examples and docs to your work.':
    '最も近いものを選ぶと、サンプルやドキュメントをあなたの仕事に合わせてご案内します。',
  'Pick the closest fit to continue':
    '続けるには、最も近いものを選んでください',
  'My own projects': '自分のプロジェクト',
  'A startup': 'スタートアップ',
  'An established company': '既存の企業',
  'Clients (agency or freelance)': 'クライアント（制作会社・フリーランス）',
  'School or a course': '学校・講座',
  'What are you building?': '何を開発していますか？',
  'Pick all that apply.': '当てはまるものをすべて選んでください。',
  'Pick what you are building to continue':
    '続けるには、開発しているものを選んでください',
  'SaaS or B2B product': 'SaaS・B2B プロダクト',
  'AI app or agent': 'AI アプリ・エージェント',
  'Internal tool or dashboard': '社内ツール・ダッシュボード',
  'Website or landing page': 'ウェブサイト・ランディングページ',
  'Online store or marketplace': 'オンラインストア・マーケットプレイス',
  'Social or chat app': 'ソーシャル・チャットアプリ',
  'Backend for an existing app': '既存アプリのバックエンド',
  'Something else': '上記以外',

  // Step 4: project
  'Choose a project': 'プロジェクトを選択',
  'Pick the project to connect.': '接続するプロジェクトを選んでください。',
  'Closest to you': '最寄り',
  'Pick the region closest to your users. You cannot move a project later.':
    'ユーザーに最も近いリージョンを選んでください。プロジェクトは後から移動できません。',
  'Included in every project': 'すべてのプロジェクトに含まれる機能',
  'Sessions, OAuth2, MFA, JWTs, and team roles':
    'セッション、OAuth2、MFA、JWT、チームロール',
  'Relational, document, vector, Postgres, and MySQL':
    'リレーショナル、ドキュメント、ベクトル、Postgres、MySQL',
  'WebSocket events for every change, plus presence':
    '変更ごとの WebSocket イベントとプレゼンス',
  'Resumable uploads and on-the-fly image transforms':
    '再開可能なアップロードとオンザフライの画像変換',
  'Transcoding to adaptive HLS, DASH, and CMAF':
    'アダプティブ HLS・DASH・CMAF へのトランスコード',
  'Containers triggered by HTTP, cron, events, or email':
    'HTTP、cron、イベント、メールで起動するコンテナ',
  'Email, SMS, and push with topics and scheduling':
    'トピックと予約配信に対応したメール、SMS、プッシュ',
  'SSR and static apps from Git, with branch previews':
    'Git からの SSR・静的アプリとブランチプレビュー',
  'Threshold alerts on any project usage metric':
    'プロジェクトの任意の使用量指標へのしきい値アラート',
  'Your role cannot create projects in this organization. Continue, then ask an owner to create one or to change your role.':
    '現在のロールでは、この組織でプロジェクトを作成できません。先に進み、オーナーにプロジェクトの作成かロールの変更を依頼してください。',

  // Step 5: connect
  'Connect Appwrite to your agent': 'Appwrite をエージェントに接続',
  'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites in {project}.':
    '{project} の認証、データベース、ストレージ、Functions、サイトに、コーディングエージェントやアプリから 1 つの接続でアクセスできます。',
  'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites.':
    '認証、データベース、ストレージ、Functions、サイトに、コーディングエージェントやアプリから 1 つの接続でアクセスできます。',
  'How will you build with Appwrite?': 'Appwrite でどのように開発しますか？',
  'Choose how you will build to continue':
    '続けるには、開発方法を選んでください',
  'With an AI agent': 'AI エージェントで',
  'Claude Code, Codex, Grok Build, and more':
    'Claude Code、Codex、Grok Build など',
  'With the SDKs and API': 'SDK と API で',
  'Web, mobile, and server SDKs, or REST':
    'Web、モバイル、サーバー向け SDK、または REST',
  'Connect via MCP': 'MCP で接続',
  'Connect your Appwrite account from your coding agent. It signs in with your browser, so there is no API key to manage.':
    'コーディングエージェントから Appwrite アカウントに接続します。ブラウザでサインインするため、API キーを管理する必要はありません。',
  'Waiting for your agent': 'エージェントの接続を待機中',
  'Waiting for your first request': '最初のリクエストを待機中',
  'Request received': 'リクエストを受信しました',
  'Install in {app}': '{app} にインストール',
  'Your first prompt': '最初のプロンプト',
  'Your project': 'プロジェクト情報',
  'Your API key': 'API キー',
  'No key yet. Create one to call the API from your server.':
    'まだキーがありません。サーバーから API を呼び出すには、キーを作成してください。',
  'Create a project first to get an API key.':
    'API キーを取得するには、まずプロジェクトを作成してください。',
  'Connect via CLI': 'CLI で接続',
  'Install the CLI, sign in with your browser, and link a folder to this project.':
    'CLI をインストールし、ブラウザでサインインして、フォルダをこのプロジェクトにリンクします。',
  'Choose your SDK': 'SDK を選択',
  'Pick what you build with. Everything below follows your choice.':
    '使用する技術を選んでください。以下の内容はすべて選択に合わせて表示されます。',
  'Your app connects to Appwrite with these two values.':
    'アプリはこの 2 つの値で Appwrite に接続します。',
  'Server SDKs use a key. Pick its scopes when you create it, and keep it out of client code.':
    'サーバー SDK はキーを使います。作成時にスコープを選び、クライアントコードには含めないでください。',
  'Your first request': '最初のリクエスト',
  'Run this to create your first database.':
    'これを実行して、最初のデータベースを作成します。',
  'Run this in your app to check that it reaches Appwrite.':
    'アプリでこれを実行して、Appwrite に届くことを確認します。',
  'Select an idea': 'アイデアを選択',
  'Paste one into your agent once it is connected. Each builds a complete app with Appwrite and puts it live.':
    'エージェントの接続後に、いずれかを貼り付けてください。どれも Appwrite で完成したアプリを作り、公開まで行います。',
  'Task board': 'タスクボード',
  'Photo feed': '写真フィード',
  'Team chat': 'チームチャット',
  'File sharing': 'ファイル共有',
  Blog: 'ブログ',
  Listings: '掲載一覧',
  'Build a team task board {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Teams to invite teammates, an Appwrite Databases table for tasks with To do, Doing, and Done columns, Appwrite Realtime so changes show up for everyone instantly, Appwrite Storage for file attachments, and an Appwrite Function that runs every night to archive tasks finished more than a week ago.{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}チーム用のタスクボードを作ってください。バックエンドには Appwrite だけを使ってください。メールでのサインアップとログインには Appwrite Auth、チームメイトの招待には Appwrite Teams、「未着手」「進行中」「完了」の列があるタスクには Appwrite Databases のテーブル、変更を全員に即時反映するには Appwrite Realtime、添付ファイルには Appwrite Storage、完了から 1 週間以上たったタスクを毎晩アーカイブするには Appwrite Function を使います。{analytics}{launch}',
  'Build a photo sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for photo uploads with resized previews, Appwrite Databases tables for posts and likes, Appwrite Realtime so new posts and likes appear instantly, and an Appwrite Function that runs every hour to rank trending posts by recent likes.{videos}{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}写真共有アプリを作ってください。バックエンドには Appwrite だけを使ってください。メールでのサインアップとログインには Appwrite Auth、縮小プレビュー付きの写真アップロードには Appwrite Storage、投稿といいねには Appwrite Databases のテーブル、新しい投稿といいねを即時表示するには Appwrite Realtime、最近のいいねで人気の投稿を毎時ランク付けするには Appwrite Function を使います。{videos}{analytics}{launch}',
  'Build a team chat app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Databases tables for channels and messages, Appwrite Realtime so messages arrive instantly, Appwrite Presences to show who is online and who is typing, Appwrite Storage for image attachments, and an Appwrite Function that posts a welcome message when someone joins a channel.{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}チームチャットアプリを作ってください。バックエンドには Appwrite だけを使ってください。メールでのサインアップとログインには Appwrite Auth、チャンネルとメッセージには Appwrite Databases のテーブル、メッセージを即時に届けるには Appwrite Realtime、オンライン中や入力中のメンバーを表示するには Appwrite Presences、画像の添付には Appwrite Storage、チャンネルに参加した人に歓迎メッセージを送るには Appwrite Function を使います。{analytics}{launch}',
  'Build a file sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for uploads with file previews, Appwrite Databases tables for folders and shares, share links that expire using Appwrite Storage file tokens, and an Appwrite Function that runs every night to remove expired shares.{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}ファイル共有アプリを作ってください。バックエンドには Appwrite だけを使ってください。メールでのサインアップとログインには Appwrite Auth、プレビュー付きのアップロードには Appwrite Storage、フォルダと共有には Appwrite Databases のテーブル、期限付きの共有リンクには Appwrite Storage のファイルトークン、期限切れの共有を毎晩削除するには Appwrite Function を使います。{analytics}{launch}',
  'Build a blog {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth so authors can sign up and log in, an Appwrite Databases table for posts with drafts and a publish date, Appwrite Storage for cover images with resized previews, and an Appwrite Function that runs every few minutes to publish scheduled posts on time.{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}ブログを作ってください。バックエンドには Appwrite だけを使ってください。著者のサインアップとログインには Appwrite Auth、下書きと公開日を持つ投稿には Appwrite Databases のテーブル、縮小プレビュー付きのカバー画像には Appwrite Storage、予約投稿を時間どおりに公開するために数分ごとに実行する Appwrite Function を使います。{analytics}{launch}',
  'Build a listings marketplace {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: an Appwrite Databases table for listings with search and filters by price and location, Appwrite Storage for listing photos with resized previews, Appwrite Auth so people can sign up and save favorites, and an Appwrite Function that seeds 20 sample listings so the app is not empty.{analytics} {launch}':
    'Appwrite プロジェクト「{projectName}」で、{platform}掲載型のマーケットプレイスを作ってください。バックエンドには Appwrite だけを使ってください。価格と場所で検索・絞り込みできる掲載には Appwrite Databases のテーブル、縮小プレビュー付きの掲載写真には Appwrite Storage、サインアップとお気に入りの保存には Appwrite Auth、アプリが空にならないようにサンプル掲載を 20 件追加するには Appwrite Function を使います。{analytics}{launch}',
  'with {framework}': '{framework} を使って',
  'for mobile with {framework}': '{framework} を使ってモバイル向けに',
  'for iOS with {framework}': '{framework} を使って iOS 向けに',
  'for Android with {framework}': '{framework} を使って Android 向けに',
  'with a framework of your choice': 'お好みのフレームワークを使って',
  'Deploy it on Appwrite Sites and send me the live URL.':
    'Appwrite Sites にデプロイして、公開 URL を送ってください。',
  'Deploy it on Appwrite Sites with server-side rendering and send me the live URL.':
    'サーバーサイドレンダリングで Appwrite Sites にデプロイして、公開 URL を送ってください。',
  'Run it in a simulator and tell me how to open it on my phone.':
    'シミュレーターで実行して、スマートフォンで開く方法を教えてください。',
  'Your framework': 'フレームワーク名',
  'Track visits, sign-ups, and new tasks with Appwrite Analytics.':
    '訪問数、サインアップ数、新しいタスク数を Appwrite Analytics で記録します。',
  'Track visits, sign-ups, posts, and likes with Appwrite Analytics.':
    '訪問数、サインアップ数、投稿数、いいね数を Appwrite Analytics で記録します。',
  'Track visits, sign-ups, and messages sent with Appwrite Analytics.':
    '訪問数、サインアップ数、送信メッセージ数を Appwrite Analytics で記録します。',
  'Track visits, sign-ups, uploads, and shares with Appwrite Analytics.':
    '訪問数、サインアップ数、アップロード数、共有数を Appwrite Analytics で記録します。',
  'Track visits, post reads, and sign-ups with Appwrite Analytics.':
    '訪問数、記事の閲覧数、サインアップ数を Appwrite Analytics で記録します。',
  'Track visits, listing views, and favorites with Appwrite Analytics.':
    '訪問数、掲載の閲覧数、お気に入り数を Appwrite Analytics で記録します。',
  'Let people post short videos too, streamed with Appwrite Videos.':
    '短い動画も投稿できるようにし、Appwrite Videos でストリーミングします。',
}
