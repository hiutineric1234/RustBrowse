// Local serialization only. Browser objects often contain more data than is
// needed for a transfer. Copy a fixed set of fields into the output.
const SableTransfer = (() => {
  const scopes = {
    bookmark: ['bookmarks'], open: ['tabs', 'tabGroups'], recent: ['sessions', 'tabs'],
    history: ['history'], reading: ['readingList'], top: ['topSites']
  };

  const clean = (value, max = 200) =>
    [...String(value ?? '').replace(/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/g, '').trim()]
      .slice(0, max).join('');
  const natural = value => Number.isSafeInteger(value) && value > 0 ? value : 0;
  const maxItems = 100000;

  async function collect(api, choices) {
    const items = [], warnings = [], seen = new Set();
    let skipped = 0;
    function add(kind, row, group = '', props = {}) {
      if (row.incognito) return;
      if (items.length >= maxItems) throw new Error('Export fewer categories at once.');
      try {
        const address = new URL(row.url);
        if (!['http:', 'https:'].includes(address.protocol) || address.username || address.password ||
            address.href.length > 4096) { skipped++; return; }
        const path = clean(group, 320);
        const key = JSON.stringify([kind, path, address.href]);
        if (seen.has(key)) { skipped++; return; }
        seen.add(key);
        const entry = {kind, url: address.href, title: clean(row.title) || address.hostname};
        if (path) entry.group = path;
        const stamp = natural(props.stamp);
        if (stamp && stamp < 253402300800000) entry.stamp = stamp;
        if (kind === 'history' && natural(row.visitCount)) entry.visits = row.visitCount;
        if (kind === 'reading' && row.hasBeenRead) entry.read = true;
        if (kind === 'open' || kind === 'recent') {
          if (row.active) entry.selected = true;
          if (row.pinned) entry.pinned = true;
          if (props.color) entry.color = clean(props.color, 16);
        }
        items.push(entry);
      } catch { skipped++; }
    }

    const sources = {
      async bookmark() {
        const walk = (nodes, path) => {
          for (const b of nodes) {
            if (b.url) add('bookmark', b, path.join(' / '), {stamp:b.dateAdded});
            if (b.children) walk(b.children, b.title ? [...path, clean(b.title)] : path);
          }
        };
        walk(await api.bookmarks.getTree(), []);
      },
      async open() {
        const windows = await api.windows.getAll({populate:true, windowTypes:['normal']});
        const groups = new Map();
        if (api.tabGroups) {
          try {
            for (const g of await api.tabGroups.query({})) groups.set(g.id, g);
          } catch { warnings.push('Group labels unavailable. Tabs are grouped by window.'); }
        }
        let index=0;
        for (const win of windows) {
          if (win.incognito) continue;
          const prefix = 'Window ' + (++index);
          const names = new Map();
          for (const tab of win.tabs ?? []) {
            const g = groups.get(tab.groupId);
            if (g && !names.has(g.id)) {
              const title = clean(g.title, 180) || 'Group ' + (names.size + 1);
              let name = title, n = 2;
              while ([...names.values()].includes(name)) name = title + ' (' + (n++) + ')';
              names.set(g.id, name);
            }
            add('open', tab, g ? prefix + ' · ' + names.get(g.id) : prefix,
              {stamp:tab.lastAccessed, color:g?.color});
          }
        }
      },
      async recent() {
        let windowNumber=0;
        for (const entry of await api.sessions.getRecentlyClosed({})) {
          const props = {stamp:natural(entry.lastModified)*1000};
          if (entry.tab) add('recent', entry.tab, 'Recently closed', props);
          if (entry.window && !entry.window.incognito) {
            const name = 'Closed window ' + (++windowNumber);
            for (const tab of entry.window.tabs ?? []) add('recent', tab, name, props);
          }
        }
      },
      async history() {
        // Page by last visit. Store one address and its visit count, never form input.
        let endTime = Date.now() + 1;
        const limit = 5000;
        while (endTime > 0) {
          const rows = await api.history.search({text:'', startTime:0, endTime, maxResults:limit});
          let oldest=endTime;
          for (const row of rows) {
            const stamp=Math.trunc(row.lastVisitTime || 0);
            add('history', row, '', {stamp});
            if (stamp > 0) oldest=Math.min(oldest, stamp);
          }
          if (rows.length < limit || oldest >= endTime) break;
          endTime=oldest;
        }
      },
      async reading() {
        for (const row of await api.readingList.query({})) {
          add('reading', row, '', {stamp:row.lastUpdateTime || row.creationTime});
        }
      },
      async top() {
        for (const row of await api.topSites.get()) add('top', row);
      }
    };

    for (const key of choices) {
      if (!Object.hasOwn(sources, key)) continue;
      try { await sources[key](); }
      catch (err) {
        if (items.length >= maxItems) throw err;
        warnings.push(key + ' was unavailable in this browser.');
      }
    }
    const data = {format:'sable-transfer', version:1, items};
    const json = JSON.stringify(data);
    if (new TextEncoder().encode(json).length > 64 * 1024 * 1024)
      throw new Error('Export fewer categories at once.');
    return {data, json, skipped, warnings};
  }
  return {scopes, collect};
})();
if (typeof module !== 'undefined') module.exports = SableTransfer;
