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
        Library library = new Library(this);
        check(!Library.valid("javascript:alert(1)") && !Library.valid("https://a:b@site.test"));
        check("https://example.org/".equals(Library.normalize("example.org")));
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
          String saved = db.saveGroup(db.find(1, "", 0).get(0));
          Tabs updated = new Tabs(this);
          check(updated.saved.get(0).getString("name").equals(saved)
              && updated.saved.get(0).getInt("index") == 1);
          check(updated.saved.get(0).getJSONArray("tabs").length() == 2);
        }
        Log.i("SableTest",
            "PASS QR, TLS fingerprint rejection, bidirectional sync, deletions, groups, restart, "
            + "transfer, changed file rollback");
      } catch (Throwable e) {
        Log.e("SableTest", "FAIL " + e, e);
      } finally {
        runOnUiThread(this::finish);
      }
    }).start();
  }
}
