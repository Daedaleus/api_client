
## Download

| System | File |
|---|---|
| Windows | `…-setup.exe` (installer) or `….msi` |
| Linux | `….AppImage` (make it executable, then run it) or `….deb` (Debian, Ubuntu) |
| macOS 13.3 or later | `….dmg` (Apple Silicon and Intel) |

The installers and the `.deb` include the
[command line runner](https://daedaleus.github.io/api_client/cli.html) `clidog`. For
CI it is also a download of its own: `clidog-windows-x64.zip`,
`clidog-linux-x64.tar.gz` or `clidog-macos-universal.tar.gz`.

The programs are not signed by a registered developer yet, so Windows warns
on the first start and macOS blocks it: allow it there under System Settings →
Privacy & Security → Open Anyway. The licenses of all included libraries are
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
