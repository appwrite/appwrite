/**
 * Japanese translations for MongoDB databases.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaMongoDictionary: Record<string, string> = {
  // Settings: write concern
  'Acknowledged by': '確認応答するメンバー',
  'Write concern': '書き込み保証',
  'Fastest writes. Secondaries may lag briefly.':
    '書き込みが最も高速です。セカンダリへの反映が一時的に遅れる場合があります。',
  'One secondary': 'セカンダリ 1 台',
  'Each write reaches a secondary before it is acknowledged.':
    '各書き込みはセカンダリに届いてから確認応答されます。',
  Majority: '過半数',
  'A majority of members hold each write, so it survives a failover.':
    '各書き込みをメンバーの過半数が保持するため、フェイルオーバー後も失われません。',

  // Settings: primary member
  Secondary: 'セカンダリ',
  'Select a secondary to promote.': '昇格するセカンダリを選択してください。',
  'Only active secondaries can be promoted to primary.':
    'プライマリに昇格できるのはアクティブなセカンダリのみです。',
  'Primary member': 'プライマリメンバー',
  'Choose which member of the replica set accepts writes. Promoting a secondary steps the current primary down and elects the selected member.':
    '書き込みを受け付けるレプリカセットのメンバーを選択します。セカンダリを昇格すると、現在のプライマリがステップダウンし、選択したメンバーがプライマリに選出されます。',
  'Loading replica set members...': 'レプリカセットのメンバーを読み込み中...',
  'No replica set members are available yet.':
    '利用可能なレプリカセットのメンバーはまだありません。',
  'This member has not joined the replica set yet.':
    'このメンバーはまだレプリカセットに参加していません。',
  'Connections go through the database endpoint, which follows the current primary. During an election, open connections are closed and drivers reconnect on the same connection string.':
    '接続はデータベースのエンドポイントを経由し、エンドポイントは常に現在のプライマリを指します。選挙中は開いている接続が閉じられ、ドライバーは同じ接続文字列で再接続します。',
  'Promote {member} to primary? The current primary steps down and becomes a secondary. Writes wait until the election completes.':
    '{member} をプライマリに昇格しますか? 現在のプライマリはステップダウンしてセカンダリになります。選挙が完了するまで書き込みは待機します。',
  'Promote the selected secondary to primary? The current primary steps down and becomes a secondary.':
    '選択したセカンダリをプライマリに昇格しますか? 現在のプライマリはステップダウンしてセカンダリになります。',

  // Settings: general
  '1 member (primary only)': 'メンバー 1 台 (プライマリのみ)',
  '1 primary, 1 secondary': 'プライマリ 1 台、セカンダリ 1 台',
  '1 primary, {count} secondaries': 'プライマリ 1 台、セカンダリ {count} 台',
  'Enter a database name.': 'データベース名を入力してください。',
  'Replica set': 'レプリカセット',
  'Change the compute tier for every member of the replica set. Changes apply with zero downtime, and the connection string stays the same.':
    'レプリカセットの全メンバーのコンピュートティアを変更します。変更はダウンタイムなしで適用され、接続文字列は変わりません。',
  'Loading compute tiers...': 'コンピュートティアを読み込み中...',
  'Compute tiers are not available right now.':
    '現在、利用できるコンピュートティアはありません。',

  // Settings: replica set, connections, network and recovery
  'Replica set updated': 'レプリカセットを更新しました',
  'Failed to update the replica set': 'レプリカセットの更新に失敗しました',
  'Add secondaries to the replica set. Each secondary copies writes from the primary and can be elected primary if it fails. Your connection string stays the same.':
    'レプリカセットにセカンダリを追加します。各セカンダリはプライマリの書き込みを複製し、プライマリに障害が発生すると新しいプライマリに選出されることがあります。接続文字列は変わりません。',
  Secondaries: 'セカンダリ',
  'Remove a secondary': 'セカンダリを 1 台削除',
  'Add a secondary': 'セカンダリを 1 台追加',
  'Removing every secondary also resets the write concern to Primary (w: 1), since no other member is left to acknowledge writes.':
    'セカンダリをすべて削除すると、書き込みを確認応答できる他のメンバーがいなくなるため、書き込み保証もプライマリ (w: 1) にリセットされます。',
  'Replica set topology': 'レプリカセットのトポロジー',
  'Write concern updated': '書き込み保証を更新しました',
  'Failed to update write concern': '書き込み保証の更新に失敗しました',
  'Choose how many members must hold a write before the primary acknowledges it. This sets the default write concern for the replica set. Operations that pass their own write concern keep it.':
    'プライマリが確認応答を返す前に、書き込みを保持している必要があるメンバー数を選択します。これはレプリカセットのデフォルトの書き込み保証になります。独自の書き込み保証を指定した操作では、その指定が優先されます。',
  'This replica set has no secondaries, so the primary acknowledges every write on its own. Add a secondary in Replica set to use a stronger write concern.':
    'このレプリカセットにはセカンダリがないため、すべての書き込みをプライマリ単独で確認応答します。より強い書き込み保証を使うには、「レプリカセット」でセカンダリを追加してください。',
  'Writes are currently acknowledged as {mode}, which is weaker than the selected write concern.':
    '現在の書き込みの確認応答は「{mode}」で、選択した書き込み保証より弱くなっています。',
  'Idle connections are closed after this many seconds. Set maxIdleTimeMS in your driver below this value so the connection pool retires connections first.':
    'アイドル状態の接続は、この秒数が経過すると閉じられます。接続プールが先に接続を破棄するように、ドライバーの maxIdleTimeMS をこの値より小さく設定してください。',
  'This address is already in the allowlist.':
    'このアドレスはすでに許可リストに含まれています。',
  'Enter an IP address or CIDR range.':
    'IP アドレスまたは CIDR 範囲を入力してください。',
  'Restore this database to any moment within the retention window. Recovery restores the closest earlier backup, then replays the oplog up to the moment you pick.':
    '保持期間内の任意の時点にこのデータベースを復元します。復旧では、指定した時点より前の最も近いバックアップを復元してから、選択した時点まで oplog を再生します。',
  'About storage used': '使用ストレージについて',
  available: '利用可能',
  'Primary only. Suitable for development and workloads that can tolerate brief downtime.':
    'プライマリのみ。開発環境や、短時間のダウンタイムを許容できるワークロードに適しています。',
  '1 secondary': 'セカンダリ 1 台',
  'A second member keeps a live copy of your data and can be promoted to primary.':
    '2 台目のメンバーがデータの最新コピーを常に保持し、プライマリに昇格することもできます。',
  '2 secondaries': 'セカンダリ 2 台',
  'A three-member replica set keeps a voting majority and elects a new primary when one member fails.':
    '3 台構成のレプリカセットは投票の過半数を維持し、メンバー 1 台に障害が発生すると新しいプライマリを選出します。',
  '3 secondaries': 'セカンダリ 3 台',
  'A four-member replica set for extra copies of your data. Electing a primary needs three members.':
    'データのコピーを増やすための 4 台構成のレプリカセットです。プライマリの選出には 3 台のメンバーが必要です。',
  '4 secondaries': 'セカンダリ 4 台',
  'A five-member replica set keeps a voting majority when two members fail.':
    '5 台構成のレプリカセットは、メンバー 2 台に障害が発生しても投票の過半数を維持します。',
  '5 secondaries': 'セカンダリ 5 台',
  'A six-member replica set, the largest self-serve configuration. Electing a primary needs four members.':
    '6 台構成のレプリカセットで、セルフサービスで選べる最大の構成です。プライマリの選出には 4 台のメンバーが必要です。',

  // Settings: danger zone
  "You don't have permission to delete this database.":
    'このデータベースを削除する権限がありません。',
  'Type the database name to confirm.':
    '確認のためデータベース名を入力してください。',

  // Collection layout
  'Time series': '時系列',
  Capped: '上限付き',
  Clustered: 'クラスター化',

  // Connections
  Operation: '操作',
  'Client connections in use, against the limit of this compute tier. Connections the Console opens are not counted.':
    '使用中のクライアント接続数と、このコンピュートティアの上限です。コンソールが開く接続は含まれません。',
  'Search connections...': '接続を検索...',
  'This connection is idle, so there is no operation to kill. MongoDB has no command to close a client connection: the app or its driver closes it.':
    'この接続はアイドル状態のため、強制終了する操作はありません。MongoDB にはクライアント接続を閉じるコマンドがなく、接続はアプリまたはそのドライバーが閉じます。',
  'Operation killed': '操作を強制終了しました',
  'The operation finished before it could be killed.':
    '強制終了する前に操作が完了しました。',
  'Failed to kill operation': '操作の強制終了に失敗しました',
  'Show Console connections': 'コンソールの接続を表示',
  'Connections the Console opens to run your commands and to read this list.':
    'コマンドの実行やこの一覧の取得のためにコンソールが開く接続です。',
  'Loading connections...': '接続を読み込み中...',
  'Open connection details for {connection}': '{connection} の接続の詳細を開く',
  'No app name': 'アプリ名なし',
  '{count} connection': '{count} 件の接続',
  '{count} connections': '{count} 件の接続',
  '{count} of {total} connections': '{total} 件中 {count} 件の接続',
  'No connections': '接続がありません',
  'Only the Console is connected to this database. Turn on Show Console connections to see its connections.':
    'このデータベースに接続しているのはコンソールのみです。コンソールの接続を確認するには、「コンソールの接続を表示」をオンにしてください。',
  'Client connections appear here when apps connect to this database.':
    'アプリがこのデータベースに接続すると、ここにクライアント接続が表示されます。',
  'Kill operation?': '操作を強制終了しますか?',
  'Kill operation {operation}?': '操作 {operation} を強制終了しますか?',
  'Kill operation': '操作を強制終了',
  'This operation runs on connection {connection}.':
    'この操作は接続 {connection} で実行されています。',
  'MongoDB stops it at its next interrupt point and returns an error to the client. The connection stays open.':
    'MongoDB は次の割り込みポイントで操作を停止し、クライアントにエラーを返します。接続は開いたままです。',

  // Indexes
  'Unhide index': 'インデックスを再表示',
  'Hide index': 'インデックスを非表示',
  'Update time to live': 'TTL を更新',
  'Copy definition': '定義をコピー',
  "You don't have permission to change indexes.":
    'インデックスを変更する権限がありません。',
  'Index is visible again': 'インデックスを再表示しました',
  'Index hidden': 'インデックスを非表示にしました',
  'Failed to update index': 'インデックスの更新に失敗しました',
  'Time to live updated': 'TTL を更新しました',
  'Indexes could not be loaded': 'インデックスを読み込めませんでした',
  Keys: 'キー',
  Sparse: 'スパース',
  TTL: 'TTL',
  Collation: '照合順序',
  Weights: '重み',
  Projection: 'プロジェクション',
  'Hide an index before you delete it: queries stop using it, and unhiding brings it back at once without a rebuild.':
    'インデックスを削除する前に、まず非表示にすることをおすすめします。非表示にするとクエリで使われなくなり、再表示すれば再構築なしですぐに元に戻せます。',
  'Queries that use it fall back to other indexes or a collection scan.':
    'このインデックスを使っているクエリは、他のインデックスまたはコレクションスキャンで実行されるようになります。',
  'Documents are deleted once the indexed date is older than this. The change applies without rebuilding the index.':
    'インデックス対象の日付がこの期間より古くなると、ドキュメントが削除されます。変更はインデックスを再構築せずに適用されます。',
  'Expire after': '期限切れまでの時間',
  'Enter a whole number of seconds.': '秒数を整数で入力してください。',
  Regular: '単一フィールド',
  Compound: '複合',
  Hashed: 'ハッシュ',
  Wildcard: 'ワイルドカード',

  // Monitor
  '{count} documents': '{count} 件のドキュメント',
  'Waiting for lock': 'ロック待ち',
  'no app name': 'アプリ名なし',
  '{size} on disk': 'ディスク上のサイズ {size}',
  'Based on the first {count} collections.':
    '最初の {count} 件のコレクションに基づいています。',
  'Updated {time}': '{time}に更新',
  'Client connections open to this database, not counting the Console.':
    'このデータベースに開いているクライアント接続の数です (コンソールの接続を除く)。',
  'Data and indexes this database stores on disk, from dbStats, compared to provisioned capacity.':
    'このデータベースがディスクに保存しているデータとインデックスの量 (dbStats の値) と、プロビジョニング済み容量との比較です。',
  '{used} of {limit} available': '利用可能な {limit} のうち {used} を使用',
  '{size} average size': '平均サイズ {size}',
  'Documents stored in this database and their average size, from dbStats. Time series collections count their buckets, not their measurements.':
    'このデータベースに保存されているドキュメントの数と平均サイズです (dbStats の値)。時系列コレクションでは、測定値ではなくバケットの数を数えます。',
  'Time elapsed since the MongoDB server process last started.':
    'MongoDB サーバープロセスが最後に起動してからの経過時間です。',
  'When the MongoDB server process was last started.':
    'MongoDB サーバープロセスが最後に起動した日時です。',
  '{latency} average': '平均 {latency}',
  'since server start': 'サーバー起動以降',
  "Reads on this database's collections since the server started, and their average latency.":
    'サーバーの起動以降に、このデータベースのコレクションで行われた読み取りの数と平均レイテンシです。',
  "Inserts, updates and deletes on this database's collections since the server started, and their average latency.":
    'サーバーの起動以降に、このデータベースのコレクションで行われた挿入・更新・削除の数と平均レイテンシです。',
  'Client connections by state, from $currentOp. Connections the Console opens are left out.':
    '$currentOp から取得した、状態別のクライアント接続数です。コンソールが開く接続は除外されます。',
  'No client connections.': 'クライアント接続はありません。',
  'Client connections grouped by the app name their driver sends, or by driver when there is none.':
    'ドライバーが送信するアプリ名ごとに集計したクライアント接続です。アプリ名がない場合はドライバーごとに集計します。',
  'Long-running operations': '長時間実行中の操作',
  'active over {seconds}s': '{seconds} 秒以上アクティブ',
  'Operations from client connections that have been running for more than 5 seconds.':
    '5 秒を超えて実行されているクライアント接続の操作です。',
  'Operations blocked until another operation releases a lock, such as an index build or a collection drop.':
    'インデックスの構築やコレクションの削除など、他の操作がロックを解放するまでブロックされている操作です。',
  'Largest collections': 'サイズの大きいコレクション',
  'Top collections by size on disk, data and indexes together, from $collStats.':
    '$collStats から取得した、ディスク上のサイズ (データとインデックスの合計) が大きいコレクションです。',
  'Loading collection stats...': 'コレクションの統計を読み込み中...',
  'No collections in this database yet.':
    'このデータベースにはまだコレクションがありません。',
  'Reusable space': '再利用可能な領域',
  'Space freed inside each collection by deletes and updates. New writes reuse it; run compact on a collection to return it to the disk.':
    '削除や更新によって各コレクション内で解放された領域です。新しい書き込みで再利用されます。ディスクに返却するには、コレクションで compact を実行してください。',
  'No reusable space in this database.':
    'このデータベースに再利用可能な領域はありません。',
  'Collection scans': 'コレクションスキャン',
  'Queries that read every document of a collection since the server started. Many scans on a large collection usually mean a missing index.':
    'サーバーの起動以降に、コレクションの全ドキュメントを読み取ったクエリです。大きなコレクションでスキャンが多い場合は、通常インデックスが不足しています。',
  'No collection scans since the server started.':
    'サーバーの起動以降、コレクションスキャンはありません。',

  // Collections sidebar
  "You don't have permission to create collections.":
    'コレクションを作成する権限がありません。',
  Shell: 'シェル',
  Scripts: 'スクリプト',
  'Search collections...': 'コレクションを検索...',
  'Collections appear once the database is ready.':
    'データベースの準備が完了すると、コレクションが表示されます。',
  'Collections could not be loaded.': 'コレクションを読み込めませんでした。',
  'No collections match your search.':
    '検索に一致するコレクションはありません。',
  'No collections yet. Create one, or insert a document from the shell.':
    'コレクションはまだありません。コレクションを作成するか、シェルからドキュメントを挿入してください。',
  'Database tools': 'データベースツール',
  'Name (A to Z)': '名前 (A → Z)',
  'Name (Z to A)': '名前 (Z → A)',

  // Aggregations
  'Invalid stage': '無効なステージ',
  'each stage is an object with one operator, such as { $match: {} }.':
    '各ステージは、{ $match: {} } のように演算子を 1 つだけ持つオブジェクトにする必要があります。',
  'No documents come out of this stage.':
    'このステージから出力されるドキュメントはありません。',
  sample: 'サンプル',
  'another collection': '別のコレクション',
  'Add a stage to run the pipeline.':
    'パイプラインを実行するには、ステージを追加してください。',
  'must be the last stage.': 'は最後のステージにする必要があります。',
  'Pipeline ran. Results were written to':
    'パイプラインを実行しました。結果の書き込み先:',
  'Failed to run the pipeline': 'パイプラインの実行に失敗しました',
  'A view cannot include $out or $merge.':
    'ビューに $out や $merge を含めることはできません。',
  'Previews are off.': 'プレビューはオフです。',
  'This stage is off and is skipped.':
    'このステージはオフのため、スキップされます。',
  'writes its input to a collection. It runs only when you run the pipeline.':
    'は入力をコレクションに書き込みます。パイプラインを実行したときにのみ実行されます。',
  'Fix the errors in this stage or the stages above to see a preview.':
    'プレビューを表示するには、このステージまたはその前のステージのエラーを修正してください。',
  'Fix the pipeline to see a preview.':
    'プレビューを表示するには、パイプラインを修正してください。',
  'Pipeline editor': 'パイプラインエディター',
  Stages: 'ステージ',
  'Add stage': 'ステージを追加',
  'Preview size': 'プレビューの件数',
  'Copy for mongosh': 'mongosh 用にコピー',
  'Copy as Extended JSON': 'Extended JSON としてコピー',
  'Save as view': 'ビューとして保存',
  'Clear pipeline': 'パイプラインをクリア',
  'Running…': '実行中…',
  'Run the whole pipeline (⌘↵ in an editor)':
    'パイプライン全体を実行 (エディター内では ⌘↵)',
  Pipeline: 'パイプライン',
  'Build an aggregation pipeline': '集計パイプラインを作成',
  'Transform, group and join documents one stage at a time. Each stage shows a preview of its output, so you can see the result before you run it.':
    'ドキュメントの変換、グループ化、結合を 1 ステージずつ行います。各ステージに出力のプレビューが表示されるため、実行前に結果を確認できます。',
  'Stage operator': 'ステージ演算子',
  'Stage on': 'ステージを有効にする',
  'Writes data': 'データ書き込み',
  'Move up': '上へ移動',
  'Move down': '下へ移動',
  'Delete stage': 'ステージを削除',
  'Output after {stage}': '{stage} の後の出力',
  'first {count}': '最初の {count} 件',
  'Close results': '結果を閉じる',
  'The pipeline wrote its output and returned no documents.':
    'パイプラインは出力を書き込みましたが、返されたドキュメントはありません。',
  'The pipeline returned no documents.':
    'パイプラインから返されたドキュメントはありません。',
  'Run a pipeline that writes data': 'データを書き込むパイプラインの実行',
  'This pipeline ends with': 'このパイプラインは',
  'and writes its results to':
    'で終わり、結果を次のコレクションに書き込みます:',
  '$out replaces every document in that collection.':
    '$out は、そのコレクション内のドキュメントをすべて置き換えます。',
  '$merge inserts and updates documents in that collection.':
    '$merge は、そのコレクションにドキュメントを挿入・更新します。',

  // Connect dialog
  'Authentication database': '認証データベース',
  'A MongoDB connection string for drivers, Compass, mongosh and any client that accepts a URI.':
    'ドライバー、Compass、mongosh など、URI を受け付けるあらゆるクライアント向けの MongoDB 接続文字列です。',
  'Credentials, connection strings and driver examples for external clients.':
    '外部クライアント向けの認証情報、接続文字列、ドライバーの例。',

  // Bulk update and delete
  'Add at least one pipeline stage.':
    'パイプラインのステージを 1 つ以上追加してください。',
  'Enter an update document or a pipeline.':
    '更新ドキュメントまたはパイプラインを入力してください。',
  'Add an update operator such as $set.':
    '$set などの更新演算子を追加してください。',
  'An update needs operators such as $set. To replace one document, update it from its row.':
    '更新には $set などの演算子が必要です。ドキュメントを 1 件まるごと置き換えるには、その行から更新してください。',
  inserted: '挿入',
  '1 document deleted': '1 件のドキュメントを削除しました',
  'documents deleted': '件のドキュメントを削除しました',
  'Failed to update documents': 'ドキュメントの更新に失敗しました',
  'Counting matching documents…': '一致するドキュメントを数えています…',
  'The number of matching documents is unknown.':
    '一致するドキュメントの数は不明です。',
  '1 document matches this filter.':
    '1 件のドキュメントがこのフィルターに一致します。',
  'documents match this filter.':
    '件のドキュメントがこのフィルターに一致します。',
  'Update documents': 'ドキュメントの更新',
  'Apply an update to every document that matches the filter.':
    'フィルターに一致するすべてのドキュメントに更新を適用します。',
  'Delete every document that matches the filter. This action cannot be undone.':
    'フィルターに一致するすべてのドキュメントを削除します。この操作は元に戻せません。',
  Filter: 'フィルター',
  'Use update operators such as $set, $inc and $unset, or an aggregation pipeline.':
    '$set、$inc、$unset などの更新演算子、または集計パイプラインを使用します。',
  Upsert: 'アップサート',
  'Insert a document when nothing matches the filter.':
    'フィルターに一致するドキュメントがない場合は、ドキュメントを挿入します。',
  'Documents to update': '更新するドキュメント',
  'Documents to delete': '削除するドキュメント',
  'No documents match this filter.':
    'このフィルターに一致するドキュメントはありません。',
  'The filter is empty, so every document is deleted. Type the collection name to confirm.':
    'フィルターが空のため、すべてのドキュメントが削除されます。確認のためコレクション名を入力してください。',

  // Import and export
  '1 document exported': '1 件のドキュメントをエクスポートしました',
  'documents exported': '件のドキュメントをエクスポートしました',
  'Failed to export documents': 'ドキュメントのエクスポートに失敗しました',
  'Export documents': 'ドキュメントのエクスポート',
  "The query's filter, projection, sort and collation apply to the export.":
    'クエリのフィルター、プロジェクション、ソート、照合順序がエクスポートに適用されます。',
  'This page': 'このページ',
  'Every result of the query': 'クエリのすべての結果',
  'up to': '最大',
  'An export reads at most 50,000 documents. Narrow the filter, or use mongoexport for more.':
    'エクスポートで読み取れるのは最大 50,000 件のドキュメントです。フィルターで絞り込むか、それ以上は mongoexport を使用してください。',
  'Failed to read the file': 'ファイルの読み込みに失敗しました',
  '1 document imported': '1 件のドキュメントをインポートしました',
  'documents imported': '件のドキュメントをインポートしました',
  'Failed to import documents': 'ドキュメントのインポートに失敗しました',
  'Import documents': 'ドキュメントのインポート',
  'A JSON array, newline-delimited JSON (as mongoexport writes) or a CSV file with a header row.':
    'JSON 配列、改行区切りの JSON (mongoexport の出力形式)、またはヘッダー行付きの CSV ファイル。',
  'Choose a file or drop it here': 'ファイルを選択するか、ここにドロップ',
  '1 document ready to import.': '1 件のドキュメントをインポートできます。',
  'documents ready to import.': '件のドキュメントをインポートできます。',
  'Detect types': '型を検出',
  'Read numbers, booleans, dates, ObjectIds and JSON cells as their types. Off keeps every value a string.':
    '数値、ブール値、日付、ObjectId、JSON のセルをそれぞれの型として読み込みます。オフにすると、すべての値が文字列のままになります。',
  'Stop on the first error': '最初のエラーで停止',
  'Off inserts every document it can and reports the ones that failed.':
    'オフにすると、挿入できるドキュメントをすべて挿入し、失敗したものを報告します。',
  imported: 'インポート済み',
  'Extended JSON': 'Extended JSON',
  'Keeps every BSON type, so the file imports back exactly.':
    'すべての BSON 型を保持するため、ファイルをそのまま正確にインポートし直せます。',
  'Relaxed Extended JSON: easier to read, numbers lose their exact type.':
    'Relaxed Extended JSON: 読みやすい一方、数値の正確な型は失われます。',
  CSV: 'CSV',
  'One column per field path. Arrays are written as JSON.':
    'フィールドパスごとに 1 列。配列は JSON として書き出されます。',

  // Connection menus
  'Connection ID': '接続 ID',
  'Copy connection ID': '接続 ID をコピー',
  'Copy command': 'コマンドをコピー',

  // Query bar
  'Use a whole number of 0 or more.': '0 以上の整数を入力してください。',
  'Use 60000 or less.': '60000 以下の値を入力してください。',
  Options: 'オプション',
  'Show how MongoDB runs this query and which index it uses.':
    'MongoDB がこのクエリをどのように実行し、どのインデックスを使うかを表示します。',
  Sort: 'ソート',
  Hint: 'ヒント',
  'Max time': '最大実行時間',

  // Document results
  'Copy document': 'ドキュメントをコピー',
  Clone: '複製',
  'Select document': 'ドキュメントを選択',
  'Select all documents on this page': 'このページのすべてのドキュメントを選択',

  // Scripts panel
  'Script deleted': 'スクリプトを削除しました',
  'Search scripts...': 'スクリプトを検索...',
  'No scripts match your search.': '検索に一致するスクリプトはありません。',
  'No team scripts yet.': 'チームスクリプトはまだありません。',
  'No saved scripts yet. Save a script from the shell to see it here.':
    '保存済みのスクリプトはまだありません。シェルからスクリプトを保存すると、ここに表示されます。',
  'Saved script scope': '保存済みスクリプトの範囲',
  'No history yet. Run a script in the shell to see it here.':
    '履歴はまだありません。シェルでスクリプトを実行すると、ここに表示されます。',
  'Search history...': '履歴を検索...',
  'Remove from history': '履歴から削除',
  'No runs match your search.': '検索に一致する実行履歴はありません。',

  // Document editor
  'Add at least one document.': 'ドキュメントを 1 件以上追加してください。',
  Item: '項目',
  'this is not a document.': 'ドキュメントではありません。',
  'Enter a document or an array of documents.':
    'ドキュメント、またはドキュメントの配列を入力してください。',
  'Document inserted': 'ドキュメントを挿入しました',
  'documents inserted': '件のドキュメントを挿入しました',
  'The _id field cannot change. Insert a copy with the new _id instead.':
    '_id フィールドは変更できません。代わりに、新しい _id でコピーを挿入してください。',
  'Document updated': 'ドキュメントを更新しました',
  'Failed to insert documents': 'ドキュメントの挿入に失敗しました',
  'Insert documents': 'ドキュメントの挿入',
  'Enter one document, or an array of documents to insert together. Documents without an _id get a new ObjectId.':
    'ドキュメントを 1 件、またはまとめて挿入するドキュメントの配列を入力します。_id のないドキュメントには新しい ObjectId が割り当てられます。',
  'The document is replaced with what you save here. Fields you remove are deleted.':
    'ドキュメントはここで保存した内容に置き換えられます。削除したフィールドは失われます。',
  'mongosh syntax and Extended JSON both work, for example ObjectId(), ISODate() and NumberDecimal().':
    'mongosh 構文と Extended JSON のどちらも使えます。例: ObjectId()、ISODate()、NumberDecimal()。',
  Insert: '挿入',

  // Shell output
  'No documents.': 'ドキュメントはありません。',
  'Full explain output': 'explain の出力全体',
  'No collections yet.': 'コレクションはまだありません。',
  'Show in the editor': 'エディターで表示',
  'Copy result': '結果をコピー',
  'or type {command}': 'または {command} と入力',
  'Result view': '結果の表示形式',
  Tree: 'ツリー',
  JSON: 'JSON',
  'No results yet': 'まだ結果はありません',
  'Write MongoDB shell commands in the editor above and run them. Results appear in this panel.':
    '上のエディターに MongoDB シェルコマンドを書いて実行してください。結果はこのパネルに表示されます。',

  // Shell action bar
  'The script is running.': 'スクリプトを実行中です。',
  'The plan is loading.': 'クエリプランを読み込み中です。',
  'Write a statement first.': 'まずステートメントを入力してください。',
  'Save script': 'スクリプトを保存',
  'Format script': 'スクリプトを整形',
  'Run selection': '選択範囲を実行',

  // Connection details
  'This connection has closed.': 'この接続は閉じられました。',
  'Details for connection {connection}': '接続 {connection} の詳細',
  'This connection has closed. These are its last known details.':
    'この接続は閉じられました。最後に確認された詳細を表示しています。',
  Driver: 'ドライバー',
  'Operation ID': '操作 ID',
  Namespace: '名前空間',
  Plan: 'プラン',
  Yields: 'イールド回数',
  'No operation running on this connection.':
    'この接続で実行中の操作はありません。',

  // Create index
  'Add at least one field.': 'フィールドを 1 つ以上追加してください。',
  'Each field can appear once in an index.':
    '1 つのインデックスに同じフィールドは 1 回しか指定できません。',
  'A wildcard on every field ($**) cannot be combined with other keys.':
    '全フィールドのワイルドカード ($**) は、他のキーと組み合わせられません。',
  'A TTL index needs exactly one ascending or descending field.':
    'TTL インデックスには、昇順または降順のフィールドを 1 つだけ指定する必要があります。',
  'Use either a partial filter or sparse, not both.':
    '部分フィルターとスパースは同時に使用できません。どちらか一方を使用してください。',
  'Expire after must be a whole number of seconds.':
    '期限切れまでの時間は、秒数を整数で指定してください。',
  'Partial filter': '部分フィルター',
  'Wildcard projection': 'ワイルドカードプロジェクション',
  'Choose the fields to index and how. MongoDB builds the index without blocking reads and writes.':
    'インデックスを作成するフィールドと方法を選択します。MongoDB は読み取りと書き込みをブロックせずにインデックスを構築します。',
  'Fields in index order. Put equality fields first, then sort fields, then range fields.':
    'フィールドはインデックスの順序で指定します。等価条件のフィールドを先頭に、次にソートのフィールド、最後に範囲条件のフィールドを置いてください。',
  'All fields': 'すべてのフィールド',
  'Field path': 'フィールドパス',
  'Field {number}': 'フィールド {number}',
  'Index type': 'インデックスタイプ',
  'Remove field': 'フィールドを削除',
  'Add field': 'フィールドを追加',
  'Text, hashed and wildcard indexes cannot be unique.':
    'テキスト、ハッシュ、ワイルドカードの各インデックスは一意にできません。',
  'Reject documents that repeat a value already in the index.':
    'インデックスにすでにある値を持つドキュメントを拒否します。',
  'Leave out documents that do not have the indexed fields.':
    'インデックス対象のフィールドを持たないドキュメントを除外します。',
  'Build the index but keep the query planner from using it, to test dropping it safely.':
    'インデックスを構築しますが、クエリプランナーには使わせません。削除の影響を安全に確認できます。',
  'Time to live': 'TTL (有効期間)',
  'Delete documents automatically once the date in the field is older than this.':
    'フィールドの日付がこの期間より古くなると、ドキュメントを自動的に削除します。',
  'Index only the documents that match this filter. Smaller index, and queries must include the filter to use it.':
    'このフィルターに一致するドキュメントだけをインデックスに含めます。インデックスは小さくなりますが、使用するにはクエリにこのフィルター条件を含める必要があります。',
  'Collation locale': '照合順序のロケール',
  'Collation strength': '照合順序の強度',
  '1: base letters only': '1: 基本文字のみ',
  '2: ignore case': '2: 大文字と小文字を区別しない',
  '3: case and accents': '3: 大文字と小文字、アクセントを区別',
  'Default language': 'デフォルトの言語',
  'Include or exclude paths from a wildcard index on every field.':
    '全フィールドを対象とするワイルドカードインデックスに含める、または除外するパスを指定します。',

  // Collection menu
  'Failed to delete collection': 'コレクションの削除に失敗しました',
  'Namespace copied to clipboard': '名前空間をクリップボードにコピーしました',
  'Copy namespace': '名前空間をコピー',
  'Open in shell': 'シェルで開く',
  'Delete view': 'ビューの削除',
  'Delete collection': 'コレクションの削除',
  'The documents it reads stay in their source collection.':
    'ビューが読み取るドキュメントはソースコレクションに残ります。',
  'All documents and indexes will be permanently removed. This action cannot be undone.':
    'すべてのドキュメントとインデックスが完全に削除されます。この操作は元に戻せません。',
  Aggregations: '集計',
  Validation: '検証',

  // Create collection
  'Collection name is required': 'コレクション名は必須です',
  'Collection names cannot contain "$".':
    'コレクション名に「$」は使用できません。',
  'Collection names cannot contain null characters.':
    'コレクション名に null 文字は使用できません。',
  'Collection names cannot start with "system.".':
    'コレクション名を「system.」で始めることはできません。',
  'Collection names cannot start or end with a period.':
    'コレクション名の先頭または末尾にピリオドは使用できません。',
  'Collection names must be 200 bytes or shorter.':
    'コレクション名は 200 バイト以下にしてください。',
  'Time field is required': '時間フィールドは必須です',
  'Maximum size must be a positive number of bytes.':
    '最大サイズには正のバイト数を指定してください。',
  'Maximum documents must be a positive whole number.':
    '最大ドキュメント数には正の整数を指定してください。',
  'Choose the collection the view reads from.':
    'ビューの読み取り元のコレクションを選択してください。',
  'The pipeline is not valid.': 'パイプラインが無効です。',
  'A collection with this name already exists.':
    'この名前のコレクションはすでに存在します。',
  'View created': 'ビューを作成しました',
  'Collection created': 'コレクションを作成しました',
  'Create view': 'ビューの作成',
  'Collections hold documents. MongoDB also creates one on the first insert.':
    'コレクションにはドキュメントが格納されます。MongoDB は最初の挿入時にもコレクションを自動で作成します。',
  'Time field': '時間フィールド',
  'Meta field': 'メタフィールド',
  Granularity: '粒度',
  'Maximum size (bytes)': '最大サイズ (バイト)',
  'Maximum documents': '最大ドキュメント数',
  'No limit': '上限なし',
  'Source collection': 'ソースコレクション',
  'Choose a collection': 'コレクションを選択',
  'Sets how strings compare and sort by default. Leave empty for binary comparison.':
    '文字列の比較と並べ替えのデフォルトの方法を設定します。バイナリ比較にする場合は空のままにします。',
  'Sets how strings compare and sort by default. Choose none for binary comparison.':
    '文字列の既定の比較と並べ替えの方法を設定します。バイナリ比較にするには「なし」を選択してください。',
  'None (binary comparison)':
    'なし（バイナリ比較）',
  'Search locales...':
    'ロケールを検索...',
  'No locales found':
    'ロケールが見つかりません',
  'Case insensitive': '大文字と小文字を区別しない',
  'Compare strings without regard to case (strength 2).':
    '大文字と小文字を区別せずに文字列を比較します (strength 2)。',
  'Expire after (seconds)': '期限切れまでの時間 (秒)',
  Standard: '標準',
  'Documents of any shape, indexed by _id.':
    '任意の構造のドキュメントを格納します。_id にインデックスが作成されます。',
  'Measurements over time, stored in compressed buckets.':
    '時間の経過に伴う測定データを、圧縮されたバケットに保存します。',
  'A fixed-size collection that drops its oldest documents when full.':
    '固定サイズのコレクションで、上限に達すると最も古いドキュメントから削除されます。',
  'Documents stored in _id order, for fast range reads and TTL.':
    'ドキュメントを _id 順に保存し、高速な範囲読み取りと TTL に対応します。',
  'A read-only result of an aggregation pipeline over another collection.':
    '別のコレクションに対する集計パイプラインの結果を、読み取り専用で表示します。',

  // Save script
  'Script saved for your team': 'スクリプトをチームに保存しました',
  'Script saved': 'スクリプトを保存しました',
  'Save this script to open it again from the Scripts panel.':
    'このスクリプトを保存すると、「スクリプト」パネルから再び開けます。',
  'Only owners and developers can save team scripts.':
    'チームスクリプトを保存できるのはオーナーと開発者のみです。',
  'Script name': 'スクリプト名',

  // Shell tabs
  'Rename script tab': 'スクリプトタブの名前を変更',
  'Copy script': 'スクリプトをコピー',
  'New script tab': '新しいスクリプトタブ',

  // Explain plan
  Returned: '返却数',
  'Keys examined': '検査したキー数',
  'Documents examined': '検査したドキュメント数',
  'This query reads every document in the collection. An index on the filtered fields lets MongoDB read only the matching ones.':
    'このクエリはコレクション内のすべてのドキュメントを読み取ります。フィルター対象のフィールドにインデックスがあれば、MongoDB は一致するドキュメントだけを読み取れます。',
  'Results are sorted in memory. An index whose keys match the sort returns them already in order.':
    '結果はメモリ内でソートされています。ソートと一致するキーを持つインデックスがあれば、結果は最初から順序どおりに返されます。',
  'per document returned': '件 (返却ドキュメント 1 件あたり)',
  'Execution time': '実行時間',
  'Index used': '使用されたインデックス',
  'plan rejected': '件のプランを却下',
  'plans rejected': '件のプランを却下',
  'Slot-based engine': 'スロットベース実行エンジン',
  'Classic engine': 'クラシック実行エンジン',
  'Winning plan': '採用されたプラン',
  'Pipeline stages': 'パイプラインステージ',
  'Explain plan': 'クエリプラン',
  'How MongoDB runs the query: the plan it chose, the indexes it used and how much it read.':
    'MongoDB がクエリをどのように実行するかを示します。選択したプラン、使用したインデックス、読み取った量を確認できます。',
  'Raw output': '生の出力',
  'Running explain…': 'explain を実行中…',
  'Execution stats': '実行統計',
  'All plans': 'すべてのプラン',
  'Query planner only': 'クエリプランナーのみ',

  // Values
  Object: 'オブジェクト',
  'Show more fields': 'さらにフィールドを表示',

  // Documents
  "You don't have permission to change documents.":
    'ドキュメントを変更する権限がありません。',
  'Views are read-only. Change the documents in the source collection.':
    'ビューは読み取り専用です。ドキュメントはソースコレクションで変更してください。',
  'Document copied': 'ドキュメントをコピーしました',
  'Insert document': 'ドキュメントを挿入',
  'Document deleted': 'ドキュメントを削除しました',
  'Failed to delete document': 'ドキュメントの削除に失敗しました',
  'Count unavailable': '件数を取得できません',
  '1 document': '1 件のドキュメント',
  'No documents to export.': 'エクスポートするドキュメントがありません。',
  'Document view': 'ドキュメントの表示形式',
  'The query could not be read': 'クエリを解析できませんでした',
  'The query failed': 'クエリが失敗しました',
  'This view returns no documents': 'このビューはドキュメントを返しません',
  'Its pipeline matches nothing in the source collection right now.':
    '現在、ビューのパイプラインに一致するドキュメントはソースコレクションにありません。',
  'Insert a document, or import a JSON or CSV file.':
    'ドキュメントを挿入するか、JSON または CSV ファイルをインポートしてください。',
  'Import file': 'ファイルをインポート',
  'No documents match this query':
    'このクエリに一致するドキュメントはありません',
  'Change the filter, or reset the query to see every document.':
    'フィルターを変更するか、クエリをリセットしてすべてのドキュメントを表示してください。',
  'Reset query': 'クエリをリセット',
  'Some documents on this page were too large to show in full. Use a projection to read fewer fields.':
    'このページの一部のドキュメントは大きすぎて全体を表示できませんでした。プロジェクションを使って読み取るフィールドを減らしてください。',
  'Delete document': 'ドキュメントの削除',
  'Are you sure you want to delete this document?':
    'このドキュメントを削除してもよろしいですか?',
  'Are you sure you want to delete {count} documents?':
    '{count} 件のドキュメントを削除してもよろしいですか?',
  'Are you sure you want to delete the document with _id':
    '次の _id を持つドキュメントを削除してもよろしいですか',
  List: 'リスト',

  // Schema
  'distinct value': '種類の値',
  'distinct values': '種類の値',
  'of documents': 'のドキュメントに存在',
  'Array items': '配列の要素',
  'Sample size': 'サンプルサイズ',
  'Generate validation rules': '検証ルールを生成',
  'Sampling documents…': 'ドキュメントをサンプリング中…',
  'No documents to analyze': '分析するドキュメントがありません',
  'Insert documents, or change the filter, to see the shape of this collection.':
    'このコレクションの構造を確認するには、ドキュメントを挿入するか、フィルターを変更してください。',
  'Analyzed {count} sampled documents':
    'サンプリングした {count} 件のドキュメントを分析',
  'Sample {count} documents': '{count} 件のドキュメントをサンプリング',
  'Analyze schema': 'スキーマを分析',
  '{count} top-level fields': 'トップレベルのフィールド {count} 個',
  '{value} average': '平均 {value}',

  // Performance and profiler
  'Collection scan': 'コレクションスキャン',
  'The threshold must be a whole number of milliseconds.':
    'しきい値はミリ秒単位の整数で指定してください。',
  'The sample rate must be between 1% and 100%.':
    'サンプルレートは 1% から 100% の範囲で指定してください。',
  'Profiler updated': 'プロファイラーを更新しました',
  Profiler: 'プロファイラー',
  'Slower than {duration}': '{duration} より遅い',
  'All operations': 'すべての操作',
  'Settings last until the database restarts.':
    '設定はデータベースが再起動するまで有効です。',
  'Failed to read the profiler': 'プロファイラーの読み取りに失敗しました',
  'The profiler records operations in system.profile, a 1 MB capped collection that keeps the newest entries. Slow operations and index suggestions below come from it.':
    'プロファイラーは操作を system.profile に記録します。system.profile は最新のエントリを保持する 1 MB の上限付きコレクションです。以下の低速操作とインデックスの提案は、このデータに基づいています。',
  Record: '記録',
  'Slow operation threshold': '低速操作のしきい値',
  'Recording every operation adds load to the database. Turn it back to slow operations when you are done.':
    'すべての操作を記録すると、データベースに負荷がかかります。終わったら「低速操作」に戻してください。',
  'A profile filter is set on this database, so it decides which operations are recorded:':
    'このデータベースにはプロファイルフィルターが設定されているため、記録される操作はこのフィルターで決まります:',
  'Reads {ratio} documents per result':
    '結果 1 件あたり {ratio} 件のドキュメントを読み取り',
  'Seen once': '1 回検出',
  'Seen {count} times': '{count} 回検出',
  Slowest: '最大',
  '{examined} documents read for {returned} returned':
    '{returned} 件の返却に対して {examined} 件のドキュメントを読み取り',
  'Index suggestions': 'インデックスの提案',
  'Indexes for recorded operations that scanned a whole collection or read far more documents than they returned. Fields matched exactly come first, then the sort, then ranges.':
    '記録された操作のうち、コレクション全体をスキャンしたものや、返却数よりはるかに多くのドキュメントを読み取ったものに向けたインデックスです。等価条件のフィールドを先頭に、次にソート、最後に範囲条件の順で並べます。',
  'Failed to analyze operations': '操作の分析に失敗しました',
  'Analyzing recorded operations...': '記録された操作を分析中...',
  'Based on the last {count} recorded operations.':
    '直近に記録された {count} 件の操作に基づいています。',
  'No operations recorded yet': 'まだ記録された操作はありません',
  'No index suggestions': 'インデックスの提案はありません',
  'Turn on the profiler for slow operations. Suggestions appear when one reads far more documents than it returns.':
    '低速操作を記録するようにプロファイラーをオンにしてください。返却数よりはるかに多くのドキュメントを読み取る操作があると、提案が表示されます。',
  'No slow operations recorded yet. Suggestions appear when one reads far more documents than it returns.':
    '低速操作はまだ記録されていません。返却数よりはるかに多くのドキュメントを読み取る操作があると、提案が表示されます。',
  'The last {count} recorded operations use indexes well.':
    '直近に記録された {count} 件の操作は、インデックスを適切に使用しています。',
  'Command that opened the cursor': 'カーソルを開いたコマンド',
  'Command copied': 'コマンドをコピーしました',
  'Slow operations': '低速操作',
  'The newest operations the profiler recorded. Open one to see its command and plan.':
    'プロファイラーが記録した最新の操作です。操作を開くと、コマンドとプランを確認できます。',
  'All collections': 'すべてのコレクション',
  'Any duration': 'すべての実行時間',
  'Failed to load recorded operations':
    '記録された操作の読み込みに失敗しました',
  'The profiler is off': 'プロファイラーはオフです',
  'No operations recorded': '記録された操作はありません',
  'Turn it on to record operations slower than the threshold, then come back to see them here.':
    'プロファイラーをオンにすると、しきい値より遅い操作が記録され、ここに表示されます。',
  'No recorded operations match these filters.':
    'これらのフィルターに一致する記録済みの操作はありません。',
  'Operations slower than {ms} ms appear here.':
    '{ms} ms より遅い操作がここに表示されます。',
  'Record slow operations': '低速操作を記録',
  Examined: '検査数',

  // Backups
  'Runs on a custom schedule': 'カスタムスケジュールで実行',
  'Runs weekly on {day} at {time} UTC': '毎週{day}の {time} (UTC) に実行',
  'Runs monthly on day {day} at {time} UTC':
    '毎月 {day} 日の {time} (UTC) に実行',
  'Runs daily at {time} UTC': '毎日 {time} (UTC) に実行',
  "You don't have permission to manage backups.":
    'バックアップを管理する権限がありません。',
  'Backup policy updated': 'バックアップポリシーを更新しました',
  'Failed to update backup policy': 'バックアップポリシーの更新に失敗しました',
  'Backup policy resumed': 'バックアップポリシーを再開しました',
  'Backup policy paused': 'バックアップポリシーを一時停止しました',
  'Restore started on a new database':
    '新しいデータベースへの復元を開始しました',
  'Select all backups': 'すべてのバックアップを選択',
  'Select backup': 'バックアップを選択',
  'Time (UTC)': '時刻 (UTC)',
  'Runs every day at 02:00 UTC, retained for 7 days':
    '毎日 02:00 (UTC) に実行、7 日間保持',
  'Remove custom policy': 'カスタムポリシーを削除',
  'Select a preset or add a custom policy.':
    'プリセットを選択するか、カスタムポリシーを追加してください。',
  'Change when this policy runs and how long its backups are kept. Backups it already took keep their current retention.':
    'このポリシーの実行タイミングとバックアップの保持期間を変更します。作成済みのバックアップには現在の保持期間がそのまま適用されます。',
  'A paused policy stops taking new backups. Its existing backups are kept until their retention expires.':
    '一時停止したポリシーでは新しいバックアップが作成されなくなります。既存のバックアップは保持期間が終了するまで保持されます。',
  '(UTC). This schedule was set through the API and can only be changed there.':
    '(UTC)。このスケジュールは API で設定されたため、API でのみ変更できます。',
  'Incremental backups can only be restored into this database.':
    '増分バックアップは、このデータベースにのみ復元できます。',
  'No other ready MongoDB database on the same version is available.':
    '同じバージョンで準備完了状態の MongoDB データベースが他にありません。',
  'Select a target database.': '復元先のデータベースを選択してください。',
  'Confirm the restore to continue.': '続行するには復元を確認してください。',
  'This database': 'このデータベース',
  'Replace all data in this database with the backup.':
    'このデータベースのすべてのデータをバックアップで置き換えます。',
  'Provision a separate database from the backup. This database keeps running unchanged.':
    'バックアップから別のデータベースをプロビジョニングします。このデータベースはそのまま稼働し続けます。',
  'Replace the data in another ready MongoDB database on the same version.':
    '同じバージョンで準備完了状態の別の MongoDB データベースのデータを置き換えます。',
  'I understand that a new database will be created from this backup and billed separately.':
    'このバックアップから新しいデータベースが作成され、別途課金されることを理解しています。',
  'I understand that all data in the selected database will be permanently replaced by this backup.':
    '選択したデータベースのすべてのデータが、このバックアップで完全に置き換えられることを理解しています。',
  'Restore this backup into this database, a new database, or another MongoDB database in this project.':
    'このバックアップを、このデータベース、新しいデータベース、またはこのプロジェクト内の別の MongoDB データベースに復元します。',
  'The new database uses the same version, compute tier and replica set size as this one, and is billed as a separate database.':
    '新しいデータベースは、このデータベースと同じバージョン、コンピュートティア、レプリカセットのメンバー数を使用し、別のデータベースとして課金されます。',

  // Collection settings
  operation: '操作',
  average: '(平均)',
  'Capped collection': '上限付きコレクション',
  'Clustered collection': 'クラスター化コレクション',
  'No problems found': '問題は見つかりませんでした',
  'Problems found': '問題が見つかりました',
  'indexes checked': '個のインデックスを検査済み',
  "You don't have permission to change this collection.":
    'このコレクションを変更する権限がありません。',
  'Failed to update collection': 'コレクションの更新に失敗しました',
  'Views cannot be renamed. Create a view with the new name and delete this one.':
    'ビューの名前は変更できません。新しい名前でビューを作成し、このビューを削除してください。',
  'Time series collections cannot be renamed.':
    '時系列コレクションの名前は変更できません。',
  'Collection renamed': 'コレクションの名前を変更しました',
  'Failed to rename collection': 'コレクションの名前の変更に失敗しました',
  'Failed to check collection': 'コレクションの検査に失敗しました',
  'View deleted': 'ビューを削除しました',
  'Collection deleted': 'コレクションを削除しました',
  'Loading collection…': 'コレクションを読み込み中…',
  'Collection details': 'コレクションの詳細',
  'Data size': 'データサイズ',
  'Storage size': 'ストレージサイズ',
  'Average document size': '平均ドキュメントサイズ',
  'Index size': 'インデックスサイズ',
  'Operations on this collection since the database server last started.':
    'データベースサーバーが最後に起動してからの、このコレクションに対する操作です。',
  'View definition': 'ビューの定義',
  'The source collection and the pipeline the view runs on every read.':
    'ソースコレクションと、ビューが読み取りのたびに実行するパイプラインです。',
  'Fix the pipeline before saving.':
    '保存する前にパイプラインを修正してください。',
  'View updated': 'ビューを更新しました',
  'Granularity can only move to a coarser unit. Documents older than the expiry are deleted automatically.':
    '粒度は、より粗い単位にのみ変更できます。有効期限より古いドキュメントは自動的に削除されます。',
  'Time series settings updated': '時系列の設定を更新しました',
  'Expire documents': 'ドキュメントの有効期限',
  'Delete documents whose clustered _id date is older than this. Leave empty to keep documents.':
    'クラスター化された _id の日付がこの期間より古いドキュメントを削除します。ドキュメントを保持する場合は空のままにします。',
  'Expiry updated': '有効期限を更新しました',
  'Capped size': '上限サイズ',
  'When the collection reaches either limit, the oldest documents are removed to make room.':
    'コレクションがいずれかの上限に達すると、最も古いドキュメントから削除されて空き領域が確保されます。',
  'Enter whole numbers; the size must be above zero.':
    '整数を入力してください。サイズは 0 より大きくする必要があります。',
  'Capped size updated': '上限サイズを更新しました',
  'Maximum size': '最大サイズ',
  'View name': 'ビュー名',
  'Rename collection': 'コレクション名の変更',
  'Applications that use the old name stop finding the collection after a rename.':
    '名前を変更すると、古い名前を使用しているアプリケーションはこのコレクションを見つけられなくなります。',
  'Check collection': 'コレクションを検査',
  'Scan the collection and its indexes for corruption and inconsistencies. A full check is slower and blocks writes while it runs.':
    'コレクションとそのインデックスをスキャンし、破損や不整合がないかを検査します。完全検査は時間がかかり、実行中は書き込みがブロックされます。',
  'Checking…': '検査中…',
  'Full check': '完全検査',
  'Run a check to see the result here.':
    '検査を実行すると、ここに結果が表示されます。',
  'Delete the view. The documents in its source collection stay.':
    'ビューを削除します。ソースコレクションのドキュメントは残ります。',
  'Permanently delete the collection, its documents and its indexes. This action cannot be undone.':
    'コレクションとそのドキュメント、インデックスを完全に削除します。この操作は元に戻せません。',
  'The documents in its source collection stay.':
    'ソースコレクションのドキュメントは残ります。',
  'All of its documents and indexes are permanently removed.':
    'すべてのドキュメントとインデックスが完全に削除されます。',

  // Shell
  'There is nothing more to show. Run a find() or aggregate() first.':
    'これ以上表示する結果はありません。先に find() または aggregate() を実行してください。',
  'Only database commands can be explained.':
    'explain を実行できるのはデータベースコマンドのみです。',
  'Explain works with find, aggregate, count, distinct, update, delete and findOneAnd… statements.':
    'explain は find、aggregate、count、distinct、update、delete、findOneAnd… の各ステートメントで使用できます。',
  'Script updated': 'スクリプトを更新しました',
  'Shell script': 'シェルスクリプト',

  // Validation
  "You don't have permission to change validation rules.":
    '検証ルールを変更する権限がありません。',
  'The collection has no documents to learn rules from.':
    'ルールを生成するためのドキュメントがコレクションにありません。',
  'Rules generated from {count} documents':
    '{count} 件のドキュメントからルールを生成しました',
  'Failed to sample documents': 'ドキュメントのサンプリングに失敗しました',
  'Validation rules removed': '検証ルールを削除しました',
  'Validation rules updated': '検証ルールを更新しました',
  'Failed to update validation rules': '検証ルールの更新に失敗しました',
  'Add rules to see which documents pass.':
    'ルールを追加すると、どのドキュメントがルールを満たすかを確認できます。',
  'Checking existing documents…': '既存のドキュメントを確認中…',
  'Every existing document passes these rules.':
    '既存のすべてのドキュメントがこのルールを満たしています。',
  'existing document fails these rules.':
    '件の既存ドキュメントがこのルールを満たしていません。',
  'existing documents fail these rules.':
    '件の既存ドキュメントがこのルールを満たしていません。',
  'Fix the rules before saving.': '保存する前にルールを修正してください。',
  'Validation rules': '検証ルール',
  'A query filter, usually a $jsonSchema, that every inserted or updated document must match.':
    '挿入または更新されるすべてのドキュメントが一致する必要があるクエリフィルターです (通常は $jsonSchema)。',
  'Generate from documents': 'ドキュメントから生成',
  'Validation level': '検証レベル',
  'Validation action': '検証アクション',
  'Save empty rules ({}) to remove validation.':
    '検証を解除するには、空のルール ({}) を保存してください。',
  'Check existing documents': '既存のドキュメントを確認',
  'A document that passes': 'ルールを満たすドキュメント',
  'No document passes these rules.':
    'このルールを満たすドキュメントはありません。',
  'No rules to check.': '確認するルールがありません。',
  'A document that fails': 'ルールを満たさないドキュメント',
  'No document fails these rules.':
    'このルールを満たさないドキュメントはありません。',
  Strict: '厳格',
  'Check every insert and update.': 'すべての挿入と更新を検証します。',
  Moderate: '緩やか',
  'Check inserts, and updates to documents that already pass. Existing invalid documents can still be updated.':
    '挿入と、すでにルールを満たしているドキュメントの更新を検証します。ルールを満たしていない既存のドキュメントは、引き続き更新できます。',
  'Keep the rules but check nothing.':
    'ルールは保持しますが、検証は行いません。',
  'Reject writes that break the rules.':
    'ルールに違反する書き込みを拒否します。',
  Warn: '警告',
  'Allow the write and record a warning in the server log.':
    '書き込みを許可し、サーバーログに警告を記録します。',
  'Error and log': 'エラーとログ記録',
  'Reject the write and also record it in the server log.':
    '書き込みを拒否し、サーバーログにも記録します。',

  // BSON type names (kept in Latin)
  Double: 'Double',
  Binary: 'Binary',
  UUID: 'UUID',
  Undefined: 'Undefined',
  ObjectId: 'ObjectId',
  Regex: 'Regex',
  DBPointer: 'DBPointer',
  Symbol: 'Symbol',
  'Code with scope': 'Code with scope',
  Int32: 'Int32',
  Int64: 'Int64',
  Decimal128: 'Decimal128',
  MinKey: 'MinKey',
  MaxKey: 'MaxKey',
  // Backups and settings
  'Add a secondary to use this write concern.': 'この書き込み保証を使うには、セカンダリを追加してください。',
  'Keeps a live copy of your data. A two-member replica set cannot elect a new primary on its own, so add another secondary for automatic failover.':
    'データの最新コピーを常に保持します。2 台構成のレプリカセットは単独で新しいプライマリを選出できないため、自動フェイルオーバーにはセカンダリをもう 1 台追加してください。',
  'Add secondaries to the replica set. Each secondary copies writes from the primary, and one is elected primary if the primary fails while a voting majority of members remains. Your connection string stays the same.':
    'レプリカセットにセカンダリを追加します。各セカンダリはプライマリの書き込みを複製し、プライマリに障害が発生した場合は、投票メンバーの過半数が残っていればいずれかが新しいプライマリに選出されます。接続文字列は変わりません。',
  'Enter a value between {min} and {max}.': '{min} から {max} までの値を入力してください。',
  'Enabling PITR will incur an additional charge of {amount} per month ({percent}% of your database price).':
    'PITR を有効にすると、月額 {amount} の追加料金が発生します (データベース料金の {percent}%)。',
  '/ {size} available': '/ {size} 利用可能',
  'Storage usage is unavailable right now.': 'ストレージ使用量は現在取得できません。',
  'Change the compute tier for every member of the replica set. Members are resized one at a time. The primary steps down once, so open connections close and drivers reconnect and retry eligible operations. The connection string stays the same.':
    'レプリカセットの全メンバーのコンピュートティアを変更します。メンバーは 1 台ずつリサイズされます。プライマリが一度だけステップダウンするため、開いている接続は閉じられ、ドライバーが再接続して対象の操作を再試行します。接続文字列は変わりません。',
  'At cutover, open connections are closed. MongoDB drivers reconnect on their own and retry eligible reads and writes.':
    '切り替え時に、開いている接続は閉じられます。MongoDB ドライバーは自動で再接続し、対象の読み取りと書き込みを再試行します。',
  'The feature compatibility version is raised to the new version once the upgrade completes.':
    'アップグレードが完了すると、機能互換性バージョン (FCV) が新しいバージョンに引き上げられます。',
  'Check that your MongoDB drivers support the target version.':
    'お使いの MongoDB ドライバーが対象バージョンに対応していることを確認してください。',
  'Secondary {number}': 'セカンダリ {number}',
  'Retained for {count} days': '{count} 日間保持',
  '{count} backups selected': '{count} 件のバックアップを選択中',
  '1 backup selected': '1 件のバックアップを選択中',
  'Custom policy {number}': 'カスタムポリシー {number}',
  'Preset policies': 'プリセットポリシー',
  'Custom policies': 'カスタムポリシー',
  'Policy name': 'ポリシー名',
  'Day of week': '曜日',
  'Day of month': '毎月の実行日',
  'Unnamed policy': '名前未設定のポリシー',
  'Hourly backup': '毎時バックアップ',
  'Daily backup': '日次バックアップ',
  'Weekly backup': '週次バックアップ',
  'Monthly backup': '月次バックアップ',
  'Backup policies could not be loaded': 'バックアップポリシーを読み込めませんでした',
  'Backups could not be loaded': 'バックアップを読み込めませんでした',
  'Database settings could not be loaded': 'データベース設定を読み込めませんでした',
  'The plan MongoDB picks for the query and the indexes it uses. The query itself does not run.':
    'MongoDB がクエリに選ぶプランと、使用するインデックスです。クエリ自体は実行されません。',
  'Connections open to this database at the latest metrics sample.':
    '最新のメトリクスサンプル時点でこのデータベースに開いている接続です。',
  'Data and indexes this database stores on disk, from the storage stats of its collections, compared to provisioned capacity.':
    'このデータベースがディスクに保存しているデータとインデックスです。各コレクションのストレージ統計から算出し、プロビジョニングされた容量と比較します。',
  'Documents stored in this database and their average size, from the storage stats of its collections. Time series collections count their buckets, not their measurements.':
    'このデータベースに保存されているドキュメントとその平均サイズです。各コレクションのストレージ統計から算出します。時系列コレクションは測定値ではなくバケットを数えます。',
  'Connections are not available in the Console':
    'コンソールでは接続を表示できません',
  'Listing and ending connections needs $currentOp and killOp, which the Console cannot run on this database. Connect with mongosh and run db.currentOp() to see them. The Monitor tab charts how many connections are open.':
    '接続の一覧表示と終了には $currentOp と killOp が必要ですが、コンソールではこのデータベースでこれらを実行できません。mongosh で接続し、db.currentOp() を実行して確認してください。開いている接続の数は Monitor タブのグラフで確認できます。',
  'The Console cannot read or change the profiler on this database, because it cannot run the profile command. To record slow operations, connect with mongosh and run db.setProfilingLevel(1, { slowms: 100 }). Operations it records appear below.':
    'コンソールは profile コマンドを実行できないため、このデータベースのプロファイラーを読み取ることも変更することもできません。遅い操作を記録するには、mongosh で接続し db.setProfilingLevel(1, { slowms: 100 }) を実行してください。記録された操作は下に表示されます。',
  'Operations the profiler records appear here. It records nothing until it is turned on.':
    'プロファイラーが記録した操作がここに表示されます。オンにするまでは何も記録されません。',
  'Renaming needs the renameCollection command, which the Console cannot run on this database. Connect with mongosh to rename the collection.':
    '名前の変更には renameCollection コマンドが必要ですが、コンソールではこのデータベースで実行できません。コレクション名を変更するには mongosh で接続してください。',
  'Checking needs the validate command, which the Console cannot run on this database. Connect with mongosh and run db.collection.validate().':
    'チェックには validate コマンドが必要ですが、コンソールではこのデータベースで実行できません。mongosh で接続し db.collection.validate() を実行してください。',
  'Custom field': 'カスタムフィールド',
  'This filter uses operators the filter list cannot show. Edit it in Advanced.':
    'このフィルターには、フィルター一覧で表示できない演算子が含まれています。詳細設定で編集してください。',
  'Hide the query editor': 'クエリエディターを非表示',
  'Write the query as text, with projection, sort and other options':
    '射影、ソートなどのオプションを含めて、クエリをテキストで記述します',
}
