# Security

## Reporting a vulnerability

Please report security problems privately through
[GitHub's private vulnerability reporting](https://github.com/kele-dev/mandor-dev/security/advisories/new),
not in a public issue. Include the Mandor version, your operating system and the steps
to reproduce.

## Supported versions

Only the latest release gets fixes.

## What Mandor guards

- Mandor never reads, copies, stores or proxies a worker CLI's login. It only checks
  whether a login file exists, by path.
- API keys saved in the desktop app live in Windows Credential Manager and are passed only
  to the worker that needs them. The window never shows a stored key.
- Workers run with a cleared environment, and Mandor stops their whole process tree when a
  task is cancelled or times out.

A way to get around any of these counts as a vulnerability.
