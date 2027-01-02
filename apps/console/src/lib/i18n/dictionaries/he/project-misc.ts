/**
 * Hebrew translations for messaging, settings, api-keys, apps, usage, overview,
 * realtime, activity, and other project console areas.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heProjectMiscDictionary: Record<string, string> = {
  // Common actions and labels
  Cancel: 'ביטול',
  Delete: 'מחיקה',
  Update: 'עדכון',
  Copy: 'העתקה',
  'Copy ID': 'העתקת מזהה',
  'Copy name': 'העתקת שם',
  'Copy as JSON': 'העתקה כ-JSON',
  Done: 'סיום',
  Name: 'שם',
  Never: 'אף פעם',
  'Copied to clipboard': 'הועתק ללוח',
  'Name is required': 'נדרש שם',
  'This action cannot be undone.': 'פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete': 'האם אתם בטוחים שברצונכם למחוק את',
  'Try a different search term.': 'נסו מונח חיפוש אחר.',

  // API keys
  'API key created successfully': 'מפתח ה-API נוצר בהצלחה',
  'Failed to create API key': 'יצירת מפתח ה-API נכשלה',
  'API key updated successfully': 'מפתח ה-API עודכן בהצלחה',
  'Failed to update API key': 'עדכון מפתח ה-API נכשל',
  'API key deleted successfully': 'מפתח ה-API נמחק בהצלחה',
  'Failed to delete API key': 'מחיקת מפתח ה-API נכשלה',
  'API key deleted': 'מפתח ה-API נמחק',
  'API keys': 'מפתחות API',
  'Search API keys...': 'חיפוש מפתחות API...',
  'Create API key': 'יצירת מפתח API',
  "You don't have permission to create API keys.":
    'אין לכם הרשאה ליצור מפתחות API.',
  'No API keys created': 'לא נוצרו מפתחות API',
  // pragma: allowlist secret
  'Create an API key to authenticate your applications and access Appwrite services. API keys provide secure access to your project resources.':
    'צרו מפתח API כדי לאמת את האפליקציות שלכם ולגשת לשירותי Appwrite. מפתחות API מספקים גישה מאובטחת למשאבי הפרויקט שלכם.', // pragma: allowlist secret
  'Get started with your language of choice': 'התחילו עם השפה לבחירתכם',
  'No API keys match your search': 'אין מפתחות API התואמים לחיפוש שלכם',
  'Delete API key': 'מחיקת מפתח API',
  'this API key': 'מפתח API זה',
  'API key created': 'מפתח ה-API נוצר',
  'Update API key': 'עדכון מפתח API',
  'Your new API key': 'מפתח ה-API החדש שלכם',
  'Copy and store it securely. You can view the full key anytime from the API keys list.':
    'העתיקו ושמרו אותו במקום מאובטח. ניתן לצפות במפתח המלא בכל עת מרשימת מפתחות ה-API.',
  'Enter API key name': 'הזינו שם למפתח ה-API',
  'Last used': 'שימוש אחרון',
  'API key': 'מפתח API',
  'Hide key': 'הסתרת מפתח',
  'Show key': 'הצגת מפתח',
  'Copy key': 'העתקת מפתח',
  "The full key value isn't shown here. Find this key in the API keys list to view and copy it.":
    'ערך המפתח המלא אינו מוצג כאן. מצאו את המפתח ברשימת מפתחות ה-API כדי לצפות בו ולהעתיק אותו.',
  'Expiration date': 'תאריך תפוגה',
  'Invalid date format': 'פורמט תאריך לא תקין',
  'Expiration date must be in the future': 'תאריך התפוגה חייב להיות בעתיד',
  '1 week': 'שבוע',
  '1 month': 'חודש',
  '6 months': 'שישה חודשים',
  '1 year': 'שנה',
  'Custom date': 'תאריך מותאם אישית',
  Scopes: 'הרשאות גישה',
  'Select the scopes this API key will have access to.':
    'בחרו את היקפי הגישה שאליהם יוכל מפתח ה-API הזה לגשת.',
  'Learn more about API key scopes': 'למידע נוסף על היקפי גישה של מפתחות API',
  'Prefer ephemeral keys in Functions and Sites':
    'העדיפו מפתחות זמניים בפונקציות ובאתרים',
  'Ephemeral keys are more secure than a long-lived API key. Appwrite generates a scoped key for every function execution, site build, and SSR request that expires on its own, so there is no secret to store or rotate.':
    'מפתחות זמניים מאובטחים יותר ממפתח API ארוך טווח. Appwrite יוצר לכל הרצה של פונקציה, Build של אתר ובקשת SSR מפתח שמוגבל להרשאות הגישה שהגדרתם ופג תוקף מעצמו, כך שאין סוד לשמור או להחליף.',
  'Learn more about ephemeral keys': 'למידע נוסף על מפתחות זמניים',

  // Explorer
  Explorer: 'אקספלורר',
  'Playground mode': 'מצב סביבת הניסוי',
  APIs: 'ממשקי API',
  Other: 'אחר',

  // Onboarding
  'Progress by product': 'התקדמות לפי מוצר',
  'Connect your app first.': 'חברו את האפליקציה שלכם תחילה.',
  'Connect this project, then complete each product area - one clear action at a time.':
    'חברו את הפרויקט הזה, ואז השלימו כל תחום מוצר, פעולה ברורה אחת בכל פעם.',
  "We're focused on building a product Appwriters love. The best way we grow is when the community helps spread the word.":
    'אנחנו מתמקדים בבניית מוצר ש-Appwriters אוהבים. הדרך הטובה ביותר שלנו לצמוח היא כשהקהילה עוזרת לספר עלינו.',
  Breakdown: 'פירוט',
  'Go to dashboard': 'מעבר ללוח הבקרה',
  Skipped: 'דולג',
  skipped: 'דולג',
  Skip: 'דילוג',
  'Not counted in overall progress': 'לא נספר בהתקדמות הכוללת',
  Open: 'פתיחה',
  'Collapse all': 'כיווץ הכול',
  'Expand all': 'הרחבת הכול',
  Soon: 'בקרוב',
  Connect: 'חיבור',
  // pragma: allowlist secret
  'Register where your app runs and add API credentials so your code can call Appwrite.':
    'רשמו היכן האפליקציה שלכם פועלת והוסיפו פרטי גישה ל-API כדי שהקוד שלכם יוכל לקרוא ל-Appwrite.', // pragma: allowlist secret
  'Add platform': 'הוספת פלטפורמה',
  Manage: 'ניהול',
  'Create a server API key': 'יצירת מפתח API לשרת',
  'Add a scoped secret for servers and CI; client apps use sessions instead.':
    'הוסיפו סוד עם היקף מוגדר לשרתים ול-CI; אפליקציות לקוח משתמשות בסשנים במקום.',
  'Add API key': 'הוספת מפתח API',
  'Manage keys': 'ניהול מפתחות',
  Auth: 'אימות',
  'Sign users in, organize teams, and control who can access each part of your product.':
    'אפשרו למשתמשים להתחבר, ארגנו צוותים ושלטו במי שיכול לגשת לכל חלק במוצר שלכם.',
  'Add your first user': 'הוספת המשתמש הראשון שלכם',
  'Register, import, or invite someone so Auth is in use.':
    'רשמו, ייבאו או הזמינו מישהו כדי להתחיל להשתמש ב-Auth.',
  'Add user': 'הוספת משתמש',
  'Manage users': 'ניהול משתמשים',
  'Group users and assign roles for access control.':
    'קבצו משתמשים והקצו תפקידים לבקרת גישה.',
  'Create team': 'יצירת צוות',
  'Manage teams': 'ניהול צוותים',
  Databases: 'מסדי נתונים',
  'Store and query structured data - add indexes and vector search when you need them.':
    'אחסנו נתונים מובנים והריצו עליהם שאילתות, והוסיפו אינדקסים וחיפוש וקטורי כשצריך.',
  'Create a database': 'יצירת מסד נתונים',
  'Spin up a database (tables or documents) for your app data.':
    'הקימו מסד נתונים (טבלאות או מסמכים) לנתוני האפליקציה שלכם.',
  'Create database': 'יצירת מסד נתונים',
  'Open databases': 'פתיחת מסדי נתונים',
  'Define tables and load data': 'הגדרת טבלאות וטעינת נתונים',
  'Add collections or tables, attributes, and indexes; then insert rows.':
    'הוסיפו אוספים או טבלאות, מאפיינים ואינדקסים; לאחר מכן הכניסו שורות.',
  'Set up schema': 'הגדרת סכימה',
  Storage: 'אחסון',
  'Upload files to buckets and serve or download them with secure, scoped access.':
    'העלו קבצים לבאקטים והגישו או הורידו אותם עם גישה מאובטחת ומוגדרת היקף.',
  'Create a bucket': 'יצירת באקט',
  'Add a bucket and set who can read or write files.':
    'הוסיפו באקט והגדירו מי יכול לקרוא או לכתוב קבצים.',
  'Create bucket': 'יצירת באקט',
  'Manage buckets': 'ניהול באקטים',
  'Upload a file': 'העלאת קובץ',
  'Put an object in a bucket; use signed URLs or previews as needed.':
    'הכניסו אובייקט לבאקט; השתמשו בכתובות URL חתומות או בתצוגות מקדימות לפי הצורך.',
  'Upload files': 'העלאת קבצים',
  'Open storage': 'פתיחת האחסון',
  Functions: 'פונקציות',
  'Run backend code on HTTP requests, schedules, or events from other services.':
    'הריצו קוד צד שרת בתגובה לבקשות HTTP, תזמונים או אירועים משירותים אחרים.',
  'Create a function': 'יצירת פונקציה',
  'Add serverless code and choose a runtime.':
    'הוסיפו קוד ללא שרת ובחרו סביבת ריצה.',
  'Create function': 'יצירת פונקציה',
  'Manage functions': 'ניהול פונקציות',
  'Ship a deployment': 'שחרור פריסה',
  'Deploy your code so executions can run.':
    'פרסו את הקוד שלכם כדי שההרצות יוכלו לפעול.',
  'Open deployments': 'פתיחת פריסות',
  'View function': 'צפייה בפונקציה',
  Messaging: 'הודעות',
  // pragma: allowlist secret
  'Send email, push, and SMS by routing messages through topics and providers.':
    'שלחו אימייל, פוש ו-SMS על ידי ניתוב הודעות דרך נושאים וספקים.',
  'Create a topic': 'יצירת נושא',
  'Add a channel for push, email, or SMS broadcasts.':
    'הוסיפו ערוץ לשידורי פוש, אימייל או SMS.',
  'Create topic': 'יצירת נושא',
  'Manage topics': 'ניהול נושאים',
  'Add a provider': 'הוספת ספק',
  // pragma: allowlist secret
  'Connect SMTP, FCM, APNS, or another provider to send messages.':
    'חברו SMTP, FCM, APNS או ספק אחר כדי לשלוח הודעות.',
  'Add provider': 'הוספת ספק',
  'Manage providers': 'ניהול ספקים',
  Sites: 'אתרים',
  'Connect a Git repo and ship your frontend with builds, deploys, and custom domains.':
    'חברו Git repo ושחררו את צד הלקוח שלכם עם בניות, פריסות ודומיינים מותאמים אישית.',
  'Create a site': 'יצירת אתר',
  'Connect a repository and configure your build.':
    'חברו repo והגדירו את הבנייה שלכם.',
  'Create site': 'יצירת אתר',
  'Manage sites': 'ניהול אתרים',
  'Run a production deploy': 'פריסה לסביבת ייצור',
  'Ship a build to production and tune environments.':
    'שלחו בנייה לייצור וכווננו סביבות.',
  'View site': 'צפייה באתר',
  // Onboarding: Init 5 products (Videos, Analytics, Monitors, Code review)
  'Upload video once and stream it everywhere, with adaptive renditions and captions.':
    'העלו סרטון פעם אחת והזרימו אותו לכל מקום, עם גרסאות קידוד מותאמות וכתוביות.',
  'Upload a video': 'העלאת סרטון',
  'Add a video file; Appwrite transcodes it into streaming renditions.':
    'הוסיפו קובץ וידאו, ו-Appwrite יקודד אותו לגרסאות סטרימינג.',
  'Upload video': 'העלאת סרטון',
  'Manage videos': 'ניהול סרטונים',
  'Attach captions in any language so every viewer can follow along.':
    'צרפו כתוביות בכל שפה כדי שכל צופה יוכל לעקוב.',
  'Open videos': 'פתיחת סרטונים',
  'Play it in your app': 'ניגון באפליקציה שלכם',
  'Point your player at the HLS or DASH manifest to start streaming.':
    'כוונו את הנגן שלכם ל-manifest של HLS או DASH כדי להתחיל בסטרימינג.',
  'Set up playback': 'הגדרת ניגון',
  'See who visits your sites and apps, where they come from, and what they do.':
    'ראו מי מבקר באתרים ובאפליקציות שלכם, מאיפה הם מגיעים ומה הם עושים.',
  'Add a property': 'הוספת נכס',
  'Track a website, mobile app, or AI agent as its own property.':
    'עקבו אחרי אתר, אפליקציית מובייל או סוכן AI כנכס נפרד.',
  'Add property': 'הוספת נכס',
  'Manage properties': 'ניהול נכסים',
  'Record your first visit': 'תיעוד הביקור הראשון',
  'Turn on analytics for a site, or send page views and events from your app.':
    'הפעילו אנליטיקה לאתר, או שלחו צפיות בדפים ואירועים מהאפליקציה שלכם.',
  'Start tracking': 'התחלת מעקב',
  'View traffic': 'צפייה בתנועה',
  'Watch your endpoints and usage, and get alerted the moment something needs you.':
    'עקבו אחרי ה-Endpoints והשימוש שלכם, וקבלו התראה ברגע שמשהו דורש את תשומת לבכם.',
  'Create a monitor': 'יצירת מוניטור',
  'Check an endpoint, a domain, or a usage limit on a schedule.':
    'בדקו Endpoint, דומיין או מגבלת שימוש לפי לוח זמנים.',
  'Manage monitors': 'ניהול מוניטורים',
  'Get an AI review on every pull request, with findings that learn from your team.':
    'קבלו סקירת AI לכל Pull request, עם ממצאים שלומדים מהצוות שלכם.',
  'Turn on code review': 'הפעלת סקירת קוד',
  'Add a repository, and its next pull request gets a review.':
    'הוסיפו repo, וה-Pull request הבא שלו יקבל סקירה.',
  'Manage repositories': 'ניהול Repos',
  Observe: 'ניטור',
  Build: 'בנייה',
  Deploy: 'פריסה',

  // Onboarding encouragement headlines
  'Great start - every big app begins with step one.':
    'התחלה מצוינת, כל אפליקציה גדולה מתחילה בצעד הראשון.',
  'You\u2019re on your way - small steps add up fast.':
    'אתם בדרך, צעדים קטנים מצטברים מהר.',
  'Solid beginning. Keep the momentum going.': 'התחלה יציבה. שמרו על המומנטום.',
  'Nice - you\u2019re already moving.': 'יפה, אתם כבר בתנועה.',
  'This is how shipping starts - one checkbox at a time.':
    'כך מתחילים לשחרר, תיבת סימון אחת בכל פעם.',
  'Love the energy - keep stacking those wins.':
    'אנרגיה נהדרת, המשיכו לצבור ניצחונות.',
  'You\u2019re gaining steam - keep going.': 'אתם צוברים תאוצה, המשיכו כך.',
  'Nice progress - the foundation is taking shape.':
    'התקדמות יפה, היסודות מתגבשים.',
  'Momentum looks good from here.': 'המומנטום נראה טוב מכאן.',
  'Keep at it - you\u2019re building something real.':
    'המשיכו כך, אתם בונים משהו אמיתי.',
  'You\u2019re past the awkward early bit - nice.':
    'עברתם את השלב הראשוני המביך, יפה.',
  'Every checkbox is a vote for shipping - keep it up.':
    'כל תיבת סימון היא צעד לקראת שחרור, המשיכו כך.',
  'More than halfway - you\u2019re in the zone.': 'יותר מחצי הדרך, אתם בזרימה.',
  'Strong progress - the finish line is in sight.':
    'התקדמות חזקה, קו הסיום נראה באופק.',
  'You\u2019re past the halfway mark. Don\u2019t stop now.':
    'עברתם את נקודת האמצע. אל תעצרו עכשיו.',
  'This is where projects start to feel real.':
    'כאן פרויקטים מתחילים להרגיש אמיתיים.',
  'Huge progress - a few more wins to go.':
    'התקדמות עצומה, עוד כמה ניצחונות ומסיימים.',
  'Halfway there - and looking sharp.': 'חצי הדרך מאחוריכם, ונראה מעולה.',
  'So close - you\u2019re almost there.': 'כל כך קרוב, אתם כמעט שם.',
  'Final stretch - finish strong.': 'הישורת האחרונה, סיימו בגדול.',
  'Almost done - one last push.': 'כמעט סיימתם, דחיפה אחרונה.',
  'You\u2019re inches from the finish line.': 'אתם במרחק נגיעה מקו הסיום.',
  'The hard part\u2019s behind you - wrap it up.':
    'החלק הקשה מאחוריכם, סגרו את הפינה.',
  'Last lap - you\u2019ve got this.': 'הקפה אחרונה, אתם מסוגלים.',
  'Nice work - you\u2019re all set to build.': 'עבודה יפה, אתם מוכנים לבנות.',
  'Everything\u2019s wired. Time to ship something great.':
    'הכול מחובר. הגיע הזמן לשחרר משהו נהדר.',
  'Checklist complete. You\u2019ve got this.':
    'רשימת המשימות הושלמה. אתם מסוגלים.',
  'That\u2019s the full tour. Go build.': 'זה הסיור המלא. לכו לבנות.',
  'You did it - your stack is ready when you are.':
    'עשיתם זאת, הסטאק שלכם מוכן כשאתם מוכנים.',
  'All green - now go make something people love.':
    'הכול ירוק, עכשיו לכו ליצור משהו שאנשים יאהבו.',
  'You\u2019re ready - and the community helps Appwrite grow.':
    'אתם מוכנים, והקהילה עוזרת ל-Appwrite לצמוח.',

  // Imagine
  'Build something real': 'בנו משהו אמיתי',
  'Turn your ideas into functional products with the most complete AI builder ever made.':
    'הפכו את הרעיונות שלכם למוצרים פועלים עם בונה ה-AI השלם ביותר שנוצר אי פעם.',
  'Describe what you want to build...': 'תארו מה תרצו לבנות...',
  'Send message': 'שליחת הודעה',
  'Financial dashboard': 'לוח בקרה פיננסי',
  'Fitness tracker': 'מעקב כושר',
  'SaaS landing page': 'דף נחיתה ל-SaaS',
  'Visit Imagine.dev': 'מעבר ל-Imagine.dev',
  'Sign in': 'התחברות',
  'Sign up': 'הירשמו',
  'Community projects': 'פרויקטים של הקהילה',
  'View all': 'הצגת הכול',
  'Recipe manager': 'מנהל מתכונים',
  'Organize and discover recipes with AI suggestions':
    'ארגנו וגלו מתכונים עם הצעות AI',
  'Task flow': 'זרימת משימות',
  'Kanban-style project management with automations':
    'ניהול פרויקטים בסגנון קנבן עם אוטומציות',
  'Budget buddy': 'חבר תקציב',
  'Personal finance tracker with spending insights':
    'מעקב פיננסי אישי עם תובנות הוצאות',
  'Study notes': 'סיכומי לימוד',
  'AI-powered note taking with flashcard generation':
    'רישום הערות מבוסס AI עם יצירת כרטיסיות',
  by: 'מאת',
  'Imagine Logo': 'הלוגו של Imagine',
  'You are signed in as': 'אתם מחוברים בתור',
  'Sign out': 'התנתקות',
  'You are not signed in.': 'אינכם מחוברים.',

  // Firewall
  Firewall: 'חומת אש',
  'Open Firewall': 'פתיחת Firewall',
  'Turn off sound': 'כיבוי שמע',
  'Turn on sound': 'הפעלת שמע',
  'Skip to console': 'דילוג לקונסול',
  'Project rules that run before traffic reaches your API, Functions, or Sites.':
    'כללי פרויקט שרצים לפני שהתעבורה מגיעה ל-API, לפונקציות או לאתרים שלכם.',
  'Deny, rate limit, redirect, or challenge requests before they hit your API, Functions, or Sites.':
    'חסמו, הגבילו קצב, הפנו או אתגרו בקשות לפני שהן מגיעות ל-API, לפונקציות או לאתרים שלכם.',
  'This one is harmless. Firewall stops the rest before they reach your API, Functions, or Sites.':
    'העכביש הזה לא מזיק. Firewall עוצר את כל השאר לפני שהם מגיעים ל-API, לפונקציות או לאתרים שלכם.',
  'Block this crawler': 'חסימת הסורק הזה',
  'Blocked by Firewall': 'נחסם על ידי Firewall',
  'Keep unwanted bots out of your app':
    'הרחיקו בוטים לא רצויים מהאפליקציה שלכם',
  'Deny crawlers and scrapers': 'חסימת סורקים וסקרייפרים',
  'Return a 403 to any request that matches your conditions.':
    'החזרת 403 לכל בקשה שתואמת לתנאים שהגדרתם.',
  'Rate limit noisy clients': 'הגבלת קצב ללקוחות שמציפים בבקשות',
  'Throttle each client IP and return a 429 once it goes over quota.':
    'האטה לפי כתובת IP של כל לקוח והחזרת 429 כשהוא חורג מהמכסה.',
  'Preview impact first': 'בדיקת ההשפעה מראש',
  'See how much recent traffic a rule would match before you enable it.':
    'ראו כמה מהתעבורה האחרונה תואמת לכלל לפני שאתם מפעילים אותו.',
  Rules: 'כללים',
  Analytics: 'אנליטיקה',
  Logs: 'לוגים',
  'Search rules...': 'חיפוש כללים...',
  'Search logs...': 'חיפוש בלוגים...',
  'Create rule': 'יצירת כלל',
  'Attack mode': 'מצב התקפה',
  'Turn on attack mode': 'הפעלת מצב התקפה',
  'Turn off attack mode': 'השבתת מצב התקפה',
  'Turn on': 'הפעלה',
  'Turn off': 'השבתה',
  'Attack mode is on': 'מצב התקפה פעיל',
  'Attack mode is off': 'מצב התקפה כבוי',
  'Failed to turn on attack mode': 'הפעלת מצב התקפה נכשלה',
  'Failed to turn off attack mode': 'השבתת מצב התקפה נכשלה',
  'Challenge every visitor until you turn it off.':
    'אתגרו כל מבקר עד שתשבתו את המצב.',
  'Visitors must pass a challenge before they can continue.':
    'מבקרים חייבים לעבור אתגר לפני שיוכלו להמשיך.',
  'Bypass rules with a lower priority number still apply.':
    'כללי עקיפה עם מספר עדיפות נמוך יותר עדיין חלים.',
  'New requests will no longer be challenged by attack mode.':
    'בקשות חדשות לא יאותגרו יותר על ידי מצב התקפה.',
  'Your other firewall rules stay in place.':
    'שאר כללי חומת האש נשארים במקומם.',
  'Attack mode is on. Every visitor is challenged.':
    'מצב התקפה פעיל. כל מבקר מאותגר.',
  'Apply as firewall rule': 'החלה ככלל חומת אש',
  "You don't have permission to create firewall rules.":
    'אין לכם הרשאה ליצור כללי חומת אש.',
  "You don't have permission to update firewall rules.":
    'אין לכם הרשאה לעדכן כללי חומת אש.',
  "You don't have permission to update firewall settings.":
    'אין לכם הרשאה לעדכן הגדרות חומת אש.',
  'No firewall rules': 'אין כללי חומת אש',
  'Configure rules': 'הגדרת כללים',
  'Rules that apply to this site appear here.':
    'הכללים שחלים על האתר הזה יופיעו כאן.',
  'Rules that apply to this function appear here.':
    'הכללים שחלים על הפונקציה הזו יופיעו כאן.',
  'No API firewall rules': 'אין כללי חומת אש ל-API',
  'No function firewall rules': 'אין כללי חומת אש לפונקציות',
  'No site firewall rules': 'אין כללי חומת אש לאתרים',
  'Create your first firewall rule to protect your project from malicious requests.':
    'צרו את כלל חומת האש הראשון שלכם כדי להגן על הפרויקט מפני בקשות זדוניות.',
  'Create a firewall rule for your project API to protect it from malicious requests.':
    'צרו כלל חומת אש ל-API של הפרויקט כדי להגן עליו מפני בקשות זדוניות.',
  'Create a firewall rule scoped to a function to control how it handles requests.':
    'צרו כלל חומת אש לפונקציה כדי לשלוט באופן הטיפול בבקשות אליה.',
  'Create a firewall rule scoped to a site to control how it handles requests.':
    'צרו כלל חומת אש לאתר כדי לשלוט באופן הטיפול בבקשות אליו.',
  'Firewall rule scope': 'היקף כלל חומת האש',
  'Firewall resource': 'משאב חומת אש',
  'Search resources...': 'חיפוש משאבים...',
  'Showing first results. Refine your search to find more.':
    'מוצגות התוצאות הראשונות. צמצמו את החיפוש כדי למצוא עוד.',
  API: 'API',
  'Firewall protection': 'הגנת חומת אש',
  'Firewall is evaluating rules against incoming traffic for this project.':
    'חומת האש מעריכה כללים מול תעבורה נכנסת לפרויקט זה.',
  'Enable Firewall to start evaluating rules against incoming traffic.':
    'הפעילו את חומת האש כדי להתחיל להעריך כללים מול תעבורה נכנסת.',
  'Firewall enabled': 'חומת האש הופעלה',
  'Firewall disabled': 'חומת האש הושבתה',
  'Failed to update firewall settings': 'עדכון הגדרות חומת האש נכשל',
  Status: 'סטטוס',
  Rule: 'כלל',
  Action: 'פעולה',
  Priority: 'עדיפות',
  Conditions: 'תנאים',
  'Applies to': 'חל על',
  'Project-wide': 'כלל-פרויקט',
  'All requests': 'כל הבקשות',
  'IP:': 'IP:',
  'Path:': 'נתיב:',
  'Country:': 'מדינה:',
  'Rate limit:': 'מגבלת קצב:',
  total: 'סה"כ',
  blocked: 'נחסמו',
  allowed: 'הותרו',
  denied: 'נדחו',
  Disable: 'השבתה',
  Enable: 'הפעלה',
  Copied: 'הועתק',
  'Failed to copy': 'ההעתקה נכשלה',
  'Rule ID copied': 'מזהה הכלל הועתק',
  'Rule name copied': 'שם הכלל הועתק',
  'Link copied': 'הקישור הועתק',
  'Copied as JSON': 'הועתק כ-JSON',
  Block: 'חסימה',
  Allow: 'התרה',
  Challenge: 'אתגר',
  Deny: 'דחייה',
  Bypass: 'עקיפה',
  'Rate limit': 'מגבלת קצב',
  Denied: 'נדחו',
  Bypassed: 'עקפו',
  Passed: 'עברו',
  'Rate limited': 'הוגבלו בקצב',
  Redirected: 'הופנו',
  'OTP abuse protection': 'הגנה מפני שימוש לרעה ב-OTP',
  'Regional compliance': 'תאימות אזורית',
  'Scraping prevention': 'מניעת scraping',
  'Block API from countries': 'חסימת API ממדינות',
  'Deny all project API traffic from selected countries.':
    'דחיית כל תנועת ה-API של הפרויקט ממדינות שנבחרו.',
  'Allow API only from countries': 'API רק ממדינות נבחרות',
  'Deny project API traffic outside selected countries.':
    'דחיית תנועת API של הפרויקט מחוץ למדינות שנבחרו.',
  'Rate limit project API': 'הגבלת קצב API של הפרויקט',
  'Cap total REST API requests per IP to slow bulk scraping.':
    'הגבלת סך בקשות REST API לפי IP כדי להאט scraping בכמות גדולה.',
  'Rate limit database API': 'הגבלת קצב API של מסדי נתונים',
  'Cap TablesDB list and read traffic per IP to protect against data scraping.':
    'הגבלת תנועת list/read ב-TablesDB לפי IP להגנה מפני scraping של נתונים.',
  'Block hosting provider traffic': 'חסימת תנועה מספקי hosting',
  'Deny API requests from hosting provider networks.':
    'דחיית בקשות API מרשתות ספקי hosting.',
  'Add-on required': 'נדרש תוסף',
  'Set a per-IP request quota for matching API traffic. Review the impact preview before tightening limits.':
    'הגדירו מכסת בקשות לפי IP לתנועת API תואמת. בדקו את תצוגת ההשפעה לפני הידוק מגבלות.',
  'Created from a scraping prevention preset. Review traffic in the impact preview before tightening limits.':
    'נוצר מתבנית מניעת scraping. בדקו תנועה בתצוגת ההשפעה לפני הידוק מגבלות.',
  'Creates one deny rule. Denies traffic when the country is not in your allow list. Unresolved geo is allowed.':
    'יוצר כלל deny אחד. חוסם תנועה כשהמדינה לא ברשימת ההיתר. geo לא מזוהה מותר.',
  'Creates one deny rule per country. Matching API requests receive a 403 response.':
    'יוצר כלל deny אחד לכל מדינה. בקשות API תואמות מקבלות 403.',
  'Block API': 'חסימת API',
  'Enable the Premium Geo DB addon for this project to use connection and ISP conditions in firewall rules.':
    'הפעילו את תוסף Premium Geo DB לפרויקט כדי להשתמש בתנאי connection ו-ISP בכללי Firewall.',
  'Created from a scraping prevention preset. Requires Premium Geo DB.':
    'נוצר מתבנית מניעת scraping. דורש Premium Geo DB.',
  'Block network traffic': 'חסימת תנועת רשת',
  'Last 24 hours of project API traffic that matches these conditions.':
    'תנועת API של הפרויקט ב-24 השעות האחרונות שתואמת לתנאים האלה.',
  'Last 24 hours. Combined estimate for every rule this preset will create.':
    '24 השעות האחרונות. הערכה משולבת לכל כלל שתבנית זו תיצור.',
  'Select options above to preview matched traffic.':
    'בחרו אפשרויות למעלה כדי להציג תצוגה מקדימה של תנועה תואמת.',
  'Preview is approximate when multiple rules will be created. Total impact may be higher.':
    'התצוגה המקדימה משוערת כשנוצרים מספר כללים. ההשפעה הכוללת עשויה להיות גבוהה יותר.',
  'This preset uses conditions that cannot be estimated from usage logs.':
    'תבנית זו משתמשת בתנאים שלא ניתן להעריך מלוגי שימוש.',
  'Too many conditions to estimate from usage logs for this preview.':
    'יותר מדי תנאים להערכה מלוגי שימוש בתצוגה מקדימה זו.',
  'Cap SMS OTP token requests per IP address.':
    'הגבלת בקשות טוקן OTP ב-SMS לפי כתובת IP.',
  'Cap email OTP token requests per IP address.':
    'הגבלת בקשות טוקן OTP באימייל לפי כתובת IP.',
  'Slow brute-force attempts on phone OTP verification.':
    'האטת ניסיונות brute-force באימות OTP בטלפון.',
  'Slow brute-force attempts on email OTP verification.':
    'האטת ניסיונות brute-force באימות OTP באימייל.',
  'Deny OTP traffic from selected countries.':
    'דחיית תנועת OTP ממדינות שנבחרו.',
  'Deny OTP traffic outside selected countries.':
    'דחיית תנועת OTP מחוץ למדינות שנבחרו.',
  'Rate limit phone OTP send': 'הגבלת קצב שליחת OTP בטלפון',
  'Rate limit email OTP send': 'הגבלת קצב שליחת OTP באימייל',
  'Rate limit phone OTP verification': 'הגבלת קצב אימות OTP בטלפון',
  'Rate limit email OTP verification': 'הגבלת קצב אימות OTP באימייל',
  'Block OTP from countries': 'חסימת OTP ממדינות',
  'Allow OTP only from countries': 'OTP רק ממדינות נבחרות',
  'Rate limit OTP': 'הגבלת קצב OTP',
  'Set a per-IP request quota for matching OTP traffic. Review traffic after creating the rule.':
    'הגדירו מכסת בקשות לפי IP לתנועת OTP תואמת. בדקו תנועה לאחר יצירת הכלל.',
  'Request limit and interval must be greater than zero.':
    'מגבלת הבקשות והמרווח חייבים להיות גדולים מאפס.',
  Interval: 'מרווח',
  'Maximum window is 24 hours.': 'חלון מקסימלי: 24 שעות.',
  'Interval must be between 1 second and 24 hours.':
    'המרווח חייב להיות בין שנייה אחת ל-24 שעות.',
  'Created from an OTP protection preset. Adjust limits using the impact preview on future edits.':
    'נוצר מתבנית הגנה על OTP. כוונו מגבלות בעזרת תצוגה מקדימה של ההשפעה בעריכות עתידיות.',
  'Rate limit OTP send': 'הגבלת קצב שליחת OTP',
  'Rate limit OTP verification': 'הגבלת קצב אימות OTP',
  'Cap phone and email OTP token requests per IP address.':
    'הגבלת בקשות טוקן OTP בטלפון ובאימייל לפי כתובת IP.',
  'Slow brute-force attempts on phone and email OTP verification.':
    'האטת ניסיונות brute-force באימות OTP בטלפון ובאימייל.',
  'OTP send (phone and email)': 'שליחת OTP (טלפון ואימייל)',
  'OTP verification (phone and email)': 'אימות OTP (טלפון ואימייל)',
  'Select at least one channel (phone or email).':
    'בחרו לפחות ערוץ אחד (טלפון או אימייל).',
  'Select at least one OTP step (send or verification).':
    'בחרו לפחות שלב OTP אחד (שליחה או אימות).',
  'Cap phone and email OTP send and verification per IP address.':
    'הגבלת שליחת OTP ואימות OTP בטלפון ובאימייל לפי כתובת IP.',
  Steps: 'שלבים',
  'OTP send': 'שליחת OTP',
  'OTP verification': 'אימות OTP',
  'Select at least one channel and step (phone, email, send, or verification).':
    'בחרו לפחות ערוץ ושלב אחד (טלפון, אימייל, שליחה או אימות).',
  'Select at least one OTP flow.': 'בחרו לפחות זרימת OTP אחת.',
  'Select at least one country.': 'בחרו לפחות מדינה אחת.',
  'Apply to': 'החלה על',
  'Phone OTP send': 'שליחת OTP בטלפון',
  'Email OTP send': 'שליחת OTP באימייל',
  'Phone OTP verification': 'אימות OTP בטלפון',
  'Email OTP verification': 'אימות OTP באימייל',
  'Add a country': 'הוספת מדינה',
  'Country OTP restriction': 'הגבלה גיאוגרפית של OTP',
  'Creates one deny rule per selected flow. Denies traffic when the country is not in your allow list. Unresolved geo is allowed.':
    'יוצר כלל deny אחד לכל זרימה שנבחרה. חוסם תנועה כשהמדינה לא ברשימת ההיתר. geo לא מזוהה מותר.',
  'Last 24 hours of API traffic that would be denied because it is not from an allowed country.':
    'תנועת API ב-24 השעות האחרונות שתיחסם כי היא לא ממדינה מותרת.',
  'Last 24 hours of API traffic from selected countries that would be denied.':
    'תנועת API ממדינות שנבחרו ב-24 השעות האחרונות שתיחסם.',
  'Requests that would be denied': 'בקשות שייחסמו',
  'Creates one deny rule per country and flow. Matching OTP requests receive a 403 response.':
    'יוצר כלל דחייה אחד לכל מדינה וזרימה. בקשות OTP תואמות יקבלו תגובת 403.',
  'Allow only selected countries': 'רק מדינות נבחרות',
  'firewall rules created': 'כללי חומת אש נוצרו',
  'Create rules': 'יצירת כללים',
  'Create firewall rule': 'יצירת כלל חומת אש',
  'Define a new rule to protect your project from malicious requests.':
    'הגדירו כלל חדש כדי להגן על הפרויקט שלכם מפני בקשות זדוניות.',
  'Define how Firewall should handle matching requests for this project.':
    'הגדירו כיצד חומת האש תטפל בבקשות תואמות בפרויקט זה.',
  'Rule name': 'שם הכלל',
  'e.g., Block suspicious IPs': 'לדוגמה: חסימת כתובות IP חשודות',
  'e.g., Deny suspicious IPs': 'לדוגמה: דחיית כתובות IP חשודות',
  Description: 'תיאור',
  'Optional description of what this rule does':
    'תיאור אופציונלי של מה שהכלל הזה עושה',
  'Reject matching requests before they reach your project.':
    'דחו בקשות תואמות לפני שהן מגיעות לפרויקט.',
  'Skip remaining firewall checks for matching requests.':
    'דלגו על בדיקות חומת האש הנותרות עבור בקשות תואמות.',
  'Throttle matching requests that exceed a request quota.':
    'הגבילו בקשות תואמות שחורגות ממכסת בקשות.',
  'Send matching requests to another location.':
    'שלחו בקשות תואמות למיקום אחר.',
  'Challenge matching requests before allowing them through.':
    'אתגרו בקשות תואמות לפני שתאפשרו להן לעבור.',
  'Lower numbers are evaluated first.': 'מספרים נמוכים יותר מוערכים קודם.',
  'A rule with priority 10 is stronger than one with priority 100.':
    'כלל עם עדיפות 10 חזק יותר מכלל עם עדיפות 100.',
  'Function ID': 'מזהה פונקציה',
  'Site ID': 'מזהה אתר',
  'Request limit': 'מגבלת בקשות',
  'Interval (seconds)': 'מרווח (שניות)',
  'Fixed window': 'חלון קבוע',
  'Sliding window': 'חלון נע',
  'Token bucket': 'דלי טוקנים',
  'Max bucket size': 'גודל דלי מרבי',
  'The largest burst allowed. Defaults to the request limit when left unset.':
    'הפרץ הגדול ביותר המותר. כברירת מחדל שווה למגבלת הבקשות כשלא הוגדר.',
  'Rate limit strategy illustration': 'איור אסטרטגיית מגבלת קצב',
  'first request': 'בקשה ראשונה',
  per: 'לכל',
  'each request takes one token': 'כל בקשה צורכת טוקן אחד',
  'Windows align to the clock. Rate limit resets for everyone when the next time interval starts.':
    'החלונות מיושרים לפי השעון. מגבלת הקצב מתאפסת לכולם כשמרווח הזמן הבא מתחיל.',
  "Windows align to the user. Helps prevent traffic spikes since the reset doesn't occur for all users at the same time.":
    'החלונות מיושרים לפי המשתמש. כך נמנעות קפיצות בתנועה, מכיוון שהאיפוס אינו מתרחש אצל כל המשתמשים בו-זמנית.',
  'Windows align to human behaviour. Allows accumulated short bursts, and refills for sustained pace.':
    'החלונות מיושרים לפי התנהגות אנושית. מאפשר פרצים קצרים שנצברו, ומתמלא מחדש לקצב מתמשך.',
  'Redirect location': 'יעד הפניה',
  'Wrong guesses allowed': 'ניחושים שגויים מותרים',
  '1 to 100 per visitor network.': '1 עד 100 לכל רשת של מבקר.',
  'Counted over (seconds)': 'חלון ספירה (שניות)',
  '60 (1 minute) to 86400 (24 hours).': '60 (דקה) עד 86400 (24 שעות).',
  '{count} guesses / {window}': '{count} ניחושים / {window}',
  '1 guess / {window}': 'ניחוש אחד / {window}',
  '{count} min': '{count} דק׳',
  '{count} h': '{count} שע׳',
  '{count} sec': '{count} שנ׳',
  'Challenge type': 'סוג אתגר',
  'Password challenges apply to sites and functions only.':
    'אתגרי סיסמה חלים על אתרים ופונקציות בלבד.',
  'Use 8 to 256 bytes. Some characters, like emoji or non-Latin letters, take more than one byte.':
    'השתמשו ב-8 עד 256 בתים. תווים מסוימים, כמו אימוג׳י או אותיות שאינן לטיניות, תופסים יותר מבית אחד.',
  'Visitors must enter this password before they can continue.':
    'מבקרים חייבים להזין את הסיסמה הזו לפני שיוכלו להמשיך.',
  'Match requests when all conditions are true.':
    'התאימו בקשות כאשר כל התנאים מתקיימים.',
  'Add condition': 'הוספת תנאי',
  'Remove condition': 'הסרת תנאי',
  'Select method': 'בחרו מתודה',
  'e.g. curl/8.0': 'למשל curl/8.0',
  'Key, e.g. token': 'מפתח, למשל token',
  'Key, e.g. x-custom-header': 'מפתח, למשל x-custom-header',
  'e.g. 203.0.113.10': 'למשל 203.0.113.10',
  'e.g. 203.0.113.10 or CIDR range 203.0.113.0/24':
    'למשל 203.0.113.10 או טווח CIDR 203.0.113.0/24',
  If: 'אם',
  Then: 'אז',
  And: 'וגם',
  'Choose which traffic this rule should evaluate.':
    'בחרו איזה תעבורה הכלל הזה אמור להעריך.',
  'All API requests for this project': 'כל בקשות ה-API של הפרויקט הזה',
  'Requests to a specific function': 'בקשות לפונקציה ספציפית',
  'Requests to a specific site': 'בקשות לאתר ספציפי',
  'Select function': 'בחרו פונקציה',
  'Select site': 'בחרו אתר',
  Equals: 'שווה ל-',
  'Not equal': 'שונה מ-',
  Contains: 'מכיל',
  equals: 'שווה ל-',
  'does not equal': 'שונה מ-',
  contains: 'מכיל',
  'Firewall rule created': 'כלל חומת האש נוצר',
  'Failed to create firewall rule': 'יצירת כלל חומת האש נכשלה',
  'Firewall rule updated': 'כלל חומת האש עודכן',
  'Failed to update firewall rule': 'עדכון כלל חומת האש נכשל',
  'Firewall rule deleted': 'כלל חומת האש נמחק',
  'Failed to delete firewall rule': 'מחיקת כלל חומת האש נכשלה',
  'Firewall rule disabled': 'כלל חומת האש הושבת',
  'Firewall rule enabled': 'כלל חומת האש הופעל',
  'Enable rule': 'הפעלת כלל',
  'Disable rule': 'השבתת כלל',
  'IP Address (optional)': 'כתובת IP (אופציונלי)',
  'Path (optional)': 'נתיב (אופציונלי)',
  'HTTP Method (optional)': 'מתודת HTTP (אופציונלי)',
  'Any method': 'כל מתודה',
  'Country (optional)': 'מדינה (אופציונלי)',
  'Rate limiting': 'הגבלת קצב',
  'Limit requests per time window': 'הגבלת בקשות לכל חלון זמן',
  Requests: 'בקשות',
  'Window (seconds)': 'חלון (שניות)',
  Enabled: 'מופעל',
  'Rule will be active immediately': 'הכלל יהיה פעיל באופן מיידי',
  'Update firewall rule': 'עדכון כלל חומת אש',
  'Modify the rule configuration and conditions.':
    'שנו את תצורת הכלל ואת התנאים.',
  'Update rule': 'עדכון כלל',
  'Delete firewall rule': 'מחיקת כלל חומת אש',
  'vs last period': 'לעומת התקופה הקודמת',
  'No analytics data': 'אין נתוני אנליטיקה',
  'Analytics data will appear here once your firewall rules start processing requests.':
    'נתוני אנליטיקה יופיעו כאן ברגע שכללי חומת האש שלכם יתחילו לעבד בקשות.',
  'Traffic overview': 'סקירת תעבורה',
  'Request volume and Firewall actions over the selected period.':
    'נפח בקשות ופעולות חומת אש בתקופה שנבחרה.',
  'Mock traffic behavior matching your Firewall rules. Live metrics will replace this soon.':
    'התנהגות תעבורה מדומה שתואמת את כללי חומת האש שלכם. מדדים חיים יחליפו זאת בקרוב.',
  'Estimated impact': 'השפעה משוערת',
  'Mock estimate of requests this rule would match over the last 24 hours.':
    'הערכה מדומה של בקשות שהכלל הזה היה מתאים ב-24 השעות האחרונות.',
  'Estimated requests this rule would match over the last 24 hours.':
    'הערכת בקשות שהכלל הזה היה מתאים להן ב-24 השעות האחרונות.',
  'Estimated requests this rule would match during the selected period.':
    'הערכת בקשות שהכלל הזה היה מתאים להן בתקופה שנבחרה.',
  'No traffic data for this period': 'אין נתוני תעבורה לתקופה זו',
  'Matched requests': 'בקשות תואמות',
  'Share of traffic': 'חלק מהתעבורה',
  'Total traffic': 'סך התעבורה',
  'Matched by rule': 'הותאם על ידי הכלל',
  'Add conditions to narrow which requests this rule matches.':
    'הוסיפו תנאים כדי לצמצם אילו בקשות הכלל מתאים.',
  'Matching estimate updates as you refine conditions.':
    'הערכת ההתאמה מתעדכנת כשאתם מחדדים תנאים.',
  'Total requests': 'סך הבקשות',
  Blocked: 'נחסמו',
  Allowed: 'הותרו',
  'Block rate': 'שיעור חסימה',
  'Deny rate': 'שיעור דחייה',
  'Request activity over time': 'פעילות בקשות לאורך זמן',
  'Real-time view of requests processed by firewall rules':
    'תצוגה בזמן אמת של בקשות שעובדו על ידי כללי חומת האש',
  'Traffic broken down by Firewall action': 'תעבורה מפורקת לפי פעולת חומת האש',
  Challenged: 'אותגרו',
  'Challenge solves': 'פתרונות Challenge',
  'Avg solve time': 'זמן פתרון ממוצע',
  solved: 'נפתרו',
  'Top blocked IPs': 'כתובות ה-IP החסומות המובילות',
  'Top denied IPs': 'כתובות ה-IP שנדחו המובילות',
  'IP addresses with the most blocked requests':
    'כתובות IP עם הכי הרבה בקשות חסומות',
  'IP addresses with the most denied requests':
    'כתובות IP עם הכי הרבה בקשות שנדחו',
  'No blocked IPs in this period': 'אין כתובות IP חסומות בתקופה זו',
  'No denied IPs in this period': 'אין כתובות IP שנדחו בתקופה זו',
  'Top blocked countries': 'המדינות החסומות המובילות',
  'Top denied countries': 'המדינות שנדחו המובילות',
  'Countries with the most blocked requests': 'מדינות עם הכי הרבה בקשות חסומות',
  'Countries with the most denied requests': 'מדינות עם הכי הרבה בקשות שנדחו',
  'No blocked countries in this period': 'אין מדינות חסומות בתקופה זו',
  'No denied countries in this period': 'אין מדינות שנדחו בתקופה זו',
  'Requests throttled by rate limit rules':
    'בקשות שהוגבלו על ידי כללי מגבלת קצב',
  'Requests sent to a redirect location': 'בקשות שנשלחו ליעד הפניה',
  'Bypass share': 'שיעור עקיפה',
  'Share of traffic allowed past remaining rules':
    'חלק מהתעבורה שעברה את שאר הכללים',
  'Request logs': 'לוגי בקשות',
  'Mock Firewall decisions for recent requests. Live logs will replace this soon.':
    'החלטות חומת אש מדומות לבקשות אחרונות. לוגים חיים יחליפו זאת בקרוב.',
  'All actions': 'כל הפעולות',
  'All rules': 'כל הכללים',
  Refresh: 'רענון',
  Export: 'ייצוא',
  'No logs found': 'לא נמצאו לוגים',
  'No firewall logs': 'אין לוגי חומת אש',
  'Try adjusting or clearing filters': 'נסו להתאים או לנקות מסננים',
  'Firewall logs will appear here once rules start processing requests':
    'לוגי חומת האש יופיעו כאן ברגע שהכללים יתחילו לעבד בקשות',
  'Unknown rule': 'כלל לא ידוע',
  Timestamp: 'חותמת זמן',
  'IP Address': 'כתובת IP',
  Path: 'נתיב',
  Method: 'מתודה',
  Country: 'מדינה',

  // Stores (Distribution)
  Distribution: 'הפצה',
  'No distribution apps yet': 'אין עדיין אפליקציות הפצה',
  'Create an app to build and submit to Google Play, the App Store, and the Microsoft Store.':
    'צרו אפליקציה כדי לבנות ולהגיש ל-Google Play, ל-App Store ול-Microsoft Store.',
  'Search apps...': 'חיפוש אפליקציות...',
  'Create app': 'יצירת אפליקציה',
  'Loading apps...': 'טוען אפליקציות...',
  App: 'אפליקציה',
  Platforms: 'פלטפורמות',
  Identifier: 'מזהה',
  Updated: 'עודכן',
  apps: 'אפליקציות',
  Building: 'בבנייה',
  Ready: 'מוכן',
  Failed: 'נכשל',
  Canceled: 'בוטל',
  Queued: 'בתור',
  Processing: 'בעיבוד',
  'In review': 'בבדיקה',
  Published: 'פורסם',
  Rejected: 'נדחה',
  'Distribution app created': 'אפליקציית ההפצה נוצרה',
  'Failed to create distribution app': 'יצירת אפליקציית ההפצה נכשלה',
  'Create distribution app': 'יצירת אפליקציית הפצה',
  'Pick a framework and platforms to start shipping builds to the app stores.':
    'בחרו פריימוורק ופלטפורמות כדי להתחיל לשלוח בניות לחנויות האפליקציות.',
  'My app': 'האפליקציה שלי',
  Framework: 'Framework',
  'Identifier (optional)': 'מזהה (אופציונלי)',
  'Creating...': 'יוצר...',
  Create: 'יצירה',
  'App not found': 'האפליקציה לא נמצאה',
  'This distribution app does not exist or has been removed.':
    'אפליקציית הפצה זו אינה קיימת או שהוסרה.',
  'Back to Distribution': 'חזרה להפצה',
  Configuration: 'תצורה',
  'Default track': 'מסלול ברירת מחדל',
  'Auto submit': 'הגשה אוטומטית',
  Builds: 'בניות',
  'Loading builds...': 'טוען בניות...',
  'No builds yet': 'אין עדיין בניות',
  'Trigger a build to create an artifact for the stores.':
    'הפעילו בנייה כדי ליצור קובץ עבור החנויות.',
  Platform: 'פלטפורמה',
  Version: 'גרסה',
  Duration: 'משך',
  Created: 'נוצר',
  Submissions: 'הגשות',
  'Loading submissions...': 'טוען הגשות...',
  'No submissions yet': 'אין עדיין הגשות',
  'Submit a ready build to a store to track its review status here.':
    'הגישו בנייה מוכנה לחנות כדי לעקוב כאן אחרי סטטוס הבדיקה שלה.',
  Provider: 'ספק',
  Track: 'מסלול',
  Release: 'שחרור',
  Submitted: 'הוגש',

  // Activity
  Activity: 'פעילות',
  Event: 'אירוע',
  Actor: 'מבצע',
  Type: 'סוג',
  Resource: 'משאב',
  'IP address': 'כתובת IP',
  Time: 'זמן',
  'Loading activities': 'טוען פעילויות',
  'Activity log not found or unavailable.':
    'יומן הפעילות לא נמצא או שאינו זמין.',
  Retention: 'שמירת נתונים',
  '1 hour': 'שעה אחת',
  '30 days': '30 ימים',
  'Activity retention': 'שמירת נתוני פעילות',
  'Upgrade for longer retention.': 'שדרגו לשמירת נתונים ממושכת יותר.',
  'Longer retention is available on Enterprise.':
    'שמירת נתונים ממושכת יותר זמינה בתוכנית Enterprise.',
  'Limited activity history': 'היסטוריית פעילות מוגבלת',
  'of activity history.': 'של היסטוריית פעילות.',
  'of activity history. Upgrade for longer retention.':
    'של היסטוריית פעילות. שדרגו לשמירת נתונים ממושכת יותר.',
  '1 day': 'יום אחד',
  Upgrade: 'שדרוג',
  'Open activity details': 'פתיחת פרטי פעילות',
  'View event': 'הצגת אירוע',
  Reason: 'סיבה',
  Deleted: 'נמחק',
  Executed: 'הורץ',
  Uploaded: 'הועלה',
  'Logged in': 'התחבר',
  'Logged out': 'התנתק',
  Viewed: 'נצפה',
  User: 'משתמש',
  Admin: 'מנהל',
  Guest: 'אורח',
  'Project key': 'מפתח פרויקט',
  'Account key': 'מפתח חשבון',
  'Org key': 'מפתח ארגון',
  System: 'מערכת',
  'Project API key': 'מפתח API של פרויקט',
  'Account API key': 'מפתח API של חשבון',
  'Partners API key': 'מפתח API של שותפים',
  document: 'מסמך',
  collection: 'אוסף',
  database: 'מסד נתונים',
  file: 'קובץ',
  bucket: 'באקט',
  function: 'פונקציה',
  user: 'משתמש',
  team: 'צוות',
  site: 'אתר',
  rule: 'כלל',
  project: 'פרויקט',
  activities: 'פעילויות',
  'No activities yet': 'אין עדיין פעילויות',
  'Failed to load activity': 'טעינת הפעילות נכשלה',
  "We couldn't retrieve activity logs. This might be a temporary issue. Please try again.":
    'לא הצלחנו לאחזר את לוג הפעילות. ייתכן שזו תקלה זמנית. נסו שוב.',
  'Activity will appear here as you use your project':
    'פעילות תופיע כאן ככל שתשתמשו בפרויקט',
  'Activity log': 'יומן פעילות',
  'Details for activity': 'פרטים עבור פעילות',
  'Copy link to this activity': 'העתקת קישור לפעילות זו',
  'Link to this activity copied': 'הקישור לפעילות זו הועתק',
  'Could not copy link': 'לא ניתן היה להעתיק את הקישור',
  Email: 'אימייל',
  'Actor ID': 'מזהה מבצע',
  'Actor email': 'אימייל מבצע',
  'Actor type': 'סוג מבצע',
  'Via MCP': 'דרך MCP',
  'Via CLI': 'דרך CLI',
  'No matching activities on this page': 'אין פעילויות תואמות בעמוד זה',
  'Resource type (API)': 'סוג משאב (API)',
  'Resource path': 'נתיב משאב',
  'Resource parent': 'משאב אב',
  'Request context': 'הקשר הבקשה',
  Hostname: 'Hostname',
  'User agent': 'סוכן משתמש',
  'Client & device': 'לקוח ומכשיר',
  Client: 'לקוח',
  Engine: 'מנוע',
  'Operating system': 'מערכת הפעלה',
  Device: 'מכשיר',
  Location: 'מיקום',
  Scope: 'הרשאת גישה',
  'Project ID': 'מזהה פרויקט',
  'Team ID': 'מזהה צוות',
  'Event ID': 'מזהה אירוע',
  'Raw payload': 'נתונים גולמיים',
  'Location unknown': 'מיקום לא ידוע',
  Unknown: 'לא ידוע',
  'Recent Activity': 'פעילות אחרונה',
  Overview: 'סקירה כללית',
  'Copy link': 'העתקת קישור',
  'Open in new tab': 'פתיחה בכרטיסייה חדשה',
  'Open in new window': 'פתיחה בחלון חדש',
  Total: 'סה"כ',
  'Mock data': 'נתוני דמה',
  'Volume by resource': 'נפח לפי משאב',
  'Hide volume chart': 'הסתרת תרשים הנפח',
  'Show volume chart': 'הצגת תרשים הנפח',
  Hide: 'הסתרה',
  Show: 'הצגה',
  'No data for this date range': 'אין נתונים לטווח תאריכים זה',
  'Drag on the chart to select a date range':
    'גררו על התרשים כדי לבחור טווח תאריכים',
  'Filter activities by': 'סינון פעילויות לפי',
  Database: 'מסד נתונים',
  Table: 'טבלה',
  Function: 'פונקציה',
  File: 'קובץ',
  Bucket: 'באקט',
  Document: 'מסמך',
  Collection: 'אוסף',
  Team: 'צוות',
  Site: 'אתר',
  Project: 'פרויקט',
  Identity: 'זהות',
  Topic: 'נושא',
  Token: 'טוקן',
  Labels: 'תוויות',
  'Mock phone': 'טלפון מדומה',
  'Email template': 'תבנית אימייל',
  'Analytics property': 'מאפיין אנליטיקה',
  'Affiliate link': 'קישור שותפים',
  'Affiliate reward': 'תגמול שותפים',
  'Backup archive': 'ארכיון גיבוי',
  'Backup policy': 'מדיניות גיבוי',
  'Dedicated backup': 'גיבוי ייעודי',
  'Dedicated restoration': 'שחזור ייעודי',
  'Git installation': 'התקנת Git',
  Membership: 'חברות',
  'Organization API key': 'מפתח API ארגוני',
  Restoration: 'שחזור',
  Threat: 'איום',
  Cache: 'מטמון',

  // Analytics
  'Linked to Appwrite Sites deployment': 'מקושר לפריסת Appwrite Sites', // pragma: allowlist secret
  'Human vs AI traffic (last 30 days)':
    'תנועה אנושית מול תנועת AI (30 הימים האחרונים)',
  Desktop: 'מחשב שולחני',
  Mobile: 'נייד',
  Tablet: 'טאבלט',
  'Search websites...': 'חיפוש אתרים...',
  'Add Website': 'הוספת אתר',
  'No data yet': 'אין נתונים עדיין',
  'Waiting for first visitor': 'ממתין למבקר הראשון',
  'No websites yet': 'אין אתרים עדיין',
  'Add your first website to start tracking analytics':
    'הוסיפו את האתר הראשון שלכם כדי להתחיל לעקוב אחר נתוני אנליטיקה',
  Website: 'אתר',
  Visitors: 'מבקרים',
  'Page Views': 'צפיות בדפים',
  'Avg. Duration': 'משך ממוצע',
  'Bounce Rate': 'שיעור נטישה',
  Traffic: 'תנועה',
  'Last Activity': 'פעילות אחרונה',
  websites: 'אתרים',
  Visit: 'מעבר לאתר',
  Remove: 'הסרה',
  Disabled: 'מושבת',
  'active visitors': 'מבקרים פעילים',
  'Traffic composition': 'הרכב התנועה',
  'Human visitors vs AI agents and crawlers':
    'מבקרים אנושיים מול סוכני AI וסורקים',
  Human: 'בני אדם',
  'AI agents': 'סוכני AI',
  visits: 'ביקורים',
  'AI discovery impact': 'השפעת גילוי באמצעות AI',
  'Human sign-ups attributed to AI agent discovery':
    'הרשמות אנושיות שמיוחסות לגילוי על ידי סוכני AI',
  'of human conversions came from users who discovered you via AI agents':
    'מההמרות האנושיות הגיעו ממשתמשים שגילו אתכם באמצעות סוכני AI',
  'Optimize docs and key pages for AI visibility to increase discovery-driven sign-ups':
    'בצעו אופטימיזציה של הדוקומנטציה ודפים מרכזיים לנראות AI כדי להגדיל הרשמות שמקורן בגילוי',
  'Top AI platforms crawling and accessing your site':
    'פלטפורמות AI מובילות שסורקות וניגשות לאתר שלכם',
  'Traffic sources': 'מקורות תנועה',
  Channels: 'ערוצים',
  Sources: 'מקורות',
  Campaigns: 'קמפיינים',
  'Organic Search': 'חיפוש אורגני',
  Social: 'רשתות חברתיות',
  Direct: 'ישיר',
  Referral: 'הפניה',
  Pages: 'דפים',
  'Top Pages': 'דפים מובילים',
  'Entry Pages': 'דפי כניסה',
  'Exit Pages': 'דפי יציאה',
  Locations: 'מיקומים',
  Map: 'מפה',
  Countries: 'מדינות',
  Regions: 'אזורים',
  Cities: 'ערים',
  unique: 'ייחודיים',
  Technology: 'טכנולוגיה',
  Browsers: 'דפדפנים',
  'Operating Systems': 'מערכות הפעלה',
  Devices: 'מכשירים',
  'Peak hours': 'שעות שיא',
  'Visitor types': 'סוגי מבקרים',
  'New visitors': 'מבקרים חדשים',
  'Returning visitors': 'מבקרים חוזרים',
  'Unique visitors': 'מבקרים ייחודיים',
  'Total visitors': 'סה"כ מבקרים',
  'Page views': 'צפיות בדפים',
  'Pages per visit': 'דפים לביקור',
  'Bounce rate': 'שיעור נטישה',
  'Visit duration': 'משך ביקור',
  visitors: 'מבקרים',
  Goals: 'יעדים',
  'Measure how often visitors complete specific actions. Goals allow you to track registrations, button clicks, form completions, external link clicks, file downloads, 404 error pages and more.':
    'מדדו באיזו תדירות מבקרים משלימים פעולות ספציפיות. יעדים מאפשרים לכם לעקוב אחר הרשמות, לחיצות על כפתורים, השלמות טפסים, לחיצות על קישורים חיצוניים, הורדות קבצים, דפי שגיאה 404 ועוד.',
  'Hide this report': 'הסתרת הדוח הזה',
  'Set up goals': 'הגדרת יעדים',
  Settings: 'הגדרות',
  'Settings content will be displayed here.': 'תוכן ההגדרות יוצג כאן.',
  'Show less': 'הצגת פחות',
  'Show more': 'הצגת עוד',
  more: 'נוספים',
  'Select date range': 'בחירת טווח תאריכים',
  'Start time': 'שעת התחלה',
  'End time': 'שעת סיום',
  'Quick select': 'בחירה מהירה',
  Days: 'ימים',
  'To date': 'עד היום',
  'Last hour': 'השעה האחרונה',
  'Last 6 hours': '6 השעות האחרונות',
  'Last 24 hours': '24 השעות האחרונות',
  Today: 'היום',
  'Last 7 days': '7 הימים האחרונים',
  'Last 30 days': '30 הימים האחרונים',
  'Week to date': 'מתחילת השבוע',
  'Month to date': 'מתחילת החודש',
  'Longer periods': 'תקופות ארוכות',
  'Last 90 days': '90 הימים האחרונים',
  'Last 12 months': '12 החודשים האחרונים',
  'All time': 'כל הזמן',
  Clear: 'ניקוי',
  Apply: 'החלה',
  Compare: 'השוואה',
  vs: 'לעומת',
  'No comparison': 'ללא השוואה',
  'Show only current period': 'הצגת התקופה הנוכחית בלבד',
  'Previous period': 'תקופה קודמת',
  'Same length period before': 'תקופה באותו אורך לפני כן',
  'Previous year': 'שנה קודמת',
  'Same dates, previous year': 'אותם תאריכים, שנה קודמת',
  'Same period last year': 'אותה תקופה בשנה שעברה',
  'Same dates, one year ago': 'אותם תאריכים, לפני שנה',

  // Analytics properties
  Property: 'נכס',
  properties: 'נכסים',
  'Property ID': 'מזהה נכס',
  'No properties yet': 'אין נכסים עדיין',
  'Create your first property to start tracking analytics for a website or app':
    'צרו את הנכס הראשון שלכם כדי להתחיל לעקוב אחר נתוני אנליטיקה של אתר או אפליקציה',
  'Search properties...': 'חיפוש נכסים...',
  'Create property': 'יצירת נכס',
  'Property created': 'הנכס נוצר',
  'Failed to create property': 'יצירת הנכס נכשלה',
  'Property not found': 'הנכס לא נמצא',
  'This analytics property no longer exists.': 'נכס האנליטיקה הזה כבר לא קיים.',
  'Track a website or application. Daily boundaries use your current timezone.':
    'עקבו אחר אתר או אפליקציה. גבולות היום נקבעים לפי אזור הזמן הנוכחי שלכם.',
  'Enter property name': 'הזינו שם נכס',
  'Optional for native apps.': 'אופציונלי עבור אפליקציות נייטיב.',
  'example.com': 'example.com',
  "You don't have permission to create analytics properties.":
    'אין לכם הרשאה ליצור נכסי אנליטיקה.',
  'Could not load analytics properties': 'לא ניתן לטעון את נכסי האנליטיקה',
  'Could not load analytics data': 'לא ניתן לטעון את נתוני האנליטיקה',
  'Something went wrong': 'משהו השתבש',
  'No domain': 'ללא דומיין',
  'Tracking is disabled': 'המעקב מושבת',
  Tracking: 'מעקב',
  'Public stats': 'סטטיסטיקות ציבוריות',
  Private: 'פרטי',
  'Allowed origins': 'מקורות מורשים',
  'Configuration for this property. These values are read-only in the Console.':
    'ההגדרות של הנכס הזה. הערכים האלה הם לקריאה בלבד בקונסולה.',
  Pageviews: 'צפיות בדפים',
  'Views per visit': 'צפיות לביקור',
  'Scroll depth': 'עומק גלילה',
  Engagement: 'מעורבות',
  Count: 'כמות',
  'Distinct events recorded in the selected range':
    'אירועים ייחודיים שנרשמו בטווח הנבחר',
  'No events recorded in this range': 'לא נרשמו אירועים בטווח הזה',
  'Data appears once the property receives its first event.':
    'הנתונים יופיעו לאחר שהנכס יקבל את האירוע הראשון שלו.',
  'Custom range': 'טווח מותאם אישית',

  // Analytics property settings
  'Property name': 'שם הנכס',
  "Update this property's display name.": 'עדכנו את שם התצוגה של הנכס הזה.',
  'Name updated': 'השם עודכן',
  'Property details': 'פרטי הנכס',
  'Control whether this property accepts events.':
    'קבעו אם הנכס הזה מקבל אירועים.',
  'Tracking enabled': 'המעקב הופעל',
  'Tracking disabled': 'המעקב הושבת',
  'Browser versions': 'גרסאות דפדפן',
  'OS versions': 'גרסאות מערכת הפעלה',
  Versions: 'גרסאות',
  'Browser version': 'גרסת דפדפן',
  'OS version': 'גרסת מערכת הפעלה',
  'Identified users, ranked by visitors': 'משתמשים מזוהים, לפי מספר המבקרים',
  'No identified users in this range': 'אין משתמשים מזוהים בטווח הזה',
  'Event properties': 'מאפייני אירועים',
  'Models and tools': 'מודלים וכלים',
  'Calls by model and by tool': 'קריאות לפי מודל ולפי כלי',
  'No calls in this range': 'אין קריאות בטווח הזה',
  'Installs and push': 'התקנות והתראות פוש',
  'Installs, updates and push notifications from the tracking SDK':
    'התקנות, עדכונים והתראות פוש מ-SDK המעקב',
  'No installs tracked yet': 'עדיין לא נמדדו התקנות',
  'Add the latest tracking SDK to your app to count installs, updates and push notifications.':
    'הוסיפו לאפליקציה את גרסת SDK המעקב העדכנית כדי לספור התקנות, עדכונים והתראות פוש.',
  'Add the tracking SDK': 'הוספת SDK המעקב',
  Installs: 'התקנות',
  Updates: 'עדכונים',
  'Push received': 'התראות פוש שהתקבלו',
  'Push opened': 'התראות פוש שנפתחו',
  'Push opened by message': 'התראות פוש שנפתחו לפי הודעה',
  'No opened pushes with a message ID in this range':
    'אין בטווח הזה התראות פוש שנפתחו עם מזהה הודעה',
  'Values of the props sent with your events':
    'ערכי ה-props שנשלחו עם האירועים',
  'No event props in this range': 'אין props של אירועים בטווח הזה',
  'Not available with this filter': 'לא זמין עם המסנן הזה',
  'User identification': 'זיהוי משתמשים',
  'Identify signed-in users': 'זיהוי משתמשים מחוברים',
  'User identification enabled': 'זיהוי המשתמשים הופעל',
  'User identification disabled': 'זיהוי המשתמשים הושבת',
  'Distinct identified users. Only events that carry a user ID are counted; anonymous visitors are left out.':
    'משתמשים מזוהים ייחודיים. נספרים רק אירועים שכוללים מזהה משתמש; מבקרים אנונימיים אינם נכללים.',
  "Record the signed-in user's ID on events sent from a client session, so you can count and break down traffic by user. Anonymous visitors aren't affected. IDs are your project's user IDs, never emails or names. Turn this on only if your privacy policy covers linking analytics to user accounts.":
    'תיעוד מזהה המשתמש המחובר באירועים שנשלחים מסשן לקוח, כדי לספור ולפלח תנועה לפי משתמש. מבקרים אנונימיים אינם מושפעים. המזהים הם מזהי המשתמשים של הפרויקט, לעולם לא כתובות אימייל או שמות. יש להפעיל זאת רק אם מדיניות הפרטיות מכסה קישור של נתוני אנליטיקס לחשבונות משתמשים.',
  'Tracking is enabled': 'המעקב פעיל',
  'Primary domain being tracked. May be empty for mobile and agent properties.':
    'הדומיין הראשי שנמצא במעקב. יכול להישאר ריק בנכסים של מובייל וסוכנים.',
  'Domain updated': 'הדומיין עודכן',
  'Type updated': 'הסוג עודכן',
  'Only changes which panels the dashboard shows.':
    'משנה רק אילו חלוניות מוצגות בלוח הבקרה.',
  'Origins allowed to send tracking events. Use * to allow all origins.':
    'מקורות שמורשים לשלוח אירועי מעקב. השתמשו ב-* כדי לאפשר את כל המקורות.',
  'https://example.com': 'https://example.com',
  'Allowed origins updated': 'המקורות המורשים עודכנו',
  'Delete property': 'מחיקת נכס',
  'Property deleted': 'הנכס נמחק',
  'Type the property name to confirm': 'הקלידו את שם הנכס כדי לאשר',
  'Permanently delete this property and every event and session collected for it. This action cannot be undone.':
    'מחיקה לצמיתות של הנכס הזה ושל כל אירוע וסשן שנאספו עבורו. לא ניתן לבטל את הפעולה הזו.',
  'This permanently deletes the property and every event and session collected for it. This action cannot be undone.':
    'פעולה זו מוחקת לצמיתות את הנכס ואת כל אירוע וסשן שנאספו עבורו. לא ניתן לבטל את הפעולה הזו.',

  // Analytics add-property wizard and integration snippets
  'Add analytics property': 'הוספת נכס אנליטיקה',
  'Add another property': 'הוספת נכס נוסף',
  'Create and continue': 'יצירה והמשך',
  'Pick where you are tracking from. You can change this later.':
    'בחרו מהיכן אתם עוקבים. אפשר לשנות את זה מאוחר יותר.',
  'Pick where you are tracking from.': 'בחרו מהיכן אתם עוקבים.',
  'Name and domain for the site or app.': 'שם ודומיין עבור האתר או האפליקציה.',
  'Install tracking': 'התקנת מעקב',
  'No events in the last 24 hours': 'אין אירועים ב-24 השעות האחרונות',
  'Tracking may not be installed yet, or it stopped sending. Add the snippet to your app and load a page.':
    'ייתכן שהמעקב עדיין לא הותקן, או שהוא הפסיק לשלוח. הוסיפו את הסניפט לאפליקציה וטענו דף.',
  'Tracking is live': 'המעקב פעיל',
  'Listening for events': 'מאזינים לאירועים',
  'Latest event': 'האירוע האחרון',
  "Events go through a small proxy on your own domain, so ad blockers don't drop them.":
    'האירועים עוברים דרך פרוקסי קטן בדומיין שלכם, כך שחוסמי פרסומות לא חוסמים אותם.',
  'Choose it when many visitors use ad blockers. It needs a server route and an API key.':
    'בחרו באפשרות הזו כשהרבה מבקרים משתמשים בחוסמי פרסומות. היא דורשת נתיב בשרת ומפתח API.',
  'Ad blockers': 'חוסמי פרסומות',
  'Ad blockers can stop requests to analytics services, so some visits are never counted. Serving tracking from a domain you own recovers most of them.':
    'חוסמי פרסומות עלולים לחסום בקשות לשירותי אנליטיקס, ולכן חלק מהביקורים לא נספרים. הגשת המעקב מדומיין בבעלותכם מחזירה את רובם.',
  'Custom domain': 'דומיין מותאם אישית',
  'Serve the Appwrite API on your own domain and use it as the endpoint in your tracking code. Visitor locations stay accurate with no extra setup.':
    'הגישו את ה-API של Appwrite על הדומיין שלכם והשתמשו בו כ-endpoint בקוד המעקב. מיקומי המבקרים נשארים מדויקים בלי הגדרות נוספות.',
  'Forward events through a small proxy on your site. Requests never leave your domain, so it holds up best against blocking.':
    'העבירו אירועים דרך פרוקסי קטן באתר שלכם. הבקשות לא יוצאות מהדומיין שלכם, ולכן זו ההגנה הטובה ביותר מפני חסימה.',
  'Set up proxy': 'הגדרת פרוקסי',
  'Identifiers and timestamps for this property.':
    'מזהים וחותמות זמן של הנכס הזה.',
  'Property ID:': 'מזהה נכס:',
  'Events are reaching Appwrite.': 'אירועים מגיעים ל-Appwrite.',
  'Install the code and load a page. Checks every few seconds.':
    'התקינו את הקוד וטענו דף. הבדיקה מתבצעת כל כמה שניות.',
  'Prompt copied': 'הנחיה הועתקה',
  'Could not copy to clipboard': 'לא ניתן היה להעתיק ללוח',
  'Add the snippet, then wait for the first event.':
    'הוסיפו את הסניפט, ואז המתינו לאירוע הראשון.',
  'Daily totals are bucketed in UTC. You can change every value later in settings.':
    'הסיכומים היומיים מחושבים לפי UTC. אפשר לשנות כל ערך מאוחר יותר בהגדרות.',
  'Add tracking to your app': 'הוספת מעקב לאפליקציה שלכם',
  'Add tracking to your site or app to start collecting events.':
    'הוסיפו מעקב לאתר או לאפליקציה שלכם כדי להתחיל לאסוף אירועים.',
  'Add this to your app, then load a page so the first event reaches Appwrite.':
    'הוסיפו את זה לאפליקציה שלכם, ואז טענו דף כדי שהאירוע הראשון יגיע ל-Appwrite.',
  'Verify the first event': 'אימות האירוע הראשון',
  'Waiting for the first event from your site…':
    'ממתין לאירוע הראשון מהאתר שלכם…',
  'Event received': 'התקבל אירוע',
  'Your site sends events to the analytics endpoint using this property ID.':
    'האתר שלכם שולח אירועים לנקודת הקצה של האנליטיקה באמצעות מזהה הנכס הזה.',
  'Keep this tab open and load a page on your site. Events usually appear within a few seconds.':
    'השאירו את הכרטיסייה הזו פתוחה וטענו דף באתר שלכם. אירועים מופיעים בדרך כלל תוך שניות ספורות.',
  'Loading property...': 'טוען נכס...',
  'Do Not Track is respected by default. Pass { respectDoNotTrack: false } to the constructor options to opt out. Automatic events are named pageview, outbound_link, file_download, scroll_depth and engagement_time.':
    'ברירת המחדל היא כיבוד Do Not Track. העבירו { respectDoNotTrack: false } לאפשרויות הבנאי כדי לבטל. האירועים האוטומטיים נקראים pageview, outbound_link, file_download, scroll_depth ו-engagement_time.',
  'Automatic events are named first_open, app_updated, screen_view, app_backgrounded and app_foregrounded.':
    'האירועים האוטומטיים נקראים first_open, app_updated, screen_view, app_backgrounded ו-app_foregrounded.',
  'Requires react-native-appwrite 3.3.0 or later. Automatic events are named first_open, app_updated, screen_view, app_backgrounded and app_foregrounded. app_updated needs a development build, not Expo Go.':
    'נדרשת גרסה 3.3.0 ומעלה של react-native-appwrite. האירועים האוטומטיים נקראים first_open, app_updated, screen_view, app_backgrounded ו-app_foregrounded. האירוע app_updated דורש development build, לא Expo Go.',
  'Requires the Apple SDK 21.3.0 or later. Automatic events are named first_open, app_updated, app_backgrounded and app_foregrounded.':
    'נדרשת גרסה 21.3.0 ומעלה של ה-SDK של Apple. האירועים האוטומטיים נקראים first_open, app_updated, app_backgrounded ו-app_foregrounded.',
  'Requires the Android SDK 31.3.0 or later. Automatic events are named first_open, app_updated, app_backgrounded and app_foregrounded.':
    'נדרשת גרסה 31.3.0 ומעלה של ה-SDK של Android. האירועים האוטומטיים נקראים first_open, app_updated, app_backgrounded ו-app_foregrounded.',
  'iOS and Android apps built with React Native or Expo.':
    'אפליקציות iOS ו-Android שנבנו עם React Native או Expo.',
  'Native iOS, macOS and tvOS apps in Swift.':
    'אפליקציות iOS, macOS ו-tvOS נייטיב ב-Swift.',
  'Native Android apps in Kotlin or Java.':
    'אפליקציות Android נייטיב ב-Kotlin או Java.',
  // Analytics dimension panels
  'Top pages': 'דפים מובילים',
  'Entry pages': 'דפי כניסה',
  'Exit pages': 'דפי יציאה',
  'Where visitors came from': 'מהיכן הגיעו המבקרים',
  'Most visited paths': 'הנתיבים הנצפים ביותר',
  Screens: 'מסכים',
  'Most viewed screens': 'המסכים הנצפים ביותר',
  'Where visitors are browsing from': 'מהיכן המבקרים גולשים',
  'Where your users are': 'איפה המשתמשים שלך נמצאים',
  'Users online now': 'משתמשים מחוברים עכשיו',
  'user online': 'משתמש מחובר',
  'users online': 'משתמשים מחוברים',
  'Unique users active in the last': 'משתמשים ייחודיים שהיו פעילים ב-',
  'Could not load live users': 'לא ניתן לטעון משתמשים בזמן אמת',
  'Active screens': 'מסכים פעילים',
  'No one is using the app right now.': 'אף אחד לא משתמש באפליקציה כרגע.',
  'Users by country': 'משתמשים לפי מדינה',
  'Visitors and app users, pages and screens, sources, locations, and bots, plus any custom events you track.':
    'מבקרים ומשתמשי אפליקציה, דפים ומסכים, מקורות, מיקומים ובוטים, וגם כל אירוע מותאם שאתם עוקבים אחריו.',
  'What visitors are browsing with': 'באיזה כלים המבקרים גולשים',
  'What your users are on': 'במה המשתמשים שלך משתמשים',
  'Active users': 'משתמשים פעילים',
  'Screen views': 'צפיות במסכים',
  'Signed-in users': 'משתמשים מחוברים',
  'Screens/session': 'מסכים לסשן',
  'Human visitors versus bots': 'מבקרים אנושיים מול בוטים',
  'AI agents and crawlers': 'סוכני AI וסורקים',
  Agents: 'סוכנים',
  'Named bots seen in this range, as classified by the API':
    'בוטים מזוהים שנצפו בטווח הזה, לפי הסיווג של ה-API',
  'No bot traffic in this range': 'אין תנועת בוטים בטווח הזה',
  'No data in this range': 'אין נתונים בטווח הזה',
  'Returning visitors were also seen in the preceding 180 days':
    'מבקרים חוזרים נצפו גם ב-180 הימים שקדמו',
  'unique visitors in total': 'מבקרים ייחודיים בסך הכל',
  'Event over time': 'אירוע לאורך זמן',
  'Daily series for a single event. Property totals are in the summary below.':
    'סדרה יומית עבור אירוע יחיד. סך הכל של הנכס מופיע בסיכום שלמטה.',
  'Totals across every event in the selected range':
    'סך הכל עבור כל האירועים בטווח הנבחר',
  Visits: 'ביקורים',
  'Engagement time': 'זמן מעורבות',
  'This endpoint is public, so no API key is needed for client-side tracking. Only the server-side override fields (userId, ip, userAgent) require an API key with the analytics.write scope.':
    'נקודת הקצה הזו ציבורית, ולכן לא נדרש מפתח API למעקב בצד הלקוח. רק שדות הדריסה בצד השרת (userId, ip, userAgent) דורשים מפתח API עם ההרשאה analytics.write.',
  Flutter: 'Flutter',
  REST: 'REST',
  'Browser apps and static sites.': 'אפליקציות דפדפן ואתרים סטטיים.',
  'iOS, Android, web and desktop from one codebase.':
    'iOS, Android, web ודסקטופ מבסיס קוד אחד.',
  'Any language, straight against the HTTP API.':
    'כל שפה, ישירות מול ה-API של HTTP.',
  'Websites and browser apps.': 'אתרים ואפליקציות דפדפן.',
  'iOS and Android apps.': 'אפליקציות iOS ו-Android.',
  'AI agents and backend services, over the API.':
    'סוכני AI ושירותי צד שרת, דרך ה-API.',
  'Decides which panels the dashboard shows. You can change it later in settings.':
    'קובע אילו חלוניות יוצגו בלוח הבקרה. אפשר לשנות זאת בהמשך בהגדרות.',
  'The site you are tracking. Page paths in reports link to it.':
    'האתר שבמעקב. נתיבי הדפים בדוחות מקשרים אליו.',
  'Initialize tracking': 'אתחול המעקב',
  'Turn on automatic tracking': 'הפעלת מעקב אוטומטי',
  'Send your own events': 'שליחת אירועים משלכם',
  'Add the package': 'הוספת החבילה',
  'Track route changes': 'מעקב אחר שינויי ניתוב',
  'Track screens': 'מעקב אחר מסכים',
  'Send an event': 'שליחת אירוע',
  'Send a custom event with properties': 'שליחת אירוע מותאם עם מאפיינים',

  // Realtime
  Realtime: 'Realtime',
  Connected: 'מחובר',
  Connecting: 'מתחבר',
  'Connection failed': 'החיבור נכשל',
  Disconnected: 'מנותק',
  Offline: 'לא מקוון',
  'WebSocket URL copied': 'כתובת ה-WebSocket הועתקה',
  'Connection status': 'מצב חיבור',
  'Copy WebSocket URL': 'העתקת כתובת WebSocket',
  'No messages yet': 'אין הודעות עדיין', // pragma: allowlist secret
  'Connect as guest or a project user, then subscribe to channels to inspect WebSocket traffic. You can also insert sample frames to preview payload structure.':
    'התחברו כאורח או כמשתמש פרויקט, ואז הירשמו לערוצים כדי לבחון תעבורת WebSocket. אפשר גם להוסיף פריימים לדוגמה כדי לראות את מבנה הנתונים.',
  'Waiting for subscriptions': 'ממתין להרשמות',
  'Add a channel subscription to start receiving and logging Realtime frames.':
    'הוסיפו הרשמה לערוץ כדי להתחיל לקבל ולתעד פריימים של זמן אמת.',
  'Listening for traffic': 'מאזין לתעבורה',
  'Incoming and outgoing WebSocket frames will appear here as they arrive.':
    'פריימים נכנסים ויוצאים של WebSocket יופיעו כאן עם הגעתם.',
  'Select guest or a project user to connect as.':
    'בחרו אורח או משתמש פרויקט להתחבר בתור.',
  'No session or JWT': 'ללא סשן או JWT',
  'Act as': 'פעולה בתור',
  'Guest connections do not send a session or JWT. Subscribe only to channels with public read permissions.':
    'חיבורי אורח אינם שולחים סשן או JWT. הירשמו רק לערוצים עם הרשאות קריאה ציבוריות.',
  'User connections create a JWT for the selected project user when you connect.':
    'חיבורי משתמש יוצרים JWT עבור משתמש הפרויקט שנבחר בעת ההתחברות.',
  'Loading users…': 'טוען משתמשים…',
  'Select guest or user': 'בחירת אורח או משתמש',
  'Search users or select guest...': 'חיפוש משתמשים או בחירת אורח…',
  'No users found': 'לא נמצאו משתמשים',
  'SDK code': 'קוד SDK',
  Disconnect: 'ניתוק',
  Subscriptions: 'הרשמות',
  Messages: 'הודעות', // pragma: allowlist secret
  'Disconnect all': 'ניתוק הכול',
  Resume: 'המשך',
  Pause: 'השהיה',
  'No messages match your filters.': 'אין הודעות שתואמות למסננים שלכם.', // pragma: allowlist secret
  'Info message': 'הודעת מידע',
  'Incoming message': 'הודעה נכנסת',
  'Outgoing message': 'הודעה יוצאת',
  Sample: 'דוגמה',
  'Sample frame for reference only. Nothing was sent over the network and no project data was changed.':
    'פריים לדוגמה לעיון בלבד. שום דבר לא נשלח ברשת ונתוני הפרויקט לא השתנו.',
  'Sample frames are added locally for reference. Nothing is sent over the network.':
    'פריימים לדוגמה נוספים מקומית לעיון בלבד. שום דבר לא נשלח ברשת.',
  'Table row update': 'עדכון שורת טבלה',
  'Incoming event after a row is updated': 'אירוע נכנס לאחר עדכון שורה',
  'User update': 'עדכון משתמש',
  'Incoming event after a user record changes':
    'אירוע נכנס לאחר שינוי ברשומת משתמש',
  'File created': 'קובץ נוצר',
  'Incoming event after a storage file is uploaded':
    'אירוע נכנס לאחר העלאת קובץ אחסון',
  'Connected frame': 'פריים חיבור',
  'Server handshake after the WebSocket opens':
    'לחיצת יד של השרת לאחר פתיחת ה-WebSocket',
  'Add subscription': 'הוספת הרשמה',
  'Subscribe to a channel. Add query filters to each subscription separately.':
    'הירשמו לערוץ. הוסיפו מסנני שאילתה לכל הרשמה בנפרד.',
  'Configure a channel now. Add queries per subscription, then connect.':
    'הגדירו ערוץ עכשיו. הוסיפו שאילתות לכל הרשמה, ואז התחברו.',
  Suggested: 'הצעות',
  'Add a subscription to configure channels and query filters.':
    'הוסיפו הרשמה כדי להגדיר ערוצים ומסנני שאילתה.',
  Live: 'Live',
  Query: 'שאילתה',
  'Add query': 'הוספת שאילתה',
  'Filter events for this subscription only.': 'סינון אירועים להרשמה זו בלבד.',
  'Remove subscription': 'הסרת הרשמה',
  'Remove query': 'הסרת שאילתה',
  'Remove filter': 'הסרת מסנן',
  'Clear search': 'ניקוי חיפוש',
  'Message direction': 'כיוון הודעה',
  All: 'הכול',
  In: 'נכנס',
  Out: 'יוצא',
  Filters: 'מסננים',
  'Message filters': 'מסנני הודעות',
  'Clear all': 'ניקוי הכול',
  'Hide ping/pong': 'הסתרת ping/pong',
  'Hide heartbeat frames from the log': 'הסתרת פריימים של פעימות לב מהיומן',
  'Frame types': 'סוגי פריימים',
  None: 'ללא',
  Search: 'חיפוש',
  'Incoming only': 'נכנסות בלבד',
  'Outgoing only': 'יוצאות בלבד',
  'frame types': 'סוגי פריימים',
  Value: 'ערך',
  True: 'True',
  False: 'False',
  'Select value': 'בחירת ערך',
  'Search...': 'חיפוש…',
  'No results': 'אין תוצאות',
  'Enter value': 'הזנת ערך',
  Attribute: 'מאפיין',
  'Value type': 'סוג ערך',
  'Search types...': 'חיפוש סוגים…',
  'No types found': 'לא נמצאו סוגים',
  Operator: 'אופרטור',
  'Search operators...': 'חיפוש אופרטורים…',
  'No operators found': 'לא נמצאו אופרטורים',
  String: 'מחרוזת',
  Integer: 'מספר שלם',
  Float: 'מספר עשרוני',
  Boolean: 'בוליאני',
  Datetime: 'תאריך ושעה',
  equal: 'שווה',
  'not equal': 'לא שווה',
  'less than': 'קטן מ-',
  'less than or equal': 'קטן או שווה',
  'greater than': 'גדול מ-',
  'greater than or equal': 'גדול או שווה',
  'is null': 'ריק (null)',
  'is not null': 'לא ריק (null)',
  'Copy JSON': 'העתקת JSON',
  Expand: 'הרחבה',
  Collapse: 'כיווץ',
  'Realtime connection code': 'קוד חיבור זמן אמת',
  'One subscribe call per configured subscription':
    'קריאת הרשמה אחת לכל הרשמה מוגדרת',
  for: 'עבור',
  'Query filters are included per subscription where configured.':
    'מסנני שאילתה כלולים בכל הרשמה שבה הוגדרו.',
  'Authenticated channels require an active session or JWT on the client.':
    'ערוצים מאומתים דורשים סשן פעיל או JWT בצד הלקוח.',
  'Add a subscription in the debugger to generate channel-specific subscribe calls. Add query filters on each subscription as needed.':
    'הוסיפו הרשמה בכלי הניפוי כדי ליצור קריאות הרשמה ייעודיות לערוץ. הוסיפו מסנני שאילתה לכל הרשמה לפי הצורך.',
  Close: 'סגירה',
  'Reconnecting…': 'מתחבר מחדש…',
  attempt: 'ניסיון',
  of: 'מתוך',
  'Connection lost. Reconnecting in': 'החיבור אבד. מתחבר מחדש בעוד',
  'Loading channels...': 'טוען ערוצים...',
  Channel: 'ערוץ',
  Subscribers: 'מנויים',
  'No channels found': 'לא נמצאו ערוצים',
  'Active realtime channels will appear here when they are created':
    'ערוצי זמן אמת פעילים יופיעו כאן כשייווצרו',
  channels: 'ערוצים',
  'Loading messages...': 'טוען הודעות...', // pragma: allowlist secret
  'Message ID': 'מזהה הודעה',
  Events: 'אירועים',
  'Payload Size': 'גודל נתונים',
  'No messages found': 'לא נמצאו הודעות', // pragma: allowlist secret
  // pragma: allowlist secret
  'Realtime messages will appear here when they are received':
    'הודעות זמן אמת יופיעו כאן כשיתקבלו',
  messages: 'הודעות', // pragma: allowlist secret
  Connections: 'חיבורים',
  'Concurrent Connections': 'חיבורים בו-זמניים',
  'Messages Throughput': 'קצב הודעות', // pragma: allowlist secret
  'Active Channels': 'ערוצים פעילים',
  connections: 'חיבורים',
  'messages/min': 'הודעות/דקה', // pragma: allowlist secret
  'No data available': 'אין נתונים זמינים',
  'Select a date range to view connection data':
    'בחרו טווח תאריכים להצגת נתוני חיבורים',
  // pragma: allowlist secret
  'Select a date range to view messages data':
    'בחרו טווח תאריכים להצגת נתוני הודעות',
  'Select a date range to view channels data':
    'בחרו טווח תאריכים להצגת נתוני ערוצים',
  'View channels': 'הצגת ערוצים',
  'View messages': 'הצגת הודעות', // pragma: allowlist secret
  'Real-time connection count over time. Shows the number of active WebSocket connections at any given moment.':
    'ספירת חיבורים בזמן אמת לאורך זמן. מציג את מספר חיבורי ה-WebSocket הפעילים בכל רגע נתון.',
  // pragma: allowlist secret
  'Messages per minute over time. Tracks the rate at which realtime messages are being sent through the system.':
    'הודעות לדקה לאורך זמן. עוקב אחר הקצב שבו הודעות זמן אמת נשלחות דרך המערכת.',
  'Number of active channels over time. Displays how many different realtime channels are currently being listened to.':
    'מספר ערוצים פעילים לאורך זמן. מציג לכמה ערוצי זמן אמת שונים מאזינים כרגע.',

  // Apps
  Apps: 'אפליקציות',
  'Add app': 'הוספת אפליקציה',
  "You don't have permission to add apps.": 'אין לכם הרשאה להוסיף אפליקציות.',
  'No apps connected': 'אין אפליקציות מחוברות',
  // pragma: allowlist secret
  'Connect your first app to start building with Appwrite. Add web apps, mobile apps, or server SDKs to get started.':
    'חברו את האפליקציה הראשונה שלכם כדי להתחיל לבנות עם Appwrite. הוסיפו אפליקציות ווב, אפליקציות מובייל או SDK של שרת כדי להתחיל.', // pragma: allowlist secret
  'Connect with your stack': 'התחברו עם הסטאק שלכם',
  'No apps match your search': 'אין אפליקציות שתואמות לחיפוש שלכם',
  'App deleted': 'האפליקציה נמחקה',
  'Failed to delete app': 'מחיקת האפליקציה נכשלה',
  'Copy identifier': 'העתקת מזהה',
  'Delete app': 'מחיקת אפליקציה',
  'this app': 'האפליקציה הזו',
  'App updated successfully': 'האפליקציה עודכנה בהצלחה',
  'Failed to update app': 'עדכון האפליקציה נכשל',
  'App deleted successfully': 'האפליקציה נמחקה בהצלחה',
  'Update app': 'עדכון אפליקציה',
  'App name': 'שם האפליקציה',
  'The domain your app makes requests from. Use':
    'הדומיין שממנו האפליקציה שולחת בקשות. השתמשו ב',
  'for development (no port or protocol). Add a separate platform for each origin (e.g. localhost and production).':
    'לפיתוח (ללא פורט או פרוטוקול). הוסיפו פלטפורמה נפרדת לכל מקור (למשל localhost וסביבת ייצור).',
  'Troubleshoot CORS errors': 'פתרון שגיאות CORS',
  "Any website can send requests to this project. Before going live, replace * with your app's domain, like app.example.com.":
    'כל אתר יכול לשלוח בקשות לפרויקט הזה. לפני העלייה לאוויר, החליפו את * בדומיין של האפליקציה שלכם, למשל app.example.com.',
  'Bundle ID': 'מזהה Bundle',
  'Application ID': 'מזהה אפליקציה',
  'Package identifier': 'מזהה חבילה',
  'Package name': 'שם חבילה',
  'Remove this app from the project. This action cannot be undone.':
    'הסרת האפליקציה הזו מהפרויקט. פעולה זו אינה ניתנת לביטול.',
  'Enter an app name': 'הזינו שם אפליקציה',
  'Enter a valid hostname (e.g. localhost or app.example.com)':
    'הזינו שם מארח תקין (למשל localhost או app.example.com)',
  'Enter a valid bundle ID (e.g. com.example.app)':
    'הזינו מזהה Bundle תקין (למשל com.example.app)',
  'Enter a valid package name (e.g. com.example.app)':
    'הזינו שם חבילה תקין (למשל com.example.app)',
  'Failed to register app': 'רישום האפליקציה נכשל',
  'Choose target': 'בחירת יעד',
  'Where this Flutter app runs.': 'היכן אפליקציית ה-Flutter הזו רצה.',
  'Which Apple platform you are building for.':
    'לאיזו פלטפורמת Apple אתם בונים.',
  'Android or iOS for this React Native app.':
    'Android או iOS עבור אפליקציית ה-React Native הזו.',
  'Connect your app': 'חיבור האפליקציה שלכם',
  Continue: 'המשך',
  'Register and continue': 'רישום והמשך',
  'Add another app': 'הוספת אפליקציה נוספת',
  'Choose your platform': 'בחרו את הפלטפורמה שלכם',
  'Web, mobile, or desktop - pick what matches your project.':
    'ווב, מובייל או דסקטופ, בחרו מה שמתאים לפרויקט שלכם.',
  'Choose a web framework': 'בחירת פריימוורק ווב',
  'We match starters and AI prompts to the framework you pick.':
    'אנחנו מתאימים פרויקטי התחלה והנחיות AI לפריימוורק שתבחרו.',
  'App details': 'פרטי האפליקציה',
  'These values are sent to Appwrite when you register this app.':
    'הערכים האלה נשלחים ל-Appwrite כשאתם רושמים את האפליקציה הזו.', // pragma: allowlist secret
  // pragma: allowlist secret
  'Origin your app will call Appwrite from (no protocol or port). Use localhost for local development.':
    'המקור שממנו האפליקציה שלכם תקרא ל-Appwrite (ללא פרוטוקול או פורט). השתמשו ב-localhost לפיתוח מקומי.', // pragma: allowlist secret
  'App registered': 'האפליקציה נרשמה',
  'Your project is ready to accept traffic from this app.':
    'הפרויקט שלכם מוכן לקבל תעבורה מהאפליקציה הזו.',
  'Set up with AI': 'הגדרה עם AI',
  Recommended: 'מומלץ',
  'Hand off a ready-made prompt with your endpoint and project ID to your favourite AI tool, or copy it anywhere.':
    'העבירו הנחיה מוכנה מראש עם נקודת הקצה ומזהה הפרויקט שלכם לכלי ה-AI המועדף עליכם, או העתיקו אותה לכל מקום.',
  'Copy prompt': 'העתקת הנחיה',
  'Open in tool': 'פתיחה בכלי',
  Prompt: 'הנחיה',
  'Manual setup': 'הגדרה ידנית',
  'Clone the starter, drop in your credentials, then run the app and send a ping to confirm the link.':
    'שכפלו את פרויקט ההתחלה, הזינו את פרטי הגישה שלכם, ואז הריצו את האפליקציה ושלחו ping לאישור החיבור.',
  'Clone starter': 'שכפול פרויקט התחלה',
  'Install and run': 'התקנה והרצה',
  'Demo URL': 'כתובת הדגמה',
  'Send a ping': 'שליחת ping',
  'Ping received - your SDK reached Appwrite.':
    'ping התקבל, ה-SDK שלכם הגיע ל-Appwrite.', // pragma: allowlist secret
  'Waiting for client.ping() from your app...':
    'ממתין ל-client.ping()‎ מהאפליקציה שלכם...',
  'Why register an app?': 'למה לרשום אפליקציה?',
  // pragma: allowlist secret
  'Apps tell Appwrite which origins or bundle IDs are allowed to call your project API. Choose the kind of client you are building - you can register more apps later.':
    'אפליקציות מגדירות ל-Appwrite אילו מקורות או מזהי Bundle מורשים לקרוא ל-API של הפרויקט שלכם. בחרו את סוג הלקוח שאתם בונים, תוכלו לרשום אפליקציות נוספות מאוחר יותר.', // pragma: allowlist secret
  Web: 'ווב',
  'allowed hostnames (origins)': 'שמות מארח מורשים (מקורות)',
  'Mobile & desktop': 'מובייל ודסקטופ',
  'bundle ID or package name': 'מזהה Bundle או שם חבילה',
  Connection: 'חיבור',
  // pragma: allowlist secret
  'Your app talks to Appwrite from the hostname or bundle you register, using the project API endpoint.':
    'האפליקציה שלכם מתקשרת עם Appwrite מהשם מארח או ה-Bundle שרשמתם, דרך נקודת הקצה של ה-API של הפרויקט.', // pragma: allowlist secret
  'Waiting for your app to ping Appwrite…':
    'ממתין שהאפליקציה שלכם תשלח ping ל-Appwrite…', // pragma: allowlist secret
  'Connected - your SDK reached this project.':
    'מחובר, ה-SDK שלכם הגיע לפרויקט הזה.',
  // pragma: allowlist secret
  'Keep this tab open while your app is running so Appwrite can confirm the connection.':
    'השאירו את הלשונית הזו פתוחה בזמן שהאפליקציה שלכם רצה כדי ש-Appwrite יוכל לאשר את החיבור.', // pragma: allowlist secret
  'More information': 'מידע נוסף',
  Change: 'שינוי',
  'Choose platform': 'בחירת פלטפורמה',
  'Pick the client stack you are building.': 'בחרו את סטאק הלקוח שאתם בונים.',
  'Hostname or bundle ID and display name.':
    'שם מארח או מזהה Bundle ושם תצוגה.',
  'Connect locally': 'חיבור מקומי',
  'Run a starter or use AI, then verify with a ping.':
    'הריצו פרויקט התחלה או השתמשו ב-AI, ואז אמתו עם ping.',

  // Shared project components
  'Loading API keys...': 'טוען מפתחות API...',
  'No API keys found': 'לא נמצאו מפתחות API',
  'Create your first API key to authenticate your applications':
    'צרו את מפתח ה-API הראשון שלכם כדי לאמת את האפליקציות שלכם',
  Expired: 'פג תוקף',
  'Expires soon': 'התוקף יפוג בקרוב',
  'No scopes': 'ללא היקפי גישה',
  scopes: 'הרשאות גישה',
  scope: 'הרשאת גישה',
  'View key': 'הצגת מפתח',
  Expires: 'יפוג בתאריך',
  'No expiration': 'ללא תפוגה',
  'API Key': 'מפתח API',
  'Copy the full API key below. Keep it secure and never share it publicly.':
    'העתיקו את מפתח ה-API המלא למטה. שמרו עליו מאובטח ולעולם אל תשתפו אותו בפומבי.',
  'More info': 'מידע נוסף',
  Triggers: 'טריגרים',
  'Limit which pushes trigger deployments. Use globs; prefix with':
    'הגבילו אילו פעולות push מפעילות פריסות. השתמשו בתבניות glob; הוסיפו את התחילית',
  'to exclude.': 'כדי להחריג.',
  'Learn more': 'למדו עוד',
  'Connect a repository in': 'חברו repo ב',
  'Git settings': 'הגדרות Git',
  Preview: 'תצוגה מקדימה',
  'Current behavior': 'התנהגות נוכחית',
  Production: 'פרודקשן',
  'Empty = all branches. ! excludes.': 'ריק = כל הענפים. ! מחריג.',
  'Branch filters': 'מסנני ענפים',
  'Empty = all file changes. ! excludes.': 'ריק = כל שינויי הקבצים. ! מחריג.',
  'Path filters': 'מסנני נתיבים',
  Prefix: 'תחילית',
  Exclude: 'החרגה',
  Folder: 'תיקייה',
  Monorepo: 'מונו-ריפו',
  'Exclude files': 'החרגת קבצים',
  'This feature is coming soon': 'התכונה הזו תגיע בקרוב',
  'This section is under construction': 'האזור הזה בבנייה',
  'Connect to your project': 'התחברות לפרויקט שלכם',
  'SDK / Platform': 'SDK / פלטפורמה',
  Server: 'שרת',
  Using: 'באמצעות',
  'Package manager': 'מנהל חבילות',
  'Server and backend code need an API key with the right scopes. Create and manage keys in your project.':
    'קוד שרת ו-backend זקוק למפתח API עם ההרשאות המתאימות. צרו ונהלו מפתחות בפרויקט שלכם.',
  'View API keys': 'הצגת מפתחות API',
  'Server setup guide': 'מדריך הקמת שרת',
  'Read the docs': 'קריאת הדוקומנטציה',
  'Use the Appwrite CLI to manage your project from the terminal. Install the CLI, log in, then point it at this project.':
    'השתמשו ב-CLI של Appwrite כדי לנהל את הפרויקט מהטרמינל. התקינו את ה-CLI, התחברו, ואז כוונו אותו לפרויקט הזה.', // pragma: allowlist secret
  'Manage this project from the terminal. Use an interactive browser login on your machine, or an API key in CI/CD.':
    'נהלו את הפרויקט הזה מהטרמינל. השתמשו בהתחברות אינטראקטיבית בדפדפן במחשב שלכם, או במפתח API ב-CI/CD.',
  Interactive: 'אינטראקטיבי',
  'CI/CD': 'CI/CD',
  'Install the CLI': 'התקנת ה-CLI',
  'Install script': 'סקריפט התקנה',
  'Full installation guide': 'מדריך התקנה מלא',
  'Log in': 'התחברות',
  '2. Log in': '2. התחברות',
  Terminal: 'טרמינל',
  'Your email (blurred)': 'האימייל שלכם (מטושטש)',
  'Connect to this project': 'התחברות לפרויקט הזה',
  '3. Connect to this project': '3. התחברות לפרויקט הזה',
  'For non-interactive use (CI/CD), add':
    'לשימוש לא אינטראקטיבי (CI/CD), הוסיפו',
  'Create API keys in your project settings.':
    'צרו מפתחות API בהגדרות הפרויקט שלכם.',
  'Opens your browser to authorize the CLI with OAuth (device flow). No password in the terminal.':
    'פותח את הדפדפן כדי לאשר את ה-CLI עם OAuth (device flow). בלי סיסמה בטרמינל.',
  'Opens your browser for OAuth. No password in the terminal.':
    'פותח את הדפדפן ל-OAuth. בלי סיסמה בטרמינל.',
  'About device authorization': 'על אישור מכשיר',
  'Device auth': 'אישור מכשיר',
  'Interactive setup. Pick or create a project and write appwrite.config.json.':
    'הגדרה אינטראקטיבית. בחרו או צרו פרויקט וכתבו את appwrite.config.json.',
  'Interactive init. Writes appwrite.config.json.':
    'אתחול אינטראקטיבי. כותב את appwrite.config.json.',
  'Authenticate with an API key': 'אימות עם מפתח API',
  '2. Authenticate with an API key': '2. אימות עם מפתח API',
  'Non-interactive mode for CI/CD. Sets endpoint, project, and key for headless commands.':
    'מצב לא אינטראקטיבי ל-CI/CD. מגדיר endpoint, פרויקט ומפתח לפקודות ללא ממשק.',
  'Headless CI/CD auth: endpoint, project, and key.':
    'אימות CI/CD ללא ממשק: endpoint, פרויקט ומפתח.',
  'Non-interactive docs': 'דוקומנטציה לא אינטראקטיבית',
  'CI docs': 'דוקס CI',
  'Install guide': 'מדריך התקנה',
  'Try it': 'נסו',
  'Common interactive commands after login and init:':
    'פקודות אינטראקטיביות נפוצות אחרי התחברות ו-init:',
  'Common headless commands after configuring the client:':
    'פקודות headless נפוצות אחרי הגדרת ה-client:',
  'After login and init:': 'אחרי התחברות ו-init:',
  'After configuring the client:': 'אחרי הגדרת ה-client:',
  'Try in Appwrite Terminal': 'נסו ב-Appwrite Terminal',
  'Open Appwrite Terminal': 'פתיחת Appwrite Terminal',
  'Run CLI commands in your browser against this project. Your Console session is already connected.':
    'הריצו פקודות CLI בדפדפן מול הפרויקט הזה. סשן ה-Console שלכם כבר מחובר.',
  "You don't have permission to open the project terminal.":
    'אין לכם הרשאה לפתוח את טרמינל הפרויקט.',
  'For local workflows like pull, push, init, and run, use your machine terminal after install.':
    'לזרימות מקומיות כמו pull, push, init ו-run, השתמשו בטרמינל במחשב אחרי ההתקנה.',
  'Example commands': 'פקודות לדוגמה',
  'Pull resources': 'משיכת משאבים',
  'Push resources': 'דחיפת משאבים',
  'Init a function': 'אתחול פונקציה',
  'Run a function locally': 'הרצת פונקציה מקומית',
  'List users': 'הצגת משתמשים',
  'Create a team': 'יצירת צוות',
  'Create a function deployment': 'יצירת פריסת פונקציה',
  'CLI commands': 'פקודות CLI',
  'Give your AI agent accurate Appwrite SDK context: method signatures, patterns, and best practices for your language. Run the setup once; you choose project or global scope in the prompts. Works with Cursor, Claude Code, and other compatible tools.':
    'תנו לסוכן ה-AI שלכם הקשר מדויק ל-Appwrite SDK: חתימות מתודות, תבניות ושיטות עבודה מומלצות לשפה שלכם. הריצו את ההתקנה פעם אחת; תבחרו היקף פרויקט או גלובלי בפרומפטים. עובד עם Cursor, Claude Code וכלים תואמים נוספים.', // pragma: allowlist secret
  'Skills are available for': 'מיומנויות (Skills) זמינות עבור',
  'pick what you use during setup.': 'בחרו במה אתם משתמשים במהלך ההתקנה.',
  Docs: 'דוקומנטציה',
  'Install command': 'פקודת התקנה',
  "Run in project root. You'll pick SDKs, tools, and scope.":
    'הריצו בתיקיית השורש של הפרויקט. תבחרו SDK, כלים והיקף.',
  'Then the CLI will ask:': 'לאחר מכן ה-CLI ישאל:',
  Skills: 'מיומנויות',
  'which SDKs to install (e.g. TypeScript, Go).':
    'אילו SDK להתקין (למשל TypeScript, Go).',
  Tools: 'כלים',
  'which AI tools use them (Claude, Grok Build, etc.).':
    'אילו כלי AI ישתמשו בהן (Claude, Grok Build ועוד).',
  'project (this repo) or global.': 'פרויקט (ה-repo הזה) או גלובלי.',
  'prefer symlink so skills stay up to date.':
    'עדיף קישור סימבולי כדי שהמיומנויות יישארו מעודכנות.',
  'Skills help your agent write Appwrite code. Ask one of these after installing. For live project actions like listing users, use MCP.':
    'Skills עוזרות לסוכן שלכם לכתוב קוד Appwrite. בקשו אחת מהבקשות האלה אחרי ההתקנה. לפעולות חיות בפרויקט כמו הצגת משתמשים, השתמשו ב-MCP.',
  'SDK context for your AI agent: accurate methods, patterns, and best practices. For live project actions like listing users, use MCP.':
    'הקשר SDK לסוכן ה-AI שלכם: מתודות מדויקות, תבניות ושיטות עבודה מומלצות. לפעולות חיות בפרויקט כמו הצגת משתמשים, השתמשו ב-MCP.',
  'Available for TypeScript, Dart, Go, and more.':
    'זמין עבור TypeScript, Dart, Go ועוד.',
  'Run in project root. Pick SDKs, tools, scope, and method.':
    'הריצו בתיקיית השורש של הפרויקט. בחרו SDK, כלים, היקף ושיטת התקנה.',
  'Run in project root.': 'הריצו בתיקיית השורש של הפרויקט.',
  'Ask your agent to write Appwrite code:':
    'בקשו מהסוכן שלכם לכתוב קוד Appwrite:',
  'Implement email/password sign-in with the Appwrite SDK':
    'ממשו התחברות עם אימייל וסיסמה באמצעות Appwrite SDK',
  'Review my Appwrite auth implementation against best practices':
    'בדקו את מימוש האימות שלי ב-Appwrite מול שיטות עבודה מומלצות',
  'Add Realtime updates to my dashboard with the Appwrite SDK':
    'הוסיפו עדכוני Realtime ללוח הבקרה שלי עם Appwrite SDK',
  'Use a project-scoped HTTPS endpoint with SigV4-compatible signing to attach Storage to rclone, IaC, or custom pipelines. Copyable endpoint, access key, and secret will appear here when the integration is ready.':
    'השתמשו בנקודת קצה HTTPS ברמת הפרויקט עם חתימה תואמת SigV4 כדי לחבר את האחסון ל-rclone, ל-IaC או לצינורות מותאמים אישית. נקודת קצה, מפתח גישה וסוד הניתנים להעתקה יופיעו כאן כשהאינטגרציה תהיה מוכנה.',
  'Work in progress - nothing to copy yet.':
    'עבודה בתהליך, אין עדיין מה להעתיק.',
  'Create CLI deployment': 'יצירת פריסת CLI',
  "If it's your first time using the CLI, remember to":
    'אם זו הפעם הראשונה שלכם עם ה-CLI, זכרו',
  'install the CLI': 'להתקין את ה-CLI',
  and: 'וגם',
  'log in to your account': 'להתחבר לחשבון שלכם',
  'before running the deployment command.': 'לפני הרצת פקודת הפריסה.',
  'Create deployment': 'יצירת פריסה',
  Manual: 'ידני',
  'Deployment is in progress. It will be automatically activated after build step completes.':
    'הפריסה בתהליך. היא תופעל אוטומטית לאחר השלמת שלב הבנייה.',
  'Deployment is in progress. You can activate it after build step completes.':
    'הפריסה בתהליך. תוכלו להפעיל אותה לאחר השלמת שלב הבנייה.',
  'Failed to create deployment': 'יצירת הפריסה נכשלה',
  'Please select an installation and repository': 'בחרו התקנה ו-repo',
  'Please select a branch': 'בחרו ענף',
  'Create git deployment': 'יצירת פריסת Git',
  'Select a repository to deploy from. You can change it later in settings.':
    'בחרו repo לפריסה. אפשר לשנות אותו מאוחר יותר בהגדרות.',
  'Choose the production branch and whether to activate the deployment after the build completes.':
    'בחרו את ענף הייצור והאם להפעיל את הפריסה לאחר השלמת הבנייה.',
  Repository: 'Repo',
  'Last updated': 'עודכן לאחרונה',
  'Change repository': 'החלפת repo',
  'Production branch': 'Branch פרודקשן',
  'Select branch': 'בחירת Branch',
  'Activate deployment after build': 'הפעלת הפריסה לאחר הבנייה',
  'Deployment docs': 'דוקומנטציית פריסות',
  Back: 'חזרה',
  'Only .tar and .tar.gz files are allowed.':
    'מותרים רק קובצי ‎.tar ו-‎.tar.gz.',
  'Deployment created successfully': 'הפריסה נוצרה בהצלחה',
  'Please select a .tar or .tar.gz file.': 'בחרו קובץ ‎.tar או ‎.tar.gz.',
  'Create manual deployment': 'יצירת פריסה ידנית',
  'Upload a .tar or .tar.gz archive of your code. Maximum file size is':
    'העלו ארכיון ‎.tar או ‎.tar.gz של הקוד שלכם. גודל הקובץ המקסימלי הוא',
  'Upload a .tar or .tar.gz archive of your code.':
    'העלו ארכיון ‎.tar או ‎.tar.gz של הקוד שלכם.',
  'Drop a .tar or .tar.gz file here or click to browse':
    'גררו קובץ ‎.tar או ‎.tar.gz לכאן או לחצו לעיון',
  'Uploading…': 'מעלה…',
  Redeploy: 'פריסה מחדש',
  Timeout: 'Timeout',
  Waiting: 'ממתין',
  'Control how long inactive deployments are kept before they are automatically deleted. Active deployments are always retained.':
    'קבעו כמה זמן פריסות לא פעילות נשמרות לפני מחיקתן האוטומטית. פריסות פעילות נשמרות תמיד.',
  'Keep deployments forever': 'שמירת פריסות לתמיד',
  'Retention period': 'תקופת שמירה',
  '1 Month': 'חודש',
  'Inactive deployments are deleted after': 'פריסות לא פעילות נמחקות לאחר',
  'Inactive deployments will not be automatically deleted.':
    'פריסות לא פעילות לא יימחקו אוטומטית.',
  '1 Week': 'שבוע',
  '3 Months': '3 חודשים',
  '6 Months': '6 חודשים',
  '1 Year': 'שנה',
  '2 Years': 'שנתיים',
  '5 Years': '5 שנים',
  '10 Years': '10 שנים',
  Target: 'יעד',
  'Active deployment': 'פריסה פעילה',
  'Serves the active deployment': 'מגיש את הפריסה הפעילה',
  'Connect repository first': 'חברו repo תחילה',
  Branch: 'Branch',
  'Serve a specific branch': 'הגשת ענף ספציפי',
  Redirect: 'הפניה מחדש',
  'Redirect to another URL': 'הפניה מחדש לכתובת אחרת',
  'Redirect URL': 'כתובת הפניה מחדש',
  'Status code': 'קוד סטטוס',
  '301/308 permanent, 302/307 temporary': '301/308 קבוע, 302/307 זמני',
  'Moved Permanently': 'הועבר לצמיתות',
  'Found (temporary)': 'נמצא (זמני)',
  'Temporary Redirect': 'הפניה מחדש זמנית',
  'Permanent Redirect': 'הפניה מחדש קבועה',
  'Your success team': 'צוות ההצלחה שלכם',
  Custom: 'מותאם אישית',
  'Dedicated support for your organization': 'תמיכה ייעודית לארגון שלכם',
  'Schedule a meeting': 'קביעת פגישה',
  'Your dedicated Slack channel is monitored during business hours (9am-6pm EST). For urgent issues, please use our':
    'ערוץ ה-Slack הייעודי שלכם מנוטר בשעות העבודה (9:00-18:00 EST). לנושאים דחופים, השתמשו ב',
  'priority support portal': 'פורטל התמיכה בעדיפות גבוהה',
  "Appwrite offers an MCP server that allows LLMs to interact with Appwrite's API and documentation. Install with a single click or view the":
    'Appwrite מציעה שרת MCP שמאפשר למודלי שפה לתקשר עם ה-API והדוקומנטציה של Appwrite. התקינו בלחיצה אחת או עיינו ב', // pragma: allowlist secret
  'Run Appwrite MCP locally with uvx and a project API key. Replace YOUR_API_KEY, then see the':
    'הריצו את Appwrite MCP באופן מקומי עם uvx ומפתח API של הפרויקט. החליפו את YOUR_API_KEY, ואז עיינו ב',
  docs: 'דוקומנטציה',
  'for instructions.': 'להוראות.',
  'MCP server': 'שרת MCP',
  'MCP servers': 'שרתי MCP',
  '1. Install': '1. התקנה',
  'More tools in the docs': 'כלים נוספים בדוקס',
  '2. Try it': '2. נסו',
  'Continue to Try it': 'המשך ל-נסו',
  'Open your coding agent and ask one of these prompts to confirm Appwrite MCP is working.':
    'פתחו את סוכן הפיתוח שלכם ובקשו אחת מהבקשות האלה כדי לוודא ש-Appwrite MCP פועל.',
  'Explore Appwrite': 'גלו את Appwrite',
  'Use Appwrite MCP to list the databases in project {projectName}':
    'השתמשו ב-Appwrite MCP כדי להציג את מסדי הנתונים בפרויקט {projectName}',
  'Use Appwrite MCP to list the storage buckets in project {projectName}':
    'השתמשו ב-Appwrite MCP כדי להציג את באקטי האחסון בפרויקט {projectName}',
  'Use Appwrite MCP to list the users in project {projectName}':
    'השתמשו ב-Appwrite MCP כדי להציג את המשתמשים בפרויקט {projectName}',
  'I tried it': 'ניסיתי',
  'Marked as tried': 'סומן כנוסה',
  'Nice. Your agent is connected.': 'מעולה. הסוכן שלכם מחובר.',
  'Install Appwrite MCP': 'התקנת Appwrite MCP',
  'Build with an agent': 'בנו עם סוכן',
  'Connect your coding agent': 'חיבור סוכן הפיתוח שלכם',
  'Run this in your terminal.': 'הריצו את זה בטרמינל.',
  'Install it with one click.': 'התקינו בלחיצה אחת.',
  'Then run `/mcp` in Claude Code, select `appwrite` and choose Authenticate.':
    'אחר כך הריצו `/mcp` ב-Claude Code, בחרו `appwrite` ואז Authenticate.',
  'Or install the Appwrite plugin, which adds deploy commands too:':
    'או התקינו את התוסף של Appwrite, שמוסיף גם פקודות פריסה:',
  'To share it with everyone working in a repository, add it to the project:':
    'כדי לשתף אותו עם כל מי שעובד במאגר, הוסיפו אותו לפרויקט:',
  'It adds Appwrite MCP and opens the sign-in in your browser. Start a new Codex session to use it.':
    'הפקודה מוסיפה את Appwrite MCP ופותחת את ההתחברות בדפדפן. פתחו סשן Codex חדש כדי להשתמש בו.',
  'Or install the Appwrite plugin from the OpenAI catalog, then connect it in ChatGPT:':
    'או התקינו את התוסף של Appwrite מהקטלוג של OpenAI, ואז חברו אותו ב-ChatGPT:',
  'Add this to your global OpenCode config, `~/.config/opencode/opencode.json`.':
    'הוסיפו את זה להגדרות הגלובליות של OpenCode, `~/.config/opencode/opencode.json`.',
  'Then run `opencode mcp auth appwrite` and approve the sign-in in your browser.':
    'אחר כך הריצו `opencode mcp auth appwrite` ואשרו את ההתחברות בדפדפן.',
  'Then start a new Grok session, run `/mcps`, select `appwrite` and press `i` to sign in.':
    'אחר כך פתחו סשן Grok חדש, הריצו `/mcps`, בחרו `appwrite` והקישו `i` כדי להתחבר.',
  'Cursor opens and asks to install it. Then open Cursor Settings, go to MCP and choose Needs login next to `appwrite`.':
    'Cursor ייפתח ויבקש להתקין אותו. אחר כך פתחו את Cursor Settings, עברו ל-MCP ובחרו Needs login ליד `appwrite`.',
  'Or add it to `~/.cursor/mcp.json`:':
    'או הוסיפו אותו ל-`~/.cursor/mcp.json`:',
  'VS Code asks you to trust the server and sign in when it starts.':
    'VS Code יבקש מכם לסמוך על השרת ולהתחבר כשהשרת עולה.',
  'Or add it from a terminal:': 'או הוסיפו אותו מהטרמינל:',
  'Run this in your terminal. Windsurf is now Devin Desktop, and the `devin` command comes with it.':
    'הריצו את זה בטרמינל. Windsurf נקרא עכשיו Devin Desktop, והפקודה `devin` מגיעה איתו.',
  'Then run `devin mcp login appwrite`, or sign in from the MCP list in the agent panel.':
    'אחר כך הריצו `devin mcp login appwrite`, או התחברו מרשימת ה-MCP בחלונית הסוכן.',
  'On an older Windsurf, add this to `~/.codeium/windsurf/mcp_config.json` instead:':
    'בגרסה ישנה של Windsurf, הוסיפו במקום זאת את זה ל-`~/.codeium/windsurf/mcp_config.json`:',
  'Add this to your Zed settings, `~/.config/zed/settings.json`.':
    'הוסיפו את זה להגדרות של Zed, `~/.config/zed/settings.json`.',
  'Zed reloads its settings and asks you to sign in to Appwrite.':
    'Zed יטען מחדש את ההגדרות ויבקש מכם להתחבר ל-Appwrite.',
  'Add this to `~/.gemini/config/mcp_config.json`.':
    'הוסיפו את זה ל-`~/.gemini/config/mcp_config.json`.',
  'Then open the MCP manager, reload the servers and sign in to `appwrite`.':
    'אחר כך פתחו את מנהל ה-MCP, טענו מחדש את השרתים והתחברו ל-`appwrite`.',
  'Add it as a custom connector in the Claude app or on claude.ai.':
    'הוסיפו אותו כמחבר מותאם אישית באפליקציית Claude או ב-claude.ai.',
  'In Claude, open Settings, go to Connectors and choose Add custom connector. Name it `appwrite`, paste the URL and choose Connect.':
    'ב-Claude, פתחו את Settings, עברו ל-Connectors ובחרו Add custom connector. תנו לו את השם `appwrite`, הדביקו את ה-URL ובחרו Connect.',
  'Connect the Appwrite app in ChatGPT.':
    'חברו את אפליקציית Appwrite ב-ChatGPT.',
  'Open in ChatGPT': 'פתיחה ב-ChatGPT',
  'Choose Connect and sign in with your Appwrite account. The same app works in Codex.':
    'בחרו Connect והתחברו עם חשבון ה-Appwrite שלכם. אותה אפליקציה עובדת גם ב-Codex.',
  'Or create a connector in developer mode with this URL:':
    'או צרו מחבר במצב מפתחים עם ה-URL הזה:',
  'Point your MCP client at this URL.': 'הגדירו את ה-URL הזה בלקוח ה-MCP שלכם.',
  'Clients that support remote MCP servers sign in with your Appwrite account.':
    'לקוחות שתומכים בשרתי MCP מרוחקים מתחברים עם חשבון ה-Appwrite שלכם.',
  'Clients that only support local servers can reach it through mcp-remote:':
    'לקוחות שתומכים רק בשרתים מקומיים יכולים להתחבר אליו דרך mcp-remote:',
  'Replace `YOUR_API_KEY` with an API key from this project. The server runs with uv, so install it first if you do not have it.':
    'החליפו את `YOUR_API_KEY` במפתח API מהפרויקט הזה. השרת רץ עם uv, אז התקינו אותו קודם אם הוא לא מותקן אצלכם.',
  'Add this to `~/.codex/config.toml`.':
    'הוסיפו את זה ל-`~/.codex/config.toml`.',
  'Add this to `~/.cursor/mcp.json`.': 'הוסיפו את זה ל-`~/.cursor/mcp.json`.',
  'Add this to `claude_desktop_config.json`.':
    'הוסיפו את זה ל-`claude_desktop_config.json`.',
  'Add this to your MCP client configuration.':
    'הוסיפו את זה להגדרות של לקוח ה-MCP שלכם.',
  'More ways and details': 'דרכים נוספות ופרטים',
  'Server URL': 'URL של השרת',
  'Your Appwrite account, through your browser. No API key needed.':
    'חשבון ה-Appwrite שלכם, דרך הדפדפן. אין צורך במפתח API.',
  'Read the self-hosted MCP guide': 'קראו את המדריך ל-MCP באירוח עצמי',
  'Read the MCP server docs': 'קראו את הדוקומנטציה של שרת ה-MCP',
  'Read the {agent} guide': 'קראו את המדריך ל-{agent}',
  'Or let your agent set it up: copy a prompt that installs Appwrite MCP, the CLI and the SDK for this project.':
    'או תנו לסוכן שלכם להגדיר הכול: העתיקו פרומפט שמתקין את Appwrite MCP, את ה-CLI ואת ה-SDK לפרויקט הזה.',
  'Copy setup prompt': 'העתקת פרומפט ההגדרה',
  'Connect your agent': 'חיבור הסוכן שלכם',
  'Manage connection': 'ניהול החיבור',
  'Run Appwrite MCP on your machine with an API key from this project, and your agent can work with it.':
    'הריצו את Appwrite MCP במחשב שלכם עם מפתח API מהפרויקט הזה, והסוכן שלכם יוכל לעבוד איתו.',
  'Add Appwrite MCP to your agent. It signs in with your Appwrite account, no API key needed.':
    'הוסיפו את Appwrite MCP לסוכן שלכם. ההתחברות מתבצעת עם חשבון ה-Appwrite שלכם, ואין צורך במפתח API.',
  'Once your agent is connected, paste a prompt to see what it can do with Appwrite in this project.':
    'אחרי שהסוכן שלכם מחובר, הדביקו פרומפט כדי לראות מה הוא יכול לעשות עם Appwrite בפרויקט הזה.',
  'Code editors': 'עורכי קוד',
  'Chat apps': 'אפליקציות צ׳אט',
  'Any MCP client': 'כל לקוח MCP',
  'Use Appwrite MCP to summarize my Appwrite project "{projectName}": its databases, storage buckets, functions, sites, and users.':
    'השתמש ב-Appwrite MCP כדי לסכם את פרויקט ה-Appwrite שלי "{projectName}": מסדי הנתונים, באקטי האחסון, הפונקציות, האתרים והמשתמשים שלו.',
  'In my Appwrite project "{projectName}", create a database with a tasks table that has title, status, and due date columns, then add five sample rows.':
    'בפרויקט ה-Appwrite שלי "{projectName}", צור מסד נתונים עם טבלת tasks שיש בה עמודות לכותרת, לסטטוס ולתאריך יעד, ואז הוסף חמש שורות לדוגמה.',
  'In my Appwrite project "{projectName}", create three test users with verified emails, then list every user with the date they signed up.':
    'בפרויקט ה-Appwrite שלי "{projectName}", צור שלושה משתמשי בדיקה עם אימיילים מאומתים, ואז הצג את כל המשתמשים עם תאריך ההרשמה של כל אחד.',
  'In my Appwrite project "{projectName}", create a storage bucket named avatars that only accepts images up to 5 MB.':
    'בפרויקט ה-Appwrite שלי "{projectName}", צור באקט אחסון בשם avatars שמקבל רק תמונות עד 5 MB.',
  'In my Appwrite project "{projectName}", create a Node.js function that returns the current time as JSON, deploy it, and run it once to show me the response.':
    'בפרויקט ה-Appwrite שלי "{projectName}", צור פונקציית Node.js שמחזירה את השעה הנוכחית כ-JSON, פרוס אותה והרץ אותה פעם אחת כדי להראות לי את התגובה.',
  'Build a one-page landing site for my Appwrite project "{projectName}", deploy it to Appwrite Sites, and send me the live URL.':
    'בנה דף נחיתה של עמוד אחד לפרויקט ה-Appwrite שלי "{projectName}", פרוס אותו ל-Appwrite Sites ושלח לי את ה-URL החי.',
  'Check the messaging providers in my Appwrite project "{projectName}" and tell me what I need to send a welcome email to new users.':
    'בדוק את ספקי ההודעות בפרויקט ה-Appwrite שלי "{projectName}" ואמור לי מה אני צריך כדי לשלוח אימייל ברוכים הבאים למשתמשים חדשים.',
  'Review the permissions on every table and storage bucket in my Appwrite project "{projectName}" and flag anything anyone can read or write.':
    'עבור על ההרשאות בכל טבלה ובכל באקט אחסון בפרויקט ה-Appwrite שלי "{projectName}" וסמן כל דבר שכל אחד יכול לקרוא או לכתוב.',
  'Search the Appwrite docs and explain how to add Google sign-in to my app, then check whether my Appwrite project "{projectName}" is ready for it.':
    'חפש בדוקומנטציה של Appwrite והסבר איך להוסיף התחברות עם Google לאפליקציה שלי, ואז בדוק אם פרויקט ה-Appwrite שלי "{projectName}" מוכן לזה.',
  'Choose your agent': 'בחרו סוכן',
  'List databases, buckets, and users from your editor.':
    'הציגו מסדי נתונים, באקטים ומשתמשים מהעורך.',
  'Run approved actions without leaving your agent.':
    'הריצו פעולות מאושרות בלי לעזוב את הסוכן.',
  'Authorize once with OAuth. No API key in the prompt.':
    'אשרו פעם אחת עם OAuth. בלי מפתח API בפרומפט.',
  'Authorize Appwrite MCP': 'אישור Appwrite MCP',
  'Install in your editor': 'התקנה בעורך',
  'Ask your agent to list project resources':
    'בקשו מהסוכן להציג את משאבי הפרויקט',
  'Show details': 'הצגת פרטים',
  'Hide details': 'הסתרת פרטים',
  'Next: install MCP in your editor': 'השלב הבא: התקינו MCP בעורך',
  'Install Appwrite MCP in Claude Code, Codex, Grok Build, or VS Code so your agent can manage this project.':
    'התקינו את Appwrite MCP ב-Claude Code, Codex, Grok Build או VS Code כדי שהסוכן שלכם יוכל לנהל את הפרויקט.',
  'What you get': 'מה תקבלו',
  'Why connect': 'למה להתחבר',
  'Without MCP': 'בלי MCP',
  'With MCP': 'עם MCP',
  'The agent can explain Appwrite, but it cannot change this project.':
    'הסוכן יכול להסביר את Appwrite, אבל הוא לא יכול לשנות את הפרויקט הזה.',
  'The agent can list resources and run approved actions in this project.':
    'הסוכן יכול להציג משאבים ולהריץ פעולות מאושרות בפרויקט הזה.',
  'Recommended next step': 'השלב הבא המומלץ',
  'To do': 'לביצוע',
  'Coding agent': 'סוכן פיתוח',
  'Pick an editor, install Appwrite MCP, then authorize with OAuth.':
    'בחרו עורך, התקינו Appwrite MCP, ואז אשרו עם OAuth.',
  'MCP is authorized. Finish install in your editor if you still need to.':
    'MCP מאושר. השלימו את ההתקנה בעורך אם עדיין צריך.',
  'Failed to update preferences': 'עדכון ההעדפות נכשל',
  'Install MCP': 'התקנת MCP',
  'Open MCP': 'פתיחת MCP',
  'Register where your app runs, add API credentials, and connect a coding agent with MCP.':
    'רשמו היכן האפליקציה פועלת, הוסיפו פרטי גישה ל-API וחברו סוכן פיתוח עם MCP.',
  'Connect a coding agent with MCP, add API credentials, and install the CLI when you are ready.':
    'חברו סוכן פיתוח עם MCP, הוסיפו פרטי גישה ל-API, והתקינו את ה-CLI כשאתם מוכנים.',
  'Install the Appwrite CLI': 'התקנת Appwrite CLI',
  'Use the CLI from your terminal to manage this project, deploy functions, and automate workflows.':
    'השתמשו ב-CLI מהטרמינל כדי לנהל את הפרויקט, לפרוס פונקציות ולהריץ אוטומציה.',
  'Install CLI': 'התקנת CLI',
  'Open CLI': 'פתיחת CLI',
  "You've reached the limit of": 'הגעתם למגבלה של',
  'Approaching the limit for': 'מתקרבים למגבלה של',
  'Your plan': 'התוכנית שלכם',
  'includes up to': 'כוללת עד',
  'to unlock more capacity.': 'כדי לפתוח קיבולת נוספת.',
  'Remaining:': 'נותרו:',
  buckets: 'באקטים',
  databases: 'מסדי נתונים',
  domains: 'דומיינים',
  functions: 'פונקציות',
  sites: 'אתרים',
  'firewall rule': 'כלל חומת אש',
  'firewall rules': 'כללי חומת אש',
  'Firewall rules': 'כללי חומת אש',
  'Select project': 'בחירת פרויקט',
  'Loading...': 'טוען...',
  'Find Organization...': 'חיפוש ארגון...',
  Downgraded: 'שנמוך',
  'Create Organization': 'יצירת ארגון',
  'Find Project...': 'חיפוש פרויקט...',
  'No projects found': 'לא נמצאו פרויקטים',
  'Select an organization': 'בחרו ארגון',
  'Create Project': 'יצירת פרויקט',
  "You've reached the limit for this resource on your plan":
    'הגעתם למגבלה של המשאב הזה בתוכנית שלכם',
  Import: 'ייבוא',
  'Expand header': 'הרחבת כותרת',
  'Collapse header': 'כיווץ כותרת',
  'List view': 'תצוגת רשימה',
  'Grid view': 'תצוגת רשת',
  Memory: 'זיכרון',
  Availability: 'זמינות',
  'Select specification': 'בחירת מפרט',
  Available: 'זמין',
  'Plan limit': 'מגבלת תוכנית',
  'Infrastructure as code': 'תשתית כקוד',
  'The official Appwrite Terraform provider lets you create and update project resources from':
    'ספק ה-Terraform הרשמי של Appwrite מאפשר לכם ליצור ולעדכן משאבי פרויקט מקובצי', // pragma: allowlist secret
  'files instead of clicking through the console - ideal for staging and production parity, code review, and automated pipelines.':
    'במקום ללחוץ בקונסולה, אידיאלי לשמירה על אחידות בין סביבת בדיקה לסביבת ייצור, לסקירת קוד ולצינורות אוטומטיים.',
  'Use it when you want repeatable environments, documented changes in Git, or to wire Appwrite into a broader Terraform stack (VPC, DNS, functions, and more) in one workflow. The registry documents resources such as':
    'השתמשו בו כשאתם רוצים סביבות שניתן לשחזר, שינויים מתועדים ב-Git, או לחבר את Appwrite לסטאק Terraform רחב יותר (VPC, DNS, פונקציות ועוד) בזרימת עבודה אחת. הרישום מתעד משאבים כגון', // pragma: allowlist secret
  'and others, with full schemas and imports.':
    'ואחרים, עם סכימות מלאות וייבוא.',
  'Declare Appwrite resources in .tf files and apply them with Terraform. Use the examples for provider setup, TablesDB, and Functions.':
    'הגדירו משאבי Appwrite בקובצי .tf והחילו אותם עם Terraform. השתמשו בדוגמאות להגדרת הספק, TablesDB ופונקציות.',
  'Manage Appwrite resources as code. Copy an example on the right, then run terraform init and apply.':
    'נהלו משאבי Appwrite כקוד. העתיקו דוגמה מימין, ואז הריצו terraform init ו-apply.',
  'Required for apply. Never commit secrets to Git.':
    'נדרש עבור apply. לעולם אל תבצעו commit לסודות ב-Git.',
  'Name after TF_VAR_ must match the variable (usually lowercase). .env files are not loaded.':
    'השם אחרי TF_VAR_ חייב להתאים למשתנה (בדרך כלל באותיות קטנות). קובצי .env אינם נטענים.',
  // Terraform provider promo under the header's Connect button
  'Manage Appwrite with Terraform': 'ניהול Appwrite עם Terraform',
  'You can now use our Terraform provider to manage this project as code. Define databases, storage, functions, and sites in .tf files.':
    'עכשיו אפשר להשתמש בספק ה-Terraform שלנו כדי לנהל את הפרויקט הזה כקוד. הגדירו מסדי נתונים, אחסון, פונקציות ואתרים בקובצי Terraform.',
  'Set up Terraform': 'הגדרת Terraform',
  'Read docs': 'קריאת התיעוד',
  'Terraform loads terraform.tfvars next to your .tf files automatically. Gitignore *.tfvars.':
    'Terraform טוען את terraform.tfvars ליד קובצי ה-.tf אוטומטית. הוסיפו *.tfvars ל-.gitignore.',
  'Pass your API key with TF_VAR_appwrite_api_key or the terraform.tfvars example. Never commit secrets to Git.':
    'העבירו את מפתח ה-API עם TF_VAR_appwrite_api_key או עם דוגמת terraform.tfvars. לעולם אל תבצעו commit לסודות ב-Git.',
  'Terraform needs an API key with scopes for the resources you manage. Pass it with':
    'Terraform זקוק למפתח API עם הרשאות למשאבים שאתם מנהלים. העבירו אותו באמצעות',
  'Terraform needs an API key with scopes for the resources you manage. Never commit secrets to Git.':
    'Terraform זקוק למפתח API עם הרשאות למשאבים שאתם מנהלים. לעולם אל תבצעו commit לסודות ב-Git.',
  or: 'או',
  'never commit secrets to Git.': 'לעולם אל תבצעו commit לסודות ב-Git.',
  'Environment variable': 'משתנה סביבה',
  'Terraform maps TF_VAR_<name> to variable "<name>". The name after TF_VAR_ must match exactly (usually lowercase), so for var.appwrite_api_key run:':
    'Terraform ממפה את TF_VAR_<name> ל-variable "<name>". השם אחרי TF_VAR_ חייב להתאים בדיוק (בדרך כלל באותיות קטנות), לכן עבור var.appwrite_api_key הריצו:',
  'A .env file is not read by Terraform. Export the variable in your shell (or use direnv) before terraform apply.':
    'קובץ .env אינו נקרא על ידי Terraform. ייצאו את המשתנה בטרמינל (או השתמשו ב-direnv) לפני terraform apply.',
  'Add a terraform.tfvars file next to your .tf files. Terraform loads it automatically. See the terraform.tfvars example tab, and gitignore *.tfvars.':
    'הוסיפו קובץ terraform.tfvars ליד קובצי ה-.tf. Terraform טוען אותו אוטומטית. ראו את לשונית הדוגמה terraform.tfvars, והוסיפו *.tfvars ל-.gitignore.',
  'Place next to your .tf files. Terraform loads terraform.tfvars automatically. Add *.tfvars to .gitignore so the API key is never committed.':
    'שימו ליד קובצי ה-.tf. Terraform טוען את terraform.tfvars אוטומטית. הוסיפו *.tfvars ל-.gitignore כדי שמפתח ה-API לא יישמר ב-repo.',
  'TablesDB example: database, table, columns, and index. Add alongside your provider configuration.':
    'דוגמת TablesDB: מסד נתונים, טבלה, עמודות ואינדקס. הוסיפו לצד תצורת הספק שלכם.',
  'TablesDB example: database, table, column, and index. Add alongside your provider configuration.':
    'דוגמת TablesDB: מסד נתונים, טבלה, עמודה ואינדקס. הוסיפו לצד תצורת הספק שלכם.',
  'Storage example: buckets with size limits, extensions, and image transformations.':
    'דוגמת אחסון: באקטים עם מגבלות גודל, סיומות והמרות תמונה.',
  'Storage example: buckets and a file upload from a local path on the machine running Terraform.':
    'דוגמת אחסון: באקטים והעלאת קובץ מנתיב מקומי במחשב שמריץ Terraform.',
  'Functions example: a basic function, an event-driven function, and an environment variable.':
    'דוגמת פונקציות: פונקציה בסיסית, פונקציה מונעת אירועים ומשתנה סביבה.',
  'Auth example: a team and a user. Pass passwords through variables (see terraform.tfvars), not hard-coded strings.':
    'דוגמת אימות: צוות ומשתמש. העבירו סיסמאות דרך משתנים (ראו terraform.tfvars), לא כמחרוזות מקודדות.',
  'Provider docs on Terraform Registry':
    'דוקומנטציית הספק ב-Terraform Registry',
  "Provider uses this project's endpoint and project ID. Run":
    'הספק משתמש בנקודת הקצה ובמזהה של הפרויקט הזה. הריצו',
  then: 'ואז',
  'Shell exports matching APPWRITE_* provider options. When set, you can skip duplicate fields in provider {}. Use secrets in CI, not committed files.':
    'ייצוא משתני מעטפת התואמים לאפשרויות הספק APPWRITE_*. כשהם מוגדרים, אפשר לדלג על שדות כפולים ב-provider {}. השתמשו בסודות ב-CI, לא בקבצים שנשמרים ב-repo.', // pragma: allowlist secret
  'Example database, table, columns, and index. Add alongside your provider configuration.':
    'דוגמה למסד נתונים, טבלה, עמודות ואינדקס. הוסיפו לצד תצורת הספק שלכם.',
  'Install the Web SDK': 'התקנת ה-SDK לווב',
  'Install the Node.js SDK': 'התקנת ה-SDK ל-Node.js',
  'Install the Deno SDK': 'התקנת ה-SDK ל-Deno',
  'Install the Flutter SDK': 'התקנת ה-SDK ל-Flutter',
  'Install the Apple SDK': 'התקנת ה-SDK ל-Apple',
  'Install the Android SDK': 'התקנת ה-SDK ל-Android',
  'Install the React Native SDK': 'התקנת ה-SDK ל-React Native',
  'Install the Python SDK': 'התקנת ה-SDK ל-Python',
  'Install the Dart SDK': 'התקנת ה-SDK ל-Dart',
  'Install the PHP SDK': 'התקנת ה-SDK ל-PHP',
  'Install the Ruby SDK': 'התקנת ה-SDK ל-Ruby',
  'Install the .NET SDK': 'התקנת ה-SDK ל-‎.NET',
  'Install the Go SDK': 'התקנת ה-SDK ל-Go',
  'Install the Swift SDK': 'התקנת ה-SDK ל-Swift',
  'Install the Kotlin SDK': 'התקנת ה-SDK ל-Kotlin',
  "Deploy your function using the Appwrite CLI by running the following command inside your function's folder.":
    'פרסו את הפונקציה שלכם באמצעות ה-CLI של Appwrite על ידי הרצת הפקודה הבאה בתוך תיקיית הפונקציה.', // pragma: allowlist secret
  "Deploy your site using the Appwrite CLI by running the following command inside your site's folder.":
    'פרסו את האתר שלכם באמצעות ה-CLI של Appwrite על ידי הרצת הפקודה הבאה בתוך תיקיית האתר.', // pragma: allowlist secret
  'Common filename for provider {} blocks. Example: custom endpoint and self_signed when Appwrite is not at cloud.appwrite.io. Secrets stay in tfvars, env, or CI - not in .tf files. One required_providers block per root module (see main.tf).':
    'שם קובץ נפוץ לבלוקים של provider {}. דוגמה: נקודת קצה מותאמת ו-self_signed כאשר Appwrite אינו ב-cloud.appwrite.io. סודות נשארים ב-tfvars, במשתני סביבה או ב-CI, לא בקובצי ‎.tf. בלוק required_providers אחד לכל מודול שורש (ראו main.tf).', // pragma: allowlist secret
  'About GBH': 'אודות GBH',
  Bandwidth: 'רוחב פס',
  'Bandwidth over time': 'רוחב פס לאורך זמן',
  Buckets: 'באקטים',
  'Chart interval': 'מרווח תרשים',
  '1m': '1 דק׳',
  '15m': '15 דק׳',
  '1h': '1 שע׳',
  '1d': '1 יום',
  'Use a date range of': 'השתמשו בטווח תאריכים של',
  'hours or less for this interval.': 'שעות או פחות למרווח הזה.',
  'Ranges shorter than 15 minutes use the 1m interval.':
    'טווחים קצרים מ-15 דקות משתמשים במרווח של דקה אחת.',
  'Use a date range longer than this interval.':
    'השתמשו בטווח תאריכים ארוך מהמרווח הזה.',
  'days or less for this interval.': 'ימים או פחות למרווח הזה.',
  'This interval is larger than the selected date range.':
    'המרווח הזה גדול מטווח התאריכים שנבחר.',
  Compute: 'מחשוב',
  'Compute over time': 'חישוב לאורך זמן',
  'Copy API endpoint': 'העתקת נקודת קצה של API',
  'Copy project ID': 'העתקת מזהה פרויקט',
  'Copy environment ID': 'העתקת מזהה סביבה',
  "Couldn't load bandwidth": 'לא ניתן היה לטעון נתוני רוחב פס',
  "Couldn't load compute": 'לא ניתן היה לטעון נתוני חישוב',
  "Couldn't load executions": 'לא ניתן היה לטעון הרצות',
  "Couldn't load requests": 'לא ניתן היה לטעון בקשות',
  "Couldn't load storage": 'לא ניתן היה לטעון נתוני אחסון',
  "Couldn't load firewall traffic": 'לא ניתן היה לטעון תעבורת Firewall',
  "Couldn't load impact estimate": 'לא ניתן היה לטעון הערכת השפעה',
  Deployments: 'פריסות',
  Executions: 'הרצות',
  'Executions over time': 'הרצות לאורך זמן',
  Files: 'קבצים',
  'GB hours (GBH). Compute time based on memory allocated to functions and sites multiplied by execution duration.':
    'שעות GB (GBH). זמן חישוב המבוסס על הזיכרון שהוקצה לפונקציות ולאתרים כפול משך ההרצה.',
  Inbound: 'נכנס',
  'Loading usage data': 'טוען נתוני שימוש',
  Outbound: 'יוצא',
  'Requests over time': 'בקשות לאורך זמן',
  'Storage breakdown type': 'סוג פילוח אחסון',
  'Storage over time': 'אחסון לאורך זמן',
  'Top bandwidth consumers': 'צרכני רוחב הפס המובילים',
  'Top compute consumers': 'צרכני החישוב המובילים',
  'Top consumers': 'הצרכנים המובילים',
  'Top requested endpoints': 'נקודות הקצה המבוקשות ביותר',
  'Top requests': 'הבקשות המובילות',
  'Try again': 'נסו שוב',
  'View all usage': 'הצגת כל השימוש',
  "We couldn't fetch usage data from the server. Check your connection and try again.":
    'לא הצלחנו לאחזר נתוני שימוש מהשרת. בדקו את החיבור ונסו שוב.',
  'vs last week': 'לעומת שבוע שעבר',
  // Usage section
  Reads: 'קריאות',
  'Read and write operations': 'פעולות קריאה וכתיבה',
  Writes: 'כתיבות',
  'API Requests': 'בקשות API',
  'Approaching limit': 'מתקרב למגבלה',
  'Export as CSV': 'ייצוא כ-CSV',
  'Export as JSON': 'ייצוא כ-JSON',
  'Exported as CSV': 'הייצוא ל-CSV הושלם',
  'Exported as JSON': 'הייצוא ל-JSON הושלם',
  'Failed to load usage data': 'טעינת נתוני השימוש נכשלה',
  'High usage': 'שימוש גבוה',
  'Loading breakdown': 'טוען פילוח',
  'No usage data available': 'אין נתוני שימוש זמינים',
  Retry: 'ניסיון חוזר',
  'Select category': 'בחירת קטגוריה',
  'Showing up to': 'מוצגים עד',
  Unlimited: 'ללא הגבלה',
  Usage: 'שימוש',
  'Usage Categories': 'קטגוריות שימוש',
  'Usage categories': 'קטגוריות שימוש',
  'Usage metrics will appear here once your project starts receiving traffic. Deploy your first function or create some data to get started.':
    'מדדי שימוש יופיעו כאן ברגע שהפרויקט יתחיל לקבל תעבורה. פרסו את הפונקציה הראשונה שלכם או צרו נתונים כדי להתחיל.',
  "We couldn't retrieve your usage metrics. This might be a temporary issue. Please try again.":
    'לא הצלחנו לאחזר את מדדי השימוש שלכם. ייתכן שזו בעיה זמנית. נסו שוב.',
  inbound: 'נכנס',
  items: 'פריטים',
  outbound: 'יוצא',
  requests: 'בקשות',
  used: 'בשימוש',
  'vs previous period': 'לעומת התקופה הקודמת',
  'since start of range': 'מתחילת הטווח',
  'Monthly active users': 'משתמשים פעילים חודשיים',
  'OTP attempts': 'ניסיונות OTP',
  'Sign-ups': 'הרשמות',
  'Screenshots generated': 'צילומי מסך שנוצרו',
  'Database reads': 'קריאות ממסד הנתונים',
  'Database writes': 'כתיבות למסד הנתונים',
  Collections: 'אוספים',
  'Total documents': 'סך הכול מסמכים',
  'Deployment storage': 'אחסון פריסות',
  'Build storage': 'אחסון בניות',
  'Image transformations': 'טרנספורמציות תמונה',
  'Concurrent connections': 'חיבורים בו-זמניים',
  'Messages sent': 'הודעות שנשלחו', // pragma: allowlist secret
  'Realtime bandwidth': 'רוחב פס של Realtime',
  Topics: 'נושאים',
  'SMS messages': 'הודעות SMS', // pragma: allowlist secret
  'Events sent': 'אירועים שנשלחו',
  'Events failed': 'אירועים שנכשלו',
  'Streaming bandwidth': 'רוחב פס של סטרימינג',
  'Renditions encoded': 'גרסאות קידוד שקודדו',
  'Failed renditions': 'גרסאות קידוד שנכשלו',
  'Encoding GB-hours': 'GB-hours של קידוד',
  'Video storage': 'אחסון סרטונים',
  Endpoints: 'נקודות קצה',
  'Video ID': 'מזהה סרטון',
  'By status': 'לפי סטטוס',
  'By model': 'לפי מודל',
  "Couldn't load AI usage": 'לא ניתן היה לטעון נתוני שימוש של AI',
  'What AI requests cost and the tokens they used, with breakdowns by model and by status.':
    'עלות בקשות ה-AI והטוקנים שבהם השתמשו, עם פילוח לפי מודל ולפי סטטוס.',
  'AI requests made during the selected period. Every request counts, including the ones that failed.':
    'בקשות AI שבוצעו במהלך התקופה שנבחרה. כל בקשה נספרת, גם בקשות שנכשלו.',
  'AI requests during the selected period, by the HTTP status they ended with.':
    'בקשות AI במהלך התקופה שנבחרה, לפי סטטוס ה-HTTP שבו הסתיימו.',
  'AI requests during the selected period, by the model they asked for.':
    'בקשות AI במהלך התקופה שנבחרה, לפי המודל שהתבקש.',
  'Input tokens consumed by AI requests during the selected period, including the ones read from the prompt cache. Only answered requests count.':
    'טוקני קלט שנצרכו על ידי בקשות AI במהלך התקופה שנבחרה, כולל אלה שנקראו ממטמון ההנחיות. רק בקשות שנענו נספרות.',
  'Output tokens generated by AI requests during the selected period. Only answered requests count.':
    'טוקני פלט שנוצרו על ידי בקשות AI במהלך התקופה שנבחרה. רק בקשות שנענו נספרות.',
  Webhooks: 'Webhooks',
  'Function executions': 'הרצות פונקציות',
  'Site executions': 'הרצות אתרים',
  'Function GB-hours': 'GB-hours של פונקציות',
  'Site GB-hours': 'GB-hours של אתרים',
  'GB-hours': 'GB-hours',
  users: 'משתמשים',
  attempts: 'ניסיונות',
  screenshots: 'צילומי מסך',
  reads: 'קריאות',
  writes: 'כתיבות',
  collections: 'אוספים',
  documents: 'מסמכים',
  bytes: 'בייטים',
  'origin images': 'תמונות מקור',
  topics: 'נושאים',
  events: 'אירועים',
  webhooks: 'webhooks',
  executions: 'הרצות',
  GBH: 'GBH',
  GB: 'GB',
  operations: 'פעולות',
  "Couldn't load auth usage": 'לא ניתן היה לטעון נתוני שימוש של אימות',
  "Couldn't load avatars usage": 'לא ניתן היה לטעון נתוני שימוש של אווטארים',
  "Couldn't load compute usage": 'לא ניתן היה לטעון נתוני שימוש של חישוב',
  "Couldn't load database usage":
    'לא ניתן היה לטעון נתוני שימוש של מסד הנתונים',
  "Couldn't load messaging usage": 'לא ניתן היה לטעון נתוני שימוש של הודעות',
  "Couldn't load realtime usage": 'לא ניתן היה לטעון נתוני שימוש של Realtime',
  "Couldn't load storage usage": 'לא ניתן היה לטעון נתוני שימוש של אחסון',
  "Couldn't load webhooks usage": 'לא ניתן היה לטעון נתוני שימוש של webhooks',
  installs: 'התקנות',
  'Organizations that installed this app plus users who authorized it, over the last 30 days.':
    'ארגונים שהתקינו את האפליקציה ומשתמשים שאישרו אותה, ב-30 הימים האחרונים.',
  "Couldn't load installs": 'לא ניתן היה לטעון את ההתקנות',
  'Organizations that installed this app plus users who authorized it.':
    'ארגונים שהתקינו את האפליקציה ומשתמשים שאישרו אותה.',
  "Couldn't load apps usage": 'לא ניתן היה לטעון נתוני שימוש של אפליקציות',
  'Installs across your OAuth2 apps: organizations that installed an app plus users who authorized one.':
    'התקנות בכל אפליקציות OAuth2 שלך: ארגונים שהתקינו אפליקציה ומשתמשים שאישרו אחת.',
  'OAuth2 apps registered in your project.':
    'אפליקציות OAuth2 הרשומות בפרויקט שלך.',
  'Installs and registered apps for your OAuth2 server.':
    'התקנות ואפליקציות רשומות בשרת OAuth2 שלך.',
  "Couldn't load agent usage": 'לא ניתן היה לטעון נתוני שימוש של Agent',
  Conversations: 'שיחות',
  'Tool calls': 'קריאות לכלים',
  Memories: 'זיכרונות',
  Tokens: 'טוקנים',
  'Input tokens': 'טוקני קלט',
  'Output tokens': 'טוקני פלט',
  conversations: 'שיחות',
  automations: 'אוטומציות',
  tokens: 'טוקנים',
  'Agent runs finished during the selected period. Each completed, failed, or stopped LLM turn counts as one run.':
    'הרצות Agent שהסתיימו במהלך התקופה שנבחרה. כל סיבוב LLM שהושלם, נכשל או נעצר נספר כהרצה אחת.',
  'User messages created during the selected period. Each message you send to the agent counts as one.':
    'הודעות משתמש שנוצרו במהלך התקופה שנבחרה. כל הודעה שאתם שולחים לסוכן נספרת כאחת.',
  'Conversations created during the selected period. Each new agent conversation counts as one.':
    'שיחות שנוצרו במהלך התקופה שנבחרה. כל שיחת Agent חדשה נספרת כאחת.',
  'Tool calls finished during the selected period. Each completed tool invocation by the agent counts as one.':
    'קריאות לכלים שהסתיימו במהלך התקופה שנבחרה. כל הפעלת כלי שהסוכן השלים נספרת כאחת.',
  'Memories written during the selected period. Each memory the agent stores counts as one.':
    'זיכרונות שנכתבו במהלך התקופה שנבחרה. כל זיכרון שהסוכן שומר נספר כאחד.',
  'Automation runs started during the selected period. Each automation execution counts as one.':
    'הרצות אוטומציה שהתחילו במהלך התקופה שנבחרה. כל הרצת אוטומציה נספרת כאחת.',
  'Total tokens consumed by the agent during the selected period, including both input and output tokens.':
    'סך הטוקנים שנצרכו על ידי הסוכן במהלך התקופה שנבחרה, כולל טוקני קלט ופלט.',
  'Input tokens consumed by the agent during the selected period.':
    'טוקני קלט שנצרכו על ידי הסוכן במהלך התקופה שנבחרה.',
  'Output tokens generated by the agent during the selected period.':
    'טוקני פלט שנוצרו על ידי הסוכן במהלך התקופה שנבחרה.',
  'Agent runs, messages, conversations, tool calls, memories, automations, and token usage.':
    'הרצות Agent, הודעות, שיחות, קריאות לכלים, זיכרונות, אוטומציות ושימוש בטוקנים.',
  'Your personal Agent activity: runs, messages, conversations, tool calls, memories, automations, and tokens.':
    'פעילות ה-Agent האישית שלכם: הרצות, הודעות, שיחות, קריאות לכלים, זיכרונות, אוטומציות וטוקנים.',
  'Your personal Agent activity: tokens, runs, messages, conversations, tool calls, and automations.':
    'פעילות ה-Agent האישית שלכם: טוקנים, הרצות, הודעות, שיחות, קריאות לכלים ואוטומציות.',
  'Your personal Agent activity: tokens, messages, conversations, tool calls, and automations.':
    'פעילות ה-Agent האישית שלכם: טוקנים, הודעות, שיחות, קריאות לכלים ואוטומציות.',
  'Input and output tokens consumed by the agent during the selected period.':
    'טוקני קלט ופלט שנצרכו על ידי הסוכן במהלך התקופה שנבחרה.',
  'Messages, conversations, and tool calls during the selected period.':
    'הודעות, שיחות וקריאות לכלים במהלך התקופה שנבחרה.',
  'Input and output tokens': 'טוקני קלט ופלט',
  'Rolling monthly active user count over time. Each point is the MAU snapshot at that moment, not new users in that interval. MAU beyond your plan limit may incur additional charges.':
    'ספירת משתמשים פעילים חודשיים מתגלגלת לאורך זמן. כל נקודה היא תמונת מצב של MAU באותו רגע, לא משתמשים חדשים באותו מרווח. MAU מעבר למגבלת התוכנית עשוי לגרור חיובים נוספים.',
  'Active users period': 'תקופת משתמשים פעילים',
  'Daily active': 'יומי',
  'Weekly active': 'שבועי',
  'Monthly active': 'חודשי',
  'Daily active users': 'משתמשים פעילים יומיים',
  'Weekly active users': 'משתמשים פעילים שבועיים',
  'Rolling weekly active user count over time. Each point is the count of users active since the start of the day 7 days earlier, not new users in that interval.':
    'ספירת משתמשים פעילים שבועיים מתגלגלת לאורך זמן. כל נקודה היא מספר המשתמשים שהיו פעילים מתחילת היום שלפני 7 ימים, לא משתמשים חדשים באותו מרווח.',
  'Daily active user count over time. Each point is the count of users active since the start of the previous day, not new users in that interval.':
    'ספירת משתמשים פעילים יומיים לאורך זמן. כל נקודה היא מספר המשתמשים שהיו פעילים מתחילת היום הקודם, לא משתמשים חדשים באותו מרווח.',
  'Phone OTP verification attempts during the selected period. Each SMS or voice OTP sent counts toward your plan limit.':
    'ניסיונות אימות OTP בטלפון במהלך התקופה שנבחרה. כל OTP שנשלח ב-SMS או בשיחה קולית נספר במגבלת התוכנית.',
  'New user registrations during the selected period. Net growth in total registered users (account deletions reduce this count).':
    'הרשמות משתמשים חדשים במהלך התקופה שנבחרה. גידול נטו בסך המשתמשים הרשומים (מחיקות חשבון מפחיתות ספירה זו).',
  'Webpage screenshots generated through the Avatars Screenshots API during the selected period. Each successful screenshot request counts toward your plan limit.':
    'צילומי מסך של דפי אינטרנט שנוצרו דרך ה-Avatars Screenshots API במהלך התקופה שנבחרה. כל בקשת צילום מסך מוצלחת נספרת במגבלת התוכנית.',
  'Document read operations across all databases. Each row returned counts as one read.':
    'פעולות קריאת מסמכים בכל מסדי הנתונים. כל שורה שמוחזרת נספרת כקריאה אחת.',
  'Create, update, and delete operations across all databases. Each mutation counts as one write.':
    'פעולות יצירה, עדכון ומחיקה בכל מסדי הנתונים. כל שינוי נספר ככתיבה אחת.',
  'Total collections (tables) across all databases in your project.':
    'סך האוספים (טבלאות) בכל מסדי הנתונים בפרויקט.',
  'Total rows stored across all collections in your project.':
    'סך השורות המאוחסנות בכל האוספים בפרויקט.',
  'Total bytes stored across all buckets, including uploaded files and versions. Counts toward your plan storage limit.':
    'סך הבייטים המאוחסנים בכל הבאקטים, כולל קבצים שהועלו וגרסאות. נספר במגבלת האחסון של התוכנית.',
  'Storage used by active function and site deployment artifacts. Deployment files count toward your plan storage limit.':
    'אחסון בשימוש על ידי פריסות פעילות של פונקציות ואתרים. קובצי פריסה נספרים במגבלת האחסון של התוכנית.',
  'Storage used by function and site build artifacts and caches. Build files count toward your plan storage limit.':
    'אחסון בשימוש על ידי תוצרי בנייה ומטמונים של פונקציות ואתרים. קובצי בנייה נספרים במגבלת האחסון של התוכנית.',
  'Unique origin images transformed during the selected period. Each origin image is billed once, regardless of how many variants you generate from it.':
    'תמונות מקור ייחודיות שעברו טרנספורמציה במהלך התקופה שנבחרה. כל תמונת מקור מחויבת פעם אחת, ללא קשר למספר הווריאציות שנוצרות ממנה.',
  'Peak concurrent WebSocket connections during the selected period. Each open client connection counts toward your plan limit.':
    'שיא חיבורי WebSocket מקבילים במהלך התקופה שנבחרה. כל חיבור לקוח פתוח נספר במגבלת התוכנית.',
  'Messages sent through the Realtime service during the selected period. Includes server events delivered to subscribed clients.':
    'הודעות שנשלחו דרך שירות ה-Realtime במהלך התקופה שנבחרה. כולל אירועי שרת שנמסרו ללקוחות רשומים.', // pragma: allowlist secret
  'Inbound and outbound data transferred through Realtime WebSocket connections during the selected period.':
    'נתונים נכנסים ויוצאים שהועברו דרך חיבורי WebSocket של Realtime במהלך התקופה שנבחרה.',
  'Messages sent across all channels (push, email, SMS) during the selected period. Each delivery to an end-user target counts as one message.':
    'הודעות שנשלחו בכל הערוצים (push, אימייל, SMS) במהלך התקופה שנבחרה. כל מסירה ליעד משתמש קצה נספרת כהודעה אחת.', // pragma: allowlist secret
  'Messaging topics in your project. Topics group subscribers for broadcast and targeted notifications.':
    'נושאי הודעות בפרויקט. נושאים מקבצים מנויים לצורך שידור והתראות ממוקדות.',
  'SMS messages sent during the selected period. Each SMS segment delivered to a phone target counts as one message.':
    'הודעות SMS שנשלחו במהלך התקופה שנבחרה. כל מקטע SMS שנמסר ליעד טלפון נספר כהודעה אחת.', // pragma: allowlist secret
  '24h': '24 שעות',
  '30d': '30 יום',
  '90d': '90 יום',
  'Delivery rate': 'שיעור מסירה',
  Deliveries: 'מסירות',
  'No messages sent yet': 'עדיין לא נשלחו הודעות',
  "Couldn't load sent messages": 'לא ניתן היה לטעון הודעות שנשלחו',
  'No failed deliveries': 'אין מסירות שנכשלו',
  "Couldn't load failed deliveries": 'לא ניתן היה לטעון מסירות שנכשלו',
  "Couldn't load deliveries": 'לא ניתן היה לטעון מסירות',
  'View providers': 'צפייה בספקים',
  'No provider sent anything in the last 24 hours':
    'אף ספק לא שלח הודעות ב-24 השעות האחרונות',
  'Recent messages': 'הודעות אחרונות',
  'Last 24 hours, all {service} providers':
    '24 השעות האחרונות, כל ספקי {service}',
  'Failed messages': 'הודעות שנכשלו',
  'Top messages': 'ההודעות המובילות',
  'Deliveries that did not reach their target during the selected period, such as a provider error, an invalid address or an expired push token.':
    'מסירות שלא הגיעו ליעדן במהלך התקופה שנבחרה, למשל בגלל שגיאת ספק, כתובת לא תקינה או טוקן push שפג תוקפו.',
  Sending: 'בשליחה',
  'so far': 'עד כה',
  'Scheduled delivery': 'שליחה מתוזמנת',
  'This message goes out on {date}.': 'ההודעה תישלח ב-{date}.',
  'This message is scheduled.': 'ההודעה מתוזמנת.',
  'Reschedule it, or cancel to turn it back into a draft.':
    'אפשר לתזמן אותה מחדש, או לבטל את התזמון כדי להחזיר אותה לטיוטה.',
  'What the providers returned for the deliveries that failed.':
    'השגיאות שהספקים החזירו עבור המסירות שנכשלו.',
  'Waiting for the first deliveries': 'ממתינים למסירות הראשונות',
  'No deliveries recorded for this message': 'לא נרשמו מסירות עבור ההודעה הזו',
  'Past usage retention': 'מעבר לתקופת שמירת נתוני השימוש',
  'This message was sent more than {days} days ago, longer than your plan keeps usage.':
    'ההודעה נשלחה לפני יותר מ-{days} ימים, מעבר לתקופה שבה התוכנית שלכם שומרת נתוני שימוש.',
  '{from} to {to}': '{from} עד {to}',
  'Per minute': 'לפי דקה',
  'Per 15 minutes': 'לפי 15 דקות',
  'Per hour': 'לפי שעה',
  'Per day': 'לפי יום',
  'Push notification': 'התראת push',
  'No subject': 'ללא נושא',
  'No title': 'ללא כותרת',
  CC: 'עותק',
  BCC: 'עותק מוסתר',
  HTML: 'HTML',
  'Plain text': 'טקסט פשוט',
  'Custom data': 'נתונים מותאמים אישית',
  'Data only': 'נתונים בלבד',
  'Data-only push': 'התראת push עם נתונים בלבד',
  "Devices don't show a notification for this push. Your app receives the custom data below and handles it.":
    'המכשירים לא מציגים התראה עבור ההודעה הזו. האפליקציה שלכם מקבלת את הנתונים המותאמים אישית שלמטה ומטפלת בהם.',
  'Content available': 'Content available',
  '1 character': 'תו אחד',
  '{count} characters': '{count} תווים',
  'No recipients': 'אין נמענים',
  'This message has no topics, users or targets.':
    'להודעה הזו אין נושאים, משתמשים או יעדים.',
  '1 topic': 'נושא אחד',
  '{count} topics': '{count} נושאים',
  '1 user': 'משתמש אחד',
  '{count} users': '{count} משתמשים',
  '1 target': 'יעד אחד',
  '{count} targets': '{count} יעדים',
  '1 subscriber': 'מנוי אחד',
  '{count} subscribers': '{count} מנויים',
  'No provider data': 'אין נתוני ספקים',
  'Push device': 'מכשיר push',
  Subscribed: 'מועד ההרשמה',
  'Messages that reached the most targets during the selected period.':
    'ההודעות שהגיעו למספר הגדול ביותר של יעדים במהלך התקופה שנבחרה.',
  'Deliveries per channel during the selected period, with the share that reached their target.':
    'מסירות לפי ערוץ במהלך התקופה שנבחרה, כולל השיעור שהגיע ליעדו.',
  'Deliveries per provider service during the selected period. Providers of the same service are counted together.':
    'מסירות לפי שירות ספק במהלך התקופה שנבחרה. ספקים של אותו שירות נספרים יחד.',
  'Email addresses, phone numbers and push devices your users have registered as messaging targets.':
    'כתובות אימייל, מספרי טלפון ומכשירי push שהמשתמשים שלכם רשמו כיעדי הודעות.',
  'Webhook events successfully delivered during the selected period. Each HTTP request sent to your endpoint counts as one event.':
    'אירועי webhook שנמסרו בהצלחה במהלך התקופה שנבחרה. כל בקשת HTTP שנשלחה לנקודת הקצה שלכם נספרת כאירוע אחד.',
  'Webhook delivery failures during the selected period. Failed attempts include non-2xx responses and connection errors.':
    'כשלי מסירת webhook במהלך התקופה שנבחרה. ניסיונות שנכשלו כוללים תגובות שאינן 2xx ושגיאות חיבור.',
  'Webhooks configured in your project. Each webhook subscribes to one or more Appwrite events.':
    'ה-webhooks שהוגדרו בפרויקט. כל webhook רשום לאירוע אחד או יותר של Appwrite.', // pragma: allowlist secret
  'Function and site executions during the selected period. Each HTTP trigger, schedule run, event invocation, or site request counts as one execution.':
    'הרצות פונקציות ואתרים במהלך התקופה שנבחרה. כל טריגר HTTP, ריצה מתוזמנת, הפעלת אירוע או בקשת אתר נספרים כהרצה אחת.',
  'Compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to functions and sites multiplied by execution, request handling, and build duration.':
    "זמן חישוב במהלך התקופה שנבחרה, נמדד בג'יגה-בייט-שעות (GBH). זיכרון שהוקצה לפונקציות ולאתרים כפול משך ההרצה, הטיפול בבקשות והבנייה.",
  'Function executions during the selected period. Each HTTP trigger, schedule run, or event invocation counts as one execution.':
    'הרצות פונקציות במהלך התקופה שנבחרה. כל טריגר HTTP, ריצה מתוזמנת או הפעלת אירוע נספרים כהרצה אחת.',
  'Site executions during the selected period. Each HTTP request served by your site counts toward execution usage.':
    'הרצות אתרים במהלך התקופה שנבחרה. כל בקשת HTTP שהאתר שלכם משרת נספרת בשימוש בהרצות.',
  'Function compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to functions multiplied by execution and build duration.':
    "זמן חישוב של פונקציות במהלך התקופה שנבחרה, נמדד בג'יגה-בייט-שעות (GBH). זיכרון שהוקצה לפונקציות כפול משך ההרצה והבנייה.",
  'Site compute time during the selected period, measured in gigabyte-hours (GBH). Memory allocated to sites multiplied by request handling and build duration.':
    "זמן חישוב של אתרים במהלך התקופה שנבחרה, נמדד בג'יגה-בייט-שעות (GBH). זיכרון שהוקצה לאתרים כפול משך הטיפול בבקשות והבנייה.",
  'Video encoding GB-hours': 'GB-hours של קידוד וידאו',
  'Video encoding compute during the selected period, measured in gigabyte-hours (GBH). Encoder memory multiplied by encode duration. Included in GB-hours.':
    "זמן חישוב של קידוד וידאו במהלך התקופה שנבחרה, נמדד בג'יגה-בייט-שעות (GBH). זיכרון המקודד כפול משך הקידוד. נכלל ב-GB-hours.",
  'Storage used by video renditions, captions, and thumbnail timelines. Counts toward your plan storage limit.':
    'אחסון שמשמש גרסאות קידוד של וידאו, כתוביות וצירי תמונות ממוזערות. נספר במגבלת האחסון של התוכנית.',
  'Top storage buckets': 'באקטי האחסון המובילים',
  'Top buckets by origin images': 'באקטים מובילים לפי תמונות מקור',
  'Top executed functions': 'הפונקציות המורצות ביותר',
  'Top executed sites': 'האתרים המורצים ביותר',
  'Top function compute consumers': 'צרכני חישוב הפונקציות המובילים',
  'Top site compute consumers': 'צרכני חישוב האתרים המובילים',
  'Total inbound and outbound network traffic during the selected period. Includes API responses, file transfers, and function I/O.':
    'סך תעבורת הרשת הנכנסת והיוצאת במהלך התקופה שנבחרה. כולל תגובות API, העברות קבצים וקלט/פלט של פונקציות.',
  'Total API requests during the selected period. Each call to your project endpoint counts as one request.':
    'סך בקשות ה-API במהלך התקופה שנבחרה. כל קריאה לנקודת הקצה של הפרויקט נספרת כבקשה אחת.',
  Paths: 'נתיבים',
  'HTTP methods': 'מתודות HTTP',
  'Status codes': 'קודי סטטוס',
  Services: 'שירותים',
  Hostnames: 'שמות מארח',
  'IP addresses': 'כתובות IP',
  'Operating systems': 'מערכות הפעלה',
  'Client types': 'סוגי לקוח',
  Clients: 'לקוחות',
  Resources: 'משאבים',
  'Resource types': 'סוגי משאבים',
  'Resource ID': 'מזהה משאב',
  'Resource breakdown dimension': 'ממד פילוח משאבים',
  'Bandwidth (MB)': 'רוחב פס (MB)',
  'Messages/min': 'הודעות לדקה', // pragma: allowlist secret
  'API endpoint paths with the highest request volume.':
    'נתיבי נקודות קצה של API עם נפח הבקשות הגבוה ביותר.',
  'Request volume grouped by HTTP method.': 'נפח בקשות מקובץ לפי מתודת HTTP.',
  'Request volume grouped by HTTP response status.':
    'נפח בקשות מקובץ לפי סטטוס תגובת HTTP.',
  'Request volume grouped by Appwrite service segment.':
    'נפח בקשות מקובץ לפי מקטע שירות של Appwrite.', // pragma: allowlist secret
  'Request volume grouped by caller country.':
    'נפח בקשות מקובץ לפי מדינת המקור.',
  'Request volume grouped by caller city.': 'נפח בקשות מקובץ לפי עיר המקור.',
  'Request volume grouped by caller internet service provider.':
    'נפח בקשות מקובץ לפי ספק האינטרנט של המקור.',
  'Request volume grouped by caller autonomous system number.':
    'נפח בקשות מקובץ לפי מספר מערכת אוטונומית של המקור.',
  'Request volume grouped by caller autonomous system organization.':
    'נפח בקשות מקובץ לפי ארגון המערכת האוטונומית של המקור.',
  'Request volume grouped by caller connection type.':
    'נפח בקשות מקובץ לפי סוג החיבור של המקור.',
  'Request volume grouped by caller connection usage type.':
    'נפח בקשות מקובץ לפי סוג השימוש בחיבור של המקור.',
  'Request volume grouped by caller connection organization.':
    'נפח בקשות מקובץ לפי ארגון החיבור של המקור.',
  'Request volume grouped by caller hostname.':
    'נפח בקשות מקובץ לפי שם המארח של המקור.',
  'Request volume grouped by caller IP address.':
    'נפח בקשות מקובץ לפי כתובת IP של המקור.',
  'Request volume grouped by client operating system.':
    'נפח בקשות מקובץ לפי מערכת ההפעלה של הלקוח.',
  'Request volume grouped by client type.': 'נפח בקשות מקובץ לפי סוג הלקוח.',
  'Request volume grouped by client name.': 'נפח בקשות מקובץ לפי שם הלקוח.',
  'Request volume grouped by device classification.':
    'נפח בקשות מקובץ לפי סיווג המכשיר.',
  'Request volume grouped by SDK and version.':
    'נפח בקשות מקובץ לפי SDK וגרסה.',
  'Request volume grouped by resource ID.': 'נפח בקשות מקובץ לפי מזהה משאב.',
  'Request volume grouped by resource type.': 'נפח בקשות מקובץ לפי סוג משאב.',
  'Endpoint paths with the highest bandwidth consumption.':
    'נתיבי נקודות קצה עם צריכת רוחב הפס הגבוהה ביותר.',
  'Bandwidth grouped by HTTP method.': 'רוחב פס מקובץ לפי מתודת HTTP.',
  'Bandwidth grouped by HTTP response status.':
    'רוחב פס מקובץ לפי סטטוס תגובת HTTP.',
  'Bandwidth grouped by Appwrite service segment.':
    'רוחב פס מקובץ לפי מקטע שירות של Appwrite.', // pragma: allowlist secret
  'Bandwidth grouped by caller country.': 'רוחב פס מקובץ לפי מדינת המקור.',
  'Bandwidth grouped by caller city.': 'רוחב פס מקובץ לפי עיר המקור.',
  'Bandwidth grouped by caller internet service provider.':
    'רוחב פס מקובץ לפי ספק האינטרנט של המקור.',
  'Bandwidth grouped by caller autonomous system number.':
    'רוחב פס מקובץ לפי מספר מערכת אוטונומית של המקור.',
  'Bandwidth grouped by caller autonomous system organization.':
    'רוחב פס מקובץ לפי ארגון המערכת האוטונומית של המקור.',
  'Bandwidth grouped by caller connection type.':
    'רוחב פס מקובץ לפי סוג החיבור של המקור.',
  'Bandwidth grouped by caller connection usage type.':
    'רוחב פס מקובץ לפי סוג השימוש בחיבור של המקור.',
  'Bandwidth grouped by caller connection organization.':
    'רוחב פס מקובץ לפי ארגון החיבור של המקור.',
  'Bandwidth grouped by caller hostname.':
    'רוחב פס מקובץ לפי שם המארח של המקור.',
  'Bandwidth grouped by caller IP address.':
    'רוחב פס מקובץ לפי כתובת IP של המקור.',
  'Bandwidth grouped by client operating system.':
    'רוחב פס מקובץ לפי מערכת ההפעלה של הלקוח.',
  'Bandwidth grouped by client type.': 'רוחב פס מקובץ לפי סוג הלקוח.',
  'Bandwidth grouped by client name.': 'רוחב פס מקובץ לפי שם הלקוח.',
  'Bandwidth grouped by device classification.':
    'רוחב פס מקובץ לפי סיווג המכשיר.',
  'Bandwidth grouped by SDK and version.': 'רוחב פס מקובץ לפי SDK וגרסה.',
  'Bandwidth grouped by resource ID.': 'רוחב פס מקובץ לפי מזהה משאב.',
  'Bandwidth grouped by resource type.': 'רוחב פס מקובץ לפי סוג משאב.',
  SDK: 'SDK',
  'SDK version': 'גרסת SDK',
  'Caller city': 'עיר מקור',
  'AS number': 'מספר AS',
  'AS organization': 'ארגון AS',
  'Connection usage type': 'סוג שימוש בחיבור',
  'Connection organization': 'ארגון חיבור',
  ISPs: 'ספקי ISP',
  'AS numbers': 'מספרי AS',
  'AS organizations': 'ארגוני AS',
  'Connection types': 'סוגי חיבור',
  'Connection usage types': 'סוגי שימוש בחיבור',
  'Connection organizations': 'ארגוני חיבור',
  'API paths': 'נתיבי API',
  'Operations grouped by database.': 'פעולות מקובצות לפי מסד נתונים.',
  'Operations grouped by resource.': 'פעולות מקובצות לפי משאב.',
  'Operations grouped by caller IP address.':
    'פעולות מקובצות לפי כתובת IP של המקור.',
  'Operations grouped by Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).':
    'פעולות מקובצות לפי Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).', // pragma: allowlist secret
  'API endpoint paths driving database operations.':
    'נתיבי נקודות קצה של API שמניעים פעולות מסד נתונים.',
  'API endpoint paths with the highest operation volume.':
    'נתיבי נקודות קצה של API עם נפח הפעולות הגבוה ביותר.',
  'Operations grouped by HTTP method.': 'פעולות מקובצות לפי מתודת HTTP.',
  'Reads breakdown': 'פירוט קריאות',
  'Writes breakdown': 'פירוט כתיבות',
  'Operations grouped by Appwrite database API (TablesDB, DocumentsDB, VectorsDB).':
    'פעולות מקובצות לפי Appwrite database API (TablesDB, DocumentsDB, VectorsDB).', // pragma: allowlist secret
  'Operations grouped by caller country.': 'פעולות מקובצות לפי מדינת המקור.',
  'Operations grouped by database or table.':
    'פעולות מקובצות לפי מסד נתונים או טבלה.',
  'Top databases and tables by operation volume. Click a row to filter the charts.':
    'מסדי הנתונים והטבלאות עם נפח הפעולות הגבוה ביותר. לחצו על שורה כדי לסנן את התרשימים.',
  'Top databases by operation volume. Click a row to filter the charts.':
    'מסדי הנתונים עם נפח הפעולות הגבוה ביותר. לחצו על שורה כדי לסנן את התרשימים.',
  'Top tables by operation volume. Click a row to filter the charts.':
    'הטבלאות עם נפח הפעולות הגבוה ביותר. לחצו על שורה כדי לסנן את התרשימים.',
  'Share of operations on databases versus tables (collections).':
    'חלק הפעולות על מסדי נתונים לעומת טבלאות (אוספים).',
  'Operations by HTTP method. For writes, this separates creates, updates, and deletes.':
    'פעולות לפי מתודת HTTP. בכתיבות, זה מפריד בין יצירות, עדכונים ומחיקות.',
  'API endpoint paths driving the most database operations.':
    'נתיבי נקודות קצה של API שמניעים הכי הרבה פעולות מסד נתונים.',
  'Operations by Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).':
    'פעולות לפי Appwrite database API (TablesDB, DocumentsDB, VectorsDB, legacy).', // pragma: allowlist secret
  'Caller IP addresses with the highest operation volume.':
    'כתובות IP של מקור עם נפח הפעולות הגבוה ביותר.',
  Products: 'מוצרים',
  Avatars: 'אווטארים',
  avatars: 'אווטארים',
  'API request volume and breakdowns across paths, methods, status codes, and client attributes.':
    'נפח בקשות API ופילוחים לפי נתיבים, מתודות, קודי סטטוס ומאפייני לקוח.',
  'Network bandwidth consumption with breakdowns across paths, services, and client attributes.':
    'צריכת רוחב פס ברשת עם פילוחים לפי נתיבים, שירותים ומאפייני לקוח.',
  'Database operations including reads, writes, and resource counts.':
    'פעולות מסד נתונים כולל קריאות, כתיבות וספירת משאבים.',
  'WebSocket connections, messages sent, and bandwidth for live data synchronization.':
    'חיבורי WebSocket, הודעות שנשלחו ורוחב פס לסנכרון נתונים בזמן אמת.', // pragma: allowlist secret
  'Authentication metrics including daily, weekly and monthly active users, phone OTP usage, and sign-up activity.':
    'מדדי אימות כולל משתמשים פעילים יומיים, שבועיים וחודשיים, שימוש ב-OTP בטלפון ופעילות הרשמה.',
  'Combined function and site executions plus compute time across your project.':
    'הרצות משולבות של פונקציות ואתרים וכן זמן חישוב בכל הפרויקט.',
  'Function executions and compute time during the selected period.':
    'הרצות פונקציות וזמן חישוב במהלך התקופה שנבחרה.',
  'Site executions and compute time during the selected period.':
    'הרצות אתרים וזמן חישוב במהלך התקופה שנבחרה.',
  'Avatars API usage for webpage screenshots and other generated assets.':
    'שימוש ב-Avatars API לצילומי מסך של דפי אינטרנט ונכסים מיוצרים נוספים.',
  'Push notifications, emails, and SMS messages sent through the messaging service.':
    'התראות push, אימיילים והודעות SMS שנשלחו דרך שירות ההודעות.', // pragma: allowlist secret
  'Webhook event deliveries and configured endpoints for Appwrite event notifications.':
    'מסירות אירועי webhook ונקודות קצה מוגדרות להתראות על אירועי Appwrite.', // pragma: allowlist secret
  'File, deployment, and build storage usage, plus billable image transformations.':
    'שימוש באחסון קבצים, פריסות ובניות, וכן טרנספורמציות תמונה בחיוב.',
  'Function Executions': 'הרצות פונקציות',
  'GB-Hours': 'GB-Hours',
  'Monthly Active Users': 'משתמשים פעילים חודשיים',
  'OTP Attempts': 'ניסיונות OTP',
  'Database Reads': 'קריאות ממסד הנתונים',
  'Database Writes': 'כתיבות למסד הנתונים',
  'Total Documents': 'סך הכול מסמכים',
  'Storage Used': 'אחסון בשימוש',
  'File Operations': 'פעולות קבצים',
  'Bandwidth Egress': 'רוחב פס יוצא',
  'Bandwidth Ingress': 'רוחב פס נכנס',
  'Messages Sent': 'הודעות שנשלחו', // pragma: allowlist secret
  'SMS Messages': 'הודעות SMS', // pragma: allowlist secret
  'Screenshots Generated': 'צילומי מסך שנוצרו',
  'Events Sent': 'אירועים שנשלחו',
  'Events Failed': 'אירועים שנכשלו',
  'Function executions and compute resources consumed by your serverless functions.':
    'הרצות פונקציות ומשאבי חישוב שנצרכו על ידי הפונקציות ללא שרת שלכם.',
  'Total number of function invocations during this billing cycle. Each time a function is triggered (via HTTP, schedule, or event), it counts as one execution. Executions beyond your plan limit are billed at $0.50 per 1,000 executions.':
    'סך ההרצות במחזור החיוב הנוכחי. בכל פעם שפונקציה מופעלת (דרך HTTP, תזמון או אירוע), היא נספרת כהרצה אחת. הרצות מעבר למגבלת התוכנית מחויבות ב-$0.50 לכל 1,000 הרצות.',
  'Compute time measured in gigabyte-hours. This represents the memory allocated to your functions multiplied by execution duration. A function using 512MB for 2 hours consumes 1 GB-hour. Additional GB-hours are billed at $0.15 per GB-hour.':
    "זמן חישוב הנמדד בג'יגה-בייט-שעות. מייצג את הזיכרון שהוקצה לפונקציות כפול משך ההרצה. פונקציה המשתמשת ב-512MB במשך שעתיים צורכת 1 GB-hour. GB-hours נוספים מחויבים ב-$0.15 לכל GB-hour.",
  'Authentication metrics including active users, OTP usage, and sign-up activity.':
    'מדדי אימות כולל משתמשים פעילים, שימוש ב-OTP ופעילות הרשמה.',
  'Unique users who have authenticated at least once during the billing cycle. This includes all authentication methods (email, OAuth, phone, etc.). MAU beyond your plan limit are billed at $0.02 per user.':
    'משתמשים ייחודיים שהתחברו לפחות פעם אחת במהלך מחזור החיוב. כולל את כל שיטות האימות (אימייל, OAuth, טלפון ועוד). MAU מעבר למגבלת התוכנית מחויבים ב-$0.02 למשתמש.',
  'One-time password verification attempts via SMS or email. Each OTP sent counts toward this limit. Additional OTP messages are billed at $0.05 per message for email and $0.10 for SMS.':
    'ניסיונות אימות סיסמה חד-פעמית ב-SMS או באימייל. כל OTP שנשלח נספר במגבלה זו. הודעות OTP נוספות מחויבות ב-$0.05 להודעת אימייל וב-$0.10 ל-SMS.', // pragma: allowlist secret
  'New user registrations during this billing cycle. This metric helps you track user growth and onboarding patterns. Sign-ups are not directly limited but contribute to your MAU count.':
    'הרשמות משתמשים חדשים במחזור החיוב הנוכחי. מדד זה עוזר לעקוב אחר צמיחת משתמשים ודפוסי קליטה. הרשמות אינן מוגבלות ישירות אך תורמות לספירת ה-MAU.',
  'Total document read operations across all databases. Each query that retrieves documents counts as reads (one per document returned). Reads beyond your plan limit are billed at $0.30 per 1,000,000 reads.':
    'סך פעולות קריאת מסמכים בכל מסדי הנתונים. כל שאילתה שמאחזרת מסמכים נספרת כקריאות (אחת לכל מסמך שהוחזר). קריאות מעבר למגבלת התוכנית מחויבות ב-$0.30 לכל 1,000,000 קריאות.',
  'Total document write operations (create, update, delete) across all databases. Each mutation counts as one write. Writes beyond your plan limit are billed at $1.00 per 1,000,000 writes.':
    'סך פעולות כתיבת מסמכים (יצירה, עדכון, מחיקה) בכל מסדי הנתונים. כל שינוי נספר ככתיבה אחת. כתיבות מעבר למגבלת התוכנית מחויבות ב-$1.00 לכל 1,000,000 כתיבות.',
  'Total number of collections (tables) across all databases. Collections define your data schema and indexes. Additional collections beyond your plan limit require a plan upgrade.':
    'סך האוספים (טבלאות) בכל מסדי הנתונים. אוספים מגדירים את סכימת הנתונים והאינדקסים. אוספים נוספים מעבר למגבלת התוכנית דורשים שדרוג תוכנית.',
  'Total number of documents stored across all collections. This represents your data volume. Document storage is not directly limited but contributes to your storage usage.':
    'סך המסמכים המאוחסנים בכל האוספים. מייצג את נפח הנתונים שלכם. אחסון מסמכים אינו מוגבל ישירות אך תורם לשימוש באחסון.',
  'File storage usage and operations for your storage buckets.':
    'שימוש באחסון קבצים ופעולות עבור באקטי האחסון שלכם.',
  'Total bytes stored across all buckets. This includes all uploaded files and their versions. Storage beyond your plan limit is billed at $0.03 per GB per month.':
    'סך הבייטים המאוחסנים בכל הבאקטים. כולל את כל הקבצים שהועלו וגרסאותיהם. אחסון מעבר למגבלת התוכנית מחויב ב-$0.03 ל-GB לחודש.',
  'Total file operations including uploads, downloads, and deletions. Each API call to the storage service counts as one operation. Additional operations are billed at $0.10 per 10,000 operations.':
    'סך פעולות הקבצים כולל העלאות, הורדות ומחיקות. כל קריאת API לשירות האחסון נספרת כפעולה אחת. פעולות נוספות מחויבות ב-$0.10 לכל 10,000 פעולות.',
  'Network bandwidth consumption for API requests and file transfers.':
    'צריכת רוחב פס ברשת עבור בקשות API והעברות קבצים.',
  'Data transferred out from Appwrite to your users. This includes API responses, file downloads, and function outputs. Egress beyond your plan limit is billed at $0.09 per GB.':
    'נתונים שהועברו החוצה מ-Appwrite למשתמשים שלכם. כולל תגובות API, הורדות קבצים ופלט פונקציות. תעבורה יוצאת מעבר למגבלת התוכנית מחויבת ב-$0.09 ל-GB.', // pragma: allowlist secret
  'Data transferred into Appwrite from your users. This includes API requests, file uploads, and function inputs. Ingress is typically unlimited and not billed separately.':
    'נתונים שהועברו אל Appwrite מהמשתמשים שלכם. כולל בקשות API, העלאות קבצים וקלט פונקציות. תעבורה נכנסת בדרך כלל אינה מוגבלת ואינה מחויבת בנפרד.', // pragma: allowlist secret
  'WebSocket connections for real-time data synchronization.':
    'חיבורי WebSocket לסנכרון נתונים בזמן אמת.',
  'Peak number of simultaneous WebSocket connections. This represents users actively subscribed to real-time updates. Connections beyond your plan limit may be queued or rejected.':
    'שיא מספר חיבורי ה-WebSocket הבו-זמניים. מייצג משתמשים הרשומים באופן פעיל לעדכונים בזמן אמת. חיבורים מעבר למגבלת התוכנית עשויים להמתין בתור או להידחות.',
  'Total messages sent across all channels (push, email, SMS). Each notification or message counts toward this limit. Additional messages are billed based on the channel type.':
    'סך ההודעות שנשלחו בכל הערוצים (push, אימייל, SMS). כל התראה או הודעה נספרת במגבלה זו. הודעות נוספות מחויבות לפי סוג הערוץ.', // pragma: allowlist secret
  'Number of messaging topics for organizing subscribers. Topics allow you to group users for targeted notifications. Additional topics beyond your plan limit require a plan upgrade.':
    'מספר נושאי ההודעות לארגון מנויים. נושאים מאפשרים לקבץ משתמשים להתראות ממוקדות. נושאים נוספים מעבר למגבלת התוכנית דורשים שדרוג תוכנית.',
  'SMS messages sent for authentication or notifications. SMS is billed separately at carrier rates. Each SMS segment (160 characters) counts as one message.':
    'הודעות SMS שנשלחו לאימות או להתראות. SMS מחויב בנפרד לפי תעריפי המפעיל. כל מקטע SMS (160 תווים) נספר כהודעה אחת.', // pragma: allowlist secret
  'Webpage screenshots captured through the Avatars Screenshots API. Each successful request counts toward your monthly plan limit. Additional screenshots are billed per capture on paid plans.':
    'צילומי מסך של דפי אינטרנט שנלכדו דרך ה-Avatars Screenshots API. כל בקשה מוצלחת נספרת במגבלת התוכנית החודשית. צילומי מסך נוספים מחויבים לפי לכידה בתוכניות בתשלום.',
  'Webhook events successfully delivered to your endpoints. Each HTTP request sent counts as one event.':
    'אירועי webhook שנמסרו בהצלחה לנקודות הקצה שלכם. כל בקשת HTTP שנשלחה נספרת כאירוע אחד.',
  'Webhook delivery failures including non-2xx responses and connection errors.':
    'כשלי מסירת webhook כולל תגובות שאינן 2xx ושגיאות חיבור.',
  'Number of webhooks configured in your project. Each webhook can subscribe to multiple Appwrite events.':
    'מספר ה-webhooks שהוגדרו בפרויקט. כל webhook יכול להירשם למספר אירועי Appwrite.', // pragma: allowlist secret
  // Settings (domains, webhooks, migrations, SMTP, overview, git)
  '(Database name, Username, Password). Admin Secret is used for files.':
    '(שם מסד נתונים, שם משתמש, סיסמה). ה-Admin Secret משמש לקבצים.',
  '(Endpoint and API key). Use the': '(נקודת קצה ומפתח API). השתמשו במפתח',
  '(Host, Port, Username, Password) and': '(מארח, פורט, שם משתמש, סיסמה) וכן',
  '(Region, Subdomain, Admin Secret) and':
    '(אזור, תת-דומיין, Admin Secret) וכן',
  'A list of domain providers and their DNS settings is available':
    'רשימת ספקי דומיינים והגדרות ה-DNS שלהם זמינה',
  'API Endpoint': 'נקודת קצה של API',
  'API credentials': 'פרטי גישה ל-API',
  Access: 'גישה',
  Account: 'חשבון',
  'Actions for': 'פעולות עבור',
  'Add API domain': 'הוספת דומיין API',
  'Add a Git installation to your project so you can connect repositories later through your function or site settings.':
    'הוסיפו התקנת Git לפרויקט כדי שתוכלו לחבר repos בהמשך דרך הגדרות הפונקציה או האתר.',
  'Add a custom domain to serve your Appwrite API on your own domain':
    'הוסיפו דומיין מותאם אישית כדי להגיש את ה-API של Appwrite מהדומיין שלכם', // pragma: allowlist secret
  'Add an installation to connect repositories': 'הוסיפו התקנה כדי לחבר repos',
  'Add installation': 'הוספת התקנה',
  'Add the following nameservers on your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.':
    'הוסיפו את שרתי השמות הבאים אצל ספק ה-DNS שלכם. שימו לב ששינויי DNS עשויים להימשך עד 48 שעות עד שיופצו במלואם.',
  'Add the following record(s) to your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.':
    'הוסיפו את הרשומות הבאות אצל ספק ה-DNS שלכם. שימו לב ששינויי DNS עשויים להימשך עד 48 שעות עד שיופצו במלואם.',
  'Adding...': 'מוסיף...',
  'Admin secret': 'Admin Secret',
  'All project protocols will be enabled.': 'כל הפרוטוקולים של הפרויקט יופעלו.',
  'All protocols for': 'כל הפרוטוקולים עבור',
  'All services for': 'כל השירותים עבור',
  'Are you sure you want to disable all protocols? This will disable client access over those protocols until they are re-enabled.':
    'האם אתם בטוחים שברצונכם להשבית את כל הפרוטוקולים? הדבר יחסום גישת לקוח דרך פרוטוקולים אלה עד שיופעלו מחדש.',
  'Are you sure you want to disconnect this git installation?':
    'האם אתם בטוחים שברצונכם לנתק את התקנת ה-Git הזו?',
  'Are you sure you want to disconnect this git installation? This will affect future deployments to the following sites and functions:':
    'האם אתם בטוחים שברצונכם לנתק את התקנת ה-Git הזו? הדבר ישפיע על פריסות עתידיות לאתרים ולפונקציות הבאים:',
  Authentication: 'אימות',
  'Before installing Git in a locally hosted Appwrite project, ensure your environment variables are configured.':
    'לפני התקנת Git בפרויקט Appwrite באירוח מקומי, ודאו שמשתני הסביבה שלכם מוגדרים.', // pragma: allowlist secret
  'Certificate verification (SSL/TLS)': 'אימות תעודה (SSL/TLS)',
  'Choose services you wish to enable or disable for the client API. When disabled, the services are not accessible to client SDKs but remain accessible to server SDKs.':
    'בחרו אילו שירותים להפעיל או להשבית עבור ה-API של הלקוח. כאשר שירות מושבת, הוא אינו נגיש ל-SDK של לקוח אך נשאר נגיש ל-SDK של שרת.',
  'Choose which resources to migrate. You do not need to keep the Console open; the migration continues in the background. After migrating, add platforms in Overview → Integrations → Platforms and set permissions on migrated resources.':
    'בחרו אילו משאבים להעביר. אין צורך להשאיר את הקונסולה פתוחה; המיגרציה ממשיכה ברקע. לאחר המיגרציה, הוסיפו פלטפורמות בסקירה → אינטגרציות → פלטפורמות והגדירו הרשאות למשאבים שהועברו.',
  Complete: 'הושלם',
  Configure: 'הגדרה',
  'Configure a custom SMTP server to send emails from your own domain. This allows you to customize email templates and prevents emails from being labeled as spam.':
    'הגדירו שרת SMTP מותאם אישית לשליחת אימיילים מהדומיין שלכם. כך תוכלו להתאים אישית תבניות אימייל ולמנוע סימון אימיילים כספאם.',
  'Configure security settings for your webhook':
    'הגדירו את הגדרות האבטחה של ה-webhook שלכם',
  'Connect to GitHub': 'התחברות ל-GitHub',
  'Connect to GitLab': 'התחברות ל-GitLab',
  'Connect with GitHub': 'התחברות עם GitHub',
  'Connect with GitLab': 'התחברות עם GitLab',
  'Add GitHub account': 'הוספת חשבון GitHub',
  'Add GitLab account': 'הוספת חשבון GitLab',
  'Switch Git Provider': 'החלפת ספק Git',
  'Consider the following before transferring your project:':
    'שימו לב לנקודות הבאות לפני העברת הפרויקט:',
  'Copy domain': 'העתקת דומיין',
  'Copy secret': 'העתקת הסוד',
  'Create webhook': 'יצירת webhook',
  'Custom SMTP is available on Appwrite Cloud Pro and higher plans.':
    'SMTP מותאם אישית זמין בתוכניות Appwrite Cloud Pro ומעלה.', // pragma: allowlist secret
  'Custom SMTP server': 'שרת SMTP מותאם אישית',
  'Custom domains': 'דומיינים מותאמים אישית',
  'DNS Records': 'רשומות DNS',
  'Database (optional)': 'מסד נתונים (אופציונלי)',
  'Database host': 'מארח מסד הנתונים',
  'Database settings': 'הגדרות מסד נתונים',
  Date: 'תאריך',
  'Defaults to subdomain': 'ברירת המחדל היא תת-הדומיין',
  'Delete Project': 'מחיקת פרויקט',
  'Delete domain': 'מחיקת דומיין',
  'Delete project': 'מחיקת פרויקט',
  'Delete webhook': 'מחיקת webhook',
  'Depending on your role in the target organization, your level of access may change after transfer.':
    'בהתאם לתפקידכם בארגון היעד, רמת הגישה שלכם עשויה להשתנות לאחר ההעברה.',
  Destination: 'יעד',
  'Disable all': 'השבתת הכול',
  'Disable all protocols': 'השבתת כל הפרוטוקולים',
  'Disconnect installation': 'ניתוק התקנה',
  'Domain added successfully': 'הדומיין נוסף בהצלחה',
  'Domain is required': 'נדרש דומיין',
  'Domain verification failed. Please check your domain settings or try again later.':
    'אימות הדומיין נכשל. בדקו את הגדרות הדומיין או נסו שוב מאוחר יותר.',
  'Domain verified successfully': 'הדומיין אומת בהצלחה',
  'Duplicate rows': 'שורות כפולות',
  'Enable all': 'הפעלת הכול',
  'Enable all protocols': 'הפעלת כל הפרוטוקולים',
  'Enable custom SMTP server': 'הפעלת שרת SMTP מותאם אישית',
  'Enable custom SMTP to send a test email.':
    'הפעילו SMTP מותאם אישית כדי לשלוח אימייל בדיקה.',
  Endpoint: 'נקודת קצה',
  'Enter a webhook URL.': 'הזינו כתובת URL של webhook.',
  'Enter a webhook name.': 'הזינו שם ל-webhook.',
  'Enter password': 'הזינו סיסמה',
  'Enter project name': 'הזינו שם פרויקט',
  'Enter the domain name you want to use for your API endpoint.':
    'הזינו את שם הדומיין שבו תרצו להשתמש עבור נקודת הקצה של ה-API.',
  'Enter the webhook name and URL': 'הזינו את שם ה-webhook ואת כתובת ה-URL',
  'Enter username': 'הזינו שם משתמש',
  'Enter webhook name': 'הזינו שם webhook',
  Fail: 'כשל',
  'Failed to create webhook': 'יצירת ה-webhook נכשלה',
  'Failed to delete domain': 'מחיקת הדומיין נכשלה',
  'Failed to delete project': 'מחיקת הפרויקט נכשלה',
  'Failed to delete webhook': 'מחיקת ה-webhook נכשלה',
  'Failed to disconnect installation': 'ניתוק ההתקנה נכשל',
  'Failed to load DNS instructions. Please try again.':
    'טעינת הוראות ה-DNS נכשלה. נסו שוב.',
  'The resource counts could not be loaded. You can still start the migration.':
    'לא ניתן היה לטעון את ספירת המשאבים. עדיין אפשר להתחיל את המיגרציה.',
  'Failed to load report': 'טעינת הדוח נכשלה',
  'Failed to retry verification': 'ניסיון האימות מחדש נכשל',
  'Failed to rotate secret': 'החלפת הסוד נכשלה',
  'Failed to send test email': 'שליחת אימייל הבדיקה נכשלה',
  'Failed to start migration': 'התחלת המיגרציה נכשלה',
  'Failed to update SMTP settings': 'עדכון הגדרות ה-SMTP נכשל',
  'Failed to update project name': 'עדכון שם הפרויקט נכשל',
  'Failed to update protocol': 'עדכון הפרוטוקול נכשל',
  'Failed to update protocols': 'עדכון הפרוטוקולים נכשל',
  'Failed to update service': 'עדכון השירות נכשל',
  'Failed to update services': 'עדכון השירותים נכשל',
  'Failed to update webhook': 'עדכון ה-webhook נכשל',
  'Features and usage': 'יכולות ושימוש',
  'Fill in sender name, sender email, server host, port, and password (for new setups) before sending a test email.':
    'מלאו שם שולח, אימייל שולח, מארח שרת, פורט וסיסמה (בהגדרה חדשה) לפני שליחת אימייל בדיקה.',
  'Find these in your NHost project:': 'ניתן למצוא אותם בפרויקט ה-NHost שלכם:',
  'Git installation has been successfully updated': 'התקנת ה-Git עודכנה בהצלחה',
  'Git installation has imported to your project':
    'התקנת ה-Git יובאה לפרויקט שלכם',
  'Global variables': 'משתנים גלובליים',
  'GraphQL API access for queries and mutations.':
    'גישת API של GraphQL לשאילתות ולמוטציות.',
  'Manage project variables': 'ניהול משתני פרויקט',
  'Import all deployments that are not currently active.':
    'ייבוא כל הפריסות שאינן פעילות כרגע.',
  'Import all environment variables.': 'ייבוא כל משתני הסביבה.',
  'Import all rows inside tables.': 'ייבוא כל השורות בטבלאות.',
  'Import all teams and the team memberships of your users.':
    'ייבוא כל הצוותים והחברויות בצוותים של המשתמשים שלכם.',
  'Import data': 'ייבוא נתונים',
  'Import data from another platform or export your project data':
    'ייבאו נתונים מפלטפורמה אחרת או ייצאו את נתוני הפרויקט שלכם',
  'Import from': 'ייבוא מ-',
  'Import from Appwrite Cloud. Enter the endpoint (with region), project ID, and a server API key with read scopes for the resources you want to migrate.':
    'ייבוא מ-Appwrite Cloud. הזינו את נקודת הקצה (כולל אזור), את מזהה הפרויקט ומפתח API של שרת עם הרשאות קריאה למשאבים שברצונכם להעביר.', // pragma: allowlist secret
  'Import from a self-hosted Appwrite instance. Enter the endpoint, project ID, and a server API key with read scopes for the resources you want to migrate.':
    'ייבוא ממופע Appwrite באירוח עצמי. הזינו את נקודת הקצה, את מזהה הפרויקט ומפתח API של שרת עם הרשאות קריאה למשאבים שברצונכם להעביר.', // pragma: allowlist secret
  'In Supabase:': 'ב-Supabase:',
  'Include environment variables': 'כולל משתני סביבה',
  'Include inactive deployments': 'כולל פריסות לא פעילות',
  'Include rows': 'כולל שורות',
  'Include teams': 'כולל צוותים',
  'Installing Git on a self-hosted instance': 'התקנת Git במופע באירוח עצמי',
  'Invalid format': 'פורמט לא תקין',
  'It will stop receiving events immediately. This action cannot be undone.':
    'הוא יפסיק לקבל אירועים באופן מיידי. לא ניתן לבטל פעולה זו.',
  'Last deployed:': 'פריסה אחרונה:',
  'Leave blank to keep the current password. Re-enter it when changing the host, port, or secure protocol.':
    'השאירו ריק כדי לשמור על הסיסמה הנוכחית. הזינו אותה מחדש בעת שינוי המארח, הפורט או הפרוטוקול המאובטח.',
  'Leave blank to keep existing': 'השאירו ריק כדי לשמור על הקיים',
  'Leave empty to auto-generate': 'השאירו ריק ליצירה אוטומטית',
  'Leave empty to clear the whole project':
    'השאירו ריק כדי לנקות את כל הפרויקט',
  'Leave empty to clear the whole collection':
    'השאירו ריק כדי לנקות את כל האוסף',
  'Leave empty to block all': 'השאירו ריק כדי לחסום הכל',
  'Enter project ID': 'הזינו מזהה פרויקט',
  'Leave this empty to rotate the webhook secret automatically, or enter a value to set a custom secret.':
    'השאירו ריק כדי להחליף את סוד ה-webhook באופן אוטומטי, או הזינו ערך כדי להגדיר סוד מותאם אישית.',
  'Loading organizations...': 'טוען ארגונים...',
  Locale: 'Locale',
  'Maximum recipients reached.': 'הגעתם למספר הנמענים המרבי.',
  'Members who are not part of the destination organization will lose access and must be invited to the new organization to regain access.':
    'חברים שאינם חלק מארגון היעד יאבדו גישה ויהיה צורך להזמין אותם לארגון החדש כדי לקבל גישה מחדש.',
  'Migration ID': 'מזהה מיגרציה',
  'Migration details': 'פרטי מיגרציה',
  'Migration errors': 'שגיאות מיגרציה',
  'Migration started': 'המיגרציה החלה',
  Migrations: 'מיגרציות',
  'Migrations are non-destructive. $createdAt and $updatedAt may be set to the migration date.':
    'מיגרציות אינן הרסניות. הערכים $createdAt ו-$updatedAt עשויים להיקבע לתאריך המיגרציה.',
  'Migrations import users, databases, and storage from an external platform into this project. Data is not deleted from the source.':
    'מיגרציות מייבאות משתמשים, מסדי נתונים ואחסון מפלטפורמה חיצונית אל הפרויקט הזה. הנתונים אינם נמחקים מהמקור.',
  'Move this project to another organization in your account. Ownership updates immediately; no data is imported.':
    'העבירו את הפרויקט לארגון אחר בחשבונכם. הבעלות מתעדכנת מיידית; לא מיובאים נתונים.',
  'Move to': 'העברה אל',
  'Name must be between 1 and': 'השם חייב להכיל בין 1 ל-',
  'No events selected': 'לא נבחרו אירועים',
  'No installation was added to the project yet':
    'עדיין לא נוספה התקנה לפרויקט',
  'No installations found': 'לא נמצאו התקנות',
  'No logs available': 'אין לוגים זמינים',
  'No migrations yet': 'אין מיגרציות עדיין',
  'No other organizations available': 'אין ארגונים אחרים זמינים',
  'No status data yet': 'אין עדיין נתוני סטטוס',
  'No webhooks yet': 'אין webhooks עדיין',
  'Only Firestore is supported; Realtime Database is not. OAuth users and functions are not migrated automatically.':
    'רק Firestore נתמך; Realtime Database אינו נתמך. משתמשי OAuth ופונקציות אינם מועברים אוטומטית.',
  'Optional. Email address where replies will be sent.':
    'אופציונלי. כתובת האימייל שאליה יישלחו תשובות.',
  Or: 'או',
  Organization: 'ארגון',
  Overwrite: 'דריסה',
  Owner: 'בעלים',
  'POST URL': 'כתובת POST',
  'Paste the full service account JSON object...':
    'הדביקו את אובייקט ה-JSON המלא של חשבון השירות...',
  Pending: 'ממתין',
  'Permanently delete this project and all associated data. This action cannot be undone.':
    'מחיקה לצמיתות של הפרויקט הזה וכל הנתונים המשויכים אליו. לא ניתן לבטל פעולה זו.',
  'Permanently delete this webhook. It will stop receiving events immediately. This action cannot be undone.':
    'מחיקה לצמיתות של ה-webhook הזה. הוא יפסיק לקבל אירועים באופן מיידי. לא ניתן לבטל פעולה זו.',
  'Please fill endpoint, project ID, and API key':
    'מלאו נקודת קצה, מזהה פרויקט ומפתח API',
  'Please fill required NHost fields': 'מלאו את שדות ה-NHost הנדרשים',
  'Please fill required Supabase fields': 'מלאו את שדות ה-Supabase הנדרשים',
  'Please paste the service account JSON': 'הדביקו את ה-JSON של חשבון השירות',
  'PostgreSQL-specific features are not migrated. OAuth users and functions are not migrated automatically.':
    'יכולות ייחודיות ל-PostgreSQL אינן מועברות. משתמשי OAuth ופונקציות אינם מועברים אוטומטית.',
  'Press Enter, Space, or comma to add each address. You can paste multiple addresses separated by commas or spaces. Up to':
    'הקישו Enter, רווח או פסיק כדי להוסיף כל כתובת. אפשר להדביק כמה כתובות מופרדות בפסיקים או ברווחים. עד',
  Progress: 'התקדמות',
  'Project Settings → API': 'Project Settings → API',
  'Project Settings → Database': 'Project Settings → Database',
  'Project name has been updated': 'שם הפרויקט עודכן',
  'Project not found': 'הפרויקט לא נמצא',
  'Project variables': 'משתני פרויקט',
  Protocol: 'פרוטוקול',
  'Protocol settings control access through REST, GraphQL, and WebSocket APIs independently from service-level access.':
    'הגדרות הפרוטוקול שולטות בגישה דרך ממשקי REST, GraphQL ו-WebSocket ללא תלות בגישה ברמת השירות.',
  Protocols: 'פרוטוקולים',
  'Realtime subscriptions over WebSocket connections.':
    'הרשמות Realtime דרך חיבורי WebSocket.',
  Recipients: 'נמענים',
  'Region:': 'אזור:',
  'Reply to': 'כתובת למענה',
  'Resolve migration issues': 'פתרון בעיות במיגרציה',
  'Retry domain verification for': 'ניסיון חוזר לאימות הדומיין עבור',
  'Retry verification': 'ניסיון אימות מחדש',
  'Rotate secret': 'החלפת סוד',
  'Rotate webhook secret': 'החלפת סוד ה-webhook',
  SMTP: 'SMTP',
  'SMTP server has been disabled.': 'שרת ה-SMTP הושבת.',
  'SMTP server has been enabled.': 'שרת ה-SMTP הופעל.',
  "SSL certificate is being issued. This usually takes a few minutes. If the logs ask for a DNS record, add it where your domain's DNS is managed.":
    'תעודת SSL בתהליך הנפקה. זה נמשך בדרך כלל כמה דקות. אם הלוגים מבקשים רשומת DNS, הוסיפו אותה במקום שבו מנוהל ה-DNS של הדומיין שלכם.',
  'Search domains...': 'חיפוש דומיינים...',
  'Search migrations...': 'חיפוש מיגרציות...',
  'Search webhooks...': 'חיפוש webhooks...',
  'Secure protocol': 'פרוטוקול מאובטח',
  'Select at least one event': 'בחרו לפחות אירוע אחד',
  'Select at least one resource': 'בחרו לפחות משאב אחד',
  'Select destination': 'בחירת יעד',
  'Select events that will trigger your webhook.':
    'בחרו אירועים שיפעילו את ה-webhook שלכם.',
  'Select protocol': 'בחירת פרוטוקול',
  'Select the events that will trigger your webhook':
    'בחרו את האירועים שיפעילו את ה-webhook שלכם',
  Send: 'שליחה',
  'Send test email': 'שליחת אימייל בדיקה',
  'Sender email': 'אימייל השולח',
  'Sender information': 'פרטי השולח',
  'Sender name': 'שם השולח',
  'Sending test email…': 'שולח אימייל בדיקה…',
  'Server API key with read scopes': 'מפתח API של שרת עם הרשאות קריאה',
  'Server API key with read scopes for users, databases, storage, etc. The source project must be reachable from the internet.':
    'מפתח API של שרת עם הרשאות קריאה למשתמשים, מסדי נתונים, אחסון ועוד. פרויקט המקור חייב להיות נגיש מהאינטרנט.',
  'Server configuration': 'הגדרות שרת',
  'Server host': 'מארח השרת',
  'Server port': 'פורט השרת',
  'Service account JSON': 'JSON של חשבון שירות',
  'Service account must be valid JSON': 'חשבון השירות חייב להיות JSON תקין',
  'Set an optional basic HTTP authentication username and password to protect your endpoint from unauthorized access.':
    'הגדירו שם משתמש וסיסמה אופציונליים לאימות HTTP בסיסי כדי להגן על נקודת הקצה שלכם מפני גישה לא מורשית.',
  'Set custom secret': 'הגדרת סוד מותאם אישית',
  'Set the environment variables or secret keys that will be passed to all Functions and Sites within your project.':
    'הגדירו את משתני הסביבה או מפתחות הסוד שיועברו לכל הפונקציות והאתרים בפרויקט שלכם.',
  'Set the events that will trigger your webhook. Maximum':
    'הגדירו את האירועים שיפעילו את ה-webhook שלכם. מקסימום',
  'Set up webhooks to receive real-time notifications about events in your project':
    'הגדירו webhooks כדי לקבל התראות בזמן אמת על אירועים בפרויקט שלכם',
  'Shared with all Functions and Sites in this project.':
    'משותפים לכל הפונקציות והאתרים בפרויקט הזה.',
  'Showing first': 'מוצגות',
  'Some PostgreSQL features are not migrated. OAuth users and functions are not migrated automatically.':
    'חלק מהיכולות של PostgreSQL אינן מועברות. משתמשי OAuth ופונקציות אינם מועברים אוטומטית.',
  'Some entities failed to migrate. Check status counts above.':
    'העברת חלק מהישויות נכשלה. בדקו את ספירות הסטטוס למעלה.',
  'Source project ID': 'מזהה פרויקט המקור',
  'Standard HTTP API requests from client SDKs.':
    'בקשות HTTP API סטנדרטיות מ-SDK של לקוח.',
  'Start migration': 'התחלת מיגרציה',
  'Starting...': 'מתחיל...',
  Subdomain: 'תת-דומיין',
  Summary: 'סיכום',
  'Supabase endpoint': 'נקודת קצה של Supabase',
  TablesDB: 'TablesDB',
  Embeddings: 'Embeddings',
  Teams: 'צוותים',
  'Test email sent to': 'אימייל בדיקה נשלח אל',
  'The target organization’s pricing plan may limit features or usage (e.g. executions, storage, or team size) for this project.':
    'תוכנית התמחור של ארגון היעד עשויה להגביל יכולות או שימוש (למשל הרצות, אחסון או גודל צוות) עבור הפרויקט הזה.',
  'This secret is only shown once after webhook creation or secret rotation.':
    'הסוד הזה מוצג פעם אחת בלבד לאחר יצירת ה-webhook או החלפת הסוד.',
  'This secret is only shown once after webhook creation or secret rotation. Copy it now.':
    'הסוד הזה מוצג פעם אחת בלבד לאחר יצירת ה-webhook או החלפת הסוד. העתיקו אותו עכשיו.',
  'Transfer between organizations': 'העברה בין ארגונים',
  'Transfer project': 'העברת פרויקט',
  'URL is required': 'נדרשת כתובת URL',
  'Update webhook': 'עדכון webhook',
  'Use a service account JSON key. In Firebase Console: Project Settings → Service Accounts → Create service account, then add keys and create a new JSON key. Required roles: Firebase Viewer (Database and Storage), Identity Toolkit Viewer (users).':
    'השתמשו במפתח JSON של חשבון שירות. ב-Firebase Console: Project Settings → Service Accounts → Create service account, ואז הוסיפו מפתחות וצרו מפתח JSON חדש. תפקידים נדרשים: Firebase Viewer (מסד נתונים ואחסון), Identity Toolkit Viewer (משתמשים).',
  'Used to validate incoming webhook payloads with the X-Appwrite-Webhook-Signature header.':
    'משמש לאימות תוכני webhook נכנסים באמצעות הכותרת X-Appwrite-Webhook-Signature.', // pragma: allowlist secret
  'Used to validate incoming webhook payloads.':
    'משמש לאימות תוכני webhook נכנסים.',
  Users: 'משתמשים',
  Verification: 'אימות',
  'Verify your SMTP configuration by sending a test email to one or more recipients.':
    'ודאו שתצורת ה-SMTP תקינה על ידי שליחת אימייל בדיקה לנמען אחד או יותר.',
  'View full list in Logs': 'צפייה ברשימה המלאה בלוגים',
  'Webhook ID': 'מזהה webhook',
  'Webhook created': 'ה-webhook נוצר',
  'Webhook created. Secret ready to copy.': 'ה-webhook נוצר. הסוד מוכן להעתקה.',
  'Webhook has been created': 'ה-webhook נוצר',
  'Webhook has been deleted': 'ה-webhook נמחק',
  'Webhook has been updated': 'ה-webhook עודכן',
  'Webhook secret': 'סוד ה-webhook',
  'Webhook secret rotated': 'סוד ה-webhook הוחלף',
  'Webhook secret rotated.': 'סוד ה-webhook הוחלף.',
  'Webhook secret updated.': 'סוד ה-webhook עודכן.',
  'When a row with an existing ID is encountered during import.':
    'כאשר במהלך הייבוא נמצאת שורה עם מזהה קיים.',
  'When enabled, all emails will be sent through your configured SMTP server.':
    'כאשר האפשרות מופעלת, כל האימיילים יישלחו דרך שרת ה-SMTP שהגדרתם.',
  'and all its databases, functions, and files? This action cannot be undone.':
    'ואת כל מסדי הנתונים, הפונקציות והקבצים שלו? לא ניתן לבטל פעולה זו.',
  characters: 'תווים',
  error: 'שגיאה',
  errors: 'שגיאות',
  'errors.': 'שגיאות.',
  'events allowed.': 'אירועים מותרים.',
  failed: 'נכשלו',
  global: 'גלובלי',
  'has been disconnected from this project': 'נותק מהפרויקט הזה',
  'has been transferred to': 'הועבר אל',
  'has been verified': 'אומת',
  'have been disabled.': 'הושבתו.',
  'have been enabled.': 'הופעלו.',
  here: 'כאן',
  installations: 'התקנות',
  item: 'פריט',
  'key for the API key.': 'בתור מפתח ה-API.',
  'protocol has been disabled': 'הושבת',
  'protocol has been enabled': 'הופעל',
  recipient: 'נמען',
  recipients: 'נמענים',
  'recipients.': 'נמענים.',
  recorded: 'נרשמו',
  'service has been disabled': 'הושבת',
  'service has been enabled': 'הופעל',
  succeeded: 'הצליחו',
  'this webhook': 'ה-webhook הזה',
  'to confirm': 'לאישור',
  variables: 'משתנים',
  warning: 'אזהרה',
  'API keys and provider-specific fields from the console API.':
    'מפתחות API ושדות ייחודיים לספק מתוך ה-API של הקונסולה.',
  'API secret': 'סוד API',
  'Account SID': 'Account SID',
  'Add attachment': 'הוספת קובץ מצורף',
  "Add files from your project's Storage buckets.":
    'הוסיפו קבצים מבאקטי האחסון בפרויקט שלכם.',
  'Add project users to deliver to every matching channel target on their account (email, SMS, or push), alongside any topics you selected.':
    'הוסיפו משתמשי פרויקט כדי לשלוח לכל יעד ערוץ תואם בחשבונם (אימייל, SMS או Push), בנוסף לנושאים שבחרתם.',
  'Add subscriber': 'הוספת מנוי',
  'Add subscribers': 'הוספת מנויים',
  'Add subscribers to this topic': 'הוסיפו מנויים לנושא הזה',
  'Add subscribers to this topic to start sending messages':
    'הוסיפו מנויים לנושא הזה כדי להתחיל לשלוח הודעות', // pragma: allowlist secret
  'Add users': 'הוספת משתמשים',
  'Are you sure you want to cancel the scheduling of':
    'האם אתם בטוחים שברצונכם לבטל את התזמון של',
  'Are you sure you want to delete this message? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק את ההודעה הזו? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this provider? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק את הספק הזה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this topic? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק את הנושא הזה? פעולה זו אינה ניתנת לביטול.',
  Attachments: 'קבצים מצורפים',
  'Audit log entries for this message.': 'רשומות יומן ביקורת עבור ההודעה הזו.',
  'Audit log events for subscriber': 'אירועי יומן ביקורת עבור המנוי',
  'Auth Key': 'Auth Key',
  'Auth Key ID': 'Auth Key ID',
  'Auth key': 'Auth Key',
  'Auth key ID': 'Auth Key ID',
  'Auth token': 'Auth Token',
  'BCC targets': 'יעדי BCC',
  'Back to providers': 'חזרה לספקים',
  'Back to topics': 'חזרה לנושאים',
  'Badge (iOS)': 'Badge (iOS)',
  'Build title, body, optional image and custom data. Advanced fields control action, appearance, and iOS-specific options.':
    'הגדירו כותרת, גוף, תמונה אופציונלית ונתונים מותאמים. שדות מתקדמים שולטים בפעולה, במראה ובאפשרויות ייחודיות ל-iOS.',
  'CC targets': 'יעדי CC',
  'Cancel scheduling': 'ביטול תזמון',
  'Channel type': 'סוג ערוץ',
  'Choose email targets for copy. Targets must match the email channel.':
    'בחרו יעדי אימייל לעותק. היעדים חייבים להתאים לערוץ האימייל.',
  'Choose one or more topics to send this message to.':
    'בחרו נושא אחד או יותר לשליחת ההודעה אליו.',
  'Choose user targets for this message. Each user can have multiple targets per channel.':
    'בחרו יעדי משתמשים להודעה זו. לכל משתמש יכולים להיות מספר יעדים בכל ערוץ.',
  'Choose users using Add to target every matching channel target for each user.':
    "בחרו משתמשים באמצעות 'הוספה' כדי לשלוח לכל יעד ערוץ תואם של כל משתמש.",
  'Choose when this message should be delivered.': 'בחרו מתי ההודעה תישלח.',
  Color: 'צבע',
  Compose: 'כתיבה',
  'Confirm sending message': 'אישור שליחת הודעה',
  'Connect any SMTP server.': 'התחברו לכל שרת SMTP.',
  'Connection details for this provider instance.':
    'פרטי חיבור עבור מופע ספק זה.',
  Content: 'תוכן',
  'Content available (iOS)': 'תוכן זמין (iOS)',
  'Could not create message': 'לא ניתן ליצור הודעה',
  'Could not create provider': 'לא ניתן ליצור ספק',
  'Could not create topic': 'לא ניתן ליצור נושא',
  'Create message': 'יצירת הודעה',
  'Create provider': 'יצירת ספק',
  'Create your first message to start sending notifications':
    'צרו את ההודעה הראשונה שלכם כדי להתחיל לשלוח התראות',
  'Create your first provider to send messages':
    'צרו את הספק הראשון שלכם כדי לשלוח הודעות', // pragma: allowlist secret
  'Create your first topic to organize subscribers':
    'צרו את הנושא הראשון שלכם כדי לארגן מנויים',
  'Credentials (JSON)': 'פרטי גישה (JSON)',
  'Credentials and options must be valid JSON':
    'פרטי הגישה והאפשרויות חייבים להיות JSON תקין',
  'Critical (iOS)': 'קריטי (iOS)',
  'Current image:': 'תמונה נוכחית:',
  'Custom Data': 'נתונים מותאמים',
  'Customer ID': 'מזהה לקוח',
  'Delete Provider': 'מחיקת ספק',
  'Delete message': 'מחיקת הודעה',
  'Delete provider': 'מחיקת ספק',
  'Delete topic': 'מחיקת נושא',
  'Deliver in the background when possible.': 'מסירה ברקע כשאפשר.',
  'Delivered at': 'נמסרה בתאריך',
  'Delivery errors': 'שגיאות מסירה',
  Draft: 'טיוטה',
  'Draft message created': 'טיוטת הודעה נוצרה',
  'Draft updated': 'הטיוטה עודכנה',
  'EU region': 'אזור האיחוד האירופי',
  'Email content': 'תוכן האימייל',
  'Email preview': 'תצוגה מקדימה של האימייל',
  'Email subject': 'נושא האימייל',
  'Enable for development builds, disable for production.':
    'הפעילו עבור גרסאות פיתוח, השביתו עבור סביבת ייצור.',
  'Enable or disable this provider for your project.':
    'הפעילו או השביתו את הספק הזה עבור הפרויקט שלכם.',
  'Enable the HTML mode if your message contains HTML tags.':
    'הפעילו את מצב HTML אם ההודעה שלכם מכילה תגיות HTML.',
  'Enable when your Mailgun account is hosted in the EU.':
    'הפעילו כאשר חשבון ה-Mailgun שלכם מאוחסן באיחוד האירופי.',
  'Select the AWS region of your verified SES identity.':
    'בחרו את אזור ה-AWS שבו זהות ה-SES המאומתת שלכם נמצאת.',
  'Enter the SMS body for this message. Delivery uses topics, users, and targets you add on this page.':
    'הזינו את גוף ה-SMS עבור ההודעה הזו. השליחה משתמשת בנושאים, במשתמשים וביעדים שתוסיפו בעמוד זה.',
  'Failed to add subscribers': 'הוספת המנויים נכשלה',
  'Failed to cancel scheduling': 'ביטול התזמון נכשל',
  'Failed to delete items': 'מחיקת הפריטים נכשלה',
  'Failed to delete message': 'מחיקת ההודעה נכשלה',
  'Failed to delete provider': 'מחיקת הספק נכשלה',
  'Failed to delete topic': 'מחיקת הנושא נכשלה',
  'Failed to remove subscriber': 'הסרת המנוי נכשלה',
  'Failed to schedule message': 'תזמון ההודעה נכשל',
  'Failed to send message': 'שליחת ההודעה נכשלה',
  'Failed to update draft': 'עדכון הטיוטה נכשל',
  'Failed to update message': 'עדכון ההודעה נכשל',
  'Failed to update provider name': 'עדכון שם הספק נכשל',
  'Failed to update provider settings': 'עדכון הגדרות הספק נכשל',
  'Failed to update provider status': 'עדכון סטטוס הספק נכשל',
  'Failed to update topic name': 'עדכון שם הנושא נכשל',
  'From Email': 'אימייל שולח',
  'From Name': 'שם שולח',
  'HTML mode': 'מצב HTML',
  High: 'גבוהה',
  Icon: 'אייקון',
  'Include the leading + and country code.':
    'כללו את סימן ה-+ ואת קידומת המדינה.',
  'Invalid attachment': 'קובץ מצורף לא תקין',
  'Keep scheduled': 'השארת התזמון',
  'Link topics so this message reaches their subscribers when you send. Subscriber counts reflect targets registered on each topic.':
    'קשרו נושאים כדי שההודעה תגיע למנויים שלהם בעת השליחה. ספירת המנויים משקפת יעדים רשומים בכל נושא.',
  'Loading logs…': 'טוען לוגים…',
  'Loading provider...': 'טוען ספק...',
  'Loading subscribers...': 'טוען מנויים...',
  'Loading target details…': 'טוען פרטי יעד…',
  'Loading topic...': 'טוען נושא...',
  'Loading topics...': 'טוען נושאים...',
  'Log entries': 'רשומות יומן',
  Marketing: 'שיווק',
  'Media (Optional)': 'מדיה (אופציונלי)',
  'Message ID and delivery timestamps.': 'מזהה ההודעה וחותמות זמן של המסירה.',
  'Message deleted': 'ההודעה נמחקה',
  'Message error': 'שגיאת הודעה',
  'Message logs': 'יומני הודעה',
  'Message not found': 'ההודעה לא נמצאה',
  'Message updated successfully': 'ההודעה עודכנה בהצלחה',
  'No BCC targets': 'אין יעדי BCC',
  'No CC targets': 'אין יעדי CC',
  'No attachments': 'אין קבצים מצורפים',
  'No content': 'אין תוכן',
  'No log entries': 'אין רשומות יומן',
  'No log entries for this subscriber.': 'אין רשומות יומן עבור המנוי הזה.',
  'No log entries returned for this message.':
    'לא הוחזרו רשומות יומן עבור ההודעה הזו.',
  'No log entries.': 'אין רשומות יומן.',
  'No new targets selected (or all are already subscribed)':
    'לא נבחרו יעדים חדשים (או שכולם כבר מנויים)',
  'No providers yet': 'אין ספקים עדיין',
  'No subscribers found': 'לא נמצאו מנויים',
  'No subscribers yet': 'אין מנויים עדיין',
  'No targets': 'אין יעדים',
  'No targets have been selected for this message.':
    'לא נבחרו יעדים עבור ההודעה הזו.',
  'No targets yet': 'אין יעדים עדיין',
  'No topics': 'אין נושאים',
  'No topics yet': 'אין נושאים עדיין',
  'No users': 'אין משתמשים',
  Normal: 'רגילה',
  'Notification body': 'גוף ההתראה',
  'Notification title': 'כותרת ההתראה',
  'Optional provider options object.': 'אובייקט אפשרויות ספק אופציונלי.',
  'Options (JSON)': 'אפשרויות (JSON)',
  'Paste the contents of the FCM service account JSON file from the Firebase console.':
    'הדביקו את תוכן קובץ ה-JSON של חשבון השירות של FCM מקונסולת Firebase.',
  'Permanently delete this message. This action cannot be undone.':
    'מחיקה לצמיתות של ההודעה הזו. פעולה זו אינה ניתנת לביטול.',
  'Permanently delete this topic and all its subscribers. This action cannot be undone.':
    'מחיקה לצמיתות של הנושא הזה וכל המנויים שלו. פעולה זו אינה ניתנת לביטול.',
  'Phone number with the leading + and country code, or an alphanumeric sender ID.':
    'מספר טלפון עם סימן ה-+ וקידומת המדינה, או מזהה שולח אלפאנומרי.',
  'Pick a bucket and file from Storage. It will be referenced as bucketId:fileId on the message.':
    'בחרו באקט וקובץ מאחסון. הקובץ יצוין בהודעה בתור bucketId:fileId.',
  'Pick specific channel targets for this message. Targets must match the message provider (email, SMS, or push).':
    'בחרו יעדי ערוץ ספציפיים להודעה זו. היעדים חייבים להתאים לספק ההודעה (אימייל, SMS או Push).',
  'Please confirm you want to send this message now. It will be delivered to an estimated':
    'אשרו שברצונכם לשלוח את ההודעה כעת. היא תימסר לכ-',
  'Provider ID, channel type, and timestamps.':
    'מזהה הספק, סוג הערוץ וחותמות זמן.',
  'Provider ID:': 'מזהה ספק:',
  'Provider deleted': 'הספק נמחק',
  'Provider deleted successfully': 'הספק נמחק בהצלחה',
  'Provider name': 'שם הספק',
  'Provider name updated successfully': 'שם הספק עודכן בהצלחה',
  'Provider not found': 'הספק לא נמצא',
  'Provider settings updated successfully': 'הגדרות הספק עודכנו בהצלחה',
  'Provider status updated successfully': 'סטטוס הספק עודכן בהצלחה',
  Providers: 'ספקים',
  'Remove subscriber?': 'להסיר את המנוי?',
  'Reply Name': 'שם למענה',
  'Reply To Email': 'אימייל למענה',
  'Reply To Name': 'שם למענה',
  'Requires critical notification entitlement.': 'דורש הרשאת התראות קריטיות.',
  Reschedule: 'תזמון מחדש',
  SMS: 'SMS',
  'SMS content': 'תוכן ה-SMS',
  SSL: 'SSL',
  'Save selection': 'שמירת הבחירה',
  'Schedule a time in the future': 'יש לתזמן מועד עתידי',
  'Schedule message': 'תזמון הודעה',
  Scheduled: 'מתוזמנת',
  'Scheduled at': 'מתוזמנת לתאריך',
  'Scheduled for': 'מתוזמנת לתאריך',
  'Search by name, email, phone or ID...':
    'חיפוש לפי שם, אימייל, טלפון או מזהה…',
  'Search messages...': 'חיפוש הודעות...', // pragma: allowlist secret
  'Search subscribers...': 'חיפוש מנויים...',
  'Search topics...': 'חיפוש נושאים...',
  'Search users by name, email, or ID...':
    'חיפוש משתמשים לפי שם, אימייל או מזהה…',
  'Select BCC targets': 'בחירת יעדי BCC',
  'Select CC targets': 'בחירת יעדי CC',
  'Select bucket for image upload': 'בחרו באקט להעלאת התמונה',
  'Select targets': 'בחירת יעדים',
  'Select targets using Add to deliver this message on the matching channel.':
    "בחרו יעדים באמצעות 'הוספה' כדי לשלוח את ההודעה בערוץ המתאים.",
  'Select topics': 'בחירת נושאים',
  'Select topics using Add to reach their subscribers when you send.':
    "בחרו נושאים באמצעות 'הוספה' כדי להגיע למנויים שלהם בעת השליחה.",
  'Select user targets to subscribe to this topic. Targets already subscribed are skipped.':
    'בחרו יעדי משתמשים לרישום לנושא הזה. יעדים שכבר מנויים ידולגו.',
  'Send SMS through MSG91.': 'שליחת SMS דרך MSG91.',
  'Send SMS through Telesign.': 'שליחת SMS דרך Telesign.',
  'Send SMS through Textmagic.': 'שליחת SMS דרך Textmagic.',
  'Send SMS through Twilio.': 'שליחת SMS דרך Twilio.',
  'Send SMS through Vonage.': 'שליחת SMS דרך Vonage.',
  'Send at': 'מועד שליחה',
  'Send push notifications via APNS (iOS).':
    'שליחת התראות Push דרך APNS (iOS).',
  'Send push notifications via FCM (Android, iOS, web).':
    'שליחת התראות Push דרך FCM (Android, iOS, ווב).',
  'Send push notifications through the Appwrite push service.':
    'שליחת התראות Push דרך שירות ה-Push של Appwrite.',
  'Quality of service': 'איכות השירות',
  'Let the subscriber choose': 'מתן בחירה למנוי',
  'At most once (QoS 0)': 'לכל היותר פעם אחת (QoS 0)',
  'At least once (QoS 1)': 'לפחות פעם אחת (QoS 1)',
  'Default delivery guarantee for topics on this provider.':
    'ברירת המחדל לאחריות המסירה עבור נושאים בספק הזה.',
  'Message expiry (seconds)': 'תפוגת הודעה (שניות)',
  'Message expiry must be a whole number of seconds, up to 604800.':
    'תפוגת ההודעה חייבת להיות מספר שלם של שניות, עד 604800.',
  'How long undelivered messages are kept for offline devices. Max 7 days (604800).':
    'כמה זמן הודעות שלא נמסרו נשמרות עבור מכשירים לא מקוונים. עד 7 ימים (604800).',
  'Send transactional email through Amazon SES.':
    'שליחת אימייל טרנזקציוני דרך Amazon SES.',
  'Send transactional email through Mailgun.':
    'שליחת אימייל טרנזקציוני דרך Mailgun.',
  'Send transactional email through Resend.':
    'שליחת אימייל טרנזקציוני דרך Resend.',
  'Send SMS through Bird.': 'שליחת SMS דרך Bird.',
  'A Bird API key with the sms:write scope.':
    'מפתח API של Bird עם ההרשאה sms:write.',
  'A sender your Bird workspace owns: a number with its country code, or an alphanumeric sender ID.':
    'שולח שבבעלות סביבת העבודה שלכם ב-Bird: מספר עם קידומת המדינה, או מזהה שולח אלפאנומרי.',
  'One-click Bird SMS': 'SMS של Bird בקליק אחד',
  'Let Appwrite create the API key and fill in one of your senders.':
    'תנו ל-Appwrite ליצור את מפתח ה-API ולמלא את אחד מהשולחים שלכם.',
  'Loading senders…': 'טוען שולחים…',
  'Add a sender, then check again.': 'הוסיפו שולח, ואז בדקו שוב.',
  'Manage senders': 'ניהול שולחים',
  'Failed to load senders from the SMS provider':
    'טעינת השולחים מספק ה-SMS נכשלה',
  'Failed to create the API key with the SMS provider':
    'יצירת מפתח ה-API מול ספק ה-SMS נכשלה',
  'Send email through Bird.': 'שליחת אימייל דרך Bird.',
  'A Bird API key with the emails:write scope.':
    'מפתח API של Bird עם ההרשאה emails:write.',
  'Bird API keys start with bk_ and their region, for example bk_eu1_.':
    'מפתחות API של Bird מתחילים ב-bk_ ובאזור שלהם, לדוגמה bk_eu1_.',
  'Send transactional email through SendGrid.':
    'שליחת אימייל טרנזקציוני דרך SendGrid.',
  'Sender ID': 'מזהה שולח',
  'Sender Name': 'שם שולח',
  'Sender phone': 'טלפון שולח',
  Sent: 'נשלחה',
  'Service Account JSON': 'JSON של חשבון שירות',
  'Service account JSON must be valid JSON':
    'ה-JSON של חשבון השירות חייב להיות JSON תקין',
  Sound: 'צליל',
  'Subscriber ID': 'מזהה מנוי',
  'Subscriber actions': 'פעולות מנוי',
  'Subscriber logs': 'יומני מנוי',
  'Subscriber removed': 'המנוי הוסר',
  TLS: 'TLS',
  Tag: 'תגית',
  'Template ID': 'מזהה תבנית',
  'The draft message has been deleted': 'טיוטת ההודעה נמחקה',
  'The message failed to deliver. See the details below.':
    'מסירת ההודעה נכשלה. ראו פרטים למטה.',
  'The message has already been sent. After deleting it, you will no longer see it here.':
    'ההודעה כבר נשלחה. לאחר מחיקתה, לא תראו אותה כאן יותר.',
  'The message has been deleted': 'ההודעה נמחקה',
  'The message has been scheduled and will be sent to an estimated':
    'ההודעה תוזמנה ותישלח לכ-',
  'The message has been sent to an estimated': 'ההודעה נשלחה לכ-',
  'The message has been sent with errors. After deleting it, you will no longer see it here.':
    'ההודעה נשלחה עם שגיאות. לאחר מחיקתה, לא תראו אותה כאן יותר.',
  'The message returns to draft.': 'ההודעה תחזור למצב טיוטה.',
  "The provider's instance will be permanently deleted. This action is irreversible.":
    'מופע הספק יימחק לצמיתות. פעולה זו אינה הפיכה.',
  'The scheduled message has been deleted, and its delivery was cancelled':
    'ההודעה המתוזמנת נמחקה ומסירתה בוטלה',
  'The scheduling has been cancelled.': 'התזמון בוטל.',
  'This action is irreversible.': 'פעולה זו אינה הפיכה.',
  'This file is already attached': 'הקובץ הזה כבר מצורף',
  'This is a scheduled message. Deleting it will result in the cancellation of its delivery.':
    'זוהי הודעה מתוזמנת. מחיקתה תגרום לביטול מסירתה.',
  'This is a scheduled message. Deleting it will result in the cancellation of its delivery. This action is irreversible.':
    'זוהי הודעה מתוזמנת. מחיקתה תגרום לביטול מסירתה. פעולה זו אינה הפיכה.',
  'This message has no linked topics.': 'להודעה זו אין נושאים מקושרים.',
  'This message has no selected users.': 'להודעה זו אין משתמשים נבחרים.',
  'This message may have been deleted or the link is incorrect.':
    'ייתכן שההודעה נמחקה או שהקישור שגוי.',
  'This subscriber will be removed from the topic. You can add them again later.':
    'המנוי יוסר מהנושא. תוכלו להוסיף אותו שוב מאוחר יותר.',
  Title: 'כותרת',
  'Topic ID': 'מזהה נושא',
  'Topic created': 'הנושא נוצר',
  'Topic deleted': 'הנושא נמחק',
  'Topic deleted successfully': 'הנושא נמחק בהצלחה',
  'Topic name': 'שם הנושא',
  'Topic name updated successfully': 'שם הנושא עודכן בהצלחה',
  'Topic not found': 'הנושא לא נמצא',
  'Subscriber not found': 'המנוי לא נמצא',
  'Topics group subscribers for email, SMS, or push.':
    'נושאים מקבצים מנויים לאימייל, SMS או Push.',
  'Type:': 'סוג:',
  'Update draft': 'עדכון טיוטה',
  "Update your provider's display name. This will be visible to all organization members.":
    'עדכנו את שם התצוגה של הספק. השם יהיה גלוי לכל חברי הארגון.',
  "Update your topic's display name. This will be visible to all organization members.":
    'עדכנו את שם התצוגה של הנושא. השם יהיה גלוי לכל חברי הארגון.',
  'Upload bucket': 'באקט העלאה',
  'Uploading replaces the push image with a Storage file reference (bucket:file).':
    'העלאה מחליפה את תמונת ה-Push בהפניה לקובץ באחסון (באקט:קובץ).',
  'Use sandbox environment': 'שימוש בסביבת sandbox',
  'Users receive this message on every target matching the message channel for their account.':
    'משתמשים יקבלו את ההודעה בכל יעד בחשבונם התואם את ערוץ ההודעה.',
  'When delivery fails, API errors are included below when available.':
    'כאשר המסירה נכשלת, שגיאות API יוצגו למטה כשהן זמינות.',
  'Write the subject and body, enable HTML if your content uses tags, add optional CC and BCC targets, and attach files from Storage.':
    'כתבו את הנושא והגוף, הפעילו HTML אם התוכן משתמש בתגיות, הוסיפו יעדי CC ו-BCC אופציונליים וצרפו קבצים מאחסון.',
  'You do not have permission to create this resource.':
    'אין לכם הרשאה ליצור את המשאב הזה.',
  "You don't have permission to create messages.":
    'אין לכם הרשאה ליצור הודעות.', // pragma: allowlist secret
  "You don't have permission to create providers.":
    'אין לכם הרשאה ליצור ספקים.',
  "You don't have permission to create topics.": 'אין לכם הרשאה ליצור נושאים.',
  "You don't have permission to manage topic subscribers.":
    'אין לכם הרשאה לנהל מנויי נושא.',
  added: 'נוספו',
  'created successfully': 'נוצר בהצלחה',
  entries: 'רשומות',
  from: 'מתוך',
  subscriber: 'מנוי',
  subscribers: 'מנויים',
  targets: 'יעדים',
  'targets.': 'יעדים.',
  'this message': 'ההודעה הזו',
  "Access Appwrite services using this project's API Endpoint and Project ID.":
    'גשו לשירותי Appwrite באמצעות נקודת הקצה של ה-API ומזהה הפרויקט של הפרויקט הזה.', // pragma: allowlist secret
  "You don't have permission to add domains.": 'אין לכם הרשאה להוסיף דומיינים.',
  "You don't have permission to create migrations.":
    'אין לכם הרשאה ליצור מיגרציות.',
  "You don't have permission to create webhooks.":
    'אין לכם הרשאה ליצור webhooks.',
  // SMTP quick setup (universal card: Resend and Bird today, Mailgun next)
  'Connect an email provider and Appwrite fills in your SMTP settings automatically.':
    'חברו ספק אימייל ו-Appwrite תמלא עבורכם את הגדרות ה-SMTP באופן אוטומטי.',
  'Set up': 'הגדרה',
  'Creates a sending-only API key for a verified domain.':
    'יוצר מפתח API לשליחה בלבד עבור דומיין מאומת.',
  'Creates an API key that can only send email.':
    'יוצר מפתח API שיכול לשלוח אימייל בלבד.',
  'Creates a domain sending key for a verified domain.':
    'יוצר מפתח שליחה לדומיין עבור דומיין מאומת.',
  'Failed to connect the email provider': 'החיבור לספק האימייל נכשל',
  'The provider was authorized for a different Appwrite account. Try again while signed in to this account.':
    'ההרשאה לספק ניתנה לחשבון Appwrite אחר. נסו שוב כשאתם מחוברים לחשבון הזה.',
  'Loading domains…': 'טוען דומיינים…',
  'Failed to load domains from the email provider':
    'טעינת הדומיינים מספק האימייל נכשלה',
  'No verified domains': 'אין דומיינים מאומתים',
  'Add and verify a sending domain, then check again.':
    'הוסיפו ואמתו דומיין שליחה, ואז בדקו שוב.',
  'Manage domains': 'ניהול דומיינים',
  'Check again': 'בדיקה חוזרת',
  'The credential is restricted to this domain and can only send email.':
    'פרטי הגישה מוגבלים לדומיין הזה ומאפשרים שליחת אימייל בלבד.',
  'The credential can only send email. It is not tied to a domain, so pick the one your sender address uses.':
    'פרטי הגישה מאפשרים שליחת אימייל בלבד. הם אינם קשורים לדומיין מסוים, לכן בחרו את הדומיין של כתובת השולח.',
  'Must use the selected domain.': 'חייב להשתמש בדומיין שנבחר.',
  'Enter a sender name.': 'הזינו שם שולח.',
  'Enter a sender email on the selected domain.':
    'הזינו אימייל שולח בדומיין שנבחר.',
  'Authorization expired': 'ההרשאה פגה',
  'Reconnect your provider account to continue.':
    'חברו מחדש את חשבון הספק שלכם כדי להמשיך.',
  'Failed to set up SMTP with the email provider':
    'הגדרת ה-SMTP מול ספק האימייל נכשלה',
  'Let Appwrite create the API key for a verified domain and fill these fields.':
    'תנו ל-Appwrite ליצור את מפתח ה-API עבור דומיין מאומת ולמלא את השדות האלה.',
  'Generate API key': 'יצירת מפתח API',
  'One-click Resend sender': 'שולח Resend בקליק אחד',
  'One-click Bird sender': 'שולח Bird בקליק אחד',
  'Creating the sending credential…': 'יוצר את פרטי הגישה לשליחה…',
  'Failed to create the API key with the email provider':
    'יצירת מפתח ה-API מול ספק האימייל נכשלה',
  'API key created and filled in below. Review and create the provider.':
    'מפתח ה-API נוצר ומולא למטה. בדקו ויצרו את הספק.',
  'One-click setup': 'הגדרה בקליק אחד',
  'Notify me': 'עדכנו אותי',
  'You will be notified': 'נודיע לכם',
  "You'll no longer be notified about this provider.":
    'לא נודיע לכם יותר על הספק הזה.',
  'Failed to update notification preferences': 'עדכון העדפות ההתראות נכשל',
  "You'll be notified when this provider is available.":
    'נודיע לכם כשהספק הזה יהיה זמין.',
  'Sending domain': 'דומיין שליחה',
  Sender: 'שולח',
  'Disconnect Resend': 'ניתוק Resend',
  'Disconnect Bird': 'ניתוק Bird',
  'Disconnect Mailgun': 'ניתוק Mailgun',
  'Provider actions': 'פעולות ספק',
  'Set up SMTP with Resend': 'הגדרת SMTP עם Resend',
  'Set up SMTP with Bird': 'הגדרת SMTP עם Bird',
  'Set up SMTP with Mailgun': 'הגדרת SMTP עם Mailgun',
  'Creating credential and saving SMTP settings…':
    'יוצר פרטי גישה ושומר את הגדרות ה-SMTP…',
  'Custom SMTP is enabled and your project now sends emails through this provider.':
    'SMTP מותאם אישית הופעל והפרויקט שלכם שולח כעת אימיילים דרך הספק הזה.',
  'Connect with Resend': 'התחברות עם Resend',
  'Connect with Bird': 'התחברות עם Bird',
  'Connect with Mailgun': 'התחברות עם Mailgun',
  'Appwrite will no longer be able to create sending credentials for this provider. Credentials already saved in your SMTP settings keep working.':
    'Appwrite לא תוכל עוד ליצור פרטי גישה לשליחה עבור הספק הזה. פרטי גישה ששמורים כבר בהגדרות ה-SMTP שלכם ימשיכו לפעול.',
  'Provider disconnected': 'הספק נותק',
  'Failed to disconnect the provider': 'ניתוק הספק נכשל',
  'Confirm setup': 'אישור ההגדרה',
  'This browser has no record of starting this authorization, so we will not sign you in automatically.':
    'לדפדפן הזה אין תיעוד של תחילת ההרשאה הזו, ולכן לא נחבר אתכם באופן אוטומטי.',
  'Continuing signs you in to the Appwrite account that authorized this provider.':
    'המשך יחבר אתכם לחשבון Appwrite שאישר את הספק הזה.',
  'This authorization link was already used or has expired. Start the setup again from the console.':
    'קישור ההרשאה הזה כבר נוצל או שפג תוקפו. התחילו את ההגדרה מחדש מהקונסולה.',
  'Back to setup': 'חזרה להגדרה',
  'Unable to finish setup': 'לא ניתן להשלים את ההגדרה',
  'Finishing setup': 'משלים את ההגדרה',
  'Restoring your session and returning to the setup.':
    'משחזר את ההתחברות שלכם ומחזיר אתכם להגדרה.',
  'This link is missing required parameters.':
    'בקישור הזה חסרים פרמטרים נדרשים.',
  // Project selector
  Organizations: 'ארגונים',
  'Organization:': 'ארגון:',
  'Loading more...': 'טוען עוד...',
  // Connect to your project (install labels)
  Install: 'התקנה',
  'Import from JSR': 'ייבוא מ-JSR',
  '1. Add to pubspec.yaml': '1. הוסיפו ל-pubspec.yaml',
  '2. Install packages': '2. התקינו את החבילות',
  '1. Add to build.gradle.kts (module)': '1. הוסיפו ל-build.gradle.kts (מודול)',
  '2. Sync project': '2. סנכרנו את הפרויקט',
  'Add to pubspec.yaml': 'הוספה ל-pubspec.yaml',
  'Add to build.gradle.kts': 'הוספה ל-build.gradle.kts',
  'Config (env or xcconfig)': 'הגדרות (env או xcconfig)',
  '.env or launchSettings': '.env או launchSettings',
  '.env or xcconfig': '.env או xcconfig',
  '.env or env vars': '.env או משתני סביבה',
  'Build config / env': 'הגדרות build / סביבה',
  // Usage log retention
  'Usage history limit reached': 'הגעתם למגבלת היסטוריית שימוש',
  'Your plan includes': 'התוכנית שלכם כוללת',
  'days of usage history. Choose a shorter date range or upgrade for longer retention.':
    'ימים של היסטוריית שימוש. בחרו טווח תאריכים קצר יותר או שדרגו לשמירה ארוכה יותר.',
  'Too much data for this interval': 'יותר מדי נתונים למרווח הזה',
  'Choose a coarser interval or a shorter date range.':
    'בחרו מרווח גס יותר או טווח תאריכים קצר יותר.',
  'Too many resources to chart': 'יותר מדי משאבים להצגה בתרשים',
  'This chart sums more resources per interval than one usage read returns.':
    'התרשים הזה מסכם יותר משאבים בכל מרווח ממה שקריאת שימוש אחת מחזירה.',
  'Too many usage requests': 'יותר מדי בקשות שימוש',
  'Usage reads for this project are rate limited. Try again in a minute.':
    'קריאות השימוש בפרויקט הזה מוגבלות בקצב. נסו שוב בעוד דקה.',
  'days of usage history. Use a shorter range or upgrade for more.':
    'ימים של היסטוריית שימוש. השתמשו בטווח קצר יותר או שדרגו לעוד.',
  'Use shorter range': 'טווח קצר יותר',
  'Date range exceeds log retention': 'טווח התאריכים חורג משמירת הלוגים',
  'Premium Geo DB required': 'נדרש Premium Geo DB',
  'Enable the Premium Geo DB addon for this project to view city and country usage breakdowns.':
    'הפעילו את תוסף Premium Geo DB בפרויקט זה כדי לצפות בפירוטי שימוש לפי עיר ומדינה.',
  'Enable Premium Geo DB': 'הפעלת Premium Geo DB',
  'Upgrade plan': 'שדרוג תוכנית',
  'Premium Geo DB': 'Premium Geo DB',
  'Strengthen security with precise Firewall rules and improve observability across sessions, activity, and usage analytics.':
    'חזקו אבטחה עם כללי Firewall מדויקים ושפרו Observability בסשנים, פעילות וניתוח שימוש.',
  'How this affects your app': 'איך זה משפיע על האפליקציה',
  'Stronger firewall rules': 'כללי Firewall חזקים יותר',
  'Block or allow traffic by city, state, ISP, ASN, and connection type for precise access control.':
    'חסמו או אפשרו תעבורה לפי עיר, מדינה/אזור, ISP, ASN וסוג חיבור לבקרת גישה מדויקת.',
  'Richer session and request context': 'הקשר עשיר יותר לסשן ולבקשות',
  'Attach detailed geolocation to Auth sessions, activity logs, and audit trails on every request.':
    'צרפו נתוני מיקום מפורטים לסשני Auth, לוגי פעילות ומסלולי ביקורת בכל בקשה.',
  'Deeper usage insights': 'תובנות שימוש מעמיקות יותר',
  'Break down API traffic by city, ISP, and network attributes to spot abuse and regional patterns.':
    'פרקו תעבורת API לפי עיר, ISP ומאפייני רשת כדי לזהות ניצול לרעה ודפוסים אזוריים.',
  'Geolocation attributes': 'מאפייני מיקום',
  'Included on every plan': 'כלול בכל תוכנית',
  'Added with Premium Geo DB': 'נוסף עם Premium Geo DB',
  'Location details': 'פרטי מיקום',
  'Network details': 'פרטי רשת',
  'Enrich sessions, activity, and usage with detailed geolocation from every request.':
    'העשירו סשנים, פעילות ושימוש עם נתוני מיקום מפורטים מכל בקשה.',
  'Not enabled': 'לא מופעל',
  Continent: 'יבשת',
  'EU membership': 'חברות באיחוד האירופי',
  Currency: 'מטבע',
  'State / region': 'מחוז / אזור',
  Timezone: 'אזור זמן',
  Coordinates: 'קואורדינטות',
  ISP: 'ISP',
  ASN: 'ASN',
  'Connection type': 'סוג חיבור',
  'Connection usage': 'שימוש בחיבור',
  'Add premium geolocation details to sessions and requests, including city, timezone, postal code, and ISP.':
    'הוסיפו פרטי מיקום מתקדמים לסשנים ולבקשות, כולל עיר, אזור זמן, מיקוד וספק אינטרנט.',
  'Premium Geo DB is not available on your current plan. Upgrade your plan to enable it.':
    'Premium Geo DB אינו זמין בתוכנית הנוכחית שלכם. שדרגו את התוכנית כדי להפעיל אותו.',
  'Premium Geo DB is not available on your current plan.':
    'Premium Geo DB אינו זמין בתוכנית הנוכחית שלכם.',
  'Payment pending': 'תשלום ממתין',
  "A payment is awaiting confirmation. If you've completed authentication, click refresh to check the payment status.":
    'תשלום ממתין לאישור. אם השלמתם את האימות, לחצו על רענון כדי לבדוק את סטטוס התשלום.',
  'Scheduled for removal': 'מתוזמן להסרה',
  'Enabled for this project at {price}/month.':
    'מופעל בפרויקט זה ב-{price}/חודש.',
  'Enabled for this project.': 'מופעל בפרויקט זה.',
  '{price}/month': '{price}/חודש',
  'Enrich request and session data with premium geolocation. {price}/month, prorated for the current billing cycle.':
    'העשירו נתוני בקשות וסשן עם מיקום מתקדם. {price}/חודש, בחיוב יחסי למחזור החיוב הנוכחי.',
  'Enrich request and session data with premium geolocation. Billed prorated for the current cycle.':
    'העשירו נתוני בקשות וסשן עם מיקום מתקדם. מחויב באופן יחסי למחזור הנוכחי.',
  'Premium Geo DB will be removed at the end of your current billing cycle.':
    'Premium Geo DB יוסר בסוף מחזור החיוב הנוכחי שלכם.',
  'Keep Premium Geo DB': 'שמירת Premium Geo DB',
  'Disable Premium Geo DB': 'השבתת Premium Geo DB',
  'Premium Geo DB addon has been enabled': 'תוסף Premium Geo DB הופעל',
  'Premium Geo DB addon is already active for this project':
    'תוסף Premium Geo DB כבר פעיל בפרויקט זה',
  'Premium Geo DB addon has been re-enabled': 'תוסף Premium Geo DB הופעל מחדש',
  'Premium Geo DB addon will be removed at the end of your current billing cycle':
    'תוסף Premium Geo DB יוסר בסוף מחזור החיוב הנוכחי',
  'Unable to verify Premium Geo DB addon status. Please retry.':
    'לא ניתן לאמת את סטטוס תוסף Premium Geo DB. נסו שוב.',
  "With this add-on, your app's users sign in through their company's identity provider. Each team in this project can verify domains, connect identity providers and turn on Require SSO.":
    'עם התוסף הזה, משתמשי האפליקציה שלכם מתחברים דרך ספק הזהויות של החברה שלהם. כל צוות בפרויקט יכול לאמת דומיינים, לחבר ספקי זהויות ולהפעיל חיוב SSO.',
  'Starts next cycle': 'מתחיל במחזור הבא',
  'The add-on starts with your next billing cycle. Single sign-on can be set up from then.':
    'התוסף מתחיל במחזור החיוב הבא שלכם. מאז אפשר יהיה להגדיר התחברות יחידה (SSO).',
  '{price}/month, prorated for the current billing cycle.':
    '{price}/חודש, בחיוב יחסי למחזור החיוב הנוכחי.',
  'Billed monthly, prorated for the current billing cycle.':
    'חיוב חודשי, יחסי למחזור החיוב הנוכחי.',
  'This add-on is not available on your current plan. Upgrade your plan to enable it.':
    'התוסף הזה אינו זמין בתוכנית הנוכחית שלכם. שדרגו את התוכנית כדי להפעיל אותו.',
  'This add-on is not available on your current plan.':
    'התוסף הזה אינו זמין בתוכנית הנוכחית שלכם.',
  'The add-on will be removed at the end of your current billing cycle.':
    'התוסף יוסר בסוף מחזור החיוב הנוכחי שלכם.',
  "This environment has the add-on of its project. Change it in the project's settings.":
    'לסביבה הזו יש את התוסף של הפרויקט שלה. שנו אותו בהגדרות הפרויקט.',
  "You don't have permission to manage this project's add-ons.":
    'אין לכם הרשאה לנהל את התוספים של הפרויקט הזה.',
  "Couldn't load the add-on's status.": 'לא הצלחנו לטעון את סטטוס התוסף.',
  'Keep add-on': 'שמירת התוסף',
  'Disable add-on': 'השבתת התוסף',
  'Enable the Single sign-on add-on': 'הפעלת תוסף ההתחברות היחידה (SSO)',
  'Disable the Single sign-on add-on': 'השבתת תוסף ההתחברות היחידה (SSO)',
  'Single sign-on add-on has been enabled': 'תוסף ההתחברות היחידה (SSO) הופעל',
  'Single sign-on add-on has been re-enabled':
    'תוסף ההתחברות היחידה (SSO) הופעל מחדש',
  'Single sign-on add-on is already active for this project':
    'תוסף ההתחברות היחידה (SSO) כבר פעיל בפרויקט זה',
  'Single sign-on add-on will be removed at the end of your current billing cycle':
    'תוסף ההתחברות היחידה (SSO) יוסר בסוף מחזור החיוב הנוכחי',
  "Are you sure you want to disable the Single sign-on add-on? It stays active until the end of your current billing cycle and is not renewed. Then nobody signs in to your app through the identity providers of this project's teams, and the teams can no longer verify domains, connect identity providers or turn on Require SSO.":
    'האם אתם בטוחים שברצונכם להשבית את תוסף ההתחברות היחידה (SSO)? הוא יישאר פעיל עד סוף מחזור החיוב הנוכחי ולא יחודש. אחר כך אף אחד לא יתחבר לאפליקציה שלכם דרך ספקי הזהויות של הצוותים בפרויקט, והצוותים לא יוכלו עוד לאמת דומיינים, לחבר ספקי זהויות או להפעיל חיוב SSO.',
  'Sign in to Appwrite with your company login':
    'התחברות ל-Appwrite עם חשבון החברה שלכם',
  'People on your verified domains sign in to the Console through your identity provider, and join this organization with the roles you choose.':
    'אנשים בדומיינים המאומתים שלכם מתחברים לקונסולה דרך ספק הזהויות שלכם, ומצטרפים לארגון הזה עם התפקידים שתבחרו.',
  'Teammates join on their first sign-in':
    'חברי הצוות מצטרפים בהתחברות הראשונה',
  'No invites to send. Anyone on your domains gets in with the roles you set.':
    'אין צורך לשלוח הזמנות. כל מי שבדומיינים שלכם נכנס עם התפקידים שהגדרתם.',
  'Make it the only way in': 'הפכו אותה לדרך היחידה להיכנס',
  'Require SSO, so people on your domains reach the organization only through your identity provider. Owners always keep access.':
    'הפעילו חיוב SSO, כך שאנשים בדומיינים שלכם יגיעו לארגון רק דרך ספק הזהויות שלכם. לבעלים תמיד נשארת גישה.',
  'Bring your identity provider': 'הביאו את ספק הזהויות שלכם',
  'Okta, Microsoft Entra ID, Google Workspace, Keycloak, or anything that speaks OpenID Connect.':
    'Okta,‏ Microsoft Entra ID,‏ Google Workspace,‏ Keycloak, או כל ספק שתומך ב-OpenID Connect.',
  'Let your customers sign in with their company login':
    'תנו ללקוחות שלכם להתחבר עם חשבון החברה שלהם',
  "Users on a team's verified domains sign in to your app through that team's identity provider, and join the team with its roles.":
    'משתמשים בדומיינים המאומתים של צוות מתחברים לאפליקציה שלכם דרך ספק הזהויות של אותו צוות, ומצטרפים לצוות עם התפקידים שלו.',
  'An identity provider for each customer': 'ספק זהויות לכל לקוח',
  'Give every customer a team with its own domains and its own identity provider.':
    'תנו לכל לקוח צוות עם דומיינים משלו וספק זהויות משלו.',
  'Users join on their first sign-in': 'משתמשים מצטרפים בהתחברות הראשונה',
  'No invites to send. They land in the team with the roles you chose.':
    'אין צורך לשלוח הזמנות. הם מגיעים לצוות עם התפקידים שבחרתם.',
  'Require SSO, team by team': 'חיוב SSO, צוות אחר צוות',
  "Members on a team's domains get its roles only after signing in through its identity provider.":
    'חברים בדומיינים של צוות מקבלים את התפקידים שלו רק אחרי התחברות דרך ספק הזהויות שלו.',
  'One add-on covers every team in this project, in each of its environments.':
    'תוסף אחד מכסה את כל הצוותים בפרויקט הזה, בכל אחת מהסביבות שלו.',
  'Prorated for the current billing cycle.': 'מחושב יחסית למחזור החיוב הנוכחי.',
  'Your company': 'החברה שלכם',
  'Your customer': 'הלקוח שלכם',
  "With this add-on, people on your organization's verified domains sign in to the Console through its identity providers.":
    'עם התוסף הזה, אנשים בדומיינים המאומתים של הארגון שלכם מתחברים לקונסולה דרך ספקי הזהויות שלו.',
  'This add-on is available on {plans}. Upgrade your plan to enable it.':
    'התוסף הזה זמין בתוכניות {plans}. שדרגו את התוכנית כדי להפעיל אותו.',
  "You don't have permission to manage this organization's add-ons.":
    'אין לכם הרשאה לנהל את התוספים של הארגון הזה.',
  'Single sign-on add-on is already active for this organization':
    'תוסף ההתחברות היחידה (SSO) כבר פעיל בארגון זה',
  'Set it up for each team on its Single sign-on tab, under Auth.':
    'מגדירים אותה לכל צוות בלשונית ההתחברות היחידה (SSO) שלו, תחת אימות.',
  'Go to teams': 'מעבר לצוותים',
  "Until the add-on is active, nobody signs in through the identity providers of this project's teams and Require SSO has no effect. You can still delete domains and identity providers, and turn Require SSO off.":
    'עד שהתוסף יהיה פעיל, אף אחד לא מתחבר דרך ספקי הזהויות של הצוותים בפרויקט וחיוב SSO לא חל. עדיין אפשר למחוק דומיינים וספקי זהויות, ולכבות את חיוב ה-SSO.',
  "Single sign-on in a project needs the Single sign-on add-on. Enable it in the project's settings.":
    'התחברות יחידה (SSO) בפרויקט דורשת את תוסף ההתחברות היחידה (SSO). הפעילו אותו בהגדרות הפרויקט.',
  'Are you sure you want to disable the Single sign-on add-on? It stays active until the end of your current billing cycle and is not renewed. Then single sign-on for the organization stops, and people who can only sign in through your identity providers can no longer sign in.':
    'האם אתם בטוחים שברצונכם להשבית את תוסף ההתחברות היחידה (SSO)? הוא יישאר פעיל עד סוף מחזור החיוב הנוכחי ולא יחודש. אחר כך ההתחברות היחידה (SSO) של הארגון תיפסק, ואנשים שיכולים להתחבר רק דרך ספקי הזהויות שלכם לא יוכלו עוד להתחבר.',
  'Payment could not be authorized. Please try enabling the addon again.':
    'לא ניתן היה לאשר את התשלום. נסו להפעיל את התוסף שוב.',
  'Add a payment method to your organization before enabling this addon.':
    'הוסיפו אמצעי תשלום לארגון לפני הפעלת התוסף.',
  'By clicking Enable, the monthly addon amount will be added to your subscription and your payment method will be charged the prorated amount immediately for the remaining days in your billing cycle.':
    'בלחיצה על הפעלה, הסכום החודשי של התוסף יתווסף למנוי שלכם ואמצעי התשלום יחויב מיד בסכום היחסי עבור הימים שנותרו במחזור החיוב.',
  'By clicking Enable, your payment method will be charged for the prorated amount for the remaining days in your billing cycle, and the addon will be added to this project subscription for future cycles.':
    'בלחיצה על הפעלה, אמצעי התשלום שלכם יחויב בסכום היחסי עבור הימים שנותרו במחזור החיוב, והתוסף יתווסף למנוי הפרויקט למחזורים הבאים.',
  'Richer geolocation on users and usage for better security and observability.':
    'מיקום גיאוגרפי עשיר יותר על משתמשים ושימוש, לאבטחה ו-Observability טובים יותר.',
  'Due today (prorated)': 'לתשלום היום (יחסי)',
  '* Plus applicable tax and fees': '* בתוספת מסים ועמלות רלוונטיים',
  'Are you sure you want to disable the Premium Geo DB addon? The addon will remain active until the end of your current billing cycle and will not be renewed.':
    'האם אתם בטוחים שברצונכם להשבית את תוסף Premium Geo DB? התוסף יישאר פעיל עד סוף מחזור החיוב הנוכחי ולא יחודש.',
  'Upgrade required': 'נדרש שדרוג',
  'This feature requires an upgrade to access.':
    'נדרש שדרוג כדי לגשת לתכונה זו.',

  // Git contributor authorization (GitHub PR check)
  'Approve deployment': 'אישור פריסה',
  'Authorize Git deployment': 'אישור פריסת Git',
  'Git deployment authorized': 'פריסת Git אושרה',
  'A contributor opened this pull request. Approve it to start the Git deployment.':
    'משתתף פתח pull request זה. אשרו אותו כדי להתחיל את פריסת ה-Git.',
  'The build will start shortly.': 'הבנייה תתחיל בקרוב.',
  Approved: 'אושר',
  'Merge request': 'Merge request',
  'Pull request': 'Pull request',
  'Failed to approve deployment': 'אישור הפריסה נכשל',
  'Pause live updates': 'השהיית עדכונים חיים',
  'Pause live updates to refresh manually': 'השהו עדכונים חיים כדי לרענן ידנית',
  'Resume live updates': 'חידוש עדכונים חיים',
  'Updating…': 'מתעדכן…',
  Paused: 'מושהה',
  'AI discovery': 'גילוי AI',
  'Agent crawler breakdown is not available on this dataset yet':
    'פירוט סורקי סוכנים עדיין לא זמין בסט הנתונים הזה',
  'This view does not include mock ChatGPT, Claude, or Perplexity counts. Measure coding-agent fetches on llms.txt and Markdown docs in Plausible instead of chatgpt.com referrers.':
    'תצוגה זו לא כוללת ספירות מדומות של ChatGPT, Claude או Perplexity. מדדו שליפות של סוכני קוד על llms.txt ומסמכי Markdown ב-Plausible, לא לפי מפנים מ-chatgpt.com.',

  // Project environment switcher
  Environments: 'סביבות',
  'Switch environment': 'החלפת סביבה',
  'Create environment': 'יצירת סביבה',
  'Rename environment': 'שינוי שם הסביבה',
  'Delete environment': 'מחיקת סביבה',
  'Enter environment name': 'הזינו שם סביבה',
  'Only the name changes. The environment ID stays the same.':
    'רק השם משתנה. מזהה הסביבה נשאר זהה.',
  'Are you sure you want to delete this environment? Its resources and users are removed with it. This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק את הסביבה הזו? המשאבים והמשתמשים שלה יוסרו יחד איתה. פעולה זו אינה ניתנת לביטול.',
  'Environment created': 'הסביבה נוצרה',
  'Environment renamed': 'שם הסביבה שונה',
  'Environment deleted': 'הסביבה נמחקה',
  'Failed to create environment': 'יצירת הסביבה נכשלה',
  'Failed to rename environment': 'שינוי שם הסביבה נכשל',
  'Failed to delete environment': 'מחיקת הסביבה נכשלה',
  'Too many environments created for this project in the last hour. Try again later.':
    'נוצרו יותר מדי סביבות לפרויקט הזה בשעה האחרונה. נסו שוב מאוחר יותר.',
  // Migration resource types copied into an environment
  'Function variable': 'משתנה פונקציה',
  'Function variables': 'משתני פונקציה',
  'Messaging providers': 'ספקי הודעות',
  'OAuth2 provider': 'ספק OAuth2',
  'Project variable': 'משתנה פרויקט',
  'SMTP settings': 'הגדרות SMTP',
  'Security policies': 'מדיניות אבטחה',
  'Site deployment': 'פריסת אתר',
  'Site deployments': 'פריסות אתר',
  'Site variable': 'משתנה אתר',
  'Site variables': 'משתני אתר',
  // Environment switcher order, banner and creation wizard
  'The copy from the project is under way. Its progress shows in the corner of the environment.':
    'ההעתקה מהפרויקט בעיצומה. ההתקדמות שלה מוצגת בפינת הסביבה.',
  'Failed to update environment order': 'עדכון סדר הסביבות נכשל',
  'Project environment': 'סביבת פרויקט',
  'Switch to production': 'מעבר לפרודקשן',
  'Environment ID': 'מזהה סביבה',
  // Environments by plan: Pro and above, and the cap per project
  'Project environments are available on Pro':
    'סביבות פרויקט זמינות בתוכנית Pro',
  'does not include project environments. Upgrade to give each project environments such as staging and preview, with resources and users of their own.':
    'אינה כוללת סביבות פרויקט. שדרגו כדי לתת לכל פרויקט סביבות כמו staging ו-preview, עם משאבים ומשתמשים משלהן.',
  environments: 'סביבות',
  'environments per project.': 'סביבות לכל פרויקט.',
  'Delete an environment to create another.':
    'מחקו סביבה כדי ליצור סביבה אחרת.',
  // Environments for a plan without them: examples in the switcher and the upgrade they open
  'Add an environment': 'הוספת סביבה',
  'Test before you release': 'בדקו לפני השחרור',
  'Share work in progress': 'שתפו עבודה בתהליך',
  'Break things freely': 'שברו דברים בלי חשש',
  'Try changes before your users do': 'נסו שינויים לפני המשתמשים שלכם',
  'An environment is a separate copy of your project, with its own resources and users.':
    'סביבה היא עותק נפרד של הפרויקט שלכם, עם משאבים ומשתמשים משלה.',
  '{plan} includes up to {limit} environments per project.':
    'תוכנית {plan} כוללת עד {limit} סביבות לכל פרויקט.',
  'Start from a copy of production': 'התחילו מעותק של פרודקשן',
  'Copy databases, functions and settings. Bringing data is optional.':
    'העתיקו מסדי נתונים, פונקציות והגדרות. העתקת הנתונים היא אופציונלית.',
  'Keep production untouched': 'השאירו את פרודקשן ללא שינוי',
  'Each environment has its own data, files and users.':
    'לכל סביבה יש נתונים, קבצים ומשתמשים משלה.',
  'Switch with one line': 'מעבר בשורת קוד אחת',
  'Same project ID and endpoint. Set the environment ID in your SDK.':
    'אותו מזהה פרויקט ואותה נקודת קצה. הגדירו את מזהה הסביבה ב-SDK שלכם.',
  'Upgrade to {plan}': 'שדרוג ל-{plan}',
  // Settings of an environment: its name, its ID, and deleting it
  'Environment name has been updated': 'שם הסביבה עודכן',
  'Failed to update environment name': 'עדכון שם הסביבה נכשל',
  "Access this environment with the project's API Endpoint and Project ID, and the Environment ID that tells it apart from production.":
    'הגישה לסביבה הזו היא באמצעות נקודת הקצה של ה-API ומזהה הפרויקט של הפרויקט, יחד עם מזהה הסביבה שמבדיל אותה מפרודקשן.', // pragma: allowlist secret
  'Permanently delete this environment with its resources and users. The project it belongs to and its other environments are not affected. This action cannot be undone.':
    'מחיקה לצמיתות של הסביבה הזו, עם המשאבים והמשתמשים שלה. הפרויקט שאליו היא שייכת והסביבות האחרות שלו אינם מושפעים. לא ניתן לבטל פעולה זו.',
  Environment: 'סביבה',
  'Project:': 'פרויקט:',
  'Failed to load migrations': 'טעינת המיגרציות נכשלה',
  'Failed to refresh migrations': 'רענון המיגרציות נכשל',
  'The list below may be out of date.': 'ייתכן שהרשימה שלהלן אינה עדכנית.',
  'An environment with this ID already exists in this project.':
    'סביבה עם המזהה הזה כבר קיימת בפרויקט.',
  'Use lowercase letters, numbers and hyphens, starting with a letter or a number.':
    'השתמשו באותיות קטנות, ספרות ומקפים, והתחילו באות או בספרה.',
  'What your apps pass as the environment next to the project ID, so pick one you can type: staging, preview, qa.':
    'מה שהאפליקציות שלכם מעבירות כסביבה לצד מזהה הפרויקט, אז בחרו משהו שנוח להקליד: staging, preview, qa.',
  'Use your project ID and environment ID, joined by a slash, as the access key and an API key with these Storage scopes as the secret:':
    'השתמשו במזהה הפרויקט ובמזהה הסביבה, מופרדים בלוכסן, כמפתח הגישה, ובמפתח API עם הרשאות Storage אלה כסוד:',
  'Connect to this environment': 'התחברות לסביבה הזו',
  'Same endpoint and project ID as production. The environment ID is what tells them apart.':
    'אותו endpoint ואותו מזהה פרויקט כמו בפרודקשן. מזהה הסביבה הוא מה שמבדיל ביניהם.',
  'Changes here do not affect production.':
    'שינויים כאן לא משפיעים על פרודקשן.',
  'Name the environment and choose where it starts.':
    'תנו שם לסביבה ובחרו מאיפה היא מתחילה.',
  'An environment is a separate project. Copying keeps the IDs of what it brings over.':
    'סביבה היא פרויקט נפרד. בהעתקה נשמרים המזהים של מה שמועתק.',
  'Structure and settings are cloned, data only where you ask for it.':
    'מבנה והגדרות משובטים. נתונים רק היכן שתבקשו.',
  'Structure is selected by default. Include data only where you need it.':
    'המבנה מסומן כברירת מחדל. כללו נתונים רק היכן שצריך.',
  'Pick what to copy from the project.': 'בחרו מה להעתיק מהפרויקט.',
  'Point your app at the new environment.':
    'כוונו את האפליקציה שלכם לסביבה החדשה.',
  'Open environment': 'פתיחת הסביבה',
  'An environment is a project of its own. Point an app at it with this project ID; the API endpoint is the one your project already uses.':
    'סביבה היא פרויקט בפני עצמו. כוונו אליה אפליקציה באמצעות מזהה הפרויקט הזה; ה-Endpoint של ה-API הוא זה שהפרויקט שלכם כבר משתמש בו.',
  'API endpoint': 'Endpoint של ה-API',
  'Send your first message': 'שליחת ההודעה הראשונה שלכם',
  'Reach your users by email, SMS, and push notifications from one place.':
    'הגיעו למשתמשים שלכם באימייל, ב-SMS ובהתראות Push, הכול ממקום אחד.',
  'Connect an email, SMS, or push provider like SendGrid, Twilio, or FCM.':
    'חברו ספק אימייל, SMS או Push כמו SendGrid,‏ Twilio או FCM.',
  'Group users into topics so you can reach all of them with one message.':
    'קבצו משתמשים לנושאים כדי להגיע לכולם בהודעה אחת.',
  'Send a message': 'שליחת הודעה',
  'Write it once, then send it now or schedule it for later.':
    'כתבו אותה פעם אחת, ואז שלחו מיד או תזמנו למועד מאוחר יותר.',
  'Create your first topic': 'יצירת הנושא הראשון שלכם',
  'Topics group subscribers so you can message everyone who opted in at once.':
    'נושאים מקבצים מנויים כדי שתוכלו לשלוח הודעה לכל מי שנרשם, בבת אחת.',
  'Name it after what people subscribe to, like product updates or alerts.':
    'תנו לו שם לפי מה שאנשים נרשמים אליו, כמו עדכוני מוצר או התראות.',
  'Subscribe users through their email, phone, or push targets.':
    'רשמו משתמשים דרך יעדי האימייל, הטלפון או ה-Push שלהם.',
  'Message the topic': 'שליחת הודעה לנושא',
  'Choose the topic as the audience when you create a message.':
    'בחרו את הנושא כקהל היעד כשאתם יוצרים הודעה.',
  'Connect your first provider': 'חיבור הספק הראשון שלכם',
  'Providers deliver your messages. Connect services like SendGrid, Twilio, or Firebase Cloud Messaging.':
    'ספקים מעבירים את ההודעות שלכם ליעדן. חברו שירותים כמו SendGrid,‏ Twilio או Firebase Cloud Messaging.',
  'Choose a channel': 'בחירת ערוץ',
  'Pick email, SMS, or push, then a provider for it.':
    'בחרו אימייל, SMS או Push, ואז ספק עבורו.',
  'Add credentials': 'הוספת פרטי גישה',
  'Paste the API key or credentials from your provider account.':
    'הדביקו את מפתח ה-API או את פרטי הגישה מחשבון הספק שלכם.',
  'Start sending': 'התחילו לשלוח',
  'Messages on that channel go through the provider you enabled.':
    'הודעות בערוץ הזה יישלחו דרך הספק שהפעלתם.',
  'Every change is recorded': 'כל שינוי נרשם',
  'Creates, updates, deletes, and sign-ins from the Console, SDKs, CLI, and API all land here.':
    'יצירות, עדכונים, מחיקות והתחברויות מהקונסולה, מה-SDK, מה-CLI ומה-API מופיעים כאן.',
  'Filter what matters': 'סינון לפי מה שחשוב',
  'Narrow the log by actor, event, resource, or time range to answer who changed what.':
    'צמצמו את הלוג לפי מבצע, אירוע, משאב או טווח זמן כדי לדעת מי שינה מה.',
  'Inspect any entry': 'בדיקת כל רשומה',
  'Open an event to see the IP address, location, device, and the full payload.':
    'פתחו אירוע כדי לראות את כתובת ה-IP, המיקום, המכשיר ואת המידע המלא.',
  'Your project audit trail': 'לוג הביקורת של הפרויקט',
  'Every change to this project is logged here: who made it, from where, and when. New activity shows up as soon as you or your apps start working with the project.':
    'כל שינוי בפרויקט נרשם כאן: מי ביצע אותו, מאיפה ומתי. פעילות חדשה תופיע ברגע שאתם או האפליקציות שלכם תתחילו לעבוד עם הפרויקט.',
  'Pick the scopes': 'בחירת הרשאות',
  'Grant only what your server needs, from reading users to writing rows. You can change scopes later.':
    'הענקו רק את מה שהשרת שלכם צריך, מקריאת משתמשים ועד כתיבת שורות. אפשר לשנות את ההרשאות בהמשך.',
  'Set an expiration': 'הגדרת תפוגה',
  'Keys can live forever or expire on a date, so short-lived scripts never leave access behind.':
    'מפתחות יכולים להיות קבועים או לפוג בתאריך מסוים, כך שסקריפטים זמניים לא משאירים גישה פתוחה.',
  'Use it on your server': 'שימוש בשרת שלכם',
  'Pass the secret to a server SDK or the CLI. Keep it out of browsers and mobile apps.':
    'העבירו את הסוד ל-SDK של שרת או ל-CLI. אל תחשפו אותו בדפדפנים ובאפליקציות מובייל.',
  'Create your first API key': 'יצירת מפתח ה-API הראשון שלכם',
  'API keys let your servers, scripts, and CI talk to Appwrite with exactly the access you grant, without a user session.':
    'מפתחות API מאפשרים לשרתים, לסקריפטים ול-CI שלכם לעבוד מול Appwrite עם הגישה המדויקת שהענקתם, בלי סשן של משתמש.',
  'Register your app': 'רישום האפליקציה שלכם',
  'Add its hostname, bundle ID, or package name so Appwrite accepts requests from it.':
    'הוסיפו את שם המארח, ה-Bundle ID או שם החבילה כדי ש-Appwrite יקבל ממנה בקשות.',
  'Install the SDK': 'התקנת ה-SDK',
  'Pick the SDK for your stack and point it at this project with its ID and endpoint.':
    'בחרו את ה-SDK המתאים לסטאק שלכם וחברו אותו לפרויקט הזה עם המזהה וה-Endpoint שלו.',
  'Make your first request': 'שליחת הבקשה הראשונה',
  'Ping Appwrite from your app to confirm the connection, then start using Auth, Databases, and more.':
    'שלחו Ping ל-Appwrite מהאפליקציה כדי לאשר את החיבור, ואז התחילו להשתמש באימות, במסדי נתונים ועוד.',
  'Connect your first app': 'חיבור האפליקציה הראשונה שלכם',
  'Register the web, mobile, or desktop apps that talk to this project. Appwrite only accepts client requests from apps you add here.':
    'רשמו את אפליקציות הווב, המובייל או הדסקטופ שעובדות מול הפרויקט הזה. Appwrite מקבל בקשות לקוח רק מאפליקציות שהוספתם כאן.',
  'Connect to Realtime': 'התחברות ל-Realtime',
  'Act as a guest or a project user, then press Connect.':
    'בחרו לפעול כאורח או כמשתמש בפרויקט, ואז לחצו על חיבור.',
  'Subscribe to a channel': 'הרשמה לערוץ',
  'Pick channels such as rows, files, or account events.':
    'בחרו ערוצים כמו שורות, קבצים או אירועי חשבון.',
  'Watch frames arrive': 'צפייה בפריימים שמגיעים',
  'Every event and heartbeat is logged here with its payload.':
    'כל אירוע ו-heartbeat נרשם כאן יחד עם המידע שלו.',
  'Match requests': 'התאמת בקשות',
  'Target traffic by IP, country, path, method, headers, or user agent.':
    'כוונו תעבורה לפי IP, מדינה, נתיב, מתודה, Headers או User agent.',
  'Choose an action': 'בחירת פעולה',
  'Deny, challenge, rate limit, redirect, or bypass whatever the rule matches.':
    'חסמו, אתגרו, הגבילו קצב, הפנו או עקפו כל בקשה שהכלל תואם.',
  'Set the priority': 'הגדרת עדיפות',
  'Lower numbers run first, and the first rule that matches decides what happens to a request.':
    'מספרים נמוכים רצים קודם, והכלל הראשון שתואם קובע מה יקרה לבקשה.',
  'Protect your project API': 'הגנה על ה-API של הפרויקט',
  'Firewall rules run on every request before it reaches Appwrite. Block countries, rate limit sign-ins, challenge bots, or allow only trusted IPs.':
    'כללי Firewall רצים על כל בקשה לפני שהיא מגיעה ל-Appwrite. חסמו מדינות, הגבילו קצב התחברויות, אתגרו בוטים או אפשרו גישה רק מכתובות IP מהימנות.',
  'Protect this function': 'הגנה על הפונקציה',
  'Firewall rules run on every request to this function before your code executes, so abusive traffic never costs you an execution.':
    'כללי Firewall רצים על כל בקשה לפונקציה הזו לפני שהקוד שלכם רץ, כך שתעבורה פוגענית לא עולה לכם בהרצה.',
  'Protect this site': 'הגנה על האתר',
  'Firewall rules run on every request to this site before it is served. Block scrapers, rate limit forms, or put the site behind a maintenance page.':
    'כללי Firewall רצים על כל בקשה לאתר הזה לפני שהוא מוגש. חסמו סקרייפרים, הגבילו קצב שליחת טפסים או העבירו את האתר לדף תחזוקה.',
  'Pick the events': 'בחירת אירועים',
  'Subscribe to the changes you care about, from new users to uploaded files and finished executions.':
    'הירשמו לשינויים שחשובים לכם, ממשתמשים חדשים ועד קבצים שהועלו והרצות שהסתיימו.',
  'Point it at your endpoint': 'הפניה ל-Endpoint שלכם',
  'Appwrite sends a POST request with the event payload to your URL as soon as the event happens.':
    'Appwrite שולח בקשת POST עם תוכן האירוע לכתובת שלכם ברגע שהאירוע מתרחש.',
  'Verify the signature': 'אימות החתימה',
  'Check the X-Appwrite-Webhook-Signature header to confirm every request came from your project.':
    'בדקו את הכותרת X-Appwrite-Webhook-Signature כדי לוודא שכל בקשה הגיעה מהפרויקט שלכם.',
  'React to changes in your project': 'תגובה לשינויים בפרויקט',
  'Webhooks notify your servers the moment something happens in your project, so you can sync data, send notifications, or kick off workflows.':
    'Webhooks מעדכנים את השרתים שלכם ברגע שמשהו קורה בפרויקט, כדי שתוכלו לסנכרן נתונים, לשלוח התראות או להפעיל תהליכי עבודה.',
  'Add your domain': 'הוספת הדומיין',
  'Use a subdomain you own, like api.example.com, as the endpoint for your project.':
    'השתמשו בתת-דומיין בבעלותכם, כמו api.example.com, כ-Endpoint של הפרויקט.',
  'Update your DNS': 'עדכון ה-DNS',
  'Add the CNAME record we show you at your DNS provider, then verify the domain.':
    'הוסיפו את רשומת ה-CNAME שמוצגת לכם אצל ספק ה-DNS, ואז אמתו את הדומיין.',
  'Get a certificate': 'קבלת תעודה',
  'Appwrite issues a TLS certificate once the domain verifies, so traffic is served over HTTPS.':
    'Appwrite מנפיק תעודת TLS לאחר אימות הדומיין, כך שהתעבורה מוגשת ב-HTTPS.',
  'Serve your API on your own domain': 'ה-API שלכם על הדומיין שלכם',
  'Point a domain you own at this project so your apps call your brand instead of a shared endpoint. Cookies stay first party, which keeps sessions working in every browser.':
    'הפנו דומיין בבעלותכם לפרויקט הזה כדי שהאפליקציות שלכם יפנו למותג שלכם במקום ל-Endpoint משותף. העוגיות נשארות מצד ראשון, וכך הסשנים עובדים בכל דפדפן.',
  'Connect a source': 'חיבור מקור',
  'Choose another Appwrite project, Firebase, Supabase, or NHost and enter its access credentials.':
    'בחרו פרויקט Appwrite אחר, Firebase,‏ Supabase או NHost והזינו את פרטי הגישה שלו.',
  'Review the report': 'סקירת הדוח',
  'See how many users, tables, files, and functions the source has before anything moves.':
    'ראו כמה משתמשים, טבלאות, קבצים ופונקציות יש במקור לפני שמשהו עובר.',
  'Pick what to import': 'בחירת מה לייבא',
  'Select the resources you want and follow the progress here while the migration runs.':
    'בחרו את המשאבים הרצויים ועקבו כאן אחר ההתקדמות בזמן שהמיגרציה רצה.',
  'Bring your data to Appwrite': 'העבירו את הנתונים שלכם ל-Appwrite',
  'Move users, databases, files, and functions from another Appwrite project or a different platform. Your source stays untouched while the import runs.':
    'העבירו משתמשים, מסדי נתונים, קבצים ופונקציות מפרויקט Appwrite אחר או מפלטפורמה אחרת. המקור נשאר ללא שינוי בזמן הייבוא.',
  'Create the app': 'יצירת האפליקציה',
  'Pick the framework, from Flutter and React Native to native Android, iOS, or .NET MAUI, and the platforms you ship to.':
    'בחרו את ה-framework, מ-Flutter ו-React Native ועד Android,‏ iOS או .NET MAUI נייטיב, ואת הפלטפורמות שאליהן אתם מפיצים.',
  'Build every platform': 'בנייה לכל פלטפורמה',
  'Each version gets its own build per platform, with status and duration tracked here.':
    'כל גרסה מקבלת Build משלה לכל פלטפורמה, והסטטוס ומשך הזמן מוצגים כאן.',
  'Submit to the stores': 'הגשה לחנויות',
  'Send builds to Google Play, App Store Connect, and the Microsoft Store, or turn on auto submit.':
    'שלחו Builds ל-Google Play,‏ App Store Connect ו-Microsoft Store, או הפעילו הגשה אוטומטית.',
  'Ship your apps to every store': 'הפצת האפליקציות שלכם לכל חנות',
  'Build Android, iOS, and Windows releases from one place and submit them to Google Play, the App Store, and the Microsoft Store.':
    'בנו גרסאות Android,‏ iOS ו-Windows ממקום אחד והגישו אותן ל-Google Play,‏ App Store ו-Microsoft Store.',
  'Create a link that lets another organization claim this project. Each link can be claimed once.':
    'צרו קישור שמאפשר לארגון אחר לקבל את הפרויקט. ניתן לממש כל קישור פעם אחת.',
  'Failed to load transfer links': 'טעינת קישורי ההעברה נכשלה',
  'No active transfer links': 'אין קישורי העברה פעילים',
  Recipient: 'נמען',
  'Any organization': 'כל ארגון',
  'Transfer link actions': 'פעולות לקישור ההעברה',
  'transfer links': 'קישורי העברה',
  'Create transfer link': 'יצירת קישור העברה',
  'Share this link with the recipient organization. You can copy it again from the list.':
    'שתפו את הקישור עם הארגון הנמען. תוכלו להעתיק אותו שוב מהרשימה.',
  'Choose how long the link is valid and which organization can claim the project.':
    'בחרו לכמה זמן הקישור תקף ואיזה ארגון יוכל לקבל את הפרויקט.',
  'Transfer link': 'קישור ההעברה',
  'Expires in': 'תוקף הקישור',
  'Recipient organization ID (optional)': 'מזהה הארגון הנמען (אופציונלי)',
  'Recommended. Only this organization can claim the project, so the link is useless to anyone else who gets it. Leave empty to let any organization with the link claim it.':
    'מומלץ. רק הארגון הזה יוכל לקבל את הפרויקט, כך שהקישור לא יועיל לאף אחד אחר שיגיע אליו. השאירו ריק כדי לאפשר לכל ארגון שבידיו הקישור לקבל את הפרויקט.',
  'Failed to create transfer link': 'יצירת קישור ההעברה נכשלה',
  'Delete transfer link': 'מחיקת קישור העברה',
  'The link will stop working and the project can no longer be claimed with it.':
    'הקישור יפסיק לפעול ולא ניתן יהיה לקבל באמצעותו את הפרויקט.',
  'Transfer link has been deleted': 'קישור ההעברה נמחק',
  'Failed to delete transfer link': 'מחיקת קישור ההעברה נכשלה',
  'Claim project': 'קבלת פרויקט',
  'Choose the organization that should receive this project.':
    'בחרו את הארגון שיקבל את הפרויקט.',
  'Target organization': 'ארגון יעד',
  'has been claimed': 'התקבל',
  'Failed to claim project': 'קבלת הפרויקט נכשלה',
  'This transfer link is incomplete. Ask the sender to share it again.':
    'קישור ההעברה חלקי. בקשו מהשולח לשתף אותו שוב.',
  'You need an organization to claim this project. Create one, then open the link again.':
    'נדרש ארגון כדי לקבל את הפרויקט. צרו ארגון ופתחו את הקישור שוב.',
  'Link expires': 'תוקף הקישור יפוג',
  'This transfer link is no longer valid.': 'קישור ההעברה אינו תקף עוד.',
  'The project already belongs to this organization. Select a different one.':
    'הפרויקט כבר שייך לארגון זה. בחרו ארגון אחר.',
  'will move from': 'יועבר מ-',
  'to the organization you choose.': 'לארגון שתבחרו.',
  'Only this organization can claim this link.':
    'רק ארגון זה יכול לקבל את הקישור הזה.',
  'You can rename it anytime.': 'אפשר לשנות את השם בכל עת.',
  'Already claimed': 'הפרויקט כבר התקבל',
  'was claimed into': 'התקבל בארגון',
  'Claim links work once.': 'קישורי העברה פועלים פעם אחת בלבד.',
  'Open project': 'פתיחת הפרויקט',
  'This project was already claimed': 'הפרויקט הזה כבר התקבל',
  'The link was used': 'נעשה שימוש בקישור',
  "and won't work again. If you claimed it with another account, sign in with that one.":
    'והוא לא יפעל שוב. אם קיבלתם את הפרויקט עם חשבון אחר, היכנסו עם החשבון הזה.',
  'This transfer is reserved for an organization you are not part of:':
    'ההעברה הזו שמורה לארגון שאינכם חברים בו:',
  "Resolve this organization's billing issues before transferring.":
    'פתרו את בעיות החיוב של הארגון הזה לפני ההעברה.',
  'This organization has a failed or unauthorized payment. Resolve its billing issues before transferring this project.':
    'לארגון הזה יש תשלום שנכשל או שלא אושר. פתרו את בעיות החיוב שלו לפני העברת הפרויקט.',
  'Go to billing': 'מעבר לחיוב',
  'Checking...': 'בודקים...',
  'Billing issue': 'בעיית חיוב',
  'Project limit reached': 'הגעתם למגבלת הפרויקטים',
  "You don't have permission to add projects to this organization.":
    'אין לכם הרשאה להוסיף פרויקטים לארגון הזה.',
  'This organization has billing issues. Resolve them before it can receive projects.':
    'לארגון הזה יש בעיות חיוב. פתרו אותן כדי שהוא יוכל לקבל פרויקטים.',
  "This organization has reached its plan's project limit. Upgrade its plan to claim this project.":
    'הארגון הזה הגיע למגבלת הפרויקטים של התוכנית שלו. שדרגו את התוכנית כדי לקבל את הפרויקט.',
  "Change which organization owns this project. Its resources and data move with it, and the new organization's plan and members apply from then on.":
    'שנו את הארגון שהפרויקט שייך אליו. המשאבים והנתונים עוברים יחד עם הפרויקט, ומאותו רגע חלים עליו התוכנית והחברים של הארגון החדש.',
  'Move to another organization': 'העברה לארגון אחר',
  'Move this project to another organization you are a member of. The move happens right away.':
    'העבירו את הפרויקט לארגון אחר שאתם חברים בו. ההעברה מתבצעת מיד.',
  'Destination organization': 'ארגון יעד',
  'Move project': 'העברת הפרויקט',
  'Failed to move project': 'העברת הפרויקט נכשלה',
  'You are not a member of any other organization.': 'אינכם חברים בארגון אחר.',
  'Select an organization to move this project to.':
    'בחרו ארגון שאליו יועבר הפרויקט.',
  'Hand off with a transfer link': 'מסירה באמצעות קישור העברה',
  "Share a single-use link with someone in another organization. The project moves when they claim it, and you don't need to be a member of their organization.":
    'שתפו קישור חד-פעמי עם מישהו בארגון אחר. הפרויקט יועבר כשיקבלו אותו, ואין צורך שתהיו חברים בארגון שלהם.',
  'Pending transfer links': 'קישורי העברה ממתינים',
  'Links that have not been claimed yet. Expired links can no longer be claimed. Delete a link to stop it from working sooner.':
    'קישורים שעדיין לא מומשו. לא ניתן לממש קישורים שפג תוקפם. מחקו קישור כדי שיפסיק לפעול מוקדם יותר.',
  'The project already belongs to this organization.':
    'הפרויקט כבר שייך לארגון זה.',
  'Only organization owners can transfer this project. Ask an organization owner to transfer it or to update your role.':
    'רק בעלים של הארגון יכולים להעביר את הפרויקט. בקשו מבעלים של הארגון להעביר אותו או לעדכן את התפקיד שלכם.',
  'No permission': 'אין הרשאה',
  "You don't have permission to transfer projects in this organization.":
    'אין לכם הרשאה להעביר פרויקטים בארגון זה.',
  'Transfer links': 'קישורי העברה',
  'Active transfer links for this project stop working after the move.':
    'קישורי ההעברה הפעילים של הפרויקט יפסיקו לפעול אחרי ההעברה.',
  'Choose how long to keep inactive deployments. Active deployments and deployments linked to a custom domain are always retained.':
    'בחרו כמה זמן לשמור פריסות לא פעילות. פריסות פעילות ופריסות שמקושרות לדומיין מותאם אישית נשמרות תמיד.',
  'From November 5, 2026, Appwrite Cloud will delete inactive deployments after 30 days by default. To keep more history, choose a longer retention period and click Update before then.':
    'החל מ-5 בנובמבר 2026, Appwrite Cloud ימחק פריסות לא פעילות אחרי 30 יום כברירת מחדל. כדי לשמור היסטוריה ארוכה יותר, בחרו תקופת שמירה ארוכה יותר ולחצו על עדכון לפני תאריך זה.',
  'Retention limits are unavailable. Try reloading this page.':
    'לא ניתן לטעון את מגבלות השמירה. נסו לטעון את הדף מחדש.',
  'Your plan keeps up to 100 inactive deployments for up to 90 days.':
    'התוכנית שלכם שומרת עד 100 פריסות לא פעילות למשך עד 90 יום.',
  'Your plan allows retention for up to 3 years.':
    'התוכנית שלכם מאפשרת שמירה למשך עד 3 שנים.',
  'Your organization has a custom retention policy.':
    'לארגון שלכם יש מדיניות שמירה מותאמת אישית.',
  'Your saved retention exceeds your plan limit. Save a supported period to update it.':
    'תקופת השמירה שנשמרה חורגת ממגבלת התוכנית שלכם. בחרו תקופה נתמכת ושמרו לעדכון.',
  '3 Years': '3 שנים',

  // Environment copy at creation, its progress card, and backups in environments
  'Start from': 'נקודת התחלה',
  'Empty environment': 'סביבה ריקה',
  'Nothing is copied from the project. You handle the scaffolding.':
    'דבר לא מועתק מהפרויקט. אתם מטפלים במבנה.',
  'Clone of the project': 'שכפול של הפרויקט',
  'Structure and settings are copied, data only where you ask for it. The copy runs after the environment is created and keeps the IDs of what it copies.':
    'המבנה וההגדרות מועתקים, והנתונים רק היכן שתבקשו זאת. ההעתקה מתבצעת לאחר יצירת הסביבה ושומרת על המזהים של מה שהיא מעתיקה.',
  'What to copy': 'מה להעתיק',
  'Pick what to copy, or start from an empty environment.':
    'בחרו מה להעתיק, או התחילו מסביבה ריקה.',
  'Databases, tables, columns and indexes':
    'מסדי נתונים, טבלאות, עמודות ואינדקסים',
  'Rows and documents': 'שורות ומסמכים',
  'Buckets and their settings': 'באקטים וההגדרות שלהם',
  'Teams, auth settings, security policies and OAuth2 providers':
    'צוותים, הגדרות אימות, מדיניות אבטחה וספקי OAuth2',
  'Users and memberships': 'משתמשים וחברויות',
  'The newest 90 users, with their passwords. An environment holds 100 users at most, so 10 places stay free for test accounts.':
    '90 המשתמשים החדשים ביותר, יחד עם הסיסמאות שלהם. סביבה מכילה עד 100 משתמשים, כך ש-10 מקומות נשארים פנויים לחשבונות בדיקה.',
  'Functions, their variables and their active deployment':
    'פונקציות, המשתנים שלהן והפריסה הפעילה שלהן',
  'Every deployment': 'כל הפריסות',
  'Sites, their variables and their active deployment':
    'אתרים, המשתנים שלהם והפריסה הפעילה שלהם',
  'Providers and topics': 'ספקים ונושאים',
  'Platforms, SMTP, enabled services, project variables and email templates':
    'פלטפורמות, SMTP, שירותים מופעלים, משתני פרויקט ותבניות אימייל',
  'Copying from the project': 'ההעתקה מהפרויקט מתבצעת',
  'Copied from the project': 'הועתק מהפרויקט',
  'Could not copy from the project': 'לא ניתן היה להעתיק מהפרויקט',
  Dismiss: 'סגירה',
  'Backups are not available in environments. Back up the project the environment belongs to.':
    'גיבויים אינם זמינים בסביבות. גבו את הפרויקט שהסביבה שייכת אליו.',
  'Backed up with the project': 'מגובה יחד עם הפרויקט',
  'Backup policies and archives are managed on the project this environment belongs to.':
    'מדיניות הגיבוי והארכיונים מנוהלים בפרויקט שהסביבה הזו שייכת אליו.',
  'Open the project': 'פתיחת הפרויקט',
  // Alert rules
  '5 minutes': '5 דקות',
  '6 hours': '6 שעות',
  Cooldown: 'זמן המתנה בין התראות',
  'Database storage': 'אחסון מסדי נתונים',
  'Egress spike': 'קפיצה בתעבורה יוצאת',
  'Enter a threshold of 0 or more.': 'הזינו סף של 0 ומעלה.',
  Firing: 'פעילה',
  'Greater than': 'גדול מ-',
  'Greater than or equal': 'גדול או שווה ל-',
  'Inbound bandwidth': 'תעבורה נכנסת',
  'Know when something needs attention': 'דעו מתי משהו דורש תשומת לב',
  'Last value': 'ערך אחרון',
  'Less than': 'קטן מ-',
  'Less than or equal': 'קטן או שווה ל-',
  Metric: 'מדד',
  OK: 'תקין',
  'Outbound bandwidth': 'תעבורה יוצאת',
  'Read IOPS': 'IOPS קריאה',
  'Select resource': 'בחירת משאב',
  'Select the resource to watch.': 'בחרו את המשאב למעקב.',
  'No data': 'אין נתונים',
  'No usage recorded to compare yet': 'עדיין לא נרשם שימוש להשוואה',
  'This project has no buckets yet.': 'בפרויקט הזה עדיין אין באקטים.',
  'This project has no databases of this type yet.':
    'בפרויקט הזה עדיין אין מסדי נתונים מהסוג הזה.',
  'Execution GB-hours': 'שעות GB של הרצות',
  'Files, databases and deployments grow past 50 GB.':
    'קבצים, מסדי נתונים ופריסות גדלים מעבר ל-50 GB.',
  'Messages failed': 'הודעות שנכשלו', // pragma: allowlist secret
  'More than 10 webhook deliveries fail in an hour.':
    'יותר מ-10 שליחות Webhook נכשלות בתוך שעה.',
  'SMS messages sent': 'הודעות SMS שנשלחו', // pragma: allowlist secret
  'This project has no functions yet.': 'בפרויקט הזה עדיין אין פונקציות.',
  'This project has no sites yet.': 'בפרויקט הזה עדיין אין אתרים.',
  'Webhook events failed': 'אירועי Webhook שנכשלו',
  'Webhook events sent': 'אירועי Webhook שנשלחו',
  'Webhook failures': 'כשלים ב-Webhook',
  Window: 'חלון זמן',
  'Write IOPS': 'IOPS כתיבה',
  'Get notified when a usage metric crosses a threshold, and again when it recovers.':
    'קבלו התראה כשמדד שימוש חוצה סף, ושוב כשהוא חוזר לתקין.',
  'Could not load resources.': 'לא ניתן לטעון את המשאבים.',
  Comparator: 'השוואה',
  Console: 'קונסולה',
  'Could not load usage history.': 'לא ניתן לטעון את היסטוריית השימוש.',
  'Counted over the window and compared at every check.':
    'נספר לאורך החלון ומושווה בכל בדיקה.',
  'Get notified when usage crosses a threshold, and again when it recovers.':
    'קבלו התראה כשהשימוש חוצה סף, ושוב כשהוא חוזר לשגרה.',
  'Last checked': 'בדיקה אחרונה',
  'Last fired': 'הפעלה אחרונה',
  Monitoring: 'ניטור',
  'More than a million database reads in an hour.':
    'יותר ממיליון קריאות ממסד הנתונים בשעה.',
  'No history is available for this metric yet.':
    'עדיין אין היסטוריה למדד הזה.',
  'Not checked yet': 'עדיין לא נבדק',
  Notify: 'הודעה',
  'Outbound bandwidth above 10 GB in an hour.': 'רוחב פס יוצא מעל 10 GB בשעה.',
  'Paused rules are not checked and never notify.':
    'כללים מושהים אינם נבדקים ואינם שולחים התראות.',
  'Project owners': 'בעלי הפרויקט',
  'Read surge': 'זינוק בקריאות',
  'Select a resource to see its history.':
    'בחרו משאב כדי לראות את ההיסטוריה שלו.',
  'The latest reading is compared at every check.':
    'הקריאה האחרונה מושווית בכל בדיקה.',
  'The whole project': 'הפרויקט כולו',
  Threshold: 'סף',
  When: 'כאשר',
  'Would have fired once in the {range}.': 'היה מופעל פעם אחת ב{range}.',
  'Would have fired {count} times in the {range}.':
    'היה מופעל {count} פעמים ב{range}.',
  'Would not have fired in the {range}.': 'לא היה מופעל ב{range}.',
  is: 'הוא',
  'last 12 hours': '12 השעות האחרונות',
  'last 24 hours': '24 השעות האחרונות',
  'last 30 days': '30 הימים האחרונים',
  'last 7 days': '7 הימים האחרונים',
  on: 'עבור',
  'the whole project': 'הפרויקט כולו',
  within: 'בתוך',
  'Waiting for the first check': 'ממתין לבדיקה הראשונה',
  peak: 'שיא',
  '{count} sent': '{count} נשלחו',
  ongoing: 'פעיל',
  'Would not have fired in the {range}': 'לא היה מופעל ב{range}',
  'Would have fired {count}× in the {range}':
    'היה מופעל {count} פעמים ב{range}',
  'History range': 'טווח היסטוריה',
  'Name, cooldown': 'שם, השהיה',
  'Firing since': 'מופעל מאז',
  Checked: 'נבדק',
  '{ratio} the {threshold} threshold': '{ratio} מסף {threshold}',
  'Threshold {threshold}': 'סף {threshold}',
  Notifies: 'מודיע ל',
  'at most once per {cooldown}': 'לכל היותר פעם ב{cooldown}',
  'Peak hour': 'שעת שיא',
  'Suggested from your last 7 days of usage':
    'הצעות לפי השימוש ב-7 הימים האחרונים',
  'Sent when additional usage reaches each threshold. They follow the budget cap and alerts above.':
    'נשלח כשהשימוש הנוסף מגיע לכל סף. הם עוקבים אחר מגבלת התקציב וההתראות למעלה.',
  'Cap reached': 'הגיע למגבלה',
  '{percent}% of {budget}': '{percent}% מתוך {budget}',
  'Managed by budget': 'מנוהל לפי התקציב',
  'Last sent': 'נשלח לאחרונה',
  Alert: 'התראה',
  'Alert not found': 'ההתראה לא נמצאה',
  'Budget monitors': 'מוניטורים של תקציב',
  'Checks run every few minutes, so this monitor is not being evaluated.':
    'הבדיקות רצות כל כמה דקות, ולכן המוניטור הזה לא נבדק.',
  'Create monitor': 'יצירת מוניטור',
  'Create monitor above {value}': 'יצירת מוניטור מעל {value}',
  'Add monitor threshold': 'הוספת סף למוניטור',
  'Alert above {value}': 'התראה מעל {value}',
  'per minute': 'לדקה',
  'per 15 minutes': 'ל-15 דקות',
  'per hour': 'לשעה',
  'per day': 'ליום',
  'New monitor': 'מוניטור חדש',
  'Realtime messages sent': 'הודעות Realtime שנשלחו',
  'Block this country': 'חסום את המדינה הזו',
  'Allow only this country': 'אפשר רק את המדינה הזו',
  'Block this IP': 'חסום את כתובת ה-IP הזו',
  'Add threshold here': 'הוסף סף כאן',
  'Custom monitor': 'מוניטור מותאם אישית',
  'Create a monitor for this site': 'יצירת מוניטור לאתר הזה',
  'Create a monitor for this function': 'יצירת מוניטור לפונקציה הזו',
  'Monitor uptime': 'ניטור זמינות',
  'Verify the domain to monitor its uptime.':
    'אמתו את הדומיין כדי לנטר את הזמינות שלו.',
  'Add a domain to check its uptime.':
    'הוסיפו דומיין כדי לבדוק את הזמינות שלו.',
  Uptime: 'זמינות',
  'Execution spike': 'קפיצה בהרצות',
  'Compute usage': 'שימוש במחשוב',
  'Executions in an hour pass a limit.': 'מספר ההרצות בשעה עובר מגבלה.',
  'GB-hours in a day pass a limit.': 'שעות-GB ביום עוברות מגבלה.',
  'Deployments and builds grow past a size.':
    'הפריסות והבניות גדלות מעבר לגודל מסוים.',
  'Checks the site responds every minute.': 'בודק שהאתר מגיב בכל דקה.',
  'Delete monitor': 'מחיקת מוניטור',
  'Every time a monitor fired: when, how far over its threshold, and when it recovered.':
    'כל פעם שמוניטור הופעל: מתי, בכמה חרג מהסף ומתי חזר לשגרה.',
  'Failed to create monitor': 'יצירת המוניטור נכשלה',
  'Failed to delete monitor': 'מחיקת המוניטור נכשלה',
  'Failed to update monitor': 'עדכון המוניטור נכשל',
  'Filter alerts': 'סינון התראות',
  'Filter monitors': 'סינון מוניטורים',
  'Fired for': 'משך ההפעלה',
  'Firing for': 'מופעל כבר',
  'Latest reading': 'הקריאה האחרונה',
  'Monitor has been created': 'המוניטור נוצר',
  'Monitor has been deleted': 'המוניטור נמחק',
  'Monitor has been paused': 'המוניטור הושהה',
  'Monitor has been resumed': 'המוניטור חודש',
  'Monitor has been updated': 'המוניטור עודכן',
  'Monitor not found': 'המוניטור לא נמצא',
  Monitors: 'מוניטורים',
  'Monitors watch your project usage and your endpoints, and notify you when a metric crosses your threshold or a check fails.':
    'מוניטורים עוקבים אחר השימוש בפרויקט ואחר נקודות הקצה שלכם, ומתריעים כשמדד חוצה את הסף שהגדרתם או כשבדיקה נכשלת.',
  'No alerts yet': 'אין עדיין התראות',
  Ongoing: 'מתמשך',
  Peak: 'שיא',
  Resolved: 'נסגרה',
  "Resolves when the monitor's rules stop holding.":
    'נסגרת כשהכללים של המוניטור מפסיקים להתקיים.',
  'Search monitors...': 'חיפוש מוניטורים...',
  'Started firing': 'התחיל לפעול',
  'Still firing': 'עדיין פעיל',
  'View monitor': 'הצגת המוניטור',
  'View monitors': 'הצגת המוניטורים',
  'Waiting for recovery': 'ממתין לחזרה לשגרה',
  Watches: 'עוקב אחר',
  Acknowledge: 'אישור טיפול',
  'Acknowledged by {name}': 'בטיפול של {name}',
  'Acknowledged by a member': 'בטיפול של חבר צוות',
  'Acknowledged with an API key': 'אושר באמצעות מפתח API',
  'Failed to acknowledge the alert': 'אישור הטיפול בהתראה נכשל',
  'Failed to undo the acknowledgement': 'ביטול אישור הטיפול נכשל',
  'Let your team know someone is on it. It keeps firing until its monitor recovers.':
    'כך הצוות יודע שמישהו מטפל בזה. ההתראה תמשיך לפעול עד שהמוניטור יחזור לשגרה.',
  'Nobody has acknowledged this alert': 'אף אחד עדיין לא אישר טיפול בהתראה הזו',
  Acknowledged: 'בטיפול',
  'Alert acknowledged': 'אישרתם טיפול בהתראה',
  "Your team sees that you're on it. It keeps firing until its monitor recovers.":
    'הצוות רואה שאתם מטפלים בזה. ההתראה תמשיך לפעול עד שהמוניטור יחזור לשגרה.',
  'This alert has already resolved': 'ההתראה הזו כבר נסגרה',
  'Only a firing alert can be acknowledged.':
    'אפשר לאשר טיפול רק בהתראה פעילה.',
  "Your role can't change alerts. Ask an owner or a developer.":
    'התפקיד שלכם לא מאפשר לשנות התראות. פנו לבעלים או למפתח.',
  "You don't have permission to manage monitors.":
    'אין לכם הרשאה לנהל מוניטורים.',
  'between two alerts from this monitor.': 'בין שתי התראות מהמוניטור הזה.',
  'the threshold': 'הסף',
  '{count} notifications sent, one per cooldown':
    'נשלחו {count} התראות, אחת לכל תקופת המתנה',
  'Its alerts stay in the history.': 'ההתראות שלו נשארות בהיסטוריה.',
  'Send alerts to a webhook': 'שליחת התראות ל-Webhook',
  'Deploy an alert function': 'פריסת פונקציית התראות',
  Owners: 'בעלים',
  Editors: 'עורכים',
  Analysts: 'אנליסטים',
  'Members with these roles get an email and a console notification when the monitor fires and again when it resolves.':
    'חברים בתפקידים האלה מקבלים אימייל והתראה ב-Console כשהמוניטור מופעל, ושוב כשהוא נפתר.',
  'Nobody is emailed or notified. The alerts still fire their events for project webhooks and functions.':
    'אף אחד לא מקבל אימייל או התראה. ההתראות עדיין מפעילות את האירועים שלהן עבור Webhooks ופונקציות של הפרויקט.',
  'Project webhooks and functions can also listen to its alert events.':
    'גם Webhooks ופונקציות של הפרויקט יכולים להאזין לאירועי ההתראות שלו.',
  'Nobody, only its events': 'אף אחד, רק האירועים שלו',
  Critical: 'קריטי',
  "Rings on your phone even when it's on silent or in Do Not Disturb.":
    "מצלצל בטלפון גם כשהוא במצב שקט או ב'נא לא להפריע'.",
  Severity: 'חומרה',
  Warning: 'אזהרה',
  'Worth knowing about. Nothing needs doing yet.':
    'כדאי לדעת. עדיין אין צורך לעשות דבר.',
  'Look into it soon, before it becomes a problem.':
    'כדאי לבדוק בקרוב, לפני שזה יהפוך לבעיה.',
  'Something is broken and needs fixing.': 'משהו לא עובד וצריך תיקון.',
  'Critical. Rings on phones even on silent.':
    'קריטי. מצלצל בטלפונים גם במצב שקט.',
  'Rings on phones even on silent': 'מצלצל בטלפונים גם במצב שקט',
  'Notifies nobody': 'לא מתריע לאף אחד',
  'Notifies nobody. Its alerts only fire their events.':
    'לא מתריע לאף אחד. ההתראות שלו רק מפעילות את האירועים שלהן.',
  'Each monitor emails and notifies the organization roles it names. Every alert is also a project event your own systems can receive.':
    'כל מוניטור שולח אימייל והתראה לתפקידים בארגון שהוא מגדיר. כל התראה היא גם אירוע של הפרויקט שהמערכות שלכם יכולות לקבל.',
  'Unsubscribe from alert emails': 'ביטול הרשמה לאימיילי התראות',
  'This monitor was deleted.': 'המוניטור הזה נמחק.',
  'Stop emails for this monitor': 'הפסקת אימיילים עבור המוניטור הזה',
  'Emails for this monitor are stopped.': 'האימיילים עבור המוניטור הזה הופסקו.',
  'Stop all usage alert emails': 'הפסקת כל אימיילי ההתראות על שימוש',
  'Stop all alert emails of this kind': 'הפסקת כל אימיילי ההתראה מהסוג הזה',
  'All usage alert emails are stopped.': 'כל אימיילי ההתראות על שימוש הופסקו.',
  'All alert emails of this kind are stopped.':
    'כל אימיילי ההתראה מהסוג הזה הופסקו.',
  'This link is invalid or has expired': 'הקישור הזה אינו תקף או שפג תוקפו',
  'Open the Unsubscribe link in a more recent alert email.':
    'פתחו את קישור ביטול ההרשמה באימייל התראה עדכני יותר.',
  "You'll still see these alerts in console notifications.":
    'ההתראות האלה עדיין יופיעו בהתראות ב-Console.',
  'Saving...': 'שומר...',
  // Firewall rule schedules
  'Times are in your local time zone:': 'השעות לפי אזור הזמן המקומי שלכם:',
  'Times follow the time zone this schedule was created in:':
    'השעות לפי אזור הזמן שבו נוצר התזמון:',
  'Your local time zone:': 'אזור הזמן המקומי שלכם:',
  'This rule has a schedule this version of the Console cannot show. It is kept unless you remove it or set a new one.':
    'לכלל הזה יש תזמון שגרסה זו של הקונסולה לא יכולה להציג. הוא נשמר אלא אם תסירו אותו או תגדירו תזמון חדש.',
  'Remove schedule': 'הסרת התזמון',
  'The schedule will be removed when you save.': 'התזמון יוסר כשתשמרו.',
  'Apply this rule only on certain days or at certain times. When off, the rule is always active.':
    'החלת הכלל רק בימים או בשעות מסוימים. כשהאפשרות כבויה, הכלל פעיל תמיד.',
  Repeat: 'חזרה',
  'Selected days every week': 'ימים נבחרים בכל שבוע',
  'Selected days every other week': 'ימים נבחרים כל שבועיים',
  'Weekends (Sat and Sun)': 'סופי שבוע (שבת וראשון)',
  'Every few days': 'כל כמה ימים',
  'Days of the week': 'ימים בשבוע',
  'Select at least one day.': 'בחרו לפחות יום אחד.',
  'Repeat every (days)': 'חזרה כל (ימים)',
  'Starting on': 'תאריך התחלה',
  'The week of this date is the first active week.':
    'השבוע של התאריך הזה הוא השבוע הפעיל הראשון.',
  'The first active day. The rule is never active before it.':
    'היום הפעיל הראשון. לפניו הכלל אינו פעיל.',
  'All day': 'כל היום',
  'Start and end times must differ. Turn on All day for the whole day.':
    'שעת ההתחלה ושעת הסיום חייבות להיות שונות. לכל היום, הפעילו את "כל היום".',
  'This window crosses midnight: it starts on each selected day and ends the next morning.':
    'חלון הזמן חוצה את חצות: הוא מתחיל בכל יום נבחר ומסתיים למחרת בבוקר.',

  // Project dashboard: resources, apps and API keys
  'Your resources': 'המשאבים שלכם',
  'View all databases': 'צפייה בכל מסדי הנתונים',
  'View all sites': 'צפייה בכל האתרים',
  'Files up to': 'קבצים עד',
  'View all functions': 'צפייה בכל הפונקציות',
  'View all buckets': 'צפייה בכל הבאקטים',
  'View all users': 'צפייה בכל המשתמשים',
  'View all topics': 'צפייה בכל הנושאים',
  'View all API keys': 'צפייה בכל מפתחות ה-API',
  'Failed to load sites': 'טעינת האתרים נכשלה',
  'Failed to load functions': 'טעינת הפונקציות נכשלה',
  'Failed to load buckets': 'טעינת הבאקטים נכשלה',
  'Failed to load users': 'טעינת המשתמשים נכשלה',
  'Failed to load topics': 'טעינת הנושאים נכשלה',
  'Store, query, and sync your app data with a managed database.':
    'אחסון, שאילתות וסנכרון של נתוני האפליקציה שלכם במסד נתונים מנוהל.',
  'Run backend code on HTTP requests, events, or a schedule.':
    'הריצו קוד צד שרת בתגובה לבקשות HTTP, לאירועים או לפי תזמון.',
  'Keep data apart by environment, customer, or workload.':
    'הפרידו נתונים לפי סביבה, לקוח או עומס עבודה.',
  'Deploy another app, a landing page, or your docs.':
    'פרסו אפליקציה נוספת, דף נחיתה או את התיעוד שלכם.',
  'Add a webhook, a scheduled job, or an event handler.':
    'הוסיפו Webhook, משימה מתוזמנת או טיפול באירועים.',
  'Group files with their own permissions and limits.':
    'קבצו קבצים עם הרשאות ומגבלות משלהם.',
  'Add a user by hand, or let people sign up from your app.':
    'הוסיפו משתמש ידנית, או אפשרו הרשמה מהאפליקציה שלכם.',
  'Group subscribers to message them all at once.':
    'קבצו מנויים כדי לשלוח הודעה לכולם בבת אחת.',
  'Add each web, mobile, or desktop app that calls this project.':
    'הוסיפו כל אפליקציית Web, מובייל או דסקטופ שפונה לפרויקט הזה.',
  'Give your servers and scripts scoped access to this project.':
    'העניקו לשרתים ולסקריפטים שלכם גישה לפרויקט הזה עם הרשאות מוגדרות.',
  'Use a key per server or environment, with only the scopes it needs.':
    'השתמשו במפתח נפרד לכל שרת או סביבה, עם ההרשאות הנחוצות בלבד.',
  'Upload and serve files with permissions, encryption, and image previews.':
    'העלו והגישו קבצים עם הרשאות, הצפנה ותצוגות מקדימות לתמונות.',
  'Sign users in with email, OAuth providers, phone, or passkeys.':
    'אפשרו למשתמשים להתחבר עם אימייל, ספקי OAuth, טלפון או מפתחות גישה.',
  'Send email, SMS, and push notifications to your users.':
    'שלחו למשתמשים שלכם אימיילים, הודעות SMS והתראות פוש.',
  'Auto-deploy on every push': 'פריסה אוטומטית בכל push',
  // Identity servers (LDAP)
  'Identity servers': 'שרתי זהויות',
  'Enable LDAP sign-in': 'הפעלת התחברות באמצעות LDAP',
  'When enabled, users can sign in with their directory username and password.':
    'כאשר האפשרות מופעלת, משתמשים יכולים להתחבר עם שם המשתמש והסיסמה שלהם בספרייה.',
  'Tried in order until one answers, up to 10. Pasting an LDAP URL also fills in encryption, port and base DN.':
    'המארחים מנוסים לפי הסדר עד שאחד מהם עונה, עד 10. הדבקת כתובת URL של LDAP ממלאת גם את ההצפנה, הפורט וה-base DN.',
  'Leave empty for 636 with LDAPS, or 389 otherwise.':
    'השאירו ריק עבור 636 עם LDAPS, או 389 אחרת.',
  'Use None only on a trusted private network.':
    'השתמשו ב"ללא" רק ברשת פרטית מהימנה.',
  "Check the directory's certificate before sending any password.":
    'בדיקת התעודה של הספרייה לפני שליחת סיסמה כלשהי.',
  'The CA or self-signed certificate to trust. Leave empty to use the system trust store.':
    'תעודת ה-CA או התעודה בחתימה עצמית שיש לסמוך עליה. השאירו ריק כדי להשתמש במאגר התעודות המהימנות של המערכת.',
  'How long to wait for each answer, from 1 to 30.':
    'כמה זמן להמתין לכל תשובה, בין 1 ל-30.',
  'Service account for the search, or empty for anonymous.':
    'חשבון השירות לחיפוש, או ריק לחיפוש אנונימי.',
  'Never shown again. Re-enter it when the connection changes.':
    'לא מוצגת שוב. הזינו אותה מחדש כשהחיבור משתנה.',
  'Enter the bind password again to save.':
    'הזינו שוב את סיסמת ה-Bind כדי לשמור.',
  'Only its members can sign in. Leave empty to allow everyone.':
    'רק חברי הקבוצה יכולים להתחבר. השאירו ריק כדי לאפשר לכולם.',
  'An ID that never changes, such as entryUUID.':
    'מזהה שאף פעם לא משתנה, כמו entryUUID.',
  'Attribute holding the display name, usually cn.':
    'המאפיין שמכיל את שם התצוגה, בדרך כלל cn.',
  'Attribute holding an E.164 phone number. Optional.':
    'המאפיין שמכיל מספר טלפון בפורמט E.164. אופציונלי.',
  'Using Active Directory?': 'משתמשים ב-Active Directory?',
  'Search identity servers...': 'חיפוש שרתי זהויות...',
  'Identity servers section': 'אזור שרתי זהויות',
  'Identity servers navigation': 'ניווט שרתי זהויות',
  LDAP: 'LDAP',
  'Let users sign in with the credentials of your LDAP directory, such as Active Directory or OpenLDAP.':
    'אפשרו למשתמשים להתחבר עם פרטי האימות של ספריית ה-LDAP שלכם, כמו Active Directory או OpenLDAP.',
  Directory: 'ספרייה',
  Hosts: 'מארחים',
  'Use {dn} as the base DN?': 'להשתמש ב-{dn} בתור base DN?',
  Use: 'שימוש',
  'Verify certificate': 'אימות תעודה',
  'Timeout (seconds)': 'Timeout (שניות)',
  'Certificate (PEM)': 'תעודה (PEM)',
  'Base DN': 'Base DN',
  'Subtree the user search starts from, for example ou=people,dc=example,dc=com.':
    'תת-העץ שממנו מתחיל חיפוש המשתמשים, למשל ou=people,dc=example,dc=com.',
  'Bind DN': 'Bind DN',
  'Bind password': 'סיסמת Bind',
  'User filter': 'מסנן משתמשים',
  'Finds the person signing in. {username} is replaced with what they type.':
    'מאתר את מי שמתחבר. {username} מוחלף במה שהוא מקליד.',
  'The user filter must contain {username}.':
    'מסנן המשתמשים חייב לכלול את {username}.',
  'Sign-in rules': 'כללי התחברות',
  'Attribute mapping': 'מיפוי מאפיינים',
  'ID attribute': 'מאפיין מזהה',
  'Email attribute': 'מאפיין אימייל',
  'Attribute holding the email address, usually mail.':
    'המאפיין שמכיל את כתובת האימייל, בדרך כלל mail.',
  'Name attribute': 'מאפיין שם',
  'Phone attribute': 'מאפיין טלפון',
  'Required group DN': 'DN של קבוצה נדרשת',
  'Port must be between 1 and 65535.': 'הפורט חייב להיות בין 1 ל-65535.',
  'LDAP settings have been updated.': 'הגדרות ה-LDAP עודכנו.',
  'LDAP sign-in has been enabled.': 'ההתחברות דרך LDAP הופעלה.',
  'LDAP sign-in has been disabled.': 'ההתחברות דרך LDAP הושבתה.',
  'Failed to update LDAP settings': 'עדכון הגדרות ה-LDAP נכשל',
  'Test connection': 'בדיקת חיבור',
  'Update the configuration with at least one host and a base DN before testing the connection.':
    'עדכנו את התצורה עם לפחות מארח אחד ו-base DN לפני בדיקת החיבור.',
  'Test LDAP connection': 'בדיקת חיבור LDAP',
  'Checks the configuration saved on this project: it connects to the directory, binds as the service account and reads the base DN.':
    'בודק את התצורה השמורה בפרויקט הזה: מתחבר לספרייה, מבצע bind כחשבון השירות וקורא את ה-base DN.',
  'Unsaved changes in the form are not included: update first to test them.':
    'שינויים שלא נשמרו בטופס לא נכללים: עדכנו קודם כדי לבדוק אותם.',
  'Username (optional)': 'שם משתמש (אופציונלי)',
  'Also looks this user up and checks the required group.':
    'בנוסף מאתר את המשתמש הזה ובודק את הקבוצה הנדרשת.',
  'Password (optional)': 'סיסמה (אופציונלי)',
  'Also verifies the password of that user.':
    'בנוסף מאמת את הסיסמה של אותו משתמש.',
  'Run test': 'הרצת בדיקה',
  'Testing the connection…': 'בודק את החיבור…',
  'Connection, service account and base DN look good.':
    'החיבור, חשבון השירות וה-base DN תקינים.',
  'User found, group check passed, password accepted.':
    'המשתמש נמצא, בדיקת הקבוצה עברה, הסיסמה התקבלה.',
  'User found, group check passed.': 'המשתמש נמצא, בדיקת הקבוצה עברה.',
  'Failed to test the LDAP connection': 'בדיקת חיבור ה-LDAP נכשלה',
  'Add at least one host and a base DN to enable LDAP sign-in.':
    'הוסיפו לפחות מארח אחד ו-base DN כדי להפעיל התחברות דרך LDAP.',
  'Add at least one host and a base DN under Settings > Identity servers to enable LDAP sign-in.':
    'הוסיפו לפחות מארח אחד ו-base DN תחת הגדרות > שרתי זהויות כדי להפעיל התחברות דרך LDAP.',
  // Probe monitors
  'Enter a URL starting with http:// or https://.':
    'הזינו כתובת URL שמתחילה ב-http:// או ב-https://.',
  'Write each header on its own line as Name: value.':
    'כתבו כל כותרת בשורה נפרדת בתבנית Name: value.',
  'Enter status codes between 100 and 599.': 'הזינו קודי סטטוס בין 100 ל-599.',
  'Enter the domain to query.': 'הזינו את הדומיין לשאילתה.',
  'Enter the host to connect to.': 'הזינו את המארח להתחברות.',
  'Enter a port between 1 and 65535.': 'הזינו פורט בין 1 ל-65535.',
  'The timeout must not be longer than the interval.':
    'הזמן הקצוב לא יכול להיות ארוך מהמרווח בין הבדיקות.',
  'Monitor type': 'סוג המוניטור',
  'Expected status codes': 'קודי סטטוס צפויים',
  'Separate codes with commas.': 'הפרידו בין הקודים בפסיקים.',
  'Any 2xx status': 'כל סטטוס 2xx',
  'Certificate expiry warning': 'התראה על תפוגת אישור',
  'Days before an HTTPS certificate expires to fire. 0 never warns early.':
    'כמה ימים לפני תפוגת אישור HTTPS להפעיל התראה. 0 לא מתריע מראש.',
  'One per line, as Name: value.': 'אחת בכל שורה, בתבנית Name: value.',
  'Record type': 'סוג רשומה',
  'Expected answer': 'תשובה צפויה',
  'Leave empty to accept any answer.': 'השאירו ריק כדי לקבל כל תשובה.',
  Resolver: 'שרת DNS',
  "Leave empty to use the server's resolver.":
    'השאירו ריק כדי להשתמש בשרת ה-DNS של השרת.',
  Checks: 'בדיקות',
  'The monitor fires when a check fails, and resolves when one passes again.':
    'המוניטור מופעל כשבדיקה נכשלת, ונסגר כשבדיקה עוברת שוב.',
  'Check every': 'בדיקה כל',
  'Check interval': 'מרווח בין בדיקות',
  'and fail after': 'וכישלון אחרי',
  'Check timeout': 'זמן קצוב לבדיקה',
  'Last check': 'בדיקה אחרונה',
  'Code {code}': 'קוד {code}',
  'Every {interval}, failing after {timeout}':
    'כל {interval}, כישלון אחרי {timeout}',
  Expects: 'מצפה ל',
  Certificate: 'אישור',
  'No certificate seen yet': 'עדיין לא נראה אישור',
  'fires {days} days before it expires': 'מופעל {days} ימים לפני התפוגה',
  'Any answer': 'כל תשובה',
  "The server's resolver": 'שרת ה-DNS של השרת',
  'Checks run on the monitor interval, so this monitor is not being checked.':
    'הבדיקות רצות לפי המרווח של המוניטור, ולכן המוניטור הזה לא נבדק.',
  '{type} check': 'בדיקת {type}',
  'Check that your endpoints respond': 'בדקו שנקודות הקצה שלכם מגיבות',
  '{type} monitor': 'מוניטור {type}',
  'Latest latency': 'זמן תגובה אחרון',
  'Peak latency': 'זמן תגובה מרבי',
  Result: 'תוצאה',
  'Resolves when a check passes again.': 'נסגרת כשבדיקה עוברת שוב.',
  'A monitor raises an alert when its rules hold or its check fails, and resolves it when they recover.':
    'מוניטור מעלה התראה כשהכללים שלו מתקיימים או כשהבדיקה שלו נכשלת, וסוגר אותה כשהמצב חוזר לשגרה.',
  'peak latency': 'זמן תגובה מרבי',
  'Get notified when a URL stops answering with the status you expect, or its certificate is about to expire.':
    'קבלו התראה כשכתובת URL מפסיקה להחזיר את הסטטוס הצפוי, או כשהאישור שלה עומד לפוג.',
  'Get notified when a domain stops resolving, or stops answering with the value you expect.':
    'קבלו התראה כשדומיין מפסיק להיפתר, או מפסיק להחזיר את הערך הצפוי.',
  'Get notified when a host stops accepting connections on a port.':
    'קבלו התראה כשמארח מפסיק לקבל חיבורים בפורט.',
  'Get notified when a mail server stops accepting sessions or its TLS handshake fails.':
    'קבלו התראה כששרת דואר מפסיק לקבל סשנים או כשלחיצת היד של TLS נכשלת.',
  Responding: 'מגיב',
  'Name did not resolve': 'השם לא נפתר',
  'Connection refused': 'החיבור נדחה',
  'Connection timed out': 'הזמן הקצוב לחיבור פג',
  'TLS handshake failed': 'לחיצת היד של TLS נכשלה',
  'TLS certificate expiring': 'אישור TLS עומד לפוג',
  'Unexpected status code': 'קוד סטטוס לא צפוי',
  'Unexpected answer': 'תשובה לא צפויה',
  'Server refused the session': 'השרת דחה את הסשן',
  'Target is in a denied network': 'היעד נמצא ברשת חסומה',
  'Timed out': 'הזמן הקצוב פג',
  'A rule matched': 'אחד הכללים התקיים',
  'Returned {code}': 'הוחזר {code}',
  'Returned {code}, expected {expected}': 'הוחזר {code}, הצפוי היה {expected}',
  'Unexpected status code, expected {expected}':
    'קוד סטטוס לא צפוי, הצפוי היה {expected}',
  'Unexpected answer, expected {expected}':
    'תשובה לא צפויה, הצפויה הייתה {expected}',
  'Look for this request in your logs at the time of the check.':
    'חפשו את הבקשה הזו בלוגים שלכם בזמן הבדיקה.',
  'The request was refused. Check whether a firewall, rate limit or login blocks requests with the user agent Appwrite-Monitors/1.0.':
    'הבקשה סורבה. בדקו אם חומת אש, מגבלת קצב או דרישת התחברות חוסמות בקשות עם סוכן המשתמש Appwrite-Monitors/1.0.',
  'The server reported an error. Look for this request in your logs at the time of the check.':
    'השרת דיווח על שגיאה. חפשו את הבקשה הזו בלוגים שלכם בזמן הבדיקה.',
  'Check that the URL and method are still right and that the page still exists.':
    'בדקו שהכתובת והשיטה עדיין נכונות ושהדף עדיין קיים.',
  'If this status is fine, add it to the statuses the monitor expects.':
    'אם הסטטוס הזה תקין, הוסיפו אותו לסטטוסים שהמוניטור מצפה להם.',
  "Check that the domain's DNS record exists and its nameservers answer.":
    'בדקו שרשומת ה-DNS של הדומיין קיימת וששרתי השמות שלו עונים.',
  'Compare the DNS record with the answer the monitor expects. A recent change can take time to spread.':
    'השוו את רשומת ה-DNS לתשובה שהמוניטור מצפה לה. ייתכן ששינוי אחרון עדיין לא התפשט.',
  'Check that the server is running and that its firewall allows connections on this port.':
    'בדקו שהשרת פועל ושחומת האש שלו מאפשרת חיבורים בפורט הזה.',
  'Check that the certificate is valid and covers this hostname.':
    'בדקו שהאישור תקף ומכסה את שם המארח הזה.',
  'Renew the certificate, or check why its automatic renewal has not run.':
    'חדשו את האישור, או בדקו מדוע החידוש האוטומטי שלו לא פעל.',
  "Look for this session in the mail server's logs at the time of the check.":
    'חפשו את הסשן הזה בלוגים של שרת הדואר בזמן הבדיקה.',
  'Monitors cannot reach private or reserved addresses. Use a public address.':
    'מוניטורים אינם יכולים להגיע לכתובות פרטיות או שמורות. השתמשו בכתובת ציבורית.',
  "The target did not finish answering within the monitor's timeout. Look for slow requests at the time of the check.":
    'היעד לא סיים לענות בתוך הזמן הקצוב של המוניטור. חפשו בקשות איטיות בזמן הבדיקה.',
  "Compare the check with the rules in the monitor's settings.":
    'השוו את הבדיקה לכללים שבהגדרות המוניטור.',
  '30 seconds': '30 שניות',
  '1 minute': 'דקה',
  '5 seconds': '5 שניות',
  '10 seconds': '10 שניות',
  'From the port': 'לפי הפורט',
  'Upgrade with STARTTLS': 'שדרוג עם STARTTLS',
  'Implicit TLS': 'TLS מובנה',
  'Days older than 180 days show daily totals':
    'ימים שלפני יותר מ-180 יום מוצגים כסיכומים יומיים',
  'Imported data is only available by day':
    'נתונים מיובאים זמינים רק לפי יום',
  "Imported data isn't included with these filters":
    'נתונים מיובאים לא נכללים עם המסננים האלה',
  'This view covers the last 180 days only':
    'התצוגה הזו כוללת רק את 180 הימים האחרונים',
  'Hourly charts and some filters need event detail, which is kept for 180 days.':
    'תרשימים לפי שעה וחלק מהמסננים צריכים את פרטי האירועים, שנשמרים 180 יום.',
  'Add note': 'הוספת הערה',
  'Edit note': 'עריכת הערה',
  'Delete note': 'מחיקת הערה',
  'Show notes': 'הצגת הערות',
  'Note added': 'ההערה נוספה',
  'Note updated': 'ההערה עודכנה',
  'Note deleted': 'ההערה נמחקה',
  'Note text': 'תוכן ההערה',
  'Notes mark releases, campaigns or incidents on the chart for everyone in the project.':
    'הערות מסמנות על הגרף גרסאות, קמפיינים או תקלות, לכל מי שבפרויקט.',
  'Launched the new pricing page': 'השקנו את דף המחירים החדש',
  'The note is removed from the chart for everyone.':
    'ההערה תוסר מהגרף עבור כולם.',
  'Former member': 'חבר לשעבר',
  Notes: 'הערות',
  Escalations: 'הסלמות',
  Escalation: 'הסלמה',
  Escalating: 'בהסלמה',
  'Alert when the value is': 'להתריע כשהערך',
  'Counted over': 'נספר לאורך',
  'Undo acknowledgement': 'ביטול האישור',
  'Someone needs to act now, even at night.':
    'מישהו צריך לפעול עכשיו, גם בלילה.',
  'The push plays a siren through silent mode and Do Not Disturb.':
    'ההתראה משמיעה צפירה גם במצב שקט ובמצב נא לא להפריע.',
  'Every level is emailed, shown in the console and pushed to phones, with the level in the title. Webhooks and functions receive it with the alert events. A critical push rings only on phones that allowed critical alerts.':
    'כל רמה נשלחת באימייל, מוצגת בקונסול ונשלחת כהתראה לטלפונים, עם הרמה בכותרת. Webhooks ופונקציות מקבלים אותה עם אירועי ההתראה. התראה קריטית מצלצלת רק בטלפונים שאישרו התראות קריטיות.',
  'Notify roles once': 'להודיע לתפקידים פעם אחת',
  'Select an escalation.': 'יש לבחור הסלמה.',
  'Each step of the escalation is notified in turn until someone acknowledges the alert.':
    'כל שלב בהסלמה מקבל התראה בתורו, עד שמישהו מאשר את ההתראה.',
  'Create an escalation': 'יצירת הסלמה',
  'Manage escalations': 'ניהול הסלמה',
  'Could not load escalations.': 'לא ניתן היה לטעון את ההסלמה.',
  'Your organization has no escalations yet.': 'לארגון שלך עדיין אין הסלמה.',
  'Select an escalation': 'בחירת הסלמה',
  'repeats {count}×': 'חוזרת {count}×',
  'Acknowledging stops the escalation. It keeps firing until its monitor recovers.':
    'אישור עוצר את ההסלמה. ההתראה ממשיכה לפעול עד שהמוניטור מתאושש.',
  'No step notified yet': 'עדיין לא נשלחה התראה לאף שלב',
  'Step {step} of {total}': 'שלב {step} מתוך {total}',
  Notified: 'נשלח',
  'Step {step}': 'שלב {step}',
  'round {round}': 'סבב {round}',
  'Stopped, acknowledged': 'נעצרה, אושרה',
  'Stopped, resolved': 'נעצרה, נפתרה',
  'All steps notified': 'כל השלבים קיבלו התראה',
  'Escalation has been deleted': 'ההסלמה נמחקה',
  'Monitors use this escalation. Move them to another escalation or to roles first.':
    'מוניטורים משתמשים בהסלמה הזו. יש להעביר אותם קודם להסלמה אחרת או לתפקידים.',
  'Failed to delete escalation': 'מחיקת ההסלמה נכשלה',
  'Notify your team step by step until someone acknowledges the alert. Pick an escalation on any monitor.':
    'להודיע לצוות שלב אחר שלב עד שמישהו מאשר את ההתראה. ניתן לבחור הסלמה בכל מוניטור.',
  'No escalations yet.': 'עדיין אין הסלמה.',
  'Delete escalation': 'מחיקת הסלמה',
  'Add members': 'הוספת חברים',
  'Enter a name.': 'יש להזין שם.',
  'Each step needs a role or a member.': 'כל שלב צריך תפקיד או חבר.',
  'Escalation has been updated': 'ההסלמה עודכנה',
  'Escalation has been created': 'ההסלמה נוצרה',
  'Failed to update escalation': 'עדכון ההסלמה נכשל',
  'Failed to create escalation': 'יצירת ההסלמה נכשלה',
  'Edit escalation': 'עריכת הסלמה',
  'Create escalation': 'יצירת הסלמה',
  'Steps are notified in turn until someone acknowledges the alert.':
    'השלבים מקבלים התראה בתורם, עד שמישהו מאשר את ההתראה.',
  'On-call': 'תורנות',
  'Remove step {step}': 'הסרת שלב {step}',
  'Seconds to wait': 'שניות המתנה',
  'seconds after the alert fires': 'שניות אחרי שההתראה מופעלת',
  'seconds after the previous step': 'שניות אחרי השלב הקודם',
  'Add step': 'הוספת שלב',
  Once: 'פעם אחת',
  '{count} times': '{count} פעמים',
  "Starts again from the first step, a monitor's cooldown after the last one.":
    'מתחילה שוב מהשלב הראשון, פרק הצינון של המוניטור אחרי השלב האחרון.',
  now: 'עכשיו',
  'after {delay}': 'אחרי {delay}',
  'analytics properties': 'נכסי אנליטיקה',
  'analytics property': 'נכס אנליטיקה',
  'per project.': 'לכל פרויקט.',
  'to create another.': 'כדי ליצור נכס נוסף.',
  'to enable analytics on this site.': 'כדי להפעיל אנליטיקה באתר הזה.',
  'Your plan checks at most every {interval}.':
    'בתוכנית שלך הבדיקות רצות לכל היותר פעם ב-{interval}.',
  'Synthetic checks: {used} of {limit} allowed on your plan.':
    'בדיקות סינתטיות: {used} מתוך {limit} שהתוכנית שלך מאפשרת.',
  'Synthetic checks: {used} of {included} included.':
    'בדיקות סינתטיות: {used} מתוך {included} כלולות בתוכנית.',
  'Each extra check costs {price} per month.':
    'כל בדיקה נוספת עולה {price} לחודש.',
  'Upgrade your plan to add more synthetic checks.':
    'כדי להוסיף בדיקות סינתטיות, יש לשדרג את התוכנית.',
  'HTTP, DNS, TCP and SMTP monitors are available on paid plans.':
    'מוניטורים מסוג HTTP, DNS, TCP ו-SMTP זמינים בתוכניות בתשלום.',
  'Escalations: {used} of {limit} allowed on your plan.':
    'הסלמות: {used} מתוך {limit} שהתוכנית שלך מאפשרת.',
  'On-call responders: {used} of {included} included.':
    'כוננים: {used} מתוך {included} כלולים בתוכנית.',
  'Each extra responder costs {price} per month.':
    'כל כונן נוסף עולה {price} לחודש.',
  'Upgrade your plan to create more escalations.':
    'כדי ליצור הסלמות נוספות, יש לשדרג את התוכנית.',
  'Your plan allows up to {count} steps per escalation.':
    'התוכנית שלך מאפשרת עד {count} שלבים בכל הסלמה.',
  'Upgrade your plan to repeat escalations.':
    'כדי לחזור על הסלמות, יש לשדרג את התוכנית.',
  'Usage monitors: {used} of {limit} allowed on your plan.':
    'מוניטורי שימוש: {used} מתוך {limit} שהתוכנית שלך מאפשרת.',
  'Upgrade your plan to add more usage monitors.':
    'כדי להוסיף מוניטורי שימוש, יש לשדרג את התוכנית.',
  // Analytics for signed-in users
  'Signed-in users, ranked by visits': 'משתמשים מחוברים, לפי מספר הביקורים',
  'View user': 'הצגת המשתמש',
  'Could not load analytics': 'לא ניתן לטעון את האנליטיקה',
  'No analytics yet': 'אין עדיין אנליטיקה',
  "Add an analytics property and turn on User identification to see each signed-in user's pages and events here.":
    'הוסיפו נכס אנליטיקה והפעילו זיהוי משתמשים כדי לראות כאן את הדפים והאירועים של כל משתמש מחובר.',
  'Add analytics': 'הוספת אנליטיקה',
  'Link {name} to their analytics': 'קישור {name} לנתוני האנליטיקה שלו',
  "Turn on User identification in a property's settings to record the signed-in user on every event, so their pages, events and sessions show here.":
    'הפעילו זיהוי משתמשים בהגדרות הנכס כדי לתעד את המשתמש המחובר בכל אירוע, כך שהדפים, האירועים והסשנים שלו יוצגו כאן.',
  'Open property settings': 'פתיחת הגדרות הנכס',
  'Last active': 'פעילות אחרונה',
  Calls: 'קריאות',
  'Active days': 'ימים פעילים',
  'No events from this user in the last 30 days':
    'אין אירועים מהמשתמש הזה ב-30 הימים האחרונים',
  '30 days ago': 'לפני 30 יום',
  'No custom events': 'אין אירועים מותאמים',
  'No model calls': 'אין קריאות למודלים',
  'No screens viewed': 'לא נצפו מסכים',
  'No pages viewed': 'לא נצפו דפים',
  'View in analytics': 'הצגה באנליטיקה',
  'New installs and updates of your app': 'התקנות ועדכונים חדשים של האפליקציה',
  'Add the latest tracking SDK to your app to count installs and updates.':
    'הוסיפו את ה-SDK העדכני למעקב לאפליקציה כדי לספור התקנות ועדכונים.',
  'Pushes received on devices, and how many were opened':
    'התראות שהתקבלו במכשירים, וכמה מהן נפתחו',
  'No push notifications tracked yet': 'עדיין לא נמדדו התראות פוש',
  'Pushes sent with Messaging show their reach and opens here once the tracking SDK is in your app.':
    'התראות שנשלחו דרך Messaging יציגו כאן את ההגעה והפתיחות שלהן כשה-SDK למעקב יהיה באפליקציה.',
  'Open Messaging': 'פתיחת Messaging',
  Received: 'התקבלו',
  Opened: 'נפתחו',
  'Open rate': 'שיעור פתיחה',
  Rate: 'שיעור',
  'No pushes with a message ID in this range':
    'אין התראות עם מזהה הודעה בטווח הזה',
  '{count} delivered': '{count} נמסרו',
  Newest: 'החדשות ביותר',
  'Most opened': 'הנפתחות ביותר',
  'Sort messages': 'מיון הודעות',
  'Filter messages...': 'סינון הודעות...',
  'No messages match this filter': 'אין הודעות שתואמות לסינון הזה',
  '1 message': 'הודעה אחת',
  '{count} messages': '{count} הודעות',
  'Messages with pushes in this range': 'הודעות עם התראות בטווח הזה',
  'View message': 'הצגת ההודעה',
  Views: 'צפיות',
  'Last seen': 'נראה לאחרונה',
  'Not in this period': 'לא בתקופה הזו',
  'of {count}': 'מתוך {count}',
  'Events per day, last 30 days': 'אירועים ליום, 30 הימים האחרונים',
  Properties: 'נכסים',
  'Where this user was active, last 30 days':
    'היכן המשתמש היה פעיל, 30 הימים האחרונים',
  'No activity': 'אין פעילות',
  'No locations': 'אין מיקומים',
  'No sources': 'אין מקורות',
  'No browsers': 'אין דפדפנים',
  'No operating systems': 'אין מערכות הפעלה',
  'No devices': 'אין מכשירים',
  'No OS versions': 'אין גרסאות מערכת הפעלה',
  views: 'צפיות',
  'signed in': 'מחוברים',
  'Signed in now': 'מחוברים עכשיו',
  'and {count} more': 'ועוד {count}',
  // Runtime logs
  '1 line': 'שורה אחת',
  '1 line loaded': 'נטענה שורה אחת',
  'All levels': 'כל הרמות',
  'All resources': 'כל המשאבים',
  'All sites': 'כל האתרים',
  'All streams': 'כל הסטרימים',
  'Copy line': 'העתקת השורה',
  'Could not copy to the clipboard': 'ההעתקה ללוח נכשלה',
  'Could not load logs': 'טעינת הלוגים נכשלה',
  Debug: 'דיבאג',
  'Details for log line': 'פרטי שורת הלוג',
  'Drag across the bars to zoom in': 'גררו על העמודות כדי להתמקד בטווח',
  'Every line in this time range is loaded': 'כל השורות בטווח הזמן הזה נטענו',
  Fields: 'שדות',
  'ID copied': 'המזהה הועתק',
  'JSON copied': 'ה-JSON הועתק',
  'Last 15 minutes': '15 הדקות האחרונות',
  'Line copied': 'השורה הועתקה',
  'Live tail paused on an error and will retry:':
    'המעקב החי נעצר בגלל שגיאה וינסה שוב:',
  'Load older': 'טעינת שורות ישנות יותר',
  'Log ID': 'מזהה לוג',
  'Log line': 'שורת לוג',
  'Log volume': 'נפח לוגים',
  'Message copied': 'ההודעה הועתקה',
  'Newer line': 'שורה חדשה יותר',
  'No lines in this time range': 'אין שורות בטווח הזמן הזה',
  'No matching lines': 'אין שורות תואמות',
  'No resources found': 'לא נמצאו משאבים',
  'Older line': 'שורה ישנה יותר',
  'Only the lines loaded so far are searched and filtered. Load older lines or widen the time range to search further back.':
    'החיפוש והסינון חלים רק על השורות שנטענו עד עכשיו. טענו שורות ישנות יותר או הרחיבו את טווח הזמן כדי לחפש אחורה יותר.',
  'Only this resource': 'רק המשאב הזה',
  'Open function': 'פתיחת הפונקציה',
  'Open site': 'פתיחת האתר',
  'Reset zoom': 'איפוס זום',
  'Search logs': 'חיפוש בלוגים',
  'Search resources': 'חיפוש משאבים',
  'The line names no level, so stderr counts as an error.':
    'בשורה לא מצוינת רמה, ולכן stderr נחשב לשגיאה.',
  'The line names no level, so stdout counts as info.':
    'בשורה לא מצוינת רמה, ולכן stdout נחשב למידע.',
  'Wrap lines': 'גלישת שורות',
  'is any of': 'אחד מ-',
  '{count} lines': '{count} שורות',
  '{count} lines loaded': 'נטענו {count} שורות',
  '{count} on stderr': '{count} ב-stderr',
  '{shown} of {loaded} loaded lines': '{shown} מתוך {loaded} השורות שנטענו',
  'Older than your plan keeps logs': 'ישן יותר ממה שהתוכנית שלכם שומרת',
  'Your plan keeps logs for a limited time. Pick a more recent range, or upgrade your plan for longer retention.':
    'התוכנית שלכם שומרת לוגים לזמן מוגבל. בחרו טווח עדכני יותר, או שדרגו את התוכנית לשמירה ארוכה יותר.',
  'Show the last 24 hours': 'הצגת 24 השעות האחרונות',
  "Your project's runtime logs": 'לוגי זמן הריצה של הפרויקט',
  'Lines your functions, sites and dedicated databases write show up here within seconds, ready to search, filter and inspect. Nothing has been written in the last 24 hours.':
    'השורות שהפונקציות, האתרים ומסדי הנתונים הייעודיים שלכם כותבים יופיעו כאן תוך שניות, מוכנות לחיפוש, לסינון ולבדיקה. לא נכתב דבר ב-24 השעות האחרונות.',
  'Nothing was written in this range. Pick a longer one to look further back.':
    'לא נכתב דבר בטווח הזה. בחרו טווח ארוך יותר כדי להסתכל אחורה.',
  "Logs may not be collected in this project's region yet.":
    'ייתכן שעדיין לא נאספים לוגים באזור של הפרויקט הזה.',
  'Every line, as it is written': 'כל שורה, ברגע שנכתבת',
  'What your functions, sites and dedicated databases write to stdout and stderr lands here, newest first. Turn on Live to follow along.':
    'מה שהפונקציות, האתרים ומסדי הנתונים הייעודיים שלכם כותבים ל-stdout ול-stderr מגיע לכאן, מהחדש לישן. הפעילו Live כדי לעקוב בזמן אמת.',
  'Narrow it down': 'צמצום התוצאות',
  'Filter by resource, level, stream and time, or search the lines you have loaded.':
    'סננו לפי משאב, רמה, סטרים וזמן, או חפשו בשורות שנטענו.',
  'Inspect any line': 'בדיקת כל שורה',
  'Open a line to read its fields, where it ran, and the line exactly as it was written.':
    'פתחו שורה כדי לקרוא את השדות שלה, היכן היא רצה, ואת השורה בדיוק כפי שנכתבה.',
  'No logs in this time range': 'אין לוגים בטווח הזמן הזה',
  'Lines your functions, sites and databases write to stdout and stderr show up here.':
    'השורות שהפונקציות, האתרים ומסדי הנתונים שלכם כותבים ל-stdout ול-stderr יופיעו כאן.',
  'Lines your function writes to stdout and stderr show up here.':
    'השורות שהפונקציה שלכם כותבת ל-stdout ול-stderr יופיעו כאן.',
  'Lines your site writes to stdout and stderr show up here.':
    'השורות שהאתר שלכם כותב ל-stdout ול-stderr יופיעו כאן.',
  'Lines your database writes show up here.':
    'השורות שמסד הנתונים שלכם כותב יופיעו כאן.',
  'App version': 'גרסת האפליקציה',
  'All versions': 'כל הגרסאות',
  Releases: 'גרסאות שפורסמו',
  'Share of active users': 'חלק מהמשתמשים הפעילים',
  'First seen': 'נראתה לראשונה',
  'Sessions per user': 'סשנים למשתמש',
  'Events per session': 'אירועים לסשן',
  'No events with an appVersion prop in this range':
    'אין בטווח הזה אירועים עם המאפיין appVersion',
  'Order unknown: some versions have no first-seen date':
    'הסדר לא ידוע: לחלק מהגרסאות אין תאריך הופעה ראשונה',
  'Newest first. Red cells are worse than the release before.':
    'מהחדשה לישנה. תאים באדום גרועים יותר מאשר בגרסה הקודמת.',
  'Version adoption': 'אימוץ גרסאות',
  'share of daily active users': 'חלק מהמשתמשים הפעילים בכל יום',
  'share of daily active users since {date}':
    'חלק מהמשתמשים הפעילים בכל יום מאז {date}',
  'share of hourly active users': 'חלק מהמשתמשים הפעילים בכל שעה',
  'Older versions': 'גרסאות ישנות יותר',
  'No active users': 'אין משתמשים פעילים',
  Stage: 'שלב',
  Adopted: 'אומצה',
  'Rolling out': 'בהפצה',
  Superseded: 'הוחלפה',
  'Low adoption': 'אימוץ נמוך',
  'Show only this version': 'הצגת הגרסה הזו בלבד',
  '{shown} of {total} releases': '{shown} מתוך {total} גרסאות',
  'Show this version in Overview': 'הצגת הגרסה הזו בסקירה הכללית',
  '{version} reached {share} of active users in {duration}.':
    '{version} הגיעה ל-{share} מהמשתמשים הפעילים תוך {duration}.',
  '{version} is on {share} of active users.':
    '{version} נמצאת אצל {share} מהמשתמשים הפעילים.',
  '{metric} went from {before} to {after} compared with {version}.':
    '{metric}: מ-{before} ל-{after} בהשוואה ל-{version}.',
  '{count} hours': '{count} שעות',
  '{count} days': '{count} ימים',
  '{count} releases': '{count} גרסאות',
  'Release {version}': 'גרסה {version}',
  'Show releases': 'הצגת הגרסאות',
  'Hide releases': 'הסתרת הגרסאות',
  // Project activation bar (project header)
  'Project activation': 'הפעלת הפרויקט',
  'Project created': 'הפרויקט נוצר',
  'Hide for 24 hours': 'הסתרה ל-24 שעות',
  'First request received.': 'הבקשה הראשונה התקבלה.',
  'Prompt copied. Paste it into your coding agent.':
    'הפרומפט הועתק. הדביקו אותו בסוכן הקוד שלכם.',
  'Your app reached Appwrite through the SDK.':
    'האפליקציה שלכם התחברה ל-Appwrite דרך ה-SDK.',
  'Your coding agent reached Appwrite through MCP.':
    'סוכן הקוד שלכם התחבר ל-Appwrite דרך MCP.',
  '{amount} in credits pending.': '{amount} בקרדיטים ממתינים לכם.',
  '{amount} in credits added to your organization.':
    '{amount} בקרדיטים נוספו לארגון שלכם.',
  'Your project is live.': 'הפרויקט שלכם באוויר.',
  'Waiting for your first request.': 'ממתינים לבקשה הראשונה שלכם.',
  'Connect with an SDK': 'חיבור עם SDK',
  'Connect with MCP': 'חיבור עם MCP',
  'Copy MCP prompt': 'העתקת פרומפט ל-MCP',
  'Your agent is connected to Appwrite MCP. Paste this prompt into it to build your first app.':
    'הסוכן שלכם מחובר ל-Appwrite MCP. הדביקו בו את הפרומפט הזה כדי לבנות את האפליקציה הראשונה שלכם.',
  // Monitors: Uptime
  'How reliable your endpoints were: uptime against your target, the downtime it still allows, and how fast incidents were resolved.':
    'עד כמה נקודות הקצה שלכם היו אמינות: זמינות מול היעד, זמן ההשבתה שעוד מותר, וכמה מהר נפתרו תקריות.',
  'See how reliable your endpoints are': 'ראו עד כמה נקודות הקצה שלכם אמינות',
  'Add an HTTP, DNS, TCP or SMTP check. Its uptime, incidents and error budget show up here as soon as it runs.':
    'הוסיפו בדיקת HTTP, DNS, TCP או SMTP. הזמינות, התקריות ותקציב השגיאות שלה יופיעו כאן מיד כשתרוץ.',
  'Create endpoint check': 'יצירת בדיקת נקודת קצה',
  "Couldn't load uptime": 'לא ניתן לטעון את נתוני הזמינות',
  "We couldn't fetch the alert history. Check your connection and try again.":
    'לא הצלחנו לטעון את היסטוריית ההתראות. בדקו את החיבור ונסו שוב.',
  'All endpoints are up': 'כל נקודות הקצה זמינות',
  '{name} is down': '{name} לא זמין',
  '{count} of {total} endpoints are down':
    '{count} מתוך {total} נקודות קצה לא זמינות',
  'Waiting for the first checks': 'ממתין לבדיקות הראשונות',
  'All endpoint checks are paused': 'כל הבדיקות של נקודות הקצה מושהות',
  '1 endpoint': 'נקודת קצה אחת',
  '{count} endpoints': '{count} נקודות קצה',
  '{count} paused': '{count} מושהות',
  'Uptime target': 'יעד זמינות',
  'Meets {target} target': 'עומד ביעד {target}',
  'Below {target} target': 'מתחת ליעד {target}',
  'Error budget': 'תקציב שגיאות',
  '{target} target': 'יעד {target}',
  '{duration} left': 'נותרו {duration}',
  '{duration} over': 'חריגה של {duration}',
  '{used} of {allowed} allowed downtime used':
    'נוצלו {used} מתוך {allowed} של זמן השבתה מותר',
  'No checks ran in this period': 'לא רצו בדיקות בתקופה הזו',
  Incidents: 'תקריות',
  Downtime: 'זמן השבתה',
  'Mean time to recover': 'זמן התאוששות ממוצע',
  'Longest incident': 'התקרית הארוכה ביותר',
  'Last incident': 'תקרית אחרונה',
  'Uptime of each endpoint check over the selected period. Select one to see its alerts.':
    'הזמינות של כל בדיקת נקודת קצה בתקופה שנבחרה. בחרו אחת כדי לראות את ההתראות שלה.',
  'Certificate expires in {count} days': 'התעודה תפוג בעוד {count} ימים',
  'An endpoint counts as down from the check that fired its alert until the check that resolved it. Time before a check was created is not counted, and paused checks are left out of the totals.':
    'נקודת קצה נחשבת לא זמינה מהבדיקה שהפעילה את ההתראה שלה ועד הבדיקה שסגרה אותה. הזמן שלפני יצירת הבדיקה אינו נספר, ובדיקות מושהות אינן נכללות בסיכומים.',
  Up: 'זמין',
  Degraded: 'מוגבל',
  Outage: 'השבתה',
  'Down for': 'לא זמין במשך',
  'Endpoints affected': 'נקודות קצה שנפגעו',
  'The operation already finished.': 'הפעולה כבר הסתיימה.',
  'Scan the collection and its indexes for corruption and inconsistencies. The standard check runs in the background without blocking reads and writes. The full check is slower and locks the collection while it runs.':
    'סרקו את האוסף ואת האינדקסים שלו כדי לאתר נתונים פגומים וחוסר עקביות. הבדיקה הרגילה רצה ברקע בלי לחסום קריאות וכתיבות. הבדיקה המלאה איטית יותר ונועלת את האוסף בזמן שהיא רצה.',
}
