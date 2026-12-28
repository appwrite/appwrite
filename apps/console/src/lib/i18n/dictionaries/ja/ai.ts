/**
 * Japanese translations for the AI product (generations list, create generation
 * drawer, generation details, the AI tab of the Connect dialog, providers with
 * their models and settings, the AI data policy).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaAIDictionary: Record<string, string> = {
  // AI: plan gate
  'AI is not part of your plan': 'ご利用のプランに AI は含まれていません',
  'Upgrade your plan to generate with AI models and bring your own providers.':
    'AI モデルで生成したり、独自のプロバイダーを追加したりするには、プランをアップグレードしてください。',

  // AI: overview
  'Recent generations': '最近の生成',
  '1 generation': '1 件の生成',
  '{count} generations': '{count} 件の生成',
  'No generations yet': '生成はまだありません',
  'Failed to load generations': '生成を読み込めませんでした',
  'Create one here to try a model, or from your app with an SDK.':
    'ここで作成してモデルを試すか、アプリから SDK で作成します。',
  'Models you can generate with': '生成に使えるモデル',
  '1 guardrail': '1 件のガードレール',
  '{count} guardrails': '{count} 件のガードレール',
  'Flag, redact or block secrets, personal data and words in text generations.':
    'テキスト生成に含まれるシークレット、個人データ、単語を検出、マスク、またはブロックします。',
  'View guardrails': 'ガードレールを表示',
  'Which models generations may use': '生成で使用できるモデルの条件',
  'Not allowed': '許可しない',
  'Any region': 'すべてのリージョン',
  'View data policy': 'データポリシーを表示',
  'One model name for many models': '複数のモデルを 1 つのモデル名で',
  'View router': 'ルーターを表示',
  'Generate from your app with an SDK': 'アプリから SDK で生成',
  'No model': 'モデルなし',
  'Top models': '上位のモデル',
  'Requests in the last 24 hours': '過去 24 時間のリクエスト',

  // AI: Connect dialog
  'SDK / Tool': 'SDK / ツール',
  'Non-streaming': '非ストリーミング',
  'Install the Java SDK': 'Java SDK のインストール',
  'Install the Rust SDK': 'Rust SDK のインストール',
  'Node.js. Other languages and the setup are in Connect.':
    'Node.js です。他の言語とセットアップは「接続」にあります。',

  // AI: generations list
  generations: '生成',
  '1 generation selected': '1 件の生成を選択中',
  '{count} generations selected': '{count} 件の生成を選択中',
  'Create generation': '新しい生成',
  "You don't have permission to create generations.":
    '生成を実行する権限がありません。',
  "You don't have permission to delete generations.":
    '生成を削除する権限がありません。',
  'Loading generations...': '生成を読み込んでいます...',
  'Failed to load generations. Please try again.':
    '生成を読み込めませんでした。もう一度お試しください。',
  'Generation ID': '生成 ID',
  'Generation retention': '生成の保持期間',
  'Your plan keeps generations for {retention}. After that they are deleted automatically. Files saved to Storage stay.':
    'ご利用のプランでは、生成の保持期間は {retention} です。保持期間を過ぎると自動的に削除されます。ストレージに保存されたファイルは残ります。',
  'Your plan keeps generations with no time limit. Files saved to Storage stay when a generation is deleted.':
    'ご利用のプランでは、生成は無期限に保持されます。生成を削除しても、ストレージに保存されたファイルは残ります。',
  '{seconds}s video': '{seconds} 秒の動画',
  '{usage} tokens': '{usage} トークン',

  // AI: delete generations
  'Delete generation': '生成を削除',
  'Delete generations': '生成を削除',
  'Generation deleted': '生成を削除しました',
  '{count} generations deleted': '{count} 件の生成を削除しました',
  'Failed to delete generation': '生成の削除に失敗しました',
  'Failed to delete generations': '生成の削除に失敗しました',
  'Are you sure you want to delete this generation? This action cannot be undone. A file it saved to Storage stays in its bucket.':
    'この生成を削除してもよろしいですか? この操作は元に戻せません。ストレージに保存されたファイルはバケットに残ります。',
  'Are you sure you want to delete {count} generations? This action cannot be undone. Files saved to Storage stay in their buckets.':
    '{count} 件の生成を削除してもよろしいですか? この操作は元に戻せません。ストレージに保存されたファイルはバケットに残ります。',

  // AI: empty state
  'Generate with AI': 'AI で生成',
  'Generate text, images, speech and video from your backend with one API key. Every request is logged here with its tokens, duration and status.':
    '1 つの API キーで、バックエンドからテキスト、画像、音声、動画を生成できます。すべてのリクエストが、トークン数、所要時間、ステータスとともにここに記録されます。',
  'Create an API key': 'API キーを作成',
  'Give a server API key the ai.generations.write scope. Appwrite models work right away, with no provider setup.':
    'サーバー用の API キーに ai.generations.write スコープを付与します。Appwrite のモデルは、プロバイダーを設定しなくてもすぐに使えます。',
  'Create a generation': '生成を実行',
  'Call ai.createTextGeneration() from a server SDK, or point any OpenAI-compatible tool at your project.':
    'サーバー SDK から ai.createTextGeneration() を呼び出すか、OpenAI 互換ツールの接続先をこのプロジェクトに設定します。',
  'Bring your own provider': '独自のプロバイダーを追加',
  'Add your OpenAI, Anthropic, Gemini or OpenRouter key and call its models as <providerId>/<model>.':
    'OpenAI、Anthropic、Gemini、OpenRouter のキーを追加すると、そのモデルを <providerId>/<model> の形式で呼び出せます。',

  // AI: cost and spend
  'By spend in the last 24 hours': '過去 24 時間の利用額順',
  "Couldn't load models": 'モデルを読み込めませんでした',
  Spend: '利用額',
  'Spend by model': 'モデル別の利用額',
  'No spend yet': '利用額はまだありません',
  "Couldn't load spend": '利用額を読み込めませんでした',
  'Average per request': 'リクエストあたりの平均',
  'Requests by status': 'ステータス別のリクエスト',
  'Requests by model': 'モデル別のリクエスト',
  '{count} requests': '{count} 件のリクエスト',
  'Cost and usage': 'コストと使用量',
  'Cost (USD)': 'コスト (USD)',
  'Billed by your provider': 'ご利用のプロバイダーが請求',
  "What requests to Appwrite's models cost during the selected period, in US dollars. Requests through your own providers are not included: they bill you directly.":
    '選択した期間に Appwrite のモデルへのリクエストにかかったコスト (米ドル)。ご自身のプロバイダー経由のリクエストは、プロバイダーが直接請求するため含まれません。',
  'What AI requests cost during the selected period, by the model they asked for.':
    '選択した期間の AI リクエストのコスト (モデル別)。',

  // AI: usage card
  'No output tokens yet': '出力トークンはまだありません',
  "Couldn't load output tokens": '出力トークンを読み込めませんでした',
  'No input tokens yet': '入力トークンはまだありません',
  "Couldn't load input tokens": '入力トークンを読み込めませんでした',
  '{share} cached': '{share} がキャッシュ',
  'Cached input': 'キャッシュ済み入力',
  Cached: 'キャッシュ済み',

  // AI: generation types, modes and statuses
  Speech: '音声',
  Streamed: 'ストリーミング',
  Repaired: '修復済み',
  Retried: '再試行済み',

  // AI: generation details
  'Generation details': '生成の詳細',
  'Failed to load generation': '生成を読み込めませんでした',
  'Time to first token': '最初のトークンまでの時間',
  'Finish reason': '終了理由',
  Voice: 'ボイス',
  Speed: '速度',
  'Output length': '出力の長さ',
  'Requested length': '指定した長さ',
  'Input characters': '入力文字数',
  'Cache read tokens': 'キャッシュ読み取りトークン',
  'Cache write tokens': 'キャッシュ書き込みトークン',
  'Reasoning tokens': '推論トークン',
  'Structured output': '構造化出力',
  'JSON repair': 'JSON の修復',
  'Extra model calls': '追加のモデル呼び出し',

  // AI: generation output
  Reasoning: '推論',
  'No content found.': 'コンテンツがありません。',
  'No reasoning found.': '推論がありません。',
  'No JSON found.': 'JSON がありません。',
  'No tool calls found.': 'ツール呼び出しがありません。',
  'The answer of a generation that is not async goes back to the caller and is not kept. Create it with async to read its output here later.':
    '非同期でない生成の回答は呼び出し元に返され、保持されません。あとでここで出力を確認するには、async を指定して実行してください。',
  'The output appears here when the generation completes.':
    '生成が完了すると、出力がここに表示されます。',
  'This generation has no output.': 'この生成には出力がありません。',
  'The file is saved to the bucket when the generation completes.':
    'ファイルは生成の完了時にバケットに保存されます。',
  'This generation saved no file.':
    'この生成で保存されたファイルはありません。',
  'The file could not be loaded. It may have been deleted from Storage.':
    'ファイルを読み込めませんでした。ストレージから削除された可能性があります。',
  'Open in Storage': 'ストレージで開く',

  // AI: generation errors
  'The provider rate limited the request. Try again later.':
    'プロバイダーのレート制限によりリクエストが制限されました。しばらくしてからもう一度お試しください。',
  'The provider could not be reached or failed to answer. Try again later.':
    'プロバイダーに接続できなかったか、応答を得られませんでした。しばらくしてからもう一度お試しください。',
  'The provider refused the request. A parameter may not be supported by this model.':
    'プロバイダーがリクエストを拒否しました。このモデルが対応していないパラメーターが含まれている可能性があります。',
  'The provider rejected the API key. Update the key in the provider settings.':
    'プロバイダーが API キーを拒否しました。プロバイダーの設定でキーを更新してください。',
  'The provider is disabled. Enable it to send requests through it.':
    'プロバイダーが無効になっています。このプロバイダー経由でリクエストを送信するには、有効にしてください。',
  'The provider of this model could not be found.':
    'このモデルのプロバイダーが見つかりませんでした。',
  'The provider does not allow this model. Add it to the allowed models of the provider.':
    'このモデルはプロバイダーで許可されていません。プロバイダーの許可モデルに追加してください。',
  'The model could not be found.': 'モデルが見つかりませんでした。',
  'The AI data policy of this project does not allow this model.':
    'このプロジェクトの AI データポリシーでは、このモデルは許可されていません。',
  'The connection closed while the answer was streamed. The model still finished, and its tokens are counted.':
    '回答のストリーミング中に接続が閉じられました。モデルの処理は最後まで実行され、トークンもカウントされます。',
  'The request of an async generation is larger than 10 MB.':
    '非同期の生成のリクエストが 10 MB を超えています。',
  'The generation could not be queued, so it never started.':
    '生成をキューに追加できなかったため、開始されませんでした。',
  'The AI service is not available on your plan.':
    'ご利用のプランでは AI サービスを利用できません。',

  // AI: create generation, model
  'The models could not be listed. You can still type one.':
    'モデルを一覧表示できませんでした。モデル名は入力できます。',
  'No provider of this project lists a text model.':
    'このプロジェクトのプロバイダーにはテキストモデルがありません。',
  'No provider of this project lists an image model.':
    'このプロジェクトのプロバイダーには画像モデルがありません。',
  'No provider of this project lists a speech model.':
    'このプロジェクトのプロバイダーには音声モデルがありません。',
  'No provider of this project lists a video model.':
    'このプロジェクトのプロバイダーには動画モデルがありません。',
  'The provider "{providerId}" was not found in this project.':
    'プロバイダー「{providerId}」はこのプロジェクトに見つかりませんでした。',
  'This provider is disabled.': 'このプロバイダーは無効です。',
  'This model does not generate text.': 'このモデルはテキストを生成しません。',
  'This model does not generate images.': 'このモデルは画像を生成しません。',
  'This model does not generate speech.': 'このモデルは音声を生成しません。',
  'This model does not generate videos.': 'このモデルは動画を生成しません。',
  'This model is not in the allowed models of the provider.':
    'このモデルはプロバイダーの許可モデルに含まれていません。',
  'The AI data policy of this project blocks this model: it may keep the data it is sent.':
    'このプロジェクトの AI データポリシーにより、このモデルはブロックされます。送信されたデータを保持する可能性があるためです。',
  'The AI data policy of this project blocks this model: it does not run in an allowed region.':
    'このプロジェクトの AI データポリシーにより、このモデルはブロックされます。許可されたリージョンで稼働していないためです。',
  'The AI data policy of this project blocks this model: it may train on the data it is sent.':
    'このプロジェクトの AI データポリシーにより、このモデルはブロックされます。送信されたデータをトレーニングに使用する可能性があるためです。',

  // AI: create generation, text
  'System prompt': 'システムプロンプト',
  'How the model should behave': 'モデルの振る舞いを指定',
  'What to ask the model': 'モデルへの質問や依頼',
  'Attach image': '画像を添付',
  Attach: '添付',
  'Choose a bucket, then pick a PNG, JPEG, WebP or GIF image of up to 5 MB.':
    'バケットを選択し、5 MB 以下の PNG、JPEG、WebP、GIF 画像を選んでください。',
  'Choose a PNG, JPEG, WebP or GIF image.':
    'PNG、JPEG、WebP、GIF のいずれかの画像を選択してください。',
  'The image is larger than 5 MB.': '画像が 5 MB を超えています。',
  'The image could not be read.': '画像を読み込めませんでした。',
  'The image could not be read from Storage (HTTP {status}).':
    'ストレージから画像を読み込めませんでした (HTTP {status})。',
  'Stream the answer': '回答をストリーミング',
  'Show the answer as the model writes it.':
    'モデルが書き出す回答をリアルタイムで表示します。',
  'A generation that runs in the background is not streamed.':
    'バックグラウンドで実行する生成はストリーミングされません。',
  'An answer with JSON repairs is not streamed.':
    'JSON の修復を行う回答はストリーミングされません。',
  'Run in the background': 'バックグラウンドで実行',
  'The request returns right away and the generation finishes in the background. Only then is the answer kept with the generation.':
    'すぐにレスポンスを返し、バックグラウンドで処理を完了します。回答が生成とともに保持されるのは、この場合だけです。',

  // AI: create generation, image, speech and video
  'Describe the image to make': '生成したい画像の説明',
  'Describe the video to make': '生成したい動画の説明',
  'What to say': '読み上げるテキスト',
  Instructions: '指示',
  'How to speak, such as the tone or the accent':
    '話し方 (トーンやアクセントなど)',
  'Length in seconds': '長さ (秒)',
  'Save to bucket': '保存先のバケット',
  "The file is saved to this Storage bucket. The bucket's rules apply, such as its allowed file extensions and maximum file size.":
    'ファイルはストレージのこのバケットに保存されます。許可されたファイル拡張子や最大ファイルサイズなど、バケットのルールが適用されます。',
  'Create a bucket in Storage': 'ストレージでバケットを作成',
  'No buckets found': 'バケットが見つかりません',
  'The request returns right away and the generation finishes in the background. The file is saved when the generation completes.':
    'すぐにレスポンスを返し、バックグラウンドで処理を完了します。ファイルは生成の完了時に保存されます。',
  'Videos always run in the background. The file is saved to the bucket when the generation completes.':
    '動画は常にバックグラウンドで実行されます。ファイルは生成の完了時にバケットに保存されます。',

  // AI: create generation, advanced parameters
  Sampling: 'サンプリング',
  'Log probabilities': '対数確率',
  Safety: 'セーフティ',
  'Max output tokens': '最大出力トークン数',
  Verbosity: '詳細度',
  'Stop sequences': '停止シーケンス',
  'The answer ends before the first stop sequence the model would write.':
    'モデルがいずれかの停止シーケンスを出力しようとした時点で、その手前で回答が終了します。',
  Temperature: '温度',
  'Top P': 'Top P',
  'Top K': 'Top K',
  'Min P': 'Min P',
  'Top A': 'Top A',
  'Frequency penalty': '頻度ペナルティ',
  'Presence penalty': 'プレゼンスペナルティ',
  'Repetition penalty': '繰り返しペナルティ',
  Seed: 'シード',
  'Reasoning effort': '推論エフォート',
  'Max reasoning tokens': '最大推論トークン数',
  'Set this or the reasoning effort, not both.':
    'この値と推論エフォートは、どちらか一方だけを設定してください。',
  'Max repairs': '最大修復回数',
  'Extra model calls to fix invalid JSON. Needs a schema or the json format.':
    '無効な JSON を修正するための追加のモデル呼び出しです。スキーマまたは json フォーマットの指定が必要です。',
  'JSON schema': 'JSON スキーマ',
  'The answer comes back as JSON that follows the schema.':
    '回答はスキーマに従った JSON で返されます。',
  'Tools the model may ask to call. Appwrite never runs them.':
    'モデルが呼び出しを要求できるツールです。Appwrite がツールを実行することはありません。',
  'Tool choice': 'ツールの選択',
  'Tool name': 'ツール名',
  'The one tool the model must call. Needs tool choice set to required.':
    'モデルが必ず呼び出すツールです。ツールの選択を required に設定する必要があります。',
  'Parallel tool calls': '並列ツール呼び出し',
  'Top log probabilities': '上位の対数確率',
  'Needs log probabilities turned on.': '対数確率を有効にする必要があります。',
  'Safety identifier': 'セーフティ識別子',
  "ID of the end user the generation is for. The model's provider gets only a hash of it.":
    '生成の対象となるエンドユーザーの ID です。モデルのプロバイダーには、そのハッシュのみが渡されます。',
  'Not listed as supported by this model':
    'このモデルの対応パラメーターには含まれていません',
  'Enter values and press Enter': '値を入力して Enter キーを押す',
  'You can add up to {count} values.': '追加できる値は {count} 個までです。',

  // AI: create generation, validation
  '{min} or more': '{min} 以上',
  '{min} to {max}': '{min}〜{max}',
  'Enter a whole number of {min} or more.':
    '{min} 以上の整数を入力してください。',
  'Enter a number of {min} or more.': '{min} 以上の数値を入力してください。',
  'Enter a whole number between {min} and {max}.':
    '{min} から {max} までの整数を入力してください。',
  'Enter a number between {min} and {max}.':
    '{min} から {max} までの数値を入力してください。',
  'Enter a JSON object.': 'JSON オブジェクトを入力してください。',
  'Enter valid JSON.': '有効な JSON を入力してください。',
  'Enter a JSON array of objects.':
    'オブジェクトの JSON 配列を入力してください。',

  // AI: create generation, response
  'Waiting for the model...': 'モデルの応答を待っています...',
  'The model is reasoning...': 'モデルが推論しています...',
  'The model returned no content.': 'モデルはコンテンツを返しませんでした。',
  'The generation runs in the background. Open its details to see how it ends.':
    '生成はバックグラウンドで実行されています。結果は詳細を開いて確認してください。',
  'Stopped. The model still finishes, and the generation is logged as canceled.':
    '停止しました。モデルの処理は最後まで実行され、生成はキャンセル済みとして記録されます。',

  // AI: generation filters
  'Duration (seconds)': '所要時間 (秒)',
  'API key ID': 'API キー ID',
  'Output length (seconds)': '出力の長さ (秒)',
  'JSON repairs': 'JSON の修復回数',
  'JSON repair status': 'JSON の修復ステータス',
  'Time to first token (seconds)': '最初のトークンまでの時間 (秒)',
  'Image size': '画像サイズ',
  'Image quality': '画質',
  'Audio format': '音声フォーマット',
  'Speech speed': '音声の速度',
  'Requested length (seconds)': '指定した長さ (秒)',

  // Connect dialog: AI tab
  Tool: 'ツール',
  'Server SDK': 'サーバー SDK',
  'OpenAI-compatible API': 'OpenAI 互換 API',
  'Call the AI service from a server SDK or the REST API. Appwrite models work without setup. Models of your own providers are named with the provider ID in front: {code}.':
    'サーバー SDK または REST API から AI サービスを呼び出します。Appwrite のモデルは設定なしで使えます。独自のプロバイダーのモデルは、先頭にプロバイダー ID を付けて {code} の形式で指定します。',
  'SDKs and tools that speak the OpenAI API can call every text model of this project: Appwrite models and the models of your own providers. Their requests are saved as generations and count toward usage like any other.':
    'OpenAI API に対応した SDK やツールから、このプロジェクトのすべてのテキストモデル (Appwrite のモデルと独自のプロバイダーのモデル) を呼び出せます。リクエストは生成として保存され、ほかのリクエストと同じように使用量に加算されます。',
  'Base URL': 'ベース URL',
  'Create AI API key': 'AI 用の API キーを作成',
  'The API key needs this scope: {code}.':
    'API キーには {code} スコープが必要です。',
  'OpenAI-compatible SDKs and tools send the key as: {code}.':
    'OpenAI 互換の SDK やツールは、キーを {code} の形式で送信します。',
  'Image, speech and video generations also need: {code}.':
    '画像、音声、動画の生成には {code} スコープも必要です。',
  'File:': 'ファイル:',
  '{name} docs': '{name} のドキュメント',

  // AI: tabs
  Generations: '生成',
  'Data policy': 'データポリシー',
  Guardrails: 'ガードレール',
  Router: 'ルーター',

  // AI: providers list
  "You don't have permission to add providers.":
    'プロバイダーを追加する権限がありません。',
  "You don't have permission to update providers.":
    'プロバイダーを更新する権限がありません。',
  "You don't have permission to delete providers.":
    'プロバイダーを削除する権限がありません。',
  'Failed to load providers': 'プロバイダーの読み込みに失敗しました',
  'Failed to load provider': 'プロバイダーの読み込みに失敗しました',
  'Failed to update provider': 'プロバイダーの更新に失敗しました',
  'Provider enabled': 'プロバイダーを有効にしました',
  'Provider disabled': 'プロバイダーを無効にしました',
  '{count} models allowed': '{count} 件のモデルを許可',
  '1 model allowed': '1 件のモデルを許可',
  'Per model': 'モデルごと',
  'Built in': '組み込み',
  'Blocked by data policy': 'データポリシーによりブロック',
  'Bring your own key (BYOK)': '独自のキーを利用 (BYOK)',
  'Appwrite models work out of the box.\nAdd OpenAI, Anthropic, Gemini, OpenRouter or any OpenAI-compatible provider to use your own key.':
    'Appwrite のモデルは設定なしですぐに使えます。\nOpenAI、Anthropic、Gemini、OpenRouter、またはその他の OpenAI 互換プロバイダーを追加すると、独自のキーで利用できます。',
  'this provider': 'このプロバイダー',
  'Are you sure you want to delete {name}? Generations that use {models} models will start to fail. This action cannot be undone.':
    '{name} を削除してもよろしいですか? {models} のモデルを使用する生成は失敗するようになります。この操作は元に戻せません。',

  // AI: add provider
  'Add a provider to bring your own key (BYOK). Generations sent through it use your key and are billed by the provider, not by Appwrite.':
    'プロバイダーを追加すると、独自のキーを利用できます (BYOK)。そのプロバイダー経由の生成にはお客様のキーが使用され、料金は Appwrite ではなくプロバイダーから請求されます。',
  'Models hosted by Appwrite': 'Appwrite がホストするモデル',
  'GPT and image models': 'GPT モデルと画像モデル',
  'Claude models': 'Claude モデル',
  'Google Gemini models': 'Google Gemini モデル',
  'Many models, one key': '多数のモデルを 1 つのキーで',
  'Any OpenAI-compatible API': '任意の OpenAI 互換 API',
  'Add {name} provider': '{name} プロバイダーを追加',
  'This ID is reserved by Appwrite. Choose another one.':
    'この ID は Appwrite によって予約されています。別の ID を指定してください。',
  'A provider with this ID already exists.':
    'この ID のプロバイダーはすでに存在します。',
  'Models of this provider are called as {model}. The ID cannot be changed later.':
    'このプロバイダーのモデルは {model} の形式で呼び出します。ID はあとから変更できません。',
  'A public HTTPS URL of an OpenAI-compatible API. Appwrite detects and stores its base URL.':
    'OpenAI 互換 API の公開 HTTPS URL です。Appwrite がベース URL を検出して保存します。',
  'The key is checked with the provider before it is saved, stored encrypted and never shown again.':
    'キーは保存前にプロバイダーで検証されます。暗号化して保存され、再表示されることはありません。',
  "The project's AI data policy uses these to decide whether the provider may be called. Leave them as they are unless your contract with the provider says otherwise.":
    'プロジェクトの AI データポリシーは、これらの設定をもとにプロバイダーを呼び出せるかどうかを判断します。プロバイダーとの契約で別の定めがない限り、そのままにしてください。',
  'Provider created': 'プロバイダーを作成しました',
  'Test and allow models': '接続テストとモデルの許可',
  'The provider is created and ready to use. Limit its models here, or later in its settings.':
    'プロバイダーを作成しました。すぐに使用できます。使用できるモデルは、ここで制限することも、あとから設定で制限することもできます。',
  'Failed to update allowed models': '許可モデルの更新に失敗しました',

  // AI: connection test
  'Connection test': '接続テスト',
  'Connection works. This provider does not list its models.':
    '接続に成功しました。このプロバイダーはモデルの一覧を提供していません。',
  'Connection works. No models are available to this key.':
    '接続に成功しました。このキーで利用できるモデルはありません。',
  'Connection works. 1 model available':
    '接続に成功しました。1 件のモデルを利用できます',
  'Connection works. {count} models available':
    '接続に成功しました。{count} 件のモデルを利用できます',
  'Update key': 'キーを更新',
  'Test again': '再テスト',
  'New API key': '新しい API キー',
  'The new key is checked with the provider before it replaces the old one.':
    '新しいキーは、古いキーと置き換える前にプロバイダーで検証されます。',

  // AI: provider page, models
  'Switch provider': 'プロバイダーを切り替え',
  'Enable this provider to create generations with it.':
    'このプロバイダーで生成を実行するには、プロバイダーを有効にしてください。',
  'This provider does not exist in this project, or it was deleted.':
    'このプロバイダーはこのプロジェクトに存在しないか、削除されています。',
  'Open settings': '設定を開く',
  'This provider is disabled': 'このプロバイダーは無効です',
  'A disabled provider refuses generations and does not list its models.\nEnable it to use its models again.':
    '無効なプロバイダーは生成を拒否し、モデルの一覧も返しません。\nモデルを再び使用するには、有効にしてください。',
  'Enable provider': 'プロバイダーを有効化',
  'Failed to load models': 'モデルの読み込みに失敗しました',
  'Loading models...': 'モデルを読み込んでいます...',
  'No model matches the allowed models':
    '許可モデルに一致するモデルがありません',
  'None of the models the provider lists matches its allowed models.\nA model that the allowed models name exactly can still be used.':
    'プロバイダーが一覧で返すモデルの中に、許可モデルに一致するものがありません。\n許可モデルに正確な名前で登録されているモデルは、引き続き使用できます。',
  'This provider does not list its models':
    'このプロバイダーはモデルの一覧を提供していません',
  'Any model name can still be used in a generation, after the provider ID and a slash.':
    '生成では、プロバイダー ID とスラッシュに続けて任意のモデル名を指定できます。',
  'Every model of this provider can be called.':
    'このプロバイダーのすべてのモデルを呼び出せます。',
  'Only models matching the 1 allowed pattern can be called.':
    '1 件の許可パターンに一致するモデルのみ呼び出せます。',
  'Only models matching the {count} allowed patterns can be called.':
    '{count} 件の許可パターンのいずれかに一致するモデルのみ呼び出せます。',
  'Their data terms are the ones set for the provider.':
    'データ取り扱い条件には、プロバイダーに設定されたものが適用されます。',
  Context: 'コンテキスト',
  'Max output': '最大出力',
  '{count} parameters supported': '{count} 件のパラメーターに対応',
  '1 parameter supported': '1 件のパラメーターに対応',
  "The project's AI data policy blocks this model.":
    'このモデルは、プロジェクトの AI データポリシーによってブロックされています。',

  // AI: model details
  'Details of the model and how to call it': 'モデルの詳細と呼び出し方',
  'Context window': 'コンテキストウィンドウ',
  '{count} tokens': '{count} トークン',
  'Supported parameters': '対応パラメーター',
  'Supported parameter': '対応パラメーター',
  'For your own providers Appwrite only knows the two parameters every model takes. Others are passed on, and the provider decides.':
    '独自のプロバイダーについて Appwrite が把握しているのは、すべてのモデルが受け付ける 2 つのパラメーターだけです。それ以外のパラメーターはそのまま渡され、受け付けるかどうかはプロバイダーが判断します。',
  Example: '例',

  // AI: provider settings
  'Shown in the Console wherever the provider is listed. Generations keep naming it by its ID.':
    'Console でプロバイダーが表示される場所に使用されます。生成では引き続き ID でプロバイダーを指定します。',
  'Provider name updated': 'プロバイダー名を更新しました',
  'A disabled provider refuses generations and does not list its models.':
    '無効なプロバイダーは生成を拒否し、モデルの一覧も返しません。',
  'The key is stored encrypted and never shown again. Only its first and last characters are kept to tell keys apart.':
    'キーは暗号化して保存され、再表示されることはありません。キーを見分けられるよう、先頭と末尾の数文字のみが保持されます。',
  'API key updated': 'API キーを更新しました',
  'Current key': '現在のキー',
  'Replace key': 'キーを置き換え',
  "The base URL of the provider's OpenAI-compatible API, as Appwrite detected it.":
    'Appwrite が検出した、プロバイダーの OpenAI 互換 API のベース URL です。',
  'It must be a public HTTPS URL. A new one is checked with the stored key, and its base URL is detected again.':
    '公開されている HTTPS URL である必要があります。新しい URL は保存済みのキーで検証され、ベース URL が再検出されます。',
  'Endpoint updated': 'エンドポイントを更新しました',
  'Provider ID, type, and timestamps.':
    'プロバイダー ID、タイプ、タイムスタンプ。',
  'The provider and its API key will be permanently deleted. Generations that use {models} models will start to fail.':
    'プロバイダーとその API キーは完全に削除されます。{models} のモデルを使用する生成は失敗するようになります。',

  // AI: allowed models
  'Allowed models': '許可モデル',
  'Limit which models of this provider can be called. Generations for any other model are refused.':
    'このプロバイダーで呼び出せるモデルを制限します。それ以外のモデルを指定した生成は拒否されます。',
  'Allowed models updated': '許可モデルを更新しました',
  'Type a model name or pattern and press Enter':
    'モデル名またはパターンを入力して Enter キーを押す',
  'A provider can allow at most {count} models.':
    '1 つのプロバイダーで許可できるモデルは最大 {count} 件です。',
  'An empty list allows every model. Use * for any characters, for example {example}.':
    'リストが空の場合は、すべてのモデルが許可されます。任意の文字列には * を使用します (例: {example})。',
  "Add from the provider's models": 'プロバイダーのモデルから追加',
  '{count} models allowed now': '現在 {count} 件のモデルを許可',
  '1 model allowed now': '現在 1 件のモデルを許可',
  '1 model offered': '1 件のモデルを提供',
  '{count} models offered': '{count} 件のモデルを提供',
  'Select a model to add': '追加するモデルを選択',
  'No models match this search': '検索に一致するモデルがありません',
  'Every listed model is already added': '一覧のモデルはすべて追加済みです',
  'Showing {shown} of {total} matching models':
    '一致するモデル {total} 件中 {shown} 件を表示',
  'Showing {shown} of {total} models': 'モデル {total} 件中 {shown} 件を表示',
  'Enable the provider to pick from the models it lists.':
    'プロバイダーが提供するモデルの一覧から選ぶには、プロバイダーを有効にしてください。',
  "The provider's models could not be listed. Type model names to add them.":
    'プロバイダーのモデル一覧を取得できませんでした。モデル名を入力して追加してください。',
  'Suggestions list only the models allowed now. Type any other model name to add it.':
    '候補に表示されるのは、現在許可されているモデルのみです。それ以外のモデルは、名前を入力して追加してください。',
  'This provider does not list its models. Type model names to add them.':
    'このプロバイダーはモデルの一覧を提供していません。モデル名を入力して追加してください。',

  // AI: data terms of a provider or a model
  'Data terms': 'データ取り扱い条件',
  "What your contract with this provider says about the data it is sent. Its models inherit these terms, and the project's AI data policy is checked against them.":
    'このプロバイダーとの契約で、送信されるデータの取り扱いがどう定められているかを設定します。プロバイダーのモデルはこの条件を引き継ぎ、プロジェクトの AI データポリシーと照合されます。',
  'Data terms updated': 'データ取り扱い条件を更新しました',
  "The project's AI data policy blocks a provider with these terms.":
    'この条件のプロバイダーは、プロジェクトの AI データポリシーによってブロックされます。',
  'Provider may keep request data':
    'プロバイダーがリクエストデータを保持する場合がある',
  'Turn off only when your contract guarantees that no request data is kept.':
    'リクエストデータが保持されないことが契約で保証されている場合にのみ、オフにしてください。',
  'Provider may train on request data':
    'プロバイダーがリクエストデータをトレーニングに使用する場合がある',
  'Turn off only when your contract excludes training on your data.':
    'データをトレーニングに使用しないことが契約で定められている場合にのみ、オフにしてください。',
  'Not declared': '未指定',
  'Where the provider processes requests, under your contract.':
    '契約に基づいてプロバイダーがリクエストを処理する場所です。',
  'Keeps data': 'データ保持あり',
  'No retention': 'データ保持なし',
  'May train on data': 'トレーニング利用あり',
  'No training': 'トレーニング利用なし',
  'Region not declared': 'リージョン未指定',

  // AI: data policy
  'Data policy updated': 'データポリシーを更新しました',
  'Failed to load your plan': 'ご利用のプランを読み込めませんでした',
  'Failed to load the data policy': 'データポリシーを読み込めませんでした',
  "You don't have permission to update the data policy.":
    'データポリシーを更新する権限がありません。',
  'The data policy decides which models the generations of this project may use, by what each model or provider declares about the data it is sent. It covers Appwrite models and your own providers. A blocked model answers with this error before anything is sent: {code}.':
    'データポリシーは、送信されたデータの取り扱いについて各モデルやプロバイダーが表明している内容に基づいて、このプロジェクトの生成で使用できるモデルを決定します。Appwrite のモデルと独自のプロバイダーの両方に適用されます。ブロックされたモデルは、何も送信される前に {code} エラーを返します。',
  'Data retention': 'データ保持',
  'Model training': 'モデルのトレーニング',
  'Decide whether generations may use models that keep requests and answers after the request ends.':
    'リクエストの終了後もリクエストと回答を保持するモデルを、生成で使用できるかどうかを設定します。',
  'Allow models that keep request data':
    'リクエストデータを保持するモデルを許可',
  'Decide whether generations may use models that may train on the data they are sent.':
    '送信されたデータをトレーニングに使用する可能性があるモデルを、生成で使用できるかどうかを設定します。',
  'Allow models that may train on request data':
    'リクエストデータをトレーニングに使用する可能性があるモデルを許可',
  'Limit generations to models that run in the regions you check. With every region checked, any model may be used.':
    '生成で使用できるモデルを、チェックを入れたリージョンで稼働するモデルに制限します。すべてのリージョンにチェックが入っている場合は、どのモデルでも使用できます。',
  'At least one region must stay allowed':
    '少なくとも 1 つのリージョンを許可する必要があります',
  'Models that do not declare a region are allowed only while every region is checked.':
    'リージョンを明示していないモデルは、すべてのリージョンにチェックが入っている場合のみ使用できます。',

  // AI: regions
  'European Union': '欧州連合',
  'United States': '米国',
  'United Kingdom': '英国',
  Canada: 'カナダ',
  Australia: 'オーストラリア',
  Japan: '日本',
  Singapore: 'シンガポール',
  India: 'インド',

  // AI: guardrails
  'Create guardrail': 'ガードレールを作成',
  'Update guardrail': 'ガードレールを更新',
  'Delete guardrail': 'ガードレールを削除',
  'Add guardrail': 'ガードレールを追加',
  'Guardrail ID': 'ガードレール ID',
  'No guardrails yet': 'ガードレールはまだありません',
  'Guardrails flag, redact or block secrets, personal data, patterns and words in text generations.\nCreate one, then add it to the API keys, functions and sites it should check.':
    'ガードレールは、テキスト生成に含まれるシークレット、個人データ、パターン、語句を検出、マスク、ブロックします。\n作成したら、チェックしたい API キー、関数、サイトに追加してください。',
  'A guardrail checks text generations of the API keys, functions and sites you add it to.':
    'ガードレールは、追加先の API キー、関数、サイトのテキスト生成をチェックします。',
  'Guardrail created. Add it to an API key, function or site to use it.':
    'ガードレールを作成しました。使用するには、API キー、関数、またはサイトに追加してください。',
  'Guardrail updated': 'ガードレールを更新しました',
  'Guardrails updated': 'ガードレールの設定を更新しました',
  'Guardrail deleted': 'ガードレールを削除しました',
  'Failed to create guardrail': 'ガードレールを作成できませんでした',
  'Failed to update guardrail': 'ガードレールを更新できませんでした',
  'Failed to update guardrails': 'ガードレールの設定を更新できませんでした',
  'Failed to delete guardrail': 'ガードレールを削除できませんでした',
  'Failed to load guardrails': 'ガードレールを読み込めませんでした',
  'Loading guardrails...': 'ガードレールを読み込み中...',
  "You don't have permission to create guardrails.":
    'ガードレールを作成する権限がありません。',
  "You don't have permission to update guardrails.":
    'ガードレールを更新する権限がありません。',
  'A project can have up to {count} guardrails.':
    '1 つのプロジェクトに作成できるガードレールは {count} 個までです。',
  'A guardrail with this ID already exists.':
    'この ID のガードレールはすでに存在します。',
  'Are you sure you want to delete {name}? It is taken off every API key, function and site that uses it, and their requests are no longer checked by it. This action cannot be undone.':
    '{name} を削除しますか？使用しているすべての API キー、関数、サイトから外れ、それらのリクエストはチェックされなくなります。この操作は取り消せません。',
  'Looks for': '検出対象',
  'What it checks': 'チェック対象',
  'Keys, tokens and passwords': 'キー、トークン、パスワード',
  'Input and output': '入力と出力',
  Secrets: 'シークレット',
  Words: '語句',
  Patterns: 'パターン',
  'Finds API keys and tokens of popular services, JWTs, private keys and passwords in URLs.':
    '主要サービスの API キーとトークン、JWT、秘密鍵、URL 内のパスワードを検出します。',
  'Finds personal data (PII) by its shape, such as emails and card numbers.':
    'メールアドレスやカード番号などの個人データ（PII）を、その形式から検出します。',
  'Finds what your regular expressions match.':
    '指定した正規表現に一致するものを検出します。',
  'Finds the words and phrases you list, whole and in any case.':
    'リストの語句を、完全一致で検出します。大文字と小文字は区別しません。',
  'When it finds something': '検出したときの動作',
  Flag: '記録のみ',
  'Only reports it. The request goes through unchanged.':
    '検出したことだけを記録し、リクエストはそのまま処理します。',
  Redact: 'マスク',
  'Replaces it with [REDACTED]. The request goes through.':
    '[REDACTED] に置き換えて、リクエストを処理します。',
  'Replaces it with a placeholder such as [EMAIL_1]. Input values are put back in the answer.':
    '[EMAIL_1] のようなプレースホルダーに置き換えます。入力にあった値は回答内で元に戻します。',
  'Refuses the request, or returns the answer without its text.':
    'リクエストを拒否するか、テキストなしの回答を返します。',
  'The messages, before they reach the model.': 'モデルに届く前のメッセージ。',
  'The answer, before it is returned.': '返される前の回答。',
  'Streamed requests will fail: a stream sends the answer before it can be checked. To keep them working, use Flag or check the input only.':
    'ストリーミングのリクエストは失敗します。チェックする前に回答が送信されるためです。引き続き使う場合は「記録のみ」を選ぶか、入力だけをチェックしてください。',
  'Personal data to find': '検出する個人データ',
  'Card numbers, IBANs and other values with a checksum are found only when it is correct.':
    'カード番号や IBAN など、チェックディジットを持つ値は、それが正しい場合にのみ検出されます。',
  'Card number': 'カード番号',
  IBAN: 'IBAN',
  'Bank account': '銀行口座',
  'National ID': '国民識別番号',
  'Passport number': 'パスポート番号',
  'Date of birth': '生年月日',
  'PCRE regular expressions, such as {example}. Case-sensitive, unless a pattern starts with {flag}.':
    '{example} のような PCRE 形式の正規表現です。{flag} で始まるパターン以外は、大文字と小文字を区別します。',
  'Each entry can have spaces, such as a company name.':
    '会社名のように、スペースを含む語句も追加できます。',
  'Type a pattern and press Enter': 'パターンを入力して Enter キーを押します',
  'Type a word or phrase and press Enter':
    '語句を入力して Enter キーを押します',
  'You can add at most {count}.': '追加できるのは {count} 件までです。',
  'This project has no guardrails yet.':
    'このプロジェクトにはまだガードレールがありません。',
  'Search guardrails...': 'ガードレールを検索...',
  'Every guardrail is already added': 'すべてのガードレールが追加済みです',
  'No guardrails match this search':
    'この検索に一致するガードレールはありません',
  'They run from top to bottom, and the first that blocks ends the request.':
    '上から順に実行され、最初にブロックしたガードレールでリクエストが終了します。',
  'Choose the AI guardrails that check the text this function sends to a model and gets back, with the API key generated for every execution.':
    'この関数が、実行ごとに生成される API キーでモデルに送受信するテキストをチェックする AI ガードレールを選択します。',
  'Choose the AI guardrails that check the text this site sends to a model and gets back, with the API key generated for every build and SSR execution.':
    'このサイトが、ビルドと SSR の実行ごとに生成される API キーでモデルに送受信するテキストをチェックする AI ガードレールを選択します。',
  'They check the text this API key sends to an AI model and gets back.':
    'この API キーで AI モデルに送受信するテキストをチェックします。',
  'Triggered guardrails': '検出したガードレール',
  'A guardrail blocked the messages, so nothing was sent to the model.':
    'ガードレールがメッセージをブロックしたため、モデルには何も送信されませんでした。',

  // AI: links between its pages and the rest of the project
  'View generations': '生成を表示',
  'Manage guardrails': 'ガードレールを管理',
  'Open guardrail': 'ガードレールを開く',
  'Open provider settings': 'プロバイダーの設定を開く',
  'Open data policy': 'データポリシーを開く',
  'Used by': '使用先',
  'No API key, function or site uses this guardrail.':
    'このガードレールを使用している API キー、関数、サイトはありません。',
  'It is used by {list}.': '現在の使用先: {list}。',
  '1 API key': 'API キー 1 件',
  '{count} API keys': 'API キー {count} 件',
  '1 function': '関数 1 件',
  '{count} functions': '関数 {count} 件',
  '1 site': 'サイト 1 件',
  '{count} sites': 'サイト {count} 件',

  // AI: coming soon (router)
  'One model name that picks the real model for each request, by price, latency or your own order, and falls back to the next one when a provider fails.':
    '1 つのモデル名で、価格、レイテンシー、または指定した順序に基づいてリクエストごとに実際のモデルを選び、プロバイダーで障害が起きたときは次のモデルにフォールバックします。',
  'The router is coming soon': 'ルーターは近日公開予定です',
  'Get notified when a router can be added to your project.':
    'プロジェクトにルーターを追加できるようになったら通知を受け取れます。',
  "You'll be notified when the router is available.":
    'ルーターが利用可能になったらお知らせします。',
  "You'll no longer be notified about the router.":
    'ルーターに関する通知を停止しました。',
}
