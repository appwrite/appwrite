/**
 * Hebrew translations for the Auth and Storage console areas.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heAuthStorageDictionary: Record<string, string> = {
  'Enter the Web application client ID from Google Cloud. Your app sends the same ID to Google as the server client ID. Android client IDs do not go here.':
    'הזינו את מזהה הלקוח מסוג Web application מ-Google Cloud. האפליקציה שלכם שולחת את אותו מזהה ל-Google כ-server client ID. מזהי לקוח של Android לא מוזנים כאן.',
  "Enter your app's bundle ID, such as com.example.app.":
    'הזינו את ה-bundle ID של האפליקציה, לדוגמה com.example.app.',
  'Learn more about native sign-in': 'מידע נוסף על התחברות נייטיב',
  'Web client IDs': 'מזהי לקוח מסוג Web',
  'Add a web client ID and press Enter':
    'הוסיפו מזהה לקוח מסוג Web ולחצו Enter',
  'Bundle IDs': 'Bundle IDs',
  'Add a bundle ID and press Enter': 'הוסיפו bundle ID ולחצו Enter',
  'Add native OAuth to your app': 'הוסיפו Native OAuth לאפליקציה',
  'Configure OAuth': 'הגדרת OAuth',
  'Read announcement': 'קריאת ההכרזה',
  'Ship native sign-in dialogs for Apple, Google, and more. Your users never leave the app, and you never ship client secrets.':
    'הוסיפו דיאלוגי התחברות נייטיב ל-Apple, Google ועוד. המשתמשים נשארים באפליקציה, בלי סודות לקוח בקוד.',
  'Native sign-in': 'התחברות נייטיב',
  'Sessions can be created from ID tokens obtained on device':
    'ניתן ליצור סשנים מטוקני ID שהתקבלו במכשיר',
  'Native sign-in is turned off for this project':
    'התחברות נייטיב כבויה בפרויקט זה',
  'Verifies ID tokens from Credential Manager on Android, without a client secret.':
    'מאמת טוקני ID מ-Credential Manager ב-Android, ללא client secret.',
  'Verifies ID tokens from Sign in with Apple on iOS, without a client secret.':
    'מאמת טוקני ID מ-Sign in with Apple ב-iOS, ללא client secret.',
  'Verifies ID tokens from the native SDK, without a client secret.':
    'מאמת טוקני ID מה-SDK הנייטיב, ללא client secret.',
  'Add a client ID and press Enter': 'הוסיפו client ID ולחצו Enter',
  'Add at least one native client ID, or set the client ID, so tokens can be matched to your app.':
    'הוסיפו לפחות client ID נייטיב אחד, או הגדירו את ה-client ID, כדי שניתן יהיה להתאים טוקנים לאפליקציה שלכם.',
  native: 'נייטיב',
  Claims: 'תביעות',
  'ID token': 'טוקן ID',
  'Provider ID token': 'טוקן ID של הספק',
  Issuer: 'מנפיק',
  Issued: 'הונפק',
  'Raw token': 'טוקן גולמי',
  'The signed token the app obtained on device and sent to Appwrite to create this identity. Appwrite verified it at sign-in; it is decoded here for reference only.':
    'הטוקן החתום שהאפליקציה קיבלה במכשיר ושלחה ל-Appwrite כדי ליצור זהות זו. Appwrite אימת אותו בהתחברות; כאן הוא מפוענח לצורך עיון בלבד.',
  'This token could not be decoded, so only the raw value is shown.':
    'לא ניתן היה לפענח את הטוקן, ולכן מוצג רק הערך הגולמי.',
  'Browser sign-in': 'התחברות בדפדפן',
  'Sessions can be created through the redirect flow':
    'ניתן ליצור סשנים דרך זרימת ההפניה',
  'Browser sign-in is turned off for this project':
    'התחברות בדפדפן כבויה בפרויקט זה',
  'Browser and native sign-in enabled': 'התחברות בדפדפן ובנייטיב מופעלת',
  'Browser sign-in enabled, native sign-in disabled':
    'התחברות בדפדפן מופעלת, התחברות נייטיב מושבתת',
  'Native sign-in enabled, browser sign-in disabled':
    'התחברות נייטיב מופעלת, התחברות בדפדפן מושבתת',
  'Browser and native sign-in disabled': 'התחברות בדפדפן ובנייטיב מושבתת',
  '(365 days)': '(365 ימים)',
  '(optional)': '(אופציונלי)',
  '(required)': '(חובה)',
  '0 for unlimited': '0 ללא הגבלה',
  '0 for the maximum limit': '0 למגבלה המקסימלית',
  '1 hour': 'שעה אחת',
  '10 characters with letters and numbers': '10 תווים עם אותיות ומספרים',
  '10k most commonly used passwords': '10,000 הסיסמאות הנפוצות ביותר',
  '12 characters with all character types': '12 תווים עם כל סוגי התווים',
  '24 hours': '24 שעות',
  '2FA Verification': 'אימות דו-שלבי (2FA)',
  '30 days': '30 ימים',
  '7 days': '7 ימים',
  '8 characters with all character types': '8 תווים עם כל סוגי התווים',
  '8 characters, 3 of 4 character types': '8 תווים, 3 מתוך 4 סוגי תווים',
  '8 characters, no character-type requirements':
    '8 תווים, ללא דרישות לסוגי תווים',
  '8 characters, no mandatory complexity': '8 תווים, ללא דרישת מורכבות',
  'A password must contain at least 8 characters.':
    'סיסמה חייבת להכיל לפחות 8 תווים.',
  'A private key is configured. Upload a file or use Paste key to replace it.':
    'מפתח פרטי מוגדר. העלו קובץ או השתמשו בהדבקת מפתח כדי להחליף אותו.',
  'A new client secret is created for this app so the value can be filled in securely.':
    'נוצר סוד לקוח חדש לאפליקציה זו כדי שניתן יהיה למלא את הערך בצורה מאובטחת.',
  'A third-party app registers as a client and keeps client_secret on their backend.':
    'אפליקציית צד שלישי נרשמת כלקוח ושומרת את client_secret בצד השרת שלה.',
  AVIF: 'AVIF',
  'Access token TTL': 'משך תוקף טוקן גישה (TTL)',
  Accessed: 'גישה אחרונה',
  Active: 'פעיל',
  'Active tokens for this client will stop working.':
    'טוקנים פעילים של לקוח זה יפסיקו לפעול.',
  'All active tokens for this client will stop working immediately. This cannot be undone.':
    'כל הטוקנים הפעילים של לקוח זה יפסיקו לפעול מיד. לא ניתן לבטל פעולה זו.',
  'App disabled': 'האפליקציה הושבתה',
  'App enabled': 'האפליקציה הופעלה',
  'App updated': 'האפליקציה עודכנה',
  Activity: 'פעילות',
  'Auto crops around the main subject when both width and height are set.':
    'חיתוך Auto ממקד את הפריים בנושא הראשי כשמוגדרים גם רוחב וגם גובה.',
  'Back to apps': 'חזרה לאפליקציות',
  'Disabled apps cannot start new authorization flows. Existing tokens remain until revoked.':
    'אפליקציות מושבתות לא יכולות להתחיל תהליכי הרשאה חדשים. טוקנים קיימים נשארים בתוקף עד לשלילתם.',
  'Failed to revoke tokens': 'שלילת הטוקנים נכשלה',
  'Invalidate all access and refresh tokens issued to this client. Users will need to authorize the app again.':
    'שלילת כל טוקני הגישה והרענון שהונפקו ללקוח זה. משתמשים יצטרכו לאשר מחדש את האפליקציה.',
  'Logo URL': 'כתובת URL של לוגו',
  'Name and descriptions shown on the OAuth2 consent screen.':
    'שם ותיאורים שמוצגים במסך ההסכמה של OAuth2.',
  'Optional description for the consent screen': 'תיאור אופציונלי למסך ההסכמה',
  'Optional description for the marketplace listing':
    'תיאור אופציונלי לרישום בשוק האפליקציות',
  'Revoke all tokens': 'שלילת כל הטוקנים',
  'Revoke tokens': 'שלילת טוקנים',
  'Short summary for the consent screen': 'סיכום קצר למסך ההסכמה',
  'This client can request authorization.': 'לקוח זה יכול לבקש הרשאה.',
  'This client is disabled.': 'לקוח זה מושבת.',
  'Tokens revoked': 'הטוקנים נשללו',
  'Client settings': 'הגדרות לקוח',
  'Core OAuth2 client configuration used by your integration.':
    'הגדרות ליבה של לקוח OAuth2 לשימוש באינטגרציה שלכם.',
  Branding: 'מיתוג',
  'May appear on the OAuth2 consent screen.':
    'עשוי להופיע במסך ההסכמה של OAuth2.',
  'Additional listing details for the marketplace.':
    'פרטי רישום נוספים לשוק האפליקציות.',
  'Optional labels for marketplace discovery.':
    'תוויות אופציונליות לגילוי בשוק האפליקציות.',
  'Optional screenshots shown on the marketplace listing.':
    'צילומי מסך אופציונליים שמוצגים ברישום בשוק האפליקציות.',
  'Marketplace image': 'תמונת Marketplace',
  'Privacy and support': 'פרטיות ותמיכה',
  'Links and contacts for marketplace, compliance, and support.':
    'קישורים ואנשי קשר לשוק האפליקציות, תאימות ותמיכה.',
  'Consent screen': 'מסך הסכמה',
  'OAuth2 client settings and consent screen details.':
    'הגדרות לקוח OAuth2 ופרטי מסך ההסכמה.',
  'OAuth2 client settings, consent screen, and marketplace details.':
    'הגדרות לקוח OAuth2, מסך הסכמה ופרטי Marketplace.',
  'Update app': 'עדכון אפליקציה',
  Add: 'הוספה',
  'Add Label': 'הוספת תווית',
  'Add a new messaging target for this user.':
    'הוסיפו יעד הודעות חדש למשתמש זה.',
  'Add a role to get started': 'הוסיפו תפקיד כדי להתחיל',
  'Add by role string': 'הוספה לפי מחרוזת תפקיד',
  'Add custom scopes': 'הוספת היקפי הרשאה מותאמים אישית',
  'Add member': 'הוספת חבר',
  'Add number': 'הוספת מספר',
  'Add preference': 'הוספת העדפה',
  'Add role': 'הוספת תפקיד',
  'Add roles': 'הוספת תפקידים',
  'Add roles to choose who can execute':
    'הוסיפו תפקידים כדי לבחור מי רשאי להריץ',
  'Advanced configuration': 'הגדרות מתקדמות',
  Algorithm: 'אלגוריתם',
  'Aliased emails': 'כתובות אימייל עם כינוי',
  'All guests': 'כל האורחים',
  'All parameters reset to defaults': 'כל הפרמטרים אופסו לברירת המחדל',
  'All providers': 'כל הספקים',
  'All sessions have been deleted': 'כל הסשנים נמחקו',
  'All users': 'כל המשתמשים',
  'All users have been signed out.': 'כל המשתמשים נותקו.',
  'Allow RFC 8628 device authorization for TVs and CLIs.':
    'אפשרו הרשאת מכשירים לפי RFC 8628 עבור טלוויזיות וכלי שורת פקודה.',
  'Allow invalidation on password change': 'אפשרו ביטול תוקף בעת שינוי סיסמה',
  'Allow session alerts': 'אפשרו התראות סשן',
  'Allow unlimited sessions per user':
    'אפשרו מספר בלתי מוגבל של סשנים לכל משתמש',
  'Allow unlimited users (Recommended)':
    'אפשרו מספר בלתי מוגבל של משתמשים (מומלץ)',
  'Allowed file extensions': 'סיומות קבצים מותרות',
  'Allowed file extensions have been updated': 'סיומות הקבצים המותרות עודכנו',
  'Allowed:': 'מותר:',
  Amazon: 'Amazon',
  Anonymous: 'אנונימי',
  Any: 'כל אחד',
  'App ID': 'מזהה אפליקציה',
  Apple: 'Apple',
  'Applied preset:': 'הוחלה ערכה:',
  Apply: 'החלה',
  'Apply preset': 'החלת ערכה',
  'Apply preset?': 'להחיל את הערכה?',
  'Apply saved preset?': 'להחיל ערכה שמורה?',
  'Apply transformations or filters. Good for thumbnails or previews.':
    'החילו טרנספורמציות או מסננים. מתאים לתמונות ממוזערות או לתצוגות מקדימות.',
  Applying: 'החלת',
  Apps: 'אפליקציות',
  'Appwrite default': 'ברירת המחדל של Appwrite', // pragma: allowlist secret
  'Are you sure you want to delete': 'האם אתם בטוחים שברצונכם למחוק את',
  'Are you sure you want to delete this authentication method? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק שיטת אימות זו? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this bucket? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק באקט זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this file? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק קובץ זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this session? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק סשן זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this team? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק צוות זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this token? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק טוקן זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to delete this user? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק משתמש זה? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to remove': 'האם אתם בטוחים שברצונכם להסיר את',
  'Are you sure you want to remove this membership? This action cannot be undone.':
    'האם אתם בטוחים שברצונכם להסיר חברות זו? פעולה זו אינה ניתנת לביטול.',
  'Are you sure you want to reset the email template?':
    'האם אתם בטוחים שברצונכם לאפס את תבנית האימייל?',
  'Article / card · 640 px wide': 'מאמר / כרטיס · רוחב 640 פיקסלים',
  'At least 8 characters': 'לפחות 8 תווים',
  Auth: 'אימות',
  'Auth methods': 'שיטות אימות',
  Auth0: 'Auth0',
  'Authentication method has been deleted': 'שיטת האימות נמחקה',
  'Authentication method updated:': 'שיטת האימות עודכנה:',
  'Authenticator app': 'אפליקציית אימות',
  Authentik: 'Authentik',
  'Authorization URL': 'כתובת URL להרשאה',
  'Authorization URL is required when the server is enabled.':
    'כתובת URL להרשאה נדרשת כאשר השרת מופעל.',
  'Available Variables': 'משתנים זמינים',
  'Back to project': 'חזרה לפרויקט',
  'Back to teams': 'חזרה לצוותים',
  'Back to users': 'חזרה למשתמשים',
  'Backend-for-frontend': 'Backend-for-frontend',
  Background: 'רקע',
  'Balanced (OWASP)': 'מאוזן (OWASP)',
  'Baseline web application guidance with an 8-character minimum.':
    'הנחיות בסיס לאפליקציות ווב עם מינימום של 8 תווים.',
  'Between 1 and': 'בין 1 לבין',
  Bitbucket: 'Bitbucket',
  'Block Account': 'חסימת חשבון',
  Blocked: 'חסום',
  'Border color': 'צבע מסגרת',
  'Border radius (px)': 'עיגול פינות (px)',
  'Border width (px)': 'עובי מסגרת (px)',
  'Browser and mobile clients. PKCE is always required; no client secret is issued.':
    'לקוחות דפדפן ומובייל. PKCE נדרש תמיד; לא מונפק סוד לקוח.',
  'Browser completes the flow with PKCE because JavaScript cannot store a client secret.':
    'הדפדפן משלים את התהליך באמצעות PKCE מכיוון ש-JavaScript אינו יכול לשמור סוד לקוח.',
  Bucket: 'באקט',
  'Bucket ID': 'מזהה באקט',
  'Bucket ID:': 'מזהה באקט:',
  'Bucket deleted': 'הבאקט נמחק',
  'Bucket has been deleted': 'הבאקט נמחק',
  'Bucket has been disabled': 'הבאקט הושבת',
  'Bucket has been enabled': 'הבאקט הופעל',
  'Bucket is disabled': 'הבאקט מושבת',
  'Bucket limit reached for your plan.':
    'הגעתם למגבלת הבאקטים של התוכנית שלכם.',
  'Bucket name': 'שם הבאקט',
  'Bucket name has been updated': 'שם הבאקט עודכן',
  'Bucket not found': 'הבאקט לא נמצא',
  'Bucket permissions have been updated': 'הרשאות הבאקט עודכנו',
  'Buckets isolate files, permissions, and delivery rules. Create one from the sidebar to start uploading.':
    'באקטים מפרידים בין קבצים, הרשאות וכללי הפצה. צרו באקט מסרגל הצד כדי להתחיל להעלות.',
  'Built-in': 'מובנה',
  Bytes: 'בתים',
  Cancel: 'ביטול',
  'Categorize and manage your users based on specific criteria by assigning them customizable labels. New label-based roles will be assigned.':
    'סווגו ונהלו את המשתמשים שלכם לפי קריטריונים מוגדרים באמצעות תוויות מותאמות אישית. תפקידים חדשים מבוססי תוויות יוקצו.',
  'Checked fields are private and hidden from other team members unless your app explicitly needs them.':
    'שדות מסומנים הם פרטיים ומוסתרים משאר חברי הצוות, אלא אם האפליקציה שלכם זקוקה להם במפורש.',
  'Choose .p8 file': 'בחירת קובץ ‎.p8',
  'Choose a bucket in the left sidebar to browse files, security, and settings. This layout mirrors the database console workspace.':
    'בחרו באקט בסרגל הצד השמאלי כדי לעיין בקבצים, באבטחה ובהגדרות. פריסה זו תואמת את סביבת העבודה של קונסולת מסדי הנתונים.',
  'Choose a compression algorithm for files in this bucket. Compression reduces file sizes, lowering storage costs and bandwidth usage while improving transfer speeds. This change will only apply to new files uploaded after the update.':
    'בחרו אלגוריתם דחיסה לקבצים בבאקט זה. דחיסה מקטינה את גודל הקבצים, מפחיתה עלויות אחסון ושימוש ברוחב פס ומשפרת את מהירות ההעברה. שינוי זה יחול רק על קבצים חדשים שיועלו לאחר העדכון.',
  'Choose one or more teams to add permissions for.':
    'בחרו צוות אחד או יותר להוספת הרשאות עבורם.',
  'Choose one or more users to add permissions for.':
    'בחרו משתמש אחד או יותר להוספת הרשאות עבורם.',
  'Choose which membership details stay private in team workflows. Many apps do not need other members to see names, emails, or MFA status - private fields stay hidden without affecting auth or team features.':
    'בחרו אילו פרטי חברות יישארו פרטיים בתהליכי עבודה של צוותים. אפליקציות רבות אינן זקוקות לכך שחברים אחרים יראו שמות, כתובות אימייל או סטטוס MFA. שדות פרטיים נשארים מוסתרים מבלי להשפיע על אימות או על יכולות הצוות.',
  'Choose who can access this file.': 'בחרו מי יכול לגשת לקובץ זה.',
  'Choose who can access your bucket and files.':
    'בחרו מי יכול לגשת לבאקט ולקבצים שלכם.',
  Clear: 'ניקוי',
  'Clear key': 'ניקוי מפתח',
  'Clear search': 'ניקוי חיפוש',
  'Clear when unused (e.g. transparent PNG).':
    'נקו כשאינו בשימוש (למשל PNG שקוף).',
  'Click to upload or drag and drop': 'לחצו להעלאה או גררו ושחררו',
  'Client ID': 'מזהה לקוח',
  'Client ID and secret filled from your Appwrite app':
    'מזהה הלקוח והסוד מולאו מהאפליקציה של Appwrite שלכם',
  'Client name': 'שם לקוח',
  'Client type': 'סוג לקוח',
  'Backend or SSR apps that can keep a client secret (Node, Next.js, Nuxt).':
    'אפליקציות backend או SSR שיכולות לשמור סוד לקוח (Node, Next.js, Nuxt).',
  'Native or static web apps that cannot store a client secret (iOS, Android, SPA).':
    'אפליקציות native או ווב סטטי שאינן יכולות לשמור סוד לקוח (iOS, Android, SPA).',
  'For TVs, CLIs on a remote server, and other devices where typing a password is difficult.':
    'עבור טלוויזיות, CLIs בשרת מרוחק, ומכשירים אחרים שבהם הקלדת סיסמה קשה.',
  Close: 'סגירה',
  'Close file preview': 'סגירת תצוגה מקדימה של הקובץ',
  Code: 'קוד',
  Compare: 'השוואה',
  Compliance: 'תאימות',
  Compliant: 'תואם',
  Compression: 'דחיסה',
  'Compression setting has been updated': 'הגדרת הדחיסה עודכנה',
  Confidential: 'חסוי',
  'Confidential clients': 'לקוחות חסויים',
  'Confidential clients use a client secret on a backend. Public clients (SPAs, mobile) use PKCE only.':
    'לקוחות חסויים משתמשים בסוד לקוח בצד השרת. לקוחות ציבוריים (SPA, מובייל) משתמשים ב-PKCE בלבד.',
  'Configure OAuth2 provider credentials and redirect URI for this project.':
    'הגדירו את פרטי ההתחברות של ספק OAuth2 ואת כתובת ההפניה עבור פרויקט זה.',
  'Consumer account minimum of 8 characters at sign-up.':
    'מינימום של 8 תווים בהרשמה לחשבון צרכן.',
  Contact: 'פרטי קשר',
  Copied: 'הועתק',
  'Copied to clipboard': 'הועתק ללוח',
  Copy: 'העתקה',
  'Copy File URL': 'העתקת כתובת הקובץ',
  'Copy ID': 'העתקת מזהה',
  'Copy URL': 'העתקת כתובת URL',
  'Copy as JSON': 'העתקה כ-JSON',
  'Copy code example': 'העתקת דוגמת קוד',
  'Copy file view URL': 'העתקת כתובת תצוגת הקובץ',
  'Copy link': 'העתקת קישור',
  'Copy name': 'העתקת שם',
  'Copy phone number': 'העתקת מספר טלפון',
  'Copy secret': 'העתקת סוד',
  'Copy team name': 'העתקת שם הצוות',
  'Copy the full token below. Keep it secure and never share it publicly.':
    'העתיקו את הטוקן המלא שלמטה. שמרו אותו במקום מאובטח ולעולם אל תשתפו אותו בפומבי.',
  'Copy user name': 'העתקת שם המשתמש',
  'Copy verification code': 'העתקת קוד אימות',
  'Copy view URL': 'העתקת כתובת התצוגה',
  'Corner radius: drag toward the image to increase radius, or use Up and Down arrow keys. Shift for larger steps, Alt for largest steps.':
    'עיגול פינות: גררו לכיוון התמונה כדי להגדיל את הרדיוס, או השתמשו בחיצים למעלה ולמטה. Shift לצעדים גדולים יותר, Alt לצעדים הגדולים ביותר.',
  'Corporate emails': 'כתובות אימייל ארגוניות',
  'Could not download preview': 'לא ניתן להוריד את התצוגה המקדימה',
  'Could not load file': 'לא ניתן לטעון את הקובץ',
  'Country name': 'שם מדינה',
  Create: 'יצירה',
  'Create OAuth2 app': 'יצירת אפליקציית OAuth2',
  'Create Team': 'יצירת צוות',
  'Create Template': 'יצירת תבנית',
  'Create User': 'יצירת משתמש',
  'Create a new storage bucket to organize your files.':
    'צרו באקט אחסון חדש לארגון הקבצים שלכם.',
  'Create a token to share this file publicly. Choose when the token should expire.':
    'צרו טוקן לשיתוף ציבורי של קובץ זה. בחרו מתי תוקף הטוקן יפוג.',
  'Create an account': 'יצירת חשבון',
  'Create an app to register redirect URIs and issue client credentials for this project.':
    'צרו אפליקציה לרישום כתובות הפניה ולהנפקת פרטי לקוח עבור פרויקט זה.',
  'Create an Appwrite app or choose an existing one from your organization. We register the redirect URI and fill client ID and secret for you.':
    'צרו אפליקציית Appwrite או בחרו אחת קיימת בארגון. אנחנו נרשום את כתובת ההפניה ונמלא עבורכם את מזהה הלקוח והסוד.',
  'Create and fill credentials': 'יצירה ומילוי פרטי גישה',
  'Create app': 'יצירת אפליקציה',
  'Create or select an Appwrite app to fill credentials, or enter client ID and secret manually.':
    'צרו או בחרו אפליקציית Appwrite למילוי פרטי הגישה, או הזינו מזהה לקוח וסוד ידנית.',
  'Create bucket': 'יצירת באקט',
  'Create file': 'יצירת קובץ',
  'Create file token': 'יצירת טוקן קובץ',
  'Create files': 'יצירת קבצים',
  'Create membership': 'יצירת חברות',
  'Create permission for': 'יצירת הרשאה עבור',
  'Create target': 'יצירת יעד',
  'Create the user in Users first, then add them to this team.':
    'צרו תחילה את המשתמש במסך המשתמשים, ולאחר מכן הוסיפו אותו לצוות זה.',
  'Create token': 'יצירת טוקן',
  'Create your first bucket': 'צרו את הבאקט הראשון שלכם',
  'Create your first file to start storing files':
    'צרו את הקובץ הראשון שלכם כדי להתחיל לאחסן קבצים',
  'Create your first team to organize users into groups':
    'צרו את הצוות הראשון שלכם כדי לארגן משתמשים בקבוצות',
  'Create your first user to get started with authentication':
    'צרו את המשתמש הראשון שלכם כדי להתחיל עם אימות',
  Created: 'נוצר',
  'Created (newest first)': 'נוצר (החדש ביותר תחילה)',
  'Created (oldest first)': 'נוצר (הישן ביותר תחילה)',
  'Created:': 'נוצר:',
  'Crop gravity': 'מוקד חיתוך',
  Current: 'נוכחי',
  'Current:': 'נוכחי:',
  Custom: 'מותאם אישית',
  'Custom SMTP server is required to edit email templates.':
    'נדרש שרת SMTP מותאם אישית כדי לערוך תבניות אימייל.',
  'Custom settings': 'הגדרות מותאמות אישית',
  'Date and time': 'תאריך ושעה',
  Days: 'ימים',
  'Days with activity in': 'ימים עם פעילות בשנת',
  'Decrease minimum length': 'הקטנת אורך מינימלי',
  'Default cloud identity policy: 8+ characters and at least 3 of 4 character types.':
    'מדיניות ברירת מחדל של זהות ענן: 8 תווים ומעלה ולפחות 3 מתוך 4 סוגי תווים.',
  'Default values will be set in all inputs.':
    'ערכי ברירת מחדל יוגדרו בכל השדות.',
  'Default: 1 hour when empty.': 'ברירת מחדל: שעה אחת כשהשדה ריק.',
  'Default: 30 days when empty.': 'ברירת מחדל: 30 ימים כשהשדה ריק.',
  'Default: 365 days when empty.': 'ברירת מחדל: 365 ימים כשהשדה ריק.',
  'Default: 8 hours when empty.': 'ברירת מחדל: 8 שעות כשהשדה ריק.',
  Delete: 'מחיקה',
  'Delete Files': 'מחיקת קבצים',
  'Delete OAuth2 app': 'מחיקת אפליקציית OAuth2',
  'Delete Teams': 'מחיקת צוותים',
  'Delete Users': 'מחיקת משתמשים',
  'Delete all sessions': 'מחיקת כל הסשנים',
  'Delete authentication method': 'מחיקת שיטת אימות',
  'Delete bucket': 'מחיקת באקט',
  'Delete file': 'מחיקת קובץ',
  'Delete permission for': 'מחיקת הרשאה עבור',
  'Delete session': 'מחיקת סשן',
  'Delete team': 'מחיקת צוות',
  'Delete token': 'מחיקת טוקן',
  'Delete user': 'מחיקת משתמש',
  'Demo sign-up': 'הרשמה לדוגמה',
  'Deny aliased emails': 'חסימת כתובות אימייל עם כינוי',
  'Deny common passwords': 'חסימת סיסמאות נפוצות',
  'Deny corporate emails': 'חסימת כתובות אימייל ארגוניות',
  'Deny disposable emails': 'חסימת כתובות אימייל חד-פעמיות',
  'Deny free emails': 'חסימת כתובות אימייל חינמיות',
  'Deny password reuse': 'חסימת שימוש חוזר בסיסמאות',
  'Deny personal data in passwords': 'חסימת מידע אישי בסיסמאות',
  Design: 'עיצוב',
  'Design canvas mode': 'מצב קנבס עיצוב',
  'Device & Auth': 'מכשיר ואימות',
  'Device flow': 'Device flow',
  'Device name': 'שם מכשיר',
  Dictionary: 'מילון',
  Disabled: 'מושבת',
  Discord: 'Discord',
  'Display the file in the browser. Good for images and documents.':
    'הצגת הקובץ בדפדפן. מתאים לתמונות ולמסמכים.',
  'Disposable emails': 'כתובות אימייל חד-פעמיות',
  "Do not allow passwords that contain any part of the user's personal data. This includes the user's":
    'אל תאפשרו סיסמאות המכילות חלק כלשהו מהמידע האישי של המשתמש. זה כולל את',
  Documentation: 'דוקומנטציה',
  Download: 'הורידו',
  'Download from Apple Developer → Keys → Download':
    'הורידו מ-Apple Developer ← Keys ← Download',
  'Download the file directly. Good for files that need to be saved.':
    'הורדת הקובץ ישירות. מתאים לקבצים שצריך לשמור.',
  'Drag and drop files anywhere in this view, or use Create file in the header to upload your first file.':
    'גררו ושחררו קבצים בכל מקום בתצוגה זו, או השתמשו ביצירת קובץ בכותרת כדי להעלות את הקובץ הראשון שלכם.',
  'Drag in a circle to rotate. Keyboard: Left or Right arrow (Shift for 15° steps). Same as rotation in the sidebar.':
    'גררו במעגל כדי לסובב. מקלדת: חץ שמאלה או ימינה (Shift לצעדים של 15 מעלות). זהה לסיבוב בסרגל הצד.',
  'Drag toward the image along the diagonal to increase corner radius (away from the image to decrease). Keyboard: Up or Down arrow (Shift or Alt for bigger steps).':
    'גררו לכיוון התמונה לאורך האלכסון כדי להגדיל את עיגול הפינות (הרחק מהתמונה כדי להקטין). מקלדת: חץ למעלה או למטה (Shift או Alt לצעדים גדולים יותר).',
  'Drop files to upload': 'שחררו קבצים להעלאה',
  'Drop your AuthKey .p8 file here': 'שחררו כאן את קובץ ה-AuthKey ‏.p8 שלכם',
  Edit: 'עריכה',
  Email: 'אימייל',
  'Email OTP': 'Email OTP',
  'Email has been updated': 'האימייל עודכן',
  'Email template has been reset': 'תבנית האימייל אופסה',
  'Email template updated:': 'תבנית האימייל עודכנה:',
  'Email templates': 'תבניות אימייל',
  'Email unverified': 'אימייל לא מאומת',
  'Email verified': 'אימייל מאומת',
  'Email/Password': 'אימייל/סיסמה',
  Emails: 'אימיילים',
  'Enable OAuth 2 providers so users can sign in with external accounts. Open a provider to set credentials, control availability for this project, and copy the redirect URI for its developer console.':
    'הפעילו ספקי OAuth 2 כדי שמשתמשים יוכלו להתחבר עם חשבונות חיצוניים. פתחו ספק כדי להגדיר פרטי OAuth, לשלוט בזמינות עבור פרויקט זה ולהעתיק את כתובת ההפניה עבור קונסולת המפתחים שלו.',
  'Enable OAuth2 server': 'הפעלת שרת OAuth2',
  'Enable image transformation features': 'הפעלת יכולות טרנספורמציה של תמונות',
  'Enable image transformation features for files in this bucket.':
    'הפעילו יכולות טרנספורמציה של תמונות עבור קבצים בבאקט זה.',
  'Enable in bucket Security': 'הפעילו בהגדרות האבטחה של הבאקט',
  'Enable it in the Settings tab': 'הפעילו זאת בלשונית ההגדרות',
  'Enable the authentication methods you wish to use.':
    'הפעילו את שיטות האימות שבהן תרצו להשתמש.',
  Enabled: 'מופעל',
  "Enabling this option prevents users from setting insecure passwords by comparing the user's password with the":
    'הפעלת אפשרות זו מונעת ממשתמשים להגדיר סיסמאות לא מאובטחות באמצעות השוואת הסיסמה של המשתמש מול',
  'Enabling this option will clear all existing sessions when the user changes their password.':
    'הפעלת אפשרות זו תמחק את כל הסשנים הקיימים כאשר המשתמש משנה את סיסמתו.',
  'Enabling this option will send an email to the users when a new session is created.':
    'הפעלת אפשרות זו תשלח אימייל למשתמשים כאשר נוצר סשן חדש.',
  'Encrypt files stored in this bucket': 'הצפנת קבצים המאוחסנים בבאקט זה',
  'Encrypt files stored in this bucket. This change will only apply to new files uploaded after the update.':
    'הצפינו קבצים המאוחסנים בבאקט זה. שינוי זה יחול רק על קבצים חדשים שיועלו לאחר העדכון.',
  Encryption: 'הצפנה',
  'Encryption setting has been updated': 'הגדרת ההצפנה עודכנה',
  "Enhance the user's account security by requiring a second sign-in method.":
    'חזקו את אבטחת החשבון של המשתמש באמצעות דרישת אימות דו-שלבי.',
  'Enter a label name to create a label-based permission.':
    'הזינו שם תווית כדי ליצור הרשאה מבוססת תווית.',
  'Enter a password to validate': 'הזינו סיסמה לבדיקה',
  'Enter a valid date and time': 'הזינו תאריך ושעה תקינים',
  'Enter bucket name': 'הזינו שם באקט',
  'Enter custom target ID': 'הזינו מזהה יעד מותאם אישית',
  'Enter email': 'הזינו אימייל',
  'Enter email address': 'הזינו כתובת אימייל',
  'Enter extension (e.g., jpg)': 'הזינו סיומת (למשל jpg)',
  'Enter label (e.g., admin)': 'הזינו תווית (למשל admin)',
  'Enter name': 'הזינו שם',
  'Enter new password': 'הזינו סיסמה חדשה',
  'Enter phone number': 'הזינו מספר טלפון',
  'Enter provider ID': 'הזינו מזהה ספק',
  'Enter push token': 'הזינו טוקן push',
  'Enter sender email': 'הזינו אימייל שולח',
  'Enter sender name': 'הזינו שם שולח',
  'Enter subject': 'הזינו נושא',
  'Enter target name': 'הזינו שם יעד',
  'Enter team name': 'הזינו שם צוות',
  'Enter the client ID and secret from your OpenID provider, then the well-known metadata URL. Manual endpoint URLs are only needed under Advanced configuration.':
    'הזינו את מזהה הלקוח והסוד מספק ה-OpenID שלכם, ולאחר מכן את כתובת המטא-נתונים well-known. כתובות ידניות של נקודות קצה נדרשות רק תחת הגדרות מתקדמות.',
  'Enter your details to test password rules':
    'הזינו את הפרטים שלכם כדי לבדוק את כללי הסיסמה',
  'Enter your message': 'הזינו את ההודעה שלכם',
  'Enterprise hardening guidance recommending 14+ characters for privileged access.':
    'הנחיות הקשחה ארגוניות הממליצות על 14 תווים ומעלה לגישה מיוחסת.',
  'Error loading team': 'שגיאה בטעינת הצוות',
  'Error loading user': 'שגיאה בטעינת המשתמש',
  'Example use cases': 'דוגמאות לשימושים',
  'Excellent compression ratios with fast decompression.':
    'יחסי דחיסה מצוינים עם חילוץ מהיר.',
  Expiration: 'תפוגה',
  Expired: 'פג תוקף',
  Expires: 'תוקף עד',
  'Expires soon': 'יפוג בקרוב',
  'Extra protection if an auth code is intercepted.':
    'הגנה נוספת במקרה שקוד אימות יורט.',
  Facebook: 'Facebook',
  'Failed to add member': 'הוספת החבר נכשלה',
  'Failed to copy variable': 'העתקת המשתנה נכשלה',
  'Failed to create OAuth2 app': 'יצירת אפליקציית OAuth2 נכשלה',
  'Failed to create Appwrite app': 'יצירת אפליקציית Appwrite נכשלה',
  'Failed to create membership': 'יצירת החברות נכשלה',
  'Failed to create target': 'יצירת היעד נכשלה',
  'Failed to create team': 'יצירת הצוות נכשלה',
  'Failed to create user': 'יצירת המשתמש נכשלה',
  'Failed to delete OAuth2 app': 'מחיקת אפליקציית OAuth2 נכשלה',
  'Failed to delete all sessions': 'מחיקת כל הסשנים נכשלה',
  'Failed to delete authenticator': 'הסרת אפליקציית האימות נכשלה',
  'Failed to delete bucket': 'מחיקת הבאקט נכשלה',
  'Failed to delete file': 'מחיקת הקובץ נכשלה',
  'Failed to delete files': 'מחיקת הקבצים נכשלה',
  'Failed to delete members': 'מחיקת החברים נכשלה',
  'Failed to delete session': 'מחיקת הסשן נכשלה',
  'Failed to delete team': 'מחיקת הצוות נכשלה',
  'Failed to delete teams': 'מחיקת הצוותים נכשלה',
  'Failed to delete user': 'מחיקת המשתמש נכשלה',
  'Failed to delete users': 'מחיקת המשתמשים נכשלה',
  'Failed to read file. Please try again.': 'קריאת הקובץ נכשלה. נסו שוב.',
  'Failed to remove membership': 'הסרת החברות נכשלה',
  'Failed to reset template': 'איפוס התבנית נכשל',
  'Failed to sign out users': 'התנתקות המשתמשים נכשלה',
  'Failed to update MFA': 'עדכון MFA נכשל',
  'Failed to update OAuth2 provider': 'עדכון ספק OAuth2 נכשל',
  'Failed to update OAuth2 server settings': 'עדכון הגדרות שרת OAuth2 נכשל',
  'Failed to update authentication method': 'עדכון שיטת האימות נכשל',
  'Failed to update deny aliased emails policy':
    'עדכון מדיניות חסימת כתובות אימייל עם כינוי נכשל',
  'Failed to update deny corporate emails policy':
    'עדכון מדיניות חסימת כתובות אימייל ארגוניות נכשל',
  'Failed to update deny disposable emails policy':
    'עדכון מדיניות חסימת כתובות אימייל חד-פעמיות נכשל',
  'Failed to update deny free emails policy':
    'עדכון מדיניות חסימת כתובות אימייל חינמיות נכשל',
  'Failed to update email': 'עדכון האימייל נכשל',
  'Failed to update email verification': 'עדכון אימות האימייל נכשל',
  'Failed to update impersonation setting': 'עדכון הגדרת ההתחזות נכשל',
  'Failed to update labels': 'עדכון התוויות נכשל',
  'Failed to update membership': 'עדכון החברות נכשל',
  'Failed to update mock phone numbers': 'עדכון מספרי הטלפון המדומים נכשל',
  'Failed to update name': 'עדכון השם נכשל',
  'Failed to update password': 'עדכון הסיסמה נכשל',
  'Failed to update password dictionary': 'עדכון מילון הסיסמאות נכשל',
  'Failed to update password history': 'עדכון היסטוריית הסיסמאות נכשל',
  'Failed to update password strength': 'עדכון חוזק הסיסמה נכשל',
  'Failed to update personal data check': 'עדכון בדיקת המידע האישי נכשל',
  'Failed to update phone': 'עדכון הטלפון נכשל',
  'Failed to update phone verification': 'עדכון אימות הטלפון נכשל',
  'Failed to update preferences': 'עדכון ההעדפות נכשל',
  'Failed to update privacy': 'עדכון הפרטיות נכשל',
  'Failed to update session alerts': 'עדכון התראות הסשן נכשל',
  'Failed to update session invalidation': 'עדכון ביטול תוקף הסשנים נכשל',
  'Failed to update session length': 'עדכון משך הסשן נכשל',
  'Failed to update sessions limit': 'עדכון מגבלת הסשנים נכשל',
  'Failed to update status': 'עדכון הסטטוס נכשל',
  'Failed to update template': 'עדכון התבנית נכשל',
  'Failed to update users limit': 'עדכון מגבלת המשתמשים נכשל',
  'Failed to use selected Appwrite app':
    'שימוש באפליקציית Appwrite שנבחרה נכשל',
  File: 'קובץ',
  'File ID': 'מזהה קובץ',
  'File IDs will be auto-generated for bulk uploads.':
    'מזהי קבצים ייווצרו אוטומטית בהעלאות מרובות.',
  'File Token': 'טוקן קובץ',
  'File deleted': 'הקובץ נמחק',
  'File does not contain a valid PEM private key.':
    'הקובץ אינו מכיל מפתח פרטי PEM תקין.',
  'File extensions': 'סיומות קבצים',
  'File has been deleted': 'הקובץ נמחק',
  'File is too large. Private key files are typically under 4 KB.':
    'הקובץ גדול מדי. קובצי מפתח פרטי הם בדרך כלל מתחת ל-4 KB.',
  'File level security': 'אבטחה ברמת הקובץ',
  'File level security is disabled': 'אבטחה ברמת הקובץ מושבתת',
  'File not found': 'הקובץ לא נמצא',
  'File permissions have been updated': 'הרשאות הקובץ עודכנו',
  'File permissions will be ignored.': 'הרשאות הקובץ לא יילקחו בחשבון.',
  'File preview': 'תצוגה מקדימה של הקובץ',
  'File size exceeds maximum of': 'גודל הקובץ חורג מהמקסימום של',
  'File size exceeds plan limit': 'גודל הקובץ חורג ממגבלת התוכנית',
  'File tokens allow you to share files publicly with anyone without configuring bucket or file permissions. They work around browser restrictions on third-party cookies and can be set to expire on a specific date or work indefinitely.':
    'טוקני קבצים מאפשרים לכם לשתף קבצים בפומבי עם כל אחד מבלי להגדיר הרשאות באקט או קובץ. הם עוקפים את מגבלות הדפדפן על עוגיות צד שלישי וניתן להגדיר להם תאריך תפוגה או תוקף ללא הגבלה.',
  'File-level permissions only apply when file level security is enabled on the bucket.':
    'הרשאות ברמת הקובץ חלות רק כאשר אבטחה ברמת הקובץ מופעלת בבאקט.',
  Files: 'קבצים',
  'Find the allowed redirect URIs, callback URLs, or equivalent authorized redirect field.':
    'אתרו את שדה כתובות ההפניה המורשות, כתובות ה-callback או שדה מקביל.',
  'For example: +14155552671': 'לדוגמה: ‎+14155552671',
  'For me': 'עבורי',
  'For team': 'עבור הצוות',
  Format: 'פורמט',
  "Format with a leading '+' and country code, e.g., +16175551212":
    "פורמט עם '+' מוביל וקידומת מדינה, למשל ‎+16175551212",
  'Found a translation issue or want to contribute a new language?':
    'מצאתם בעיית תרגום או רוצים לתרום שפה חדשה?',
  'Free emails': 'כתובות אימייל חינמיות',
  'Force sign out': 'התנתקות בכפייה',
  Fri: "ו'",
  'Full HD · 1920 px wide': 'Full HD · רוחב 1920 פיקסלים',
  GIF: 'GIF',
  'Gallery thumbnail · 256 px wide': 'תמונה ממוזערת לגלריה · רוחב 256 פיקסלים',
  Generate: 'יצירה',
  'Generate number': 'יצירת מספר',
  GitHub: 'GitHub',
  GitLab: 'GitLab',
  'Go to users': 'מעבר למשתמשים',
  'Good balance between compression ratio and speed.':
    'איזון טוב בין יחס דחיסה למהירות.',
  Google: 'Google',
  'Grant access using a user, team, or membership ID. Use':
    'הענקת גישה באמצעות מזהה משתמש, צוות או חברות. השתמשו ב',
  'Grant this only for trusted operator or support-style accounts. Audit logs still attribute actions to the account that started impersonation, not only the impersonated user.':
    'העניקו זאת רק לחשבונות תפעול או תמיכה מהימנים. יומני הביקורת עדיין מייחסים פעולות לחשבון שהתחיל את ההתחזות, ולא רק למשתמש שמתחזים אליו.',
  Gravity: 'מוקד',
  'HD · 1280 px wide': 'HD · רוחב 1280 פיקסלים',
  HEIC: 'HEIC',
  "HTTP header. Templates are automatically selected based on the user's locale.":
    'כותרת HTTP. תבניות נבחרות אוטומטית לפי השפה של המשתמש.',
  'Height (px)': 'גובה (px)',
  "Hide email addresses so members cannot see each other's contact details.":
    'הסתירו כתובות אימייל כדי שחברים לא יראו את פרטי הקשר זה של זה.',
  'Hide member display names in team and membership views.':
    'הסתירו שמות תצוגה של חברים בתצוגות צוות וחברות.',
  'Hide password': 'הסתרת סיסמה',
  'Hide whether a member has multi-factor authentication enabled.':
    'הסתירו האם לחבר מופעל אימות רב-שלבי.',
  'Higher assurance applications should use at least 12 characters.':
    'אפליקציות ברמת אבטחה גבוהה צריכות להשתמש בלפחות 12 תווים.',
  History: 'היסטוריה',
  Hours: 'שעות',
  'IP Address': 'כתובת IP',
  'IP address': 'כתובת IP',
  Identifier: 'מזהה',
  Identities: 'זהויות',
  'Identity ID': 'מזהה זהות',
  'If file security is disabled, users can access files':
    'אם אבטחת קבצים מושבתת, משתמשים יכולים לגשת לקבצים',
  'If you reduce the limit, users who are currently logged in will be logged out of the application.':
    'אם תקטינו את המגבלה, משתמשים המחוברים כעת ינותקו מהאפליקציה.',
  'Image metadata': 'מטא-נתונים של תמונות',
  'Image metadata setting has been updated':
    'הגדרת המטא-נתונים של התמונות עודכנה',
  'Image transformations': 'טרנספורמציות תמונה',
  'Image transformations setting has been updated':
    'הגדרת טרנספורמציות התמונה עודכנה',
  'Impersonation capability': 'יכולת התחזות',
  Inactive: 'לא פעיל',
  'Increase minimum length': 'הגדלת אורך מינימלי',
  Integration: 'אינטגרציה',
  'Integration settings have been updated.': 'הגדרות האינטגרציה עודכנו.',
  'Immediately invalidate every active session in the project. Users are signed out of all their clients and can sign in again afterwards. API keys are not affected.':
    'ביטול מיידי של כל הסשנים הפעילים בפרויקט. המשתמשים ינותקו מכל הלקוחות שלהם ויוכלו להתחבר שוב לאחר מכן. מפתחות API אינם מושפעים.',
  'Invalid expiration date': 'תאריך תפוגה לא תקין',
  'Invalidate sessions': 'ביטול תוקף סשנים',
  'Invitation not yet accepted': 'ההזמנה טרם אושרה',
  'Invite User': 'הזמנת משתמש',
  'Invite members to this team to get started.':
    'הזמינו חברים לצוות זה כדי להתחיל.',
  Invited: 'הוזמן',
  JPEG: 'JPEG',
  JWT: 'JWT',
  'John Doe': 'ישראל ישראלי',
  Joined: 'הצטרפות',
  'Joined:': 'הצטרפות:',
  Key: 'מפתח',
  Label: 'תווית',
  'Label Name': 'שם תווית',
  Labels: 'תוויות',
  'Larger payload': 'קובץ גדול יותר',
  'Last Active': 'פעילות אחרונה',
  'Last activity:': 'פעילות אחרונה:',
  'Last activity: never': 'פעילות אחרונה: אף פעם',
  'Last updated:': 'עדכון אחרון:',
  'Learn more': 'למדו עוד',
  'Learn more about message templates': 'מידע נוסף על תבניות הודעות',
  'Learn more about permissions': 'מידע נוסף על הרשאות',
  'Leave blank to auto-generate': 'השאירו ריק ליצירה אוטומטית',
  Length: 'אורך',
  Less: 'פחות',
  'Let external apps authenticate users through this project. They register as OAuth clients, use your user directory, and receive tokens you issue.':
    'אפשרו לאפליקציות חיצוניות לאמת משתמשים דרך פרויקט זה. הן נרשמות כלקוחות OAuth, משתמשות במאגר המשתמשים שלכם ומקבלות טוקנים שאתם מנפיקים.',
  Limit: 'מגבלה',
  'Limit new users from signing up for your project, regardless of authentication method. You can still create users and team memberships from your Appwrite console.':
    'הגבילו הרשמה של משתמשים חדשים לפרויקט שלכם, ללא קשר לשיטת האימות. עדיין תוכלו ליצור משתמשים וחברויות בצוותים מקונסולת Appwrite.', // pragma: allowlist secret
  LinkedIn: 'LinkedIn',
  'Loading files...': 'טוען קבצים...',
  'Loading files…': 'טוען קבצים…',
  'Loading file…': 'טוען קובץ…',
  'Loading members...': 'טוען חברים...',
  'Loading team...': 'טוען צוות...',
  'Loading teams...': 'טוען צוותים...',
  'Loading users...': 'טוען משתמשים...',
  'Loading...': 'טוען...',
  'Loading…': 'טוען…',
  Location: 'מיקום',
  'Lowercase letters (a-z)': 'אותיות קטנות (a-z)',
  'MD5 signature': 'חתימת MD5',
  MFA: 'MFA',
  'MFA is currently disabled': 'MFA מושבת כעת',
  'MFA is currently enabled': 'MFA מופעל כעת',
  'MFA status': 'סטטוס MFA',
  'MIME type': 'סוג MIME',
  'Magic URL': 'Magic URL',
  'Max size:': 'גודל מקסימלי:',
  'Maximum allowed value is': 'הערך המקסימלי המותר הוא',
  'Maximum file size': 'גודל קובץ מקסימלי',
  'Maximum file size cannot exceed': 'גודל הקובץ המקסימלי לא יכול לעלות על',
  'Maximum file size has been updated': 'גודל הקובץ המקסימלי עודכן',
  'Maximum is': 'המקסימום הוא',
  'Maximum number of active sessions allowed per user.':
    'המספר המקסימלי של סשנים פעילים המותר לכל משתמש.',
  'Maximum number of users': 'מספר משתמשים מקסימלי',
  'Maximum:': 'מקסימום:',
  'Measuring preview size…': 'מודד את גודל התצוגה המקדימה…',
  'Member added successfully': 'החבר נוסף בהצלחה',
  'Member deleted successfully': 'החבר נמחק בהצלחה',
  Members: 'חברים',
  Membership: 'חברות',
  'Membership ID': 'מזהה חברות',
  'Membership created for team': 'החברות נוצרה עבור הצוות',
  'Membership removed': 'החברות הוסרה',
  'Membership updated': 'החברות עודכנה',
  Memberships: 'חברויות',
  Message: 'הודעה',
  Microsoft: 'Microsoft',
  'Microsoft Entra ID': 'Microsoft Entra ID',
  Mine: 'שלי',
  'Minimum 8 characters. No mandatory complexity rules; length is the primary control.':
    'מינימום 8 תווים. ללא כללי מורכבות מחייבים; האורך הוא הבקרה העיקרית.',
  'Minimum length': 'אורך מינימלי',
  'Minimum password length': 'אורך סיסמה מינימלי',
  Minutes: 'דקות',
  'Missing project ID or team ID': 'חסר מזהה פרויקט או מזהה צוות',
  'Missing project ID or user ID': 'חסר מזהה פרויקט או מזהה משתמש',
  'Mock phone numbers': 'מספרי טלפון מדומים',
  'Mock phone numbers are available on Appwrite Cloud Pro and higher plans.':
    'מספרי טלפון מדומים זמינים בתוכנית Appwrite Cloud Pro ובתוכניות גבוהות יותר.', // pragma: allowlist secret
  'Mock phone numbers have been updated': 'מספרי הטלפון המדומים עודכנו',
  Mon: "ב'",
  More: 'עוד',
  'Multi-factor authentication': 'אימות רב-שלבי',
  'Multi-factor authentication enabled': 'אימות רב-שלבי מופעל',
  'Multi-factor authentication has been disabled': 'אימות רב-שלבי הושבת',
  'Multi-factor authentication has been enabled': 'אימות רב-שלבי הופעל',
  'Multi-factor authentication not enabled': 'אימות רב-שלבי אינו מופעל',
  'My Team': 'הצוות שלי',
  'My application': 'האפליקציה שלי',
  'My project sign-in': 'התחברות לפרויקט שלי',
  'N/A': 'לא זמין',
  'NIST SP 800-63B': 'NIST SP 800-63B',
  Name: 'שם',
  'Name (A → Z)': 'שם (א → ת)',
  'Name (Z → A)': 'שם (ת → א)',
  'Name has been updated': 'השם עודכן',
  'Name is required': 'שם הוא שדה חובה',
  'Native mobile app': 'אפליקציית מובייל נייטיב',
  'Need a new user?': 'צריכים משתמש חדש?',
  Never: 'אף פעם',
  'New password': 'סיסמה חדשה',
  'Next page': 'עמוד הבא',
  'No identities linked to this user.': 'אין זהויות מקושרות למשתמש זה.',
  'No OAuth2 apps': 'אין אפליקציות OAuth2',
  'Connect with': 'התחברות עם',
  'Connect with Appwrite': 'התחברות עם Appwrite',
  'Connect with S3': 'התחברות עם S3',
  'Connect with this project': 'התחברות לפרויקט זה',
  'Register OAuth2 clients here when you want other products to let users connect with this project. Organization apps serve a different purpose. Create those under your organization when you want your users to connect their Appwrite account with your application.':
    'רשמו כאן לקוחות OAuth2 כאשר אתם רוצים שמוצרים אחרים יאפשרו למשתמשים להתחבר לפרויקט זה. לאפליקציות ארגון יש מטרה אחרת. צרו אותן תחת הארגון כאשר אתם רוצים שהמשתמשים שלכם יחברו את חשבון Appwrite שלהם ליישום שלכם.',
  'No Appwrite apps in this organization yet. Create one from the Create app tab.':
    'עדיין אין אפליקציות Appwrite בארגון זה. צרו אחת בלשונית יצירת אפליקציה.',
  'No active sessions': 'אין סשנים פעילים',
  'No activity on': 'אין פעילות בתאריך',
  'No authenticator app has been connected yet.':
    'עדיין לא חוברה אפליקציית אימות.',
  'No available teams': 'אין צוותים זמינים',
  'No available users': 'אין משתמשים זמינים',
  'No buckets found.': 'לא נמצאו באקטים.',
  'No buckets match your search.': 'אין באקטים התואמים את החיפוש שלכם.',
  'No buckets yet.': 'אין באקטים עדיין.',
  'No compression applied. Files are stored as-is.':
    'לא מוחלת דחיסה. הקבצים מאוחסנים כמות שהם.',
  'No expiration date.': 'אין תאריך תפוגה.',
  'No file selected': 'לא נבחר קובץ',
  'No files found': 'לא נמצאו קבצים',
  'No files match your filters': 'אין קבצים התואמים את המסננים שלכם',
  'No files yet': 'אין קבצים עדיין',
  'No identities available': 'אין זהויות זמינות',
  'No language found.': 'לא נמצאה שפה.',
  'No limit for your plan. Set to 0 for unlimited.':
    'אין מגבלה בתוכנית שלכם. הגדירו 0 לביטול הגבלה.',
  'No matching policies': 'אין מדיניות תואמת',
  'No members match your search.': 'אין חברים התואמים את החיפוש שלכם.',
  'No memberships available': 'אין חברויות זמינות',
  'No messaging targets configured for this user.':
    'לא הוגדרו יעדי הודעות למשתמש זה.',
  'No mock phone numbers configured': 'לא הוגדרו מספרי טלפון מדומים',
  'No name': 'ללא שם',
  'No providers match': 'אין ספקים תואמים',
  'No results for': 'אין תוצאות עבור',
  'No targets available': 'אין יעדים זמינים',
  'No team presets yet. Owners and developers can add presets for everyone in the organization using':
    'אין ערכות צוות עדיין. בעלים ומפתחים יכולים להוסיף ערכות לכל חברי הארגון באמצעות',
  'No teams yet': 'אין צוותים עדיין',
  'No template found.': 'לא נמצאה תבנית.',
  'No tokens found. Create a token to share this file publicly.':
    'לא נמצאו טוקנים. צרו טוקן לשיתוף ציבורי של קובץ זה.',
  'No users match your filters.': 'אין משתמשים התואמים את המסננים שלכם.',
  'No users yet': 'אין משתמשים עדיין',
  None: 'ללא',
  'Not compliant': 'לא תואם',
  Note: 'הערה',
  Null: 'Null',
  'Null width or height omits that dimension from the preview URL so the API derives sizing (often from the other side). A number is an explicit pixel target.':
    'רוחב או גובה ריקים משמיטים את המימד מכתובת התצוגה המקדימה כך שה-API גוזר את הגודל (לרוב מהצד השני). מספר הוא יעד פיקסלים מפורש.',
  'Numbers (0-9)': 'מספרים (0-9)',
  'OAuth libraries fetch this once to learn authorize, token, and JWKS endpoints. It should return JSON when opened in a browser.':
    'ספריות OAuth טוענות כתובת זו פעם אחת כדי לגלות את נקודות הקצה של authorize, ‏token ו-JWKS. פתיחה בדפדפן אמורה להחזיר JSON.',
  'OAuth2 app created': 'אפליקציית OAuth2 נוצרה',
  'OAuth2 app deleted': 'אפליקציית OAuth2 נמחקה',
  "OAuth2 clients registered against this project. These apps authenticate users through your project's authorization server.":
    'לקוחות OAuth2 הרשומים לפרויקט זה. אפליקציות אלו מאמתות משתמשים דרך שרת ההרשאות של הפרויקט שלכם.',
  'OAuth2 providers': 'ספקי OAuth2',
  'OAuth2 server': 'שרת OAuth2',
  'OAuth2 server docs': 'תיעוד שרת OAuth2',
  'OAuth2 server navigation': 'ניווט שרת OAuth2',
  'OAuth2 server section': 'אזור שרת OAuth2',
  'OAuth2 settings': 'הגדרות OAuth2',
  'OAuth app for Sign in with Appwrite on this project.':
    'אפליקציית OAuth עבור התחברות עם Appwrite בפרויקט זה.',
  'OAuth secret was created but the plaintext value was empty':
    'סוד OAuth נוצר אך ערך הטקסט הגלוי היה ריק',
  OIDC: 'OIDC',
  'OIDC discovery': 'Discovery של OIDC',
  'OIDC discovery URL': 'כתובת discovery של OIDC',
  'Authorization endpoint': 'נקודת קצה להרשאה',
  'Token endpoint': 'נקודת קצה לטוקנים',
  'Introspection endpoint': 'נקודת קצה ל-introspection',
  'JWKS URI': 'JWKS URI',
  'UserInfo endpoint': 'נקודת קצה ל-UserInfo',
  'Revocation endpoint': 'נקודת קצה לביטול',
  'Common endpoints from the discovery document. Most OAuth libraries only need the discovery URL.':
    'נקודות קצה נפוצות ממסמך ה-discovery. רוב ספריות ה-OAuth צריכות רק את כתובת ה-discovery.',
  'Share this URL with integrators. OAuth libraries fetch it once to learn authorize, token, and JWKS endpoints.':
    'שתפו כתובת זו עם אינטגרטורים. ספריות OAuth שולפות אותה פעם אחת כדי ללמוד את נקודות הקצה של הרשאה, טוקנים ו-JWKS.',
  'Point your consent screen at the authorization URL and choose which scopes clients can request.':
    'כוונו את מסך ההסכמה לכתובת ההרשאה ובחרו אילו היקפי הרשאה לקוחות יכולים לבקש.',
  'OTP Session': 'סשן OTP',
  Okta: 'Okta',
  'Organization app': 'אפליקציית ארגון',
  'Organization context is required to create or select an Appwrite app. Enter client ID and secret manually below.':
    'נדרש הקשר ארגון כדי ליצור או לבחור אפליקציית Appwrite. הזינו מזהה לקוח וסוד ידנית למטה.',
  'One-time password code': 'קוד חד-פעמי (OTP)',
  Only: 'רק',
  'Only alphanumeric characters are allowed': 'מותרים רק תווים אלפאנומריים',
  Opacity: 'אטימות',
  Open: 'פתיחה',
  'Open in Connect': 'פתיחה ב-Connect',
  'Open in new tab': 'פתיחה בכרטיסייה חדשה',
  'Open in Videos': 'פתיחה בסרטונים',
  'Open in new window': 'פתיחה בחלון חדש',
  'Open preview': 'פתחו תצוגה מקדימה',
  'Open your': 'פתחו את',
  'Operating system name': 'שם מערכת ההפעלה',
  'Optional custom ID': 'מזהה מותאם אישית (אופציונלי)',
  'Optional. If not provided, user will need to set password via recovery.':
    'אופציונלי. אם לא יסופק, המשתמש יצטרך להגדיר סיסמה באמצעות שחזור.',
  Original: 'מקורי',
  'Original (no conversion)': 'מקורי (ללא המרה)',
  Output: 'פלט',
  'Output format': 'פורמט פלט',
  Overview: 'סקירה כללית',
  'PCI DSS': 'PCI DSS',
  PNG: 'PNG',
  'Pan and zoom preview. Use the scroll wheel to zoom, drag to pan. Keys: + or = zoom in, - zoom out, 0 reset.':
    'הזזה והגדלה של התצוגה המקדימה. השתמשו בגלגלת להגדלה, גררו להזזה. מקשים: + או = להגדלה, - להקטנה, 0 לאיפוס.',
  'Partner "Sign in with your product"': 'שותף "התחברות עם המוצר שלכם"',
  Password: 'סיסמה',
  'Password has been updated': 'הסיסמה עודכנה',
  'Password must include at least one lowercase letter (a-z)':
    'הסיסמה חייבת לכלול לפחות אות קטנה אחת (a-z)',
  'Password must include at least one number (0-9)':
    'הסיסמה חייבת לכלול לפחות מספר אחד (0-9)',
  'Password must include at least one symbol (non-alphanumeric character)':
    'הסיסמה חייבת לכלול לפחות סימן אחד (תו לא אלפאנומרי)',
  'Password must include at least one uppercase letter (A-Z)':
    'הסיסמה חייבת לכלול לפחות אות גדולה אחת (A-Z)',
  Passwords: 'סיסמאות',
  'Paste key': 'הדבקת מפתח',
  'Paste the URI below exactly and save. Mismatched URLs will cause sign-in to fail.':
    'הדביקו את הכתובת שלמטה במדויק ושמרו. כתובות לא תואמות יגרמו לכישלון ההתחברות.',
  PayPal: 'PayPal',
  'Payment environments typically require 8+ characters with mixed character types.':
    'סביבות תשלום דורשות בדרך כלל 8 תווים ומעלה עם סוגי תווים מעורבים.',
  Pending: 'ממתין',
  'Pending upload': 'ממתין להעלאה',
  'Permanently delete this bucket and all its files. This action cannot be undone.':
    'מחקו לצמיתות באקט זה ואת כל הקבצים שבו. פעולה זו אינה ניתנת לביטול.',
  'Permanently delete this file. This action cannot be undone.':
    'מחקו קובץ זה לצמיתות. פעולה זו אינה ניתנת לביטול.',
  'Permanently delete this team from the project. This action cannot be undone.':
    'מחקו צוות זה לצמיתות מהפרויקט. פעולה זו אינה ניתנת לביטול.',
  'Permanently delete this user from the project. This action cannot be undone.':
    'מחקו משתמש זה לצמיתות מהפרויקט. פעולה זו אינה ניתנת לביטול.',
  'Permission string': 'מחרוזת הרשאה',
  Permissions: 'הרשאות',
  'Personal data': 'מידע אישי',
  Phone: 'טלפון',
  'Phone has been updated': 'הטלפון עודכן',
  'Phone number': 'מספר טלפון',
  "Phone number must start with '+' and maximum of 15 digits.":
    "מספר טלפון חייב להתחיל ב-'+' ולהכיל עד 15 ספרות.",
  'Phone unverified': 'טלפון לא מאומת',
  'Phone verified': 'טלפון מאומת',
  'Picker or hex (no #). Up to 12 API chars. Clear to omit.':
    'בוחר צבע או hex (ללא #). עד 12 תווי API. נקו כדי להשמיט.',
  'Plan limit:': 'מגבלת תוכנית:',
  'Please select a locale': 'בחרו שפה',
  'Please select at least one file to upload': 'בחרו לפחות קובץ אחד להעלאה',
  Policies: 'מדיניות',
  'Policies navigation': 'ניווט מדיניות',
  'Policies section': 'אזור מדיניות',
  Popular: 'פופולרי',
  'Preferences have been updated': 'ההעדפות עודכנו',
  Preset: 'Preset',
  'Preset name': 'שם ערכה',
  'Preset removed': 'הערכה הוסרה',
  'Preset saved': 'הערכה נשמרה',
  'Preset saved for team': 'הערכה נשמרה עבור הצוות',
  Presets: 'Presets',
  'Presets adjust the fields below. Review and click Update to save.':
    'ערכות מעדכנות את השדות שלמטה. בדקו ולחצו על עדכון כדי לשמור.',
  Preview: 'תצוגה מקדימה',
  'Preview URL copied': 'כתובת התצוגה המקדימה הועתקה',
  'Preview downloaded': 'התצוגה המקדימה הורדה',
  'Preview only. No account is created.': 'תצוגה מקדימה בלבד. לא נוצר חשבון.',
  'Preview size unavailable · original': 'גודל תצוגה מקדימה לא זמין · מקורי',
  'Previous page': 'עמוד קודם',
  Privacy: 'פרטיות',
  'Private key loaded. Upload another file or paste to replace.':
    'המפתח הפרטי נטען. העלו קובץ אחר או הדביקו כדי להחליף.',
  'Profile avatar · 128 × 128': 'תמונת פרופיל · 128 × 128',
  Project: 'פרויקט',
  'Project ID is required': 'מזהה פרויקט הוא שדה חובה',
  'Project endpoint and credentials for external tooling - in progress.':
    'נקודת קצה ופרטי גישה של הפרויקט לכלים חיצוניים - בפיתוח.',
  'Project endpoint and credentials for rclone, Terraform, AWS CLI, and custom pipelines.':
    'נקודת קצה ופרטי גישה של הפרויקט עבור rclone, Terraform, AWS CLI וצינורות מותאמים.',
  'Connect Appwrite Storage to rclone, AWS CLI, and custom pipelines with a project-scoped HTTPS endpoint and SigV4 signing.':
    'חברו את Appwrite Storage ל-rclone, AWS CLI וצינורות מותאמים עם Endpoint HTTPS מוגבל לפרויקט וחתימת SigV4.',
  'Use your project ID as the access key and an API key with these Storage scopes as the secret:':
    'השתמשו במזהה הפרויקט כמפתח גישה ובמפתח API עם הרשאות Storage אלה כסוד:',
  'API keys are only shown once at creation.':
    'מפתחות API מוצגים רק פעם אחת בעת היצירה.',
  'Required Storage scopes:': 'Storage scopes נדרשים:',
  'An API key with buckets.read, buckets.write, files.read, and files.write scopes.':
    'מפתח API עם הרשאות buckets.read, buckets.write, files.read ו-files.write.',
  'S3 clients verify SigV4 signatures with your API key. The key must include all four Storage scopes above so clients can list buckets and read or write objects.':
    'לקוחות S3 מאמתים חתימות SigV4 עם מפתח ה-API. המפתח חייב לכלול את ארבע הרשאות ה-Storage למעלה כדי לאפשר רשימת באקטים וקריאה או כתיבה של אובייקטים.',
  'Create S3 API key': 'יצירת מפתח API ל-S3',
  'S3 Storage access': 'גישת S3 Storage',
  'The AWS CLI cannot attach X-Appwrite-Api-Key. Use the same project ID and API key for SigV4 signing.':
    'ל-AWS CLI אין אפשרות לצרף X-Appwrite-Api-Key. השתמשו באותו מזהה פרויקט ומפתח API לחתימת SigV4.',
  'Project name': 'שם פרויקט',
  Provider: 'ספק',
  'Provider ID': 'מזהה ספק',
  'Provider ID, identifier, and name are required for push targets':
    'מזהה ספק, מזהה ושם נדרשים עבור יעדי push',
  'Provider Type': 'סוג ספק',
  Public: 'ציבורי',
  'Public clients': 'לקוחות ציבוריים',
  Push: 'Push',
  Quality: 'איכות',
  'Quick setup': 'הגדרה מהירה',
  'Quick setup registers this callback URL on your Appwrite app automatically. Verify it matches if you configure credentials manually.':
    'ההגדרה המהירה רושמת אוטומטית את כתובת ה-callback באפליקציית Appwrite שלכם. ודאו שהיא תואמת אם אתם מגדירים פרטי גישה ידנית.',
  'Quality & format': 'איכות ופורמט',
  'Quality & format reset': 'איכות ופורמט אופסו',
  Read: 'קריאה',
  'Read permission for': 'הרשאת קריאה עבור',
  'Redirect URI': 'כתובת הפניה (Redirect URI)',
  'Redirect URIs': 'כתובות הפניה (Redirect URIs)',
  'Redirect URL': 'כתובת הפניה (Redirect URL)',
  Redo: 'ביצוע מחדש',
  'Refresh token TTL': 'משך תוקף טוקן רענון (TTL)',
  'Regenerate phone number': 'יצירת מספר טלפון מחדש',
  'Regenerate verification code': 'יצירת קוד אימות מחדש',
  "Register a client that can authenticate users through this project's OAuth2 server.":
    'רשמו לקוח שיכול לאמת משתמשים דרך שרת ה-OAuth2 של פרויקט זה.',
  'Register this callback URL in the': 'רשמו את כתובת ה-callback הזו אצל',
  'Reject sign-ups and email updates from free providers such as Gmail, Yahoo, and Outlook. Useful when seats should tie to a work organization. Applies at sign-up and email change only - not to existing sessions.':
    'דחו הרשמות ועדכוני אימייל מספקים חינמיים כמו Gmail, Yahoo ו-Outlook. שימושי כאשר החשבונות אמורים להיות משויכים לארגון. חל בהרשמה ובשינוי אימייל בלבד, לא על סשנים קיימים.',
  'Reject sign-ups and email updates that use corporate or organization-managed domains. Useful when your project should only accept personal email addresses.':
    'דחו הרשמות ועדכוני אימייל המשתמשים בדומיינים ארגוניים או מנוהלים על ידי ארגון. שימושי כאשר הפרויקט שלכם צריך לקבל רק כתובות אימייל אישיות.',
  'Reject sign-ups and email updates that use disposable or temporary inbox providers (e.g. Mailinator). Appwrite validates each address against a provider database maintained by the Appwrite team, built from public blocklists and other trusted online sources, and refreshed on a regular cadence.':
    'דחו הרשמות ועדכוני אימייל המשתמשים בספקי תיבות דואר חד-פעמיות או זמניות (למשל Mailinator). ‏Appwrite מאמת כל כתובת מול מסד נתונים של ספקים המתוחזק על ידי צוות Appwrite, שנבנה מרשימות חסימה ציבוריות וממקורות מקוונים מהימנים אחרים, ומתעדכן באופן שוטף.', // pragma: allowlist secret
  'Reject sign-ups and email updates that use subaddresses, tags, or other provider-specific variations of the same inbox (e.g. user+folder@outlook.com, user+tag@yahoo.com).':
    'דחו הרשמות ועדכוני אימייל המשתמשים בתת-כתובות, תגיות או וריאציות אחרות של אותה תיבת דואר בהתאם לספק (למשל user+folder@outlook.com, ‏user+tag@yahoo.com).',
  Remove: 'הסרה',
  'Remove authenticator': 'הסרת אפליקציית האימות',
  'Remove from team': 'הסרה מהצוות',
  'Remove metadata from uploaded images': 'הסרת מטא-נתונים מתמונות שהועלו',
  "Remove metadata such as location, device, and capture time from images uploaded to this bucket. The color profile and orientation are kept. For file size above 20MB metadata is not removed even if it's enabled. This change will only apply to new files uploaded after the update.":
    'הסירו מטא-נתונים כמו מיקום, מכשיר ומועד הצילום מתמונות שמועלות לבאקט זה. פרופיל הצבע והכיוון נשמרים. עבור קבצים בגודל מעל 20MB המטא-נתונים אינם מוסרים גם אם האפשרות מופעלת. שינוי זה יחול רק על קבצים חדשים שיועלו לאחר העדכון.',
  'Remove mock phone number': 'הסרת מספר טלפון מדומה',
  'Remove private key': 'הסרת מפתח פרטי',
  'Remove this membership. The user will lose access to this team. This action cannot be undone.':
    'הסירו חברות זו. המשתמש יאבד גישה לצוות זה. פעולה זו אינה ניתנת לביטול.',
  'Replace file': 'החלפת קובץ',
  'Reply to': 'כתובת למענה',
  'Require PKCE': 'דרישת PKCE',
  'Required character types': 'סוגי תווים נדרשים',
  Reset: 'איפוס',
  'Reset Password': 'איפוס סיסמה',
  'Reset all': 'איפוס הכל',
  'Reset email template?': 'לאפס את תבנית האימייל?',
  'Reset pan and zoom': 'איפוס הזזה והגדלה',
  'Reset quality and format': 'איפוס איכות ופורמט',
  'Reset size and crop': 'איפוס גודל וחיתוך',
  'Reset style and effects': 'איפוס סגנון ואפקטים',
  'Reset to default': 'איפוס לברירת מחדל',
  Resize: 'שינוי גודל',
  'Resize file table and preview': 'שינוי גודל טבלת הקבצים והתצוגה המקדימה',
  'Resize from': 'שינוי גודל מכיוון',
  'Restrict file uploads to specific file extensions. Maximum of 100 extensions are allowed, each 64 characters long. Leave empty to allow all.':
    'הגבילו העלאת קבצים לסיומות קבצים ספציפיות. מותרות עד 100 סיומות, כל אחת באורך של עד 64 תווים. השאירו ריק כדי לאפשר הכל.',
  'Review and upload in the dialog that opens next.':
    'בדקו והעלו בחלון שייפתח כעת.',
  'Revoke session': 'ביטול סשן',
  Role: 'תפקיד',
  Roles: 'תפקידים',
  'Roles are used to manage access permissions.':
    'תפקידים משמשים לניהול הרשאות גישה.',
  'Rotate: drag in a circle, or use Left and Right arrow keys. Shift with arrows rotates 15 degrees.':
    'סיבוב: גררו במעגל, או השתמשו בחיצים שמאלה וימינה. Shift עם החיצים מסובב 15 מעלות.',
  'Rotation (degrees)': 'סיבוב (מעלות)',
  'S3-compatible access': 'גישה תואמת S3',
  'SDK example': 'דוגמת SDK',
  'SMTP required': 'נדרש SMTP',
  'SMTP server required': 'נדרש שרת SMTP',
  Salesforce: 'Salesforce',
  Sat: "ש'",
  'Save current parameters': 'שמירת הפרמטרים הנוכחיים',
  'Save preset': 'שמירת ערכה',
  'Saved to your account. Team presets require owner or developer access.':
    'נשמר לחשבון שלכם. ערכות צוות דורשות גישת בעלים או מפתח.',
  Scopes: 'הרשאות גישה',
  'Search OAuth2 server...': 'חיפוש בשרת OAuth2...',
  'Search buckets...': 'חיפוש באקטים…',
  'Search files...': 'חיפוש קבצים...',
  'Search languages...': 'חיפוש שפות...',
  'Search members...': 'חיפוש חברים...',
  'Search policies...': 'חיפוש מדיניות...',
  'Search providers...': 'חיפוש ספקים...',
  'Search teams by name or ID...': 'חיפוש צוותים לפי שם או מזהה...',
  'Search teams...': 'חיפוש צוותים...',
  'Search templates...': 'חיפוש תבניות...',
  'Search users by name, email, or ID...':
    'חיפוש משתמשים לפי שם, אימייל או מזהה...',
  'Search users...': 'חיפוש משתמשים...',
  Seconds: 'שניות',
  Security: 'אבטחה',
  'Security has been updated': 'האבטחה עודכנה',
  'See whether your current settings meet widely used password guidance. Stricter policies than a standard still count as compliant.':
    'בדקו האם ההגדרות הנוכחיות שלכם עומדות בהנחיות סיסמאות נפוצות. מדיניות מחמירה יותר מהתקן עדיין נחשבת תואמת.',
  'Select Teams': 'בחירת צוותים',
  'Select Users': 'בחירת משתמשים',
  'Select a .p8 file downloaded from Apple Developer.':
    'בחרו קובץ ‎.p8 שהורד מ-Apple Developer.',
  'Select a bucket': 'בחרו באקט',
  'Select a row in the table to view preview and metadata, or use Create file in the header to upload.':
    'בחרו שורה בטבלה כדי לצפות בתצוגה מקדימה ובמטא-נתונים, או השתמשו ביצירת קובץ בכותרת כדי להעלות.',
  'Select a team': 'בחרו צוות',
  'Select a team and assign roles for this user.':
    'בחרו צוות והקצו תפקידים למשתמש זה.',
  'Select a user': 'בחרו משתמש',
  'Select algorithm': 'בחרו אלגוריתם',
  'Select an app': 'בחרו אפליקציה',
  'Select an existing user and assign team roles.':
    'בחרו משתמש קיים והקצו תפקידי צוות.',
  'Select app': 'בחירת אפליקציה',
  'Select bucket': 'בחירת באקט',
  'Select language...': 'בחירת שפה...',
  'Select teams': 'בחירת צוותים',
  'Select template...': 'בחירת תבנית...',
  'Select users': 'בחירת משתמשים',
  'Send a recovery email to users that forget their password.':
    'שלחו אימייל שחזור למשתמשים ששכחו את סיסמתם.',
  'Send a two-factor authentication email to a user.':
    'שלחו אימייל אימות דו-שלבי למשתמש.',
  'Send a verification email to users that sign in with their email and password.':
    'שלחו אימייל אימות למשתמשים המתחברים עם אימייל וסיסמה.',
  'Send an email to users that sign in with a magic URL.':
    'שלחו אימייל למשתמשים המתחברים באמצעות Magic URL.',
  'Send an email to users that sign in with an email OTP.':
    'שלחו אימייל למשתמשים המתחברים באמצעות Email OTP.',
  'Send an email to users when a new session is created.':
    'שלחו אימייל למשתמשים כאשר נוצר סשן חדש.',
  'Send an invitation email to become a member of your project.':
    'שלחו אימייל הזמנה להצטרפות כחבר בפרויקט שלכם.',
  'Sender email': 'אימייל שולח',
  'Sender name': 'שם שולח',
  'Server status': 'סטטוס שרת',
  'Server status has been updated.': 'סטטוס השרת עודכן.',
  'Server-side apps that store a': 'אפליקציות צד שרת השומרות',
  'Session Alert': 'התראת סשן',
  'Session alerts': 'התראות סשן',
  'Session has been deleted': 'הסשן נמחק',
  'Session length': 'משך סשן',
  'Session length cannot exceed 365 days (1 year)':
    'משך הסשן לא יכול לעלות על 365 ימים (שנה אחת)',
  Sessions: 'סשנים',
  'Sessions limit': 'מגבלת סשנים',
  'Sessions limit has been updated': 'מגבלת הסשנים עודכנה',
  'Set an authorization URL below, then click Update.':
    'הזינו כתובת URL להרשאה למטה, ואז לחצו על עדכון.',
  'Set authorization, token, and user info URLs manually only when your provider does not expose a well-known metadata URL.':
    'הגדירו ידנית כתובות הרשאה, טוקנים ופרטי משתמש רק כאשר הספק שלכם אינו חושף כתובת מטא-נתונים well-known.',
  'Set minimum length and character requirements for user passwords. Rules apply when users sign up, reset their password, or change their password through your app. Existing passwords stay valid until the user sets a new one. Password updates from the Appwrite console also validate against this policy.':
    'הגדירו אורך מינימלי ודרישות תווים לסיסמאות משתמשים. הכללים חלים כשמשתמשים נרשמים, מאפסים את סיסמתם או משנים אותה דרך האפליקציה שלכם. סיסמאות קיימות נשארות בתוקף עד שהמשתמש מגדיר חדשה. עדכוני סיסמה מקונסולת Appwrite נבדקים גם הם מול מדיניות זו.', // pragma: allowlist secret
  'Set the locale using': 'הגדירו את השפה באמצעות',
  'Set the maximum file size allowed.': 'הגדירו את גודל הקובץ המקסימלי המותר.',
  'Set the maximum number of passwords saved per user. Enabling this option prevents users from reusing recent passwords by comparing the new password with their password history.':
    'הגדירו את מספר הסיסמאות המקסימלי שנשמר לכל משתמש. הפעלת אפשרות זו מונעת ממשתמשים לעשות שימוש חוזר בסיסמאות אחרונות על ידי השוואת הסיסמה החדשה עם היסטוריית הסיסמאות שלהם.',
  "Set to 0 to use the server's maximum limit":
    'הגדירו 0 כדי להשתמש במגבלה המקסימלית של השרת',
  'Set up SMTP server': 'הגדרת שרת SMTP',
  'Set up SMTP to reset email templates': 'הגדירו SMTP כדי לאפס תבניות אימייל',
  'Set up an SMTP server to edit the message body':
    'הגדירו שרת SMTP כדי לערוך את גוף ההודעה',
  Settings: 'הגדרות',
  'Share the discovery URL with integrators. Point your consent screen at the authorization URL.':
    'שתפו את כתובת ה-discovery עם אינטגרטורים. כוונו את מסך ההסכמה שלכם לכתובת ההרשאה.',
  'Show password': 'הצגת סיסמה',
  'Sign in with Appwrite': 'התחברות עם Appwrite',
  'Sign out all users': 'התנתקות כל המשתמשים',
  'Single-page app': 'אפליקציית עמוד יחיד (SPA)',
  Size: 'גודל',
  'Size & crop': 'גודל וחיתוך',
  'Size & crop reset': 'גודל וחיתוך אופסו',
  'Skipped file:': 'קובץ שדולג:',
  'Skipped files:': 'קבצים שדולגו:',
  Slack: 'Slack',
  'Social preview · 1200 × 630': 'תצוגה מקדימה לרשתות חברתיות · 1200 × 630',
  'Social providers': 'ספקי OAuth',
  "Sorry, we couldn't find": 'מצטערים, לא הצלחנו למצוא את',
  'Sort buckets': 'מיון באקטים',
  'Sort by attribute and direction': 'מיון לפי מאפיין וכיוון',
  Spotify: 'Spotify',
  'Standard requires lowercase letters': 'התקן דורש אותיות קטנות',
  'Standard requires numbers': 'התקן דורש מספרים',
  'Standard requires symbols': 'התקן דורש סימנים',
  'Standard requires uppercase letters': 'התקן דורש אותיות גדולות',
  Status: 'סטטוס',
  Storage: 'אחסון',
  Strength: 'חוזק',
  Strong: 'חזק',
  'Style & effects': 'סגנון ואפקטים',
  'Style & effects reset': 'סגנון ואפקטים אופסו',
  Subject: 'נושא',
  'Submit a PR': 'שלחו PR',
  'Successfully deleted': 'נמחקו בהצלחה',
  'Suggested:': 'מוצע:',
  Sun: "א'",
  'Symbols (non-alphanumeric)': 'סימנים (לא אלפאנומריים)',
  Target: 'יעד',
  'Target ID': 'מזהה יעד',
  'Target has been created': 'היעד נוצר',
  Targets: 'יעדים',
  Team: 'צוות',
  'Team ID': 'מזהה צוות',
  'Team ID:': 'מזהה צוות:',
  'Team ID is required': 'מזהה צוות הוא שדה חובה',
  'Team Invites': 'הזמנות לצוות',
  'Team created successfully': 'הצוות נוצר בהצלחה',
  'Team deleted': 'הצוות נמחק',
  'Team deleted successfully': 'הצוות נמחק בהצלחה',
  'Team name': 'שם צוות',
  'Team name is required': 'שם צוות הוא שדה חובה',
  'Team not found': 'הצוות לא נמצא',
  'Membership not found': 'החברות לא נמצאה',
  'Target not found': 'היעד לא נמצא',
  'Team presets are available when the project belongs to an organization.':
    'ערכות צוות זמינות כאשר הפרויקט שייך לארגון.',
  Teams: 'צוותים',
  Templates: 'תבניות',
  'Test a password against the settings on the left before you save. This preview uses the same rules as Appwrite auth validation.':
    'בדקו סיסמה מול ההגדרות שמשמאל לפני השמירה. תצוגה מקדימה זו משתמשת באותם כללים כמו בדיקת הסיסמאות של Appwrite Auth.', // pragma: allowlist secret
  'The app binary is the client. PKCE is required because the secret cannot be protected.':
    'קובץ האפליקציה הוא הלקוח. PKCE נדרש מכיוון שלא ניתן להגן על הסוד.',
  'The preview reflects opacity when the output format supports transparency.':
    'התצוגה המקדימה משקפת אטימות כאשר פורמט הפלט תומך בשקיפות.',
  'This action cannot be undone.': 'פעולה זו אינה ניתנת לביטול.',
  'This bucket is disabled and not accessible to end users through the API. Console actions remain available.':
    'באקט זה מושבת ואינו נגיש למשתמשי קצה דרך ה-API. פעולות בקונסולה נשארות זמינות.',
  'This password does not meet your policy.':
    'סיסמה זו אינה עומדת במדיניות שלכם.',
  'This password meets your current policy settings.':
    'סיסמה זו עומדת בהגדרות המדיניות הנוכחיות שלכם.',
  'This provider can be used for new sessions':
    'ניתן להשתמש בספק זה לסשנים חדשים',
  'This provider is turned off for this project': 'ספק זה כבוי עבור פרויקט זה',
  "This token doesn't expire. Be cautious when sharing links.":
    'לטוקן זה אין תפוגה. היזהרו בעת שיתוף קישורים.',
  'This user cannot impersonate others': 'משתמש זה אינו יכול להתחזות לאחרים',
  "This user doesn't have any active sessions at the moment.":
    'למשתמש זה אין סשנים פעילים כרגע.',
  'This user is not a member of any teams.': 'משתמש זה אינו חבר באף צוות.',
  'This user may impersonate others in this project':
    'משתמש זה רשאי להתחזות לאחרים בפרויקט זה',
  'This video could not be played inline. Try Open preview or Download.':
    'לא ניתן להציג סרטון זה בתוך העמוד. נסו לפתוח תצוגה מקדימה או להוריד.',
  'This will immediately sign out every user in the project by invalidating all their active sessions. Users can sign in again afterwards, and API keys are not affected.':
    'פעולה זו תנתק באופן מיידי כל משתמש בפרויקט על ידי ביטול כל הסשנים הפעילים שלו. המשתמשים יוכלו להתחבר שוב לאחר מכן, ומפתחות API אינם מושפעים.',
  'This will permanently delete the bucket and all its files. This action cannot be undone.':
    'פעולה זו תמחק לצמיתות את הבאקט ואת כל הקבצים שבו. פעולה זו אינה ניתנת לביטול.',
  Thu: "ה'",
  'Time period': 'פרק זמן',
  Today: 'היום',
  'Toggled personal data checks for passwords':
    'בדיקת מידע אישי בסיסמאות עודכנה',
  Token: 'טוקן',
  'Token actions': 'פעולות טוקן',
  'Token has been created': 'הטוקן נוצר',
  'Token has been deleted': 'הטוקן נמחק',
  'Token lifetimes': 'משך חיי טוקנים',
  'Token lifetimes have been updated.': 'משך חיי הטוקנים עודכן.',
  Tokens: 'טוקנים',
  'Total active days:': 'סך ימים פעילים:',
  'Total sessions:': 'סך סשנים:',
  Transform: 'טרנספורמציה',
  'Transform image': 'טרנספורמציית תמונה',
  'Try a different search.': 'נסו חיפוש אחר.',
  'Try a password...': 'נסו סיסמה...',
  'Try adjusting or clearing filters. You can also drop files anywhere here to upload new ones.':
    'נסו לשנות או לנקות את המסננים. אפשר גם לשחרר קבצים בכל מקום כאן כדי להעלות חדשים.',
  'Try adjusting your search': 'נסו לשנות את החיפוש',
  Tue: "ג'",
  Twitter: 'Twitter',
  Type: 'סוג',
  'Type and press Enter or comma to add extensions':
    'הקלידו ולחצו Enter או פסיק להוספת סיומות',
  'Type and press Enter or comma to add labels':
    'הקלידו ולחצו Enter או פסיק להוספת תוויות',
  'Type the bucket name to confirm': 'הקלידו את שם הבאקט לאישור',
  URL: 'כתובת URL',
  'URL of the OpenID Provider metadata document (/.well-known/openid-configuration). Appwrite loads authorization, token, and userinfo endpoints from the JSON response.':
    'כתובת מסמך המטא-נתונים של ספק ה-OpenID ‏(‎/.well-known/openid-configuration). ‏Appwrite טוען את נקודות הקצה של הרשאה, טוקנים ופרטי משתמש מתגובת ה-JSON.', // pragma: allowlist secret
  'Unblock Account': 'ביטול חסימת חשבון',
  Undo: 'ביטול פעולה',
  Unit: 'יחידה',
  Unknown: 'לא ידוע',
  'Unknown device': 'מכשיר לא ידוע',
  'Unknown error': 'שגיאה לא ידועה',
  Unlimited: 'ללא הגבלה',
  Unverified: 'לא מאומת',
  'Unverify Email': 'ביטול אימות אימייל',
  'Unverify Phone': 'ביטול אימות טלפון',
  Update: 'עדכון',
  'Update email': 'עדכון אימייל',
  'Update labels': 'עדכון תוויות',
  'Update membership': 'עדכון חברות',
  'Update name': 'עדכון שם',
  'Update password': 'עדכון סיסמה',
  'Update permission for': 'עדכון הרשאה עבור',
  'Update phone': 'עדכון טלפון',
  'Update preferences': 'עדכון העדפות',
  'Update team preferences as key-value pairs.':
    'עדכנו העדפות צוות כזוגות מפתח-ערך.',
  'Update template': 'עדכון תבנית',
  "Update the team's display name.": 'עדכנו את שם התצוגה של הצוות.',
  "Update the user's display name.": 'עדכנו את שם התצוגה של המשתמש.',
  "Update the user's email address.": 'עדכנו את כתובת האימייל של המשתמש.',
  "Update the user's password.": 'עדכנו את הסיסמה של המשתמש.',
  "Update the user's phone number.": 'עדכנו את מספר הטלפון של המשתמש.',
  'Update user preferences as key-value pairs.':
    'עדכנו העדפות משתמש כזוגות מפתח-ערך.',
  "Update your bucket's display name. This will be visible to all organization members.":
    'עדכנו את שם התצוגה של הבאקט. השם יהיה גלוי לכל חברי הארגון.',
  Updated: 'עודכן',
  'Updated (newest first)': 'עודכן (החדש ביותר תחילה)',
  'Updated (oldest first)': 'עודכן (הישן ביותר תחילה)',
  'Updated deny aliased emails policy':
    'מדיניות חסימת כתובות אימייל עם כינוי עודכנה',
  'Updated deny corporate emails policy':
    'מדיניות חסימת כתובות אימייל ארגוניות עודכנה',
  'Updated deny disposable emails policy':
    'מדיניות חסימת כתובות אימייל חד-פעמיות עודכנה',
  'Updated deny free emails policy':
    'מדיניות חסימת כתובות אימייל חינמיות עודכנה',
  'Updated password dictionary check.': 'בדיקת מילון הסיסמאות עודכנה.',
  'Updated password history limit.': 'מגבלת היסטוריית הסיסמאות עודכנה.',
  'Updated password strength requirements': 'דרישות חוזק הסיסמה עודכנו',
  'Updated privacy': 'הפרטיות עודכנה',
  'Updated project users limit successfully':
    'מגבלת המשתמשים בפרויקט עודכנה בהצלחה',
  'Updated session alerts.': 'התראות הסשן עודכנו.',
  'Updated session invalidation check.': 'בדיקת ביטול תוקף הסשנים עודכנה.',
  'Updated session length successfully': 'משך הסשן עודכן בהצלחה',
  Upgrade: 'שדרוג',
  'Upload a new .p8 file to replace the current key':
    'העלו קובץ ‎.p8 חדש כדי להחליף את המפתח הנוכחי',
  'Upload file': 'העלאת קובץ',
  'Upload files to this bucket.': 'העלו קבצים לבאקט זה.',
  'Upload operations': 'פעולות העלאה',
  'Upload progress': 'התקדמות העלאה',
  'Upload your first file to this bucket': 'העלו את הקובץ הראשון שלכם לבאקט זה',
  'Uppercase letters (A-Z)': 'אותיות גדולות (A-Z)',
  'Use arrow keys to nudge; Alt for larger steps. Hold Shift with corner handles to keep aspect. Pointer drag with Shift locks aspect.':
    'השתמשו בחיצים להזזה עדינה; Alt לצעדים גדולים יותר. החזיקו Shift עם ידיות הפינה לשמירת יחס. גרירה עם Shift נועלת את היחס.',
  'Use app and fill credentials': 'שימוש באפליקציה ומילוי פרטי גישה',
  'Use custom target ID': 'שימוש במזהה יעד מותאם אישית',
  'Use format': 'השתמשו בפורמט',
  'Use the field labels below as they appear in the provider dashboard when entering client credentials.':
    'השתמשו בתוויות השדות שלמטה כפי שהן מופיעות בלוח הבקרה של הספק בעת הזנת פרטי לקוח.',
  'Use the token-based URL below to access this file securely.':
    'השתמשו בכתובת מבוססת הטוקן שלמטה לגישה מאובטחת לקובץ זה.',
  'Use these variables in your message to insert dynamic content. Click a variable to insert it at the cursor in the subject or message, or to copy it.':
    'השתמשו במשתנים אלה בהודעה שלכם כדי להוסיף תוכן דינמי. לחצו על משתנה כדי להוסיף אותו במיקום הסמן בנושא או בהודעה, או כדי להעתיק אותו.',
  User: 'משתמש',
  'User ID': 'מזהה משתמש',
  'User ID:': 'מזהה משתמש:',
  'User ID is required': 'מזהה משתמש הוא שדה חובה',
  'User created successfully': 'המשתמש נוצר בהצלחה',
  'User deleted': 'המשתמש נמחק',
  'User deleted successfully': 'המשתמש נמחק בהצלחה',
  'User has connected an authenticator app for two-factor authentication.':
    'המשתמש חיבר אפליקציית אימות לאימות דו-שלבי.',
  'Identities link this user to accounts they sign in with elsewhere, such as an OAuth2 provider or an LDAP directory.':
    'זהויות מקשרות את המשתמש הזה לחשבונות שאיתם הוא מתחבר במקומות אחרים, כמו ספק OAuth2 או ספריית LDAP.',
  'User impersonation': 'התחזות למשתמש',
  'User impersonation has been disabled for this account':
    'התחזות למשתמש הושבתה עבור חשבון זה',
  'User impersonation has been enabled for this account':
    'התחזות למשתמש הופעלה עבור חשבון זה',
  'User labels have been updated': 'תוויות המשתמש עודכנו',
  'User name': 'שם משתמש',
  'User not found': 'המשתמש לא נמצא',
  'User targets': 'יעדי משתמש',
  'User targets include emails, phone numbers, and devices with your app installed. These targets can subscribe to a topic and receive messages published to it.':
    'יעדי משתמש כוללים כתובות אימייל, מספרי טלפון ומכשירים שבהם מותקנת האפליקציה שלכם. יעדים אלה יכולים להירשם לנושא ולקבל הודעות המתפרסמות בו.', // pragma: allowlist secret
  Users: 'משתמשים',
  'Users limit': 'מגבלת משתמשים',
  'Using templates in your app': 'שימוש בתבניות באפליקציה שלכם',
  'Validate password': 'בדיקת סיסמה',
  Value: 'ערך',
  Verification: 'אימות',
  'Verification code': 'קוד אימות',
  Verified: 'מאומת',
  'Verify Email': 'אימות אימייל',
  'Verify Phone': 'אימות טלפון',
  'Video preview:': 'תצוגה מקדימה של סרטון:',
  View: 'תצוגה',
  'View and manage the selected storage file': 'צפו ונהלו את קובץ האחסון שנבחר',
  'View token': 'צפייה בטוקן',
  WebP: 'WebP',
  Wed: "ד'",
  Weeks: 'שבועות',
  "When enabled, this user may use the Appwrite client SDK's impersonation support in your app: you designate which other project user a session should run as, and the SDK applies that context on outgoing requests so the API treats each call like it came from the impersonated user - permissions, data access, and limits follow that identity.":
    'כאשר אפשרות זו מופעלת, משתמש זה רשאי להשתמש בתמיכת ההתחזות של Appwrite client SDK באפליקציה שלכם: אתם קובעים בתור איזה משתמש אחר בפרויקט הסשן ירוץ, וה-SDK מחיל את ההקשר הזה על בקשות יוצאות כך שה-API מתייחס לכל קריאה כאילו הגיעה מהמשתמש שמתחזים אליו. הרשאות, גישה לנתונים ומגבלות נקבעות לפי אותה זהות.', // pragma: allowlist secret
  'When file security is enabled, users can access a file if they have':
    'כאשר אבטחת קבצים מופעלת, משתמשים יכולים לגשת לקובץ אם יש להם',
  Why: 'מדוע',
  'Width (px)': 'רוחב (px)',
  Write: 'כתיבה',
  'Write permission for': 'הרשאת כתיבה עבור',
  Yesterday: 'אתמול',
  "You don't have permission to create buckets.": 'אין לכם הרשאה ליצור באקטים.',
  "You don't have permission to create teams.": 'אין לכם הרשאה ליצור צוותים.',
  "You don't have permission to create users.": 'אין לכם הרשאה ליצור משתמשים.',
  "You don't have permission to perform this action.":
    'אין לכם הרשאה לבצע פעולה זו.',
  "You don't have permission to remove team presets.":
    'אין לכם הרשאה להסיר ערכות צוות.',
  "You don't have permission to save team presets.":
    'אין לכם הרשאה לשמור ערכות צוות.',
  "You don't have permission to update OAuth2 server settings.":
    'אין לכם הרשאה לעדכן את הגדרות שרת OAuth2.',
  'You have not saved any presets yet. Use': 'עדיין לא שמרתם ערכות. השתמשו ב',
  'Your API is the OAuth client; mobile or SPA apps get a session without holding secrets.':
    'ה-API שלכם הוא לקוח ה-OAuth; אפליקציות מובייל או SPA מקבלות סשן מבלי להחזיק סודות.',
  'Your consent screen URL. Users are redirected here during authorization.':
    'כתובת מסך ההסכמה שלכם. משתמשים מופנים לכאן במהלך ההרשאה.',
  'Zoom in': 'הגדלה',
  'Zoom out': 'הקטנה',
  'all sessions of': 'כל הסשנים של',
  'always require bucket-level permissions, regardless of file security settings.':
    'תמיד דורשות הרשאות ברמת הבאקט, ללא קשר להגדרות אבטחת הקבצים.',
  'and more.': 'ועוד.',
  "application in the provider's developer console.":
    'בקונסולת המפתחים של הספק.',
  'below to store your current transform parameters.':
    'למטה כדי לשמור את פרמטרי הטרנספורמציה הנוכחיים שלכם.',
  'below.': 'למטה.',
  blocked: 'חסום',
  'either file permissions or bucket permissions': 'הרשאות קובץ או הרשאות באקט',
  buckets: 'באקטים',
  characters: 'תווים',
  'characters.': 'תווים.',
  'chunks uploaded': 'מקטעים הועלו',
  'color picker': 'בוחר צבע',
  'column width': 'רוחב עמודה',
  compliant: 'תואם',
  connected: 'מחובר',
  days: 'ימים',
  'developer console so OAuth sign-in can return to this project.':
    'בקונסולת המפתחים כדי שהתחברות OAuth תוכל לחזור לפרויקט זה.',
  disabled: 'מושבת',
  'e.g., premium, admin, moderator': 'למשל premium, admin, moderator',
  'email has been unverified': 'אימות האימייל בוטל',
  'email has been verified': 'האימייל אומת',
  enabled: 'מופעל',
  fictional: 'פיקטיביים',
  file: 'קובץ',
  'file selected': 'קובץ נבחר',
  files: 'קבצים',
  'files allowed': 'קבצים מותרים',
  'files selected': 'קבצים נבחרו',
  'for your plan': 'עבור התוכנית שלכם',
  'for your plan.': 'עבור התוכנית שלכם.',
  'from execute list': 'מרשימת ההרצה',
  gap: 'פער',
  gaps: 'פערים',
  'has been blocked': 'נחסם',
  'has been created': 'נוצר',
  'has been deleted': 'נמחק',
  'has been unblocked': 'חסימתו בוטלה',
  'has been updated': 'עודכן',
  hours: 'שעות',
  'in SDKs or the': 'ב-SDK או ב',
  'is not available on this server.': 'אינו זמין בשרת זה.',
  member: 'חבר',
  'member selected': 'חבר נבחר',
  members: 'חברים',
  'members deleted successfully': 'חברים נמחקו בהצלחה',
  'members selected': 'חברים נבחרו',
  'merges saved parameters into your current transform. You can use Undo afterward. Continue?':
    'ממזגת פרמטרים שמורים לתוך הטרנספורמציה הנוכחית שלכם. תוכלו להשתמש בביטול פעולה לאחר מכן. להמשיך?',
  minutes: 'דקות',
  months: 'חודשים',
  'numbers to simulate phone verification when testing demo accounts for submitting your application to the App Store or Google Play.':
    'מספרים כדי לדמות אימות טלפון בעת בדיקת חשבונות הדגמה לצורך הגשת האפליקציה שלכם ל-App Store או ל-Google Play.',
  of: 'מתוך',
  'of original': 'מהמקור',
  'only if they have bucket permissions': 'רק אם יש להם הרשאות באקט',
  'openid, profile, email, and phone are always included. Add up to':
    'openid, ‏profile, ‏email ו-phone נכללים תמיד. הוסיפו עד',
  or: 'או',
  passwords: 'סיסמאות',
  permissions: 'הרשאות',
  'phone has been unverified': 'אימות הטלפון בוטל',
  'phone has been verified': 'הטלפון אומת',
  policies: 'מדיניות',
  'privately.': 'באופן פרטי.',
  'scopes total, each up to': 'היקפי הרשאה בסך הכל, כל אחד עד',
  seconds: 'שניות',
  'session on': 'סשן בתאריך',
  sessions: 'סשנים',
  'sessions on': 'סשנים בתאריך',
  team: 'צוות',
  'team selected': 'צוות נבחר',
  teams: 'צוותים',
  'teams deleted successfully': 'צוותים נמחקו בהצלחה',
  'teams selected': 'צוותים נבחרו',
  templates: 'תבניות',
  'this member': 'חבר זה',
  'this preset': 'ערכה זו',
  'this project': 'פרויקט זה',
  'this team': 'צוות זה',
  'this user': 'משתמש זה',
  'File permissions grant extra access on top of bucket permissions, they are not required in addition to them.':
    'הרשאות קובץ מעניקות גישה נוספת מעבר להרשאות הבאקט, אין צורך בשתיהן יחד.',
  'to customize your email templates.':
    'כדי להתאים אישית את תבניות האימייל שלכם.',
  "to increase the limit. Set to 0 to use your plan's maximum limit":
    'כדי להגדיל את המגבלה. הגדירו 0 כדי להשתמש במגבלה המקסימלית של התוכנית שלכם',
  'to make it available to end users.': 'כדי להפוך אותו לזמין למשתמשי קצה.',
  tokens: 'טוקנים',
  unverified: 'לא מאומת',
  'updates your transform parameters. You can use Undo afterward. Continue?':
    'מעדכנת את פרמטרי הטרנספורמציה שלכם. תוכלו להשתמש בביטול פעולה לאחר מכן. להמשיך?',
  user: 'משתמש',
  'user selected': 'משתמש נבחר',
  users: 'משתמשים',
  'users deleted successfully': 'משתמשים נמחקו בהצלחה',
  'users selected': 'משתמשים נבחרו',
  verified: 'מאומת',
  'verified email': 'אימייל מאומת',
  'verified phone': 'טלפון מאומת',
  weeks: 'שבועות',
  years: 'שנים',
  'AI prompt': 'פרומפט AI',
  'Sign-in with': 'פרומפט להתחברות עם',
  prompt: '',
  'Copy SVG': 'העתקת SVG',
  'Download SVG': 'הורדת SVG',
  'Download PNG': 'הורדת PNG',
  'Client SDK': 'SDK לקוח',
  Web: 'Web',
  Flutter: 'Flutter',
  'React Native': 'React Native',
  Android: 'Android',
  Hide: 'הסתרה',
  'Copy a ready-made prompt for your coding agent to add this provider sign-in button to your app.':
    'העתיקו פרומפט מוכן לסוכן הקוד שלכם להוספת כפתור התחברות של ספק זה לאפליקציה.',
  'Failed to copy provider icon': 'העתקת אייקון הספק נכשלה',
  'Includes project ID, endpoint, provider ID, and the icon SVG when available.':
    'כולל מזהה פרויקט, נקודת קצה, מזהה ספק, ואת ה-SVG של האייקון כשהוא זמין.',
  'Provider icon': 'אייקון ספק',
  'Provider icon SVG': 'SVG של אייקון הספק',

  'Copy or download this provider icon to use on your OAuth sign-in button.':
    'העתיקו או הורידו את אייקון הספק לשימוש בכפתור ההתחברות ב-OAuth.',
  'Failed to download provider icon': 'הורדת אייקון הספק נכשלה',
  'Provider icon downloaded': 'אייקון הספק הורד',

  'View prompt': 'הצגת הפרומפט',

  // Breached (pwned) password policy and per-user breach check result
  'Breached passwords': 'סיסמאות שדלפו',
  'Check every password your users sign up, sign in, or reset with against the Have I Been Pwned breach database and record the result on the user. Only the first five characters of the password hash are ever shared.':
    'בדיקת כל סיסמה שהמשתמשים נרשמים, מתחברים או מאפסים איתה מול מאגר הדליפות Have I Been Pwned, ורישום התוצאה אצל המשתמש. רק חמשת התווים הראשונים של ה-hash של הסיסמה משותפים.',
  'Check passwords against known data breaches':
    'בדיקת סיסמאות מול דליפות מידע ידועות',
  'Reject breached passwords': 'דחיית סיסמאות שדלפו',
  'A password found in a known breach cannot be set when a user signs up or changes their password.':
    'סיסמה שנמצאה בדליפה ידועה לא תתקבל כשמשתמש נרשם או משנה את הסיסמה שלו.',
  'Block sign-in with a breached password': 'חסימת התחברות עם סיסמה שדלפה',
  'Users whose password appears in a known breach cannot sign in until they reset it.':
    'משתמשים שהסיסמה שלהם מופיעה בדליפה ידועה לא יוכלו להתחבר עד שיאפסו אותה.',
  'Updated breached password policy': 'מדיניות הסיסמאות שדלפו עודכנה',
  'Failed to update breached password policy':
    'עדכון מדיניות הסיסמאות שדלפו נכשל',
  'Password found in a known data breach': 'הסיסמה נמצאה בדליפת מידע ידועה',
  'Password not found in known data breaches':
    'הסיסמה לא נמצאה בדליפות מידע ידועות',
  'Password not checked against known data breaches':
    'הסיסמה לא נבדקה מול דליפות מידע ידועות',
  'breached password': 'סיסמה שדלפה',

  // Periodic password change (rotation) policy
  'Periodic password change': 'החלפת סיסמה תקופתית',
  'Require users to set a new password once the one they have reaches the maximum age. An email/password sign-in with a password past that age is refused until the user resets it through password recovery. Sign-ins with other methods are not affected.':
    'דרשו ממשתמשים להגדיר סיסמה חדשה כשהסיסמה הנוכחית שלהם מגיעה לגיל המקסימלי. התחברות עם אימייל/סיסמה שעברה את הגיל הזה נדחית עד שהמשתמש מאפס אותה דרך שחזור סיסמה. התחברות בשיטות אחרות אינה מושפעת.',
  'Require a periodic password change': 'דרישת החלפת סיסמה תקופתית',
  'Maximum password age': 'גיל סיסמה מקסימלי',
  'Between 1 day and 10 years': 'בין יום אחד ל-10 שנים',
  'Minimum is 1 day': 'המינימום הוא יום אחד',
  'Maximum is 10 years': 'המקסימום הוא 10 שנים',
  'Updated periodic password change policy':
    'מדיניות החלפת הסיסמה התקופתית עודכנה',
  'Failed to update periodic password change policy':
    'עדכון מדיניות החלפת הסיסמה התקופתית נכשל',

  // Passkey relying party policy and auth method
  Passkey: 'מפתח גישה',
  Passkeys: 'מפתחות גישה',
  'Relying party': 'צד מסתמך',
  'Passkeys are bound to the domain of your app. Users can only sign in with a passkey once a relying party ID and at least one origin are set, and the Passkey auth method is enabled.':
    'מפתחות גישה קשורים לדומיין של האפליקציה שלכם. משתמשים יכולים להתחבר עם מפתח גישה רק לאחר שהוגדרו מזהה צד מסתמך ולפחות מקור אחד, ושיטת האימות מפתח גישה מופעלת.',
  'Relying party ID': 'מזהה צד מסתמך',
  'The domain of the app where users sign in, not your Appwrite endpoint. Use localhost for local development.':
    'הדומיין של האפליקציה שבה המשתמשים מתחברים, ולא נקודת הקצה של Appwrite. השתמשו ב-localhost לפיתוח מקומי.',
  'Allowed origins': 'מקורות מורשים',
  'The exact origins your app is served from, on the relying party ID or one of its subdomains.':
    'המקורות המדויקים שמהם האפליקציה שלכם מוגשת, על מזהה הצד המסתמך או על אחד מתת-הדומיינים שלו.',
  'Origin URL': 'כתובת מקור',
  'This origin is already in the list.': 'המקור הזה כבר נמצא ברשימה.',
  'The relying party ID must be a domain, not an IP address.':
    'מזהה הצד המסתמך חייב להיות דומיין ולא כתובת IP.',
  'Add origin': 'הוספת מקור',
  'Remove origin': 'הסרת מקור',
  'Enter a domain without a scheme or path, like example.com.':
    'הזינו דומיין ללא סכמה או נתיב, כמו example.com.',
  'The relying party ID must be lowercase.':
    'מזהה הצד המסתמך חייב להיות באותיות קטנות.',
  'The relying party ID cannot include a port.':
    'מזהה הצד המסתמך אינו יכול לכלול פורט.',
  'Enter a domain like example.com, or localhost.':
    'הזינו דומיין כמו example.com, או localhost.',
  'Enter a full origin, like https://example.com.':
    'הזינו מקור מלא, כמו https://example.com.',
  'Origins must use https://, or http:// on localhost.':
    'מקורות חייבים להשתמש ב-https://, או ב-http:// ב-localhost.',
  'Origins cannot include credentials.': 'מקורות אינם יכולים לכלול פרטי גישה.',
  'Origins cannot include a path, query or fragment.':
    'מקורות אינם יכולים לכלול נתיב, שאילתה או מקטע.',
  'Origins must be on the relying party ID or one of its subdomains.':
    'מקורות חייבים להיות על מזהה הצד המסתמך או על אחד מתת-הדומיינים שלו.',
  'Updated passkey settings': 'הגדרות מפתחות הגישה עודכנו',
  'Passkey auth method': 'שיטת האימות מפתח גישה',
  'The Passkey auth method is enabled. Without a relying party ID and at least one origin, users cannot sign in with a passkey.':
    'שיטת האימות מפתח גישה מופעלת. ללא מזהה צד מסתמך ולפחות מקור אחד, משתמשים לא יוכלו להתחבר עם מפתח גישה.',
  'Failed to update passkey settings': 'עדכון הגדרות מפתחות הגישה נכשל',
  'Set a relying party ID and origins in passkey policies to enable.':
    'כדי להפעיל, הגדירו מזהה צד מסתמך ומקורות במדיניות מפתחות הגישה.',
  'QR code': 'קוד QR',
  'Passkey policies': 'מדיניות מפתחות גישה',
  'Membership policies': 'מדיניות חברות בצוותים',
  '1 to 30 minutes. Default: 10 minutes when empty.':
    'בין דקה ל-30 דקות. ברירת מחדל: 10 דקות כשהשדה ריק.',
  '6 to 12 characters, excluding the separator. Default: 8 when empty.':
    'בין 6 ל-12 תווים, לא כולל תו ההפרדה. ברירת מחדל: 8 כשהשדה ריק.',
  'Add a type and press Enter': 'הוסיפו סוג ולחצו Enter',
  'Add installation scope and press Enter': 'הוסיפו הרשאת התקנה ולחצו Enter',
  Alphabetic: 'אותיות בלבד',
  Alphanumeric: 'אותיות וספרות',
  Numeric: 'ספרות בלבד',
  'App installation settings have been updated.':
    'הגדרות התקנת האפליקציות עודכנו.',
  'App installations': 'התקנות אפליקציות',
  'Apps can be installed on teams in this project to act on their behalf. Choose which scopes an installed app may request and how long installation access tokens live.':
    'אפשר להתקין אפליקציות על צוותים בפרויקט הזה כדי שיפעלו בשמם. בחרו אילו הרשאות גישה אפליקציה מותקנת יכולה לבקש וכמה זמן טוקני הגישה של ההתקנה תקפים.',
  'Authorization details types': 'סוגי authorization details',
  'Default scopes': 'הרשאות גישה כברירת מחדל',
  'Device authorization endpoint': 'נקודת קצה להרשאת מכשיר',
  'Device code lifetime': 'משך תוקף קוד המכשיר',
  'Device code lifetime must be between 1 and 30 minutes.':
    'משך תוקף קוד המכשיר חייב להיות בין דקה ל-30 דקות.',
  'Device flow settings have been updated.': 'הגדרות ה-Device flow עודכנו.',
  'Digits only. Best for numeric keypads and TV remotes.':
    'ספרות בלבד. מתאים במיוחד למקלדות מספריות ולשלטי טלוויזיה.',
  'Dynamic client registration endpoint': 'נקודת קצה לרישום לקוחות דינמי',
  'End session endpoint': 'נקודת קצה לסיום סשן',
  'Endpoints from the discovery document. Most OAuth libraries only need the discovery URL.':
    'נקודות הקצה ממסמך ה-discovery. רוב ספריות ה-OAuth צריכות רק את כתובת ה-discovery.',
  'Granted when an authorization request omits the scope parameter. Leave empty to require clients to request scopes explicitly.':
    'מוענקות כשבקשת הרשאה לא כוללת את הפרמטר scope. השאירו ריק כדי לחייב לקוחות לבקש הרשאות גישה במפורש.',
  'Installation access token TTL': 'משך תוקף טוקן גישה להתקנה (TTL)',
  'Installation redirect URL': 'כתובת URL להפניה אחרי התקנה',
  'Installation scopes': 'הרשאות גישה להתקנה',
  'Installation settings': 'הגדרות התקנה',
  'Installation token lifetime must be between 1 minute and 1 year.':
    'משך תוקף טוקן ההתקנה חייב להיות בין דקה לשנה.',
  'Lets TVs, CLIs, and other input-constrained clients sign in with a short code. Each app must also have Device flow enabled.':
    'מאפשר לטלוויזיות, לכלי CLI וללקוחות אחרים עם קלט מוגבל להתחבר באמצעות קוד קצר. בנוסף, צריך להפעיל Device flow בכל אפליקציה.',
  'Letters and digits. Highest entropy per character.':
    'אותיות וספרות. האנטרופיה הגבוהה ביותר לכל תו.',
  'Letters only.': 'אותיות בלבד.',
  'Managed by Appwrite': 'מנוהל על ידי Appwrite',
  'No installation scopes are configured for this project. Configure them on the Server tab first.':
    'לא הוגדרו הרשאות גישה להתקנה לפרויקט הזה. הגדירו אותן קודם בכרטיסייה שרת.',
  'OAuth authorization server metadata URL':
    'כתובת המטא-דאטה של שרת ההרשאות OAuth',
  'OAuth2 app not found': 'אפליקציית OAuth2 לא נמצאה',
  'Official apps are maintained by Appwrite and cannot be changed here.':
    'אפליקציות רשמיות מתוחזקות על ידי Appwrite ולא ניתן לשנות אותן כאן.',
  'Optional. Users land here after creating or updating an installation.':
    'אופציונלי. משתמשים מגיעים לכאן אחרי יצירה או עדכון של התקנה.',
  'Page in your app where users enter the code shown on the device. Leave empty to keep the device authorization grant off.':
    'הדף באפליקציה שלכם שבו משתמשים מזינים את הקוד שמוצג במכשיר. השאירו ריק כדי להשאיר את ה-device authorization grant כבוי.',
  'Pushed authorization request endpoint':
    'נקודת קצה ל-pushed authorization request',
  'Requires device flow': 'דורש Device flow',
  'Scopes an app may request when it is installed on a team. Leave empty to disallow installations.':
    'הרשאות הגישה שאפליקציה יכולה לבקש כשהיא מותקנת על צוות. השאירו ריק כדי לא לאפשר התקנות.',
  'Set a verification URL on the Server tab to enable the device authorization grant.':
    'הגדירו כתובת אימות בכרטיסייה שרת כדי להפעיל את ה-device authorization grant.',
  'Some granted scopes are no longer allowed by the project and will be removed on update:':
    'חלק מהרשאות הגישה שהוענקו כבר לא מותרות בפרויקט ויוסרו בעדכון:',
  'Teams in this project can install the app to let it act on their behalf with the scopes below.':
    'צוותים בפרויקט הזה יכולים להתקין את האפליקציה כדי שתפעל בשמם עם הרשאות הגישה שלמטה.',
  'Token lifetimes must be between 1 minute and 1 year.':
    'משך חיי הטוקנים חייב להיות בין דקה לשנה.',
  'Types accepted in RFC 9396 authorization_details requests. Leave empty to reject rich authorization requests.':
    'הסוגים שמתקבלים בבקשות authorization_details לפי RFC 9396. השאירו ריק כדי לדחות בקשות rich authorization.',
  'Up to 100 authorization details types are allowed, each 128 characters or fewer.':
    'מותרים עד 100 סוגי authorization details, כל אחד עד 128 תווים.',
  'Up to 100 installation scopes are allowed, each 128 characters or fewer.':
    'מותרות עד 100 הרשאות גישה להתקנה, כל אחת עד 128 תווים.',
  'Up to 100 scopes are allowed, each 128 characters or fewer.':
    'מותרות עד 100 הרשאות גישה, כל אחת עד 128 תווים.',
  'User code format': 'פורמט קוד המשתמש',
  'User code length': 'אורך קוד המשתמש',
  'User code length must be between 6 and 12 characters.':
    'אורך קוד המשתמש חייב להיות בין 6 ל-12 תווים.',
  'Verification URL': 'כתובת URL לאימות',
  'openid, profile, email, and phone are always included. Add up to 100 scopes in total, each up to 128 characters.':
    'openid, profile, email ו-phone תמיד כלולים. הוסיפו עד 100 הרשאות גישה בסך הכול, כל אחת עד 128 תווים.',
  'Could not load installation scopes. Existing scopes are kept.':
    'לא ניתן היה לטעון את הרשאות הגישה להתקנה. ההרשאות הקיימות נשמרות.',
  'Create your first user': 'יצירת המשתמש הראשון שלכם',
  'Sign users up from your app with the Appwrite SDKs, or create one here to test your auth flows.':
    'רשמו משתמשים מהאפליקציה שלכם עם ה-SDK של Appwrite, או צרו משתמש כאן כדי לבדוק את תהליכי האימות.',
  'Choose sign-in methods': 'בחירת שיטות התחברות',
  'Turn on email and password, magic URL, phone, or anonymous sign-in.':
    'הפעילו התחברות עם אימייל וסיסמה, Magic URL, טלפון או התחברות אנונימית.',
  'Connect OAuth providers': 'חיבור ספקי OAuth',
  'Let people sign in with Google, GitHub, Apple, and more.':
    'אפשרו התחברות עם Google, GitHub, Apple ועוד.',
  'Set security policies': 'הגדרת מדיניות אבטחה',
  'Control session length, password rules, and limits for your users.':
    'קבעו את משך הסשן, כללי הסיסמה ומגבלות למשתמשים.',
  'Create your first team': 'יצירת הצוות הראשון שלכם',
  'Teams let groups of users share access to your data. Use them for multi-tenancy, workspaces, organizations, or any shared space in your app.':
    'צוותים מאפשרים לקבוצות של משתמשים לשתף גישה לנתונים שלכם. השתמשו בהם לריבוי לקוחות (Multi-tenancy), לסביבות עבודה, לארגונים או לכל מרחב משותף באפליקציה.',
  'Group users who share access, like a workspace or an organization in your app.':
    'קבצו משתמשים שחולקים גישה, כמו סביבת עבודה או ארגון באפליקציה שלכם.',
  'Invite members': 'הזמנת חברים',
  'Add users by email and give them roles such as owner or editor.':
    'הוסיפו משתמשים לפי אימייל והקצו להם תפקידים כמו בעלים או עורך.',
  'Grant access': 'מתן גישה',
  'Use team roles in permissions on rows, files, and functions.':
    'השתמשו בתפקידי הצוות בהרשאות על שורות, קבצים ופונקציות.',
  'Store images, videos, documents, and any other files. Control who can access them and serve them anywhere.':
    'אחסנו תמונות, סרטונים, מסמכים וכל קובץ אחר. שלטו במי שיכול לגשת אליהם והגישו אותם מכל מקום.',
  'Each bucket has its own permissions, size limit, and allowed file types.':
    'לכל באקט יש הרשאות, מגבלת גודל וסוגי קבצים מותרים משלו.',
  'Upload from the console or from your app with the SDKs. Large files upload in chunks.':
    'העלו מהקונסול או מהאפליקציה שלכם עם ה-SDK. קבצים גדולים מועלים בחלקים.',
  'Transform images': 'המרת תמונות',
  'Resize, crop, and convert images on the fly with preview URLs.':
    'שנו גודל, חתכו והמירו תמונות בזמן אמת עם כתובות תצוגה מקדימה.',
  'Register the client': 'רישום הלקוח',
  'Name the app, add its redirect URIs, and create a secret for server-side clients.':
    'תנו שם לאפליקציה, הוסיפו את כתובות ההפניה שלה וצרו סוד עבור לקוחות בצד השרת.',
  'Send users to authorize': 'הפניית משתמשים לאישור',
  'Users sign in with this project and approve the scopes the client asks for on a branded consent screen.':
    'המשתמשים מתחברים עם הפרויקט הזה ומאשרים את ההרשאות שהלקוח מבקש במסך הסכמה ממותג.',
  'Exchange the code': 'החלפת הקוד',
  'The client trades the authorization code for tokens and reads the signed-in user from the userinfo endpoint.':
    'הלקוח מחליף את קוד ההרשאה בטוקנים וקורא את פרטי המשתמש המחובר מה-Endpoint של userinfo.',
  'Let other apps sign in with your project':
    'התחברות לאפליקציות אחרות דרך הפרויקט שלכם',
  'Register OAuth2 clients so other products can let users connect with this project. To let your users connect their Appwrite account with your application, create an app under your organization instead.':
    'רשמו לקוחות OAuth2 כדי שמוצרים אחרים יוכלו לאפשר למשתמשים להתחבר עם הפרויקט הזה. כדי לאפשר למשתמשים שלכם לחבר את חשבון ה-Appwrite שלהם לאפליקציה שלכם, צרו אפליקציה תחת הארגון במקום זאת.',
  Guests: 'אורחים',
  'Deny guests': 'חסימת אורחים',
  'Require a session to subscribe to realtime channels. Guest connections that list channels are refused, and other guests must sign in before subscribing. Channels readable by any role stop updating for signed-out users. Applies to new subscriptions.':
    'דרישת סשן כדי להירשם לערוצי Realtime. חיבורי אורחים שמציינים ערוצים נדחים, ואורחים אחרים צריכים להיכנס לפני ההרשמה. ערוצים שכל תפקיד יכול לקרוא מפסיקים להתעדכן עבור משתמשים שלא נכנסו. חל על הרשמות חדשות.',
  'Updated deny realtime guests policy':
    'מדיניות חסימת אורחים ב-Realtime עודכנה',
  'Failed to update deny realtime guests policy':
    'עדכון מדיניות חסימת אורחים ב-Realtime נכשל',

  // Project-wide security actions (force sign out, force password reset)
  'Security actions': 'פעולות אבטחה',
  'Apply an action to every user in the project at once, for example when responding to a security incident.':
    'החילו פעולה על כל המשתמשים בפרויקט בבת אחת, למשל בתגובה לאירוע אבטחה.',
  'Force password reset': 'איפוס סיסמה בכפייה',
  'Require every user to set a new password before they can sign in with email and password again. Existing sessions stay active, and users without a password are not affected.':
    'דרשו מכל המשתמשים להגדיר סיסמה חדשה לפני שיוכלו להתחבר שוב עם אימייל וסיסמה. סשנים קיימים נשארים פעילים, ומשתמשים ללא סיסמה אינם מושפעים.',
  'Reset all passwords': 'איפוס כל הסיסמאות',
  'Every user will have to set a new password through password recovery before they can sign in with email and password again. Existing sessions stay active, so sign out all users as well if sessions may be compromised. This action cannot be undone.':
    'כל משתמש יצטרך להגדיר סיסמה חדשה דרך שחזור סיסמה לפני שיוכל להתחבר שוב עם אימייל וסיסמה. סשנים קיימים נשארים פעילים, לכן נתקו גם את כל המשתמשים אם ייתכן שהסשנים נפרצו. פעולה זו אינה ניתנת לביטול.',
  'All users must now reset their password.':
    'כל המשתמשים נדרשים כעת לאפס את הסיסמה שלהם.',
  'Failed to reset passwords': 'איפוס הסיסמאות נכשל',
  // Auth overview
  'The Free plan includes {count} monthly active users.':
    'תוכנית Free כוללת {count} משתמשים פעילים חודשיים.',
  'Upgrade for more': 'שדרגו כדי לקבל יותר',
  '1 social provider': 'ספק OAuth אחד',
  '{count} social providers': '{count} ספקי OAuth',
  'Recent users': 'משתמשים אחרונים',
  'Users will appear here when they sign up': 'משתמשים יופיעו כאן לאחר שיירשמו',
  'Last sign-up': 'הרשמה אחרונה',
  '{enabled} of {total}': '{enabled} מתוך {total}',
  '{enabled} of {total} enabled': '{enabled} מתוך {total} מופעלות',
  'No social providers enabled': 'לא הופעלו ספקי OAuth',
  'Configure methods': 'הגדרת שיטות אימות',
  'Configure providers': 'הגדרת ספקי OAuth',
  'Configure policies': 'הגדרת כללי מדיניות',
  'Sessions, passwords and limits': 'סשנים, סיסמאות ומגבלות',
  'No active users yet': 'עדיין אין משתמשים פעילים',
  "Couldn't load active users": 'לא ניתן היה לטעון משתמשים פעילים',
  'No sign-ups yet': 'עדיין אין הרשמות',
  "Couldn't load sign-ups": 'לא ניתן היה לטעון הרשמות',
  'sign-ups': 'הרשמות',
  second: 'שנייה',
  // Single sign-on for a team of a project
  "Prove the domains this team owns. The team's identity providers sign in only users with an email on a verified domain.":
    'הוכיחו אילו דומיינים שייכים לצוות הזה. ספקי הזהויות של הצוות מאפשרים התחברות רק למשתמשים עם אימייל בדומיין מאומת.',
  "Add the domain of your users' emails, then connect an identity provider so they sign in to your app with single sign-on.":
    'הוסיפו את הדומיין של כתובות האימייל של המשתמשים שלכם, ואז חברו ספק זהויות כדי שיתחברו לאפליקציה שלכם בהתחברות יחידה (SSO).',
  "Users with an email on it can no longer sign in through the team's identity providers. Users who already joined stay members.":
    'משתמשים עם אימייל בדומיין הזה לא יוכלו עוד להתחבר דרך ספקי הזהויות של הצוות. משתמשים שכבר הצטרפו יישארו חברים בצוות.',
  "Require SSO is on and this is the team's only verified domain: deleting it pauses Require SSO, and members keep the team's roles however they sign in.":
    'חיוב SSO פעיל וזה הדומיין המאומת היחיד של הצוות: מחיקתו תשהה את חיוב ה-SSO, וחברים ישמרו על תפקידי הצוות בכל דרך שבה יתחברו.',
  "Prove this team owns this domain with a DNS record. The team's identity providers then sign in users with an email on it.":
    'הוכיחו באמצעות רשומת DNS שהדומיין הזה שייך לצוות. לאחר מכן ספקי הזהויות של הצוות יאפשרו התחברות למשתמשים עם אימייל בדומיין.',
  "Users on the team's verified domains sign in to your app through an identity provider, like Okta, Microsoft Entra ID, Google Workspace or Keycloak, and join the team with its roles.":
    'משתמשים בדומיינים המאומתים של הצוות מתחברים לאפליקציה שלכם דרך ספק זהויות, למשל Okta,‏ Microsoft Entra ID,‏ Google Workspace או Keycloak, ומצטרפים לצוות עם התפקידים שלו.',
  "Connect an identity provider so users on the team's domains sign in to your app with single sign-on.":
    'חברו ספק זהויות כדי שמשתמשים בדומיינים של הצוות יתחברו לאפליקציה שלכם בהתחברות יחידה (SSO).',
  'Users can no longer sign in through it. Users who already joined stay members.':
    'משתמשים לא יוכלו עוד להתחבר דרכו. משתמשים שכבר הצטרפו יישארו חברים בצוות.',
  "Require SSO is on and this is the team's only enabled identity provider: deleting it pauses Require SSO, and members keep the team's roles however they sign in.":
    'חיוב SSO פעיל וזה ספק הזהויות הפעיל היחיד של הצוות: מחיקתו תשהה את חיוב ה-SSO, וחברים ישמרו על תפקידי הצוות בכל דרך שבה יתחברו.',
  'Your app can show this name when users choose how to sign in.':
    'האפליקציה שלכם יכולה להציג את השם הזה כשמשתמשים בוחרים איך להתחבר.',
  'Add at least one role.': 'הוסיפו לפחות תפקיד אחד.',
  'Roles users get in this team when they sign in through this identity provider.':
    'התפקידים שמשתמשים מקבלים בצוות הזה כשהם מתחברים דרך ספק הזהויות הזה.',
  'A role can be at most 36 characters.': 'תפקיד יכול להכיל עד 36 תווים.',
  'Use letters, numbers, periods, hyphens and underscores, starting with a letter or number.':
    'השתמשו באותיות, ספרות, נקודות, מקפים וקווים תחתונים, והתחילו באות או בספרה.',
  "Members with an email on the team's verified domains keep their account, but get the team's roles only after signing in through one of its identity providers. Team owners keep their roles however they sign in, so a broken identity provider never locks the team out. Members on other domains are not affected.":
    'חברים עם אימייל בדומיינים המאומתים של הצוות שומרים על החשבון שלהם, אבל מקבלים את תפקידי הצוות רק אחרי התחברות דרך אחד מספקי הזהויות שלו. בעלי הצוות שומרים על התפקידים שלהם בכל דרך שבה יתחברו, כך שספק זהויות תקול לעולם לא ינעל את הצוות בחוץ. חברים בדומיינים אחרים לא מושפעים.',
  "Enabled - members on the team's verified domains get its roles only through single sign-on.":
    'מופעל - חברים בדומיינים המאומתים של הצוות מקבלים את התפקידים שלו רק דרך התחברות יחידה (SSO).',
  "Disabled - members get the team's roles however they sign in.":
    'מושבת - חברים מקבלים את תפקידי הצוות בכל דרך שבה יתחברו.',
  "Members on the team's verified domains who signed in another way keep their account but lose the team's roles until they sign in through one of its identity providers. Their other teams are not affected. Team owners keep their roles, so a broken identity provider never locks the team out.":
    'חברים בדומיינים המאומתים של הצוות שהתחברו בדרך אחרת ישמרו על החשבון שלהם, אבל יאבדו את תפקידי הצוות עד שיתחברו דרך אחד מספקי הזהויות שלו. הצוותים האחרים שלהם לא מושפעים. בעלי הצוות שומרים על התפקידים שלהם, כך שספק זהויות תקול לעולם לא ינעל את הצוות בחוץ.',
  'Add sign-in to your app': 'הוספת התחברות לאפליקציה שלכם',
  'Declare the API key':
    'הצהרה על מפתח ה-API',
  'SvelteKit reads it from the environment when the app starts. Put it in .env locally.':
    'SvelteKit קורא אותו מהסביבה כשהאפליקציה עולה. בפיתוח מקומי שימו אותו ב-.env.',
  'Turn on desugaring':
    'הפעלת desugaring',
  'Android only: the Appwrite SDK needs core library desugaring, or the build fails.':
    'Android בלבד: ה-SDK של Appwrite צריך core library desugaring, אחרת הבנייה נכשלת.',
  'Build settings':
    'הגדרות בנייה',
  'People type their work email, sign in at their identity provider and come back signed in, as members of this team. Hand the setup to your AI tool, or follow the steps.':
    'אנשים מקלידים את כתובת האימייל של העבודה, מתחברים אצל ספק הזהויות שלהם וחוזרים מחוברים, כחברים בצוות הזה. העבירו את ההגדרה לכלי ה-AI שלכם, או עקבו אחרי השלבים.',
  'Find the identity providers for an email':
    'מציאת ספקי הזהויות לכתובת אימייל',
  'People type their work email. None found: offer your other sign-in methods. Several: let them choose by name.':
    'אנשים מקלידים את כתובת האימייל של העבודה. לא נמצא ספק: הציעו את שיטות ההתחברות האחרות שלכם. כמה ספקים: תנו להם לבחור לפי שם.',
  'Send the browser to the chosen one':
    'שליחת הדפדפן לספק שנבחר',
  'With a fresh random state, so your app only accepts sign-ins it started.':
    'עם state אקראי חדש, כדי שהאפליקציה שלכם תקבל רק התחברויות שהיא עצמה התחילה.',
  'Create the session when it comes back':
    'יצירת הסשן כשהדפדפן חוזר',
  'The success URL gets userId, secret and state. Check the state, then trade the rest for the session.':
    'כתובת ההצלחה מקבלת userId,‏ secret ו-state. בדקו את ה-state, ואז המירו את השאר לסשן.',
  'Handle the callback scheme':
    'טיפול בסכמת ה-callback',
  'Android only: let flutter_web_auth_2 receive the callback. iOS needs nothing.':
    'Android בלבד: אפשרו ל-flutter_web_auth_2 לקבל את ה-callback. ב-iOS לא צריך כלום.',
  'Register the scheme so the system hands the callback back to the app.':
    'רשמו את הסכמה כדי שהמערכת תחזיר את ה-callback לאפליקציה.',
  'The Custom Tab hands the callback to this activity.':
    'ה-Custom Tab מעביר את ה-callback לאקטיביטי הזה.',
  'Find providers':
    'מציאת ספקים',
  'Create session':
    'יצירת סשן',
  'Callback scheme':
    'סכמת callback',
  "Add your site as a Web platform of this project first: Appwrite only sends people back to its platforms' hostnames, and localhost.":
    'קודם הוסיפו את האתר שלכם כפלטפורמת ווב של הפרויקט הזה: Appwrite מחזיר אנשים רק לשמות המארח של הפלטפורמות שלו, ול-localhost.',
  'The server trades the token for the session with an API key that has the sessions.write scope, then keeps the session in its own cookie.':
    'השרת ממיר את הטוקן לסשן בעזרת מפתח API עם ההרשאה sessions.write, ושומר את הסשן בעוגייה משלו.',
  'The sign-in opens in a system browser sheet and comes back to the appwrite-callback scheme, which every app of this project may use.':
    'ההתחברות נפתחת בחלון דפדפן של המערכת וחוזרת לסכמה appwrite-callback, שכל אפליקציה של הפרויקט הזה יכולה להשתמש בה.',
  'ASWebAuthenticationSession catches the appwrite-callback scheme itself, so there is nothing to register in Info.plist.':
    'ASWebAuthenticationSession תופס את הסכמה appwrite-callback בעצמו, כך שאין מה לרשום ב-Info.plist.',
  'The sign-in opens in a Custom Tab and comes back to an activity that handles the appwrite-callback scheme.':
    'ההתחברות נפתחת ב-Custom Tab וחוזרת לאקטיביטי שמטפל בסכמה appwrite-callback.',
  'Any language works: two requests and one browser redirect. With an API key, the session response includes its secret for your own cookie.':
    'כל שפה מתאימה: שתי בקשות והפניה אחת של הדפדפן. עם מפתח API, תשובת הסשן כוללת את ה-secret שלו בשביל העוגייה שלכם.',
  'Installation':
    'התקנה',
  'Add to your app':
    'הוספה לאפליקציה',
  'Select step':
    'בחירת שלב',
  'Users can sign in through this identity provider.':
    'משתמשים יכולים להתחבר דרך ספק הזהויות הזה.',
  '{name} policies':
    'מדיניות: {name}',
  'Subject ID':
    'מזהה הנושא (sub)',

  // Force one user to reset their password
  'Require this user to set a new password before they can sign in with email and password again. Users without a password are not affected.':
    'דרשו מהמשתמש להגדיר סיסמה חדשה לפני שיוכל להתחבר שוב עם אימייל וסיסמה. משתמשים ללא סיסמה אינם מושפעים.',
  'The current password will stop working for sign-in until the user sets a new one through password recovery. No email is sent. This action cannot be undone.':
    'הסיסמה הנוכחית תפסיק לעבוד להתחברות עד שהמשתמש יגדיר סיסמה חדשה דרך שחזור סיסמה. לא נשלח אימייל. פעולה זו אינה ניתנת לביטול.',
  'Sign out of all sessions': 'ניתוק מכל הסשנים',
  'Recommended if the account may be compromised. Otherwise, existing sessions stay active.':
    'מומלץ אם ייתכן שהחשבון נפרץ. אחרת, סשנים קיימים נשארים פעילים.',
  'The user was signed out and must now reset their password.':
    'המשתמש נותק ונדרש כעת לאפס את הסיסמה שלו.',
  'The user must now reset their password.':
    'המשתמש נדרש כעת לאפס את הסיסמה שלו.',
  'The user must now reset their password, but could not be signed out. Try again.':
    'המשתמש נדרש כעת לאפס את הסיסמה שלו, אך לא ניתן היה לנתק אותו. נסו שוב.',
  'Failed to force a password reset': 'אילוץ איפוס הסיסמה נכשל',

  // Notices beside roles with wide permissions
  'Anyone can update and delete':
    'כל אחד יכול לעדכן ולמחוק',
  'Anyone can update':
    'כל אחד יכול לעדכן',
  'Anyone can delete':
    'כל אחד יכול למחוק',
  'Anyone can create':
    'כל אחד יכול ליצור',
  'Anyone can read':
    'כל אחד יכול לקרוא',
  'Anyone can execute':
    'כל אחד יכול להריץ',
  'Users can update and delete':
    'משתמשים יכולים לעדכן ולמחוק',
  'Users can update':
    'משתמשים יכולים לעדכן',
  'Users can delete':
    'משתמשים יכולים למחוק',
  'No account is needed. This works for open, shared data, such as a public demo. To limit it, give access to specific users or teams instead.':
    'לא נדרש חשבון. מתאים לנתונים פתוחים ומשותפים, כמו הדגמה ציבורית. כדי להגביל את הגישה, העניקו אותה רק למשתמשים או לצוותים מסוימים.',
  'No account is needed. This works for public forms and uploads. Expect some spam, and keep an eye on your usage.':
    'לא נדרש חשבון. מתאים לטפסים ציבוריים ולהעלאת קבצים. קחו בחשבון שיגיע גם ספאם, ועקבו אחרי השימוש שלכם.',
  'No account is needed. This works for public content, such as posts and images. Avoid it for personal or private data.':
    'לא נדרש חשבון. מתאים לתוכן ציבורי, כמו פוסטים ותמונות. לא מתאים לנתונים אישיים או פרטיים.',
  "No account is needed. Requests to the function's domain rely on this. To limit who can run it, check each request inside the function.":
    'לא נדרש חשבון. בקשות לדומיין של הפונקציה דורשות את ההרשאה הזו. כדי להגביל מי יכול להריץ אותה, בדקו כל בקשה בתוך הפונקציה.',
  'This includes people who sign up later, and covers data that other users created. To limit it, give access to specific users or teams instead.':
    'כולל גם אנשים שיירשמו בהמשך, וחל גם על נתונים שמשתמשים אחרים יצרו. כדי להגביל את הגישה, העניקו אותה רק למשתמשים או לצוותים מסוימים.',
}
