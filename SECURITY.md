# Security

## Reporting

Please do not open a public issue for a security problem. Use a GitHub private vulnerability report on this repository (Security > Advisories > Report a vulnerability). Include what you did, what you expected, and what happened. If you cannot use GitHub advisories, contact the repository owner through their GitHub profile.

## What to expect

We will acknowledge the report, work on a fix, and credit you if you want to be named. Please give us time before writing about the problem in public.

## What this app stores

- Printer access codes and Bambu Cloud tokens go to the operating system keychain when it is available. If it is not, they fall back to a file that is mode `0600` on Unix, and the app says so.
- The cloud password is sent only for the sign-in request and is not written to disk.
- LAN MQTT does not verify the printer certificate, because Bambu printers present a self-signed certificate that is not valid for their IP. Cloud MQTT keeps normal certificate checks.
- Do not commit access codes, tokens, certificates, or `.env` files. History should stay free of them.

## Scope

Reports about the MySlicer code in this repository are in scope. Reports about Bambu Lab's cloud, or about OrcaSlicer itself, should go to those projects as well when the bug is in their code.
