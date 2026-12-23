# User manual

Steam Voucher Helper redeems Steam vouchers received as PDF files. It is made for the **Steam vouchers sold on
BoursoBank The Corner**.

- [Install](#install)
- [Redeem your vouchers](#redeem-your-vouchers)
- [Read the result](#read-the-result)
- [Change the language](#change-the-language)
- [Command line](#command-line)
- [Troubleshooting](#troubleshooting)
- [Your codes and your account](#your-codes-and-your-account)

## Install

There is nothing to install: unzip the downloaded file wherever you like, then double-click
`steam-voucher-helper.exe`. To uninstall it, delete the folder.

The first time, Windows may show “Windows protected your PC”, because the program is not signed by a known publisher.
If you downloaded it from the official page of the project, click “More info”, then “Run anyway”.

## Redeem your vouchers

1. **Sign in to Steam in your default browser**, on the account that should receive the money. Being signed in to the
   Steam application is not enough.
2. Open Steam Voucher Helper and **drop your PDFs** on the window, or click “Choose PDFs…”. You can also drop the PDFs
   directly on the icon of the program.
3. **Check the list**: one code per voucher, and no orange warning.
4. If you are not sure about the account, click “Check which account is signed in”.
5. Click **“Redeem”**. One tab opens for each code, one per second. “Stop” leaves the remaining codes unopened.

![Program window with three codes](images/window.png)

**Redeeming is final**: the money goes to the Steam account signed in at that moment, and cannot be moved to another
one.

## Read the result

The result is shown **in each browser tab**, not in the program. The program only tells how far it got:

| In the window | Meaning |
|---|---|
| not opened yet | The Steam page of this code has not been opened. |
| opened | The page was opened. Look at the result in the tab. |
| browser not found | The browser could not be started. Click “Try again”. |

Keep your PDFs until you have seen the result of every code.

## Change the language

The program is in French and in English. It follows the language of Windows, and uses English when Windows is in
another language. To change it, click “Français” or “English” at the top of the window: the choice is remembered, for
the command line too.

## Command line

`steam-voucher-helper-cli.exe` does the same thing in a terminal, without a window:

```
steam-voucher-helper-cli vouchers.pdf
```

It lists the codes, asks for confirmation, then opens the pages. Only `y`, `yes`, `o` and `oui` open them.

| Option | Effect |
|---|---|
| `-l`, `--list` | Lists the codes without opening anything. |
| `-y`, `--yes` | Opens the pages without asking for confirmation. |
| `--lang fr` or `--lang en` | Chooses the language, for this time only. |
| `-h`, `--help` | Shows the help. |
| `-V`, `--version` | Shows the version. |

Several files are accepted: `steam-voucher-helper-cli first.pdf second.pdf`. `Ctrl + C` stops before the next page.
Running the command again opens **every** code again: the program does not remember them.

For scripts, codes are written to the standard output and warnings to the standard error. The exit code is 0 if all
went well, 1 after a warning or a failure, and 2 if the command is not valid.

## Troubleshooting

**The Steam page asks you to sign in.** Nothing was redeemed. Sign in to Steam in the browser, then click “Open all
again” (or “Open again” next to a single code). Do not count on the sign-in page to keep the code: it loses it.

**Steam says that the code was already redeemed on your account.** It was used before, and the money is on your
account. This is what you see when you open a used code again.

**Steam asks you to copy some characters (CAPTCHA).** Click “Stop”, complete the check in the tab and submit it, then
continue with “Redeem”.

**Steam rejects the code.** Compare it with the one in the PDF. If they are the same, contact the seller of the
voucher. Do not keep trying: after too many errors, Steam may block redeeming for a while.

**“no code found” or “the code of voucher… could not be read”.** The PDF has no readable text (a scan, for example), or
its layout has changed. Type the code by hand on
[the Steam page](https://store.steampowered.com/account/redeemwalletcode).

**“page… is damaged” or “page… has no code”.** The other pages were read, but a code may be missing. Open the PDF at
that page and compare it with the list. A page without a code may simply be blank or hold the terms of sale.

**“this file cannot be read (damaged or protected)”.** The PDF is damaged or needs a password. Download it again.

**“voucher… is missing”.** The order has more vouchers than the PDFs you added. Add the other files. If the message
says “no order number”, vouchers are counted file by file: ignore it if the other vouchers are in the list.

**“The window could not be opened” or “The program had to stop”.** Most often, the computer has no suitable graphics
driver (OpenGL), which happens on virtual machines and remote desktops. Update the driver, or use the
[command line](#command-line).

**The wrong browser opens.** The program uses the default browser of Windows: Settings › Apps › Default apps.

## Your codes and your account

- The program neither asks for nor sees your Steam credentials.
- It does not connect to the Internet: your browser opens the pages.
- It never saves your codes, and forgets them when it closes. The only thing it saves is the language you choose, in
  `%APPDATA%\steam-voucher-helper`.
- Codes stay in the **history of the browser**, because they are part of the address. With the command line, they also
  stay visible in the terminal.
- An unused code is worth money: do not share your PDFs or a screenshot of the window.
