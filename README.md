# <img src="assets/icon.png" width="40" alt=""> Steam Voucher Helper

**Redeems Steam vouchers from BoursoBank The Corner, without copying the codes by hand.**

Drop your PDFs on the window, check the list, click “Redeem”: the program opens one tab per code in your browser, and
Steam redeems the code by itself. The result is shown in the tab. The program is in French and in English.

![Program window with three codes](docs/images/window.png)

| Supported vouchers | Status |
|---|---|
| Steam cards from **BoursoBank The Corner** (PDF) | Tested in December 2026 |
| Other PDFs with wallet codes such as `AAAAA-BBBBB-CCCCC` | Should work, not tested |
| Steam game keys | Not supported |

## Download

Get the `.zip` file of the [latest release](../../releases/latest) and unzip it: there is nothing to install. Each
release is built by GitHub from the code published here, with an attestation of its origin.

## Usage

The [user manual](docs/MANUAL.md) explains everything, including what to do when something goes wrong. In short:

- **First sign in to Steam in your default browser.** Otherwise, nothing is redeemed.
- **Redeeming is final**, and the money goes to the account signed in at that moment.
- “opened” only means that the page was opened: keep your PDFs until you have seen the result in every tab.

With the command line:

```
steam-voucher-helper-cli vouchers.pdf
```

## Security

- The program neither asks for nor sees your Steam credentials.
- It does not connect to the Internet: your browser opens the pages.
- It never saves your codes; the only thing it saves is the language you choose. Codes do stay in the history of the
  browser, because they are part of the address.

## Limits

- Scanned PDFs (pictures without text) and password-protected PDFs cannot be read.
- A game key can look like a wallet code: Steam will reject it on this page.
- Redeeming through the address is not documented by Valve and may change (checked in December 2026).
- Tested on Windows 11 only.

## Build

With [Rust](https://rustup.rs):

```
cargo build --release
```

Both programs are in `target/release`. For the command line alone, without the dependencies of the window, add
`--no-default-features`. On Windows without Visual Studio, the `gnullvm` variant of Rust is enough:

```
rustup toolchain install stable-x86_64-pc-windows-gnullvm --force-non-host
cargo +stable-x86_64-pc-windows-gnullvm build --release
```

`cargo test` runs the tests, and GitHub runs them again on every change. To check a real PDF too (only counts are
printed):

```
$env:VOUCHER_PDF = "C:\path\voucher.pdf"
cargo test -- --ignored --nocapture
```

All the texts of both programs are in `src/text.rs`, with the two languages side by side.

To prepare a release, change the number in `Cargo.toml`, then push a Git tag with the same number (`v0.1.0`): GitHub
creates a draft release, to be published by hand.

Never publish a real voucher, even a used one: PDFs are kept out of the repository, except for a made-up example.

## License

[MIT](LICENSE). Independent project, not affiliated with Valve or BoursoBank. Steam is a trademark of Valve
Corporation; BoursoBank and The Corner belong to their owners. The licenses of the libraries and fonts used are
included in each release.
