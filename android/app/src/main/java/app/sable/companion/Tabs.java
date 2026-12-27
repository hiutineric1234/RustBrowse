package app.sable.companion;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.*;
import org.json.*;

/** The local session and named snapshots remain separate from the shared library. */
final class Tabs {
  private static final Object WRITE_LOCK = new Object();
  static final class Page {
    Page opener; // A live site-opened page owns this reference only until it is released.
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
    boolean restorable() {
      return !url.isEmpty() && Library.valid(url) && (opener == null || !WebLinks.sensitive(url));
    }
    JSONObject json() throws JSONException {
      boolean save = restorable();
      return new JSONObject()
          .put("group", group)
          .put("url", save ? url : "")
          .put("title", save ? title : "")
          .put("scroll", save ? scroll : 0);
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
  Tabs() {
    store = null;
    open.add(new Page("Incognito"));
  }
  Tabs(Context ctx) throws Exception {
    store = ctx.getSharedPreferences("windows", Context.MODE_PRIVATE);
    JSONObject state = new JSONObject(store.getString("tabs", "{}"));
    JSONArray rows = state.has("open") ? state.getJSONArray("open") : new JSONArray();
    for (int i = 0; i < rows.length(); i++)
      open.add(new Page(rows.getJSONObject(i)));
    if (open.isEmpty())
      open.add(new Page("Main"));
    index = Math.max(0, Math.min(open.size() - 1, state.optInt("selected", 0)));
    saved.addAll(savedGroups(state));
  }
  private static ArrayList<JSONObject> savedGroups(JSONObject state) throws JSONException {
    JSONArray archive = state.has("saved") ? state.getJSONArray("saved") : new JSONArray();
    ArrayList<JSONObject> groups = new ArrayList<>();
    for (int i = 0; i < archive.length(); i++) {
      JSONObject group = archive.getJSONObject(i);
      if (group.getString("name").trim().isEmpty() || group.getJSONArray("tabs").length() == 0)
        throw new JSONException("Invalid saved group");
      groups.add(group);
    }
    return groups;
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
  // Import and browser activities can be alive at the same time. Merge only
  // the section each writer owns and preserve the existing on-disk format.
  private JSONObject latest() throws JSONException {
    return new JSONObject(store.getString("tabs", "{}"));
  }
  private void storeState(JSONObject state) {
    store.edit().putString("tabs", state.toString()).apply();
  }
  void persist() {
    if (store == null)
      return;
    try {
      JSONArray rows = new JSONArray();
      for (Page p : open) rows.put(p.json());
      synchronized (WRITE_LOCK) {
        JSONObject state = latest();
        storeState(state.put("selected", index).put("open", rows));
      }
    } catch (JSONException e) {
      throw new IllegalStateException("Session cannot be saved", e);
    }
  }
  private void saveGroups(JSONObject state, ArrayList<JSONObject> groups) throws JSONException {
    JSONArray archive = new JSONArray();
    for (JSONObject group : groups) archive.put(group);
    storeState(state.put("saved", archive));
    saved.clear();
    saved.addAll(groups);
  }
  String insertGroup(String title, JSONArray pages, int selected) throws JSONException {
    if (store == null || pages.length() == 0 || title.trim().isEmpty())
      throw new JSONException("Cannot save group");
    synchronized (WRITE_LOCK) {
      JSONObject state = latest();
      ArrayList<JSONObject> groups = savedGroups(state);
      HashSet<String> used = new HashSet<>();
      for (JSONObject group : groups) used.add(group.getString("name"));
      String name = title;
      for (int n = 2; used.contains(name); n++) name = title + " (" + n + ")";
      groups.add(0, new JSONObject().put("name", name).put("tabs", pages).put("index", selected));
      saveGroups(state, groups);
      return name;
    }
  }
  void deleteSaved(JSONObject expected) throws JSONException {
    if (store == null)
      return;
    synchronized (WRITE_LOCK) {
      JSONObject state = latest();
      ArrayList<JSONObject> groups = savedGroups(state);
      if (!groups.removeIf(group -> group.toString().equals(expected.toString())))
        throw new JSONException("Saved group has changed");
      saveGroups(state, groups);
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
    if (index < 0 && p.opener != null)
      index = open.indexOf(p.opener);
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
      if (active().group.equals(p.group) && p.restorable()) {
        if (p == active())
          current = rows.length();
        rows.put(p.json());
      }
    if (rows.length() == 0)
      return false;
    persist();
    insertGroup(name, rows, current);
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
