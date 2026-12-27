package app.sable.companion;

import android.content.*;
import android.database.Cursor;
import android.database.sqlite.*;
import android.util.JsonReader;
import android.util.JsonToken;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.util.*;
import org.json.*;

/** A separate, local-only index. No imported pages are opened in the background. */
final class ImportStore extends SQLiteOpenHelper {
  static final String[] TYPES = {"bookmark", "open", "recent", "history", "reading", "top"};
  static final int LIMIT = 100000, PAGE = 40, BYTES = 64 * 1024 * 1024;
  private final Context app;
  ImportStore(Context c) {
    super(c.getApplicationContext(), "imports.db", null, 1);
    app = c.getApplicationContext();
  }
  @Override
  public void onCreate(SQLiteDatabase db) {
    db.execSQL("CREATE TABLE links (id INTEGER PRIMARY KEY,kind INTEGER NOT NULL,url TEXT NOT "
               + "NULL,title TEXT NOT NULL,folder TEXT NOT NULL,color TEXT,stamp INTEGER,visits "
               + "INTEGER,isread INTEGER,selected INTEGER,pinned INTEGER,UNIQUE(kind,folder,url))");
    db.execSQL("CREATE INDEX by_group ON links(kind,folder,id)");
  }
  @Override
  public void onUpgrade(SQLiteDatabase db, int before, int after) {
    throw new IllegalStateException("Unsupported index version");
  }

