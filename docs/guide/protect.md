# Lock a report with a passphrase

A protected report is locked with a passphrase. Without it, the file cannot be opened or read by anyone, even if they copy it. Use this for reports with private figures.

> **Nobody can get a lost passphrase back.** Not you, not your IT team, and not DocuGrid. Keep it somewhere safe, such as your company's password manager.

## Protect a report

1. Click **Not protected** in the top bar, or the lock icon at the bottom of the left strip.
2. Click **Protect with a passphrase…**.
3. Click **Generate** to get a passphrase of eight random words, or type your own.
4. Watch the bar under the box. It must say **Strong enough** before you can go on. A good passphrase is long: several unrelated words are stronger and easier to remember than a short word with symbols.
5. Copy the passphrase to a safe place now.
6. Click **Protect**.
7. Save the report (`Ctrl+S`). The file is locked from this save on, and the top bar says **Protected**.

![The Protect this report box, with a generated passphrase and the strength bar](img/protect.jpg)

### A keyfile for extra safety

Tick **Also require a keyfile** before you click **Protect**, and pick where to save the keyfile. After that, the report opens only with both the passphrase and the keyfile. Keep the keyfile apart from the report, for example on a USB stick. If you lose either one, the report is lost.

## Open a protected report

1. Open the file as usual.
2. DocuGrid shows **This report is protected**. Type the passphrase.
3. If the file also needs its keyfile, tick **This file also needs its keyfile**. You will be asked to pick it.
4. Click **Unlock**.

If the passphrase is wrong, DocuGrid says so and you can try again.

## Remove the protection

1. Open the report and unlock it.
2. Click **Protected** in the top bar.
3. Click **Remove protection**.
4. Save the report. From this save on, the file opens without a passphrase.

## Copies and versions

The copies that DocuGrid keeps in case of a crash are locked with the same passphrase. So are the earlier versions in the file. See [Open, save and name your reports](files.md).

## The security list

The box that opens from the lock also lists how DocuGrid keeps your work safe on this computer, with a ✓ for each part that is on. You do not need to change anything there. If a line has a ✕ or a !, your IT team may want to know.
