// local fixture server for differential network scenarios: serves the
// GameBanana API shape + archive downloads so both sides exercise their full
// download/install pipeline without touching the real network.
// both sides are pointed here via SILVERNIA_GB_API_BASE / SILVERNIA_NEXUS_API_BASE /
// SILVERNIA_TRANSLATE_BASE + SILVERNIA_DL_EXTRA_HOSTS=127.0.0.1.
const http = require('http');
const { execSync } = require('child_process');

const PORT = parseInt(process.argv[2] || '8471', 10);

// the test archive: a valid pak-set mod zip, embedded (deterministic bytes)
const ZIP = Buffer.from(
  "UEsDBBQAAAAAAHxOml18bYDiCwAAAAsAAAASAAAAR2JUZXN0TW9kXzExX1AucGFrZ2ItcGFrLWRhdGFQSwMEFAAAAAAAfE6aXUc6xWQMAAAADAAAABMAAABHYlRlc3RNb2RfMTFfUC51Y2FzZ2ItdWNhcy1kYXRhUEsDBBQAAAAAAHxOml2ze1JBDAAAAAwAAAATAAAAR2JUZXN0TW9kXzExX1AudXRvY2diLXV0b2MtZGF0YVBLAQIUABQAAAAAAHxOml18bYDiCwAAAAsAAAASAAAAAAAAAAAAAACAAQAAAABHYlRlc3RNb2RfMTFfUC5wYWtQSwECFAAUAAAAAAB8TppdRzrFZAwAAAAMAAAAEwAAAAAAAAAAAAAAgAE7AAAAR2JUZXN0TW9kXzExX1AudWNhc1BLAQIUABQAAAAAAHxOml2ze1JBDAAAAAwAAAATAAAAAAAAAAAAAACAAXgAAABHYlRlc3RNb2RfMTFfUC51dG9jUEsFBgAAAAADAAMAwgAAALUAAAAAAA==",
  "base64"
);

const gbProfile = (id) => ({
  _idRow: id,
  _sName: 'dich thuat',
  _aFiles: [
    {
      _idRow: 9001,
      _sFile: 'gbfixt.zip',
      _nFilesize: ZIP.length,
      _sDownloadUrl: `http://127.0.0.1:${PORT}/dl/gbfixt.zip`,
      _tsAdded: 1798100000,
      _bIsArchived: false,
    },
  ],
});

const srv = http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  // GameBanana apiv11 shape: /Mod/<id>/ProfilePage — files may be top-level or under _aFiles
  const m = u.pathname.match(/^\/gb\/Mod\/(\d+)\/ProfilePage/);
  if (m) {
    const prof = gbProfile(parseInt(m[1], 10));
    // the downloader reads either _aFiles or a files array — serve both keys
    const body = JSON.stringify({ ...prof, files: prof._aFiles });
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(body);
    return;
  }
  // GameBanana catalog Index — the startup sync re-fetches this on both sides;
  // serving exactly the one fixture item keeps the extra cache fixture-controlled.
  if (u.pathname.match(/^\/gb\/Mod\/Index/)) {
    const rec = {
      _idRow: 555001,
      _sName: 'dich thuat',
      _sProfileUrl: 'https://gamebanana.com/mods/555001',
      _bIsObsolete: false,
      _sVersion: '1.0',
      _nViewCount: 10,
      _tsDateModified: 1798100000,
      _aSubmitter: { _sName: 'fixture' },
      _aRootCategory: { _sName: 'Mod' },
      _aFiles: [
        {
          _idRow: 9001,
          _sFile: 'gbfixt.zip',
          _nFilesize: ZIP.length,
          _sDownloadUrl: `http://127.0.0.1:${PORT}/dl/gbfixt.zip`,
          _tsAdded: 1798100000,
          _bIsArchived: false,
        },
      ],
    };
    // fewer than 50 records => the fetcher stops after page 1
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ _aRecords: [rec] }));
    return;
  }
  if (u.pathname === '/dl/gbfixt.zip') {
    res.writeHead(200, { 'content-type': 'application/zip', 'content-length': ZIP.length, etag: '"fixture1"' });
    res.end(ZIP);
    return;
  }
  // nexus v1 minimal — validate endpoint used for the key check
  if (u.pathname.startsWith('/nexus/v1/users/validate')) {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ user_id: 1, key: 'fixture', name: 'fixture', is_premium: true }));
    return;
  }
  // translate endpoint — google transpose shape: [[["translated","src",null,null,1]],null,"en"]
  if (u.pathname.startsWith('/translate')) {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify([[['dich thuat', 'hello', null, null, 1]], null, 'en']));
    return;
  }
  res.writeHead(404);
  res.end('nf');
});
srv.listen(PORT, '127.0.0.1', () => console.log(`fixture-server ready port=${PORT}`));