  static final class Preview {
    int[] counts = new int[TYPES.length];
    int total = 0, skipped = 0;
    byte[] digest;
  }
  static final class Row {
    int kind = -1;
    String url = "", title = "", folder = "", color = "";
    long stamp = 0, visits = 0;
    boolean read, selected, pinned;
    Row() {}
    Row(Cursor cur) {
      kind = cur.getInt(0);
      url = cur.getString(1);
      title = cur.getString(2);
      folder = cur.getString(3);
      color = cur.getString(4);
      stamp = cur.getLong(5);
      visits = cur.getLong(6);
      read = cur.getInt(7) != 0;
      selected = cur.getInt(8) != 0;
      pinned = cur.getInt(9) != 0;
    }
    ContentValues values() {
      ContentValues v = new ContentValues();
      v.put("kind", kind);
      v.put("url", url);
      v.put("title", title);
      v.put("folder", folder);
      v.put("color", color);
      v.put("stamp", stamp);
      v.put("visits", visits);
      v.put("isread", read);
      v.put("selected", selected);
      v.put("pinned", pinned);
      return v;
    }
  }
  private static String text(String s, int max) {
    String value = Library.clean(s.trim());
    return value.codePointCount(0, value.length()) > max
        ? value.substring(0, value.offsetByCodePoints(0, max))
        : value;
  }
  private static Row row(JsonReader reader) throws IOException {
    Row r = new Row();
    reader.beginObject();
    while (reader.hasNext()) {
      switch (reader.nextName()) {
        case "kind":
          r.kind = Arrays.asList(TYPES).indexOf(reader.nextString());
          break;
        case "url":
          r.url = reader.nextString();
          break;
        case "title":
          r.title = text(reader.nextString(), 200);
          break;
        case "group":
          r.folder = text(reader.nextString(), 320);
          break;
        case "color":
          r.color = text(reader.nextString(), 16);
          break;
        case "stamp":
          r.stamp = Math.max(0, reader.nextLong());
          break;
        case "visits":
          r.visits = Math.max(0, reader.nextLong());
          break;
        case "read":
          r.read = reader.nextBoolean();
          break;
        case "selected":
          r.selected = reader.nextBoolean();
          break;
        case "pinned":
          r.pinned = reader.nextBoolean();
          break;
        default:
          reader.skipValue();
      }
    }
    reader.endObject();
    return r;
  }
  private static class Limited extends FilterInputStream {
    int count = 0;
    Limited(InputStream in) {
      super(in);
    }
    private int track(int n) throws IOException {
      if (n > 0 && (count += n) > BYTES)
        throw new IOException("File too large");
      return n;
    }
    @Override
    public int read() throws IOException {
      int b = super.read();
      if (b != -1)
        track(1);
      return b;
    }
    @Override
    public int read(byte[] b, int off, int n) throws IOException {
      return track(super.read(b, off, n));
    }
  }
  // Verify that the selected document did not change between preview and save.
  // The second pass commits as one SQLite transaction or rolls back in full.
  Preview scan(InputStream input, Preview expected, boolean[] choices) throws Exception {
    if (input == null)
      throw new IOException("No file");
    Preview out = new Preview();
    MessageDigest hash = MessageDigest.getInstance("SHA-256");
    SQLiteDatabase db = expected == null ? null : getWritableDatabase();
    if (db != null)
      db.beginTransaction();
    try (JsonReader reader = new JsonReader(new InputStreamReader(
             new DigestInputStream(new Limited(input), hash), StandardCharsets.UTF_8))) {
      boolean format = false, version = false, items = false;
      int count = 0;
      reader.beginObject();
      while (reader.hasNext()) {
        switch (reader.nextName()) {
          case "format":
            format = "sable-transfer".equals(reader.nextString());
            break;
          case "version":
            version = reader.nextInt() == 1;
            break;
          case "items":
            if (items)
              throw new IOException();
            items = true;
            reader.beginArray();
            while (reader.hasNext()) {
              if (++count > LIMIT)
                throw new IOException("Too many links");
              Row r = row(reader);
              if (r.kind < 0 || !Library.valid(r.url)) {
                out.skipped++;
                continue;
              }
              if (r.title.isEmpty())
                r.title = Library.host(r.url);
              if (db != null) {
                if (!choices[r.kind])
                  continue;
                if (db.insertWithOnConflict(
                        "links", null, r.values(), SQLiteDatabase.CONFLICT_REPLACE)
                    < 0)
                  throw new IOException("Could not store link");
              }
              out.counts[r.kind]++;
              out.total++;
            }
            reader.endArray();
            break;
          default:
            reader.skipValue();
        }
      }
      reader.endObject();
      if (!format || !version || !items || out.total == 0
          || reader.peek() != JsonToken.END_DOCUMENT)
        throw new IOException("Invalid Sable Transfer file");
      out.digest = hash.digest();
      if (db != null) {
        if (!MessageDigest.isEqual(out.digest, expected.digest))
          throw new IOException("File changed");
        if (android.database.DatabaseUtils.queryNumEntries(db, "links") > LIMIT)
          throw new IOException("Index full");
        db.setTransactionSuccessful();
      }
      return out;
    } finally {
      if (db != null)
        db.endTransaction();
    }
  }
  static final String COLS = "kind,url,title,folder,color,stamp,visits,isread,selected,pinned";
  List<Row> find(int type, String query, int offset) {
    List<Row> rows = new ArrayList<>();
    String filter =
        " WHERE (CAST(? AS INTEGER)=-1 OR kind=?) AND (?='' OR instr(lower(title),lower(?))>0 OR "
        + "instr(lower(url),lower(?))>0 OR instr(lower(folder),lower(?))>0)";
    String t = String.valueOf(type);

    try (Cursor cur = getReadableDatabase().rawQuery("SELECT " + COLS + " FROM links" + filter
                 + " ORDER BY id LIMIT " + (PAGE + 1) + " OFFSET " + offset,
             new String[] {t, t, query, query, query, query})) {
      while (cur.moveToNext()) rows.add(new Row(cur));
    }
    return rows;
  }
  void clear() {
    getWritableDatabase().delete("links", null, null);
  }
  String saveGroup(Row row) throws Exception {
    String title = text(row.folder, 36);
    if (title.isEmpty())
      throw new IOException("No group");
    Tabs tabs = new Tabs(app);
    Set<String> used = new HashSet<>();
    for (JSONObject s : tabs.saved) used.add(s.optString("name"));
    String name = title;
    for (int n = 2; used.contains(name); n++) name = title + " (" + n + ")";
    int selected = 0;
    JSONArray pages = new JSONArray();
    try (Cursor cur = getReadableDatabase().rawQuery(
             "SELECT " + COLS + " FROM links WHERE kind=? AND folder=? ORDER BY id LIMIT 501",
             new String[] {String.valueOf(row.kind), row.folder})) {
      while (cur.moveToNext()) {
        Row item = new Row(cur);
        if (item.selected)
          selected = pages.length();
        Tabs.Page page = new Tabs.Page(name);
        page.title = item.title;
        page.url = item.url;
        pages.put(page.json());
      }
    }
    if (pages.length() == 0 || pages.length() > 500)
      throw new IOException("Invalid group size");
    tabs.saved.add(0, new JSONObject().put("name", name).put("tabs", pages).put("index", selected));
    tabs.persist();
    return name;
  }
}
