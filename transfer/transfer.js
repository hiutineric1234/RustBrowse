'use strict';
const choices = document.querySelector('#choices');
const prepare = document.querySelector('#prepare');
const download = document.querySelector('#download');
const summary = document.querySelector('#summary');
const labels = {bookmark:'Bookmarks', open:'Open tabs', recent:'Recently closed',
  history:'History', reading:'Reading list', top:'Top sites'};
let contents = null;
const reset = () => {
  download.hidden = true;
  contents = null;
  summary.textContent = '';
};
choices.addEventListener('change', reset);
prepare.addEventListener('click', async () => {
  reset();
  const selected = [...choices.querySelectorAll(':checked')].map(box => box.value);
  if (!selected.length) { summary.textContent = 'Choose at least one category.'; return; }
  const permissions = [...new Set(selected.flatMap(key => SableTransfer.scopes[key]))];
  choices.disabled = prepare.disabled = true;
  let granted = false;
  try {
    if (!globalThis.chrome?.permissions?.request) {
      summary.textContent = 'Load this folder as an unpacked extension in the browser you want to copy from.';
      return;
    }
    granted = await chrome.permissions.request({permissions});
    if (!granted) {
      summary.textContent = 'Permission declined. Choose fewer categories or try again.';
      return;
    }
    summary.textContent = 'Preparing a local copy…';
    const result = await SableTransfer.collect(chrome, selected);
    const counts = selected.map(key => labels[key] + ' ' +
      result.data.items.filter(item => item.kind === key).length);
    if (result.skipped) counts.push('Skipped ' + result.skipped + ' duplicate or unsupported links');
    summary.textContent = [counts.join('   ·   '), ...result.warnings].join('\n');
    if (result.data.items.length) {
      contents = result.json;
      download.hidden = false;
    } else summary.textContent += '\nNo web links available.';
  } catch (error) {
    summary.textContent = error.message === 'Export fewer categories at once.' ? error.message :
      'Your browser may not support a selected category. Try bookmarks alone, then add categories.';
  } finally {
    if (granted) {
      try { await chrome.permissions.remove({permissions}); }
      catch { summary.textContent += '\nRemove Sable Transfer after use to clear permissions.'; }
    }
    choices.disabled = prepare.disabled = false;
  }
});
download.addEventListener('click', () => {
  if (!contents) return;
  const href = URL.createObjectURL(new Blob([contents], {type:'application/json'}));
  const link = document.createElement('a');
  link.href = href;
  link.download = 'Sable-Transfer-' + new Date().toISOString().slice(0,10) + '.json';
  link.click();
  setTimeout(() => URL.revokeObjectURL(href), 30000);
  reset();
  summary.textContent = 'Check your downloads. Remove this extension after transferring.';
});
