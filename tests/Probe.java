package app.sable.companion;
import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import com.google.zxing.*;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.Arrays;
import java.util.Collections;

/** Only compiled into the emulator test APK. No debug activities in the deliverable. */
public final class Probe extends Activity {
  private static void check(boolean test) {
    if (!test)
      throw new AssertionError("Test failed");
  }
  @Override
  protected void onCreate(Bundle b) {
    super.onCreate(b);
    final String matrix = getIntent().getStringExtra("matrix");
    new Thread(() -> {
      try {
        int n = (int) Math.sqrt(matrix.length());
        int scale = 5;
        int width = scale * (n + 8);
        byte[] frame = new byte[width * width];
        Arrays.fill(frame, (byte) 240);
        for (int i = 0; i < matrix.length(); i++)
          if (matrix.charAt(i) == '1') {
            int x = (4 + i % n) * scale, y = (4 + i / n) * scale;
            for (int k = 0; k < scale; k++)
              Arrays.fill(frame, (k + y) * width + x, (k + y) * width + x + scale, (byte) 0);
          }
        PlanarYUVLuminanceSource src =
            new PlanarYUVLuminanceSource(frame, width, width, 0, 0, width, width, false);
        final String qr =
            new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(src))).getText();
        // Seed exactly the same state on every launch of the disposable test build.
        check(getSharedPreferences("library", MODE_PRIVATE).edit().clear().commit());
        check(getSharedPreferences("windows", MODE_PRIVATE).edit().clear().commit());
        check(getSharedPreferences("home", MODE_PRIVATE).edit().clear().commit());
        HomeOptions normal = new HomeOptions(this, false, false, () -> {});
        HomeOptions temporary = new HomeOptions(this, false, true, () -> {});
        check(normal.sites.size() == 4 && temporary.sites.isEmpty());
        check(normal.search("words & 語").equals("https://www.google.com/search?q=words+%26+%E8%AA%9E"));
        for (int i = 0; i < HomeOptions.ENGINES.length; i++) {
          temporary.engine = i;
          check(Library.valid(temporary.search("multi word 其他")));
        }
        Tabs privateTabs = new Tabs();
        privateTabs.active().url = "https://example.org/private";
        privateTabs.persist();
        check(new Tabs(this).active().url.isEmpty());
        Library library = new Library(this);
        check(!Library.valid("javascript:alert(1)") && !Library.valid("https://a:b@site.test"));
        check("https://example.org/".equals(Library.normalize("example.org")));
        String idn = WebLinks.normalize("例子.香港:8443/搜尋?q=中文#結果", WebLinks.LIVE);
        check(idn.startsWith("https://xn--") && idn.contains(":8443/%") && Library.valid(idn));
        check(WebLinks.sensitive("https://example.org/#/finish?%63ode=one"));
        check(WebLinks.sensitive("https://example.org/path/reset_password/123"));
        check(!WebLinks.sensitive("https://example.org/search?q=token"));
        String redirect = "https://example.org/?signature=" + String.join("", Collections.nCopies(5400, "x"));
        check(WebLinks.navigable(redirect) && !Library.valid(redirect));
        Tabs scratch = new Tabs(this);
        scratch.active().url = redirect;
        scratch.active().title = "Transient title";
        scratch.persist();
        check(new Tabs(this).active().url.isEmpty() && new Tabs(this).active().title.isEmpty());
        library.change("tab", "https://example.org/android", "Android · 分頁", false);
        library.change("bookmark", "https://example.org/old", "Old", false);
        String old = library.json();
        library.change("bookmark", "https://example.org/old", "", true);
        library.merge(old);
        check(library.entries("bookmark").stream().noneMatch(r -> r.url.endsWith("/old")));
        String[] parts = qr.split("\\|");
        parts[3] = String.join("", Collections.nCopies(64, "0"));
        boolean rejected = false;
        try {
          new Pairing(String.join("|", parts)).sync(library);
        } catch (Exception expected) {
          rejected = true;
        }
        check(rejected);
        int total = new Pairing(qr).sync(library);
        check(total >= 2
            && library.entries("bookmark")
                .stream()
                .anyMatch(item -> item.title.equals("PC · 書籤")));
        Tabs tabs = new Tabs(this);
        tabs.add("Sable demo");
        tabs.active().url = "https://example.org/windows";
        tabs.active().scroll = 543;
        tabs.persist();
        tabs.add("Sable demo");
        tabs.active().url = "https://example.org/android";
        tabs.active().title = "Android · 分頁";
        check(tabs.snapshot("Both"));
        Tabs restored = new Tabs(this);
        check(
            restored.active().title.equals("Android · 分頁") && restored.count("Sable demo") == 2);
        restored.reopen(restored.saved.get(0));
        check(restored.count(restored.active().group) == 2);
        check(restored.open.get(restored.index - 1).scroll == 543);
        restored.closeGroup("Both");
        restored.add("Main");
        restored.open.remove(0);
        restored.index--;
        restored.persist();
        try (ImportStore db = new ImportStore(this)) {
          db.clear();
          ImportStore.Preview preview =
              db.scan(getAssets().open("transfer-sample.json"), null, null);
          check(preview.total == 7);
          boolean[] all = {true, true, true, true, true, true};
          preview.digest[0] ^= 1;
          boolean changed = false;
          try {
            db.scan(getAssets().open("transfer-sample.json"), preview, all);
          } catch (java.io.IOException expected) {
            changed = true;
          }
          check(changed && db.find(-1, "", 0).isEmpty());
          preview.digest[0] ^= 1;
          db.scan(getAssets().open("transfer-sample.json"), preview, all);
          db.scan(getAssets().open("transfer-sample.json"), preview, all);
          check(db.find(-1, "", 0).size() == 7);
          check(db.find(3, "SCIENCE", 0).size() == 1 && db.find(4, "閱讀", 0).size() == 1);
          Tabs older = new Tabs(this);
          String saved = db.saveGroup(db.find(1, "", 0).get(0));
          older.active().url = "https://example.org/foreground";
          older.active().title = "Late title";
          older.persist();
          check(new Tabs(this).active().title.equals("Late title"));
          Tabs updated = new Tabs(this);
          check(updated.saved.get(0).getString("name").equals(saved)
              && updated.saved.get(0).getInt("index") == 1);
          check(updated.saved.get(0).getJSONArray("tabs").length() == 2);
          Tabs foreground = new Tabs(this);
          foreground.active().title = "Foreground";
          foreground.persist();
          updated.deleteSaved(updated.saved.get(0));
          check(new Tabs(this).active().title.equals("Foreground"));
          foreground.persist();
          check(new Tabs(this).saved.size() == updated.saved.size());
          db.saveGroup(db.find(1, "", 0).get(0));
          foreground.active().url = "";
          foreground.persist();
          check(new Tabs(this).saved.size() == updated.saved.size() + 1);
          check(Library.cleanTitle("標題🌙test", 3).equals("標題🌙"));
        }
        Log.i("SableTest",
            "PASS QR, TLS fingerprint rejection, bidirectional sync, deletions, groups, restart, "
            + "transfer, changed file rollback, Unicode domain, redirects, concurrent groups");
      } catch (Throwable e) {
        Log.e("SableTest", "FAIL " + e, e);
      } finally {
        runOnUiThread(this::finish);
      }
    }).start();
  }
}
