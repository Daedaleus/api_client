
## Download

| System | File |
|---|---|
| Windows | `…-setup.exe` (installer) or `….msi` |
| Linux | `….AppImage` (make it executable, then run it) or `….deb` (Debian, Ubuntu) |

There is no installer for macOS yet. The programs are not code-signed yet, so
Windows warns on the first start. The licenses of all included libraries are
in the folder `licenses` of the installed app.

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
