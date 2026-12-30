/**
 * Japanese translations for the Appwrite Errors (error tracking) feature.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const jaErrorsDictionary: Record<string, string> = {
  // List page
  'Search issues...': '問題を検索...',
  issues: '問題',
  'No issues yet': '問題はまだありません',
  'Untitled issue': '無題の問題',
  Issue: '問題',

  // Status and level badges
  Ignored: '無視済み',
  Muted: 'ミュート済み',
  Unresolved: '未解決',
  Fatal: '致命的',

  // Usage chart
  'No events in this period': 'この期間にイベントはありません',

  // Issue settings
  'Notes updated': 'メモを更新しました',
  'Issue deleted': '問題を削除しました',
  Assignee: '担当者',
  'Delete issue': '問題を削除',
  'Are you sure you want to delete this issue? This action cannot be undone.':
    'この問題を削除してもよろしいですか? この操作は元に戻せません。',

  // Issue overview
  'Users affected': '影響を受けたユーザー',
  'View all events': 'すべてのイベントを表示',
  Unresolve: '未解決に戻す',
  Resolve: '解決',
  Ignore: '無視',
  Exception: '例外',
  'Recent events': '最近のイベント',
  'First release': '初回リリース',
  Unhandled: '未処理',
  Handled: '処理済み',

  // Context menu

  // Event detail drawer
  Culprit: '原因',

  // Stack trace
  'No stack trace available.': '利用可能なスタックトレースがありません。',
  'Unknown file': '不明なファイル',

  // Tags
  'No tags yet': 'タグはまだありません',

  // Events tab
  'No events yet': 'イベントはまだありません',

  // Overview chart
  // Console pages
  Regressed: '再発',
  'Resolve in release': 'リリースで解決',
  'Until a date': '指定日まで',
  'Until more events arrive': 'イベントがさらに届くまで',
  Assign: '担当者を設定',
  Unassign: '担当を解除',
  'Ignore issue': 'イシューを無視',
  'Only events from this release or a later one reopen the issue.':
    'このリリース以降のイベントだけがイシューを再オープンします。',
  'The issue reopens if it happens again after this date.':
    'この日以降に再発すると、イシューは再オープンされます。',
  'The issue reopens once this many more events arrive.':
    'この件数のイベントがさらに届くと、イシューは再オープンされます。',
  Until: '期限',
  'In app': 'アプリのコード',
  'Show all frames': 'すべてのフレームを表示',
  'Show app frames only': 'アプリのフレームのみ表示',
  Breadcrumbs: 'ブレッドクラム',
  Contexts: 'コンテキスト',
  'Additional data': '追加データ',
  'Events of this issue over the selected period.':
    '選択した期間のこのイシューのイベント。',
  'Error events your apps reported over the selected period.':
    '選択した期間にアプリが報告したエラーイベント。',
  'Issue not found': 'イシューが見つかりません',
  'Back to issues': 'イシュー一覧に戻る',
  'Events of this issue will appear here.':
    'このイシューのイベントがここに表示されます。',
  'Tags your apps send with events will appear here.':
    'アプリがイベントと一緒に送信したタグがここに表示されます。',
  'Share of the issue events that carry each tag.':
    '各タグを含むイベントがイシュー全体に占める割合。',
  Values: '値',
  'How the values of this tag are spread over the events.':
    'このタグの値がイベント間でどう分布しているか。',
  'No values recorded for this tag.': 'このタグの値は記録されていません。',
  'Notes for your team: what was found, or what is planned.':
    'チーム向けのメモ: 判明したことや予定している対応。',
  'Delete the issue and its status, assignee and notes. A new event of the same error opens it again.':
    'イシューとそのステータス、担当者、メモを削除します。同じエラーの新しいイベントが届くと再びオープンされます。',
  'Resolved in release': '解決したリリース',
  'Ignored until': '無視の期限',
  'Reopens at': '再オープンまで',
  'Last release': '最新のリリース',
  'View tag values': 'タグの値を表示',
  'No issues match your filters': 'フィルターに一致するイシューはありません',
  'Errors your apps report through an Appwrite SDK will appear here.':
    'アプリが Appwrite SDK で報告したエラーがここに表示されます。',
  // Releases
  'Release updated': 'リリースを更新しました',
  'Release created': 'リリースを作成しました',
  'Update release': 'リリースを更新',
  'Create release': 'リリースを作成',
  'The release value your apps send with their events. It cannot change once created.':
    'アプリがイベントと一緒に送信する release の値です。作成後は変更できません。',
  Released: 'リリース日',
  'Releases are ordered by this date.': 'リリースはこの日付順に並びます。',
  'Releases are ordered by this date. Leave it empty to use now.':
    'リリースはこの日付順に並びます。空欄の場合は現在時刻が使われます。',
  'Release deleted': 'リリースを削除しました',
  "You don't have permission to manage releases.":
    'リリースを管理する権限がありません。',
  'Open release link': 'リリースのリンクを開く',
  releases: '件のリリース',
  'No releases yet': 'リリースはまだありません',
  'Create a release for each version you ship, so issues can be resolved in it.':
    '出荷するバージョンごとにリリースを作成すると、そのリリースでイシューを解決済みにできます。',
  'Delete release': 'リリースを削除',
  'Error events that name this release keep it. This action cannot be undone.':
    'このリリースを指定しているエラーイベントはそのまま残ります。この操作は元に戻せません。',
  'No unresolved issues': '未解決のイシューはありません',
  'New errors your apps report through an Appwrite SDK appear here. Resolved, ignored and muted issues are under the status filter.':
    'アプリが Appwrite SDK で報告した新しいエラーがここに表示されます。解決済み、無視、ミュートのイシューはステータスフィルターで表示できます。',
}
