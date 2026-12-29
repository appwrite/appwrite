/**
 * Hebrew translations for global shared UI components.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heSharedUiDictionary: Record<string, string> = {
  // Error formatting (toast titles and static messages) // pragma: allowlist secret
  Error: 'שגיאה',
  'Diagnostics and advertising': 'אבחון ופרסום',
  'Crash diagnostics and advertising measurement to help us improve Appwrite and measure campaigns.':
    'שולחים נתוני קריסות ומדידת פרסום כדי לשפר את Appwrite ולמדוד קמפיינים.',
  'Not Found': 'לא נמצא',
  'Access Denied': 'הגישה נדחתה',
  Forbidden: 'אין הרשאה',
  'Invalid Request': 'בקשה לא תקינה',
  'Server Error': 'שגיאת שרת',
  'Connection Error': 'שגיאת חיבור',
  'Request Timeout': 'חריגת זמן בבקשה',
  'Database timed out. Try adjusting your queries or adding an index.':
    'מסד הנתונים חרג מזמן ההמתנה. נסו להתאים את השאילתות או להוסיף אינדקס.',
  'Something went wrong. Please try again.': 'משהו השתבש. נסו שוב.',
  'The requested resource could not be found. It may have been deleted or you may not have permission to access it.':
    'המשאב המבוקש לא נמצא. ייתכן שהוא נמחק או שאין לכם הרשאה לגשת אליו.',
  'You do not have permission to perform this action. Please contact your administrator if you believe this is an error.':
    'אין לכם הרשאה לבצע פעולה זו. פנו למנהל המערכת אם לדעתכם מדובר בטעות.',
  'You do not have permission to access this resource.':
    'אין לכם הרשאה לגשת למשאב זה.',
  'The request is invalid. Please check your input and try again.':
    'הבקשה אינה תקינה. בדקו את הקלט ונסו שוב.',
  'An error occurred on the server. Please try again in a few moments. If the problem persists, contact support.':
    'אירעה שגיאה בשרת. נסו שוב בעוד מספר רגעים. אם הבעיה נמשכת, פנו לתמיכה.',
  'Unable to connect to the server. Please check your internet connection and try again.':
    'לא ניתן להתחבר לשרת. בדקו את חיבור האינטרנט ונסו שוב.',
  'The request took too long to complete. Please try again.':
    'הבקשה ארכה זמן רב מדי. נסו שוב.',

  // Punctuated fragments and short segments
  '(Paused)': '(מושהה)',
  '(Shift for range, ⌘/Ctrl to toggle)':
    '(Shift לבחירת טווח, ⌘/Ctrl להחלפת בחירה)',
  '(empty)': '(ריק)',
  '. Operator': '. המפעיל:',
  copied: 'הועתק',
  'drag to reorder': 'גררו לשינוי הסדר',
  'e.g. email, score, tags': 'לדוגמה: email, score, tags',
  for: 'עבור',
  navigate: 'ניווט',
  of: 'מתוך',
  or: 'או',
  'per page': 'בעמוד',
  'scopes.': 'הרשאות.',
  select: 'בחירה',
  back: 'חזרה',
  close: 'סגירה',
  then: 'ואז',
  'already exists': 'כבר קיים',
  'is defined more than once': 'מוגדר יותר מפעם אחת',
  'is longer than 8192 allowed characters': 'ארוך מ-8192 התווים המותרים',
  'to include more repos.': 'כדי לכלול repos נוספים.',
  'to unlock additional specifications.': 'כדי לפתוח מפרטים נוספים.',

  // Common actions and labels
  'Accept all': 'אישור הכול',
  Actions: 'פעולות',
  Activate: 'הפעלה',
  'Activate deployment': 'הפעלת פריסה',
  'Activate deployment functionality coming soon':
    'הפעלת פריסה תהיה זמינה בקרוב',
  'Activate is not available for this deployment type':
    'הפעלה אינה זמינה לסוג פריסה זה',
  Active: 'פעיל',
  'Active session:': 'סשן פעיל:',
  'Add account': 'הוספת חשבון',
  'Add filter': 'הוספת סינון',
  'Add value': 'הוספת ערך',
  'Add installation': 'הוספת התקנה',
  'Add one or more environment variables. You can add multiple variables at once.':
    'הוסיפו משתנה סביבה אחד או יותר. אפשר להוסיף כמה משתנים בבת אחת.',
  'Add variable': 'הוספת משתנה',
  All: 'הכול',
  'All shortcuts': 'כל הקיצורים',
  'All timezones': 'כל אזורי הזמן',
  'All variable keys are required': 'כל מפתחות המשתנים נדרשים',
  'Always active': 'פעילות תמיד',
  Amount: 'כמות',
  Analytics: 'אנליטיקה',
  Apply: 'החלה',
  'Are you sure you want to delete this deployment? This action cannot be undone.':
    'האם למחוק את הפריסה הזו? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this variable? This action cannot be undone.':
    'האם למחוק את המשתנה הזה? פעולה זו אינה ניתנת לביטול.',
  'Article toolbar': 'סרגל הכלים של המאמר',
  Asc: 'עולה',
  Ascending: 'סדר עולה',
  'Attribute name': 'שם מאפיין',
  Auto: 'אוטומטי',
  Back: 'חזרה',
  Boolean: 'בוליאני',
  Branch: 'Branch',
  'Branch copied': 'שם הענף הועתק',
  'Branch:': 'ענף:',
  Bucket: 'באקט',
  Buckets: 'באקטים',
  'Build cancelled': 'הבנייה בוטלה',
  'Build must be ready before activating.':
    'הבנייה חייבת להיות מוכנה לפני ההפעלה.',
  'Build output': 'פלט בנייה',
  'Build output is only available for ready deployments.':
    'פלט הבנייה זמין רק לפריסות מוכנות.',
  // pragma: allowlist secret
  'CLI deployments are created using the Appwrite command line tool, useful for developer workflows and scripted automation.':
    'פריסות CLI נוצרות באמצעות כלי שורת הפקודה של Appwrite, שימושי לתהליכי עבודה של מפתחים ולאוטומציה בסקריפטים.', // pragma: allowlist secret
  "Can't find a repository?": 'לא מוצאים repo?',
  Cancel: 'ביטול',
  'Cancel build': 'ביטול בנייה',
  'Cancel build is not available': 'ביטול הבנייה אינו זמין',
  'Cancel upload': 'ביטול העלאה',
  'Cannot delete the active deployment. Activate another deployment first.':
    'לא ניתן למחוק את הפריסה הפעילה. יש להפעיל קודם פריסה אחרת.',
  'Cannot delete the active deployment. Please activate another deployment first.':
    'לא ניתן למחוק את הפריסה הפעילה. יש להפעיל קודם פריסה אחרת.',
  'Cell value': 'ערך תא',
  'Choose which optional cookies you allow. Read our':
    'בחרו אילו עוגיות אופציונליות לאשר. קראו את',
  Clear: 'ניקוי',
  'Clear all': 'ניקוי הכול',
  'Clear search': 'ניקוי חיפוש',
  'Clear shown': 'ניקוי המוצגים',
  Close: 'סגירה',
  'Close wizard': 'סגירת האשף',
  'Code language': 'שפת קוד',
  Column: 'עמודה',
  'Command center': 'Command Center',
  Commit: 'קומיט',
  'Commit copied': 'הקומיט הועתק',
  'Commit:': 'קומיט:',
  Committer: 'מבצע הקומיט',
  'Committer:': 'מבצע הקומיט:',
  'Community and enterprise resources': 'משאבי קהילה וארגונים',
  'Community and enterprise resources for self-hosting':
    'משאבי קהילה וארגונים לאירוח עצמי',
  Connect: 'חיבור',
  'Connect existing repository': 'חיבור repo קיים',
  'Connect to GitHub': 'התחברות ל-GitHub',
  'Connect to GitLab': 'התחברות ל-GitLab',
  'Connect Entire': 'חיבור Entire',
  'Add Entire account': 'הוספת חשבון Entire',
  'Add Origin account': 'הוספת חשבון Origin',
  'Add Bitbucket account': 'הוספת חשבון Bitbucket',
  'Add Gitea account': 'הוספת חשבון Gitea',
  'Console user': 'משתמש קונסולה',
  'Contact Support': 'פנייה לתמיכה',
  'Contact sales': 'פנייה למכירות',
  Content: 'תוכן',
  'Cookie preferences': 'העדפות עוגיות',
  'Cookies Policy': 'מדיניות העוגיות',
  'We use cookies to improve Appwrite.':
    'אנחנו משתמשים בעוגיות כדי לשפר את Appwrite.',
  'Copied line': 'השורה הועתקה',
  'Copied to clipboard': 'הועתק ללוח',
  Copy: 'העתקה',
  'Copy ID': 'העתקת מזהה',
  'Copy as JSON': 'העתקה כ-JSON',
  'Copy branch name': 'העתקת שם הענף',
  'Copy commit hash': 'העתקת ה-hash של הקומיט',
  'Copy key': 'העתקת מפתח',
  'Copy link': 'העתקת קישור',
  'Copy logs': 'העתקת לוגים',
  'Copy prompt': 'העתקת פרומפט',
  'Copy value': 'העתקת ערך',
  'Could not start impersonation.': 'לא ניתן היה להתחיל התחזות.',
  Create: 'יצירה',
  'Create a new Git repository and clone the template into it.':
    'יצירת Git repo חדש ושכפול התבנית לתוכו.',
  'Create new repository': 'יצירת repo חדש',
  'Create variable': 'יצירת משתנה',
  Created: 'נוצר',
  Customize: 'התאמה אישית',
  'Dark screenshot': 'צילום מסך כהה',
  'Date / time': 'תאריך / שעה',
  Decimal: 'עשרוני',
  Delete: 'מחיקה',
  'Delete deployment': 'מחיקת פריסה',
  'Delete saved filter': 'מחיקת סינון שמור',
  'Delete saved preset': 'מחיקת פריסט שמור',
  'Delete variable': 'מחיקת משתנה',
  Deploy: 'פריסה',
  Deployed: 'נפרס',
  'Deployed:': 'נפרס:',
  Deployment: 'פריסה',
  'Deployment ID': 'מזהה פריסה',
  'Deployment actions': 'פעולות פריסה',
  'Deployment activated successfully': 'הפריסה הופעלה בהצלחה',
  'Deployment deleted successfully': 'הפריסה נמחקה בהצלחה',
  'Deployment view': 'תצוגת פריסה',
  'Deployment not found': 'הפריסה לא נמצאה',
  'Site not found': 'האתר לא נמצא',
  'Execution not found': 'ההרצה לא נמצאה',
  'Deployment rebuild started': 'הבנייה מחדש של הפריסה החלה',
  'Deployment screenshot': 'צילום מסך של הפריסה',
  Deprecated: 'הוצא משימוש',
  Desc: 'יורד',
  Descending: 'סדר יורד',
  'Deselect all': 'ביטול בחירת הכול',
  Details: 'פרטים',
  Disabled: 'מושבת',
  'Discord Community': 'קהילת Discord',
  Dismiss: 'סגירה',
  Domain: 'דומיין',
  'Domain is available': 'הדומיין זמין',
  Done: 'סיום',
  Download: 'הורידו',
  'Download build output': 'הורדת פלט הבנייה',
  'Download logs': 'הורדת לוגים',
  'Download source code': 'הורדת קוד המקור',
  'Download started': 'ההורדה החלה',
  'Download, redeploy, activate, cancel or delete this deployment.':
    'הורדה, פריסה מחדש, הפעלה, ביטול או מחיקה של הפריסה הזו.',
  Drawer: 'חלונית צד',
  Duration: 'משך',
  'Duration:': 'משך:',
  'Edit all variables at once. Secret variables are not shown and will not be affected.':
    'עריכת כל המשתנים בבת אחת. משתנים סודיים אינם מוצגים ולא יושפעו.',
  'Edit manually': 'עריכה ידנית',
  Editor: 'עורך',
  Enabled: 'מופעל',
  End: 'סוף',
  'Enter text that matches the start of a name, email, phone, or user ID.':
    'הזינו טקסט התואם את תחילת השם, האימייל, הטלפון או מזהה המשתמש.',
  'Enter value': 'הזינו ערך',
  'Show value': 'הצגת ערך',
  'Hide value': 'הסתרת ערך',
  'Enterprise & 24/7 support': 'תמיכת אנטרפרייז מסביב לשעון',
  Essential: 'חיוניות',
  'Execute function': 'הרצת פונקציה',
  'Execution ID': 'מזהה הרצה',
  Exit: 'יציאה',
  'Exit impersonation': 'יציאה מהתחזות',
  Share: 'שיתוף',
  'Copy impersonation link': 'העתקת קישור התחזות',
  'Expanded image': 'תמונה מוגדלת',

  // Errors and failures
  'Failed to activate deployment': 'הפעלת הפריסה נכשלה',
  'Failed to cancel build': 'ביטול הבנייה נכשל',
  'Failed to copy': 'ההעתקה נכשלה',
  'Failed to copy logs': 'העתקת הלוגים נכשלה',
  'Failed to copy prompt': 'העתקת הפרומפט נכשלה',
  'Failed to copy to clipboard': 'ההעתקה ללוח נכשלה',
  'Failed to create repository': 'יצירת ה-repo נכשלה',
  'Failed to create variable': 'יצירת המשתנה נכשלה',
  'Failed to delete deployment': 'מחיקת הפריסה נכשלה',
  'Failed to delete variable': 'מחיקת המשתנה נכשלה',
  'Failed to download build output': 'הורדת פלט הבנייה נכשלה',
  'Failed to download source code': 'הורדת קוד המקור נכשלה',
  'Failed to import variables': 'ייבוא המשתנים נכשל',
  'Failed to load scopes': 'טעינת ההרשאות נכשלה',
  'Failed to mark variable as secret': 'סימון המשתנה כסודי נכשל',
  'Failed to redeploy': 'הפריסה מחדש נכשלה',
  'Failed to save variables': 'שמירת המשתנים נכשלה',
  'Failed to submit feedback': 'שליחת המשוב נכשלה',
  'Failed to update variable': 'עדכון המשתנה נכשל',

  False: 'False',
  Feedback: 'משוב',
  File: 'קובץ',
  'File uploaded': 'הקובץ הועלה',
  'Filter name': 'שם הסינון',
  Filters: 'סינונים',
  'Filtered by': 'מסונן לפי',
  'Change operator': 'שינוי אופרטור',
  'Change value': 'שינוי ערך',
  'Find a branch...': 'חיפוש ענף...',
  'Fix payment': 'הסדרת התשלום',
  'Authorize payment': 'אישור תשלום',
  'Fix with an Agent': 'תיקון עם סוכן',
  'For me': 'עבורי',
  'For team': 'עבור הצוות',
  Function: 'פונקציה',
  Functions: 'פונקציות',
  'Get help from our support team': 'קבלו עזרה מצוות התמיכה שלנו',
  'Get started by creating your first item.':
    'התחילו ביצירת הפריט הראשון שלכם.',
  Organization: 'ארגון',
  'Git repository': 'Git repo',
  'GitHub Issues': 'GitHub Issues',
  'GitHub repository': 'GitHub repo',
  'GitLab repository': 'GitLab repo',
  'Go to first page': 'לעמוד הראשון',
  'Go to last page': 'לעמוד האחרון',
  'Go to next page': 'לעמוד הבא',
  'Go to previous page': 'לעמוד הקודם',
  'Go to query tab': 'מעבר ללשונית שאילתה',
  'Help us improve your experience': 'עזרו לנו לשפר את החוויה שלכם',
  "If selected, you and your team won't be able to read the values after creation.":
    'אם תסומן אפשרות זו, אתם והצוות שלכם לא תוכלו לקרוא את הערכים לאחר היצירה.',
  Impersonate: 'התחזות',
  'Impersonate user': 'התחזות למשתמש',
  Impersonating: 'במצב התחזות',
  'Impersonation active. Operating as': 'התחזות פעילה. פועלים בתור',
  'Impersonation active. Operating as another console user. Exit to return to your operator session.':
    'התחזות פעילה. פועלים בתור משתמש קונסולה אחר. צאו כדי לחזור לסשן המפעיל שלכם.',
  Import: 'ייבוא',
  'Import .env': 'ייבוא ‎.env',
  'Import .env file': 'ייבוא קובץ ‎.env',
  Integer: 'מספר שלם',
  'Invalid JSON format': 'פורמט JSON לא תקין',
  'Invalid format': 'פורמט לא תקין',

  // Custom ID field (IdInput)
  'Invalid ID format': 'פורמט מזהה לא תקין',
  'ID is too long': 'המזהה ארוך מדי',
  'Allowed characters: letters and numbers only':
    'תווים מותרים: אותיות וספרות בלבד',
  'Allowed characters: lowercase letters, numbers, non-leading hyphen':
    'תווים מותרים: אותיות קטנות, ספרות ומקף שאינו בתחילת המזהה',
  'Allowed characters: alphanumeric, non-leading hyphen, underscore, period':
    'תווים מותרים: אותיות וספרות, מקף שאינו בתחילת המזהה, קו תחתון ונקודה',
  'Join 24k+ developers': 'הצטרפו ליותר מ-24 אלף מפתחים',
  'Skip for now': 'דילוג לעכשיו',
  'Help other Appwriters on Discord and grow with the community.':
    'עזרו ל-Appwriters אחרים ב-Discord וצמחו יחד עם הקהילה.',
  'Star us on GitHub': 'תנו לנו כוכב ב-GitHub',
  'A star helps more developers discover Appwrite.':
    'כוכב עוזר ליותר מפתחים לגלות את Appwrite.',
  'Spread the word on X': 'שתפו ב-X',
  'Tell others what you are building with Appwrite.':
    'ספרו לאחרים מה אתם בונים עם Appwrite.',
  'Write content': 'כתיבת תוכן',
  'Publish blogs, videos, or tutorials that help developers discover Appwrite.':
    'פרסמו בלוגים, סרטונים או מדריכים שעוזרים למפתחים לגלות את Appwrite.',
  'Join the Affiliates program': 'הצטרפות לתוכנית האפיליאייטס',
  'Share invite links and earn credits when developers upgrade to Pro.':
    'שתפו קישורי הזמנה והרוויחו קרדיטים כשמפתחים משדרגים ל-Pro.',
  'Build integrations': 'בניית אינטגרציות',
  'Connect Appwrite to the tools your stack already uses.':
    'חברו את Appwrite לכלים שכבר נמצאים בסטאק שלכם.',
  'A note from the team': 'הערה מהצוות',
  'Hey,': 'היי,',
  'Sorry to interrupt. We know you came here to build, not to read a message from us.':
    'סליחה על ההפרעה. אנחנו יודעים שבאתם לכאן כדי לבנות, לא כדי לקרוא הודעה מאיתנו.',
  'We are a product-obsessed team. Our job is to make Appwrite something you love building on. The part we cannot do alone is spreading the word and welcoming the next wave of developers.':
    'אנחנו צוות אובססיבי למוצר. התפקיד שלנו הוא להפוך את Appwrite למשהו שתאהבו לבנות עליו. את מה שאי אפשר לעשות לבד, הפצה וקבלת המפתחים הבאים, אנחנו צריכים אתכם.',
  'If you have a minute, here is how you can help. If not, skip and get back to work.':
    'אם יש לכם דקה, כך אפשר לעזור. אם לא, דלגו וחזרו לעבודה.',
  'Write something true to your experience, or start from one of these examples.':
    'כתבו משהו אמיתי מהחוויה שלכם, או התחילו מאחת הדוגמאות האלה.',
  'Try another example': 'דוגמה אחרת',
  'Share message': 'הודעה לשיתוף',
  'Spread the word': 'הפיצו את הבשורה',
  'Thank you for building with us.': 'תודה שאתם בונים איתנו.',
  'Just now': 'הרגע',
  today: 'היום',
  'Ago relative time': 'לפני',
  'In relative time': 'בעוד',
  minute: 'דקה',
  minutes: 'דקות',
  hour: 'שעה',
  hours: 'שעות',
  day: 'יום',
  days: 'ימים',
  week: 'שבוע',
  weeks: 'שבועות',
  month: 'חודש',
  months: 'חודשים',
  year: 'שנה',
  years: 'שנים',
  'Keep building': 'המשך בנייה',
  'Keep repository private': 'השארת ה-repo פרטי',
  Key: 'מפתח',
  'Keyboard shortcuts': 'קיצורי מקלדת',
  'Learn more': 'למדו עוד',
  'Light screenshot': 'צילום מסך בהיר',
  Line: 'שורה',
  'Link this deployment to an existing repository.':
    'קישור הפריסה הזו ל-repo קיים.',
  'List order': 'סדר הרשימה',
  'Live traffic uses the active deployment until you activate this one.':
    'תעבורה חיה משתמשת בפריסה הפעילה עד שתפעילו את הפריסה הזו.',
  'Loading branches...': 'טוען ענפים...',
  'Loading deployment...': 'טוען פריסה...',
  'Loading files…': 'טוען קבצים…',
  'Loading logs': 'טוען לוגים',
  'Loading scopes…': 'טוען הרשאות…',
  'Loading users': 'טוען משתמשים',
  'Loading...': 'טוען...',
  'Loading…': 'טוען…',
  Local: 'מקומי',
  'Logs copied to clipboard': 'הלוגים הועתקו ללוח',
  'Logs downloaded': 'הלוגים הורדו',
  Manual: 'ידני',
  'Manual deployments are created by uploading code through the Console or API, or by redeploying an existing deployment. Useful for quick testing and re-running builds.':
    'פריסות ידניות נוצרות על ידי העלאת קוד דרך הקונסולה או ה-API, או על ידי פריסה מחדש של פריסה קיימת. שימושי לבדיקות מהירות ולהרצה חוזרת של בניות.',
  'Mark all as secret': 'סימון הכול כסודי',
  'Mark as secret': 'סימון כסודי',
  "Matches the start of name, email, phone, or user ID. The Console runs with the selected account's access until you end impersonation.":
    'מתאים לתחילת שם, אימייל, טלפון או מזהה משתמש. הקונסולה פועלת עם הרשאות החשבון הנבחר עד לסיום ההתחזות.',
  Max: 'מקסימום',
  Method: 'מתודה',
  Min: 'מינימום',
  'Min. 3 characters': 'לפחות 3 תווים',
  'Mon–Fri': 'שני עד שישי',
  'More info': 'מידע נוסף',
  'More options': 'אפשרויות נוספות',
  'My filters': 'הסינונים שלי',
  'Name, email, phone, or user ID…': 'שם, אימייל, טלפון או מזהה משתמש…',
  'Need more resources?': 'צריכים משאבים נוספים?',
  'Higher CPU and memory are available on Enterprise.':
    'משאבי CPU וזיכרון גבוהים יותר זמינים בתוכנית Enterprise.',
  'Next image': 'התמונה הבאה',

  // Empty states
  No: 'אין',
  'No API key scopes are available from the server.':
    'אין הרשאות מפתח API זמינות מהשרת.',
  'No branches available': 'אין ענפים זמינים',
  'No branches found': 'לא נמצאו ענפים',
  'No buckets': 'אין באקטים',
  'No build logs available.': 'אין לוגים של בנייה זמינים.',
  'No columns': 'אין עמודות',
  'No columns found': 'לא נמצאו עמודות',
  'No file selected': 'לא נבחר קובץ',
  'No files in this bucket': 'אין קבצים בבאקט הזה',
  'No files match your search': 'אין קבצים התואמים את החיפוש',
  'No functions found': 'לא נמצאו פונקציות',
  'No functions found.': 'לא נמצאו פונקציות.',
  'No sites found': 'לא נמצאו אתרים',
  'No items found': 'לא נמצאו פריטים',
  'No items match your criteria.': 'אין פריטים התואמים את הקריטריונים.',
  'No items yet': 'אין פריטים עדיין',
  'No logs to copy': 'אין לוגים להעתקה',
  'No logs to download': 'אין לוגים להורדה',
  'No matching users': 'אין משתמשים תואמים',
  'No operators found': 'לא נמצאו אופרטורים',
  'No preview': 'אין תצוגה מקדימה',
  'No projects found': 'לא נמצאו פרויקטים',
  'No proxy rules reference this deployment.':
    'אין כללי פרוקסי המפנים לפריסה זו.',
  'No query tabs found': 'לא נמצאו לשוניות שאילתה',
  'No query tabs found.': 'לא נמצאו לשוניות שאילתה.',
  'No repositories available for this installation':
    'אין repos זמינים להתקנה זו',
  'No repositories found': 'לא נמצאו repos',
  'No results': 'אין תוצאות',
  'No results found': 'לא נמצאו תוצאות',
  'No results found.': 'לא נמצאו תוצאות.',
  'No saved filters yet. Add filters in the Filters tab and save them here for quick access.':
    'אין עדיין סינונים שמורים. הוסיפו סינונים בלשונית הסינונים ושמרו אותם כאן לגישה מהירה.',
  'No scopes match your search.': 'אין הרשאות התואמות את החיפוש.',
  'No types': 'אין סוגים',
  'No timezones found': 'לא נמצאו אזורי זמן',
  'No units found': 'לא נמצאו יחידות',
  'No users to show': 'אין משתמשים להצגה',
  'No values found': 'לא נמצאו ערכים',
  'No variables found': 'לא נמצאו משתנים',
  'Not ready': 'לא מוכן',
  Number: 'מספר',
  Off: 'כבוי',
  Offline: 'לא מקוון',
  "Once marked as secret, you and your team won't be able to read this variable's value. This action cannot be undone.":
    'לאחר סימון כסודי, אתם והצוות שלכם לא תוכלו לקרוא את ערך המשתנה הזה. פעולה זו אינה ניתנת לביטול.',
  Online: 'מקוון',
  'Only owners and developers can save team-level filters.':
    'רק בעלים ומפתחים יכולים לשמור סינונים ברמת הצוות.',
  'Open in new tab': 'פתיחה בכרטיסייה חדשה',
  'Open in new window': 'פתיחה בחלון חדש',
  Operator: 'אופרטור',
  'Operator context was lost. Stop impersonating, then start again.':
    'פרטי המפעיל אבדו. עצרו את ההתחזות והתחילו שוב.',
  'Order from the Appwrite Store': 'הזמנה מה-Appwrite Store', // pragma: allowlist secret
  Overview: 'סקירה כללית',
  Page: 'עמוד',
  Path: 'נתיב',
  'Payment failed - act now. Unresolved billing may interrupt your projects and services.':
    'התשלום נכשל - פעלו עכשיו. בעיית חיוב שלא נפתרה עלולה לשבש את הפרויקטים והשירותים שלכם.',
  'Payment authorization required. Complete authentication now. Unresolved billing may interrupt your projects and services.':
    'נדרש אישור תשלום. השלימו את האימות עכשיו. בעיית חיוב שלא נפתרה עלולה לשבש את הפרויקטים והשירותים שלכם.',
  'Payment failed - your organization has restricted access due to an unresolved billing issue. Changes to projects and services are restricted until payment succeeds. Update billing to restore full access.':
    'התשלום נכשל - לארגון שלכם יש גישה מוגבלת עקב בעיית חיוב שלא נפתרה. שינויים בפרויקטים ובשירותים מוגבלים עד להשלמת התשלום. עדכנו את פרטי החיוב כדי לשחזר גישה מלאה.',
  Preview: 'תצוגה מקדימה',
  Bold: 'מודגש',
  Italic: 'נטוי',
  Link: 'קישור',
  'Bullet list': 'רשימת תבליטים',
  'Numbered list': 'רשימה ממוספרת',
  'bold text': 'טקסט מודגש',
  'italic text': 'טקסט נטוי',
  code: 'קוד',
  'link text': 'טקסט קישור',
  'list item': 'פריט ברשימה',
  'Nothing to preview': 'אין מה להציג בתצוגה מקדימה',
  'Previous image': 'התמונה הקודמת',
  // pragma: allowlist secret
  'Privacy-friendly usage analytics and error reporting to help us improve Appwrite.':
    'אנליטיקת שימוש ודיווח שגיאות ששומרים על פרטיות ועוזרים לנו לשפר את Appwrite.', // pragma: allowlist secret
  Prompt: 'פרומפט',
  'Prompt copied to clipboard': 'הפרומפט הועתק ללוח',
  'Query tab': 'לשונית שאילתה',
  'Query tabs': 'לשוניות שאילתה',
  Recent: 'אחרונים',
  Redeploy: 'פריסה מחדש',
  'Redeploy deployment': 'פריסה מחדש',
  'Redeploy is not available for this deployment type':
    'פריסה מחדש אינה זמינה לסוג פריסה זה',
  Refresh: 'רענון',
  'Refresh repositories': 'רענון repos',
  'Reject non-essential': 'דחיית עוגיות לא חיוניות',
  'Remove filter': 'הסרת סינון',
  'Filter by this value': 'סינון לפי ערך זה',
  'Exclude this value': 'החרגת ערך זה',
  'Remove scope': 'הסרת הרשאה',
  Rename: 'שינוי שם',
  'Rename saved filter': 'שינוי שם סינון שמור',
  'Rename saved preset': 'שינוי שם פריסט שמור',
  'Report bugs or request features': "דיווח על באגים או בקשת פיצ'רים",
  Repository: 'Repo',
  'Repository name': 'שם ה-repo',
  'Required for sign-in, site access, security, and remembering your preferences.':
    'נדרשות להתחברות, לגישה לאתר, לאבטחה ולשמירת ההעדפות שלכם.',
  Reset: 'איפוס',
  Row: 'שורה',
  'Rows per page': 'שורות בעמוד',
  Runtime: 'סביבת ריצה',
  'Same as saved filter': 'זהה לסינון השמור',
  'Same name as a project variable': 'שם זהה למשתנה פרויקט',
  'Inherited from project': 'עוברים בירושה מהפרויקט',
  'Override value': 'הגדרת ערך משלכם',
  'Update project variable': 'עדכון משתנה הפרויקט',
  Overridden: 'נדרס',
  'Overrides project': 'גובר על הפרויקט',
  'Used instead of the project variable with the same key. Delete it to use the project value again.':
    'משמש במקום משתנה הפרויקט עם אותו מפתח. מחקו אותו כדי לחזור לערך של הפרויקט.',
  'Save current filters with a name:': 'שמירת הסינונים הנוכחיים עם שם:',
  'Save filter': 'שמירת סינון',
  'Save for later': 'שמירה לאחר כך',
  'Save preferences': 'שמירת העדפות',
  Saved: 'שמורים',
  'Saved filter name': 'שם הסינון השמור',
  'Saved preset name': 'שם הפריסט השמור',
  Scope: 'הרשאת גישה',
  Scopes: 'הרשאות גישה',
  'Scroll to bottom': 'גלילה לתחתית',
  'Scroll to top': 'גלילה לראש',

  // Search
  'Search account, sessions, security...': 'חיפוש חשבון, סשנים, אבטחה…',
  'Search anything - pages, tabs, settings, resources...':
    'חיפוש בכל מקום - עמודים, לשוניות, הגדרות, משאבים…',
  'Search columns...': 'חיפוש עמודות…',
  'Search columns by key or ID...': 'חיפוש עמודות לפי מפתח או מזהה…',
  'Search commands and documentation pages...':
    'חיפוש פקודות ועמודי דוקומנטציה…',
  'Search databases...': 'חיפוש מסדי נתונים…',
  'Search databases by name or ID...': 'חיפוש מסדי נתונים לפי שם או מזהה…',
  'Search documentation...': 'חיפוש בדוקומנטציה...',
  'Search domains...': 'חיפוש דומיינים…',
  'Search domains by name or ID...': 'חיפוש דומיינים לפי שם או מזהה…',
  'Search files...': 'חיפוש קבצים...',
  'Search files by name or ID...': 'חיפוש קבצים לפי שם או מזהה…',
  'Search functions...': 'חיפוש פונקציות…',
  'Search functions by name or ID...': 'חיפוש פונקציות לפי שם או מזהה…',
  'Search indexes by key or ID...': 'חיפוש אינדקסים לפי מפתח או מזהה…',
  'Search logs...': 'חיפוש בלוגים...',
  'Search operators...': 'חיפוש אופרטורים…',
  'Search projects, settings, members...': 'חיפוש פרויקטים, הגדרות, חברי צוות…',
  'Search projects...': 'חיפוש פרויקטים…',
  'Search providers...': 'חיפוש ספקים…',
  'Search providers by name or ID...': 'חיפוש ספקים לפי שם או מזהה…',
  'Search videos by name or ID...': 'חיפוש סרטונים לפי שם או מזהה…',
  'Search rows by ID...': 'חיפוש שורות לפי מזהה…',
  'Search sites...': 'חיפוש אתרים…',
  'Create a function to protect it with Firewall rules.':
    'צרו פונקציה כדי להגן עליה בכללי חומת אש.',
  'Create a site to protect it with Firewall rules.':
    'צרו אתר כדי להגן עליו בכללי חומת אש.',
  'Search sites by name or ID...': 'חיפוש אתרים לפי שם או מזהה…',
  'Search tables by name or ID...': 'חיפוש טבלאות לפי שם או מזהה…',
  'Search teams...': 'חיפוש צוותים…',
  'Search teams by name or ID...': 'חיפוש צוותים לפי שם או מזהה…',
  'Search topics...': 'חיפוש נושאים…',
  'Search topics by name or ID...': 'חיפוש נושאים לפי שם או מזהה…',
  'Search users...': 'חיפוש משתמשים…',
  'Search buckets by name or ID...': 'חיפוש באקטים לפי שם או מזהה…',
  'Search query tabs...': 'חיפוש לשוניות שאילתה…',
  'Search repositories...': 'חיפוש repos...',
  'Search scopes...': 'חיפוש הרשאות…',
  'Search templates...': 'חיפוש תבניות...',
  'Search timezones...': 'חיפוש אזורי זמן…',
  'Search units...': 'חיפוש יחידות…',
  'Search values...': 'חיפוש ערכים…',
  'Searching resources…': 'מחפש משאבים…',
  'Search...': 'חיפוש…',
  'Select…': 'בחירה…',
  Select: 'בחירה',
  Selection: 'בחירה',
  Enter: 'הזינו',
  Optional: 'אופציונלי',
  Searching: 'מחפש',
  'Select database': 'בחירת מסד נתונים',

  Secret: 'סודי',
  'Select a bucket to browse files': 'בחרו באקט כדי לעיין בקבצים',
  'This file type is not supported.': 'סוג קובץ זה אינו נתמך.',
  'Select a timezone': 'בחירת אזור זמן',
  'Select a service to build': 'בחרו שירות לבנייה',
  'Select all': 'בחירת הכול',
  'Select function to execute...': 'בחרו פונקציה להרצה...',
  'Select line': 'בחירת שורה',
  'Select organization': 'בחירת ארגון',
  'Select root directory': 'בחירת ספריית שורש',
  'Select shown': 'בחירת המוצגים',
  Selected: 'נבחר',
  'Send feedback': 'שליחת משוב',
  'Share your feedback...': 'שתפו את המשוב שלכם...',
  'How is your experience with the console?': 'איך החוויה שלכם בקונסול?',
  'How is the console working for you?': 'איך הקונסול עובד עבורכם?',
  'Feedback sentiment': 'סנטימנט משוב',
  'Works well': 'עובד טוב',
  'Needs improvement': 'דורש שיפור',
  Positive: 'חיובי',
  Negative: 'שלילי',
  'Add details (optional)': 'פרטים נוספים (אופציונלי)',
  'Submit feedback': 'שליחת משוב',
  'Report a bug on GitHub': 'דיווח על באג ב-GitHub',
  'For issues in Appwrite with steps to reproduce':
    'לבעיות ב-Appwrite עם שלבי שחזור',
  'Tell us what you build': 'ספרו לנו מה אתם בונים',
  'Request received. We will be in touch.': 'הבקשה התקבלה. ניצור קשר.',
  'What you build and results you have seen. We may reach out for a short interview.':
    'מה אתם בונים והתוצאות שראיתם. ייתכן שניצור קשר לראיון קצר.',
  'What you ship and the results you have seen':
    'מה אתם משחררים והתוצאות שראיתם',
  'Request interview': 'בקשת ראיון',
  'What could we improve?': 'מה נוכל לשפר?',
  'What is working well? (optional)': 'מה עובד טוב? (אופציונלי)',
  'Tell us what was confusing or missing': 'ספרו לנו מה היה מבלבל או חסר',
  'Share what you liked (optional)': 'שתפו מה אהבתם (אופציונלי)',
  'Report a bug': 'דיווח על באג',
  'For reproducible defects in Appwrite itself, open a GitHub issue with steps to reproduce.':
    'לתקלות שניתן לשחזר ב-Appwrite עצמו, פתחו issue ב-GitHub עם שלבי שחזור.',
  'Open GitHub issue': 'פתיחת issue ב-GitHub',
  'Share your customer story': 'שתפו את סיפור הלקוח שלכם',
  'Story request received': 'בקשת הסיפור התקבלה',
  'Our team will review your note and contact you if we move forward with a customer story.':
    'הצוות שלנו יעבור על ההודעה ויצור קשר אם נתקדם לסיפור לקוח.',
  'What would you like to share?': 'מה תרצו לשתף?',
  'Product, results, and how Appwrite fits your stack':
    'המוצר, התוצאות, ואיך Appwrite משתלב בסטק שלכם',
  'Request customer story interview': 'בקשה לראיון לסיפור לקוח',
  'Failed to submit story request': 'שליחת בקשת הסיפור נכשלה',
  'Too many requests. Try again in a few minutes.':
    'יותר מדי בקשות. נסו שוב בעוד כמה דקות.',
  'Internal server error.': 'שגיאת שרת פנימית.',
  Show: 'הצגה',
  Showing: 'מציג',
  Size: 'גודל',
  'Sort field': 'שדה מיון',
  'Source code': 'קוד מקור',
  Start: 'התחלה',
  Status: 'סטטוס',
  'Status Code': 'קוד סטטוס',
  'Stop the current deployment? You can deploy again later.':
    'לעצור את הפריסה הנוכחית? אפשר לפרוס שוב מאוחר יותר.',
  Submit: 'שליחה',
  Support: 'תמיכה',
  'Support hours': 'שעות תמיכה',
  'Supports optional impersonation.': 'תומך בהתחזות אופציונלית.',
  'System status': 'סטטוס מערכת',
  Tab: 'לשונית',
  'Team filters': 'סינוני צוות',
  Text: 'טקסט',
  'Thank you!': 'תודה!',
  'That user is already the active Console session.':
    'המשתמש הזה הוא כבר הסשן הפעיל בקונסולה.',
  'The Appwriter mechanical keyboard': 'המקלדת המכנית The Appwriter', // pragma: allowlist secret
  'The active deployment cannot be deleted from the list':
    'לא ניתן למחוק את הפריסה הפעילה מהרשימה',
  // pragma: allowlist secret
  "The console needs an internet connection to reach Appwrite's data centers. We'll restore the page automatically when you are back online.":
    'הקונסולה זקוקה לחיבור אינטרנט כדי להגיע למרכזי הנתונים של Appwrite. נשחזר את העמוד אוטומטית כשתחזרו להיות מקוונים.', // pragma: allowlist secret
  'The deployment type indicates how this deployment was created.':
    'סוג הפריסה מציין כיצד הפריסה הזו נוצרה.',
  'This deployment is already active.': 'הפריסה הזו כבר פעילה.',
  'This feature is coming soon': "הפיצ'ר הזה יגיע בקרוב",
  'This organization has reached its budget limit and is now blocked. To continue using Appwrite services, update the budget limit.':
    'הארגון הגיע למגבלת התקציב והוא חסום כעת. כדי להמשיך להשתמש בשירותי Appwrite, עדכנו את מגבלת התקציב.',
  'This project is in readonly mode. Please contact the organization admin for details.':
    'הפרויקט במצב קריאה בלבד. פנו למנהל הארגון לפרטים.',
  'This organization has reached its budget limit and is now blocked. Increase the budget cap below to restore access to billable services.':
    'הארגון הגיע למגבלת התקציב והוא חסום כעת. העלו את תקרת התקציב למטה כדי לשחזר גישה לשירותים החייבים בחיוב.',
  'This organization has reached its plan limit for':
    'הארגון הגיע למגבלת התוכנית עבור',
  '. API access to this project is suspended. Upgrade your plan or wait until the end of the billing cycle to restore service.':
    '. גישת API לפרויקט זה מושהית. שדרגו את התוכנית או המתינו עד סוף מחזור החיוב כדי להחזיר את גישת ה-API.',
  '. API access to this project is suspended. Delete files or other stored data to free capacity, or upgrade your plan.':
    '. גישת API לפרויקט זה מושהית. מחקו קבצים או נתונים מאוחסנים אחרים כדי לפנות מקום, או שדרגו את התוכנית.',
  '. API access to this project is suspended. Delete unused users to free capacity, or upgrade your plan.':
    '. גישת API לפרויקט זה מושהית. מחקו משתמשים שאינם בשימוש כדי לפנות מקום, או שדרגו את התוכנית.',
  'This organization has reached its plan usage limit. API access to this project is suspended. Upgrade your plan or wait until the end of the billing cycle to restore service.':
    'הארגון הגיע למגבלת השימוש של התוכנית. גישת API לפרויקט זה מושהית. שדרגו את התוכנית או המתינו עד סוף מחזור החיוב כדי להחזיר את גישת ה-API.',
  'Plan limit reached': 'מגבלת התוכנית הושגה',
  'Phone auth': 'אימות טלפון',
  'View current cycle usage': 'צפייה בשימוש במחזור הנוכחי',
  'Organization usage': 'שימוש בארגון',
  Screenshots: 'צילומי מסך',
  'Realtime connections': 'חיבורי Realtime',
  'Realtime messages': 'הודעות Realtime',
  'This section is under construction': 'החלק הזה נמצא בבנייה',
  'This user has no valid ID; pick another user.':
    'למשתמש הזה אין מזהה תקין; בחרו משתמש אחר.',
  "This will create a new build for this deployment using the current function configuration. The original deployment's code will be preserved and used for the new build.":
    'פעולה זו תיצור בנייה חדשה לפריסה זו עם תצורת הפונקציה הנוכחית. קוד הפריסה המקורי יישמר וישמש לבנייה החדשה.',
  "This will create a new build for this deployment using the current site configuration. The original deployment's code will be preserved and used for the new build.":
    'פעולה זו תיצור בנייה חדשה לפריסה זו עם תצורת האתר הנוכחית. קוד הפריסה המקורי יישמר וישמש לבנייה החדשה.',
  'This will switch the active deployment to this one. All traffic will be routed to this deployment once activated.':
    'פעולה זו תחליף את הפריסה הפעילה לפריסה זו. כל התעבורה תנותב לפריסה זו לאחר ההפעלה.',
  Time: 'שעה',
  Trigger: 'טריגר',
  True: 'True',
  'Try a different prefix for name, email, phone, or user ID.':
    'נסו קידומת אחרת של שם, אימייל, טלפון או מזהה משתמש.',
  'Try a different search or upload a file.': 'נסו חיפוש אחר או העלו קובץ.',
  'Try a different search term or installation':
    'נסו מונח חיפוש אחר או התקנה אחרת',
  'Try adjusting your search or filters to see more results.':
    'נסו לשנות את החיפוש או הסינונים כדי לראות תוצאות נוספות.',
  Type: 'סוג',
  'Type to search all branches': 'הקלידו כדי לחפש בכל הענפים',
  'URL copied': 'הכתובת הועתקה',
  URLs: 'כתובות URL',
  Unit: 'יחידה',
  Unknown: 'לא ידוע',
  'Unmark secret': 'ביטול סימון כסודי',
  Update: 'עדכון',
  'Update GitHub permissions': 'עדכון הרשאות GitHub',
  'Update GitLab permissions': 'עדכון הרשאות GitLab',
  'Update filter': 'עדכון סינון',
  'Update limit': 'עדכון המגבלה',
  'Update the value of this variable. The key cannot be changed.':
    'עדכון ערך המשתנה הזה. לא ניתן לשנות את המפתח.',
  'Update variable': 'עדכון משתנה',
  Upgrade: 'שדרוג',
  'Upgrade your plan to get email support.':
    'שדרגו את התוכנית כדי לקבל תמיכה באימייל.',
  Upload: 'העלאה',
  'Upload a .env file to import variables. Existing variables with the same key will be updated.':
    'העלו קובץ ‎.env כדי לייבא משתנים. משתנים קיימים עם אותו מפתח יעודכנו.',
  'Upload a file to this bucket or choose another bucket.':
    'העלו קובץ לבאקט הזה או בחרו באקט אחר.',
  'Use preset columns for $id and other system fields. Custom names must not start with $.':
    'השתמשו בעמודות מוגדרות מראש עבור ‎$id ושדות מערכת אחרים. שמות מותאמים אישית אסור שיתחילו ב-$.',
  User: 'משתמש',
  'VCS (Version Control System) deployments are triggered from a connected Git repository and enable automatic deployments on code pushes.':
    'פריסות VCS (מערכת ניהול גרסאות) מופעלות מ-Git repo מחובר ומאפשרות פריסות אוטומטיות בעת דחיפת קוד.',
  Value: 'ערך',
  'Value type': 'סוג ערך',
  Variable: 'משתנה',
  'Variable editor': 'עורך משתנים',
  'Variable value is longer than 8192 allowed characters':
    'ערך המשתנה ארוך מ-8192 התווים המותרים',
  'Variables have been updated.': 'המשתנים עודכנו.',
  'Variables have been uploaded.': 'המשתנים הועלו.',
  'View file': 'צפייה בקובץ',
  'View full value': 'צפייה בערך המלא',
  'Wait for the build to finish or cancel it first':
    'המתינו לסיום הבנייה או בטלו אותה קודם',
  'Waiting for build logs...': 'ממתין ללוגים של הבנייה...',
  // pragma: allowlist secret
  // pragma: allowlist secret
  'We use essential cookies to keep you signed in, manage site access, and remember your preferences. With your permission, we also use analytics to understand how Appwrite is used and improve it. Read our':
    'אנחנו משתמשים בעוגיות חיוניות כדי לשמור אתכם מחוברים, לנהל גישה לאתר ולזכור את ההעדפות שלכם. באישורכם, אנחנו משתמשים גם באנליטיקה כדי להבין איך Appwrite בשימוש ולשפר אותו. קראו את', // pragma: allowlist secret
  'We value your privacy': 'הפרטיות שלכם חשובה לנו',
  'You cannot impersonate your own operator account.':
    'לא ניתן להתחזות לחשבון המפעיל של עצמכם.',
  "You're offline": 'אין חיבור לאינטרנט',
  'Your feedback helps us improve.': 'המשוב שלכם עוזר לנו להשתפר.',
  'another console user': 'משתמש קונסולה אחר',
  '75% hot-swap mechanical keyboard with Gateron G Pro Yellow switches, tri-mode USB-C/2.4GHz/BT, and 84 dye-sublimated keycaps optimized for Console shortcuts.':
    'מקלדת מכנית 75% עם מקשים ניתנים להחלפה, מתגי Gateron G Pro Yellow, חיבור משולש USB-C/2.4GHz/BT ו-84 מקשי dye-sublimation מותאמים לקיצורי הקונסולה.',

  // Dynamic pass-through values: pagination item labels
  items: 'פריטים',
  executions: 'הרצות',
  rows: 'שורות',
  files: 'קבצים',
  logs: 'לוגים',
  users: 'משתמשים',

  // Dynamic pass-through values: execution statuses and triggers
  Completed: 'הושלם',
  Processing: 'בעיבוד',
  Failed: 'נכשל',
  Waiting: 'ממתין',
  Scheduled: 'מתוזמן',
  Schedule: 'תזמון',
  Event: 'אירוע',

  // Dynamic pass-through values: defaults used by shared components
  'No executions yet': 'אין הרצות עדיין',
  'Executions will appear here when your function runs.':
    'הרצות יופיעו כאן כשהפונקציה שלכם תרוץ.',
  'This scope is on the API key but was not returned in the server scope list.':
    'הרשאה זו נמצאת על מפתח ה-API אך לא הוחזרה ברשימת ההרשאות מהשרת.',
  'Loading rows…': 'טוען שורות…',
  'No rows to display.': 'אין שורות להצגה.',
  'No matching settings': 'אין הגדרות תואמות',
  'Select project': 'בחירת פרויקט',
  'Select date & time': 'בחירת תאריך ושעה',
  'Select branch': 'בחירת Branch',
  'Clone template': 'שכפול תבנית',
  'Upgrade your plan': 'שדרגו את התוכנית',
  Screenshot: 'צילום מסך',
  'Payment failed - update billing to avoid interrupting your projects and services.':
    'התשלום נכשל - עדכנו את פרטי החיוב כדי למנוע שיבוש בפרויקטים ובשירותים שלכם.',
  'Payment failed - this organization has restricted access until the outstanding invoice is paid. Project and service changes are limited; open Billing to update payment and restore access.':
    'התשלום נכשל - לארגון יש גישה מוגבלת עד לתשלום החשבונית הפתוחה. שינויים בפרויקטים ובשירותים מוגבלים; פתחו את החיוב כדי לעדכן תשלום ולשחזר גישה.',

  // Dynamic pass-through values: system status panel
  Operational: 'תקין',
  Maintenance: 'תחזוקה',
  Unavailable: 'לא זמין',
  Degraded: 'ביצועים ירודים',
  'All services are available.': 'כל השירותים זמינים.',
  'Maintenance is in progress.': 'תחזוקה מתבצעת כעת.',
  'Some services may be unavailable right now.':
    'ייתכן שחלק מהשירותים אינם זמינים כרגע.',
  'Some services are experiencing issues.': 'חלק מהשירותים חווים תקלות.',
  'Several services may be affected while we restore them.':
    'ייתכן שכמה שירותים מושפעים בזמן שאנחנו משחזרים אותם.',
  'Planned maintenance window in progress.': 'חלון תחזוקה מתוכנן מתבצע כעת.',
  'A subset of services is degraded.': 'חלק מהשירותים פועלים באופן חלקי.',

  // Dynamic pass-through values: filter operator labels
  equal: 'שווה ל-',
  'not equal': 'שונה מ-',
  'starts with': 'מתחיל ב-',
  'not starts with': 'לא מתחיל ב-',
  'ends with': 'מסתיים ב-',
  'not ends with': 'לא מסתיים ב-',
  contains: 'מכיל',
  'not contains': 'לא מכיל',
  search: 'תואם חיפוש',
  'does not match search': 'לא תואם חיפוש',
  'matches regex': 'תואם ביטוי רגולרי',
  'greater than': 'גדול מ-',
  'greater than or equal': 'גדול או שווה ל-',
  'less than': 'קטן מ-',
  'less than or equal': 'קטן או שווה ל-',
  between: 'בין',
  'not between': 'לא בין',
  'is null': 'ריק',
  'is not null': 'אינו ריק',
  exists: 'קיים',
  'does not exist': 'לא קיים',
  Bytes: 'בייטים',

  // Scoped variable toast templates (known scope labels)
  'Function variable has been created.': 'משתנה הפונקציה נוצר.',
  'Function variable has been updated.': 'משתנה הפונקציה עודכן.',
  'Function variable has been deleted.': 'משתנה הפונקציה נמחק.',
  'Function variable has been marked as secret.': 'משתנה הפונקציה סומן כסודי.',
  'Site variable has been created.': 'משתנה האתר נוצר.',
  'Site variable has been updated.': 'משתנה האתר עודכן.',
  'Site variable has been deleted.': 'משתנה האתר נמחק.',
  'Site variable has been marked as secret.': 'משתנה האתר סומן כסודי.',
  'Project variable has been created.': 'משתנה הפרויקט נוצר.',
  'Project variable has been updated.': 'משתנה הפרויקט עודכן.',
  'Project variable has been deleted.': 'משתנה הפרויקט נמחק.',
  'Project variable has been marked as secret.': 'משתנה הפרויקט סומן כסודי.',
  ' variable has been created.': 'המשתנה נוצר.',
  ' variable has been updated.': 'המשתנה עודכן.',
  ' variable has been deleted.': 'המשתנה נמחק.',
  ' variable has been marked as secret.': 'המשתנה סומן כסודי.',

  // Organization selector
  'Search organizations...': 'חיפוש ארגונים…',
  'No organizations found': 'לא נמצאו ארגונים',

  // Theme toggle
  Theme: 'ערכת נושא',
  'Light theme': 'ערכת נושא בהירה',
  'Dark theme': 'ערכת נושא כהה',

  // Refresh toasts (default label)
  'data refreshed successfully': 'הנתונים רועננו בהצלחה',
  'Failed to refresh data': 'רענון הנתונים נכשל',

  // Keyboard shortcuts reference: group titles
  Navigation: 'ניווט',
  Help: 'עזרה',
  Tabs: 'לשוניות',
  'Settings & cards': 'הגדרות וכרטיסים',

  // Keyboard shortcuts reference: global shortcut descriptions
  'Open command center': 'פתיחת ה-Command Center',
  'Show keyboard shortcuts': 'הצגת קיצורי המקלדת',
  'Close / go back': 'סגירה / חזרה',
  'Focus search': 'מעבר לשדה החיפוש',
  'Set theme to light': 'החלפה לערכת נושא בהירה',
  'Set theme to dark': 'החלפה לערכת נושא כהה',

  // Keyboard shortcuts reference: terminal shortcut descriptions
  'Toggle terminal': 'פתיחה או סגירה של הטרמינל',
  'Enter full screen': 'מעבר למסך מלא',
  'Move to start of line': 'מעבר לתחילת השורה',
  'Move to end of line': 'מעבר לסוף השורה',
  'Move to previous word': 'מעבר למילה הקודמת',
  'Move to next word': 'מעבר למילה הבאה',
  'Previous command': 'הפקודה הקודמת',
  'Next command': 'הפקודה הבאה',
  'Delete word before cursor': 'מחיקת המילה שלפני הסמן',
  'Clear from cursor to start of line': 'ניקוי מהסמן עד תחילת השורה',
  'Clear from cursor to end of line': 'ניקוי מהסמן עד סוף השורה',
  'Clear input line or cancel command': 'ניקוי שורת הקלט או ביטול הפקודה',
  'Delete character at cursor': 'מחיקת התו במיקום הסמן',
  'Tab completion': 'השלמה עם Tab',

  // Keyboard shortcuts reference: SQL editor shortcut descriptions
  Run: 'הרצה',
  Explain: 'הסבר (EXPLAIN)',
  'Format SQL': 'עיצוב SQL',
  'Next query tab': 'לשונית השאילתה הבאה',
  'Previous query tab': 'לשונית השאילתה הקודמת',
  'Close query tab': 'סגירת לשונית השאילתה',
  'Jump to tab 1': 'מעבר ללשונית 1',
  'Jump to tab 2': 'מעבר ללשונית 2',
  'Jump to tab 3': 'מעבר ללשונית 3',
  'Jump to tab 4': 'מעבר ללשונית 4',
  'Jump to tab 5': 'מעבר ללשונית 5',
  'Jump to tab 6': 'מעבר ללשונית 6',
  'Jump to tab 7': 'מעבר ללשונית 7',
  'Jump to tab 8': 'מעבר ללשונית 8',
  'Jump to last tab': 'מעבר ללשונית האחרונה',

  // Table filters: column titles from filter configs
  'Resource type': 'סוג משאב',
  'Resource ID': 'מזהה משאב',
  'Resource path': 'נתיב משאב',
  'Resource parent': 'משאב אב',
  'Actor email': 'אימייל מבצע',
  'Event ID': 'מזהה אירוע',
  'Event path': 'נתיב אירוע',
  Signature: 'חתימה',
  'Deployment status': 'סטטוס פריסה',
  'Custom attribute': 'מאפיין מותאם אישית',
  'Last activity': 'פעילות אחרונה',

  // Table filters: enum value labels from filter configs
  'User / key': 'משתמש / מפתח',
  'User (client API)': 'משתמש (Client API)',
  Hidden: 'מוסתר',
  'App installation': 'התקנת אפליקציה',
  Subscriber: 'מנוי',
  Report: 'דיווח',
  Verifying: 'באימות',
  Relationship: 'קשר',
  Point: 'נקודה',
  Polygon: 'מצולע',
  'String (deprecated)': 'מחרוזת (הוצא משימוש)',
  Fulltext: 'טקסט מלא',
  Spatial: 'מרחבי',

  // Cloud status banner and fullscreen loader
  // pragma: allowlist secret
  'Some Appwrite Cloud services are temporarily unavailable.':
    'חלק משירותי Appwrite Cloud אינם זמינים באופן זמני.', // pragma: allowlist secret
  'Scheduled maintenance is in progress.': 'תחזוקה מתוכננת מתבצעת כעת.',
  'We’re experiencing issues with some services.':
    'אנחנו חווים תקלות בחלק מהשירותים.',
  'You may have trouble accessing some services. We’re working to restore full access.':
    'ייתכן שתיתקלו בקשיים בגישה לחלק מהשירותים. אנחנו פועלים לשחזור גישה מלאה.',
  // pragma: allowlist secret
  'A subset of Appwrite Cloud services is degraded.':
    'חלק משירותי Appwrite Cloud פועלים באופן חלקי.', // pragma: allowlist secret
  'All regions are affected.': 'כל האזורים מושפעים.',
  'View Status': 'צפייה בסטטוס',

  // Deployment retention period options
  '1 Week': 'שבוע',
  '1 Month': 'חודש',
  '3 Months': '3 חודשים',
  '6 Months': '6 חודשים',
  '1 Year': 'שנה',
  '2 Years': 'שנתיים',
  '5 Years': '5 שנים',
  '10 Years': '10 שנים',

  // Command center: account entries
  'Account · General': 'חשבון · כללי',
  'Profile, name, email and account ID': 'פרופיל, שם, אימייל ומזהה חשבון',
  'Account · Security': 'חשבון · אבטחה',
  'Password, identities and MFA': 'סיסמה, זהויות ו-MFA',
  'Account · Sessions': 'חשבון · סשנים',
  'Active sessions and devices': 'סשנים פעילים ומכשירים',
  'Account · Payment methods': 'חשבון · אמצעי תשלום',
  'Saved cards and payment methods': 'כרטיסים שמורים ואמצעי תשלום',
  'Account · Billing addresses': 'חשבון · כתובות חיוב',
  'Billing addresses on your account': 'כתובות החיוב בחשבון שלכם',
  'Security · Change password': 'אבטחה · שינוי סיסמה',
  'Update your account password': 'עדכון סיסמת החשבון שלכם',
  'Security · Multi-factor authentication': 'אבטחה · אימות רב-שלבי',
  'Enable MFA with TOTP, email or SMS': 'הפעלת MFA עם TOTP, אימייל או SMS',

  // Command center: theme and help entries
  'Switch the console to light mode': 'החלפת הקונסולה למצב בהיר',
  'Switch the console to dark mode': 'החלפת הקונסולה למצב כהה',
  'Match your operating system appearance': 'התאמה למראה מערכת ההפעלה שלכם',
  'Share feedback to help us improve the console':
    'שתפו משוב כדי לעזור לנו לשפר את הקונסולה',
  'Contact support, Discord, GitHub, and system status':
    'פנייה לתמיכה, Discord, GitHub וסטטוס מערכת',

  // Command center: docs entries
  'Find guides, API references, and tutorials':
    'חיפוש מדריכים, דוקומנטציית API והדרכות',
  'Docs home': 'עמוד הבית של הדוקומנטציה',
  'Appwrite documentation home': 'עמוד הבית של דוקומנטציית Appwrite', // pragma: allowlist secret
  'Quick starts': 'התחלה מהירה',
  'Get started with Appwrite in minutes': 'התחילו עם Appwrite תוך דקות', // pragma: allowlist secret
  'API references': 'דוקומנטציית API',
  'Browse API references documentation': 'עיון בדוקומנטציית API',
  SDKs: 'ערכות SDK',
  'Client and server SDK documentation': 'דוקומנטציית SDK ללקוח ולשרת',

  // Command center: project navigation entries
  // pragma: allowlist secret
  'Toggle the built-in Appwrite CLI terminal':
    'פתיחה או סגירה של טרמינל ה-CLI המובנה של Appwrite', // pragma: allowlist secret
  'All projects in this organization': 'כל הפרויקטים בארגון הזה',
  'Project dashboard and key metrics': 'לוח הבקרה של הפרויקט ומדדים מרכזיים',
  'Connect platforms (web, iOS, Android, Flutter, server)':
    'חיבור פלטפורמות (ווב, iOS, Android, Flutter, שרת)',
  'Server API keys and tokens': 'מפתחות API וטוקנים לשרת',
  'Test REST API endpoints and Realtime subscriptions':
    'בדיקת נקודות קצה של REST API ומינויי Realtime',
  'Users, teams, sessions and authentication providers':
    'משתמשים, צוותים, סשנים וספקי אימות',
  'Manage databases, tables and collections':
    'ניהול מסדי נתונים, טבלאות ואוספים',
  'Buckets and files': 'באקטים וקבצים',
  'Serverless functions and executions': 'פונקציות serverless והרצות',
  'Push notifications, email and SMS messages':
    'התראות פוש, הודעות אימייל ו-SMS', // pragma: allowlist secret
  'Deployed websites and hosting': 'אתרים פרוסים ואירוח אתרים',
  'Adaptive video streaming, renditions and subtitles':
    'סטרימינג וידאו אדפטיבי, גרסאות קידוד וכתוביות',
  'Audit log of project events': 'יומן ביקורת של אירועי הפרויקט',
  'Usage statistics and quotas': 'נתוני שימוש ומכסות',
  'Website analytics and traffic insights': 'אנליטיקת אתרים ותובנות תעבורה',
  'Project settings, custom domains, variables, webhooks':
    'הגדרות פרויקט, דומיינים מותאמים אישית, משתנים ו-webhooks',
  'Project settings (comma shortcut)': 'הגדרות פרויקט (קיצור: פסיק)',
  'Create user': 'יצירת משתמש',

  // Command center: project tab entries (Auth, Messaging, Settings, Security)
  'Auth · Users': 'אימות · משתמשים',
  'Browse and manage your project users': 'עיון וניהול של משתמשי הפרויקט שלכם',
  'Auth · Teams': 'אימות · צוותים',
  'Group users into teams with roles': 'קיבוץ משתמשים לצוותים עם תפקידים',
  'Auth · Policies': 'אימות · מדיניות',
  'User, session, email, membership, and password policies':
    'מדיניות משתמשים, סשנים, אימיילים, חברויות וסיסמאות',
  'Auth · Policies · Sessions': 'אימות · מדיניות · סשנים',
  'Session length, limits, alerts, and invalidation':
    'משך סשן, מגבלות, התראות וביטול תוקף',
  'Auth · Policies · Users': 'אימות · מדיניות · משתמשים',
  'Maximum number of users allowed in the project':
    'מספר המשתמשים המרבי המותר בפרויקט',
  'Auth · Policies · Emails': 'אימות · מדיניות · אימיילים',
  'Block free, aliased, disposable, and corporate emails at signup':
    'חסימת אימיילים חינמיים, עם כינוי, חד-פעמיים וארגוניים בהרשמה',
  'Auth · Policies · Memberships': 'אימות · מדיניות · חברויות',
  'Hide member name, email, or MFA status from other team members':
    'הסתרת שם, אימייל או סטטוס MFA של חבר צוות משאר חברי הצוות',
  'Auth · Policies · Passwords': 'אימות · מדיניות · סיסמאות',
  'Security · Passkeys': 'אבטחה · מפתחות גישה',
  'Sign in with a fingerprint, face or device PIN':
    'התחברות עם טביעת אצבע, זיהוי פנים או קוד PIN של המכשיר',
  'Auth · Policies · Passkeys': 'אימות · מדיניות · מפתחות גישה',
  'Relying party ID and allowed origins for passkey sign-in':
    'מזהה צד מסתמך ומקורות מורשים להתחברות עם מפתח גישה',
  'Password history, dictionary, and personal data checks':
    'בדיקות היסטוריית סיסמאות, מילון ונתונים אישיים',
  'Auth · Social providers': 'אימות · ספקי OAuth',
  'Configure OAuth2 providers for social login': 'הגדרת ספקי OAuth2',
  'Auth · OAuth2 server · Server': 'אימות · שרת OAuth2 · שרת',
  'Configure OAuth2 authorization server for third-party apps':
    'הגדרת שרת הרשאות OAuth2 לאפליקציות צד שלישי',
  'Auth · OAuth2 server · Apps': 'אימות · שרת OAuth2 · אפליקציות',
  'Manage OAuth2 client apps for this project':
    'ניהול אפליקציות לקוח OAuth2 לפרויקט הזה',
  'Auth · Templates': 'אימות · תבניות',
  'Customize verification, recovery and magic URL emails':
    'התאמה אישית של אימיילים לאימות, לשחזור ול-Magic URL',
  'Auth · Settings': 'אימות · הגדרות',
  'Configure auth methods and mock phone numbers':
    'הגדרת שיטות אימות ומספרי טלפון מדומים',
  'Messaging · Messages': 'הודעות · הודעות', // pragma: allowlist secret
  'Sent and scheduled messages': 'הודעות שנשלחו ושמתוזמנות', // pragma: allowlist secret
  'Messaging · Topics': 'הודעות · נושאים',
  'Subscriber topics for fan-out messaging':
    'נושאי מנויים לשליחת הודעות בתפוצה רחבה',
  'Messaging · Providers': 'הודעות · ספקים',
  'Videos · Encoding profiles': 'סרטונים · פרופילי קידוד',
  'Resolution and bitrate targets for renditions':
    'יעדי רזולוציה ו-Bitrate לגרסאות קידוד',
  'Email, SMS and push providers': 'ספקי אימייל, SMS ופוש',
  'Settings · Overview': 'הגדרות · סקירה',
  'Project ID, name, region, API endpoint':
    'מזהה פרויקט, שם, אזור ונקודת קצה של ה-API',
  'Settings · Custom domains': 'הגדרות · דומיינים מותאמים אישית',
  'Custom domains for your project endpoint':
    'דומיינים מותאמים אישית לנקודת הקצה של הפרויקט',
  'Settings · Variables': 'הגדרות · משתנים',
  'Project-level environment variables': 'משתני סביבה ברמת הפרויקט',
  'Settings · Webhooks': 'הגדרות · Webhooks',
  'HTTP callbacks for project events': 'קריאות HTTP חוזרות לאירועי הפרויקט',
  'Settings · Migrations': 'הגדרות · מיגרציות',
  'Import data from other backends': 'ייבוא נתונים משירותי backend אחרים',
  'Settings · SMTP': 'הגדרות · SMTP',
  'Custom SMTP server for outgoing emails':
    'שרת SMTP מותאם אישית לאימיילים יוצאים',
  Advisor: 'יועץ',
  Firewall: 'חומת אש',
  'Security · Firewall rules': 'אבטחה · כללי חומת אש',
  // Function and site overview cards, filter chips
  '1 rule': 'כלל אחד',
  '{count} rules': '{count} כללים',
  'vs previous 24 hours': 'לעומת 24 השעות הקודמות',
  'No blocked traffic yet': 'עדיין אין תעבורה חסומה',
  'Denied requests will show up here.': 'בקשות שנדחו יופיעו כאן.',
  '24 hours ago': 'לפני 24 שעות',
  'No requests yet': 'עדיין אין בקשות',
  'No bandwidth yet': 'עדיין אין תעבורת נתונים',
  Humans: 'בני אדם',
  Bots: 'בוטים',
  only: 'בלבד',
  On: 'פעיל',
  SSR: 'SSR',
  Static: 'סטטי',
  'IP allow/block lists and request rules':
    'רשימות היתר/חסימה של IP וכללי בקשות',

  // Command center: project settings card entries
  'Settings · Project name': 'הגדרות · שם הפרויקט',
  'Rename your project': 'שינוי שם הפרויקט שלכם',
  'Settings · API credentials': 'הגדרות · פרטי גישה ל-API',
  'Project ID and API endpoint for SDKs':
    'מזהה פרויקט ונקודת קצה של ה-API עבור ערכות SDK',
  'Settings · Services': 'הגדרות · שירותים',
  // pragma: allowlist secret
  'Enable or disable Appwrite services for this project':
    'הפעלה או השבתה של שירותי Appwrite לפרויקט הזה', // pragma: allowlist secret
  'Settings · Transfer project': 'הגדרות · העברת פרויקט',
  'Move this project to a different organization':
    'העברת הפרויקט הזה לארגון אחר',
  'Settings · Delete project': 'הגדרות · מחיקת פרויקט',
  'Permanently delete this project and all its data':
    'מחיקה לצמיתות של הפרויקט הזה וכל הנתונים שלו',

  // Command center: organization entries
  // pragma: allowlist secret
  'Browse and publish Appwrite marketplace apps':
    'עיון ופרסום של אפליקציות במרקטפלייס של Appwrite', // pragma: allowlist secret
  'Manage organization-level custom domains':
    'ניהול דומיינים מותאמים אישית ברמת הארגון',
  'Organization settings (members, billing, compliance)':
    'הגדרות ארגון (חברי צוות, חיוב, ציות)',
  'Organization members and roles': 'חברי הארגון ותפקידיהם',
  'Plan, payment methods and invoices': 'תוכנית, אמצעי תשלום וחשבוניות',
  'Settings · OAuth apps': 'הגדרות · אפליקציות OAuth',
  'Third-party OAuth apps with access to this organization':
    'אפליקציות OAuth של צד שלישי עם גישה לארגון הזה',
  'Settings · API keys': 'הגדרות · מפתחות API',
  'Org-level API keys for automation': 'מפתחות API ברמת הארגון לאוטומציה',
  'Settings · Delete organization': 'הגדרות · מחיקת ארגון',
  'Permanently delete this organization': 'מחיקה לצמיתות של הארגון הזה',
  'Spin up a new project in this organization': 'הקמת פרויקט חדש בארגון הזה',
  'Create a new organization': 'יצירת ארגון חדש',
  'Invite a new member to this organization': 'הזמנת חבר צוות חדש לארגון הזה',

  // Command center: create command descriptions
  'Create a new database': 'יצירת מסד נתונים חדש',
  'Create a new bucket': 'יצירת באקט חדש',
  'Create a new function': 'יצירת פונקציה חדשה',
  'Create a new site': 'יצירת אתר חדש',
  'Create a new video': 'יצירת סרטון חדש',
  'Create a new team': 'יצירת צוות חדש',
  'Create a new user': 'יצירת משתמש חדש',

  // Command center: organization navigation
  'DPA, BAA, SOC 2, HIPAA, GDPR': 'DPA, BAA, SOC 2, HIPAA, GDPR',

  // Command center: resource search commands
  'Search databases': 'חיפוש מסדי נתונים',
  'Search users': 'חיפוש משתמשים',
  'Search teams': 'חיפוש צוותים',
  'Search buckets': 'חיפוש באקטים',
  'Search buckets...': 'חיפוש באקטים...',
  'Search functions': 'חיפוש פונקציות',
  'Search sites': 'חיפוש אתרים',
  'Search messages': 'חיפוש הודעות',
  'Search topics': 'חיפוש נושאים',
  'Search providers': 'חיפוש ספקים',
  'Search videos': 'חיפוש סרטונים',
  'Search projects': 'חיפוש פרויקטים',
  'Find a database by name or ID': 'חיפוש מסד נתונים לפי שם או מזהה',
  'Find a user by name, email or ID': 'חיפוש משתמש לפי שם, אימייל או מזהה',
  'Find a team by name or ID': 'חיפוש צוות לפי שם או מזהה',
  'Find a storage bucket by name or ID': 'חיפוש באקט אחסון לפי שם או מזהה',
  'Find a function by name or ID': 'חיפוש פונקציה לפי שם או מזהה',
  'Find a site by name or ID': 'חיפוש אתר לפי שם או מזהה',
  'Find a message by content or ID': 'חיפוש הודעה לפי תוכן או מזהה',
  'Find a topic by name or ID': 'חיפוש נושא לפי שם או מזהה',
  'Find a provider by name or ID': 'חיפוש ספק לפי שם או מזהה',
  'Find a video by name or ID': 'חיפוש סרטון לפי שם או מזהה',
  'Find a project in this organization': 'חיפוש פרויקט בארגון הזה',

  // Command center: local actions and groups
  'See all keyboard shortcuts': 'הצגת כל קיצורי המקלדת',
  'Pick a console user to operate as. Your operator account stays signed in.':
    'בחרו משתמש קונסול לפעול בשמו. חשבון האופרטור שלכם נשאר מחובר.',
  'Pick a function to execute': 'בחירת פונקציה להרצה',
  'Open project activity log': 'פתיחת יומן הפעילות של הפרויקט',
  'View activity log': 'צפייה ביומן הפעילות',
  Results: 'תוצאות',

  // Database create wizard: compute tiers, replicas, and pricing
  Micro: 'מיקרו',
  Small: 'קטן',
  Medium: 'בינוני',
  Large: 'גדול',
  Replicas: 'רפליקות',
  off: 'כבוי',
  '1 replica': 'רפליקה אחת',
  '2 replicas': '2 רפליקות',
  '3 replicas': '3 רפליקות',
  '4 replicas': '4 רפליקות',
  '5 replicas': '5 רפליקות',
  'Primary instance only. Suitable for development and workloads that can tolerate brief downtime.':
    'מופע ראשי בלבד. מתאים לפיתוח ולעומסי עבודה שיכולים לספוג השבתה קצרה.',
  'One read replica to offload queries and reduce recovery time if the primary fails.':
    'רפליקת קריאה אחת להפחתת עומס שאילתות ולקיצור זמן ההתאוששות אם המופע הראשי נכשל.',
  'Two read replicas for higher throughput and smoother operation during maintenance.':
    'שתי רפליקות קריאה לתפוקה גבוהה יותר ולפעולה חלקה יותר בזמן תחזוקה.',
  'Three read replicas for production workloads with sustained read demand.':
    'שלוש רפליקות קריאה לעומסי עבודה בסביבת ייצור עם ביקוש קריאה מתמשך.',
  'Four read replicas for large-scale read traffic and increased failover capacity.':
    'ארבע רפליקות קריאה לתעבורת קריאה בקנה מידה גדול וליכולת failover מוגברת.',
  'Maximum self-serve replica count for high-traffic production environments.':
    'מספר הרפליקות המרבי בשירות עצמי לסביבות ייצור עתירות תעבורה.',
  '$10 of compute credits for database usage included every month.':
    'כל חודש כלולים $10 של קרדיט מחשוב לשימוש במסד הנתונים.',

  // Command center: SQL editor action entries
  'Execute the current SQL in the editor': 'הרצת ה-SQL הנוכחי בעורך',
  'Show the query execution plan': 'הצגת תוכנית ביצוע השאילתה',
  'Save the current SQL as a personal or team query':
    'שמירת ה-SQL הנוכחי כשאילתה אישית או צוותית',
  'Format the current SQL in the editor': 'עיצוב ה-SQL הנוכחי בעורך',
  'Undo the last SQL editor change': 'ביטול השינוי האחרון בעורך ה-SQL',
  'Redo the last undone SQL editor change':
    'שחזור השינוי האחרון שבוטל בעורך ה-SQL',
  'Switch to the next SQL editor tab': 'מעבר ללשונית הבאה בעורך ה-SQL',
  'Switch to the previous SQL editor tab': 'מעבר ללשונית הקודמת בעורך ה-SQL',
  'Open a new SQL editor tab': 'פתיחת לשונית חדשה בעורך ה-SQL',
  'Close the current SQL editor tab': 'סגירת הלשונית הנוכחית בעורך ה-SQL',
  'Pick a SQL editor tab to open': 'בחירת לשונית לפתיחה בעורך ה-SQL',

  // Event editor
  'All databases': 'כל מסדי הנתונים',
  'All buckets': 'כל הבאקטים',
  'All functions': 'כל הפונקציות',
  'All teams': 'כל הצוותים',
  'All topics': 'כל הנושאים',
  'All tables': 'כל הטבלאות',
  'All files': 'כל הקבצים',
  'All rows': 'כל השורות',
  'All columns': 'כל העמודות',
  'All indexes': 'כל האינדקסים',
  'Edit channel': 'עריכת ערוץ',
  'Create channel': 'יצירת ערוץ',
  'Edit event': 'עריכת אירוע',
  'Create event': 'יצירת אירוע',
  'Build a Realtime channel to subscribe to. Use wildcards (*) to match multiple resources.':
    'בנו ערוץ Realtime להרשמה. השתמשו בתווים כלליים (*) כדי להתאים למספר משאבים.',
  'Select events that will trigger your function or webhook.':
    'בחרו אירועים שיפעילו את הפונקציה או ה-webhook שלכם.',
  'Select file': 'בחירת קובץ',
  'Select tool': 'בחירת כלי',
  Service: 'שירות',
  'Bucket (optional)': 'באקט (אופציונלי)',
  'Function (optional)': 'פונקציה (אופציונלי)',
  'Team (optional)': 'צוות (אופציונלי)',
  'User (optional)': 'משתמש (אופציונלי)',
  'Topic (optional)': 'נושא (אופציונלי)',
  'Provider (optional)': 'ספק (אופציונלי)',
  'Video (optional)': 'סרטון (אופציונלי)',
  'Resource (optional)': 'משאב (אופציונלי)',
  'Table (optional)': 'טבלה (אופציונלי)',
  'File (optional)': 'קובץ (אופציונלי)',
  'Row (optional)': 'שורה (אופציונלי)',
  'Column (optional)': 'עמודה (אופציונלי)',
  'Index (optional)': 'אינדקס (אופציונלי)',
  'Action (optional)': 'פעולה (אופציונלי)',
  'Attribute (optional)': 'מאפיין (אופציונלי)',
  'e.g. account or databases.*.tables.*.rows.*':
    'לדוגמה: account או databases.*.tables.*.rows.*',
  'e.g. databases.*.tables.*.rows.*.create':
    'לדוגמה: databases.*.tables.*.rows.*.create',

  // Deployment detail, keyboard visualizer, code block
  'Deployment details': 'פרטי פריסה',
  'Keyboard layout': 'פריסת מקלדת',
  'Press keys in order': 'לחצו על המקשים לפי הסדר',
  example: 'דוגמה',

  // Error pages
  'Project Not Found': 'הפרויקט לא נמצא',
  'This project could not be found or you do not have access to view it.':
    'הפרויקט לא נמצא או שאין לכם גישה לצפות בו.',
  'You do not have permission to access this project. Please contact your administrator if you believe this is an error.':
    'אין לכם הרשאה לגשת לפרויקט הזה. פנו למנהל המערכת אם לדעתכם מדובר בטעות.',
  // pragma: allowlist secret
  'This page needs a connection to Appwrite. Reconnect to the internet, then try again - we can reload automatically when you are back online.':
    'הדף הזה זקוק לחיבור ל-Appwrite. התחברו מחדש לאינטרנט ונסו שוב, נטען מחדש אוטומטית כשתחזרו להיות מקוונים.', // pragma: allowlist secret
  'Update available': 'עדכון זמין',
  'A newer version of the console was deployed while you had this tab open. Reload the page to continue.':
    'גרסה חדשה יותר של הקונסולה נפרסה בזמן שהלשונית הזו הייתה פתוחה. טענו מחדש את הדף כדי להמשיך.',
  'An unexpected error occurred.': 'אירעה שגיאה בלתי צפויה.',
  'Error details copied to clipboard': 'פרטי השגיאה הועתקו ללוח',
  'If your connection looks fine, check our':
    'אם החיבור שלכם נראה תקין, בדקו את',
  'status page': 'דף הסטטוס שלנו',
  'for service updates.': 'לעדכוני שירות.',
  'No error details available': 'אין פרטי שגיאה זמינים',
  'Copy error details': 'העתקת פרטי השגיאה',
  'We’ve already logged it to our error system and will probably spin up a super agent any minute to hunt this bug down. If you think this might be more than a client-side hiccup, check our':
    'כבר תיעדנו את זה במערכת השגיאות שלנו, וכנראה שבכל רגע יופעל סוכן-על שיצא לצוד את הבאג הזה. אם לדעתכם מדובר ביותר מתקלה רגעית בצד הלקוח, בדקו את',
  'Until then - try again or head home. You’ve got this.':
    'עד אז, נסו שוב או חזרו לדף הבית. אתם על זה.',
  'Reload page': 'טעינת הדף מחדש',
  'Try again': 'נסו שוב',
  'Go back': 'חזרה',
  'Go home': 'חזרה לדף הבית',
  'Page not found': 'הדף לא נמצא',
  'The page you requested does not exist, may have been moved, or is temporarily unavailable.':
    'הדף שביקשתם אינו קיים, ייתכן שהועבר או שאינו זמין באופן זמני.',
  'Looking for product docs?': 'מחפשים את דוקומנטציית המוצר?',
  'Browse documentation': 'עיון בדוקומנטציה',

  // Cover generator backgrounds
  'Plain, bottom pink & purple': 'חלק, ורוד וסגול מלמטה',
  'Plain, bottom teal ambient glow': 'חלק, זוהר טורקיז מלמטה',
  'Plain, monochrome shade glow': 'חלק, זוהר מונוכרום',
  'Solid background with soft corner glow, no texture.':
    'רקע אחיד עם זוהר רך בפינות, בלי טקסטורה.',
  'Plain dark background with a large teal light leak from the lower-left corner.':
    'רקע כהה אחיד עם דליפת אור טורקיז גדולה מהפינה השמאלית התחתונה.',
  'Plain dark background with soft corner washes in a darker shade of the same color.':
    'רקע כהה אחיד עם שטיפות רכות בפינות בגוון כהה יותר של אותו צבע.',

  // Screenshot frames (cover generator, perspective cards)
  Green: 'ירוק',
  Amber: 'ענבר',
  Red: 'אדום',
  Blue: 'כחול',
  Slate: 'אפור',
  'Increase time': 'העלאת זמן',
  'Decrease time': 'הורדת זמן',
  'Start impersonation': 'התחלת התחזות',
  'Could not load this user.': 'לא ניתן היה לטעון את המשתמש הזה.',
  "The Console will run with this user's access until you exit impersonation. Actions stay attributed to your operator account.":
    'המסוף יפעל עם ההרשאות של המשתמש הזה עד שתצאו ממצב ההתחזות. הפעולות יישארו משויכות לחשבון האופרטור שלכם.',
  'Operator access': 'גישת אופרטור',
  'Operator account': 'חשבון אופרטור',
  'After you confirm, the Console will open this page.':
    'אחרי שתאשרו, המסוף ייפתח בעמוד הזה.',
  'Not set': 'לא הוגדר',
  'Browser timezone': 'אזור הזמן של הדפדפן',
  'Stored in UTC': 'נשמר ב-UTC',
  'Appwrite 2.0 is launching on Product Hunt today':
    'Appwrite 2.0 מושק היום ב-Product Hunt',
  'Appwrite 2.0 on Product Hunt': 'Appwrite 2.0 ב-Product Hunt',
  'Share your take': 'שתפו את דעתכם',
  'Just launched': 'הושק עכשיו',
  'MCP1 by Appwrite: one URL for every MCP server':
    'MCP1 מבית Appwrite: כתובת URL אחת לכל שרתי ה-MCP',
  'MCP1 by Appwrite is live': 'MCP1 מבית Appwrite הושק',
  'Try MCP1': 'נסו את MCP1',
  'Created by': 'נוצר על ידי',
  'Authorized resources': 'משאבים מורשים',
  'No scopes granted': 'לא הוענקו הרשאות גישה',
  Installations: 'התקנות',
  'Installations appear here once a team installs this app.':
    'התקנות יופיעו כאן ברגע שצוות יתקין את האפליקציה.',
  'No installations': 'אין התקנות',
  'Remove installation': 'הסרת התקנה',
  'Installation removed': 'ההתקנה הוסרה',
  'Failed to remove installation': 'הסרת ההתקנה נכשלה',
  'Teams that installed this app and the scopes they granted. Removing an installation revokes its access tokens.':
    'צוותים שהתקינו את האפליקציה והרשאות הגישה שהעניקו. הסרת התקנה מבטלת את טוקני הגישה שלה.',
  'The app loses access to this team immediately and its installation tokens stop working. The team can install the app again later.':
    'האפליקציה מאבדת מיד את הגישה לצוות הזה וטוקני ההתקנה שלה מפסיקים לעבוד. הצוות יוכל להתקין את האפליקציה שוב מאוחר יותר.',
  'App keys': 'מפתחות אפליקציה',
  'App key created': 'מפתח האפליקציה נוצר',
  'App key deleted': 'מפתח האפליקציה נמחק',
  'Create key': 'יצירת מפתח',
  'Delete app key': 'מחיקת מפתח אפליקציה',
  'Failed to create app key': 'יצירת מפתח האפליקציה נכשלה',
  'Failed to delete app key': 'מחיקת מפתח האפליקציה נכשלה',
  'Key value': 'ערך המפתח',
  'No app keys': 'אין מפתחות אפליקציה',
  'Create a key when your app needs to authenticate as itself, such as when it mints installation tokens.':
    'צרו מפתח כשהאפליקציה צריכה להזדהות בשם עצמה, למשל כדי להנפיק טוקני התקנה.',
  'Copy the key into your server environment. You can copy it again later from the keys list.':
    'העתיקו את המפתח לסביבת השרת שלכם. אפשר להעתיק אותו שוב מאוחר יותר מרשימת המפתחות.',
  'Never ship app keys in mobile apps, SPAs, or public repositories. Store them in a secrets manager.':
    'לעולם אל תכללו מפתחות אפליקציה באפליקציות מובייל, ב-SPA או במאגרים ציבוריים. שמרו אותם במנהל סודות.',
  'Requests signed with this key stop working immediately. This cannot be undone.':
    'בקשות שנחתמו עם המפתח הזה יפסיקו לעבוד מיד. לא ניתן לבטל פעולה זו.',
  'Your app signs a JWT with an app key to authenticate as itself, for example to mint installation access tokens. Delete a key to revoke it.':
    'האפליקציה שלכם חותמת JWT עם מפתח אפליקציה כדי להזדהות בשם עצמה, למשל כדי להנפיק טוקני גישה להתקנה. מחקו מפתח כדי לבטל אותו.',
  'Self-registered': 'נרשמה עצמאית',
  'Suggested app': 'אפליקציה מומלצת',
  'App key copied': 'מפתח האפליקציה הועתק',
  'Load more': 'טעינת עוד',
  'Loading more failed. Try again.': 'טעינת פריטים נוספים נכשלה. נסו שוב.',
  'Browse Init events': 'עיון באירועי Init',
  'Switch between past and upcoming Init launch weeks.':
    'מעבר בין שבועות השקה קודמים ועתידיים של Init.',
  Past: 'עבר',
  Upcoming: 'בקרוב',
  'AUGUST 31 - SEPTEMBER 4': '31 באוגוסט - 4 בספטמבר',
  'NOVEMBER 30 - DECEMBER 4': '30 בנובמבר - 4 בדצמבר',
  'Starts in': 'מתחיל בעוד',
  'Join us on our biggest Init ever. 5 days, 5 new product launches. It will be electric.':
    'הצטרפו ל-Init הגדול ביותר שלנו אי פעם. 5 ימים, 5 השקות מוצר חדשות. זה הולך להיות מחשמל.',
  "Init 5 is live. Catch today's reveal and join the launch event on Discord.":
    'Init 5 באוויר. אל תפספסו את החשיפה של היום והצטרפו לאירוע ההשקה ב-Discord.',
  'Init 5 is a wrap. Explore every launch from the week.':
    'Init 5 הסתיים. גלו את כל ההשקות של השבוע.',
  'Init 5 launch event': 'אירוע ההשקה של Init 5',
  'Introducing Appwrite Analytics': 'מציגים את Appwrite Analytics',
  'Introducing Appwrite Videos': 'מציגים את Appwrite Videos',
  'Introducing Appwrite Zero': 'מציגים את Appwrite Zero',
  'Introducing Appwrite Monitors & Appwrite Beep':
    'מציגים את Appwrite Monitors ואת Appwrite Beep',
  'Introducing Appwrite Reviews': 'מציגים את Appwrite Reviews',
  'One more thing': 'עוד דבר אחד',
  "What's next for TablesDB": 'מה הלאה ב-TablesDB',
  'Joins, aggregates and grouping in one query, and faster on every engine.':
    'Joins, צבירות וקיבוץ בשאילתה אחת, ומהיר יותר בכל מנוע.',
  'Init has one more thing to show you.': 'ל-Init יש עוד דבר אחד להראות לכם.',
  'Check back when the countdown ends.': 'חזרו לכאן כשהספירה לאחור תסתיים.',
  'View launch': 'צפו בהשקה',
  'Ask us anything': 'שאלו אותנו הכול',
  'Bring your questions about every Init 5 launch. The team answers live on r/appwrite.':
    'הביאו את השאלות שלכם על כל השקה של Init 5. הצוות עונה בשידור חי ב-r/appwrite.',
  'The team answered your questions about every Init 5 launch on r/appwrite.':
    'הצוות ענה על השאלות שלכם על כל השקה של Init 5 ב-r/appwrite.',
  Previews: 'תצוגות מקדימות',
  'Early access. Saved in this browser.': 'גישה מוקדמת. נשמר בדפדפן הזה.',
  'Appwrite Analytics': 'Appwrite Analytics',
  'Visitor, page, and campaign tracking.':
    'מעקב אחרי מבקרים, עמודים וקמפיינים.',
  'Appwrite Videos': 'Appwrite Videos',
  'Transcode, stream, and caption videos.': 'קידוד, הזרמה וכתוביות לסרטונים.',
  'Appwrite Reviews': 'Appwrite Reviews',
  'Review pull requests with AI.': 'סקירת Pull requests עם AI.',
  'Repository not available': 'ה-repo לא זמין',
  "This Git installation can no longer reach the repository. If it was removed from the installation's repository access, add it back with Update repository access. If it was deleted or moved, connect it again.":
    'התקנת ה-Git הזו כבר לא מגיעה ל-repo. אם הוא הוסר מהרשאות הגישה ל-repos של ההתקנה, הוסיפו אותו חזרה דרך עדכון הגישה ל-repos. אם הוא נמחק או הועבר, חברו אותו מחדש.',
  'Update repository access': 'עדכון הגישה ל-repos',
  // Halloween caution tape
  Caution: 'זהירות',
  'Spooky zone': 'אזור מפחיד',
  // GitHub star wizard
  'Enjoying Appwrite?': 'נהנים מ-Appwrite?',
  'Appwrite is open source and built in the open. A star helps more developers discover it.':
    'Appwrite הוא קוד פתוח שנבנה בשקיפות מלאה. כוכב עוזר ליותר מפתחים לגלות אותו.',
  'No thanks': 'לא תודה',
  'One-time ask, promise. May your builds be ever green.':
    'מבקשים רק פעם אחת, מבטיחים. שה-builds שלכם יהיו תמיד ירוקים.',
  'Settings · Identity servers': 'הגדרות · שרתי זהויות',
  'LDAP directory sign-in': 'התחברות דרך ספריית LDAP',
  // MongoDB collection tools (documents, indexes, aggregations, transfer)
  'Matched {matched}, updated {modified}, inserted {inserted}':
    'תאמו {matched}, עודכנו {modified}, נוספו {inserted}',
  'Matched {matched}, updated {modified}': 'תאמו {matched}, עודכנו {modified}',
  '{count} documents deleted': '{count} מסמכים נמחקו',
  '{count} documents match this filter.': '{count} מסמכים תואמים למסנן הזה.',
  'The filter is empty, so every document is updated. Type the collection name to confirm.':
    'המסנן ריק, ולכן כל המסמכים יעודכנו. הקלידו את שם האוסף לאישור.',
  '1 existing document fails these rules.':
    'מסמך קיים אחד לא עומד בכללים האלה.',
  '{count} existing documents fail these rules.':
    '{count} מסמכים קיימים לא עומדים בכללים האלה.',
  '{locale}, strength {strength}': '{locale}, עוצמה {strength}',
  'Scan the collection and its indexes for corruption and inconsistencies. Both checks lock the collection while they run, so reads and writes wait. A full check takes longer.':
    'סרקו את האוסף ואת האינדקסים שלו כדי לאתר נתונים פגומים וחוסר עקביות. שתי הבדיקות נועלות את האוסף בזמן שהן רצות, ולכן קריאות וכתיבות ממתינות. בדיקה מלאה נמשכת זמן רב יותר.',
  'An index can use only one of the text, 2dsphere, 2d, hashed and wildcard types.':
    'אינדקס יכול להשתמש רק בסוג אחד מבין: טקסט, 2dsphere, 2d, Hashed ו-Wildcard.',
  'An index can have only one hashed field.':
    'לאינדקס יכול להיות רק שדה Hashed אחד.',
  'An index can have only one wildcard field.':
    'לאינדקס יכול להיות רק שדה Wildcard אחד.',
  'A 2d field must come first in the index.':
    'שדה 2d חייב להופיע ראשון באינדקס.',
  'A TTL index cannot be on the _id field.':
    'אי אפשר ליצור אינדקס TTL על השדה _id.',
  'Wildcard indexes cannot be sparse.':
    'אינדקסים מסוג Wildcard לא יכולים להיות דלילים.',
  'Text and 2d indexes compare strings by binary value and do not support collation.':
    'אינדקסים מסוג טקסט ו-2d משווים מחרוזות לפי ערך בינארי ואינם תומכים ב-Collation.',
  'A unique index checks every document, which adds time on large collections.':
    'אינדקס ייחודי בודק כל מסמך, מה שמוסיף זמן באוספים גדולים.',
  'MongoDB builds the index while reads and writes continue, and locks the collection only briefly at the start and end. The build scans every document and adds load until it finishes.':
    'MongoDB בונה את האינדקס בזמן שקריאות וכתיבות ממשיכות, ונועל את האוסף רק לרגע בתחילת הבנייה ובסופה. הבנייה סורקת כל מסמך ומוסיפה עומס עד שהיא מסתיימת.',
  '{count} documents exported. The export stopped early because the server cut a result short.':
    '{count} מסמכים יוצאו. הייצוא נעצר מוקדם כי השרת קיצר את אחת התוצאות.',
  '{count} documents exported': '{count} מסמכים יוצאו',
  'up to {count}': 'עד {count}',
  'Read {count} of {total}': 'נקראו {count} מתוך {total}',
  'Document {number}': 'מסמך {number}',
  '{count} documents imported': '{count} מסמכים יובאו',
  '{count} documents ready to import.': '{count} מסמכים מוכנים לייבוא.',
  'Sent {count} of {total}': 'נשלחו {count} מתוך {total}',
  '{inserted} imported, {failed} failed': '{inserted} יובאו, {failed} נכשלו',
  'Stage {number}: each stage is an object with one operator, such as { $match: {} }.':
    'שלב {number}: כל שלב הוא אובייקט עם אופרטור אחד, למשל { $match: {} }.',
  '{count} documents (sample)': '{count} מסמכים (דגימה)',
  'Stage {number}': 'שלב {number}',
  '{operator} must be the last stage.': '{operator} חייב להיות השלב האחרון.',
  'Pipeline ran. Results were written to {name}.':
    'ה-pipeline הורץ. התוצאות נכתבו אל {name}.',
  '{operator} writes its input to a collection. It runs only when you run the pipeline.':
    '{operator} כותב את הקלט שלו לאוסף. הוא רץ רק כשמריצים את ה-pipeline.',
  'Run the whole pipeline ({shortcut} in an editor)':
    'הרצת ה-pipeline כולו ({shortcut} בעורך)',
  'First {count} documents': '{count} המסמכים הראשונים',
  'This pipeline ends with {operator} and writes its results to {name}.':
    'ה-pipeline הזה מסתיים בשלב {operator} וכותב את התוצאות שלו אל {name}.',
  '{percent} of documents': '{percent} מהמסמכים',
  'Create an index to speed up queries on this collection.':
    'צרו אינדקס כדי להאיץ שאילתות על האוסף הזה.',
  'Item {index} is not a document.': 'פריט {index} אינו מסמך.',
  '{count} documents inserted': '{count} מסמכים נוספו',
  'This query scans the collection without an index. An index on the filtered fields lets MongoDB read only the matching documents.':
    'השאילתה הזו סורקת את האוסף בלי אינדקס. אינדקס על השדות שמסננים לפיהם יאפשר ל-MongoDB לקרוא רק את המסמכים התואמים.',
  'Scanned 1 document without an index. An index on the filtered fields lets MongoDB read only the matching documents.':
    'מסמך אחד נסרק בלי אינדקס. אינדקס על השדות שמסננים לפיהם יאפשר ל-MongoDB לקרוא רק את המסמכים התואמים.',
  'Scanned {count} documents without an index. An index on the filtered fields lets MongoDB read only the matching documents.':
    '{count} מסמכים נסרקו בלי אינדקס. אינדקס על השדות שמסננים לפיהם יאפשר ל-MongoDB לקרוא רק את המסמכים התואמים.',
  '{count} documents selected': '{count} מסמכים נבחרו',
  'MongoDB cannot replace a single document in a time series collection.':
    'MongoDB לא יכול להחליף מסמך בודד באוסף של סדרת זמן.',
  "{ field: -1 } or 'index_name'": "{ field: -1 } או 'index_name'",
  Mixed: 'מעורב',
  'Index build may take a few minutes on this collection':
    'בניית אינדקס על האוסף הזה עשויה לקחת מספר דקות',
  'Index build may take considerable time on this collection':
    'בניית אינדקס על האוסף הזה עשויה לקחת זמן משמעותי',
  'Index build may take a long time on this collection':
    'בניית אינדקס על האוסף הזה עשויה לקחת זמן רב',
  '4: also punctuation that levels 1 to 3 ignore':
    '4: גם סימני פיסוק שרמות 1 עד 3 מתעלמות מהם',
  '5: identical, ties broken by code point':
    '5: זהות מלאה, הכרעה לפי נקודת קוד',
  // 2027 roadmap feedback (header banner and form)
  "We are planning Appwrite's 2027 roadmap. Tell us how Appwrite worked for you in 2026 and what should come next.":
    'אנחנו מתכננים את מפת הדרכים של Appwrite ל-2027. ספרו לנו איך הייתה השנה שלכם עם Appwrite ב-2026 ומה כדאי שיגיע בהמשך.',
  'Share feedback': 'שיתוף משוב',
  '2027 roadmap feedback': 'משוב על מפת הדרכים ל-2027',
  'Help shape the 2027 roadmap': 'עזרו לנו לעצב את מפת הדרכים ל-2027',
  'Every question is optional, and candid answers help us most.':
    'כל השאלות אופציונליות, ותשובות כנות עוזרות לנו יותר מכל.',
  'What in Appwrite was most useful to you in 2026?':
    'מה ב-Appwrite היה הכי שימושי עבורכם ב-2026?',
  'What is missing, or harder than it should be?':
    'מה חסר, או מסובך יותר ממה שצריך?',
  'If we could build or fix one thing in 2027, what should it be?':
    'אם נוכל לבנות או לתקן דבר אחד בלבד ב-2027, מה זה צריך להיות?',
  'Your answers are sent to the Appwrite team with your account email.':
    'התשובות נשלחות לצוות Appwrite יחד עם כתובת האימייל של החשבון שלכם.',
  'Your answers have been sent to the Appwrite team.':
    'התשובות שלכם נשלחו לצוות Appwrite.',
  // Runtime lifecycle banner and runtime selector
  'Runtime reaching end of life': 'סביבת הריצה מתקרבת לסוף התמיכה',
  '{runtime} reaches its end of life on {date}.':
    'התמיכה ב-{runtime} מסתיימת ב-{date}.',
  'New builds on it will be refused from {date}.':
    'החל מ-{date} בניות חדשות לא יתאפשרו.',
  'Switch to a supported version before then.': 'עברו לגרסה נתמכת לפני כן.',
  'Runtime deprecated': 'סביבת הריצה הוצאה משימוש',
  '{runtime} has reached its end of life.': 'התמיכה ב-{runtime} הסתיימה.',
  'New builds on it will be refused once it is frozen.':
    'לאחר ההקפאה בניות חדשות לא יתאפשרו.',
  'Switch to a supported version, such as {replacement}, before then.':
    'עברו לגרסה נתמכת, למשל {replacement}, לפני כן.',
  'Builds paused': 'הבניות מושהות',
  '{runtime} has reached its end of life and is frozen, so new builds on it are refused.':
    'התמיכה ב-{runtime} הסתיימה וסביבת הריצה הוקפאה, ולכן בניות חדשות נדחות.',
  'Your active deployment keeps serving. Switch to a supported version to deploy again.':
    'הפריסה הפעילה ממשיכה לפעול. עברו לגרסה נתמכת כדי לפרוס שוב.',
  'On {date}, Appwrite moves this site to {replacement} and rebuilds it.':
    'ב-{date}, Appwrite יעביר את האתר ל-{replacement} ויבנה אותו מחדש.',
  'On {date}, Appwrite moves this function to {replacement} and rebuilds it.':
    'ב-{date}, Appwrite יעביר את הפונקציה ל-{replacement} ויבנה אותה מחדש.',
  'Change runtime': 'שינוי סביבת הריצה',
  'Runtime lifecycle': 'מחזור החיים של סביבות ריצה',
  Frozen: 'מוקפא',
  'Not available': 'לא זמין',
  'No {items}': 'אין {items}',
  'Nothing to copy.': 'אין מה להעתיק.',
  'Type {name} to confirm':
    'הקלידו {name} לאישור',
  '{name} build completed successfully.':
    'הבנייה של {name} הושלמה.',
  '{name} build failed.':
    'הבנייה של {name} נכשלה.',
  '{name} build timed out.':
    'הבנייה של {name} חרגה מהזמן.',
  '{name} build was canceled.':
    'הבנייה של {name} בוטלה.',
  '1 active key':
    'מפתח פעיל אחד',
  '{count} active keys':
    '{count} מפתחות פעילים',
  'Unresolved':
    'לא נפתרה',
  'Live deployment':
    'פריסה פעילה',
}
