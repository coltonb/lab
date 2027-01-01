// For commit messages, and for PR titles in CI: a squash merge makes the title
// the commit message on main.
export default {
  extends: ["@commitlint/config-conventional"],
  // Skips what git writes, such as merges and fixups: fine in a commit, but not
  // as a PR title.
  defaultIgnores: !process.env.LINT_PR_TITLE,
  rules: {
    "header-case": [2, "always", "lower-case"],
    // header-case covers it.
    "subject-case": [0],
    // Dependabot writes long lines, and no length is asked for.
    "header-max-length": [0],
    "body-max-line-length": [0],
    "footer-max-line-length": [0],
    "subject-full-stop": [0],
  },
};
