package app.sable.companion;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.text.*;
import android.view.*;
import android.view.inputmethod.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

/** Sable Transfer files are selected with Android's document picker. */
public final class ImportActivity extends Activity {
  private static final int BG = 0xff101616, PANEL = 0xff1c2726, INK = 0xffe6eeeb, MINT = 0xff9fe6c7,
                           SUB = 0xffa2b2ad;
  private final ExecutorService work = Executors.newSingleThreadExecutor();
  private ImportStore db;
  private boolean zh, busy;
  private String[] names;
  private int filter = -1, offset = 0, revision = 0;
  private String query = "";
  private TextView choose, info, prev, next, clear;
  private EditText input;
  private LinearLayout results;
  private TextView[] categories;
  private int dp(int n) {
    return Math.round(n * getResources().getDisplayMetrics().density);
  }
  private String tr(String en, String cn) {
    return zh ? cn : en;
  }
  private LinearLayout box(int orientation) {
    LinearLayout v = new LinearLayout(this);
    v.setOrientation(orientation);
    v.setGravity(Gravity.CENTER_VERTICAL);
    return v;
  }
  private TextView label(String s, int size, int color, boolean bold) {
    TextView t = new TextView(this);
    t.setText(s);
    t.setTextSize(size);
    t.setTextColor(color);
    if (bold)
      t.setTypeface(Typeface.create("sans-serif-medium", 0));
    return t;
  }
  private GradientDrawable fill(int color) {
    return Glass.surface(this, color, 14);
  }
  private TextView button(String s, boolean lit, View.OnClickListener fn) {
    TextView b = label(s, 14, lit ? BG : INK, true);
    b.setPadding(dp(14), 0, dp(14), 0);
    b.setGravity(Gravity.CENTER);
    b.setBackground(fill(lit ? MINT : PANEL));
    b.setMinHeight(dp(46));
    b.setOnClickListener(fn);
    b.setFocusable(true);
    return b;
  }
  private void gap(LinearLayout box, int w, int h) {
    box.addView(new Space(this), dp(w), dp(h));
  }
  private LinearLayout.LayoutParams flex(int h) {
    return new LinearLayout.LayoutParams(0, h, 1);
  }
  private void toast(String s) {
    Toast.makeText(this, s, Toast.LENGTH_LONG).show();
  }
  private boolean done() {
    return isFinishing() || isDestroyed();
  }
  @Override
  public void onCreate(Bundle state) {
    super.onCreate(state);
    zh = Locale.getDefault().getLanguage().equals("zh");
    names = zh
        ? new String[] {"書籤", "開啟中", "最近關閉", "歷史", "閱讀清單", "常用網站"}
        : new String[] {"Bookmarks", "Open tabs", "Recent", "History", "Reading list", "Top sites"};
    db = new ImportStore(this);
    LinearLayout root = box(LinearLayout.VERTICAL);
    root.setGravity(Gravity.TOP);
    root.setBackground(Glass.sky());
    root.setOnApplyWindowInsetsListener((v, i) -> {
      v.setPadding(i.getSystemWindowInsetLeft() + dp(17), i.getSystemWindowInsetTop() + dp(14),
          i.getSystemWindowInsetRight() + dp(17), i.getSystemWindowInsetBottom() + dp(10));
      return i;
    });
    setContentView(root);
    root.requestApplyInsets();
    LinearLayout head = box(LinearLayout.HORIZONTAL);
    head.addView(button("‹", false, v -> finish()));
    gap(head, 12, 1);
    head.addView(label(tr("Imported", "匯入資料"), 22, INK, true), flex(-2));
    choose = button(tr("Choose file", "選擇檔案"), true, v -> pick());
    head.addView(choose);
    root.addView(head, -1, -2);
    gap(root, 1, 16);
    LinearLayout search = box(LinearLayout.HORIZONTAL);
    input = new EditText(this);
    input.setSingleLine();
    input.setTextSize(15);
    input.setTextColor(INK);
    input.setHintTextColor(SUB);
    input.setPadding(dp(13), 0, dp(12), 0);
    input.setBackground(fill(PANEL));
    input.setHint(tr("Search imported links", "搜尋匯入嘅連結"));
    input.setFilters(new InputFilter[] {new InputFilter.LengthFilter(180)});
    input.setImeOptions(
        EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
    input.setOnEditorActionListener((v, a, e) -> {
      search();
      return true;
    });
    search.addView(input, flex(dp(48)));
    gap(search, 8, 1);
    search.addView(button(tr("Search", "搜尋"), false, v -> search()));
    root.addView(search, -1, -2);
    gap(root, 1, 13);
    HorizontalScrollView strip = new HorizontalScrollView(this);
    strip.setHorizontalScrollBarEnabled(false);
    LinearLayout bar = box(LinearLayout.HORIZONTAL);
    categories = new TextView[names.length + 1];
    for (int i = 0; i < categories.length; i++) {
      int type = i - 1;
      TextView b = button(i == 0 ? tr("All", "全部") : names[type], false, v -> {
        filter = type;
        offset = 0;
        render();
      });
      categories[i] = b;
      bar.addView(b);
      gap(bar, 7, 1);
    }
    strip.addView(bar);
    root.addView(strip, -1, -2);
    gap(root, 1, 12);
    info = label("", 14, SUB, false);
    info.setPadding(0, dp(6), 0, dp(10));
    root.addView(info, -1, -2);
    ScrollView scroll = new ScrollView(this);
    results = box(LinearLayout.VERTICAL);
    results.setGravity(Gravity.TOP);
    scroll.addView(results, -1, -2);
    root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
    LinearLayout foot = box(LinearLayout.HORIZONTAL);
    prev = button(tr("Previous", "上一頁"), false, v -> {
      offset = Math.max(0, offset - ImportStore.PAGE);
      scroll.scrollTo(0, 0);
      render();
    });
    next = button(tr("Next", "下一頁"), false, v -> {
      offset += ImportStore.PAGE;
      scroll.scrollTo(0, 0);
      render();
    });
    clear = button(tr("Clear", "清除"), false,
        v
        -> new AlertDialog.Builder(this)
            .setTitle(tr("Clear imports?", "清除已匯入嘅資料？"))
            .setMessage(
                tr("Library bookmarks and saved groups will remain.", "書籤同已儲存嘅群組會保留。"))
            .setPositiveButton(android.R.string.ok,
                (d, i) -> {
                  if (!busy)
                    work.execute(() -> {
                      db.clear();
                      runOnUiThread(() -> {
                        offset = 0;
                        render();
                      });
                    });
                })
            .setNegativeButton(android.R.string.cancel, null)
            .show());
    foot.addView(prev);
    gap(foot, 7, 1);
    foot.addView(next);
    foot.addView(new Space(this), flex(1));
    foot.addView(clear);
    gap(root, 1, 8);
    root.addView(foot, -1, -2);
    render();
  }
  private void search() {
    getSystemService(InputMethodManager.class).hideSoftInputFromWindow(input.getWindowToken(), 0);
    query = input.getText().toString().trim();
    offset = 0;
    render();
  }
  private void render() {
    if (done() || busy)
      return;
    int id = ++revision, t = filter, start = offset;
    String q = query;
    for (int i = 0; i < categories.length; i++) {
      boolean active = i - 1 == filter;
      categories[i].setBackground(fill(active ? 0xff25483d : PANEL));
      categories[i].setTextColor(active ? MINT : SUB);
    }
    work.execute(() -> {
      try {
        List<ImportStore.Row> found = db.find(t, q, start);
        runOnUiThread(() -> {
          if (done() || id != revision || busy)
            return;
          results.removeAllViews();
          int n = Math.min(ImportStore.PAGE, found.size());
          prev.setEnabled(start > 0);
          prev.setAlpha(prev.isEnabled() ? 1f : .3f);
          next.setEnabled(found.size() > n);
          next.setAlpha(next.isEnabled() ? 1f : .3f);
          info.setText(n == 0 ? tr("No matches. Choose a Sable Transfer JSON file from your "
                                   + "desktop browser. Imported data stays on this phone.",
                                    "未有結果。請選擇電腦瀏覽器匯出嘅 Sable Transfer JSON "
                                    + "檔案。資料只留喺呢部手機。")
                              : (start + 1) + " – " + (start + n)
                      + tr("   ·   Local to this phone", "   ·   只儲存喺呢部手機"));
          for (int i = 0; i < n; i++) addRow(found.get(i));
        });
      } catch (Exception e) {
        runOnUiThread(() -> {
          if (!done())
            info.setText(tr("Could not read imported data.", "無法讀取匯入資料。"));
        });
      }
    });
  }
  private void addRow(ImportStore.Row row) {
    LinearLayout item = box(LinearLayout.HORIZONTAL);
    item.setPadding(dp(2), dp(10), 0, dp(10));
    LinearLayout text = box(LinearLayout.VERTICAL);
    TextView name = label(row.title, 16, INK, true);
    name.setMaxLines(1);
    name.setEllipsize(TextUtils.TruncateAt.END);
    text.addView(name, -1, -2);
    String detail = names[row.kind] + "  ·  " + Library.host(row.url);
    if (!row.folder.isEmpty())
      detail += "  ·  " + row.folder;
    if (row.kind == 4)
      detail += row.read ? tr("  ·  Read", "  ·  已讀") : tr("  ·  Unread", "  ·  未讀");
    if (row.kind == 3 && row.visits > 0)
      detail += "  ·  " + row.visits + tr(" visits", " 次");
    TextView meta = label(detail, 13, SUB, false);
    meta.setMaxLines(2);
    meta.setEllipsize(TextUtils.TruncateAt.END);
    gap(text, 1, 5);
    text.addView(meta, -1, -2);
    item.addView(text, flex(-2));
    item.addView(button("•••", false, v -> more(row)));
    item.setOnClickListener(v -> {
      startActivity(new Intent(this, BrowserActivity.class)
              .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP)
              .putExtra("open", row.url));
      finish();
    });
    results.addView(item, -1, -2);
  }
  private void more(ImportStore.Row row) {
    String a = tr("Save bookmark", "加入書籤"), b = tr("Add to shared tabs", "加入共享分頁"),
           c = tr("Save folder as tab group", "將資料夾儲存為分頁群組");
    new AlertDialog.Builder(this)
        .setTitle(row.url)
        .setItems(row.folder.isEmpty() ? new String[] {a, b} : new String[] {a, b, c},
            (d, i) -> {
              try {
                if (i == 2)
                  toast(tr("Saved group  ·  ", "已儲存群組  ·  ") + db.saveGroup(row));
                else {
                  new Library(this).change(i == 0 ? "bookmark" : "tab", row.url, row.title, false);
                  toast(tr("Saved to Library", "已儲存到書籤庫"));
                }
              } catch (Exception e) {
                toast(tr("Could not save. A group can have up to 500 pages.",
                    "無法儲存。匯入群組上限為 500 頁。"));
              }
            })
        .show();
  }
  private void pick() {
    Intent open = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                      .addCategory(Intent.CATEGORY_OPENABLE)
                      .setType("*/*");
    try {
      startActivityForResult(open, 9);
    } catch (ActivityNotFoundException e) {
      toast(tr("No document picker found.", "搵唔到檔案選擇器。"));
    }
  }
  @Override
  protected void onActivityResult(int request, int result, Intent data) {
    super.onActivityResult(request, result, data);
    if (request == 9 && result == RESULT_OK && data != null && data.getData() != null
        && "content".equals(data.getData().getScheme()))
      scan(data.getData(), null, null);
  }
  private void progress(boolean on) {
    busy = on;
    choose.setEnabled(!on);
    clear.setEnabled(!on);
    if (on)
      info.setText(tr("Reading local file…", "正在讀取本機檔案…"));
  }
  private void scan(Uri uri, ImportStore.Preview original, boolean[] selected) {
    progress(true);
    work.execute(() -> {
      try (InputStream in = getContentResolver().openInputStream(uri)) {
        ImportStore.Preview result = db.scan(in, original, selected);
        runOnUiThread(() -> {
          if (done())
            return;
          progress(false);
          filter = -1;
          offset = 0;
          input.setText("");
          query = "";
          render();
          if (original != null) {
            toast(result.total + tr(" links imported", " 個連結已匯入"));
            return;
          }
          String[] labels = new String[names.length];
          boolean[] checked = new boolean[names.length];
          for (int i = 0; i < labels.length; i++) {
            labels[i] = names[i] + "    " + result.counts[i];
            checked[i] = result.counts[i] > 0;
          }
          new AlertDialog.Builder(this)
              .setTitle(tr("Import on this phone", "匯入到呢部手機"))
              .setMultiChoiceItems(labels, checked, (d, which, on) -> checked[which] = on)
              .setNegativeButton(android.R.string.cancel, null)
              .setPositiveButton(tr("Import", "匯入"), (d, i) -> scan(uri, result, checked))
              .show();
        });
      } catch (Exception ex) {
        runOnUiThread(() -> {
          if (done())
            return;
          progress(false);
          render();
          toast(tr("Choose an unchanged Sable Transfer JSON file with up to 100,000 links.",
              "請選擇未經修改嘅 Sable Transfer JSON 檔案，上限十萬個連結。"));
        });
      }
    });
  }
  @Override
  protected void onDestroy() {
    work.execute(db::close);
    work.shutdown();
    super.onDestroy();
  }
}
