package app.sable.companion;

import android.content.Context;
import android.content.SharedPreferences;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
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
  static boolean valid(String s) {
    try {
      URI u = new URI(s);
      return utf8(s) <= 4096
          && ("http".equalsIgnoreCase(u.getScheme()) || "https".equalsIgnoreCase(u.getScheme()))
          && u.getHost() != null && u.getRawUserInfo() == null && u.getPort() <= 65535
          && !s.contains("\\") && clean(s).equals(s);
    } catch (Exception ignored) {
      return false;
    }
  }
  static String normalize(String raw) throws Exception {
    String s = raw.trim();
    if (!s.contains("://"))
      s = "https://" + s;
    if (!valid(s))
      throw new Exception("Use an HTTP or HTTPS link without a password.");
    URI u = new URI(s);
    String scheme = u.getScheme().toLowerCase(Locale.ROOT);
    int p = u.getPort();
    boolean omit =
        p == -1 || ("http".equals(scheme) && p == 80) || ("https".equals(scheme) && p == 443);
    return new URI(scheme + "://" + u.getHost().toLowerCase(Locale.ROOT) + (omit ? "" : ":" + p)
        + (u.getRawPath().isEmpty() ? "/" : u.getRawPath())
        + (u.getRawQuery() == null ? "" : "?" + u.getRawQuery())
        + (u.getRawFragment() == null ? "" : "#" + u.getRawFragment()))
        .toASCIIString();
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
      t = clean(t.trim());
      if (t.isEmpty())
        t = host(u);
      if (t.codePointCount(0, t.length()) > 200)
        t = t.substring(0, t.offsetByCodePoints(0, 200));
      put(rows, new Item(k, u, d ? "" : t, time, d));
      save(rows);
    }
  }
}
