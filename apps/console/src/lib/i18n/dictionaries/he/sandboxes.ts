/**
 * Hebrew translations for the Sandboxes product (live workspaces with a
 * terminal and a file browser: sandboxes list, create dialog and detail).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heSandboxesDictionary: Record<string, string> = {
  // Navigation and titles
  Sandboxes: 'Sandboxes',
  sandboxes: 'sandboxes',
  'Back to sandboxes': 'חזרה ל-Sandboxes',
  'Sandbox ID': 'מזהה Sandbox',
  'Sandbox not found': 'ה-Sandbox לא נמצא',
  'This sandbox may have been deleted, or it was idle long enough to be deleted.':
    'ייתכן שה-Sandbox נמחק, או שלא היה בשימוש מספיק זמן כדי להימחק.',

  // List and empty state
  'Run code in a sandbox': 'הרצת קוד ב-Sandbox',
  'A sandbox is a live workspace with a terminal and a file system. Create one to run commands, start processes and manage files, from the Console or the API.':
    'Sandbox הוא סביבת עבודה חיה עם טרמינל ומערכת קבצים. צרו אחד כדי להריץ פקודות, להפעיל תהליכים ולנהל קבצים, מה-Console או מה-API.',
  Creating: 'בתהליך יצירה',
  "You don't have permission to create sandboxes.":
    'אין לכם הרשאה ליצור Sandboxes.',

  // Create dialog
  'Create sandbox': 'יצירת Sandbox',
  'A live workspace you can open a terminal in, run commands in and manage files in. It stops after it has been idle for 15 minutes and keeps its files.':
    'סביבת עבודה חיה שאפשר לפתוח בה טרמינל, להריץ פקודות ולנהל קבצים. היא נעצרת אחרי 15 דקות ללא פעילות ושומרת על הקבצים שלה.',
  'One NAME=value per line. Every command, process and terminal in the sandbox inherits them. They are stored encrypted and never shown again.':
    'NAME=value אחד בכל שורה. כל פקודה, תהליך וטרמינל ב-Sandbox יורשים אותם. הם נשמרים מוצפנים ולא מוצגים שוב.',
  'Use NAME=value. Names use letters, digits and underscores, cannot start with a digit or SANDBOX_.':
    'השתמשו ב-NAME=value. שמות מכילים אותיות, ספרות וקווים תחתונים, ואינם יכולים להתחיל בספרה או ב-SANDBOX_.',
  'A sandbox takes at most 100 variables.': 'Sandbox מקבל עד 100 משתנים.',
  'Sandbox created': 'ה-Sandbox נוצר',

  // Delete
  'Delete sandbox': 'מחיקת Sandbox',
  'The sandbox, its files and its processes are deleted. This cannot be undone.':
    'ה-Sandbox, הקבצים שלו והתהליכים שלו יימחקו. לא ניתן לבטל פעולה זו.',
  'Sandbox deleted': 'ה-Sandbox נמחק',

  // Detail
  'Sandbox failed to start': 'הפעלת ה-Sandbox נכשלה',
  'Delete it and create a new one.': 'מחקו אותו וצרו חדש.',
  "You don't have permission to run commands in sandboxes.":
    'אין לכם הרשאה להריץ פקודות ב-Sandboxes.',

  // Terminal
  'Starting terminal...': 'הטרמינל מופעל...',
  'Restart terminal': 'הפעלה מחדש של הטרמינל',
  'Process exited with code': 'התהליך הסתיים עם קוד',

  // Files
  Workspace: 'סביבת עבודה',
  'This folder is empty.': 'התיקייה ריקה.',
  'Files can be at most 5 MB.': 'גודל קובץ מוגבל ל-5 MB.',
  'Delete folder': 'מחיקת תיקייה',
  'Folder deleted': 'התיקייה נמחקה',
  'The folder and everything in it are deleted.':
    'התיקייה וכל מה שבתוכה יימחקו.',
  'The file is deleted from the sandbox.': 'הקובץ יימחק מה-Sandbox.',

  // Ports
  Ports: 'פורטים',
  'Servers you start in the sandbox show up here. Ports are private until you make them public, which gives them a URL anyone can open.':
    'שרתים שתפעילו ב-Sandbox יופיעו כאן. פורטים פרטיים עד שתהפכו אותם לציבוריים, ואז הם מקבלים כתובת שכל אחד יכול לפתוח.',
  'Make public': 'הפיכה לציבורי',
  'Make private': 'הפיכה לפרטי',
  'Port is public': 'הפורט ציבורי',
  'Port is private': 'הפורט פרטי',
  'Nothing listens on this port right now.': 'כרגע שום דבר לא מאזין לפורט הזה.',
  'Nothing listens on a port yet. Start a server in the terminal, for example npm run dev, and it appears here.':
    'עדיין שום דבר לא מאזין לפורט. הפעילו שרת בטרמינל, למשל npm run dev, והוא יופיע כאן.',

  // Stop and start
  Stopping: 'בעצירה',
  'Saved files': 'קבצים שמורים',
  'Sandbox stopped': 'ה-Sandbox נעצר',
  'Sandbox started': 'ה-Sandbox הופעל',
  'Stop sandbox': 'עצירת Sandbox',
  'Its files are saved and its compute is freed. Running processes and open terminals end. Start it again to pick up where you left off.':
    'הקבצים שלו נשמרים ומשאבי המחשוב משתחררים. תהליכים שרצים וטרמינלים פתוחים מסתיימים. הפעילו אותו שוב כדי להמשיך מאיפה שעצרתם.',

  // Workspace
  'This sandbox is stopped': 'ה-Sandbox הזה עצור',
  'Its files are saved and its compute is freed. Start it to get the same workspace back. Processes that were running do not come back.':
    'הקבצים שלו שמורים ומשאבי המחשוב שוחררו. הפעילו אותו כדי לחזור לאותה סביבת עבודה. תהליכים שרצו לא יחזרו.',
  'Start sandbox': 'הפעלת Sandbox',
  'Creating sandbox': 'יוצרים את ה-Sandbox',
  'This takes longer when no warm sandbox is free.':
    'זה לוקח יותר זמן כשאין Sandbox מוכן מראש שפנוי.',
  'Starting sandbox': 'מפעילים את ה-Sandbox',
  'Restoring saved files. Larger workspaces take longer.':
    'משחזרים את הקבצים השמורים. סביבות עבודה גדולות יותר לוקחות יותר זמן.',
  'Saving files and stopping': 'שומרים קבצים ועוצרים',
  'Larger workspaces take longer to save.':
    'שמירה של סביבות עבודה גדולות יותר לוקחת יותר זמן.',
  'Deleting sandbox': 'מוחקים את ה-Sandbox',
  'Removing its files and processes.': 'מסירים את הקבצים והתהליכים שלו.',
  'You can leave this page, it keeps going.':
    'אפשר לעזוב את הדף, התהליך ממשיך.',
  'Close terminal': 'סגירת הטרמינל',
  'Close a terminal to open another.': 'סגרו טרמינל כדי לפתוח טרמינל נוסף.',
  'New preview available': 'תצוגה מקדימה חדשה זמינה',
  'Stops when idle for': 'נעצר אחרי חוסר פעילות של',
  'Search sizes': 'חיפוש גדלים',
  'No sizes found': 'לא נמצאו גדלים',
  'Environment variables and ID': 'משתני סביבה ומזהה',
  'No sandboxes match this filter': 'אין Sandboxes שתואמים לסינון הזה',
  'Pick another status to see the rest.': 'בחרו סטטוס אחר כדי לראות את השאר.',
  Sandbox: 'Sandbox',

  // Fork
  Fork: 'פורק',
  'Fork sandbox': 'יצירת פורק של Sandbox',
  'Sandbox forked': 'נוצר פורק של ה-Sandbox',
  'A new sandbox starts with every file this one has now, and the same size, timeouts and variables. From then on the two are independent. Running processes are not copied.':
    'Sandbox חדש יתחיל עם כל הקבצים שיש ב-Sandbox הזה עכשיו, ועם אותם גודל, Timeouts ומשתנים. מאותו רגע השניים עצמאיים. תהליכים שרצים לא מועתקים.',
  'Its files are saved first, which pauses new requests to it for a moment.':
    'הקבצים שלו נשמרים קודם, ולכן בקשות חדשות אליו מושהות לרגע.',
}
