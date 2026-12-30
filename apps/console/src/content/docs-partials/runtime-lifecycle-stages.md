Each stage is counted from the version's end-of-life date, as published by its language project. The [release policy](/docs/apis/release-policy#runtime-languages) links to each project's schedule. Versions that were past their end of life when the [runtime policy](/docs/apis/release-policy#runtime-versioning) took effect, or reached it within six months, are counted from their end of life or from the date Appwrite announces their retirement, whichever is later. Either way, you get at least 2 months before a version is frozen.

{% table %}
* Stage {% width=120 %}
* When {% width=160 %}
* What changes
---
* Supported
* Until EOL
* You can create functions and sites on it, switch to it, and deploy. Appwrite rebuilds the image regularly with security fixes.
---
* Deprecated
* At EOL
* You can't pick it for a new function or site, or switch an existing one to it. Functions and sites already on it keep building, deploying, and running as before.
---
* Frozen
* 2 months after EOL
* New builds fail, whether they come from an upload, a Git push, or a redeploy. Your active deployment keeps serving traffic, and you can still activate an older deployment, because activating doesn't build.
---
* Migrated
* 4 months after EOL
* Appwrite switches every function and site still on the version to a supported version of the same language and rebuilds the active deployment.
---
* Removed
* After migration
* The version is no longer available on Appwrite Cloud.
{% /table %}

For example, a version that reaches its end of life on October 31, 2027 is deprecated in October 2027, stops accepting builds in December 2027, and is migrated in February 2028. If a language project extends support for a version, its stages move later with it.
