/**
 * Japanese translations for the Sandboxes product (live workspaces with a
 * terminal and a file browser: sandboxes list, create dialog and detail).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaSandboxesDictionary: Record<string, string> = {
  // Navigation and titles
  Sandboxes: 'サンドボックス',
  sandboxes: 'サンドボックス',
  'Back to sandboxes': 'サンドボックス一覧に戻る',
  'Sandbox ID': 'サンドボックス ID',
  'Sandbox not found': 'サンドボックスが見つかりません',
  'This sandbox may have been deleted, or it was idle long enough to be deleted.':
    'このサンドボックスは削除されたか、使用されない時間が続いたため削除された可能性があります。',

  // List and empty state
  'Run code in a sandbox': 'サンドボックスでコードを実行',
  'A sandbox is a live workspace with a terminal and a file system. Create one to run commands, start processes and manage files, from the Console or the API.':
    'サンドボックスは、ターミナルとファイルシステムを備えたライブのワークスペースです。作成すると、Console または API からコマンドの実行、プロセスの起動、ファイルの管理ができます。',
  Creating: '作成中',
  "You don't have permission to create sandboxes.":
    'サンドボックスを作成する権限がありません。',

  // Create dialog
  'Create sandbox': 'サンドボックスを作成',
  'A live workspace you can open a terminal in, run commands in and manage files in. It stops after it has been idle for 15 minutes and keeps its files.':
    'ターミナルを開き、コマンドを実行し、ファイルを管理できるライブのワークスペースです。15 分間使用されないと停止し、ファイルは保持されます。',
  'One NAME=value per line. Every command, process and terminal in the sandbox inherits them. They are stored encrypted and never shown again.':
    '1 行に 1 つずつ NAME=value の形式で入力します。サンドボックス内のすべてのコマンド、プロセス、ターミナルに引き継がれます。暗号化して保存され、再表示されることはありません。',
  'Use NAME=value. Names use letters, digits and underscores, cannot start with a digit or SANDBOX_.':
    'NAME=value の形式で入力してください。名前には英字、数字、アンダースコアを使用でき、数字または SANDBOX_ で始めることはできません。',
  'A sandbox takes at most 100 variables.':
    'サンドボックスに設定できる変数は最大 100 個です。',
  'Sandbox created': 'サンドボックスを作成しました',

  // Delete
  'Delete sandbox': 'サンドボックスを削除',
  'The sandbox, its files and its processes are deleted. This cannot be undone.':
    'サンドボックスとそのファイル、プロセスが削除されます。この操作は元に戻せません。',
  'Sandbox deleted': 'サンドボックスを削除しました',

  // Detail
  'Sandbox failed to start': 'サンドボックスの起動に失敗しました',
  'Delete it and create a new one.': '削除して、新しく作成してください。',
  "You don't have permission to run commands in sandboxes.":
    'サンドボックスでコマンドを実行する権限がありません。',

  // Terminal
  'Starting terminal...': 'ターミナルを起動しています...',
  'Restart terminal': 'ターミナルを再起動',
  'Process exited with code': 'プロセスが終了しました。終了コード',

  // Files
  Workspace: 'ワークスペース',
  'This folder is empty.': 'このフォルダーは空です。',
  'Files can be at most 5 MB.': 'ファイルサイズの上限は 5 MB です。',
  'Delete folder': 'フォルダーを削除',
  'Folder deleted': 'フォルダーを削除しました',
  'The folder and everything in it are deleted.':
    'フォルダーとその中のすべてが削除されます。',
  'The file is deleted from the sandbox.':
    'ファイルがサンドボックスから削除されます。',

  // Ports
  Ports: 'ポート',
  'Servers you start in the sandbox show up here. Ports are private until you make them public, which gives them a URL anyone can open.':
    'サンドボックスで起動したサーバーはここに表示されます。ポートは公開するまで非公開で、公開すると誰でも開けるURLが付与されます。',
  'Make public': '公開する',
  'Make private': '非公開にする',
  'Port is public': 'ポートを公開しました',
  'Port is private': 'ポートを非公開にしました',
  'Nothing listens on this port right now.':
    '現在このポートで待ち受けているものはありません。',
  'Nothing listens on a port yet. Start a server in the terminal, for example npm run dev, and it appears here.':
    'まだどのポートでも待ち受けていません。ターミナルでサーバー（例: npm run dev）を起動すると、ここに表示されます。',

  // Stop and start
  Stopping: '停止中',
  'Saved files': '保存済みのファイル',
  'Sandbox stopped': 'サンドボックスを停止しました',
  'Sandbox started': 'サンドボックスを起動しました',
  'Stop sandbox': 'サンドボックスを停止',
  'Its files are saved and its compute is freed. Running processes and open terminals end. Start it again to pick up where you left off.':
    'ファイルが保存され、コンピュートリソースが解放されます。実行中のプロセスと開いているターミナルは終了します。再度起動すると、中断したところから再開できます。',

  // Workspace
  'This sandbox is stopped': 'このサンドボックスは停止しています',
  'Its files are saved and its compute is freed. Start it to get the same workspace back. Processes that were running do not come back.':
    'ファイルは保存され、コンピュートリソースは解放されています。起動すると同じワークスペースに戻れます。実行中だったプロセスは復元されません。',
  'Start sandbox': 'サンドボックスを起動',
  'Creating sandbox': 'サンドボックスを作成しています',
  'This takes longer when no warm sandbox is free.':
    '待機中のサンドボックスに空きがない場合は時間がかかります。',
  'Starting sandbox': 'サンドボックスを起動しています',
  'Restoring saved files. Larger workspaces take longer.':
    '保存済みのファイルを復元しています。ワークスペースが大きいほど時間がかかります。',
  'Saving files and stopping': 'ファイルを保存して停止しています',
  'Larger workspaces take longer to save.':
    'ワークスペースが大きいほど保存に時間がかかります。',
  'Deleting sandbox': 'サンドボックスを削除しています',
  'Removing its files and processes.': 'ファイルとプロセスを削除しています。',
  'You can leave this page, it keeps going.':
    'このページを離れても処理は続行されます。',
  'Close terminal': 'ターミナルを閉じる',
  'Close a terminal to open another.':
    '別のターミナルを開くには、いずれかを閉じてください。',
  'New preview available': '新しいプレビューを利用できます',
  'Stops when idle for': 'アイドル時に停止するまで',
  'Search sizes': 'サイズを検索',
  'No sizes found': 'サイズが見つかりません',
  'Environment variables and ID': '環境変数と ID',
  'No sandboxes match this filter':
    'このフィルターに一致するサンドボックスはありません',
  'Pick another status to see the rest.':
    '別のステータスを選ぶと、ほかのサンドボックスを表示できます。',
  Sandbox: 'サンドボックス',

  // Fork
  Fork: 'フォーク',
  'Fork sandbox': 'サンドボックスをフォーク',
  'Sandbox forked': 'サンドボックスをフォークしました',
  'A new sandbox starts with every file this one has now, and the same size, timeouts and variables. From then on the two are independent. Running processes are not copied.':
    '新しいサンドボックスが、このサンドボックスの現在のすべてのファイルと、同じサイズ、タイムアウト、変数で起動します。以降、2 つは互いに独立します。実行中のプロセスはコピーされません。',
  'Its files are saved first, which pauses new requests to it for a moment.':
    '先にファイルが保存されるため、このサンドボックスへの新しいリクエストが一時的に止まります。',
}
