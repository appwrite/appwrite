/**
 * Hebrew translations for the MongoDB database pages (collections, documents,
 * indexes, aggregations, schema, validation, shell, monitor, performance,
 * backups and settings).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heMongoDictionary: Record<string, string> = {
  // Write concern
  'Acknowledged by': 'מאושר על ידי',
  'Write concern': 'Write concern',
  'Fastest writes. Secondaries may lag briefly.':
    'כתיבות מהירות ביותר. ה-secondaries עשויים לפגר לרגע.',
  'One secondary': 'Secondary אחד',
  'Each write reaches a secondary before it is acknowledged.':
    'כל כתיבה מגיעה ל-secondary לפני שהיא מאושרת.',
  Majority: 'רוב החברים',
  'A majority of members hold each write, so it survives a failover.':
    'כל כתיבה נשמרת אצל רוב החברים, ולכן היא לא אובדת גם כשה-primary מתחלף.',

  // Primary member
  Secondary: 'Secondary',
  'Select a secondary to promote.': 'בחרו secondary לקידום.',
  'Only active secondaries can be promoted to primary.':
    'רק secondaries פעילים ניתנים לקידום ל-primary.',
  'Primary member': 'חבר primary',
  'Choose which member of the replica set accepts writes. Promoting a secondary steps the current primary down and elects the selected member.':
    'בחרו איזה חבר ב-replica set מקבל כתיבות. קידום של secondary מוריד את ה-primary הנוכחי מתפקידו ובוחר בחבר שסימנתם.',
  'Loading replica set members...': 'טוען חברי replica set...',
  'No replica set members are available yet.':
    'אין עדיין חברי replica set זמינים.',
  'This member has not joined the replica set yet.':
    'החבר הזה עדיין לא הצטרף ל-replica set.',
  'Connections go through the database endpoint, which follows the current primary. During an election, open connections are closed and drivers reconnect on the same connection string.':
    'החיבורים עוברים דרך נקודת הקצה של מסד הנתונים, שמפנה תמיד ל-primary הנוכחי. בזמן בחירת primary, חיבורים פתוחים נסגרים והדרייברים מתחברים מחדש עם אותה מחרוזת חיבור.',
  'Promote {member} to primary? The current primary steps down and becomes a secondary. Writes wait until the election completes.':
    'לקדם את {member} ל-primary? ה-primary הנוכחי יורד מתפקידו והופך ל-secondary. הכתיבות ממתינות עד שבחירת ה-primary מסתיימת.',
  'Promote the selected secondary to primary? The current primary steps down and becomes a secondary.':
    'לקדם את ה-secondary שנבחר ל-primary? ה-primary הנוכחי יורד מתפקידו והופך ל-secondary.',

  // General settings
  '1 member (primary only)': 'חבר אחד (primary בלבד)',
  '1 primary, 1 secondary': 'primary אחד, secondary אחד',
  '1 primary, {count} secondaries': 'primary אחד, {count} secondaries',
  'Enter a database name.': 'הזינו שם למסד הנתונים.',
  'Replica set': 'Replica set',
  'Change the compute tier for every member of the replica set. Changes apply with zero downtime, and the connection string stays the same.':
    'שנו את רמת המחשוב של כל החברים ב-replica set. השינויים חלים ללא השבתה, ומחרוזת החיבור נשארת זהה.',
  'Loading compute tiers...': 'טוען רמות מחשוב...',
  'Compute tiers are not available right now.': 'רמות המחשוב אינן זמינות כרגע.',

  // Replica set, write concern, connection and backup settings
  'Replica set updated': 'ה-replica set עודכן',
  'Failed to update the replica set': 'עדכון ה-replica set נכשל',
  'Add secondaries to the replica set. Each secondary copies writes from the primary and can be elected primary if it fails. Your connection string stays the same.':
    'הוסיפו secondaries ל-replica set. כל secondary מעתיק את הכתיבות מה-primary, ואם ה-primary נופל, הוא יכול להיבחר במקומו. מחרוזת החיבור שלכם נשארת זהה.',
  Secondaries: 'Secondaries',
  'Remove a secondary': 'הסרת secondary',
  'Add a secondary': 'הוספת secondary',
  'Removing every secondary also resets the write concern to Primary (w: 1), since no other member is left to acknowledge writes.':
    'הסרת כל ה-secondaries מאפסת גם את ה-write concern ל-Primary (w: 1), כי לא נשאר חבר אחר שיאשר כתיבות.',
  'Replica set topology': 'טופולוגיית replica set',
  'Write concern updated': 'ה-write concern עודכן',
  'Failed to update write concern': 'עדכון ה-write concern נכשל',
  'Choose how many members must hold a write before the primary acknowledges it. This sets the default write concern for the replica set. Operations that pass their own write concern keep it.':
    'בחרו כמה חברים צריכים לשמור כתיבה לפני שה-primary מאשר אותה. ההגדרה הזו קובעת את ה-write concern שמוגדר כברירת מחדל ל-replica set. פעולות שמעבירות write concern משלהן ממשיכות להשתמש בו.',
  'This replica set has no secondaries, so the primary acknowledges every write on its own. Add a secondary in Replica set to use a stronger write concern.':
    'ל-replica set הזה אין secondaries, ולכן ה-primary מאשר כל כתיבה בעצמו. הוסיפו secondary בכרטיס Replica set כדי להשתמש ב-write concern חזק יותר.',
  'Writes are currently acknowledged as {mode}, which is weaker than the selected write concern.':
    'כרגע הכתיבות מאושרות על ידי {mode}, וזה חלש יותר מה-write concern שנבחר.',
  'Idle connections are closed after this many seconds. Set maxIdleTimeMS in your driver below this value so the connection pool retires connections first.':
    'חיבורים במצב סרק נסגרים אחרי מספר השניות הזה. הגדירו בדרייבר maxIdleTimeMS נמוך מהערך הזה, כדי שמאגר החיבורים יסגור חיבורים לפני השרת.',
  'This address is already in the allowlist.':
    'הכתובת הזו כבר ברשימת ה-IP המותרים.',
  'Enter an IP address or CIDR range.': 'הזינו כתובת IP או טווח CIDR.',
  'Restore this database to any moment within the retention window. Recovery restores the closest earlier backup, then replays the oplog up to the moment you pick.':
    'שחזרו את מסד הנתונים לכל רגע בתוך חלון השמירה. השחזור מתחיל מהגיבוי הקודם הקרוב ביותר, ואז מריץ מחדש את ה-oplog עד הרגע שבחרתם.',
  'About storage used': 'מידע על האחסון בשימוש',
  available: 'זמינים',
  'Primary only. Suitable for development and workloads that can tolerate brief downtime.':
    'Primary בלבד. מתאים לפיתוח ולעומסי עבודה שיכולים לסבול השבתה קצרה.',
  '1 secondary': 'secondary אחד',
  'A second member keeps a live copy of your data and can be promoted to primary.':
    'חבר שני שומר עותק עדכני של הנתונים שלכם, וניתן לקדם אותו ל-primary.',
  '2 secondaries': '2 secondaries',
  'A three-member replica set keeps a voting majority and elects a new primary when one member fails.':
    'Replica set של שלושה חברים שומר על רוב בהצבעה ובוחר primary חדש כשאחד החברים נופל.',
  '3 secondaries': '3 secondaries',
  'A four-member replica set for extra copies of your data. Electing a primary needs three members.':
    'Replica set של ארבעה חברים לעותקים נוספים של הנתונים שלכם. בחירת primary דורשת שלושה חברים.',
  '4 secondaries': '4 secondaries',
  'A five-member replica set keeps a voting majority when two members fail.':
    'Replica set של חמישה חברים שומר על רוב בהצבעה גם כששני חברים נופלים.',
  '5 secondaries': '5 secondaries',
  'A six-member replica set, the largest self-serve configuration. Electing a primary needs four members.':
    'Replica set של שישה חברים, התצורה הגדולה ביותר בשירות עצמי. בחירת primary דורשת ארבעה חברים.',

  // Danger zone
  "You don't have permission to delete this database.":
    'אין לכם הרשאה למחוק את מסד הנתונים הזה.',
  'Type the database name to confirm.': 'הקלידו את שם מסד הנתונים לאישור.',

  // Collection types
  'Time series': 'סדרת זמן',
  Capped: 'מוגבל בגודל',
  Clustered: 'מקובץ',

  // Connections
  Operation: 'פעולה',
  'Client connections in use, against the limit of this compute tier. Connections the Console opens are not counted.':
    'חיבורי לקוח בשימוש, מול המגבלה של רמת המחשוב הזו. חיבורים שהקונסולה פותחת אינם נספרים.',
  'Search connections...': 'חיפוש חיבורים...',
  'This connection is idle, so there is no operation to kill. MongoDB has no command to close a client connection: the app or its driver closes it.':
    'החיבור הזה במצב סרק, כך שאין פעולה לעצור. ב-MongoDB אין פקודה לסגירת חיבור לקוח: האפליקציה או הדרייבר שלה סוגרים אותו.',
  'Operation killed': 'הפעולה נעצרה',
  'The operation finished before it could be killed.':
    'הפעולה הסתיימה לפני שניתן היה לעצור אותה.',
  'Failed to kill operation': 'עצירת הפעולה נכשלה',
  'Show Console connections': 'הצגת חיבורי הקונסולה',
  'Connections the Console opens to run your commands and to read this list.':
    'חיבורים שהקונסולה פותחת כדי להריץ את הפקודות שלכם ולקרוא את הרשימה הזו.',
  'Loading connections...': 'טוען חיבורים...',
  'Open connection details for {connection}':
    'פתיחת פרטי החיבור של {connection}',
  'No app name': 'ללא שם אפליקציה',
  '{count} connection': 'חיבור {count}',
  '{count} connections': '{count} חיבורים',
  '{count} of {total} connections': '{count} מתוך {total} חיבורים',
  'No connections': 'אין חיבורים',
  'Only the Console is connected to this database. Turn on Show Console connections to see its connections.':
    'רק הקונסולה מחוברת למסד הנתונים הזה. הפעילו את "הצגת חיבורי הקונסולה" כדי לראות את החיבורים שלה.',
  'Client connections appear here when apps connect to this database.':
    'חיבורי לקוח יופיעו כאן כשאפליקציות יתחברו למסד הנתונים הזה.',
  'Kill operation?': 'לעצור את הפעולה?',
  'Kill operation {operation}?': 'לעצור את הפעולה {operation}?',
  'Kill operation': 'עצירת פעולה',
  'This operation runs on connection {connection}.':
    'הפעולה רצה בחיבור {connection}.',
  'MongoDB stops it at its next interrupt point and returns an error to the client. The connection stays open.':
    'MongoDB עוצר אותה בנקודת הפסיקה הבאה ומחזיר שגיאה ללקוח. החיבור נשאר פתוח.',

  // Indexes
  'Unhide index': 'ביטול הסתרת אינדקס',
  'Hide index': 'הסתרת אינדקס',
  'Update time to live': 'עדכון TTL',
  'Copy definition': 'העתקת ההגדרה',
  "You don't have permission to change indexes.":
    'אין לכם הרשאה לשנות אינדקסים.',
  'Index is visible again': 'האינדקס גלוי שוב',
  'Index hidden': 'האינדקס הוסתר',
  'Failed to update index': 'עדכון האינדקס נכשל',
  'Time to live updated': 'ה-TTL עודכן',
  'Indexes could not be loaded': 'לא ניתן היה לטעון את האינדקסים',
  Keys: 'מפתחות',
  Sparse: 'דליל',
  TTL: 'TTL',
  Collation: 'Collation',
  Weights: 'משקלים',
  Projection: 'Projection',
  'Hide an index before you delete it: queries stop using it, and unhiding brings it back at once without a rebuild.':
    'הסתירו אינדקס לפני שאתם מוחקים אותו: השאילתות מפסיקות להשתמש בו, וביטול ההסתרה מחזיר אותו מיד, בלי לבנות אותו מחדש.',
  'Queries that use it fall back to other indexes or a collection scan.':
    'שאילתות שמשתמשות בו יעברו לאינדקסים אחרים או לסריקת אוסף.',
  'Documents are deleted once the indexed date is older than this. The change applies without rebuilding the index.':
    'מסמכים נמחקים כשהתאריך שבאינדקס ישן יותר מהערך הזה. השינוי חל בלי לבנות מחדש את האינדקס.',
  'Expire after': 'תפוגה לאחר',
  'Enter a whole number of seconds.': 'הזינו מספר שלם של שניות.',
  Regular: 'רגיל',
  Compound: 'מורכב',
  Hashed: 'Hashed',
  Wildcard: 'Wildcard',

  // Monitor
  '{count} documents': '{count} מסמכים',
  'Waiting for lock': 'ממתין לנעילה',
  'no app name': 'ללא שם אפליקציה',
  '{size} on disk': '{size} בדיסק',
  'Based on the first {count} collections.':
    'מבוסס על {count} האוספים הראשונים.',
  'Updated {time}': 'עודכן {time}',
  'Client connections open to this database, not counting the Console.':
    'חיבורי לקוח פתוחים למסד הנתונים הזה, לא כולל הקונסולה.',
  'Data and indexes this database stores on disk, from dbStats, compared to provisioned capacity.':
    'הנתונים והאינדקסים שמסד הנתונים הזה שומר בדיסק, לפי dbStats, בהשוואה לקיבולת שהוקצתה.',
  '{used} of {limit} available': '{used} מתוך {limit} זמינים',
  '{size} average size': 'גודל ממוצע {size}',
  'Documents stored in this database and their average size, from dbStats. Time series collections count their buckets, not their measurements.':
    'המסמכים שמאוחסנים במסד הנתונים הזה והגודל הממוצע שלהם, לפי dbStats. באוספי סדרות זמן נספרים ה-buckets ולא המדידות.',
  'Time elapsed since the MongoDB server process last started.':
    'הזמן שחלף מאז שתהליך השרת של MongoDB הופעל לאחרונה.',
  'When the MongoDB server process was last started.':
    'מתי תהליך השרת של MongoDB הופעל לאחרונה.',
  '{latency} average': 'ממוצע {latency}',
  'since server start': 'מאז הפעלת השרת',
  "Reads on this database's collections since the server started, and their average latency.":
    'קריאות מהאוספים של מסד הנתונים הזה מאז הפעלת השרת, וזמן ההשהיה הממוצע שלהן.',
  "Inserts, updates and deletes on this database's collections since the server started, and their average latency.":
    'הוספות, עדכונים ומחיקות באוספים של מסד הנתונים הזה מאז הפעלת השרת, וזמן ההשהיה הממוצע שלהם.',
  'Client connections by state, from $currentOp. Connections the Console opens are left out.':
    'חיבורי לקוח לפי מצב, מתוך $currentOp. חיבורים שהקונסולה פותחת אינם נכללים.',
  'No client connections.': 'אין חיבורי לקוח.',
  'Client connections grouped by the app name their driver sends, or by driver when there is none.':
    'חיבורי לקוח מקובצים לפי שם האפליקציה שהדרייבר שלהם שולח, או לפי הדרייבר כשאין שם.',
  'Long-running operations': 'פעולות בריצה ממושכת',
  'active over {seconds}s': 'פעילות מעל {seconds} שניות',
  'Operations from client connections that have been running for more than 5 seconds.':
    'פעולות מחיבורי לקוח שרצות כבר יותר מ-5 שניות.',
  'Operations blocked until another operation releases a lock, such as an index build or a collection drop.':
    'פעולות שחסומות עד שפעולה אחרת משחררת נעילה, כמו בניית אינדקס או מחיקת אוסף.',
  'Largest collections': 'האוספים הגדולים ביותר',
  'Top collections by size on disk, data and indexes together, from $collStats.':
    'האוספים המובילים לפי גודל בדיסק, נתונים ואינדקסים יחד, מתוך $collStats.',
  'Loading collection stats...': 'טוען סטטיסטיקות אוספים...',
  'No collections in this database yet.': 'אין עדיין אוספים במסד הנתונים הזה.',
  'Reusable space': 'שטח לשימוש חוזר',
  'Space freed inside each collection by deletes and updates. New writes reuse it; run compact on a collection to return it to the disk.':
    'שטח שהתפנה בתוך כל אוסף בעקבות מחיקות ועדכונים. כתיבות חדשות משתמשות בו מחדש; הריצו compact על אוסף כדי להחזיר את השטח לדיסק.',
  'No reusable space in this database.':
    'אין שטח לשימוש חוזר במסד הנתונים הזה.',
  'Collection scans': 'סריקות אוסף',
  'Queries that read every document of a collection since the server started. Many scans on a large collection usually mean a missing index.':
    'שאילתות שקראו כל מסמך באוסף מאז הפעלת השרת. סריקות רבות של אוסף גדול מעידות בדרך כלל על אינדקס חסר.',
  'No collection scans since the server started.':
    'אין סריקות אוסף מאז הפעלת השרת.',

  // Collections sidebar
  "You don't have permission to create collections.":
    'אין לכם הרשאה ליצור אוספים.',
  Shell: 'Shell',
  Scripts: 'סקריפטים',
  'Search collections...': 'חיפוש אוספים...',
  'Collections appear once the database is ready.':
    'האוספים יופיעו כשמסד הנתונים יהיה מוכן.',
  'Collections could not be loaded.': 'לא ניתן היה לטעון את האוספים.',
  'No collections match your search.': 'אין אוספים התואמים לחיפוש.',
  'No collections yet. Create one, or insert a document from the shell.':
    'אין עדיין אוספים. צרו אוסף, או הוסיפו מסמך מה-shell.',
  'Database tools': 'כלי מסד הנתונים',
  'Name (A to Z)': 'שם (א עד ת)',
  'Name (Z to A)': 'שם (ת עד א)',

  // Aggregations
  'Invalid stage': 'שלב לא תקין',
  'each stage is an object with one operator, such as { $match: {} }.':
    'כל שלב הוא אובייקט עם אופרטור אחד, כמו { $match: {} }.',
  'No documents come out of this stage.': 'אף מסמך לא יוצא מהשלב הזה.',
  sample: 'דגימה',
  'another collection': 'אוסף אחר',
  'Add a stage to run the pipeline.': 'הוסיפו שלב כדי להריץ את ה-pipeline.',
  'must be the last stage.': 'חייב להיות השלב האחרון.',
  'Pipeline ran. Results were written to': 'ה-pipeline הורץ. התוצאות נכתבו אל',
  'Failed to run the pipeline': 'הרצת ה-pipeline נכשלה',
  'A view cannot include $out or $merge.':
    'תצוגה לא יכולה לכלול $out או $merge.',
  'Previews are off.': 'התצוגות המקדימות כבויות.',
  'This stage is off and is skipped.': 'השלב הזה כבוי ומדלגים עליו.',
  'writes its input to a collection. It runs only when you run the pipeline.':
    'כותב את הקלט שלו לאוסף. הוא רץ רק כשמריצים את ה-pipeline.',
  'Fix the errors in this stage or the stages above to see a preview.':
    'תקנו את השגיאות בשלב הזה או בשלבים שמעליו כדי לראות תצוגה מקדימה.',
  'Fix the pipeline to see a preview.':
    'תקנו את ה-pipeline כדי לראות תצוגה מקדימה.',
  'Pipeline editor': 'עורך ה-pipeline',
  Stages: 'שלבים',
  'Add stage': 'הוספת שלב',
  'Preview size': 'גודל התצוגה המקדימה',
  'Copy for mongosh': 'העתקה ל-mongosh',
  'Copy as Extended JSON': 'העתקה כ-Extended JSON',
  'Save as view': 'שמירה כתצוגה',
  'Clear pipeline': 'ניקוי ה-pipeline',
  'Running…': 'מריץ…',
  'Run the whole pipeline (⌘↵ in an editor)': 'הרצת ה-pipeline כולו (⌘↵ בעורך)',
  Pipeline: 'Pipeline',
  'Build an aggregation pipeline': 'בניית pipeline של אגרגציה',
  'Transform, group and join documents one stage at a time. Each stage shows a preview of its output, so you can see the result before you run it.':
    'המירו, קבצו וצרפו מסמכים שלב אחר שלב. כל שלב מציג תצוגה מקדימה של הפלט שלו, כך שאפשר לראות את התוצאה לפני ההרצה.',
  'Stage operator': 'אופרטור השלב',
  'Stage on': 'השלב פעיל',
  'Writes data': 'כותב נתונים',
  'Move up': 'הזזה למעלה',
  'Move down': 'הזזה למטה',
  'Delete stage': 'מחיקת שלב',
  'Output after {stage}': 'הפלט אחרי {stage}',
  'first {count}': '{count} הראשונים',
  'Close results': 'סגירת התוצאות',
  'The pipeline wrote its output and returned no documents.':
    'ה-pipeline כתב את הפלט שלו ולא החזיר מסמכים.',
  'The pipeline returned no documents.': 'ה-pipeline לא החזיר מסמכים.',
  'Run a pipeline that writes data': 'הרצת pipeline שכותב נתונים',
  'This pipeline ends with': 'ה-pipeline הזה מסתיים בשלב',
  'and writes its results to': 'וכותב את התוצאות שלו אל',
  '$out replaces every document in that collection.':
    '$out מחליף את כל המסמכים באוסף הזה.',
  '$merge inserts and updates documents in that collection.':
    '$merge מוסיף ומעדכן מסמכים באוסף הזה.',

  // Connect
  'Authentication database': 'מסד נתונים לאימות',
  'A MongoDB connection string for drivers, Compass, mongosh and any client that accepts a URI.':
    'מחרוזת חיבור של MongoDB לדרייברים, ל-Compass, ל-mongosh ולכל לקוח שמקבל URI.',
  'Credentials, connection strings and driver examples for external clients.':
    'פרטי גישה, מחרוזות חיבור ודוגמאות דרייברים ללקוחות חיצוניים.',

  // Bulk update and delete
  'Add at least one pipeline stage.': 'הוסיפו לפחות שלב אחד ל-pipeline.',
  'Enter an update document or a pipeline.': 'הזינו מסמך עדכון או pipeline.',
  'Add an update operator such as $set.': 'הוסיפו אופרטור עדכון כמו $set.',
  'An update needs operators such as $set. To replace one document, update it from its row.':
    'עדכון צריך אופרטורים כמו $set. כדי להחליף מסמך אחד, עדכנו אותו מהשורה שלו.',
  inserted: 'נוספו',
  '1 document deleted': 'מסמך אחד נמחק',
  'documents deleted': 'מסמכים נמחקו',
  'Failed to update documents': 'עדכון המסמכים נכשל',
  'Counting matching documents…': 'סופר מסמכים תואמים…',
  'The number of matching documents is unknown.':
    'מספר המסמכים התואמים אינו ידוע.',
  '1 document matches this filter.': 'מסמך אחד תואם למסנן הזה.',
  'documents match this filter.': 'מסמכים תואמים למסנן הזה.',
  'Update documents': 'עדכון מסמכים',
  'Apply an update to every document that matches the filter.':
    'החילו עדכון על כל מסמך שתואם למסנן.',
  'Delete every document that matches the filter. This action cannot be undone.':
    'מחקו כל מסמך שתואם למסנן. פעולה זו אינה ניתנת לביטול.',
  Filter: 'מסנן',
  'Use update operators such as $set, $inc and $unset, or an aggregation pipeline.':
    'השתמשו באופרטורי עדכון כמו $set, $inc ו-$unset, או ב-pipeline של אגרגציה.',
  Upsert: 'Upsert',
  'Insert a document when nothing matches the filter.':
    'הוספת מסמך חדש אם אף מסמך לא תואם למסנן.',
  'Documents to update': 'מסמכים לעדכון',
  'Documents to delete': 'מסמכים למחיקה',
  'No documents match this filter.': 'אין מסמכים שתואמים למסנן הזה.',
  'The filter is empty, so every document is deleted. Type the collection name to confirm.':
    'המסנן ריק, ולכן כל המסמכים יימחקו. הקלידו את שם האוסף לאישור.',

  // Export and import
  '1 document exported': 'ייצוא מסמך אחד הושלם',
  'documents exported': 'מסמכים יוצאו',
  'Failed to export documents': 'ייצוא המסמכים נכשל',
  'Export documents': 'ייצוא מסמכים',
  "The query's filter, projection, sort and collation apply to the export.":
    'המסנן, ה-projection, המיון וה-collation של השאילתה חלים על הייצוא.',
  'This page': 'הדף הזה',
  'Every result of the query': 'כל תוצאות השאילתה',
  'up to': 'עד',
  'An export reads at most 50,000 documents. Narrow the filter, or use mongoexport for more.':
    'ייצוא קורא 50,000 מסמכים לכל היותר. צמצמו את המסנן, או השתמשו ב-mongoexport לייצוא גדול יותר.',
  'Failed to read the file': 'קריאת הקובץ נכשלה',
  '1 document imported': 'ייבוא מסמך אחד הושלם',
  'documents imported': 'מסמכים יובאו',
  'Failed to import documents': 'ייבוא המסמכים נכשל',
  'Import documents': 'ייבוא מסמכים',
  'A JSON array, newline-delimited JSON (as mongoexport writes) or a CSV file with a header row.':
    'מערך JSON, קובץ JSON שמופרד בשורות (כמו הפלט של mongoexport) או קובץ CSV עם שורת כותרות.',
  'Choose a file or drop it here': 'בחרו קובץ או גררו אותו לכאן',
  '1 document ready to import.': 'מסמך אחד מוכן לייבוא.',
  'documents ready to import.': 'מסמכים מוכנים לייבוא.',
  'Detect types': 'זיהוי סוגי נתונים',
  'Read numbers, booleans, dates, ObjectIds and JSON cells as their types. Off keeps every value a string.':
    'קריאת מספרים, ערכים בוליאניים, תאריכים, ObjectIds ותאי JSON לפי הסוג שלהם. כשהאפשרות כבויה, כל ערך נשמר כמחרוזת.',
  'Stop on the first error': 'עצירה בשגיאה הראשונה',
  'Off inserts every document it can and reports the ones that failed.':
    'כשהאפשרות כבויה, הייבוא מוסיף כל מסמך שאפשר ומדווח על אלה שנכשלו.',
  imported: 'יובאו',
  'Extended JSON': 'Extended JSON',
  'Keeps every BSON type, so the file imports back exactly.':
    'שומר כל סוג BSON, כך שהקובץ מיובא בחזרה בדיוק כפי שהיה.',
  'Relaxed Extended JSON: easier to read, numbers lose their exact type.':
    'Relaxed Extended JSON: קל יותר לקריאה, אבל מספרים מאבדים את הסוג המדויק שלהם.',
  CSV: 'CSV',
  'One column per field path. Arrays are written as JSON.':
    'עמודה אחת לכל נתיב שדה. מערכים נכתבים כ-JSON.',

  // Connection menus
  'Connection ID': 'מזהה חיבור',
  'Copy connection ID': 'העתקת מזהה החיבור',
  'Copy command': 'העתקת הפקודה',

  // Query bar
  'Use a whole number of 0 or more.': 'השתמשו במספר שלם, 0 ומעלה.',
  'Use 60000 or less.': 'השתמשו בערך של 60000 לכל היותר.',
  Options: 'אפשרויות',
  'Show how MongoDB runs this query and which index it uses.':
    'מציג איך MongoDB מריץ את השאילתה הזו ובאיזה אינדקס הוא משתמש.',
  Sort: 'מיון',
  Hint: 'Hint',
  'Max time': 'זמן מקסימלי',

  // Document results
  'Copy document': 'העתקת המסמך',
  Clone: 'שכפול',
  'Select document': 'בחירת מסמך',
  'Select all documents on this page': 'בחירת כל המסמכים בדף הזה',

  // Saved scripts and history
  'Script deleted': 'הסקריפט נמחק',
  'Search scripts...': 'חיפוש סקריפטים...',
  'No scripts match your search.': 'אין סקריפטים התואמים לחיפוש.',
  'No team scripts yet.': 'אין עדיין סקריפטים של הצוות.',
  'No saved scripts yet. Save a script from the shell to see it here.':
    'אין עדיין סקריפטים שמורים. שמרו סקריפט מה-shell כדי לראות אותו כאן.',
  'Saved script scope': 'היקף הסקריפטים השמורים',
  'No history yet. Run a script in the shell to see it here.':
    'אין עדיין היסטוריה. הריצו סקריפט ב-shell כדי לראות אותו כאן.',
  'Search history...': 'חיפוש בהיסטוריה...',
  'Remove from history': 'הסרה מההיסטוריה',
  'No runs match your search.': 'אין הרצות התואמות לחיפוש.',

  // Document editor
  'Add at least one document.': 'הוסיפו לפחות מסמך אחד.',
  Item: 'פריט',
  'this is not a document.': 'זה אינו מסמך.',
  'Enter a document or an array of documents.': 'הזינו מסמך או מערך של מסמכים.',
  'Document inserted': 'המסמך נוסף',
  'documents inserted': 'מסמכים נוספו',
  'The _id field cannot change. Insert a copy with the new _id instead.':
    'אי אפשר לשנות את השדה _id. במקום זאת, הוסיפו עותק עם ה-_id החדש.',
  'Document updated': 'המסמך עודכן',
  'Failed to insert documents': 'הוספת המסמכים נכשלה',
  'Insert documents': 'הוספת מסמכים',
  'Enter one document, or an array of documents to insert together. Documents without an _id get a new ObjectId.':
    'הזינו מסמך אחד, או מערך של מסמכים להוספה יחד. מסמכים ללא _id יקבלו ObjectId חדש.',
  'The document is replaced with what you save here. Fields you remove are deleted.':
    'המסמך יוחלף במה שתשמרו כאן. שדות שתסירו יימחקו.',
  'mongosh syntax and Extended JSON both work, for example ObjectId(), ISODate() and NumberDecimal().':
    'אפשר להשתמש גם בתחביר של mongosh וגם ב-Extended JSON, לדוגמה ObjectId(), ISODate() ו-NumberDecimal().',
  Insert: 'הוספה',

  // Shell output
  'No documents.': 'אין מסמכים.',
  'Full explain output': 'פלט Explain מלא',
  'No collections yet.': 'אין עדיין אוספים.',
  'Show in the editor': 'הצגה בעורך',
  'Copy result': 'העתקת התוצאה',
  'or type {command}': 'או הקלידו {command}',
  'Result view': 'תצוגת התוצאה',
  Tree: 'עץ',
  JSON: 'JSON',
  'No results yet': 'אין עדיין תוצאות',
  'Write MongoDB shell commands in the editor above and run them. Results appear in this panel.':
    'כתבו פקודות shell של MongoDB בעורך שלמעלה והריצו אותן. התוצאות יופיעו בחלונית הזו.',

  // Shell actions
  'The script is running.': 'הסקריפט רץ כעת.',
  'The plan is loading.': 'תוכנית השאילתה נטענת.',
  'Write a statement first.': 'כתבו פקודה קודם.',
  'Save script': 'שמירת סקריפט',
  'Format script': 'עיצוב הסקריפט',
  'Run selection': 'הרצת הבחירה',

  // Connection details
  'This connection has closed.': 'החיבור הזה נסגר.',
  'Details for connection {connection}': 'פרטים על החיבור {connection}',
  'This connection has closed. These are its last known details.':
    'החיבור הזה נסגר. אלה הפרטים האחרונים הידועים שלו.',
  Driver: 'דרייבר',
  'Operation ID': 'מזהה פעולה',
  Namespace: 'מרחב שמות',
  Plan: 'תוכנית',
  Yields: 'Yields',
  'No operation running on this connection.': 'אין פעולה שרצה בחיבור הזה.',

  // Create index
  'Add at least one field.': 'הוסיפו לפחות שדה אחד.',
  'Each field can appear once in an index.':
    'כל שדה יכול להופיע פעם אחת בלבד באינדקס.',
  'A wildcard on every field ($**) cannot be combined with other keys.':
    'אי אפשר לשלב wildcard על כל השדות ($**) עם מפתחות אחרים.',
  'A TTL index needs exactly one ascending or descending field.':
    'אינדקס TTL צריך בדיוק שדה אחד בסדר עולה או יורד.',
  'Use either a partial filter or sparse, not both.':
    'השתמשו במסנן לאינדקס חלקי או באפשרות דליל, לא בשניהם.',
  'Expire after must be a whole number of seconds.':
    'זמן התפוגה חייב להיות מספר שלם של שניות.',
  'Partial filter': 'מסנן לאינדקס חלקי',
  'Wildcard projection': 'Projection ל-wildcard',
  'Choose the fields to index and how. MongoDB builds the index without blocking reads and writes.':
    'בחרו אילו שדות לכלול באינדקס ואיך. MongoDB בונה את האינדקס בלי לחסום קריאות וכתיבות.',
  'Fields in index order. Put equality fields first, then sort fields, then range fields.':
    'השדות לפי סדר האינדקס. שימו קודם שדות להשוואה מדויקת, אחר כך שדות למיון, ואז שדות לטווחים.',
  'All fields': 'כל השדות',
  'Field path': 'נתיב שדה',
  'Field {number}': 'שדה {number}',
  'Index type': 'סוג אינדקס',
  'Remove field': 'הסרת שדה',
  'Add field': 'הוספת שדה',
  'Text, hashed and wildcard indexes cannot be unique.':
    'אינדקסים מסוג טקסט, Hashed ו-Wildcard לא יכולים להיות ייחודיים.',
  'Reject documents that repeat a value already in the index.':
    'דחיית מסמכים שחוזרים על ערך שכבר קיים באינדקס.',
  'Leave out documents that do not have the indexed fields.':
    'השמטת מסמכים שאין בהם את השדות שבאינדקס.',
  'Build the index but keep the query planner from using it, to test dropping it safely.':
    'בניית האינדקס בלי שמתכנן השאילתות ישתמש בו, כדי לבדוק בבטחה מה יקרה אם תמחקו אותו.',
  'Time to live': 'TTL',
  'Delete documents automatically once the date in the field is older than this.':
    'מחיקה אוטומטית של מסמכים ברגע שהתאריך בשדה ישן יותר מהערך הזה.',
  'Index only the documents that match this filter. Smaller index, and queries must include the filter to use it.':
    'כללו באינדקס רק מסמכים שתואמים למסנן הזה. האינדקס קטן יותר, ושאילתות חייבות לכלול את המסנן כדי להשתמש בו.',
  'Collation locale': 'Locale של Collation',
  'Collation strength': 'עוצמת Collation',
  '1: base letters only': '1: אותיות בסיס בלבד',
  '2: ignore case': '2: התעלמות מרישיות',
  '3: case and accents': '3: רישיות וסימנים דיאקריטיים',
  'Default language': 'שפת ברירת מחדל',
  'Include or exclude paths from a wildcard index on every field.':
    'הכללה או החרגה של נתיבים מאינדקס wildcard על כל השדות.',

  // Collection menu
  'Failed to delete collection': 'מחיקת האוסף נכשלה',
  'Namespace copied to clipboard': 'מרחב השמות הועתק ללוח',
  'Copy namespace': 'העתקת מרחב השמות',
  'Open in shell': 'פתיחה ב-shell',
  'Delete view': 'מחיקת תצוגה',
  'Delete collection': 'מחיקת אוסף',
  'The documents it reads stay in their source collection.':
    'המסמכים שהיא קוראת נשארים באוסף המקור שלהם.',
  'All documents and indexes will be permanently removed. This action cannot be undone.':
    'כל המסמכים והאינדקסים יוסרו לצמיתות. פעולה זו אינה ניתנת לביטול.',
  Aggregations: 'אגרגציות',
  Validation: 'ולידציה',

  // Create collection
  'Collection name is required': 'שם האוסף הוא שדה חובה',
  'Collection names cannot contain "$".': 'שמות אוספים לא יכולים להכיל "$".',
  'Collection names cannot contain null characters.':
    'שמות אוספים לא יכולים להכיל תווי null.',
  'Collection names cannot start with "system.".':
    'שמות אוספים לא יכולים להתחיל ב-"system.".',
  'Collection names cannot start or end with a period.':
    'שמות אוספים לא יכולים להתחיל או להסתיים בנקודה.',
  'Collection names must be 200 bytes or shorter.':
    'שמות אוספים חייבים להיות באורך של 200 בייטים לכל היותר.',
  'Time field is required': 'שדה הזמן הוא שדה חובה',
  'Maximum size must be a positive number of bytes.':
    'הגודל המרבי חייב להיות מספר חיובי של בייטים.',
  'Maximum documents must be a positive whole number.':
    'המספר המרבי של מסמכים חייב להיות מספר שלם חיובי.',
  'Choose the collection the view reads from.':
    'בחרו את האוסף שממנו התצוגה קוראת.',
  'The pipeline is not valid.': 'ה-pipeline אינו תקין.',
  'A collection with this name already exists.': 'כבר קיים אוסף בשם הזה.',
  'View created': 'התצוגה נוצרה',
  'Collection created': 'האוסף נוצר',
  'Create view': 'יצירת תצוגה',
  'Collections hold documents. MongoDB also creates one on the first insert.':
    'אוספים מכילים מסמכים. MongoDB גם יוצר אוסף באופן אוטומטי בהוספה הראשונה.',
  'Time field': 'שדה זמן',
  'Meta field': 'שדה מטא-נתונים',
  Granularity: 'רמת פירוט',
  'Maximum size (bytes)': 'גודל מרבי (בייטים)',
  'Maximum documents': 'מספר מסמכים מרבי',
  'No limit': 'ללא הגבלה',
  'Source collection': 'אוסף מקור',
  'Choose a collection': 'בחירת אוסף',
  'Sets how strings compare and sort by default. Leave empty for binary comparison.':
    'קובע כיצד מחרוזות מושוות וממוינות כברירת מחדל. השאירו ריק להשוואה בינארית.',
  'Sets how strings compare and sort by default. Choose none for binary comparison.':
    "קובע כיצד מחרוזות מושוות וממוינות כברירת מחדל. בחרו 'ללא' להשוואה בינארית.",
  'None (binary comparison)':
    'ללא (השוואה בינארית)',
  'Search locales...':
    'חיפוש לוקאלים...',
  'No locales found':
    'לא נמצאו לוקאלים',
  'Case insensitive': 'ללא תלות ברישיות',
  'Compare strings without regard to case (strength 2).':
    'השוואת מחרוזות בלי להתחשב ברישיות (עוצמה 2).',
  'Expire after (seconds)': 'תפוגה לאחר (שניות)',
  Standard: 'סטנדרטי',
  'Documents of any shape, indexed by _id.':
    'מסמכים בכל מבנה, עם אינדקס לפי _id.',
  'Measurements over time, stored in compressed buckets.':
    'מדידות לאורך זמן, שנשמרות בבאקטים דחוסים.',
  'A fixed-size collection that drops its oldest documents when full.':
    'אוסף בגודל קבוע שמוחק את המסמכים הישנים ביותר כשהוא מתמלא.',
  'Documents stored in _id order, for fast range reads and TTL.':
    'מסמכים שמאוחסנים לפי סדר ה-_id, לקריאות טווח מהירות ול-TTL.',
  'A read-only result of an aggregation pipeline over another collection.':
    'תוצאה לקריאה בלבד של pipeline של אגרגציה שרץ על אוסף אחר.',

  // Save script
  'Script saved for your team': 'הסקריפט נשמר עבור הצוות שלכם',
  'Script saved': 'הסקריפט נשמר',
  'Save this script to open it again from the Scripts panel.':
    'שמרו את הסקריפט הזה כדי לפתוח אותו שוב מחלונית הסקריפטים.',
  'Only owners and developers can save team scripts.':
    'רק בעלים ומפתחים יכולים לשמור סקריפטים של הצוות.',
  'Script name': 'שם הסקריפט',

  // Shell tabs
  'Rename script tab': 'שינוי שם כרטיסיית הסקריפט',
  'Copy script': 'העתקת הסקריפט',
  'New script tab': 'כרטיסיית סקריפט חדשה',

  // Explain
  Returned: 'הוחזרו',
  'Keys examined': 'מפתחות שנבדקו',
  'Documents examined': 'מסמכים שנבדקו',
  'This query reads every document in the collection. An index on the filtered fields lets MongoDB read only the matching ones.':
    'השאילתה הזו קוראת כל מסמך באוסף. אינדקס על השדות שמסננים לפיהם יאפשר ל-MongoDB לקרוא רק את המסמכים התואמים.',
  'Results are sorted in memory. An index whose keys match the sort returns them already in order.':
    'התוצאות ממוינות בזיכרון. אינדקס שהמפתחות שלו תואמים למיון מחזיר אותן כבר בסדר הנכון.',
  'per document returned': 'לכל מסמך שהוחזר',
  'Execution time': 'זמן ביצוע',
  'Index used': 'אינדקס בשימוש',
  'plan rejected': 'תוכנית נדחתה',
  'plans rejected': 'תוכניות נדחו',
  'Slot-based engine': 'מנוע מבוסס slots',
  'Classic engine': 'מנוע קלאסי',
  'Winning plan': 'התוכנית שנבחרה',
  'Pipeline stages': 'שלבי ה-pipeline',
  'Explain plan': 'תוכנית ביצוע',
  'How MongoDB runs the query: the plan it chose, the indexes it used and how much it read.':
    'איך MongoDB מריץ את השאילתה: התוכנית שבחר, האינדקסים שבהם השתמש וכמה נתונים קרא.',
  'Raw output': 'פלט גולמי',
  'Running explain…': 'מריץ Explain…',
  'Execution stats': 'סטטיסטיקות ביצוע',
  'All plans': 'כל התוכניות',
  'Query planner only': 'מתכנן השאילתות בלבד',

  // Values
  Object: 'אובייקט',
  'Show more fields': 'הצגת שדות נוספים',

  // Documents
  "You don't have permission to change documents.":
    'אין לכם הרשאה לשנות מסמכים.',
  'Views are read-only. Change the documents in the source collection.':
    'תצוגות הן לקריאה בלבד. שנו את המסמכים באוסף המקור.',
  'Document copied': 'המסמך הועתק',
  'Insert document': 'הוספת מסמך',
  'Document deleted': 'המסמך נמחק',
  'Failed to delete document': 'מחיקת המסמך נכשלה',
  'Count unavailable': 'הספירה אינה זמינה',
  '1 document': 'מסמך אחד',
  'No documents to export.': 'אין מסמכים לייצוא.',
  'Document view': 'תצוגת מסמכים',
  'The query could not be read': 'לא ניתן היה לקרוא את השאילתה',
  'The query failed': 'השאילתה נכשלה',
  'This view returns no documents': 'התצוגה הזו לא מחזירה מסמכים',
  'Its pipeline matches nothing in the source collection right now.':
    'ה-pipeline שלה לא תואם כרגע לשום דבר באוסף המקור.',
  'Insert a document, or import a JSON or CSV file.':
    'הוסיפו מסמך, או ייבאו קובץ JSON או CSV.',
  'Import file': 'ייבוא קובץ',
  'No documents match this query': 'אין מסמכים התואמים לשאילתה הזו',
  'Change the filter, or reset the query to see every document.':
    'שנו את המסנן, או אפסו את השאילתה כדי לראות את כל המסמכים.',
  'Reset query': 'איפוס השאילתה',
  'Some documents on this page were too large to show in full. Use a projection to read fewer fields.':
    'חלק מהמסמכים בדף הזה גדולים מכדי להציג אותם במלואם. השתמשו ב-projection כדי לקרוא פחות שדות.',
  'Delete document': 'מחיקת מסמך',
  'Are you sure you want to delete this document?':
    'האם אתם בטוחים שברצונכם למחוק את המסמך הזה?',
  'Are you sure you want to delete {count} documents?':
    'האם אתם בטוחים שברצונכם למחוק {count} מסמכים?',
  'Are you sure you want to delete the document with _id':
    'האם אתם בטוחים שברצונכם למחוק את המסמך שה-_id שלו הוא',
  List: 'רשימה',

  // Schema
  'distinct value': 'ערך ייחודי',
  'distinct values': 'ערכים ייחודיים',
  'of documents': 'מהמסמכים',
  'Array items': 'פריטי מערך',
  'Sample size': 'גודל הדגימה',
  'Generate validation rules': 'יצירת כללי ולידציה',
  'Sampling documents…': 'דוגם מסמכים…',
  'No documents to analyze': 'אין מסמכים לניתוח',
  'Insert documents, or change the filter, to see the shape of this collection.':
    'הוסיפו מסמכים, או שנו את המסנן, כדי לראות את מבנה האוסף הזה.',
  'Analyzed {count} sampled documents': 'נותחו {count} מסמכים שנדגמו',
  'Sample {count} documents': 'דגימה של {count} מסמכים',
  'Analyze schema': 'ניתוח סכימה',
  '{count} top-level fields': '{count} שדות ברמה העליונה',
  '{value} average': 'ממוצע {value}',

  // Performance and profiler
  'Collection scan': 'סריקת אוסף',
  'The threshold must be a whole number of milliseconds.':
    'הסף חייב להיות מספר שלם של אלפיות שנייה.',
  'The sample rate must be between 1% and 100%.':
    'קצב הדגימה חייב להיות בין 1% ל-100%.',
  'Profiler updated': 'ה-profiler עודכן',
  Profiler: 'Profiler',
  'Slower than {duration}': 'מעל {duration}',
  'All operations': 'כל הפעולות',
  'Settings last until the database restarts.':
    'ההגדרות נשמרות עד שמסד הנתונים מופעל מחדש.',
  'Failed to read the profiler': 'קריאת ה-profiler נכשלה',
  'The profiler records operations in system.profile, a 1 MB capped collection that keeps the newest entries. Slow operations and index suggestions below come from it.':
    'ה-profiler רושם פעולות ב-system.profile, אוסף מוגבל בגודל של 1 MB ששומר את הרשומות החדשות ביותר. הפעולות האיטיות והצעות האינדקסים שלמטה מגיעות ממנו.',
  Record: 'רישום',
  'Slow operation threshold': 'סף לפעולה איטית',
  'Recording every operation adds load to the database. Turn it back to slow operations when you are done.':
    'רישום של כל הפעולות מוסיף עומס על מסד הנתונים. כשתסיימו, החזירו את הרישום לפעולות איטיות.',
  'A profile filter is set on this database, so it decides which operations are recorded:':
    'במסד הנתונים הזה מוגדר מסנן profile, והוא קובע אילו פעולות נרשמות:',
  'Reads {ratio} documents per result': '{ratio} מסמכים נקראים לכל תוצאה',
  'Seen once': 'נצפה פעם אחת',
  'Seen {count} times': 'נצפה {count} פעמים',
  Slowest: 'מקסימום',
  '{examined} documents read for {returned} returned':
    '{examined} מסמכים נקראו עבור {returned} שהוחזרו',
  'Index suggestions': 'הצעות אינדקסים',
  'Indexes for recorded operations that scanned a whole collection or read far more documents than they returned. Fields matched exactly come first, then the sort, then ranges.':
    'אינדקסים לפעולות שנרשמו וסרקו אוסף שלם או קראו הרבה יותר מסמכים ממה שהחזירו. שדות עם התאמה מדויקת באים קודם, אחר כך המיון, ואז הטווחים.',
  'Failed to analyze operations': 'ניתוח הפעולות נכשל',
  'Analyzing recorded operations...': 'מנתח פעולות שנרשמו...',
  'Based on the last {count} recorded operations.':
    'מבוסס על {count} הפעולות האחרונות שנרשמו.',
  'No operations recorded yet': 'עדיין לא נרשמו פעולות',
  'No index suggestions': 'אין הצעות אינדקסים',
  'Turn on the profiler for slow operations. Suggestions appear when one reads far more documents than it returns.':
    'הפעילו את ה-profiler לפעולות איטיות. הצעות יופיעו כשפעולה תקרא הרבה יותר מסמכים ממה שהיא מחזירה.',
  'No slow operations recorded yet. Suggestions appear when one reads far more documents than it returns.':
    'עדיין לא נרשמו פעולות איטיות. הצעות יופיעו כשפעולה תקרא הרבה יותר מסמכים ממה שהיא מחזירה.',
  'The last {count} recorded operations use indexes well.':
    '{count} הפעולות האחרונות שנרשמו משתמשות היטב באינדקסים.',
  'Command that opened the cursor': 'הפקודה שפתחה את ה-cursor',
  'Command copied': 'הפקודה הועתקה',
  'Slow operations': 'פעולות איטיות',
  'The newest operations the profiler recorded. Open one to see its command and plan.':
    'הפעולות האחרונות שה-profiler רשם. פתחו פעולה כדי לראות את הפקודה ואת תוכנית הביצוע שלה.',
  'All collections': 'כל האוספים',
  'Any duration': 'כל משך זמן',
  'Failed to load recorded operations': 'טעינת הפעולות שנרשמו נכשלה',
  'The profiler is off': 'ה-profiler כבוי',
  'No operations recorded': 'לא נרשמו פעולות',
  'Turn it on to record operations slower than the threshold, then come back to see them here.':
    'הפעילו אותו כדי לרשום פעולות שנמשכות יותר מהסף, ואז חזרו לכאן כדי לראות אותן.',
  'No recorded operations match these filters.':
    'אין פעולות שנרשמו התואמות למסננים האלה.',
  'Operations slower than {ms} ms appear here.':
    'פעולות שנמשכות יותר מ-{ms} ms יופיעו כאן.',
  'Record slow operations': 'רישום פעולות איטיות',
  Examined: 'נבדקו',

  // Backups
  'Runs on a custom schedule': 'רץ לפי תזמון מותאם אישית',
  'Runs weekly on {day} at {time} UTC':
    'רץ מדי שבוע ביום {day} בשעה {time} UTC',
  'Runs monthly on day {day} at {time} UTC':
    'רץ מדי חודש ב-{day} לחודש בשעה {time} UTC',
  'Runs daily at {time} UTC': 'רץ מדי יום בשעה {time} UTC',
  "You don't have permission to manage backups.": 'אין לכם הרשאה לנהל גיבויים.',
  'Backup policy updated': 'מדיניות הגיבוי עודכנה',
  'Failed to update backup policy': 'עדכון מדיניות הגיבוי נכשל',
  'Backup policy resumed': 'מדיניות הגיבוי חודשה',
  'Backup policy paused': 'מדיניות הגיבוי הושהתה',
  'Restore started on a new database': 'השחזור למסד נתונים חדש התחיל',
  'Select all backups': 'בחירת כל הגיבויים',
  'Select backup': 'בחירת גיבוי',
  'Time (UTC)': 'שעה (UTC)',
  'Runs every day at 02:00 UTC, retained for 7 days':
    'רץ מדי יום ב-02:00 UTC, נשמר למשך 7 ימים',
  'Remove custom policy': 'הסרת מדיניות מותאמת אישית',
  'Select a preset or add a custom policy.':
    'בחרו מדיניות מוגדרת מראש או הוסיפו מדיניות מותאמת אישית.',
  'Change when this policy runs and how long its backups are kept. Backups it already took keep their current retention.':
    'שנו מתי המדיניות הזו רצה וכמה זמן נשמרים הגיבויים שלה. גיבויים שכבר נוצרו ישמרו על תקופת השמירה הנוכחית שלהם.',
  'A paused policy stops taking new backups. Its existing backups are kept until their retention expires.':
    'מדיניות מושהית מפסיקה ליצור גיבויים חדשים. הגיבויים הקיימים שלה נשמרים עד שתקופת השמירה שלהם מסתיימת.',
  '(UTC). This schedule was set through the API and can only be changed there.':
    '(UTC). התזמון הזה הוגדר דרך ה-API ואפשר לשנות אותו רק שם.',
  'Incremental backups can only be restored into this database.':
    'אפשר לשחזר גיבויים מצטברים רק למסד הנתונים הזה.',
  'No other ready MongoDB database on the same version is available.':
    'אין מסד נתונים MongoDB אחר מוכן באותה גרסה.',
  'Select a target database.': 'בחרו מסד נתונים יעד.',
  'Confirm the restore to continue.': 'אשרו את השחזור כדי להמשיך.',
  'This database': 'מסד הנתונים הזה',
  'Replace all data in this database with the backup.':
    'החלפת כל הנתונים במסד הנתונים הזה בנתוני הגיבוי.',
  'Provision a separate database from the backup. This database keeps running unchanged.':
    'הקמת מסד נתונים נפרד מהגיבוי. מסד הנתונים הזה ממשיך לפעול ללא שינוי.',
  'Replace the data in another ready MongoDB database on the same version.':
    'החלפת הנתונים במסד נתונים MongoDB אחר מוכן באותה גרסה.',
  'I understand that a new database will be created from this backup and billed separately.':
    'ברור לי שמסד נתונים חדש ייווצר מהגיבוי הזה ויחויב בנפרד.',
  'I understand that all data in the selected database will be permanently replaced by this backup.':
    'ברור לי שכל הנתונים במסד הנתונים שנבחר יוחלפו לצמיתות בנתוני הגיבוי הזה.',
  'Restore this backup into this database, a new database, or another MongoDB database in this project.':
    'שחזרו את הגיבוי הזה למסד הנתונים הזה, למסד נתונים חדש או למסד נתונים MongoDB אחר בפרויקט הזה.',
  'The new database uses the same version, compute tier and replica set size as this one, and is billed as a separate database.':
    'מסד הנתונים החדש משתמש באותה גרסה, באותה רמת מחשוב ובאותו גודל replica set כמו מסד הנתונים הזה, ומחויב כמסד נתונים נפרד.',

  // Collection settings
  operation: 'פעולה',
  average: 'בממוצע',
  'Capped collection': 'אוסף מוגבל בגודל',
  'Clustered collection': 'אוסף מקובץ',
  'No problems found': 'לא נמצאו בעיות',
  'Problems found': 'נמצאו בעיות',
  'indexes checked': 'אינדקסים נבדקו',
  "You don't have permission to change this collection.":
    'אין לכם הרשאה לשנות את האוסף הזה.',
  'Failed to update collection': 'עדכון האוסף נכשל',
  'Views cannot be renamed. Create a view with the new name and delete this one.':
    'אי אפשר לשנות שם של תצוגה. צרו תצוגה עם השם החדש ומחקו את הנוכחית.',
  'Time series collections cannot be renamed.':
    'אי אפשר לשנות שם של אוספי סדרות זמן.',
  'Collection renamed': 'שם האוסף שונה',
  'Failed to rename collection': 'שינוי שם האוסף נכשל',
  'Failed to check collection': 'בדיקת האוסף נכשלה',
  'View deleted': 'התצוגה נמחקה',
  'Collection deleted': 'האוסף נמחק',
  'Loading collection…': 'טוען אוסף…',
  'Collection details': 'פרטי האוסף',
  'Data size': 'גודל הנתונים',
  'Storage size': 'גודל האחסון',
  'Average document size': 'גודל מסמך ממוצע',
  'Index size': 'גודל האינדקסים',
  'Operations on this collection since the database server last started.':
    'פעולות על האוסף הזה מאז ששרת מסד הנתונים הופעל לאחרונה.',
  'View definition': 'הגדרת התצוגה',
  'The source collection and the pipeline the view runs on every read.':
    'אוסף המקור וה-pipeline שהתצוגה מריצה בכל קריאה.',
  'Fix the pipeline before saving.': 'תקנו את ה-pipeline לפני השמירה.',
  'View updated': 'התצוגה עודכנה',
  'Granularity can only move to a coarser unit. Documents older than the expiry are deleted automatically.':
    'אפשר לשנות את רמת הפירוט רק ליחידה גסה יותר. מסמכים ישנים יותר מזמן התפוגה נמחקים אוטומטית.',
  'Time series settings updated': 'הגדרות סדרת הזמן עודכנו',
  'Expire documents': 'תפוגת מסמכים',
  'Delete documents whose clustered _id date is older than this. Leave empty to keep documents.':
    'מחקו מסמכים שתאריך ה-_id המקובץ שלהם ישן יותר מהערך הזה. השאירו ריק כדי לשמור את המסמכים.',
  'Expiry updated': 'זמן התפוגה עודכן',
  'Capped size': 'מגבלת גודל',
  'When the collection reaches either limit, the oldest documents are removed to make room.':
    'כשהאוסף מגיע לאחת המגבלות, המסמכים הישנים ביותר מוסרים כדי לפנות מקום.',
  'Enter whole numbers; the size must be above zero.':
    'הזינו מספרים שלמים; הגודל חייב להיות גדול מאפס.',
  'Capped size updated': 'מגבלת הגודל עודכנה',
  'Maximum size': 'גודל מרבי',
  'View name': 'שם התצוגה',
  'Rename collection': 'שינוי שם האוסף',
  'Applications that use the old name stop finding the collection after a rename.':
    'אחרי שינוי השם, אפליקציות שמשתמשות בשם הישן לא ימצאו יותר את האוסף.',
  'Check collection': 'בדיקת האוסף',
  'Scan the collection and its indexes for corruption and inconsistencies. A full check is slower and blocks writes while it runs.':
    'סרקו את האוסף ואת האינדקסים שלו כדי לאתר נתונים פגומים וחוסר עקביות. בדיקה מלאה איטית יותר וחוסמת כתיבות בזמן שהיא רצה.',
  'Checking…': 'בודק…',
  'Full check': 'בדיקה מלאה',
  'Run a check to see the result here.': 'הריצו בדיקה כדי לראות כאן את התוצאה.',
  'Delete the view. The documents in its source collection stay.':
    'מחקו את התצוגה. המסמכים באוסף המקור שלה נשארים.',
  'Permanently delete the collection, its documents and its indexes. This action cannot be undone.':
    'מחקו לצמיתות את האוסף, את המסמכים שלו ואת האינדקסים שלו. פעולה זו אינה ניתנת לביטול.',
  'The documents in its source collection stay.':
    'המסמכים באוסף המקור שלה נשארים.',
  'All of its documents and indexes are permanently removed.':
    'כל המסמכים והאינדקסים שלו יוסרו לצמיתות.',

  // Shell
  'There is nothing more to show. Run a find() or aggregate() first.':
    'אין עוד מה להציג. הריצו קודם find() או aggregate().',
  'Only database commands can be explained.':
    'אפשר להריץ Explain רק על פקודות של מסד הנתונים.',
  'Explain works with find, aggregate, count, distinct, update, delete and findOneAnd… statements.':
    'Explain עובד עם פקודות find, aggregate, count, distinct, update, delete ו-findOneAnd….',
  'Script updated': 'הסקריפט עודכן',
  'Shell script': 'סקריפט Shell',

  // Validation
  "You don't have permission to change validation rules.":
    'אין לכם הרשאה לשנות כללי ולידציה.',
  'The collection has no documents to learn rules from.':
    'אין באוסף מסמכים שאפשר ללמוד מהם כללים.',
  'Rules generated from {count} documents': 'הכללים נוצרו מ-{count} מסמכים',
  'Failed to sample documents': 'דגימת המסמכים נכשלה',
  'Validation rules removed': 'כללי הוולידציה הוסרו',
  'Validation rules updated': 'כללי הוולידציה עודכנו',
  'Failed to update validation rules': 'עדכון כללי הוולידציה נכשל',
  'Add rules to see which documents pass.':
    'הוסיפו כללים כדי לראות אילו מסמכים עומדים בהם.',
  'Checking existing documents…': 'בודק מסמכים קיימים…',
  'Every existing document passes these rules.':
    'כל המסמכים הקיימים עומדים בכללים האלה.',
  'existing document fails these rules.': 'מסמך קיים לא עומד בכללים האלה.',
  'existing documents fail these rules.':
    'מסמכים קיימים לא עומדים בכללים האלה.',
  'Fix the rules before saving.': 'תקנו את הכללים לפני השמירה.',
  'Validation rules': 'כללי ולידציה',
  'A query filter, usually a $jsonSchema, that every inserted or updated document must match.':
    'מסנן שאילתה, בדרך כלל $jsonSchema, שכל מסמך שנוסף או מתעדכן חייב לעמוד בו.',
  'Generate from documents': 'יצירה מתוך מסמכים',
  'Validation level': 'רמת ולידציה',
  'Validation action': 'פעולת ולידציה',
  'Save empty rules ({}) to remove validation.':
    'שמרו כללים ריקים ({}) כדי להסיר את הוולידציה.',
  'Check existing documents': 'בדיקת מסמכים קיימים',
  'A document that passes': 'מסמך שעומד בכללים',
  'No document passes these rules.': 'אף מסמך לא עומד בכללים האלה.',
  'No rules to check.': 'אין כללים לבדיקה.',
  'A document that fails': 'מסמך שלא עומד בכללים',
  'No document fails these rules.': 'אין מסמך שלא עומד בכללים האלה.',
  Strict: 'מחמיר',
  'Check every insert and update.': 'בדיקה של כל הוספה וכל עדכון.',
  Moderate: 'מתון',
  'Check inserts, and updates to documents that already pass. Existing invalid documents can still be updated.':
    'בדיקה של הוספות, ושל עדכונים למסמכים שכבר עומדים בכללים. עדיין אפשר לעדכן מסמכים קיימים שאינם תקינים.',
  'Keep the rules but check nothing.': 'שמירת הכללים בלי לבדוק דבר.',
  'Reject writes that break the rules.': 'דחיית כתיבות שמפרות את הכללים.',
  Warn: 'אזהרה',
  'Allow the write and record a warning in the server log.':
    'אישור הכתיבה ורישום אזהרה בלוג של השרת.',
  'Error and log': 'שגיאה ורישום בלוג',
  'Reject the write and also record it in the server log.':
    'דחיית הכתיבה ורישום שלה גם בלוג של השרת.',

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
  'Add a secondary to use this write concern.':
    'הוסיפו secondary כדי להשתמש ב-write concern הזה.',
  'Keeps a live copy of your data. A two-member replica set cannot elect a new primary on its own, so add another secondary for automatic failover.':
    'שומר עותק עדכני של הנתונים שלכם. Replica set של שני חברים לא יכול לבחור primary חדש בעצמו, ולכן הוסיפו secondary נוסף כדי לקבל failover אוטומטי.',
  'Add secondaries to the replica set. Each secondary copies writes from the primary, and one is elected primary if the primary fails while a voting majority of members remains. Your connection string stays the same.':
    'הוסיפו secondaries ל-replica set. כל secondary מעתיק את הכתיבות מה-primary, ואם ה-primary נופל, אחד מהם נבחר במקומו כל עוד נשאר רוב מצביע של החברים. מחרוזת החיבור שלכם נשארת זהה.',
  'Enter a value between {min} and {max}.': 'הזינו ערך בין {min} ל-{max}.',
  'Enabling PITR will incur an additional charge of {amount} per month ({percent}% of your database price).':
    'הפעלת PITR תגרור חיוב נוסף של {amount} לחודש ({percent}% ממחיר מסד הנתונים שלכם).',
  '/ {size} available': '/ {size} זמינים',
  'Storage usage is unavailable right now.':
    'נתוני השימוש באחסון אינם זמינים כרגע.',
  'Change the compute tier for every member of the replica set. Members are resized one at a time. The primary steps down once, so open connections close and drivers reconnect and retry eligible operations. The connection string stays the same.':
    'שנו את רמת המחשוב של כל החברים ב-replica set. גודל החברים משתנה אחד בכל פעם. ה-primary מפנה את תפקידו פעם אחת, ולכן חיבורים פתוחים נסגרים והדרייברים מתחברים מחדש ומנסים שוב פעולות מתאימות. מחרוזת החיבור נשארת זהה.',
  'At cutover, open connections are closed. MongoDB drivers reconnect on their own and retry eligible reads and writes.':
    'במעבר לגרסה החדשה, חיבורים פתוחים נסגרים. דרייברי MongoDB מתחברים מחדש בעצמם ומנסים שוב קריאות וכתיבות מתאימות.',
  'The feature compatibility version is raised to the new version once the upgrade completes.':
    'בסיום השדרוג, ה-feature compatibility version עולה לגרסה החדשה.',
  'Check that your MongoDB drivers support the target version.':
    'ודאו שדרייברי MongoDB שלכם תומכים בגרסת היעד.',
  'Secondary {number}': 'Secondary {number}',
  'Retained for {count} days': 'נשמר למשך {count} ימים',
  '{count} backups selected': '{count} גיבויים נבחרו',
  '1 backup selected': 'גיבוי אחד נבחר',
  'Custom policy {number}': 'מדיניות מותאמת אישית {number}',
  'Preset policies': 'כללי מדיניות מוגדרים מראש',
  'Custom policies': 'כללי מדיניות מותאמים אישית',
  'Policy name': 'שם המדיניות',
  'Day of week': 'יום בשבוע',
  'Day of month': 'יום בחודש',
  'Unnamed policy': 'מדיניות ללא שם',
  'Hourly backup': 'גיבוי שעתי',
  'Daily backup': 'גיבוי יומי',
  'Weekly backup': 'גיבוי שבועי',
  'Monthly backup': 'גיבוי חודשי',
  'Backup policies could not be loaded':
    'לא ניתן היה לטעון את כללי מדיניות הגיבוי',
  'Backups could not be loaded': 'לא ניתן היה לטעון את הגיבויים',
  'Database settings could not be loaded':
    'לא ניתן היה לטעון את הגדרות מסד הנתונים',
  'The plan MongoDB picks for the query and the indexes it uses. The query itself does not run.':
    'התוכנית ש-MongoDB בוחר לשאילתה והאינדקסים שהוא משתמש בהם. השאילתה עצמה לא רצה.',
  'Connections open to this database at the latest metrics sample.':
    'החיבורים הפתוחים למסד הנתונים הזה בדגימת המדדים האחרונה.',
  'Data and indexes this database stores on disk, from the storage stats of its collections, compared to provisioned capacity.':
    'הנתונים והאינדקסים שמסד הנתונים הזה שומר בדיסק, לפי נתוני האחסון של האוספים שלו, בהשוואה לקיבולת שהוקצתה.',
  'Documents stored in this database and their average size, from the storage stats of its collections. Time series collections count their buckets, not their measurements.':
    'המסמכים השמורים במסד הנתונים הזה וגודלם הממוצע, לפי נתוני האחסון של האוספים שלו. אוספי סדרות זמן נספרים לפי הדליים שלהם, לא לפי המדידות.',
  'Connections are not available in the Console':
    'החיבורים אינם זמינים בקונסולה',
  'Listing and ending connections needs $currentOp and killOp, which the Console cannot run on this database. Connect with mongosh and run db.currentOp() to see them. The Monitor tab charts how many connections are open.':
    'הצגה וסגירה של חיבורים דורשות את $currentOp ואת killOp, שהקונסולה לא יכולה להריץ במסד הנתונים הזה. התחברו עם mongosh והריצו db.currentOp() כדי לראות אותם. הלשונית Monitor מציגה בתרשים כמה חיבורים פתוחים.',
  'The Console cannot read or change the profiler on this database, because it cannot run the profile command. To record slow operations, connect with mongosh and run db.setProfilingLevel(1, { slowms: 100 }). Operations it records appear below.':
    'הקונסולה לא יכולה לקרוא או לשנות את ה-profiler במסד הנתונים הזה, כי היא לא יכולה להריץ את הפקודה profile. כדי לתעד פעולות איטיות, התחברו עם mongosh והריצו db.setProfilingLevel(1, { slowms: 100 }). הפעולות שהוא מתעד יופיעו למטה.',
  'Operations the profiler records appear here. It records nothing until it is turned on.':
    'הפעולות שה-profiler מתעד מופיעות כאן. הוא לא מתעד דבר עד שמפעילים אותו.',
  'Renaming needs the renameCollection command, which the Console cannot run on this database. Connect with mongosh to rename the collection.':
    'שינוי שם דורש את הפקודה renameCollection, שהקונסולה לא יכולה להריץ במסד הנתונים הזה. התחברו עם mongosh כדי לשנות את שם האוסף.',
  'Checking needs the validate command, which the Console cannot run on this database. Connect with mongosh and run db.collection.validate().':
    'הבדיקה דורשת את הפקודה validate, שהקונסולה לא יכולה להריץ במסד הנתונים הזה. התחברו עם mongosh והריצו db.collection.validate().',
  'Custom field': 'שדה מותאם אישית',
  'This filter uses operators the filter list cannot show. Edit it in Advanced.':
    'המסנן הזה משתמש באופרטורים שרשימת המסננים לא יכולה להציג. ערכו אותו במצב מתקדם.',
  'Hide the query editor': 'הסתרת עורך השאילתה',
  'Write the query as text, with projection, sort and other options':
    'כתיבת השאילתה כטקסט, עם הטלה, מיון ואפשרויות נוספות',
}
