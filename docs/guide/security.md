# How DocuGrid keeps your work safe

DocuGrid is built for reports with private numbers. Most of its protection works without you doing anything. This page explains what it does and the few choices that are yours.

## Your files stay on your computer

DocuGrid never connects to the internet. Reports, data and pictures are not sent anywhere. Links in a report open in your browser only after you click **Open in browser**.

Reviews of signed pages are kept in DocuGrid's own folder in your Windows account until you delete them. See [Check signed paper copies](sign-back.md).

## The parts that read files run locked down

The parts of DocuGrid that read data files and draw pages run as separate small programs in a Windows sandbox, with no network and no access to your other files. If a damaged or harmful file tries to do something bad, it is stopped there. If one of them takes too long or uses too much memory, DocuGrid stops it and tells you.

## The security list

Click the lock at the bottom of the left strip (or the **Protected** / **Not protected** badge in the top bar). The list shows each protection with a mark:

- **✓** the protection is on.
- **!** it is on, but weaker on this PC. For example, older Windows 10 may refuse the strongest sandbox; DocuGrid then uses a weaker one and says which setting was left out.
- **✕** it is off. Tell your IT team.
- **–** it does not apply, such as **No agent has changed this file**.

## Reports from other people

A report can read files from the computer it was made on, or carry saved SQL views. When you open such a report from someone else, a yellow bar says so, and **nothing is read or run until you allow it**.

1. Click **Review** on the yellow bar.
2. For each file or SQL view, check that you expected it. A saved SQL view shows the query it runs.
3. Click **Allow** for the ones you trust, or **Allow all for this session**. Click **Not now** to keep them blocked.

**Refresh All Data** stays off until you have decided.

## What travels inside a report

A .dgd file carries more than the pages show. Before you give the file itself to someone, think of:

- **SQL queries:** the last 100 that were run in the **SQL Editor**, with their times. To clear them, open the SQL Editor, click **History** › **Clear history** and save. See [Clean and shape data with steps](data-steps.md).
- **Earlier versions,** if you keep them. See [Open, save and name your reports](files.md).
- **The data** behind the tables and charts, also rows that no page shows.

A PDF has none of these.

## Locking a report

To make a report unreadable without a passphrase, see [Lock a report with a passphrase](protect.md).

## When AI agents use DocuGrid

If you let an AI agent use DocuGrid, it can only work in the folders you give it, and some things stay for people only. See [Let an AI agent use DocuGrid](agents.md).
