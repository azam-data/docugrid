// The report's details as the window has them. No DOM.

/** The keywords in a line of text, split at commas, each once. */
export function keywordsFrom(text) {
  const words = new Map();
  for (const part of text.split(/[,;\n]/)) {
    const word = part.trim().replace(/\s+/g, ' ');
    if (word && !words.has(word.toLowerCase())) words.set(word.toLowerCase(), word);
  }
  return [...words.values()];
}

/** The commands that make the report (`title`, `details`) as the form's
 * `values` say; none when nothing changed. */
export function detailCommands(title, details, values) {
  const next = { author: values.author.trim(), subject: values.subject.trim(), keywords: keywordsFrom(values.keywords) };
  const commands = [];
  const named = values.title.trim() || 'Untitled report';
  if (named !== title) commands.push({ op: 'set_title', title: named });
  const same = next.author === details.author && next.subject === details.subject && next.keywords.join() === details.keywords.join();
  if (!same) commands.push({ op: 'set_details', details: next });
  return commands;
}

/** The state's details with nothing left out. */
export const fullDetails = (d) => ({ author: '', subject: '', keywords: [], ...d });
