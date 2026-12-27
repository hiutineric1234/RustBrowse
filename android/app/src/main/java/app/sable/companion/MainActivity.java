package app.sable.companion;

import android.Manifest;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.os.Bundle;
import android.text.*;
import android.text.format.DateUtils;
import android.view.*;
import android.widget.*;
import java.util.List;
import java.util.Locale;

public class MainActivity extends Activity {
  private static final int MINT = 0xff9fe6c7, FG = 0xffe5ebe9, MUTED = 0xffa1ada9;
  private int bg, panel, ink;
  private boolean zh, busy;
  private String category = "bookmark";
  private int firstRow = 0;
  private LinearLayout page;
  private Library lib;
  private SharedPreferences prefs;
  private int dp(float x) {
    return Math.round(x * getResources().getDisplayMetrics().density);
  }
  private String tr(String english, String chinese) {
    return zh ? chinese : english;
  }
  @Override
  protected void onCreate(Bundle b) {
    super.onCreate(b);
    zh = Locale.getDefault().getLanguage().equals("zh");
    prefs = getSharedPreferences("ui", MODE_PRIVATE);
    lib = new Library(this);
    if (b != null)
      category = b.getString("category", "bookmark");
    render();
    if (b == null)
      receive(getIntent());
  }
  @Override
  protected void onResume() {
    super.onResume();
    if (lib != null)
      render();
  }
  @Override
  protected void onSaveInstanceState(Bundle b) {
    super.onSaveInstanceState(b);
    b.putString("category", category);
  }
  @Override
  protected void onNewIntent(Intent intent) {
    super.onNewIntent(intent);
    receive(intent);
  }
  private void receive(Intent intent) {
    if (!Intent.ACTION_SEND.equals(intent.getAction()))
      return;
    String text = intent.getStringExtra(Intent.EXTRA_TEXT);
    if (text == null || text.length() > 16000)
      return;
    for (String s : text.split("\\s+")) {
      if (Library.valid(s)) {
        edit("tab", s, intent.getStringExtra(Intent.EXTRA_SUBJECT));
        return;
      }
    }
    toast(tr("Share a single web link.", "請分享單一網頁連結。"));
  }
  private GradientDrawable shape(int c, int radius) {
    return Glass.surface(this, c, radius);
  }
  private LinearLayout box(int dir) {
    LinearLayout v = new LinearLayout(this);
    v.setOrientation(dir);
    v.setGravity(Gravity.CENTER_VERTICAL);
    return v;
  }
  private TextView label(String s, int size, int color, boolean bold) {
    TextView l = new TextView(this);
    l.setText(s);
    l.setTextSize(size);
    l.setTextColor(color);
    l.setTypeface(Typeface.create(bold ? "sans-serif-medium" : "sans-serif", Typeface.NORMAL));
    l.setIncludeFontPadding(false);
    l.setLineSpacing(dp(2), 1f);
    return l;
  }
  private TextView action(String txt, int fill, int color, View.OnClickListener fn) {
    TextView v = label(txt, 14, color, true);
    v.setGravity(Gravity.CENTER);
    v.setPadding(dp(12), 0, dp(12), 0);
    v.setBackground(new RippleDrawable(
        android.content.res.ColorStateList.valueOf(0x44889991), shape(fill, 15), shape(-1, 15)));
    v.setMinHeight(dp(48));
    v.setOnClickListener(fn);
    v.setFocusable(true);
    return v;
  }
  private void space(LinearLayout parent, int height) {
    parent.addView(new Space(this), 1, dp(height));
  }
  private void gap(LinearLayout parent, int width) {
    parent.addView(new Space(this), dp(width), 1);
  }
  private LinearLayout.LayoutParams flex(int h) {
    return new LinearLayout.LayoutParams(0, h, 1f);
  }
  private void line(TextView t) {
    t.setSingleLine(true);
    t.setEllipsize(TextUtils.TruncateAt.END);
  }
  private void toast(String s) {
    Toast.makeText(this, s, Toast.LENGTH_LONG).show();
  }
  private void render() {
    bg = 0xff101616;
    panel = 0xff1c2524;
    ink = FG;
    LinearLayout root = box(LinearLayout.VERTICAL);
    root.setBackground(Glass.sky());
    root.setGravity(Gravity.TOP);
    root.setOnApplyWindowInsetsListener((v, i) -> {
      v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(),
          i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
      return i;
    });
    setContentView(root);
    root.requestApplyInsets();
    ScrollView scroll = new ScrollView(this);
    scroll.setFillViewport(true);
    scroll.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
    root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
    page = box(LinearLayout.VERTICAL);
    page.setGravity(Gravity.TOP);
    page.setPadding(dp(22), dp(18), dp(22), dp(16));
    scroll.addView(page);
    LinearLayout head = box(LinearLayout.HORIZONTAL);
    ImageView logo = new ImageView(this);
    logo.setImageResource(R.drawable.icon);
    head.addView(logo, dp(36), dp(36));
    gap(head, 11);
    head.addView(label("Sable", 24, ink, true), flex(-2));
    head.addView(action(tr("Import", "匯入"), panel, MINT,
        v -> startActivity(new Intent(this, ImportActivity.class))));
    gap(head, 8);
    head.addView(action(tr("Browse", "瀏覽"), panel, MINT, v -> openBrowser(null)));
    page.addView(head, -1, -2);
    space(page, 30);
    page.addView(label(tr("Library", "資料庫"), 34, ink, true));
    space(page, 7);
    long time = prefs.getLong("synced", 0);
    String state = time == 0 ? tr("Local to this phone", "只儲存喺呢部手機")
                             : tr("Last sync  ·  ", "上次同步  ·  ")
            + DateUtils.getRelativeTimeSpanString(time, System.currentTimeMillis(), 60000);
    page.addView(label(state, 14, MUTED, false));
    space(page, 22);
    LinearLayout filter = box(LinearLayout.HORIZONTAL);
    for (String k : new String[] {"bookmark", "tab"}) {
      boolean selected = k.equals(category);
      TextView tab =
          action(k.equals("bookmark") ? tr("Bookmarks", "書籤") : tr("Shared tabs", "共享分頁"),
              selected ? 0xff20372e : panel, selected ? MINT : MUTED, v -> {
                category = k;
                firstRow = 0;
                render();
              });
      tab.setSelected(selected);
      filter.addView(tab, flex(dp(49)));
      if (k.equals("bookmark"))
        gap(filter, 8);
    }
    page.addView(filter, -1, -2);
    space(page, 16);
    try {
      List<Library.Item> rows = lib.entries(category);
      if (rows.isEmpty()) {
        boolean bm = category.equals("bookmark");
        LinearLayout empty = box(LinearLayout.VERTICAL);
        empty.setGravity(Gravity.CENTER);
        empty.setPadding(dp(14), dp(28), dp(14), dp(26));
        empty.addView(new Orbit(this), dp(160), dp(96));
        space(empty, 18);
        TextView msg = label(bm ? tr("Save your first page", "儲存第一個網頁")
                                : tr("Pick up a page on your PC", "喺電腦繼續瀏覽"),
            19, ink, true);
        msg.setGravity(Gravity.CENTER);
        empty.addView(msg);
        space(empty, 10);
        String help = bm
            ? tr("Add a link here or sync with Sable on Windows to bring your bookmarks over.",
                  "新增連結，或者同 Windows 版 Sable 同步書籤。")
            : tr("Share a link to Sable from another app, then sync. Only links you choose will be "
                 + "shared.",
                  "喺其他 App 分享連結去 Sable，再同步。只會分享你揀嘅連結。");
        TextView hint = label(help, 15, MUTED, false);
        hint.setGravity(Gravity.CENTER);
        hint.setMaxWidth(dp(300));
        empty.addView(hint);
        page.addView(empty, -1, -2);
      }
      firstRow = Math.min(firstRow, Math.max(0, (rows.size() - 1) / 40 * 40));
      for (int i = firstRow; i < Math.min(rows.size(), firstRow + 40); i++) row(rows.get(i));
      if (rows.size() > 40) {
        LinearLayout pager = box(LinearLayout.HORIZONTAL);
        TextView prev = action("‹", panel, MINT, v -> {
          firstRow -= 40;
          render();
        });
        TextView next = action("›", panel, MINT, v -> {
          firstRow += 40;
          render();
        });
        prev.setEnabled(firstRow > 0);
        next.setEnabled(firstRow + 40 < rows.size());
        TextView count = label(
            (firstRow + 1) + " – " + Math.min(firstRow + 40, rows.size()) + "  /  " + rows.size(),
            14, MUTED, false);
        count.setGravity(Gravity.CENTER);
        pager.addView(prev, dp(48), dp(50));
        pager.addView(count, flex(dp(50)));
        pager.addView(next, dp(48), dp(50));
        space(page, 10);
        page.addView(pager, -1, -2);
      }
    } catch (Exception bad) {
      page.addView(label(tr("Unable to open your library.", "未能打開資料庫。"), 15, ink, false));
    }
    LinearLayout buttons = box(LinearLayout.HORIZONTAL);
    buttons.setPadding(dp(22), dp(10), dp(22), dp(20));
    buttons.addView(action(tr("＋  Add", "＋  新增"), panel, ink, v -> edit(category, "", "")),
        new LinearLayout.LayoutParams(-2, dp(56)));
    gap(buttons, 10);
    TextView sync = action(busy ? tr("Syncing…", "同步中…") : tr("Scan to sync", "掃碼同步"), MINT,
        0xff10241d, v -> scan());
    sync.setEnabled(!busy);
    buttons.addView(sync, flex(dp(56)));
    root.addView(buttons, -1, -2);
  }
  private void row(Library.Item it) {
    LinearLayout rule = box(LinearLayout.HORIZONTAL);
    rule.setPadding(dp(2), dp(10), 0, dp(10));
    String domain = Library.host(it.url);
    TextView letter =
        label(domain.replaceFirst("^www\\.", "").substring(0, 1).toUpperCase(Locale.ROOT), 17, MINT,
            true);
    letter.setGravity(Gravity.CENTER);
    letter.setBackground(shape(0xff162a22, 13));
    rule.addView(letter, dp(42), dp(42));
    gap(rule, 13);
    LinearLayout text = box(LinearLayout.VERTICAL);
    TextView title = label(it.title.isEmpty() ? domain : it.title, 16, ink, true);
    line(title);
    text.addView(title);
    space(text, 6);
    TextView site = label(domain, 13, MUTED, false);
    line(site);
    text.addView(site);
    rule.addView(text, flex(-2));
    View.OnClickListener open = v -> openBrowser(it.url);
    rule.setOnClickListener(open);
    rule.setFocusable(true);
    TextView menu = action("•••", Color.TRANSPARENT, MUTED, v -> options(it));
    menu.setContentDescription(tr("Options for ", "選項 ") + title.getText());
    rule.addView(menu, dp(54), dp(48));
    page.addView(rule, -1, -2);
    View divider = new View(this);
    divider.setBackgroundColor(panel);
    page.addView(divider, -1, dp(1));
  }
  private void openBrowser(String url) {
    Intent intent = new Intent(this, BrowserActivity.class)
                        .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
    if (url != null)
      intent.putExtra("open", url);
    startActivity(intent);
    finish();
  }
  private void options(Library.Item i) {
    boolean bookmark = i.kind.equals("bookmark");
    String other = bookmark ? "tab" : "bookmark";
    new AlertDialog.Builder(this)
        .setTitle(Library.host(i.url))
        .setItems(new String[] {bookmark ? tr("Send to shared tabs", "傳去共享分頁")
                                         : tr("Save bookmark", "儲存書籤"),
                      tr("Copy link", "複製連結"), tr("Remove", "移除")},
            (d, n) -> {
              if (n == 0) {
                save(other, i.url, i.title, false);
                return;
              }
              if (n == 1) {
                getSystemService(android.content.ClipboardManager.class)
                    .setPrimaryClip(ClipData.newPlainText(i.title, i.url));
                return;
              }
              new AlertDialog.Builder(this)
                  .setTitle(tr("Remove link?", "移除連結？"))
                  .setMessage(tr("It will also be removed on your next sync.",
                      "下次同步時，其他裝置亦會移除呢條連結。"))
                  .setNegativeButton(android.R.string.cancel, null)
                  .setPositiveButton(tr("Remove", "移除"), (x, y) -> save(i.kind, i.url, "", true))
                  .show();
            })
        .show();
  }
  private void edit(String kind, String url, String title) {
    LinearLayout form = box(LinearLayout.VERTICAL);
    form.setPadding(dp(21), dp(12), dp(21), dp(2));
    EditText link = new EditText(this);
    link.setSingleLine();
    link.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
    link.setText(url);
    link.setHint("https://");
    form.addView(link, -1, -2);
    EditText name = new EditText(this);
    name.setSingleLine();
    name.setHint(tr("Title (optional)", "標題（選填）"));
    name.setText(title == null ? "" : title);
    form.addView(name, -1, -2);
    AlertDialog dlg = new AlertDialog.Builder(this)
                          .setTitle(kind.equals("tab") ? tr("Share a tab", "分享分頁")
                                                       : tr("Add bookmark", "新增書籤"))
                          .setView(form)
                          .setNegativeButton(android.R.string.cancel, null)
                          .setPositiveButton(tr("Save", "儲存"), null)
                          .create();
    dlg.setOnShowListener(x -> dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(y -> {
      try {
        String u = Library.normalize(link.getText().toString());
        if (save(kind, u, name.getText().toString(), false))
          dlg.dismiss();
      } catch (Exception e) {
        link.setError(tr("Enter a valid web link.", "請輸入有效網址。"));
      }
    }));
    dlg.show();
  }
  private boolean save(String kind, String url, String title, boolean del) {
    try {
      lib.change(kind, url, title, del);
      category = kind;
      render();
      return true;
    } catch (Exception e) {
      toast(tr("Could not save this link.", "無法儲存連結。"));
      return false;
    }
  }
  private void scan() {
    if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
      requestPermissions(new String[] {Manifest.permission.CAMERA}, 9);
      return;
    }
    startActivityForResult(new Intent(this, ScanActivity.class), 12);
  }
  @Override
  public void onRequestPermissionsResult(int code, String[] p, int[] g) {
    super.onRequestPermissionsResult(code, p, g);
    if (code != 9)
      return;
    if (g.length > 0 && g[0] == PackageManager.PERMISSION_GRANTED)
      scan();
    else
      toast(tr("Camera access is needed only to read the code on your PC.",
          "相機權限只用嚟掃描電腦上嘅 QR 碼。"));
  }
  @Override
  protected void onActivityResult(int request, int result, Intent data) {
    super.onActivityResult(request, result, data);
    if (request != 12 || result != RESULT_OK || data == null)
      return;
    try {
      Pairing qr = new Pairing(data.getStringExtra("code"));
      new AlertDialog.Builder(this)
          .setTitle(tr("Sync with ", "同步到 ") + qr.ip + "?")
          .setMessage(tr("Only continue if this is your computer. Bookmarks, shared tabs and "
                         + "removals will merge both ways. No passwords or cookies.",
              "請確認呢部係你嘅電腦。書籤、共享分頁同刪除記錄會雙向合併，唔包括密碼同 Cookie。"))
          .setNegativeButton(android.R.string.cancel, null)
          .setPositiveButton(tr("Sync now", "立即同步"), (a, b) -> sync(qr))
          .show();
    } catch (Exception e) {
      toast(
          tr("Scan a fresh code from Sable for Windows.", "請掃描 Windows 版 Sable 嘅新 QR 碼。"));
    }
  }
  private void sync(Pairing session) {
    if (busy)
      return;
    busy = true;
    render();
    new Thread(() -> {
      String message;
      try {
        int count = session.sync(lib);
        prefs.edit().putLong("synced", System.currentTimeMillis()).apply();
        message = tr("Synced " + count + " links.", "已同步 " + count + " 條連結。");
      } catch (Exception ex) {
        message = tr("Could not sync. Check Wi-Fi and scan a new code on the PC.",
            "未能同步。請檢查 Wi-Fi，再掃電腦上嘅新 QR 碼。");
      }
      String result = message;
      runOnUiThread(() -> {
        if (!isDestroyed()) {
          busy = false;
          render();
          toast(result);
        }
      });
    }, "Sable sync").start();
  }
  static class Orbit extends View {
    Orbit(Context ctx) {
      super(ctx);
    }
    @Override
    protected void onDraw(Canvas c) {
      c.scale(getWidth() / 160f, getHeight() / 96f);
      Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
      p.setShader(
          new LinearGradient(50, 12, 103, 79, 0xff9fe6c7, 0xff172f28, Shader.TileMode.CLAMP));
      c.drawCircle(80, 48, 36, p);
      p.setShader(null);
      p.setShader(
          new LinearGradient(65, 19, 108, 70, 0xff224542, 0xff0d1620, Shader.TileMode.CLAMP));
      c.drawCircle(88, 53, 32, p);
      p.setShader(null);
      p.setStyle(Paint.Style.STROKE);
      p.setStrokeWidth(1.25f);
      p.setColor(0xff87bea8);
      c.rotate(-18, 80, 48);
      c.drawArc(9, 34, 151, 62, -49, 266, false, p);
      p.setColor(0x7056af9a);
      p.setStrokeWidth(.8f);
      c.drawArc(3, 31, 157, 65, -42, 254, false, p);
      p.setColor(0x99499882);
      c.drawArc(15, 36, 145, 60, -43, 251, false, p);
      c.rotate(18, 80, 48);
      p.setStyle(Paint.Style.FILL);
      p.setColor(0xffeed5a1);
      c.drawCircle(125, 15, 3, p);
      c.drawCircle(23, 35, 1.5f, p);
    }
  }
}
