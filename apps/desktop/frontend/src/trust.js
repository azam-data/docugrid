// The Trust Banner's wording (no DOM, so the unit tests can load it).

/** The Trust Banner's sentence: linked files and saved SQL views waiting. */
export function trustBannerText(pending) {
  const files = pending.filter((f) => f.sql == null);
  const views = pending.filter((f) => f.sql != null);
  const parts = [];
  if (files.length === 1) parts.push(`reads 1 file from your computer (${files[0].file_name})`);
  else if (files.length > 1) parts.push(`reads ${files.length} files from your computer`);
  if (views.length === 1) parts.push('has 1 saved SQL view from another computer or person');
  else if (views.length > 1) parts.push(`has ${views.length} saved SQL views from another computer or person`);
  const what = files.length + views.length === 1 ? 'it' : 'them';
  return `This report ${parts.join(' and ')}. Nothing is read or run until you allow ${what}.`;
}

/** The shield's line on what agents did to the file through dgd. */
export function agentLine(count, last) {
  if (!count) return '– No agent has changed this file';
  const when = typeof last === 'string' ? ` (last ${last.slice(0, 16).replace('T', ' ')} UTC)` : '';
  return `! An agent used dgd on this file: ${count} ${count === 1 ? 'command' : 'commands'}${when}`;
}
