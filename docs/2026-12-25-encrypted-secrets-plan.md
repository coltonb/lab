# Encrypted secrets in git: plan

Status: proposed, not implemented. Nothing on the VMs or in CI has changed.

Secrets for `lab` and `lab-micro` move into this repo as
[age](https://github.com/FiloSottile/age) ciphertext, encrypted to a
post-quantum key that exists only on the box that uses them. The repo is public,
so the ciphertext has to resist being copied now and decrypted later.

## What this does and does not give you

- **Claude can add and rotate the files, but not read existing values.** Claude
  holds no private key.
- **For secrets someone else issues, such as the Discord token, you encrypt
  them.** Whoever encrypts sees the plaintext. Claude writes the tooling and the
  compose change; you run one command locally.
- **Random secrets can be generated straight into `age`** without being printed.
  If Claude runs that command, not seeing the value is a habit, not a guarantee:
  it passes through Claude's machine.
- **The guarantee is only as strong as review of `main`.** Claude writes code
  that runs with these secrets, and root on a box can read its private key. The
  ruleset requires a pull request with **0 approvals** and auto-merge is
  allowed, so any credential with write access can merge. See
  [open questions](#open-questions).
- **Public forever:** variable names, app names, value lengths (ciphertext size
  grows byte for byte) and when each was rotated.
- **No proof of origin.** The recipient is public, so anyone can make a valid
  ciphertext. Who put it there is only what the merge history says.

## Risks

**Git history.** Today a bad merge to `main` is already root on both VMs. Under
this plan it can also copy a box's private key, which opens every value ever
encrypted to that box, including rotated and deleted ones. Separate keys per box
limit this to one box's history. Re-encrypting does not help, because the old
ciphertext stays in clones and forks. **The fix is to revoke the credentials.**
If a box key may have leaked, make a new key and reissue every secret that box
ever had.

**A swapped recipient.** A merged change to a box's `age.recipient` would make
you encrypt your next secret to someone else's key. The encrypt script must
compare it with a hash you keep outside the repo, and refuse if they differ.

The key also sits on the boot volume, so whoever controls the OCI tenancy can
get it.

## Design

### Tool: plain age, not SOPS

Tested with released binaries:

| Check | Result |
| --- | --- |
| age 1.3.1 and 1.4.0, one hybrid and one X25519 recipient | refused: `can't mix post-quantum and classic recipients` |
| age 1.4.0, X25519 recipient only | succeeds with a warning |
| SOPS 3.13.3, one hybrid and one X25519 recipient | **succeeds**, and the X25519 key alone decrypts |
| `age-keygen` with no flags | 1.3.x makes an X25519 key, 1.4.0 a hybrid one |
| Ubuntu 24.04's `age` (1.1.1) | cannot use a hybrid key |

Use **age 1.4.0** and pass `age-keygen -pq` anyway. A hybrid file has one
`mlkem768x25519` header line per recipient.

The VMs cannot use apt for this. Install the release binary with a pinned
checksum. These are the SHA-256 sums of the tarballs as downloaded on
2026-12-25; they were **not** checked against the release's Sigsum proofs, so do
that before pinning them.

```
63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd  age-v1.4.0-linux-amd64.tar.gz
2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436  age-v1.4.0-linux-arm64.tar.gz
```

### Layout: one file per variable

```
deploy/hosts/lab/age.recipient                         public key of this box
deploy/hosts/lab/secrets/adonis/DISCORD_TOKEN.age      one value, binary age
/etc/lab/age.key                                       on the box only, root 0400
/etc/lab/env/adonis.env                                assembled on the box, root 0600
```

Each variable rotates on its own, and a diff shows which one changed. The files
are inside `deploy/hosts/<box>/`, so changing one changes the `apps` tree hash.
A ciphertext for one box cannot be decrypted on the other.

The compose file reads the assembled file literally:

```yaml
    env_file:
      - path: /etc/lab/env/adonis.env
        format: raw       # no $ interpolation, no quote or comment parsing
        required: false   # a missing file must not break the whole project
```

- `format: raw` is needed. Without it `ab$cd` arrives as `ab`. It works in
  Compose 2.40.3 (the current Ubuntu 24.04 package) and fails to load in 2.24.6.
  Check `docker compose version` on both boxes first.
- Without `required: false`, one missing file stops every app on the box. With
  it, the app starts without the variable, so each app must exit when a secret
  is missing. adonis does.
- `up -d` recreated the container after only the env file's contents changed, on
  2.40.3 and 5.8.1. (`config --hash` on 2.40.3 does not change, so don't use it
  to detect this.)

### Decrypting

For each `secrets/<app>/` directory:

1. Under `umask 077`, decrypt each file to a temp file next to the destination.
2. Require: a regular file and not a symlink, a name matching
   `[A-Z_][A-Z0-9_]*`, `age` exit status 0, and a non-empty single line with no
   NUL or CR.
3. `mv` the finished env file into place.

Any failure keeps the last good file for that app, and the run carries on to the
other apps and to `compose up`. It then reports failure, so the `apps` hash is
not recorded and the next run retries. **Always check the exit status:** on a
truncated file `age` wrote 131072 bytes of partial plaintext and then exited 1.

Build each env file from the files present now, so a deleted variable goes away.
Delete `/etc/lab/env/<app>.env` when its directory is gone.

"Last good" covers files that cannot be decrypted. A wrong value that decrypts
replaces the running container, which then fails its healthcheck; nothing rolls
it back. In a test with an unhealthy app beside a healthy one, `up --wait` still
applied the healthy one's change and exited 1.

### Keys, missing keys and rebuilds

`install.sh` creates `/etc/lab/age.key` with `age-keygen -pq` if it does not
exist, and never overwrites it. You read the public half over SSH with
`sudo age-keygen -y /etc/lab/age.key` and commit it as `age.recipient`.

Before decrypting, the poller checks that the key exists and that its public
half matches the committed `age.recipient`. If not, it changes no env file,
fails the run and alerts.

There is no backup of a box key. After a rebuild or a lost key:

1. `install.sh` makes a new key. The tunnel deploys as usual; apps with secrets
   fail until step 3.
2. Commit the new recipient.
3. Re-encrypt every secret for that box, from your password manager or by
   reissuing it.

So keep each externally issued value in a password manager, or be ready to
reissue it.

### Adding and rotating

A small `deploy/secret.sh` does the encryption, so no value reaches a command
line, shell history or the terminal. It needs age 1.3 or later on your machine.

```sh
deploy/secret.sh set lab adonis DISCORD_TOKEN         # you: prompts without echo
deploy/secret.sh generate lab myapp SESSION_KEY       # anyone: random, never printed
```

Inside, `set` is `read -rs` then `printf %s "$v" | age -R <recipient> -o <file>`.

To rotate:

1. Issue the new credential.
2. Encrypt it and merge.
3. Run `sudo systemctl start lab-deploy` or wait, then confirm the app is
   healthy.
4. Revoke the old one.

Some services allow only one token at a time. Resetting a Discord bot token
should invalidate the old one at once (not tested here), so expect the bot to be
down from the reset until the deploy.

**Roll forward. Don't revert a rotation:** reverting brings back the old, likely
revoked value.

## Rollout

The running poller updates itself and then carries on **with the old code**.
Tested against the real script: one commit that changed both the poller and an
app part applied the app part with the old logic, recorded its hash, and never
ran the new code. So:

**Step 1: the poller, with no ciphertext.**

- Add a format number to what the poller records (`<tree> format=2`), so the new
  code re-applies every part once, even if the old code recorded it. Tested: the
  second run re-applied all three.
- `install.sh` installs age and creates the key **before** it installs the new
  poller.
- Merge, then confirm on both boxes: `age --version`, the key exists,
  `docker compose version` is new enough, and `/var/lib/lab-deploy/apps` ends in
  `format=2`.
- Set up alerting and check that a forced failure reaches you.

**Step 2: ciphertext.**

1. Commit both recipients.
2. Add the CI checks and `secret.sh`.
3. Reset the Discord token, encrypt it, and point adonis at
   `/etc/lab/env/adonis.env`. The old value has been in a plaintext file, so
   start the new scheme with a new one.
4. Once adonis is healthy, delete `/etc/lab/adonis.env`.
5. Update the "Secrets" section of [deploy/README.md](../deploy/README.md).

`lab-micro` has no app secrets today, so it can wait for a real one.

## Alerting

A failed run shows only in `systemctl status` and the journal. Use an outside
dead-man's switch, one check per box, for example healthchecks.io:

- Each run pings the check when it succeeds and its `/fail` URL when it does not.
- No ping for an hour also alerts, which covers a box that is down, a stopped
  timer and a poller too broken to report.
- Each run also fails if any container in `lab-apps` or `lab-tunnel` is
  unhealthy. Otherwise a secret revoked later goes unnoticed, because an
  unchanged part is not re-applied.
- Keep the ping URL in `/etc/lab/heartbeat-url`, placed by hand, so that alerts
  do not depend on decryption working.

## Catching plaintext

CI runs after the push, and the repo is public, so **anything CI catches is
already leaked: revoke it.** It only stops the mistake from being merged and
forgotten.

- GitHub push protection is on for this repo and lists Discord bot tokens. It
  runs before the push lands, but does not recognize random secrets.
- Add `*.env` to `.gitignore`. Today `.env` is ignored and `adonis.env` is not.
- Add the CI checks below. A pull request can edit them, so they guard against
  accidents, not against an attacker.

## Not covered: the tunnel token

The Cloudflare tunnel token stays as it is, in `/etc/cloudflared/token`.
Terraform creates it, it is already in state and instance metadata, and it is
what lets you reach a box to fix this scheme.

## Changes to `deploy/agent/lab-deploy.sh`

1. Record `<tree> format=2` instead of the bare tree hash.
2. Add `assemble_env <dir> <out> <key>` (sketch below).
3. In `apply_apps`, before `compose`: check the key against
   `hosts/$host/age.recipient`, assemble each app, remove env files with no
   directory, and remember any failure. Still run `compose up`, then return
   non-zero if anything failed. `set -e` is off in this function, so check every
   step.
4. In `main`, check container health, then ping the heartbeat URL or its `/fail`.
5. Add overrides such as `LAB_KEY_FILE` and `LAB_ENV_DIR` for testing.

`deploy/agent/install.sh` also changes: install pinned age for the box's
architecture, create the key, then install the poller. A change to the pinned
version must change something under `deploy/agent/`.

This sketch was run with age 1.4.0: it kept the previous file when one input was
truncated or multi-line. ShellCheck 0.11.0 passes it.

```bash
assemble_env() (
  dir=$1 out=$2 key=$3
  umask 077
  tmp=$(mktemp "$out.XXXXXX") || exit 1
  val=$(mktemp "$out.XXXXXX") || exit 1
  trap 'rm -f -- "$tmp" "$val"' EXIT
  for f in "$dir"/*.age; do
    name=$(basename "$f" .age)
    [[ -f $f && ! -L $f && $name =~ ^[A-Z_][A-Z0-9_]*$ ]] || { echo "bad secret file: $f" >&2; exit 1; }
    age -d -i "$key" -o "$val" "$f" || { echo "cannot decrypt $f" >&2; exit 1; }
    [[ -s $val && $(LC_ALL=C tr -d '\0\r\n' < "$val" | wc -c) -eq $(wc -c < "$val") ]] ||
      { echo "not a single-line value: $f" >&2; exit 1; }
    { printf '%s=' "$name" && cat "$val" && echo; } >> "$tmp" || exit 1
  done
  mv -f -- "$tmp" "$out"
)
```

## Changes to `.github/workflows`

In `ci.yml`, add a `secrets` job and list it in `required.needs`. It needs no
key and no secrets. It runs a new `.github/scripts/check-secrets.sh`, which
prints file names only, never matching text, because logs are public:

1. Everything under a `secrets/` directory is a regular file at
   `deploy/hosts/<box>/secrets/<app>/<NAME>.age`.
2. Each is a binary age file whose header lines are all `-> mlkem768x25519`.
   This checks the ciphertext itself, so it rejects classic recipients however
   the file was made.
3. Each `age.recipient` is one line starting `age1pq1`.
4. No tracked file is named `*.env`, or contains
   `AGE-SECRET-KEY-(PQ-)?1` followed by a key.

Check 2 was tried on sample files: it passed hybrid ones and rejected X25519,
armored and plaintext ones. It cannot tell **which** hybrid key a file was
encrypted to; only the box can.

```sh
LC_ALL=C awk '
  NR == 1 { if ($0 != "age-encryption.org/v1") exit 1; next }
  /^--- / { ok = (n > 0); exit }
  /^-> /  { if ($2 != "mlkem768x25519") exit 1; n++ }
  END     { exit !ok }' "$file"
```

In the `deploy` job, extend `shellcheck` to the new scripts. `terraform.yml` and
`adonis.yml` do not change.

## Not verified

- Anything on the VMs: their Compose version, the arm64 age binary, and the
  plan end to end under systemd.
- The poller tests used stub `docker` and `systemctl` commands.
- Release checksums against Sigsum proofs.
- healthchecks.io behaviour, and Discord's token reset.

## Open questions

1. **Who can merge?** Should `main` require your approval, or should Claude's
   access be unable to merge? GitHub does not let you approve your own pull
   request, so this depends on whose identity Claude pushes as. Without one of
   these, "Claude cannot read secrets" rests on Claude not merging.
2. **A recovery key?** A second, offline recipient would let you recover values
   after a rebuild, but would be one more key that opens all history. This plan
   has none.
3. **Which alerting service,** and where should alerts go: email, Discord or a
   phone?
4. **age updates.** Dependabot will not see the pinned binary. Is updating it by
   hand, like Terraform, acceptable?
5. **Is 1.4.0 old enough?** It came out on 2026-12-01. 1.3.2 also works with
   `-pq`.
