/**
 * Hebrew translations for the Appwrite Errors (error tracking) feature.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heErrorsDictionary: Record<string, string> = {
  // List page
  'Search issues...': 'חיפוש בעיות...',
  issues: 'בעיות',
  'No issues yet': 'אין בעיות עדיין',
  'Untitled issue': 'בעיה ללא כותרת',
  Issue: 'בעיה',

  // Status and level badges
  Ignored: 'בהתעלמות',
  Muted: 'מושתקת',
  Unresolved: 'לא נפתרה',
  Fatal: 'קריטי',

  // Usage chart
  'No events in this period': 'אין אירועים בתקופה זו',

  // Issue settings
  'Notes updated': 'ההערות עודכנו',
  'Issue deleted': 'הבעיה נמחקה',
  Assignee: 'אחראי',
  'Delete issue': 'מחיקת בעיה',
  'Are you sure you want to delete this issue? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק בעיה זו? פעולה זו אינה ניתנת לביטול.',

  // Issue overview
  'Users affected': 'משתמשים שהושפעו',
  'View all events': 'צפייה בכל האירועים',
  Unresolve: 'ביטול פתרון',
  Resolve: 'פתרון',
  Ignore: 'התעלמות',
  Exception: 'חריגה',
  'Recent events': 'אירועים אחרונים',
  'First release': 'גרסה ראשונה',
  Unhandled: 'לא מטופל',
  Handled: 'מטופל',

  // Context menu

  // Event detail drawer
  Culprit: 'מקור',

  // Stack trace
  'No stack trace available.': 'אין עקבות מחסנית זמינות.',
  'Unknown file': 'קובץ לא ידוע',

  // Tags
  'No tags yet': 'אין תגיות עדיין',

  // Events tab
  'No events yet': 'אין אירועים עדיין',

  // Overview chart
  // Console pages
  Regressed: 'חזרה',
  'Resolve in release': 'סימון כנפתרה בגרסה',
  'Until a date': 'עד תאריך',
  'Until more events arrive': 'עד שיגיעו אירועים נוספים',
  Assign: 'הקצאה',
  Unassign: 'ביטול הקצאה',
  'Ignore issue': 'התעלמות מהבעיה',
  'Only events from this release or a later one reopen the issue.':
    'רק אירועים מהגרסה הזו או מגרסה מאוחרת יותר יפתחו את הבעיה מחדש.',
  'The issue reopens if it happens again after this date.':
    'הבעיה תיפתח מחדש אם תחזור אחרי התאריך הזה.',
  'The issue reopens once this many more events arrive.':
    'הבעיה תיפתח מחדש כשיגיע מספר האירועים הנוסף הזה.',
  Until: 'עד',
  'In app': 'בקוד האפליקציה',
  'Show all frames': 'הצגת כל המסגרות',
  'Show app frames only': 'הצגת מסגרות האפליקציה בלבד',
  Breadcrumbs: 'פירורי לחם',
  Contexts: 'הקשרים',
  'Additional data': 'נתונים נוספים',
  'Events of this issue over the selected period.':
    'אירועי הבעיה בתקופה שנבחרה.',
  'Error events your apps reported over the selected period.':
    'אירועי שגיאה שהאפליקציות שלכם דיווחו בתקופה שנבחרה.',
  'Issue not found': 'הבעיה לא נמצאה',
  'Back to issues': 'חזרה לבעיות',
  'Events of this issue will appear here.': 'אירועי הבעיה יופיעו כאן.',
  'Tags your apps send with events will appear here.':
    'תגיות שהאפליקציות שלכם שולחות עם אירועים יופיעו כאן.',
  'Share of the issue events that carry each tag.':
    'החלק מאירועי הבעיה שנושאים כל תגית.',
  Values: 'ערכים',
  'How the values of this tag are spread over the events.':
    'איך ערכי התגית הזו מתפזרים בין האירועים.',
  'No values recorded for this tag.': 'לא נרשמו ערכים לתגית הזו.',
  'Notes for your team: what was found, or what is planned.':
    'הערות לצוות: מה נמצא או מה מתוכנן.',
  'Delete the issue and its status, assignee and notes. A new event of the same error opens it again.':
    'מחיקת הבעיה, הסטטוס, האחראי וההערות שלה. אירוע חדש של אותה שגיאה יפתח אותה מחדש.',
  'Resolved in release': 'נפתרה בגרסה',
  'Ignored until': 'בהתעלמות עד',
  'Reopens at': 'נפתחת מחדש אחרי',
  'Last release': 'גרסה אחרונה',
  'View tag values': 'הצגת ערכי התגיות',
  'No issues match your filters': 'אין בעיות שתואמות למסננים',
  'Errors your apps report through an Appwrite SDK will appear here.':
    'שגיאות שהאפליקציות שלכם מדווחות דרך Appwrite SDK יופיעו כאן.',
  // Releases
  'Release updated': 'הגרסה עודכנה',
  'Release created': 'הגרסה נוצרה',
  'Update release': 'עדכון גרסה',
  'Create release': 'יצירת גרסה',
  'The release value your apps send with their events. It cannot change once created.':
    'ערך ה-release שהאפליקציות שלכם שולחות עם האירועים. אי אפשר לשנות אותו אחרי היצירה.',
  Released: 'תאריך שחרור',
  'Releases are ordered by this date.': 'הגרסאות ממוינות לפי התאריך הזה.',
  'Releases are ordered by this date. Leave it empty to use now.':
    'הגרסאות ממוינות לפי התאריך הזה. השאירו ריק כדי להשתמש בזמן הנוכחי.',
  'Release deleted': 'הגרסה נמחקה',
  "You don't have permission to manage releases.": 'אין לכם הרשאה לנהל גרסאות.',
  'Open release link': 'פתיחת הקישור של הגרסה',
  releases: 'גרסאות',
  'No releases yet': 'אין גרסאות עדיין',
  'Create a release for each version you ship, so issues can be resolved in it.':
    'צרו גרסה לכל גרסה שאתם משחררים, כדי שאפשר יהיה לסמן בעיות כנפתרו בה.',
  'Delete release': 'מחיקת גרסה',
  'Error events that name this release keep it. This action cannot be undone.':
    'אירועי שגיאה שמציינים את הגרסה הזו ישמרו אותה. אי אפשר לבטל את הפעולה.',
  'No unresolved issues': 'אין בעיות פתוחות',
  'New errors your apps report through an Appwrite SDK appear here. Resolved, ignored and muted issues are under the status filter.':
    'שגיאות חדשות שהאפליקציות שלכם מדווחות דרך Appwrite SDK יופיעו כאן. בעיות שנפתרו, שמתעלמים מהן או שהושתקו נמצאות במסנן הסטטוס.',
}
