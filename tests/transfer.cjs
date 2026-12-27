'use strict';
const assert = require('node:assert/strict');
const test = require('node:test');
const {collect, scopes} = require('../transfer/collect.js');
const manifest = require('../transfer/manifest.json');
const link = {url:'https://example.org/',title:'閱讀', extra:'do not copy'};
test('no host, storage, password or cookie access', () => {
  assert.equal(manifest.host_permissions, undefined);
  assert.equal(manifest.permissions, undefined);
  assert.equal(manifest.incognito, 'not_allowed');
  assert.equal(manifest.content_scripts, undefined);
  assert.match(manifest.content_security_policy.extension_pages,/connect-src 'none'/);
  assert.deepEqual(manifest.optional_permissions.slice().sort(),[...new Set(Object.values(scopes).flat())].sort());
});
test('transfer only the selected records, keeping folders, groups and activity', async () => {
  const api = {
    bookmarks:{getTree:async()=>[{children:[{title:'Work', children:[link,link,{url:'javascript:alert(0)'},{url:'https://name:password@example.org'}]}]}]},
    windows:{getAll:async()=>[{tabs:[{...link,groupId:2,active:true,pinned:true},{url:'chrome://settings/'},{url:'https://private.test',incognito:true}]},{incognito:true,tabs:[{url:'https://secret.test'}]}]},
    tabGroups:{query:async()=>[{id:2,title:'My pages',color:'green'}]},
    sessions:{getRecentlyClosed:async()=>[{tab:link,lastModified:123},{window:{tabs:[link]}}]},
    history:{search:async()=>[{...link,visitCount:7,lastVisitTime:12345.6}]},
    readingList:{query:async()=>[{...link,hasBeenRead:true}]},
    topSites:{get:async()=>[link]}
  };
  const {data,json,warnings} = await collect(api,Object.keys(scopes));
  assert.deepEqual(warnings,[]);
  assert.equal(data.items.length,7);
  assert.equal(data.items[0].group,'Work');
  assert.equal(data.items[1].group,'Window 1 · My pages');
  assert.equal(data.items[1].color,'green');
  assert.ok(data.items[1].selected && data.items[1].pinned);
  assert.equal(data.items[2].stamp,123000);
  assert.equal(data.items[4].visits,7);
  assert.equal(data.items[4].stamp,12345);
  assert.ok(data.items[5].read);
  assert.doesNotMatch(json,/javascript|name:password|secret\.test|private\.test|do not copy|chrome:\/\//);
  const only = await collect(api,['top']);
  assert.deepEqual(only.data.items,[{kind:'top',url:link.url,title:link.title}]);
});
test('missing optional APIs do not discard valid categories', async () => {
  const r=await collect({topSites:{get:async()=>[link]}},['reading','top']);
  assert.equal(r.data.items.length,1);
  assert.equal(r.warnings.length,1);
});
test('older browsing history is paged and duplicates are removed',async()=>{
  const queries=[];
  const api={history:{search:async opts=>{
    queries.push(opts);
    if(queries.length===1) return Array.from({length:opts.maxResults},(_,i)=>({url:'https://example.org/'+i,lastVisitTime:6500-i}));
    return [{url:'https://example.org/4999',lastVisitTime:1501},{...link,lastVisitTime:2}];
  }}};
  const r=await collect(api,['history']);
  assert.equal(queries.length,2);
  assert.equal(queries[1].endTime,1501);
  assert.equal(r.data.items.length,5001);
});
