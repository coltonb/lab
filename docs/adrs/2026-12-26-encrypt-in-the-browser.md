# Encrypt secrets in a browser page on GitHub Pages

Status: accepted

## Context

The [secrets plan](2026-12-25-encrypted-secrets-plan.md) encrypts with a script
on the owner's computer. The owner works from a phone.

## Decision

A static page, `apps/github-pages`, encrypts to `deploy/age.recipient` in the browser
with [typage](https://github.com/FiloSottile/typage), the age library for
JavaScript. GitHub Pages serves it, so it works while the VMs are down and
nothing under `deploy/` can change it. The owner passes the ciphertext on to be
committed.

Publishing can require the owner's approval.

## Alternatives

- **A workflow that takes the value from a GitHub secret:** GitHub would see
  every value, and each one means adding and then removing a secret.
- **An app on the VMs:** down when a VM is, and a change under `deploy/` could
  alter it without approval.
- **An age app on the phone:** which ones handle post-quantum keys depends on the
  phone, and none was tried.

## Consequences

- Nothing to abuse: the page stores and sends nothing, and anyone could already
  encrypt to the public key.
- **Whoever can publish the page can steal what is typed into it**, including
  through a dependency. Approval on the `github-pages` environment and review are
  what stand against that.
- The key is not compared with a copy kept outside the repo, as the secrets plan
  asked. Anyone who can swap `deploy/age.recipient` can change the page too.
- Other Pages sites of the same account share its origin.
