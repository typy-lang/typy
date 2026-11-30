# ADR-0174: Serve the documentation and the packages from subdomains

## Status

Accepted

## Date

2026-11-30

## Context

The documentation is served at <https://typy-lang.org>, one GitHub Pages
site built from each release (DOC-05, ADR-0050). TyPy 1.0 adds a landing
page for the project, a one-line installer at
<https://typy-lang.org/install.sh> (CLI-40), and packages: the release
archives with their checksums, signatures and bills of materials, and apt
and dnf repositories. The documentation, the packages and the landing page
change at different times and are built by different jobs, and the
documentation's page addresses are already linked from elsewhere.

## Options considered

1. **Subdomains.** <https://typy-lang.org> is the landing page,
   <https://docs.typy-lang.org> the documentation and
   <https://packages.typy-lang.org> the packages, each its own site, built
   and deployed alone. The old page addresses redirect to the same page
   on <https://docs.typy-lang.org>.
2. **Paths on one domain.** `/docs/` and `/packages/` on one site. One
   deployment holds all three, so publishing a package rebuilds the
   documentation, and the apt and dnf repositories live beside the pages.

## Decision

Option 1, chosen by the project on 2026-11-30, built for 1.0 (DOC-06,
CLI-41).

## Consequences

- Each site has its own deployment and its own cache rules; the packages
  site can serve the apt and dnf repositories as static files.
- Every documentation address of the 0.x releases keeps working through a
  redirect, and the release workflow checks the redirects (DOC-06).
- `curl -fsSL https://typy-lang.org/install.sh | sh` keeps working: `-L`
  follows the redirect to the packages site (CLI-40, CLI-41).
- GitHub Pages gives one custom domain to a repository, and signed apt and
  dnf repositories need a signing key the project does not keep today
  (NFR-26); OI-61 settles the hosts and the signing before 1.0.

## Related requirements

DOC-05, DOC-06, CLI-40, CLI-41, NFR-25, NFR-26, OI-61, ADR-0050.
