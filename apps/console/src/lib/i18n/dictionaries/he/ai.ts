/**
 * Hebrew translations for the AI product (generations list, create generation
 * drawer, generation details, the AI tab of the Connect dialog, providers with
 * their models and settings, the AI data policy).
 * Keys are the exact English source strings (English is the source of truth).
 */
export const heAIDictionary: Record<string, string> = {
  // AI: plan gate
  'AI is not part of your plan': 'AI אינו כלול בתוכנית שלכם',
  'Upgrade your plan to generate with AI models and bring your own providers.':
    'שדרגו את התוכנית כדי ליצור עם מודלי AI ולחבר ספקים משלכם.',

  // AI: overview
  'Recent generations': 'יצירות אחרונות',
  '1 generation': 'יצירה אחת',
  '{count} generations': '{count} יצירות',
  'No generations yet': 'עדיין אין יצירות',
  'Failed to load generations': 'טעינת היצירות נכשלה',
  'Create one here to try a model, or from your app with an SDK.':
    'צרו יצירה כאן כדי לנסות מודל, או מהאפליקציה שלכם עם SDK.',
  'Models you can generate with': 'מודלים שאפשר ליצור איתם',
  '1 guardrail': 'Guardrail אחד',
  '{count} guardrails': '{count} Guardrails',
  'Flag, redact or block secrets, personal data and words in text generations.':
    'סימון, השחרה או חסימה של סודות, מידע אישי ומילים ביצירות טקסט.',
  'View guardrails': 'צפייה ב-Guardrails',
  'Which models generations may use': 'באילו מודלים יצירות יכולות להשתמש',
  'Not allowed': 'לא מותר',
  'Any region': 'כל אזור',
  'View data policy': 'צפייה במדיניות הנתונים',
  'One model name for many models': 'שם מודל אחד לכמה מודלים',
  'View router': 'צפייה ב-Router',
  'Generate from your app with an SDK': 'יצירה מהאפליקציה שלכם עם SDK',
  'No model': 'ללא מודל',
  'Top models': 'המודלים המובילים',
  'Requests in the last 24 hours': 'בקשות ב-24 השעות האחרונות',

  // AI: Connect dialog
  'SDK / Tool': 'SDK / כלי',
  'Non-streaming': 'ללא סטרימינג',
  'Install the Java SDK': 'התקנת ה-SDK ל-Java',
  'Install the Rust SDK': 'התקנת ה-SDK ל-Rust',
  'Node.js. Other languages and the setup are in Connect.':
    'Node.js. שפות נוספות וההגדרה נמצאות בחלון החיבור.',

  // AI: generations list
  generations: 'יצירות',
  '1 generation selected': 'יצירה אחת נבחרה',
  '{count} generations selected': '{count} יצירות נבחרו',
  'Create generation': 'יצירה חדשה',
  "You don't have permission to create generations.":
    'אין לכם הרשאה ליצור יצירות.',
  "You don't have permission to delete generations.":
    'אין לכם הרשאה למחוק יצירות.',
  'Loading generations...': 'טוען יצירות...',
  'Failed to load generations. Please try again.':
    'טעינת היצירות נכשלה. נסו שוב.',
  'Generation ID': 'מזהה יצירה',
  'Generation retention': 'שמירת יצירות',
  'Your plan keeps generations for {retention}. After that they are deleted automatically. Files saved to Storage stay.':
    'התוכנית שלכם שומרת יצירות למשך {retention}. לאחר מכן הן נמחקות אוטומטית. קבצים שנשמרו באחסון נשארים.',
  'Your plan keeps generations with no time limit. Files saved to Storage stay when a generation is deleted.':
    'התוכנית שלכם שומרת יצירות ללא הגבלת זמן. קבצים שנשמרו באחסון נשארים גם כשיצירה נמחקת.',
  '{seconds}s video': '{seconds} שניות וידאו',
  '{usage} tokens': '{usage} טוקנים',

  // AI: delete generations
  'Delete generation': 'מחיקת יצירה',
  'Delete generations': 'מחיקת יצירות',
  'Generation deleted': 'היצירה נמחקה',
  '{count} generations deleted': '{count} יצירות נמחקו',
  'Failed to delete generation': 'מחיקת היצירה נכשלה',
  'Failed to delete generations': 'מחיקת היצירות נכשלה',
  'Are you sure you want to delete this generation? This action cannot be undone. A file it saved to Storage stays in its bucket.':
    'האם אתם בטוחים שברצונכם למחוק את היצירה הזו? פעולה זו אינה ניתנת לביטול. קובץ שהיא שמרה באחסון יישאר בבאקט שלו.',
  'Are you sure you want to delete {count} generations? This action cannot be undone. Files saved to Storage stay in their buckets.':
    'האם אתם בטוחים שברצונכם למחוק {count} יצירות? פעולה זו אינה ניתנת לביטול. קבצים שנשמרו באחסון נשארים בבאקטים שלהם.',

  // AI: empty state
  'Generate with AI': 'יצירה עם AI',
  'Generate text, images, speech and video from your backend with one API key. Every request is logged here with its tokens, duration and status.':
    'צרו טקסט, תמונות, דיבור ווידאו מה-backend שלכם עם מפתח API אחד. כל בקשה מתועדת כאן עם הטוקנים, המשך והסטטוס שלה.',
  'Create an API key': 'יצירת מפתח API',
  'Give a server API key the ai.generations.write scope. Appwrite models work right away, with no provider setup.':
    'תנו למפתח API של שרת את הרשאת הגישה ai.generations.write. המודלים של Appwrite עובדים מיד, בלי להגדיר ספק.',
  'Create a generation': 'יצירה ראשונה',
  'Call ai.createTextGeneration() from a server SDK, or point any OpenAI-compatible tool at your project.':
    'קראו ל-ai.createTextGeneration()\u200E מ-SDK של שרת, או כוונו כל כלי תואם OpenAI אל הפרויקט שלכם.',
  'Bring your own provider': 'חיבור ספק משלכם',
  'Add your OpenAI, Anthropic, Gemini or OpenRouter key and call its models as <providerId>/<model>.':
    'הוסיפו את המפתח שלכם ל-OpenAI, Anthropic, Gemini או OpenRouter וקראו למודלים שלו בתבנית <providerId>/<model>.',

  // AI: cost and spend
  'By spend in the last 24 hours': 'לפי הוצאה ב-24 השעות האחרונות',
  "Couldn't load models": 'לא ניתן היה לטעון מודלים',
  Spend: 'הוצאה',
  'Spend by model': 'הוצאה לפי מודל',
  'No spend yet': 'עדיין אין הוצאה',
  "Couldn't load spend": 'לא ניתן היה לטעון את ההוצאה',
  'Average per request': 'ממוצע לבקשה',
  'Requests by status': 'בקשות לפי סטטוס',
  'Requests by model': 'בקשות לפי מודל',
  '{count} requests': '{count} בקשות',
  'Cost and usage': 'עלות ושימוש',
  'Cost (USD)': 'עלות (USD)',
  'Billed by your provider': 'החיוב דרך הספק שלכם',
  "What requests to Appwrite's models cost during the selected period, in US dollars. Requests through your own providers are not included: they bill you directly.":
    'עלות הבקשות למודלים של Appwrite בתקופה שנבחרה, בדולר אמריקאי. בקשות דרך הספקים שלכם אינן נכללות: הם מחייבים אתכם ישירות.',
  'What AI requests cost during the selected period, by the model they asked for.':
    'עלות בקשות ה-AI בתקופה שנבחרה, לפי המודל שהתבקש.',

  // AI: usage card
  'No output tokens yet': 'עדיין אין טוקני פלט',
  "Couldn't load output tokens": 'לא ניתן היה לטעון טוקני פלט',
  'No input tokens yet': 'עדיין אין טוקני קלט',
  "Couldn't load input tokens": 'לא ניתן היה לטעון טוקני קלט',
  '{share} cached': '{share} מהמטמון',
  'Cached input': 'קלט מהמטמון',
  Cached: 'מהמטמון',

  // AI: generation types, modes and statuses
  Speech: 'דיבור',
  Streamed: 'בהזרמה',
  Repaired: 'תוקן',
  Retried: 'נוסה שוב',

  // AI: generation details
  'Generation details': 'פרטי היצירה',
  'Failed to load generation': 'טעינת היצירה נכשלה',
  'Time to first token': 'זמן עד הטוקן הראשון',
  'Finish reason': 'סיבת סיום',
  Voice: 'קול',
  Speed: 'מהירות',
  'Output length': 'אורך הפלט',
  'Requested length': 'האורך שהתבקש',
  'Input characters': 'תווי קלט',
  'Cache read tokens': 'טוקני קריאה מהמטמון',
  'Cache write tokens': 'טוקני כתיבה למטמון',
  'Reasoning tokens': 'טוקני חשיבה',
  'Structured output': 'פלט מובנה',
  'JSON repair': 'תיקון JSON',
  'Extra model calls': 'קריאות נוספות למודל',

  // AI: generation output
  Reasoning: 'חשיבה',
  'No content found.': 'לא נמצא תוכן.',
  'No reasoning found.': 'לא נמצאה חשיבה.',
  'No JSON found.': 'לא נמצא JSON.',
  'No tool calls found.': 'לא נמצאו קריאות לכלים.',
  'The answer of a generation that is not async goes back to the caller and is not kept. Create it with async to read its output here later.':
    'התשובה של יצירה שאינה אסינכרונית חוזרת למי שקרא לה ואינה נשמרת. צרו אותה עם async כדי לקרוא את הפלט שלה כאן מאוחר יותר.',
  'The output appears here when the generation completes.':
    'הפלט יופיע כאן כשהיצירה תסתיים.',
  'This generation has no output.': 'ליצירה הזו אין פלט.',
  'The file is saved to the bucket when the generation completes.':
    'הקובץ יישמר בבאקט כשהיצירה תסתיים.',
  'This generation saved no file.': 'היצירה הזו לא שמרה קובץ.',
  'The file could not be loaded. It may have been deleted from Storage.':
    'לא ניתן היה לטעון את הקובץ. ייתכן שהוא נמחק מהאחסון.',
  'Open in Storage': 'פתיחה באחסון',

  // AI: generation errors
  'The provider rate limited the request. Try again later.':
    'הספק הגביל את קצב הבקשות. נסו שוב מאוחר יותר.',
  'The provider could not be reached or failed to answer. Try again later.':
    'לא ניתן היה להגיע לספק, או שהוא לא הצליח לענות. נסו שוב מאוחר יותר.',
  'The provider refused the request. A parameter may not be supported by this model.':
    'הספק דחה את הבקשה. ייתכן שהמודל הזה לא תומך באחד הפרמטרים.',
  'The provider rejected the API key. Update the key in the provider settings.':
    'הספק דחה את מפתח ה-API. עדכנו את המפתח בהגדרות הספק.',
  'The provider is disabled. Enable it to send requests through it.':
    'הספק מושבת. הפעילו אותו כדי לשלוח בקשות דרכו.',
  'The provider of this model could not be found.':
    'הספק של המודל הזה לא נמצא.',
  'The provider does not allow this model. Add it to the allowed models of the provider.':
    'הספק לא מתיר את המודל הזה. הוסיפו אותו למודלים המותרים של הספק.',
  'The model could not be found.': 'המודל לא נמצא.',
  'The AI data policy of this project does not allow this model.':
    'מדיניות נתוני ה-AI של הפרויקט הזה לא מתירה את המודל הזה.',
  'The connection closed while the answer was streamed. The model still finished, and its tokens are counted.':
    'החיבור נסגר בזמן שהתשובה הוזרמה. המודל בכל זאת סיים, והטוקנים שלו נספרים.',
  'The request of an async generation is larger than 10 MB.':
    'הבקשה של יצירה אסינכרונית גדולה מ-10 MB.',
  'The generation could not be queued, so it never started.':
    'לא ניתן היה להכניס את היצירה לתור, ולכן היא לא התחילה.',
  'The AI service is not available on your plan.':
    'שירות ה-AI אינו זמין בתוכנית שלכם.',

  // AI: create generation, model
  'The models could not be listed. You can still type one.':
    'לא ניתן היה להציג את המודלים. עדיין אפשר להקליד מודל.',
  'No provider of this project lists a text model.':
    'אף ספק בפרויקט הזה לא מציג מודל טקסט.',
  'No provider of this project lists an image model.':
    'אף ספק בפרויקט הזה לא מציג מודל תמונות.',
  'No provider of this project lists a speech model.':
    'אף ספק בפרויקט הזה לא מציג מודל דיבור.',
  'No provider of this project lists a video model.':
    'אף ספק בפרויקט הזה לא מציג מודל וידאו.',
  'The provider "{providerId}" was not found in this project.':
    'הספק "{providerId}" לא נמצא בפרויקט הזה.',
  'This provider is disabled.': 'הספק הזה מושבת.',
  'This model does not generate text.': 'המודל הזה לא יוצר טקסט.',
  'This model does not generate images.': 'המודל הזה לא יוצר תמונות.',
  'This model does not generate speech.': 'המודל הזה לא יוצר דיבור.',
  'This model does not generate videos.': 'המודל הזה לא יוצר סרטונים.',
  'This model is not in the allowed models of the provider.':
    'המודל הזה לא נמצא במודלים המותרים של הספק.',
  'The AI data policy of this project blocks this model: it may keep the data it is sent.':
    'מדיניות נתוני ה-AI של הפרויקט הזה חוסמת את המודל הזה: הוא עשוי לשמור את הנתונים שנשלחים אליו.',
  'The AI data policy of this project blocks this model: it does not run in an allowed region.':
    'מדיניות נתוני ה-AI של הפרויקט הזה חוסמת את המודל הזה: הוא לא רץ באזור מותר.',
  'The AI data policy of this project blocks this model: it may train on the data it is sent.':
    'מדיניות נתוני ה-AI של הפרויקט הזה חוסמת את המודל הזה: הוא עשוי להתאמן על הנתונים שנשלחים אליו.',

  // AI: create generation, text
  'System prompt': 'הנחיית מערכת',
  'How the model should behave': 'איך המודל אמור להתנהג',
  'What to ask the model': 'מה לשאול את המודל',
  'Attach image': 'צירוף תמונה',
  Attach: 'צירוף',
  'Choose a bucket, then pick a PNG, JPEG, WebP or GIF image of up to 5 MB.':
    'בחרו באקט, ואז בחרו תמונת PNG, JPEG, WebP או GIF בגודל של עד 5 MB.',
  'Choose a PNG, JPEG, WebP or GIF image.':
    'בחרו תמונת PNG, JPEG, WebP או GIF.',
  'The image is larger than 5 MB.': 'התמונה גדולה מ-5 MB.',
  'The image could not be read.': 'לא ניתן היה לקרוא את התמונה.',
  'The image could not be read from Storage (HTTP {status}).':
    'לא ניתן היה לקרוא את התמונה מהאחסון (HTTP {status}).',
  'Stream the answer': 'הזרמת התשובה',
  'Show the answer as the model writes it.':
    'הצגת התשובה בזמן שהמודל כותב אותה.',
  'A generation that runs in the background is not streamed.':
    'יצירה שרצה ברקע אינה מוזרמת.',
  'An answer with JSON repairs is not streamed.':
    'תשובה עם תיקוני JSON אינה מוזרמת.',
  'Run in the background': 'הרצה ברקע',
  'The request returns right away and the generation finishes in the background. Only then is the answer kept with the generation.':
    'הבקשה חוזרת מיד והיצירה ממשיכה ברקע. רק במצב הזה התשובה נשמרת יחד עם היצירה.',

  // AI: create generation, image, speech and video
  'Describe the image to make': 'תארו את התמונה שתרצו ליצור',
  'Describe the video to make': 'תארו את הסרטון שתרצו ליצור',
  'What to say': 'מה לומר',
  Instructions: 'הוראות',
  'How to speak, such as the tone or the accent':
    'איך לדבר, למשל הטון או המבטא',
  'Length in seconds': 'אורך בשניות',
  'Save to bucket': 'שמירה בבאקט',
  "The file is saved to this Storage bucket. The bucket's rules apply, such as its allowed file extensions and maximum file size.":
    'הקובץ נשמר בבאקט הזה באחסון. חלים עליו כללי הבאקט, למשל סיומות הקבצים המותרות וגודל הקובץ המרבי.',
  'Create a bucket in Storage': 'יצירת באקט באחסון',
  'No buckets found': 'לא נמצאו באקטים',
  'The request returns right away and the generation finishes in the background. The file is saved when the generation completes.':
    'הבקשה חוזרת מיד והיצירה ממשיכה ברקע. הקובץ נשמר כשהיצירה מסתיימת.',
  'Videos always run in the background. The file is saved to the bucket when the generation completes.':
    'סרטונים תמיד נוצרים ברקע. הקובץ נשמר בבאקט כשהיצירה מסתיימת.',

  // AI: create generation, advanced parameters
  Sampling: 'דגימה',
  'Log probabilities': 'הסתברויות לוגריתמיות',
  Safety: 'בטיחות',
  'Max output tokens': 'מקסימום טוקני פלט',
  Verbosity: 'רמת פירוט',
  'Stop sequences': 'רצפי עצירה',
  'The answer ends before the first stop sequence the model would write.':
    'התשובה מסתיימת לפני רצף העצירה הראשון שהמודל היה כותב.',
  Temperature: 'טמפרטורה',
  'Top P': 'Top P',
  'Top K': 'Top K',
  'Min P': 'Min P',
  'Top A': 'Top A',
  'Frequency penalty': 'קנס תדירות',
  'Presence penalty': 'קנס נוכחות',
  'Repetition penalty': 'קנס חזרה',
  Seed: 'Seed',
  'Reasoning effort': 'מאמץ חשיבה',
  'Max reasoning tokens': 'מקסימום טוקני חשיבה',
  'Set this or the reasoning effort, not both.':
    'הגדירו את הערך הזה או את מאמץ החשיבה, לא את שניהם.',
  'Max repairs': 'מקסימום תיקונים',
  'Extra model calls to fix invalid JSON. Needs a schema or the json format.':
    'קריאות נוספות למודל לתיקון JSON לא תקין. נדרשת סכמה או הפורמט json.',
  'JSON schema': 'סכמת JSON',
  'The answer comes back as JSON that follows the schema.':
    'התשובה חוזרת כ-JSON שתואם לסכמה.',
  'Tools the model may ask to call. Appwrite never runs them.':
    'כלים שהמודל רשאי לבקש להפעיל. Appwrite אף פעם לא מריץ אותם.',
  'Tool choice': 'בחירת כלי',
  'Tool name': 'שם הכלי',
  'The one tool the model must call. Needs tool choice set to required.':
    'הכלי היחיד שהמודל חייב להפעיל. נדרש שבחירת הכלי תהיה required.',
  'Parallel tool calls': 'קריאות מקבילות לכלים',
  'Top log probabilities': 'הסתברויות לוגריתמיות מובילות',
  'Needs log probabilities turned on.':
    'נדרש שההסתברויות הלוגריתמיות יהיו מופעלות.',
  'Safety identifier': 'מזהה בטיחות',
  "ID of the end user the generation is for. The model's provider gets only a hash of it.":
    'מזהה של משתמש הקצה שעבורו נוצרת היצירה. ספק המודל מקבל רק hash שלו.',
  'Not listed as supported by this model':
    'לא מופיע ברשימת הפרמטרים שהמודל הזה תומך בהם',
  'Enter values and press Enter': 'הזינו ערכים והקישו Enter',
  'You can add up to {count} values.': 'אפשר להוסיף עד {count} ערכים.',

  // AI: create generation, validation
  '{min} or more': '\u200E{min} ומעלה',
  '{min} to {max}': '\u200E{min} עד {max}',
  'Enter a whole number of {min} or more.':
    'הזינו מספר שלם שערכו \u200E{min} לפחות.',
  'Enter a number of {min} or more.': 'הזינו מספר שערכו \u200E{min} לפחות.',
  'Enter a whole number between {min} and {max}.':
    'הזינו מספר שלם בין \u200E{min} ל-{max}.',
  'Enter a number between {min} and {max}.':
    'הזינו מספר בין \u200E{min} ל-{max}.',
  'Enter a JSON object.': 'הזינו אובייקט JSON.',
  'Enter valid JSON.': 'הזינו JSON תקין.',
  'Enter a JSON array of objects.': 'הזינו מערך JSON של אובייקטים.',

  // AI: create generation, response
  'Waiting for the model...': 'ממתין למודל...',
  'The model is reasoning...': 'המודל חושב...',
  'The model returned no content.': 'המודל לא החזיר תוכן.',
  'The generation runs in the background. Open its details to see how it ends.':
    'היצירה רצה ברקע. פתחו את הפרטים שלה כדי לראות איך היא מסתיימת.',
  'Stopped. The model still finishes, and the generation is logged as canceled.':
    'נעצר. המודל עדיין מסיים, והיצירה נרשמת כמבוטלת.',

  // AI: generation filters
  'Duration (seconds)': 'משך (שניות)',
  'API key ID': 'מזהה מפתח API',
  'Output length (seconds)': 'אורך הפלט (שניות)',
  'JSON repairs': 'תיקוני JSON',
  'JSON repair status': 'סטטוס תיקון JSON',
  'Time to first token (seconds)': 'זמן עד הטוקן הראשון (שניות)',
  'Image size': 'גודל התמונה',
  'Image quality': 'איכות התמונה',
  'Audio format': 'פורמט שמע',
  'Speech speed': 'מהירות הדיבור',
  'Requested length (seconds)': 'האורך שהתבקש (שניות)',

  // Connect dialog: AI tab
  Tool: 'כלי',
  'Server SDK': 'SDK של שרת',
  'OpenAI-compatible API': 'API תואם OpenAI',
  'Call the AI service from a server SDK or the REST API. Appwrite models work without setup. Models of your own providers are named with the provider ID in front: {code}.':
    'קראו לשירות ה-AI מ-SDK של שרת או מה-REST API. המודלים של Appwrite עובדים בלי הגדרה. לפני שם המודל של ספק משלכם מופיע מזהה הספק: {code}.',
  'SDKs and tools that speak the OpenAI API can call every text model of this project: Appwrite models and the models of your own providers. Their requests are saved as generations and count toward usage like any other.':
    'ערכות SDK וכלים שעובדים עם ה-API של OpenAI יכולים לקרוא לכל מודל טקסט בפרויקט: המודלים של Appwrite והמודלים של הספקים שלכם. הבקשות שלהם נשמרות כיצירות ונספרות בשימוש כמו כל בקשה אחרת.',
  'Base URL': 'כתובת בסיס',
  'Create AI API key': 'יצירת מפתח API ל-AI',
  'The API key needs this scope: {code}.':
    'מפתח ה-API צריך את הרשאת הגישה {code}.',
  'OpenAI-compatible SDKs and tools send the key as: {code}.':
    'ערכות SDK וכלים תואמי OpenAI שולחים את המפתח כך: {code}.',
  'Image, speech and video generations also need: {code}.':
    'יצירות של תמונות, דיבור ווידאו צריכות גם את הרשאת הגישה {code}.',
  'File:': 'קובץ:',
  '{name} docs': 'התיעוד של {name}',

  // AI: tabs
  Generations: 'יצירות',
  'Data policy': 'מדיניות נתונים',
  Guardrails: 'Guardrails',
  Router: 'Router',

  // AI: providers list
  "You don't have permission to add providers.": 'אין לכם הרשאה להוסיף ספקים.',
  "You don't have permission to update providers.":
    'אין לכם הרשאה לעדכן ספקים.',
  "You don't have permission to delete providers.":
    'אין לכם הרשאה למחוק ספקים.',
  'Failed to load providers': 'טעינת הספקים נכשלה',
  'Failed to load provider': 'טעינת הספק נכשלה',
  'Failed to update provider': 'עדכון הספק נכשל',
  'Provider enabled': 'הספק הופעל',
  'Provider disabled': 'הספק הושבת',
  '{count} models allowed': '{count} מודלים מותרים',
  '1 model allowed': 'מודל אחד מותר',
  'Per model': 'לפי מודל',
  'Built in': 'מובנה',
  'Blocked by data policy': 'חסום לפי מדיניות הנתונים',
  'Bring your own key (BYOK)': 'שימוש במפתח משלכם (BYOK)',
  'Appwrite models work out of the box.\nAdd OpenAI, Anthropic, Gemini, OpenRouter or any OpenAI-compatible provider to use your own key.':
    'המודלים של Appwrite עובדים מיד, בלי הגדרות.\nהוסיפו ספק של OpenAI, Anthropic, Gemini, OpenRouter או כל ספק תואם OpenAI כדי להשתמש במפתח שלכם.',
  'this provider': 'הספק הזה',
  'Are you sure you want to delete {name}? Generations that use {models} models will start to fail. This action cannot be undone.':
    'האם אתם בטוחים שברצונכם למחוק את {name}? יצירות שמשתמשות במודלים של {models} יתחילו להיכשל. פעולה זו אינה ניתנת לביטול.',

  // AI: add provider
  'Add a provider to bring your own key (BYOK). Generations sent through it use your key and are billed by the provider, not by Appwrite.':
    'הוסיפו ספק כדי להשתמש במפתח משלכם (BYOK). יצירות שנשלחות דרכו משתמשות במפתח שלכם, והחיוב עליהן מגיע מהספק ולא מ-Appwrite.',
  'Models hosted by Appwrite': 'מודלים שמתארחים ב-Appwrite',
  'GPT and image models': 'מודלי GPT ומודלי תמונות',
  'Claude models': 'מודלי Claude',
  'Google Gemini models': 'מודלי Gemini של Google',
  'Many models, one key': 'הרבה מודלים, מפתח אחד',
  'Any OpenAI-compatible API': 'כל API תואם OpenAI',
  'Add {name} provider': 'הוספת ספק {name}',
  'This ID is reserved by Appwrite. Choose another one.':
    'המזהה הזה שמור ל-Appwrite. בחרו מזהה אחר.',
  'A provider with this ID already exists.': 'כבר קיים ספק עם המזהה הזה.',
  'Models of this provider are called as {model}. The ID cannot be changed later.':
    'למודלים של הספק הזה קוראים בתבנית {model}. לא ניתן לשנות את המזהה בהמשך.',
  'A public HTTPS URL of an OpenAI-compatible API. Appwrite detects and stores its base URL.':
    'כתובת HTTPS ציבורית של API תואם OpenAI. Appwrite מזהה ושומר את כתובת הבסיס שלה.',
  'The key is checked with the provider before it is saved, stored encrypted and never shown again.':
    'המפתח נבדק מול הספק לפני שהוא נשמר, מאוחסן מוצפן ולא מוצג שוב.',
  "The project's AI data policy uses these to decide whether the provider may be called. Leave them as they are unless your contract with the provider says otherwise.":
    'מדיניות נתוני ה-AI של הפרויקט משתמשת בהגדרות האלה כדי לקבוע אם מותר לקרוא לספק. השאירו אותן כמו שהן, אלא אם החוזה שלכם עם הספק קובע אחרת.',
  'Provider created': 'הספק נוצר',
  'Test and allow models': 'בדיקה והגדרת מודלים מותרים',
  'The provider is created and ready to use. Limit its models here, or later in its settings.':
    'הספק נוצר ומוכן לשימוש. אפשר להגביל את המודלים שלו כאן, או מאוחר יותר בהגדרות שלו.',
  'Failed to update allowed models': 'עדכון המודלים המותרים נכשל',

  // AI: connection test
  'Connection test': 'בדיקת חיבור',
  'Connection works. This provider does not list its models.':
    'החיבור תקין. הספק הזה לא מציג את המודלים שלו.',
  'Connection works. No models are available to this key.':
    'החיבור תקין. אין מודלים זמינים למפתח הזה.',
  'Connection works. 1 model available': 'החיבור תקין. מודל אחד זמין',
  'Connection works. {count} models available':
    'החיבור תקין. {count} מודלים זמינים',
  'Update key': 'עדכון המפתח',
  'Test again': 'בדיקה חוזרת',
  'New API key': 'מפתח API חדש',
  'The new key is checked with the provider before it replaces the old one.':
    'המפתח החדש נבדק מול הספק לפני שהוא מחליף את הישן.',

  // AI: provider page, models
  'Switch provider': 'החלפת ספק',
  'Enable this provider to create generations with it.':
    'הפעילו את הספק הזה כדי ליצור איתו יצירות.',
  'This provider does not exist in this project, or it was deleted.':
    'הספק הזה לא קיים בפרויקט הזה, או שהוא נמחק.',
  'Open settings': 'פתיחת ההגדרות',
  'This provider is disabled': 'הספק הזה מושבת',
  'A disabled provider refuses generations and does not list its models.\nEnable it to use its models again.':
    'ספק מושבת דוחה יצירות ואינו מציג את המודלים שלו.\nהפעילו אותו כדי לחזור ולהשתמש במודלים שלו.',
  'Enable provider': 'הפעלת הספק',
  'Failed to load models': 'טעינת המודלים נכשלה',
  'Loading models...': 'טוען מודלים...',
  'No model matches the allowed models': 'אף מודל לא תואם למודלים המותרים',
  'None of the models the provider lists matches its allowed models.\nA model that the allowed models name exactly can still be used.':
    'אף אחד מהמודלים שהספק מציג לא תואם למודלים המותרים שלו.\nעדיין אפשר להשתמש במודל שרשימת המודלים המותרים מציינת בשמו המדויק.',
  'This provider does not list its models': 'הספק הזה לא מציג את המודלים שלו',
  'Any model name can still be used in a generation, after the provider ID and a slash.':
    'עדיין אפשר להשתמש בכל שם מודל ביצירה, אחרי מזהה הספק ולוכסן.',
  'Every model of this provider can be called.':
    'אפשר לקרוא לכל מודל של הספק הזה.',
  'Only models matching the 1 allowed pattern can be called.':
    'אפשר לקרוא רק למודלים שתואמים לתבנית המותרת האחת.',
  'Only models matching the {count} allowed patterns can be called.':
    'אפשר לקרוא רק למודלים שתואמים ל-{count} התבניות המותרות.',
  'Their data terms are the ones set for the provider.':
    'תנאי הנתונים שלהם הם אלה שהוגדרו לספק.',
  Context: 'הקשר',
  'Max output': 'פלט מרבי',
  '{count} parameters supported': '{count} פרמטרים נתמכים',
  '1 parameter supported': 'פרמטר אחד נתמך',
  "The project's AI data policy blocks this model.":
    'מדיניות נתוני ה-AI של הפרויקט חוסמת את המודל הזה.',

  // AI: model details
  'Details of the model and how to call it': 'פרטי המודל ואיך לקרוא לו',
  'Context window': 'חלון הקשר',
  '{count} tokens': '{count} טוקנים',
  'Supported parameters': 'פרמטרים נתמכים',
  'Supported parameter': 'פרמטר נתמך',
  'For your own providers Appwrite only knows the two parameters every model takes. Others are passed on, and the provider decides.':
    'עבור ספקים משלכם, Appwrite מכיר רק את שני הפרמטרים שכל מודל מקבל. שאר הפרמטרים מועברים הלאה, והספק מחליט.',
  Example: 'דוגמה',

  // AI: provider settings
  'Shown in the Console wherever the provider is listed. Generations keep naming it by its ID.':
    'מוצג ב-Console בכל מקום שבו הספק מופיע. יצירות ממשיכות לציין אותו לפי המזהה שלו.',
  'Provider name updated': 'שם הספק עודכן',
  'A disabled provider refuses generations and does not list its models.':
    'ספק מושבת דוחה יצירות ואינו מציג את המודלים שלו.',
  'The key is stored encrypted and never shown again. Only its first and last characters are kept to tell keys apart.':
    'המפתח נשמר מוצפן ולא מוצג שוב. רק התווים הראשונים והאחרונים שלו נשמרים כדי להבדיל בין מפתחות.',
  'API key updated': 'מפתח ה-API עודכן',
  'Current key': 'המפתח הנוכחי',
  'Replace key': 'החלפת מפתח',
  "The base URL of the provider's OpenAI-compatible API, as Appwrite detected it.":
    'כתובת הבסיס של ה-API תואם OpenAI של הספק, כפי ש-Appwrite זיהה אותה.',
  'It must be a public HTTPS URL. A new one is checked with the stored key, and its base URL is detected again.':
    'חייבת להיות כתובת HTTPS ציבורית. כתובת חדשה נבדקת עם המפתח השמור, וכתובת הבסיס שלה מזוהה מחדש.',
  'Endpoint updated': 'ה-Endpoint עודכן',
  'Provider ID, type, and timestamps.': 'מזהה הספק, הסוג וחותמות הזמן.',
  'The provider and its API key will be permanently deleted. Generations that use {models} models will start to fail.':
    'הספק ומפתח ה-API שלו יימחקו לצמיתות. יצירות שמשתמשות במודלים של {models} יתחילו להיכשל.',

  // AI: allowed models
  'Allowed models': 'מודלים מותרים',
  'Limit which models of this provider can be called. Generations for any other model are refused.':
    'הגבילו לאילו מודלים של הספק הזה אפשר לקרוא. יצירות עם כל מודל אחר נדחות.',
  'Allowed models updated': 'המודלים המותרים עודכנו',
  'Type a model name or pattern and press Enter':
    'הקלידו שם מודל או תבנית והקישו Enter',
  'A provider can allow at most {count} models.':
    'ספק יכול להתיר עד {count} מודלים.',
  'An empty list allows every model. Use * for any characters, for example {example}.':
    'רשימה ריקה מתירה כל מודל. השתמשו ב-* עבור תווים כלשהם, למשל {example}.',
  "Add from the provider's models": 'הוספה מתוך המודלים של הספק',
  '{count} models allowed now': '{count} מודלים מותרים כרגע',
  '1 model allowed now': 'מודל אחד מותר כרגע',
  '1 model offered': 'מודל אחד מוצע',
  '{count} models offered': '{count} מודלים מוצעים',
  'Select a model to add': 'בחרו מודל להוספה',
  'No models match this search': 'אין מודלים שתואמים לחיפוש הזה',
  'Every listed model is already added': 'כל המודלים ברשימה כבר נוספו',
  'Showing {shown} of {total} matching models':
    'מוצגים {shown} מתוך {total} מודלים תואמים',
  'Showing {shown} of {total} models': 'מוצגים {shown} מתוך {total} מודלים',
  'Enable the provider to pick from the models it lists.':
    'הפעילו את הספק כדי לבחור מתוך המודלים שהוא מציג.',
  "The provider's models could not be listed. Type model names to add them.":
    'לא ניתן היה להציג את המודלים של הספק. הקלידו שמות מודלים כדי להוסיף אותם.',
  'Suggestions list only the models allowed now. Type any other model name to add it.':
    'ההצעות כוללות רק את המודלים שמותרים כרגע. הקלידו כל שם מודל אחר כדי להוסיף אותו.',
  'This provider does not list its models. Type model names to add them.':
    'הספק הזה לא מציג את המודלים שלו. הקלידו שמות מודלים כדי להוסיף אותם.',

  // AI: data terms of a provider or a model
  'Data terms': 'תנאי נתונים',
  "What your contract with this provider says about the data it is sent. Its models inherit these terms, and the project's AI data policy is checked against them.":
    'מה שהחוזה שלכם עם הספק הזה קובע לגבי הנתונים שנשלחים אליו. המודלים שלו יורשים את התנאים האלה, ומדיניות נתוני ה-AI של הפרויקט נבדקת מולם.',
  'Data terms updated': 'תנאי הנתונים עודכנו',
  "The project's AI data policy blocks a provider with these terms.":
    'מדיניות נתוני ה-AI של הפרויקט חוסמת ספק עם התנאים האלה.',
  'Provider may keep request data': 'הספק רשאי לשמור נתוני בקשות',
  'Turn off only when your contract guarantees that no request data is kept.':
    'כבו רק אם החוזה שלכם מבטיח שנתוני בקשות אינם נשמרים.',
  'Provider may train on request data': 'הספק רשאי להתאמן על נתוני בקשות',
  'Turn off only when your contract excludes training on your data.':
    'כבו רק אם החוזה שלכם שולל אימון על הנתונים שלכם.',
  'Not declared': 'לא הוצהר',
  'Where the provider processes requests, under your contract.':
    'המקום שבו הספק מעבד בקשות, לפי החוזה שלכם.',
  'Keeps data': 'שומר נתונים',
  'No retention': 'ללא שמירה',
  'May train on data': 'עשוי להתאמן על נתונים',
  'No training': 'ללא אימון',
  'Region not declared': 'לא הוצהר אזור',

  // AI: data policy
  'Data policy updated': 'מדיניות הנתונים עודכנה',
  'Failed to load your plan': 'טעינת התוכנית שלכם נכשלה',
  'Failed to load the data policy': 'טעינת מדיניות הנתונים נכשלה',
  "You don't have permission to update the data policy.":
    'אין לכם הרשאה לעדכן את מדיניות הנתונים.',
  'The data policy decides which models the generations of this project may use, by what each model or provider declares about the data it is sent. It covers Appwrite models and your own providers. A blocked model answers with this error before anything is sent: {code}.':
    'מדיניות הנתונים קובעת באילו מודלים היצירות של הפרויקט הזה רשאיות להשתמש, לפי מה שכל מודל או ספק מצהיר לגבי הנתונים שנשלחים אליו. היא חלה על המודלים של Appwrite ועל הספקים שלכם. מודל חסום מחזיר את השגיאה {code} לפני שמשהו נשלח.',
  'Data retention': 'שמירת נתונים',
  'Model training': 'אימון מודלים',
  'Decide whether generations may use models that keep requests and answers after the request ends.':
    'קבעו אם יצירות רשאיות להשתמש במודלים ששומרים בקשות ותשובות אחרי שהבקשה מסתיימת.',
  'Allow models that keep request data': 'התרת מודלים ששומרים נתוני בקשות',
  'Decide whether generations may use models that may train on the data they are sent.':
    'קבעו אם יצירות רשאיות להשתמש במודלים שעשויים להתאמן על הנתונים שנשלחים אליהם.',
  'Allow models that may train on request data':
    'התרת מודלים שעשויים להתאמן על נתוני בקשות',
  'Limit generations to models that run in the regions you check. With every region checked, any model may be used.':
    'הגבילו את היצירות למודלים שרצים באזורים שתסמנו. כשכל האזורים מסומנים, אפשר להשתמש בכל מודל.',
  'At least one region must stay allowed': 'לפחות אזור אחד חייב להישאר מותר',
  'Models that do not declare a region are allowed only while every region is checked.':
    'מודלים שלא מצהירים על אזור מותרים רק כשכל האזורים מסומנים.',

  // AI: regions
  'European Union': 'האיחוד האירופי',
  'United States': 'ארצות הברית',
  'United Kingdom': 'בריטניה',
  Canada: 'קנדה',
  Australia: 'אוסטרליה',
  Japan: 'יפן',
  Singapore: 'סינגפור',
  India: 'הודו',

  // AI: guardrails
  'Create guardrail': 'יצירת Guardrail',
  'Update guardrail': 'עדכון Guardrail',
  'Delete guardrail': 'מחיקת Guardrail',
  'Add guardrail': 'הוספת Guardrail',
  'Guardrail ID': 'מזהה Guardrail',
  'No guardrails yet': 'עדיין אין Guardrails',
  'Guardrails flag, redact or block secrets, personal data, patterns and words in text generations.\nCreate one, then add it to the API keys, functions and sites it should check.':
    'Guardrails מסמנים, מסתירים או חוסמים סודות, מידע אישי, תבניות ומילים ביצירות טקסט.\nצרו אחד והוסיפו אותו למפתחות ה-API, לפונקציות ולאתרים שהוא צריך לבדוק.',
  'A guardrail checks text generations of the API keys, functions and sites you add it to.':
    'Guardrail בודק יצירות טקסט של מפתחות ה-API, הפונקציות והאתרים שאליהם הוספתם אותו.',
  'Guardrail created. Add it to an API key, function or site to use it.':
    'ה-Guardrail נוצר. כדי להשתמש בו, הוסיפו אותו למפתח API, לפונקציה או לאתר.',
  'Guardrail updated': 'ה-Guardrail עודכן',
  'Guardrails updated': 'ה-Guardrails עודכנו',
  'Guardrail deleted': 'ה-Guardrail נמחק',
  'Failed to create guardrail': 'יצירת ה-Guardrail נכשלה',
  'Failed to update guardrail': 'עדכון ה-Guardrail נכשל',
  'Failed to update guardrails': 'עדכון ה-Guardrails נכשל',
  'Failed to delete guardrail': 'מחיקת ה-Guardrail נכשלה',
  'Failed to load guardrails': 'טעינת ה-Guardrails נכשלה',
  'Loading guardrails...': 'טוען Guardrails...',
  "You don't have permission to create guardrails.":
    'אין לכם הרשאה ליצור Guardrails.',
  "You don't have permission to update guardrails.":
    'אין לכם הרשאה לעדכן Guardrails.',
  'A project can have up to {count} guardrails.':
    'בפרויקט יכולים להיות עד {count} Guardrails.',
  'A guardrail with this ID already exists.':
    'כבר קיים Guardrail עם המזהה הזה.',
  'Are you sure you want to delete {name}? It is taken off every API key, function and site that uses it, and their requests are no longer checked by it. This action cannot be undone.':
    'למחוק את {name}? הוא יוסר מכל מפתח API, פונקציה ואתר שמשתמשים בו, ולא יבדוק עוד את הבקשות שלהם. אי אפשר לבטל את הפעולה.',
  'Looks for': 'מה מחפשים',
  'What it checks': 'מה נבדק',
  'Keys, tokens and passwords': 'מפתחות, טוקנים וסיסמאות',
  'Input and output': 'קלט ופלט',
  Secrets: 'סודות',
  Words: 'מילים',
  Patterns: 'תבניות',
  'Finds API keys and tokens of popular services, JWTs, private keys and passwords in URLs.':
    'מאתר מפתחות API וטוקנים של שירותים נפוצים, JWT, מפתחות פרטיים וסיסמאות בכתובות URL.',
  'Finds personal data (PII) by its shape, such as emails and card numbers.':
    'מאתר מידע אישי (PII) לפי המבנה שלו, למשל כתובות אימייל ומספרי כרטיסים.',
  'Finds what your regular expressions match.':
    'מאתר כל מה שתואם לביטויים הרגולריים שלכם.',
  'Finds the words and phrases you list, whole and in any case.':
    'מאתר את המילים והביטויים שברשימה, כמילים שלמות ובלי תלות באותיות גדולות או קטנות.',
  'When it finds something': 'כשיש ממצא',
  Flag: 'סימון',
  'Only reports it. The request goes through unchanged.':
    'רק מדווח על הממצא. הבקשה ממשיכה ללא שינוי.',
  Redact: 'הסתרה',
  'Replaces it with [REDACTED]. The request goes through.':
    'מחליף את הממצא ב-[REDACTED]. הבקשה ממשיכה.',
  'Replaces it with a placeholder such as [EMAIL_1]. Input values are put back in the answer.':
    'מחליף את הממצא במציין כמו [EMAIL_1]. ערכים מהקלט מוחזרים בתשובה.',
  'Refuses the request, or returns the answer without its text.':
    'דוחה את הבקשה, או מחזיר את התשובה בלי הטקסט שלה.',
  'The messages, before they reach the model.':
    'ההודעות, לפני שהן מגיעות למודל.',
  'The answer, before it is returned.': 'התשובה, לפני שהיא מוחזרת.',
  'Streamed requests will fail: a stream sends the answer before it can be checked. To keep them working, use Flag or check the input only.':
    'בקשות בסטרימינג ייכשלו: התשובה נשלחת לפני שאפשר לבדוק אותה. כדי שימשיכו לעבוד, בחרו בסימון או בדקו רק את הקלט.',
  'Personal data to find': 'המידע האישי לאיתור',
  'Card numbers, IBANs and other values with a checksum are found only when it is correct.':
    'מספרי כרטיסים, מספרי IBAN וערכים אחרים עם ספרת ביקורת מאותרים רק כשהיא נכונה.',
  'Card number': 'מספר כרטיס',
  IBAN: 'IBAN',
  'Bank account': 'חשבון בנק',
  'National ID': 'מספר זהות',
  'Passport number': 'מספר דרכון',
  'Date of birth': 'תאריך לידה',
  'PCRE regular expressions, such as {example}. Case-sensitive, unless a pattern starts with {flag}.':
    'ביטויים רגולריים בתחביר PCRE, למשל {example}. יש הבחנה בין אותיות גדולות לקטנות, אלא אם התבנית מתחילה ב-{flag}.',
  'Each entry can have spaces, such as a company name.':
    'כל ערך יכול לכלול רווחים, למשל שם של חברה.',
  'Type a pattern and press Enter': 'הקלידו תבנית והקישו Enter',
  'Type a word or phrase and press Enter': 'הקלידו מילה או ביטוי והקישו Enter',
  'You can add at most {count}.': 'אפשר להוסיף עד {count}.',
  'This project has no guardrails yet.': 'עדיין אין Guardrails בפרויקט הזה.',
  'Search guardrails...': 'חיפוש Guardrails...',
  'Every guardrail is already added': 'כל ה-Guardrails כבר נוספו',
  'No guardrails match this search': 'אין Guardrails שתואמים לחיפוש הזה',
  'They run from top to bottom, and the first that blocks ends the request.':
    'הם פועלים מלמעלה למטה, והראשון שחוסם עוצר את הבקשה.',
  'Choose the AI guardrails that check the text this function sends to a model and gets back, with the API key generated for every execution.':
    'בחרו אילו Guardrails של AI יבדקו את הטקסט שהפונקציה הזו שולחת למודל ומקבלת ממנו, עם מפתח ה-API שנוצר לכל הרצה.',
  'Choose the AI guardrails that check the text this site sends to a model and gets back, with the API key generated for every build and SSR execution.':
    'בחרו אילו Guardrails של AI יבדקו את הטקסט שהאתר הזה שולח למודל ומקבל ממנו, עם מפתח ה-API שנוצר לכל Build ולכל הרצת SSR.',
  'They check the text this API key sends to an AI model and gets back.':
    'הם בודקים את הטקסט שמפתח ה-API הזה שולח למודל AI ומקבל ממנו.',
  'Triggered guardrails': 'Guardrails שהופעלו',
  'A guardrail blocked the messages, so nothing was sent to the model.':
    'Guardrail חסם את ההודעות, ולכן דבר לא נשלח למודל.',

  // AI: links between its pages and the rest of the project
  'View generations': 'הצגת יצירות',
  'Manage guardrails': 'ניהול Guardrails',
  'Open guardrail': 'פתיחת ה-Guardrail',
  'Open provider settings': 'פתיחת הגדרות הספק',
  'Open data policy': 'פתיחת מדיניות הנתונים',
  'Used by': 'בשימוש אצל',
  'No API key, function or site uses this guardrail.':
    'אף מפתח API, פונקציה או אתר לא משתמשים ב-Guardrail הזה.',
  'It is used by {list}.': 'משתמשים בו: {list}.',
  '1 API key': 'מפתח API אחד',
  '{count} API keys': '{count} מפתחות API',
  '1 function': 'פונקציה אחת',
  '{count} functions': '{count} פונקציות',
  '1 site': 'אתר אחד',
  '{count} sites': '{count} אתרים',

  // AI: coming soon (router)
  'One model name that picks the real model for each request, by price, latency or your own order, and falls back to the next one when a provider fails.':
    'שם מודל אחד שבוחר את המודל בפועל לכל בקשה, לפי מחיר, זמן תגובה או סדר שקבעתם, ועובר למודל הבא כשספק נכשל.',
  'The router is coming soon': 'ה-Router יגיע בקרוב',
  'Get notified when a router can be added to your project.':
    'קבלו התראה כשאפשר יהיה להוסיף Router לפרויקט שלכם.',
  "You'll be notified when the router is available.":
    'נודיע לכם כשה-Router יהיה זמין.',
  "You'll no longer be notified about the router.":
    'לא תקבלו עוד התראות על ה-Router.',
}
