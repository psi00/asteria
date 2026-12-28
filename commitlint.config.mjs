export default {
  extends: ['@commitlint/config-conventional'],
  rules: {
    // AGENTS.md: subject <= 72 chars, imperative.
    'header-max-length': [2, 'always', 72],
    // Asteria's commit types.
    'type-enum': [
      2,
      'always',
      ['feat', 'fix', 'docs', 'chore', 'refactor', 'perf', 'test', 'ci', 'build', 'revert'],
    ],
    'subject-full-stop': [2, 'never', '.'],
    // Policy footer required on agent-authored commits is enforced by review, not
    // here, so normal human commits stay valid.
    'body-leading-blank': [2, 'always'],
    'footer-leading-blank': [2, 'always'],
  },
}
