package app.sable.companion;

import android.content.Context;
import android.content.SharedPreferences;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;
import org.json.JSONArray;
import org.json.JSONObject;

final class Library {
  static final int LIMIT = 2097152;
  static final Object LOCK = new Object();
  static class Item {
    final String kind, url, title;
    final boolean deleted;
    final long stamp;
    Item(String k, String u, String t, long s, boolean d) throws Exception {
      if ((!k.equals("bookmark") && !k.equals("tab")) || !valid(u) || utf8(t) > 1024
          || !clean(t).equals(t) || s <= 0 || s >= 253402300800000L)
        throw new Exception("Invalid library item");
      kind = k;
      url = u;
      title = t;
      stamp = s;
      deleted = d;
    }
    String id() {
      return kind + "\n" + url;
    }
    JSONObject json() throws Exception {
      return new JSONObject()
          .put("kind", kind)
          .put("url", url)
          .put("title", title)
          .put("stamp", stamp)
          .put("deleted", deleted);
    }
    boolean newer(Item old) {
      if (stamp != old.stamp)
        return stamp > old.stamp;
      if (deleted != old.deleted)
        return deleted;
      byte[] a = title.getBytes(StandardCharsets.UTF_8),
             b = old.title.getBytes(StandardCharsets.UTF_8);
      for (int i = 0; i < Math.min(a.length, b.length); i++)
        if (a[i] != b[i])
          return (a[i] & 255) > (b[i] & 255);
      return a.length > b.length;
    }
  }
  static int utf8(String value) {
    return value.getBytes(StandardCharsets.UTF_8).length;
  }
  static String clean(String s) {
    return s.replaceAll("[\\p{Cc}\\u202A-\\u202E\\u2066-\\u2069]", "");
  }
  static String cleanTitle(String s, int max) {
    String text = clean(s);
    return text.codePointCount(0, text.length()) > max
        ? text.substring(0, text.offsetByCodePoints(0, max)) : text;
  }
  static boolean valid(String s) {
    return WebLinks.valid(s, WebLinks.STORED);
  }
  static String normalize(String raw) throws Exception {
    return WebLinks.normalize(raw, WebLinks.STORED);
  }
  static String host(String url) {
    return URI.create(url).getHost();
  }
  private final SharedPreferences prefs;
  Library(Context ctx) {
    prefs = ctx.getApplicationContext().getSharedPreferences("library", Context.MODE_PRIVATE);
  }
  static TreeMap<String, Item> parse(String source) throws Exception {
    if (utf8(source) > LIMIT)
      throw new Exception("Library too large");
    JSONObject data = new JSONObject(source);
    if (data.getInt("version") != 1 || data.length() != 2)
      throw new Exception("Different library version");
    JSONArray list = data.getJSONArray("items");
    if (list.length() > 2000)
      throw new Exception("Library too large");
    TreeMap<String, Item> rows = new TreeMap<>();
    for (int i = 0; i < list.length(); i++) {
      JSONObject raw = list.getJSONObject(i);
      if (raw.length() != 5)
        throw new Exception("Unexpected record");
      put(rows,
          new Item(raw.getString("kind"), raw.getString("url"), raw.getString("title"),
              raw.getLong("stamp"), raw.getBoolean("deleted")));
    }
    return rows;
  }
  static void put(TreeMap<String, Item> rows, Item item) {
    Item old = rows.get(item.id());
    if (old == null || item.newer(old))
      rows.put(item.id(), item);
  }
  String json() {
    synchronized (LOCK) {
      return prefs.getString("json", "{\"version\":1,\"items\":[]}");
    }
  }
  List<Item> entries(String kind) throws Exception {
    List<Item> out = new ArrayList<>();
    for (Item row : parse(json()).values())
      if (!row.deleted && row.kind.equals(kind))
        out.add(row);
    out.sort((l, r) -> Long.compare(r.stamp, l.stamp));
    return out;
  }
  private int save(TreeMap<String, Item> rows) throws Exception {
    JSONArray a = new JSONArray();
    int count = 0;
    for (Item i : rows.values()) {
      a.put(i.json());
      if (!i.deleted)
        count++;
    }
    String s = new JSONObject().put("version", 1).put("items", a).toString().replace("\\/", "/");
    if (rows.size() > 2000 || utf8(s) > LIMIT)
      throw new Exception("Library too large");
    if (!prefs.edit().putString("json", s).commit())
      throw new Exception("Could not save on this phone");
    return count;
  }
  int merge(String response) throws Exception {
    synchronized (LOCK) {
      TreeMap<String, Item> rows = parse(json());
      for (Item i : parse(response).values()) put(rows, i);
      return save(rows);
    }
  }
  void change(String k, String u, String t, boolean d) throws Exception {
    synchronized (LOCK) {
      TreeMap<String, Item> rows = parse(json());
      Item old = rows.get(k + "\n" + u);
      long time = Math.max(System.currentTimeMillis(), old == null ? 1 : old.stamp + 1);
      t = cleanTitle(t.trim(), 200);
      if (t.isEmpty())
        t = host(u);
      put(rows, new Item(k, u, d ? "" : t, time, d));
      save(rows);
    }
  }
}
