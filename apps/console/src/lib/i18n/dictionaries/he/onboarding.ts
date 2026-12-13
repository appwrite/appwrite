/**
 * Hebrew translations for the new-account onboarding flow (/onboarding).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heOnboardingDictionary: Record<string, string> = {
  // Frame
  'Final step': 'שלב אחרון',
  'Step {current} of {total}': 'שלב {current} מתוך {total}',
  "You're all set. Happy building!": 'הכול מוכן, אפשר להתחיל לבנות!',

  // Step 1: community
  'Welcome to Appwrite': 'ברוכים הבאים ל-Appwrite',
  'Join the developers building with Appwrite: get help, follow launches, and help more people find us.':
    'הצטרפו למפתחים שבונים עם Appwrite: קבלו עזרה, עקבו אחרי השקות ועזרו לעוד אנשים למצוא אותנו.',
  'Your account is ready to build on.': 'החשבון שלכם מוכן לבנייה.',
  '{amount} credits added': 'נוספו {amount} בקרדיטים',
  '+{amount} credits': '+{amount} בקרדיטים',
  'Earn {amount} in credits for each, up to {total}.':
    'קבלו {amount} בקרדיטים על כל אחד, עד {total}.',
  '{earned} of {total} in credits earned.':
    'צברתם {earned} מתוך {total} בקרדיטים.',
  'Credits are added to your organization and apply when you upgrade to Pro. They stay valid for 6 months.':
    'הקרדיטים נוספים לארגון שלכם ומנוצלים כשתשדרגו ל-Pro. הם בתוקף ל-6 חודשים.',
  '{amount} added': 'נוספו {amount}',
  '{amount} pending': '{amount} ממתינים',
  '{amount} in credits added': 'נוספו {amount} בקרדיטים',
  '{amount} in credits pending': '{amount} בקרדיטים ממתינים לכם',
  'They are in your organization, ready for when you upgrade.':
    'הם כבר בארגון שלכם, מוכנים לשדרוג.',
  '{done} of {total} done': '{done} מתוך {total} הושלמו',
  'Sign in to Appwrite from your agent over MCP.':
    'התחברו ל-Appwrite מהסוכן שלכם דרך MCP.',
  'Make your first API request': 'שלחו את בקשת ה-API הראשונה שלכם',
  'From your app with an SDK, or from your agent with a prompt.':
    'מהאפליקציה שלכם עם SDK, או מהסוכן שלכם עם פרומפט.',
  'Added to your organization as soon as each step happens.':
    'נוספים לארגון שלכם ברגע שכל שלב מתבצע.',
  'Both happen on the last step, once your project is ready.':
    'שניהם מתבצעים בשלב האחרון, אחרי שהפרויקט שלכם מוכן.',
  'Join {count} developers who starred the open source code.':
    'הצטרפו ל-{count} מפתחים שנתנו כוכב לקוד הפתוח.',
  Star: 'תנו כוכב',
  Starred: 'נתתם כוכב',
  'Get help and meet {count} developers building with Appwrite.':
    'קבלו עזרה והכירו {count} מפתחים שבונים עם Appwrite.',
  Join: 'הצטרפות',
  'Follow us on X': 'עקבו אחרינו ב-X',
  'Launches, tips, and product news for {count} followers.':
    'השקות, טיפים וחדשות מוצר ל-{count} עוקבים.',
  Follow: 'מעקב',
  Following: 'במעקב',
  'Follow us on LinkedIn': 'עקבו אחרינו ב-LinkedIn',
  'Company news, events, and open roles.':
    'חדשות החברה, אירועים ומשרות פתוחות.',
  'Subscribe on YouTube': 'הירשמו לערוץ ב-YouTube',
  'Tutorials, launches, and demos for {count} subscribers.':
    'מדריכים, השקות והדגמות ל-{count} מנויים.',
  Subscribe: 'הרשמה',
  Subscribed: 'רשומים',

  // Step 2: source
  'How did you first hear about us?': 'איך שמעתם עלינו לראשונה?',
  'Help us understand how developers discover Appwrite.':
    'עזרו לנו להבין איך מפתחים מגלים את Appwrite.',
  'Pick an option to continue': 'בחרו אפשרות כדי להמשיך',
  'Search engine (Google, Bing)': 'מנוע חיפוש (Google, Bing)',
  'AI assistant (ChatGPT, Claude, Perplexity)':
    'עוזר AI (ChatGPT, Claude, Perplexity)',
  'Coding agent (Claude Code, Codex, Grok Build)':
    'סוכן פיתוח (Claude Code, Codex, Grok Build)',
  'Blog, docs, or tutorial': 'בלוג, תיעוד או מדריך',
  'Social media (X, LinkedIn, Reddit)': 'רשתות חברתיות (X, LinkedIn, Reddit)',
  YouTube: 'YouTube',
  'Friend or colleague': 'חבר או עמית',
  'Event or hackathon': 'אירוע או האקתון',
  'An ad': 'פרסומת',
  'Please specify': 'פרטו כאן',
  'What did you ask it? Paste your prompt if you have it (optional).':
    'מה שאלתם? הדביקו את הפרומפט אם הוא שמור אצלכם (לא חובה).',
  'e.g. best open source backend for a Next.js app with auth and a database':
    'למשל: הבקאנד הטוב ביותר בקוד פתוח לאפליקציית Next.js עם אימות ומסד נתונים',
  'Your prompt': 'הפרומפט שלכם',

  // Step 3: role
  'Who are you building for?': 'בשביל מי אתם בונים?',
  'Pick the closest fit so we can tailor examples and docs to your work.':
    'בחרו את ההתאמה הקרובה ביותר כדי שנתאים דוגמאות ותיעוד לעבודה שלכם.',
  'Pick the closest fit to continue': 'בחרו את ההתאמה הקרובה ביותר כדי להמשיך',
  'My own projects': 'הפרויקטים שלי',
  'A startup': 'סטארטאפ',
  'An established company': 'חברה ותיקה',
  'Clients (agency or freelance)': 'לקוחות (סוכנות או פרילנס)',
  'School or a course': 'לימודים או קורס',
  'What are you building?': 'מה אתם בונים?',
  'Pick all that apply.': 'בחרו את כל מה שמתאים.',
  'Pick what you are building to continue': 'בחרו מה אתם בונים כדי להמשיך',
  'SaaS or B2B product': 'מוצר SaaS או B2B',
  'AI app or agent': 'אפליקציית AI או סוכן',
  'Internal tool or dashboard': 'כלי פנימי או דשבורד',
  'Website or landing page': 'אתר או דף נחיתה',
  'Online store or marketplace': 'חנות אונליין או מרקטפלייס',
  'Social or chat app': 'אפליקציה חברתית או צ׳אט',
  'Backend for an existing app': 'בקאנד לאפליקציה קיימת',
  'Something else': 'משהו אחר',

  // Step 4: project
  'Choose a project': 'בחרו פרויקט',
  'Pick the project to connect.': 'בחרו את הפרויקט לחיבור.',
  'Closest to you': 'הכי קרוב אליכם',
  'Pick the region closest to your users. You cannot move a project later.':
    'בחרו את האזור הקרוב ביותר למשתמשים שלכם. לא ניתן להעביר את הפרויקט מאוחר יותר.',
  'Included in every project': 'כלול בכל פרויקט',
  'Sessions, OAuth2, MFA, JWTs, and team roles':
    'סשנים, OAuth2, MFA, JWT ותפקידי צוות',
  'Relational, document, vector, Postgres, and MySQL':
    'רלציוני, מסמכים, וקטורים, Postgres ו-MySQL',
  'WebSocket events for every change, plus presence':
    'אירועי WebSocket על כל שינוי, וגם נוכחות',
  'Resumable uploads and on-the-fly image transforms':
    'העלאות שניתן לחדש והמרות תמונה בזמן אמת',
  'Transcoding to adaptive HLS, DASH, and CMAF':
    'קידוד ל-HLS, DASH ו-CMAF אדפטיביים',
  'Containers triggered by HTTP, cron, events, or email':
    'קונטיינרים שמופעלים על ידי HTTP, cron, אירועים או אימייל',
  'Email, SMS, and push with topics and scheduling':
    'אימייל, SMS ו-Push עם נושאים ותזמון',
  'SSR and static apps from Git, with branch previews':
    'אפליקציות SSR וסטטיות מ-Git, עם תצוגות מקדימות לכל ענף',
  'Threshold alerts on any project usage metric':
    'התראות סף על כל מדד שימוש בפרויקט',
  'Your role cannot create projects in this organization. Continue, then ask an owner to create one or to change your role.':
    'התפקיד שלכם לא מאפשר ליצור פרויקטים בארגון הזה. המשיכו, ואז בקשו מבעלים ליצור פרויקט או לשנות את התפקיד שלכם.',

  // Step 5: connect
  'Connect Appwrite to your agent': 'חברו את Appwrite לסוכן שלכם',
  'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites in {project}.':
    'תנו לסוכן הפיתוח או לאפליקציה שלכם חיבור אחד לאימות, למסדי נתונים, לאחסון, לפונקציות ולאתרים ב-{project}.',
  'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites.':
    'תנו לסוכן הפיתוח או לאפליקציה שלכם חיבור אחד לאימות, למסדי נתונים, לאחסון, לפונקציות ולאתרים.',
  'How will you build with Appwrite?': 'איך תבנו עם Appwrite?',
  'Choose how you will build to continue': 'בחרו איך תבנו כדי להמשיך',
  'With an AI agent': 'עם סוכן AI',
  'Claude Code, Codex, Grok Build, and more':
    'Claude Code, Codex, Grok Build ועוד',
  'With the SDKs and API': 'עם ה-SDKs וה-API',
  'Web, mobile, and server SDKs, or REST': 'SDKs לווב, למובייל ולשרת, או REST',
  'Connect via MCP': 'חיבור דרך MCP',
  'Connect your Appwrite account from your coding agent. It signs in with your browser, so there is no API key to manage.':
    'חברו את חשבון ה-Appwrite שלכם מסוכן הפיתוח. ההתחברות מתבצעת בדפדפן, כך שאין מפתח API לנהל.',
  'Waiting for your agent': 'ממתין לסוכן שלכם',
  'Waiting for your first request': 'ממתינים לבקשה הראשונה שלכם',
  'Request received': 'הבקשה התקבלה',
  'Install in {app}': 'התקנה ב-{app}',
  'Your first prompt': 'הפרומפט הראשון שלכם',
  'Your project': 'הפרויקט שלכם',
  'Your API key': 'מפתח ה-API שלכם',
  'No key yet. Create one to call the API from your server.':
    'עדיין אין מפתח. צרו אחד כדי לקרוא ל-API מהשרת שלכם.',
  'Create a project first to get an API key.':
    'צרו קודם פרויקט כדי לקבל מפתח API.',
  'Connect via CLI': 'חיבור דרך CLI',
  'Install the CLI, sign in with your browser, and link a folder to this project.':
    'התקינו את ה-CLI, התחברו דרך הדפדפן וקשרו תיקייה לפרויקט הזה.',
  'Choose your SDK': 'בחרו SDK',
  'Pick what you build with. Everything below follows your choice.':
    'בחרו במה אתם בונים. כל מה שלמטה מתאים לבחירה שלכם.',
  'Your app connects to Appwrite with these two values.':
    'האפליקציה שלכם מתחברת ל-Appwrite עם שני הערכים האלה.',
  'Server SDKs use a key. Pick its scopes when you create it, and keep it out of client code.':
    'ערכות SDK לשרת משתמשות במפתח. בחרו את ההרשאות שלו כשאתם יוצרים אותו, ואל תכניסו אותו לקוד צד לקוח.',
  'Your first request': 'הבקשה הראשונה שלכם',
  'Run this to create your first database.':
    'הריצו את זה כדי ליצור את מסד הנתונים הראשון שלכם.',
  'Run this in your app to check that it reaches Appwrite.':
    'הריצו את זה באפליקציה שלכם כדי לוודא שהיא מגיעה ל-Appwrite.',
  'Select an idea': 'בחירת רעיון',
  'Paste one into your agent once it is connected. Each builds a complete app with Appwrite and puts it live.':
    'הדביקו אחד מהם בסוכן שלכם אחרי שהוא מחובר. כל אחד בונה אפליקציה שלמה עם Appwrite ומעלה אותה לאוויר.',
  'Task board': 'לוח משימות',
  'Photo feed': 'פיד תמונות',
  'Team chat': 'צ׳אט צוות',
  'File sharing': 'שיתוף קבצים',
  Blog: 'בלוג',
  Listings: 'מודעות',
  'Build a team task board {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Teams to invite teammates, an Appwrite Databases table for tasks with To do, Doing, and Done columns, Appwrite Realtime so changes show up for everyone instantly, Appwrite Storage for file attachments, and an Appwrite Function that runs every night to archive tasks finished more than a week ago.{analytics} {launch}':
    'בנה לוח משימות לצוות {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: Appwrite Auth להרשמה והתחברות עם אימייל, Appwrite Teams להזמנת חברי צוות, טבלת Appwrite Databases למשימות עם העמודות "לביצוע", "בתהליך" ו"בוצע", Appwrite Realtime כדי ששינויים יופיעו מיד אצל כולם, Appwrite Storage לקבצים מצורפים, ו-Appwrite Function שרצה כל לילה ומעבירה לארכיון משימות שהסתיימו לפני יותר משבוע.{analytics} {launch}',
  'Build a photo sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for photo uploads with resized previews, Appwrite Databases tables for posts and likes, Appwrite Realtime so new posts and likes appear instantly, and an Appwrite Function that runs every hour to rank trending posts by recent likes.{videos}{analytics} {launch}':
    'בנה אפליקציה לשיתוף תמונות {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: Appwrite Auth להרשמה והתחברות עם אימייל, Appwrite Storage להעלאת תמונות עם תצוגות מקדימות מוקטנות, טבלאות Appwrite Databases לפוסטים וללייקים, Appwrite Realtime כדי שפוסטים ולייקים חדשים יופיעו מיד, ו-Appwrite Function שרצה כל שעה ומדרגת פוסטים חמים לפי לייקים אחרונים.{videos}{analytics} {launch}',
  'Build a team chat app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Databases tables for channels and messages, Appwrite Realtime so messages arrive instantly, Appwrite Presences to show who is online and who is typing, Appwrite Storage for image attachments, and an Appwrite Function that posts a welcome message when someone joins a channel.{analytics} {launch}':
    'בנה אפליקציית צ׳אט לצוות {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: Appwrite Auth להרשמה והתחברות עם אימייל, טבלאות Appwrite Databases לערוצים ולהודעות, Appwrite Realtime כדי שהודעות יגיעו מיד, Appwrite Presences כדי להראות מי מחובר ומי מקליד, Appwrite Storage לתמונות מצורפות, ו-Appwrite Function ששולחת הודעת ברוכים הבאים כשמישהו מצטרף לערוץ.{analytics} {launch}',
  'Build a file sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for uploads with file previews, Appwrite Databases tables for folders and shares, share links that expire using Appwrite Storage file tokens, and an Appwrite Function that runs every night to remove expired shares.{analytics} {launch}':
    'בנה אפליקציה לשיתוף קבצים {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: Appwrite Auth להרשמה והתחברות עם אימייל, Appwrite Storage להעלאות עם תצוגות מקדימות, טבלאות Appwrite Databases לתיקיות ולשיתופים, קישורי שיתוף שפגים עם הזמן באמצעות טוקנים לקבצים של Appwrite Storage, ו-Appwrite Function שרצה כל לילה ומסירה שיתופים שפג תוקפם.{analytics} {launch}',
  'Build a blog {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth so authors can sign up and log in, an Appwrite Databases table for posts with drafts and a publish date, Appwrite Storage for cover images with resized previews, and an Appwrite Function that runs every few minutes to publish scheduled posts on time.{analytics} {launch}':
    'בנה בלוג {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: Appwrite Auth כדי שכותבים יוכלו להירשם ולהתחבר, טבלת Appwrite Databases לפוסטים עם טיוטות ותאריך פרסום, Appwrite Storage לתמונות שער עם תצוגות מקדימות מוקטנות, ו-Appwrite Function שרצה כל כמה דקות ומפרסמת פוסטים מתוזמנים בזמן.{analytics} {launch}',
  'Build a listings marketplace {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: an Appwrite Databases table for listings with search and filters by price and location, Appwrite Storage for listing photos with resized previews, Appwrite Auth so people can sign up and save favorites, and an Appwrite Function that seeds 20 sample listings so the app is not empty.{analytics} {launch}':
    'בנה מרקטפלייס של מודעות {platform} בפרויקט Appwrite שלי "{projectName}", רק עם Appwrite לבקאנד: טבלת Appwrite Databases למודעות עם חיפוש וסינון לפי מחיר ומיקום, Appwrite Storage לתמונות המודעות עם תצוגות מקדימות מוקטנות, Appwrite Auth כדי שאנשים יוכלו להירשם ולשמור מועדפים, ו-Appwrite Function שמוסיפה 20 מודעות לדוגמה כדי שהאפליקציה לא תהיה ריקה.{analytics} {launch}',
  'with {framework}': 'עם {framework}',
  'for mobile with {framework}': 'למובייל עם {framework}',
  'for iOS with {framework}': 'ל-iOS עם {framework}',
  'for Android with {framework}': 'לאנדרואיד עם {framework}',
  'with a framework of your choice': 'עם פריימוורק לבחירתכם',
  'Deploy it on Appwrite Sites and send me the live URL.':
    'פרוס ב-Appwrite Sites ושלח לי את הכתובת החיה.',
  'Deploy it on Appwrite Sites with server-side rendering and send me the live URL.':
    'פרוס ב-Appwrite Sites עם רינדור בצד השרת ושלח לי את הכתובת החיה.',
  'Run it in a simulator and tell me how to open it on my phone.':
    'הרץ את האפליקציה בסימולטור והסבר לי איך לפתוח אותה בטלפון שלי.',
  'Your framework': 'הפריימוורק שלכם',
  'Track visits, sign-ups, and new tasks with Appwrite Analytics.':
    'עקוב אחרי ביקורים, הרשמות ומשימות חדשות עם Appwrite Analytics.',
  'Track visits, sign-ups, posts, and likes with Appwrite Analytics.':
    'עקוב אחרי ביקורים, הרשמות, פוסטים ולייקים עם Appwrite Analytics.',
  'Track visits, sign-ups, and messages sent with Appwrite Analytics.':
    'עקוב אחרי ביקורים, הרשמות והודעות שנשלחו עם Appwrite Analytics.',
  'Track visits, sign-ups, uploads, and shares with Appwrite Analytics.':
    'עקוב אחרי ביקורים, הרשמות, העלאות ושיתופים עם Appwrite Analytics.',
  'Track visits, post reads, and sign-ups with Appwrite Analytics.':
    'עקוב אחרי ביקורים, קריאות של פוסטים והרשמות עם Appwrite Analytics.',
  'Track visits, listing views, and favorites with Appwrite Analytics.':
    'עקוב אחרי ביקורים, צפיות במודעות ומועדפים עם Appwrite Analytics.',
  'Let people post short videos too, streamed with Appwrite Videos.':
    'אפשר לאנשים לפרסם גם סרטונים קצרים, בסטרימינג עם Appwrite Videos.',
}
