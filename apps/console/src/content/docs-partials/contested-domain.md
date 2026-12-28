A domain belongs to one project at a time. If another project tries to add a domain that your project has added but not verified yet, Appwrite asks for a `TXT` record that proves who owns the domain:

- **Your project added the domain first.** Its DNS records show a required `TXT` record named `_appwrite.<domain>` with your project ID as the value. Add it at your DNS provider. Until it is found, the domain does not verify on its `CNAME`, `A`, or `AAAA` record alone.
- **Another project added the domain first.** Adding the domain returns an error that asks for a `TXT` record named `_appwrite.<domain>` with your project ID as the value. Add it at your DNS provider, then add the domain again to move it to your project.

Appwrite checks a domain automatically for 3 days after it is added. If the domain was added more than 3 days ago, add the `TXT` record, then click **Verify** (or **Retry**) on the domain to check it again.

A verified domain is never asked for the `TXT` record, and its certificate renews without it.

A domain that was already issued a certificate keeps serving your project while the `TXT` record is missing. A domain that never was stops serving until the record is found.
