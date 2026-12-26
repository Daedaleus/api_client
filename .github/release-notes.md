
## Download

| System | File |
|---|---|
| Windows | `…-setup.exe` (installer) or `….msi` |
| Linux | `….AppImage` (runs directly) or `….deb` (Debian, Ubuntu) |
| macOS | `….dmg` (Apple silicon and Intel) |

The programs are not code-signed yet, so Windows and macOS warn on the first
start.

## Verify

Every file was built by GitHub Actions from the tagged commit and scanned for
viruses (ClamAV; the Windows files also with Microsoft Defender). Check that
a download is genuine and complete:

```
gh attestation verify <file> --repo Daedaleus/api_client
sha256sum --check --ignore-missing SHA256SUMS.txt
```

On Windows, compare the output of `Get-FileHash <file>` with the matching
`.sha256` file.
