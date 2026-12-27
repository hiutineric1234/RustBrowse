package app.sable.companion;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.*;
import org.json.*;

/** The local session and named snapshots remain separate from the shared library. */
final class Tabs {
  static final class Page {
    String group, url, title;
    int scroll;
    Page(String group) {
      this.group = group;
      this.url = "";
      this.title = "";
    }
    Page(JSONObject json) throws Exception {
      group = json.getString("group");
      url = json.getString("url");
      if (group.trim().isEmpty() || (!url.isEmpty() && !Library.valid(url)))
        throw new JSONException("Invalid tab");
      title = json.optString("title", "");
      scroll = Math.max(0, json.optInt("scroll", 0));
    }
    JSONObject json() throws Exception {
      return new JSONObject()
          .put("group", group)
          .put("url", url)
          .put("title", title)
          .put("scroll", scroll);
    }
    String label(boolean zh) {
      return url.isEmpty() ? (zh ? "新分頁" : "New tab")
                           : (title.isEmpty() ? Library.host(url) : title);
    }
  }
  final ArrayList<Page> open = new ArrayList<>();
  final ArrayList<JSONObject> saved = new ArrayList<>();
  final SharedPreferences store;
  int index = 0;
  Tabs(Context ctx) throws Exception {
    store = ctx.getSharedPreferences("windows", Context.MODE_PRIVATE);
    JSONObject state = new JSONObject(store.getString("tabs", "{}"));
    JSONArray rows = state.optJSONArray("open");
    for (int i = 0; rows != null && i < rows.length(); i++)
      open.add(new Page(rows.getJSONObject(i)));
    if (open.isEmpty())
      open.add(new Page("Main"));
    index = Math.max(0, Math.min(open.size() - 1, state.optInt("selected", 0)));
    JSONArray archive = state.optJSONArray("saved");
    for (int i = 0; archive != null && i < archive.length(); i++)
      saved.add(archive.getJSONObject(i));
  }
  Page active() {
    return open.get(index);
  }
  ArrayList<String> groups() {
    LinkedHashSet<String> names = new LinkedHashSet<>();
    for (Page p : open) names.add(p.group);
    return new ArrayList<>(names);
  }
  int count(String group) {
    int n = 0;
    for (Page p : open)
      if (group.equals(p.group))
        n++;
    return n;
  }
  void persist() {
    try {
      JSONArray rows = new JSONArray();
      for (Page p : open) rows.put(p.json());
      JSONArray archive = new JSONArray();
      for (JSONObject b : saved) archive.put(b);
      String data = new JSONObject()
                        .put("selected", index)
                        .put("open", rows)
                        .put("saved", archive)
                        .toString();
      store.edit().putString("tabs", data).apply();
    } catch (Exception e) {
      throw new IllegalStateException("Session cannot be saved", e);
    }
  }
  void add(String g) {
    open.add(new Page(g));
    index = open.size() - 1;
    persist();
  }
  void close(Page p) {
    Page before = active();
    open.remove(p);
    if (open.isEmpty())
      open.add(new Page("Main"));
    index = open.indexOf(before);
    if (index < 0) {
      for (int i = 0; i < open.size(); i++)
        if (open.get(i).group.equals(p.group))
          index = i;
      if (index < 0)
        index = open.size() - 1;
    }
    persist();
  }
  void closeGroup(String g) {
    Page old = active();
    for (int i = open.size() - 1; i >= 0; i--)
      if (open.get(i).group.equals(g))
        open.remove(i);
    if (open.isEmpty())
      open.add(new Page("Main"));
    index = Math.max(0, open.indexOf(old));
    persist();
  }
  boolean snapshot(String name) throws Exception {
    JSONArray rows = new JSONArray();
    int current = 0;
    for (Page p : open)
      if (active().group.equals(p.group) && !p.url.isEmpty()) {
        if (p == active())
          current = rows.length();
        rows.put(p.json());
      }
    if (rows.length() == 0)
      return false;
    HashSet<String> used = new HashSet<>();
    for (JSONObject b : saved) used.add(b.getString("name"));
    String base = name;
    for (int n = 2; used.contains(name); n++) name = base + " (" + n + ")";
    saved.add(0, new JSONObject().put("name", name).put("tabs", rows).put("index", current));
    persist();
    return true;
  }
  void reopen(JSONObject b) throws Exception {
    String name = b.getString("name");
    ArrayList<String> used = groups();
    String base = name;
    for (int n = 2; used.contains(name); n++) name = base + " (" + n + ")";
    JSONArray pages = b.getJSONArray("tabs");
    ArrayList<Page> batch = new ArrayList<>();
    for (int i = 0; i < pages.length(); i++) {
      Page p = new Page(pages.getJSONObject(i));
      p.group = name;
      batch.add(p);
    }
    if (!batch.isEmpty()) {
      int selected = Math.max(0, Math.min(batch.size() - 1, b.optInt("index", 0)));
      index = open.size() + selected;
      open.addAll(batch);
      persist();
    }
  }
}
