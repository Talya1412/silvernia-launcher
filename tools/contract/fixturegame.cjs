// print the normalized (forward-slash) fixtureGame path from harness.local.json
// — extracted to a file because inline node -e quoting gets mangled twice:
// bash backslash processing breaks the regex AND MSYS rewrites the '/' literal.
const fs = require('fs');
try {
  const j = JSON.parse(fs.readFileSync('tools/contract/harness.local.json', 'utf8'));
  process.stdout.write(String(j.fixtureGame || '').replace(/\\/g, '/'));
} catch {}
