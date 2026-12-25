// Document details (Phase WP): title, author, subject and keywords, for the
// properties of the PDF and the Word copy.
import { toast } from './dom.js';
import { absorb, emit, store } from './store.js';
import { callInOrder } from './ipc.js';
import { dialog } from './calc.js';
import { reloadDocument } from './editor.js';
import { detailCommands, fullDetails } from './detailsmodel.js';

export function openDetails() {
  if (!store.state) return;
  const { title } = store.state;
  const details = fullDetails(store.state.details);
  const fields = [
    { id: 'title', label: 'Title', value: title },
    { id: 'author', label: 'Author', value: details.author },
    { id: 'subject', label: 'Subject', value: details.subject },
    { id: 'keywords', label: 'Keywords, with commas between', value: details.keywords.join(', ') },
  ];
  const intro = 'Anyone who gets the PDF or the Word copy can see these in its properties. They are not printed on the pages, except the title where your design shows it.';
  dialog('Document details', intro, fields, 'Save details', async (values) => {
    const commands = detailCommands(title, details, values);
    if (!commands.length) return true;
    const r = await callInOrder('edit', { label: 'Document details', commands });
    if (r.kind === 'error') {
      toast(r.message, 'error');
      return false;
    }
    absorb(r);
    await reloadDocument();
    emit('document-changed');
    return true;
  });
}
